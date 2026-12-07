//! Sparse row problem for the solver.
//!
//! A `SparseProblem` holds weighted rows of a sparse matrix over `dof`
//! unknowns. It minimises `sum_r (w_r (a_r . x - b_r))^2 + ridge^2 |x|^2`
//! with preconditioned conjugate gradient.

use crate::PAR_MIN_LEN;
use crate::cg::conjugate_gradient_preconditioned;
use crate::error::CoreError;
use crate::par::*;
use crate::report::SolveReport;
use crate::settings::Precision;
use crate::settings::Settings;
use std::cell::RefCell;

/// Largest number of unknowns (the same limit as `Problem`).
const MAX_NODES: u64 = isize::MAX as u64 / 8;

/// Sparse least-squares problem in compressed row form.
#[derive(Debug, Clone)]
pub struct SparseProblem {
    dof: usize,
    row_ptr: Vec<usize>,
    cols: Vec<u32>,
    coefs: Vec<f64>,
    rhs: Vec<f64>,
    weights: Vec<f64>,
    bound_ptr: Vec<usize>,
    bound_cols: Vec<u32>,
    bound_coefs: Vec<f64>,
    lower: Vec<f64>,
    upper: Vec<f64>,
    ridge_factor: f64,
    start: Option<Vec<f64>>,
    warnings: Vec<String>,
}

/// Normal operator `A^T W^2 A + ridge^2 I` of a `SparseProblem`.
struct NormalOperator<'a> {
    problem: &'a SparseProblem,
    w2: Vec<f64>,
    ridge2: f64,
    col_ptr: Vec<usize>,
    row_idx: Vec<u32>,
    csc_vals: Vec<f64>,
    rhs: Vec<f64>,
    diag: Vec<f64>,
    /// Scratch for `W^2 A x`.
    ax: RefCell<Vec<f64>>,
}

impl<'a> NormalOperator<'a> {
    /// Build the column form, the diagonal and the right-hand side.
    fn from_problem(problem: &'a SparseProblem) -> NormalOperator<'a> {
        let n_rows = problem.n_rows();
        let dof = problem.dof;
        let nnz = problem.cols.len();
        let w2: Vec<f64> = problem.weights.iter().map(|w| w * w).collect();
        let ridge2 = problem.ridge_factor * problem.ridge_factor;

        // CSC of the matrix: entries of each column in the order of the rows.
        let mut col_ptr = vec![0usize; dof + 1];
        for &c in &problem.cols {
            col_ptr[c as usize + 1] += 1;
        }
        for c in 0..dof {
            col_ptr[c + 1] += col_ptr[c];
        }
        let mut fill = col_ptr.clone();
        let mut row_idx = vec![0u32; nnz];
        let mut csc_vals = vec![0.0; nnz];
        for r in 0..n_rows {
            for k in problem.row_ptr[r]..problem.row_ptr[r + 1] {
                let c = problem.cols[k] as usize;
                row_idx[fill[c]] = r as u32;
                csc_vals[fill[c]] = problem.coefs[k];
                fill[c] += 1;
            }
        }

        let mut rhs = vec![0.0; dof];
        let mut diag = vec![ridge2; dof];
        let wb: Vec<f64> = problem.rhs.iter().zip(&w2).map(|(b, w)| b * w).collect();
        for (c, (rv, d)) in rhs.iter_mut().zip(diag.iter_mut()).enumerate() {
            for k in col_ptr[c]..col_ptr[c + 1] {
                let r = row_idx[k] as usize;
                *rv += csc_vals[k] * wb[r];
                *d += w2[r] * csc_vals[k] * csc_vals[k];
            }
        }

        NormalOperator {
            problem,
            w2,
            ridge2,
            col_ptr,
            row_idx,
            csc_vals,
            rhs,
            diag,
            ax: RefCell::new(vec![0.0; n_rows]),
        }
    }

    /// Set `out = A^T W^2 A x + ridge^2 x`.
    fn apply(&self, x: &[f64], out: &mut [f64]) {
        let (row_ptr, cols, coefs) = (
            &self.problem.row_ptr,
            &self.problem.cols,
            &self.problem.coefs,
        );
        let (w2, col_ptr, row_idx, csc_vals) =
            (&self.w2, &self.col_ptr, &self.row_idx, &self.csc_vals);
        let ridge2 = self.ridge2;
        let mut ax = self.ax.borrow_mut();
        ax.par_iter_mut()
            .enumerate()
            .with_min_len(PAR_MIN_LEN)
            .for_each(|(r, a)| {
                let (lo, hi) = (row_ptr[r], row_ptr[r + 1]);
                let dot: f64 = (lo..hi).map(|k| coefs[k] * x[cols[k] as usize]).sum();
                *a = w2[r] * dot;
            });
        let ax: &[f64] = &ax;
        out.par_iter_mut()
            .enumerate()
            .with_min_len(PAR_MIN_LEN)
            .for_each(|(c, o)| {
                let sum: f64 = (col_ptr[c]..col_ptr[c + 1])
                    .map(|k| csc_vals[k] * ax[row_idx[k] as usize])
                    .sum();
                *o = sum + ridge2 * x[c];
            });
    }

    /// Return the diagonal of the operator.
    fn diag(&self) -> &[f64] {
        &self.diag
    }

    /// Return `A^T W^2 b`.
    fn rhs(&self) -> &[f64] {
        &self.rhs
    }
}

fn invalid(constraint: String, reason: &str) -> CoreError {
    CoreError::InvalidInput {
        constraint,
        reason: reason.into(),
    }
}

impl SparseProblem {
    /// Make an empty problem with `dof` unknowns. The default ridge factor is 1e-8.
    pub fn new(dof: usize) -> Result<SparseProblem, CoreError> {
        if dof == 0 {
            return Err(invalid("dof".into(), "the problem has no unknowns"));
        }
        if dof as u64 > MAX_NODES {
            return Err(CoreError::GridTooLarge {
                nodes: dof as u64,
                max_nodes: MAX_NODES,
            });
        }
        Ok(SparseProblem {
            dof,
            row_ptr: vec![0],
            cols: Vec::new(),
            coefs: Vec::new(),
            rhs: Vec::new(),
            weights: Vec::new(),
            bound_ptr: vec![0],
            bound_cols: Vec::new(),
            bound_coefs: Vec::new(),
            lower: Vec::new(),
            upper: Vec::new(),
            ridge_factor: 1e-8,
            start: None,
            warnings: Vec::new(),
        })
    }

    /// Add rows of `width` entries each. Return the number of rows kept.
    ///
    /// A row with a value that is not finite is dropped, with one warning.
    /// A row is divided by its norm when the norm is more than 0. Equal
    /// columns in one row add.
    pub fn add_rows(
        &mut self,
        name: &str,
        width: usize,
        cols: &[usize],
        coefs: &[f64],
        rhs: &[f64],
        weights: &[f64],
    ) -> Result<usize, CoreError> {
        let n = rhs.len();
        if width == 0 || cols.len() != n * width || coefs.len() != n * width || weights.len() != n {
            return Err(invalid(
                name.into(),
                "the lengths of the arrays do not agree",
            ));
        }
        let mut kept = 0;
        let mut entries: Vec<(u32, f64)> = Vec::with_capacity(width);
        for r in 0..n {
            let row_cols = &cols[r * width..(r + 1) * width];
            let row_coefs = &coefs[r * width..(r + 1) * width];
            if let Some(&c) = row_cols.iter().find(|&&c| c >= self.dof) {
                return Err(invalid(
                    format!("{name}[{r}]"),
                    &format!("column {c} is not less than {}", self.dof),
                ));
            }
            if !(rhs[r].is_finite()
                && weights[r].is_finite()
                && row_coefs.iter().all(|v| v.is_finite()))
            {
                continue;
            }
            let norm = row_coefs.iter().map(|v| v * v).sum::<f64>().sqrt();
            let scale = if norm > 0.0 { 1.0 / norm } else { 1.0 };
            entries.clear();
            entries.extend(
                row_cols
                    .iter()
                    .zip(row_coefs)
                    .map(|(&c, &v)| (c as u32, v * scale)),
            );
            entries.sort_by_key(|e| e.0);
            let mut last: Option<u32> = None;
            for &(c, v) in &entries {
                if last == Some(c) {
                    *self.coefs.last_mut().unwrap() += v;
                } else {
                    self.cols.push(c);
                    self.coefs.push(v);
                    last = Some(c);
                }
            }
            self.row_ptr.push(self.cols.len());
            self.rhs.push(rhs[r] * scale);
            self.weights.push(weights[r]);
            kept += 1;
        }
        if kept < n {
            self.warnings
                .push(format!("{name}: {} rows with NaN were dropped", n - kept));
        }
        Ok(kept)
    }

    /// Add bound rows `lower <= a . x <= upper` of `width` entries each.
    /// Return the number of rows kept.
    ///
    /// This is a stub. It returns the error `Unsupported`.
    pub fn add_bounds(
        &mut self,
        _name: &str,
        _width: usize,
        _cols: &[usize],
        _coefs: &[f64],
        _lower: &[f64],
        _upper: &[f64],
    ) -> Result<usize, CoreError> {
        Err(CoreError::Unsupported {
            setting: "bounds".into(),
        })
    }

    /// Set the ridge factor. It must be finite and not negative.
    pub fn set_ridge_factor(&mut self, factor: f64) -> Result<(), CoreError> {
        if !factor.is_finite() || factor < 0.0 {
            return Err(invalid(
                "ridge_factor".into(),
                "must be finite and not negative",
            ));
        }
        self.ridge_factor = factor;
        Ok(())
    }

    /// Set the start vector of the solve. It needs `dof` values.
    pub fn set_start(&mut self, start: &[f64]) -> Result<(), CoreError> {
        if start.len() != self.dof {
            return Err(invalid("start".into(), "the length is not the dof"));
        }
        self.start = Some(start.to_vec());
        Ok(())
    }

    /// Return the number of rows.
    pub fn n_rows(&self) -> usize {
        self.rhs.len()
    }

    /// Return the number of bound rows.
    pub fn n_bounds(&self) -> usize {
        self.lower.len()
    }

    /// Return the warnings that `add_rows` made.
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    /// Solve the problem. Return the solution and the report.
    pub fn solve(self, s: &Settings) -> Result<(Vec<f64>, SolveReport), CoreError> {
        if s.precision != Precision::F64 {
            return Err(CoreError::Unsupported {
                setting: "precision".into(),
            });
        }
        let n_rows = self.n_rows();
        if n_rows == 0 {
            return Err(CoreError::NoConstraints);
        }
        let dof = self.dof;
        let nnz = self.cols.len();
        let operator = NormalOperator::from_problem(&self);
        let diag = operator.diag();
        let apply = |x: &[f64], out: &mut [f64]| operator.apply(x, out);
        let precondition = |r: &[f64], out: &mut [f64]| {
            for ((o, v), d) in out.iter_mut().zip(r).zip(diag) {
                *o = if *d > 0.0 { v / d } else { *v };
            }
        };
        let cg = conjugate_gradient_preconditioned(
            apply,
            precondition,
            operator.rhs(),
            self.start.clone(),
            s.max_iter,
            s.tol,
        );
        let peak_bytes =
            (self.row_ptr.len() * 8 + nnz * 24 + n_rows * 24 + (dof + 1) * 8 + dof * 8 * 7) as u64;
        drop(operator);
        let report = SolveReport {
            converged: cg.converged,
            iterations: cg.iterations,
            residual: cg.residual_norm,
            max_violation: 0.0,
            peak_bytes,
            warnings: self.warnings,
            dropped: Vec::new(),
        };
        Ok((cg.x, report))
    }
}
