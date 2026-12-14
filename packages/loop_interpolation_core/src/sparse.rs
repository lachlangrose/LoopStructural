//! Sparse row problem for the solver.
//!
//! A `SparseProblem` holds weighted rows of a sparse matrix over `dof`
//! unknowns. It minimises `sum_r (w_r (a_r . x - b_r))^2 + ridge^2 |x|^2`
//! with preconditioned conjugate gradient. `solve_bounded` also holds the bound
//! rows `lower <= q . x <= upper`.

use crate::PAR_MIN_LEN;
use crate::cg::{CgResult, conjugate_gradient, conjugate_gradient_preconditioned, stop_limit};
use crate::error::CoreError;
use crate::par::*;
use crate::report::SolveReport;
use crate::settings::Precision;
use crate::settings::Settings;
use std::cell::RefCell;

mod assembled;
pub(crate) use assembled::AssembledNormal;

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
    /// Stop on the Jacobi-scaled residual (see `solve_scaled`). Off by default.
    scaled_stop: bool,
}

/// Normal operator `A^T W^2 A + ridge^2 I` of a `SparseProblem`.
pub(crate) struct NormalOperator<'a> {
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
    pub(crate) fn from_problem(problem: &'a SparseProblem) -> NormalOperator<'a> {
        let n_rows = problem.n_rows();
        let dof = problem.dof;
        let w2: Vec<f64> = problem.weights.iter().map(|w| w * w).collect();
        let ridge2 = problem.ridge_factor * problem.ridge_factor;

        let (col_ptr, row_idx, csc_vals) = problem.compressed_columns();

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
    pub(crate) fn apply(&self, x: &[f64], out: &mut [f64]) {
        let ridge2 = self.ridge2;
        let mut ax = self.ax.borrow_mut();
        self.forward(x, &mut ax);
        ax.par_iter_mut()
            .zip(self.w2.par_iter())
            .with_min_len(PAR_MIN_LEN)
            .for_each(|(a, w)| *a *= w);
        self.transpose(&ax, out);
        out.par_iter_mut()
            .zip(x.par_iter())
            .with_min_len(PAR_MIN_LEN)
            .for_each(|(o, v)| *o += ridge2 * v);
    }

    /// Set `out = A x` (no weights).
    pub(crate) fn forward(&self, x: &[f64], out: &mut [f64]) {
        let (row_ptr, cols, coefs) = (
            &self.problem.row_ptr,
            &self.problem.cols,
            &self.problem.coefs,
        );
        out.par_iter_mut()
            .enumerate()
            .with_min_len(PAR_MIN_LEN)
            .for_each(|(r, a)| {
                let (lo, hi) = (row_ptr[r], row_ptr[r + 1]);
                *a = (lo..hi).map(|k| coefs[k] * x[cols[k] as usize]).sum();
            });
    }

    /// Set `out = A^T v` (no weights).
    pub(crate) fn transpose(&self, v: &[f64], out: &mut [f64]) {
        let (col_ptr, row_idx, csc_vals) = (&self.col_ptr, &self.row_idx, &self.csc_vals);
        out.par_iter_mut()
            .enumerate()
            .with_min_len(PAR_MIN_LEN)
            .for_each(|(c, o)| {
                *o = (col_ptr[c]..col_ptr[c + 1])
                    .map(|k| csc_vals[k] * v[row_idx[k] as usize])
                    .sum();
            });
    }

    /// Return the diagonal of the operator.
    pub(crate) fn diag(&self) -> &[f64] {
        &self.diag
    }

    /// Return `A^T W^2 b`.
    pub(crate) fn rhs(&self) -> &[f64] {
        &self.rhs
    }
}

/// Jacobi preconditioner. A diagonal value of zero or less does not scale.
pub(crate) fn jacobi(diag: &[f64], r: &[f64], out: &mut [f64]) {
    for ((o, v), d) in out.iter_mut().zip(r).zip(diag) {
        *o = if *d > 0.0 { v / d } else { *v };
    }
}

/// Solve `N x = rhs` on the Jacobi-scaled system (the mesh setting `scaled_stop`).
///
/// Run CG on `S N S y = S rhs` with `S = diag^(-1/2)` (the factor 1 for a diagonal value of
/// zero or less), then set `x = S y`. The stop rule is `||S r|| <= max(rtol * ||S rhs||, atol)`.
/// The `residual_norm` of the result is `||S r||`. The start vector is `x0`, divided by `S`.
pub(crate) fn solve_scaled<F>(
    mut apply: F,
    diag: &[f64],
    rhs: &[f64],
    start: Option<Vec<f64>>,
    settings: &Settings,
) -> Result<CgResult, CoreError>
where
    F: FnMut(&[f64], &mut [f64]),
{
    let scale: Vec<f64> = diag
        .iter()
        .map(|d| if *d > 0.0 { 1.0 / d.sqrt() } else { 1.0 })
        .collect();
    let scaled_rhs: Vec<f64> = rhs.iter().zip(&scale).map(|(b, s)| b * s).collect();
    let limit = stop_limit(
        settings,
        scaled_rhs.iter().map(|v| v * v).sum::<f64>().sqrt(),
    )?;
    let start = start.map(|x| x.iter().zip(&scale).map(|(x, s)| x / s).collect());
    let mut work = vec![0.0; rhs.len()];
    let mut cg = conjugate_gradient(
        |y, out| {
            for ((w, y), s) in work.iter_mut().zip(y).zip(&scale) {
                *w = y * s;
            }
            apply(&work, out);
            for (o, s) in out.iter_mut().zip(&scale) {
                *o *= s;
            }
        },
        &scaled_rhs,
        start,
        settings.max_iter,
        limit,
    );
    for (x, s) in cg.x.iter_mut().zip(&scale) {
        *x *= s;
    }
    Ok(cg)
}

/// Sort the entries of one row by column, add equal columns and append the row.
fn push_row(
    entries: &mut [(u32, f64)],
    ptr: &mut Vec<usize>,
    cols: &mut Vec<u32>,
    coefs: &mut Vec<f64>,
) {
    entries.sort_by_key(|e| e.0);
    let mut last: Option<u32> = None;
    for &(c, v) in entries.iter() {
        match coefs.last_mut() {
            Some(sum) if last == Some(c) => *sum += v,
            _ => {
                cols.push(c);
                coefs.push(v);
                last = Some(c);
            }
        }
    }
    ptr.push(cols.len());
}

fn invalid(constraint: String, reason: &str) -> CoreError {
    CoreError::InvalidInput {
        constraint,
        reason: reason.into(),
    }
}

impl SparseProblem {
    /// CSC, with the entries of each column in ascending row order.
    fn compressed_columns(&self) -> (Vec<usize>, Vec<u32>, Vec<f64>) {
        let mut col_ptr = vec![0; self.dof + 1];
        for &c in &self.cols {
            col_ptr[c as usize + 1] += 1;
        }
        for c in 0..self.dof {
            col_ptr[c + 1] += col_ptr[c];
        }
        let mut fill = col_ptr.clone();
        let mut row_idx = vec![0; self.cols.len()];
        let mut values = vec![0.0; self.cols.len()];
        for r in 0..self.n_rows() {
            for k in self.row_ptr[r]..self.row_ptr[r + 1] {
                let c = self.cols[k] as usize;
                row_idx[fill[c]] = r as u32;
                values[fill[c]] = self.coefs[k];
                fill[c] += 1;
            }
        }
        (col_ptr, row_idx, values)
    }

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
            scaled_stop: false,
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
            self.check_cols(name, r, row_cols)?;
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
            push_row(
                &mut entries,
                &mut self.row_ptr,
                &mut self.cols,
                &mut self.coefs,
            );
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
    /// A row with a coefficient that is not finite, a NaN bound or
    /// `lower > upper` is dropped, with one warning. A bound can be infinite.
    /// The rows are not scaled and have no weight. Equal columns in one row add.
    pub fn add_bounds(
        &mut self,
        name: &str,
        width: usize,
        cols: &[usize],
        coefs: &[f64],
        lower: &[f64],
        upper: &[f64],
    ) -> Result<usize, CoreError> {
        let n = lower.len();
        if width == 0 || cols.len() != n * width || coefs.len() != n * width || upper.len() != n {
            return Err(invalid(
                name.into(),
                "the lengths of the arrays do not agree",
            ));
        }
        // Check all columns first, so that an error adds no row.
        for (r, row_cols) in cols.chunks_exact(width).enumerate() {
            self.check_cols(name, r, row_cols)?;
        }
        let mut kept = 0;
        let mut entries: Vec<(u32, f64)> = Vec::with_capacity(width);
        for r in 0..n {
            let row_cols = &cols[r * width..(r + 1) * width];
            let row_coefs = &coefs[r * width..(r + 1) * width];
            // `<=` is false for a NaN bound.
            let ordered = lower[r] <= upper[r];
            if !(ordered && row_coefs.iter().all(|v| v.is_finite())) {
                continue;
            }
            entries.clear();
            entries.extend(row_cols.iter().zip(row_coefs).map(|(&c, &v)| (c as u32, v)));
            push_row(
                &mut entries,
                &mut self.bound_ptr,
                &mut self.bound_cols,
                &mut self.bound_coefs,
            );
            self.lower.push(lower[r]);
            self.upper.push(upper[r]);
            kept += 1;
        }
        if kept < n {
            self.warnings
                .push(format!("{name}: {} bad bound rows were dropped", n - kept));
        }
        Ok(kept)
    }

    /// Check that all columns of one row are less than `dof`.
    fn check_cols(&self, name: &str, row: usize, cols: &[usize]) -> Result<(), CoreError> {
        match cols.iter().find(|&&c| c >= self.dof) {
            Some(c) => Err(invalid(
                format!("{name}[{row}]"),
                &format!("column {c} is not less than {}", self.dof),
            )),
            None => Ok(()),
        }
    }

    /// Return the bound rows `Q` as a problem of unit weight and no ridge, so
    /// that its `NormalOperator` gives `Q^T Q`.
    pub(crate) fn bound_problem(&self) -> SparseProblem {
        let m = self.n_bounds();
        SparseProblem {
            dof: self.dof,
            row_ptr: self.bound_ptr.clone(),
            cols: self.bound_cols.clone(),
            coefs: self.bound_coefs.clone(),
            rhs: vec![0.0; m],
            weights: vec![1.0; m],
            bound_ptr: vec![0],
            bound_cols: Vec::new(),
            bound_coefs: Vec::new(),
            lower: Vec::new(),
            upper: Vec::new(),
            ridge_factor: 0.0,
            start: None,
            warnings: Vec::new(),
            scaled_stop: false,
        }
    }

    /// Return the lower and the upper limits of the bound rows.
    pub(crate) fn bound_limits(&self) -> (&[f64], &[f64]) {
        (&self.lower, &self.upper)
    }

    /// Return the number of unknowns.
    pub(crate) fn dof(&self) -> usize {
        self.dof
    }

    /// Return the start vector of the solve.
    pub(crate) fn start(&self) -> Option<&[f64]> {
        self.start.as_deref()
    }

    /// Return the number of bytes of the data rows and the bound rows.
    pub(crate) fn row_bytes(&self) -> usize {
        (self.row_ptr.len() + self.bound_ptr.len()) * 8
            + (self.cols.len() + self.bound_cols.len()) * 12
            + (self.n_rows() + self.n_bounds()) * 16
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

    /// Set the stop rule on the Jacobi-scaled residual (see `solve_scaled`) on or off.
    pub(crate) fn set_scaled_stop(&mut self, on: bool) {
        self.scaled_stop = on;
    }

    /// Return the number of rows.
    pub fn n_rows(&self) -> usize {
        self.rhs.len()
    }

    /// Return the number of bound rows.
    pub fn n_bounds(&self) -> usize {
        self.lower.len()
    }

    /// Return the warnings that `add_rows` and `add_bounds` made.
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
        let b = operator.rhs();
        let limit = stop_limit(s, b.iter().map(|v| v * v).sum::<f64>().sqrt())?;
        let apply = |x: &[f64], out: &mut [f64]| operator.apply(x, out);
        let cg = if self.scaled_stop {
            solve_scaled(apply, diag, b, self.start.clone(), s)?
        } else {
            let precondition = |r: &[f64], out: &mut [f64]| jacobi(diag, r, out);
            conjugate_gradient_preconditioned(
                apply,
                precondition,
                b,
                self.start.clone(),
                s.max_iter,
                limit,
            )
        };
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
