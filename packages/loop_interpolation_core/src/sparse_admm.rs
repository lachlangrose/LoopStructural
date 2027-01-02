//! Solve of a `SparseProblem` with bound rows.
//!
//! ADMM (Boyd et al., 2011) on `lower <= Q x <= upper`. The inner loop is
//! Jacobi CG on `(N + rho Q^T Q) x = rhs + rho Q^T (z - u)`.

use std::sync::atomic::AtomicBool;

use loop_common_core::interpolator::check_cancel;

use crate::admm::{STALL_OUTER, VIOLATION_LIMIT};
use crate::cg::{check_stop_settings, ignored_stop_warning, pcg};
use crate::error::{BoundKind, CoreError, ViolatedConstraint};
use crate::report::SolveReport;
use crate::settings::{Precision, Settings};
use crate::sparse::{AssembledNormal, NormalOperator, SparseProblem, jacobi};

/// Number of violated rows in an `Infeasible` error.
const MAX_WORST: usize = 20;

/// Largest permitted bound violation: a fraction of the range of `x`.
fn violation_limit(x: &[f64]) -> f64 {
    let (min, max) = x
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &v| {
            (a.min(v), b.max(v))
        });
    VIOLATION_LIMIT * (max - min)
}

/// The penalty `rho`: `rho` of the settings times the ratio of the mean data
/// diagonal to the mean diagonal of `Q^T Q`.
///
/// The means use only the unknowns of the bound rows. Without this scale, a
/// large data weight makes ADMM very slow. Return `rho` of the settings if a
/// mean is zero or not finite.
fn scaled_rho(rho: f64, data_diag: &[f64], q_diag: &[f64]) -> f64 {
    // The two means have the same count, thus the ratio of the sums is equal.
    let (data, bound) = data_diag
        .iter()
        .zip(q_diag)
        .filter(|(_, q)| **q > 0.0)
        .fold((0.0, 0.0), |(a, b), (d, q)| (a + d, b + q));
    let usable = |v: f64| v.is_finite() && v != 0.0;
    if usable(data) && usable(bound) {
        rho * data / bound
    } else {
        rho
    }
}

fn norm(v: &[f64]) -> f64 {
    v.iter().map(|x| x * x).sum::<f64>().sqrt()
}

enum DataNormal<'a> {
    Implicit(NormalOperator<'a>),
    Assembled(AssembledNormal),
}

impl DataNormal<'_> {
    fn apply(&self, x: &[f64], out: &mut [f64]) {
        match self {
            Self::Implicit(normal) => normal.apply(x, out),
            Self::Assembled(normal) => normal.apply(x, out),
        }
    }

    fn diag(&self) -> &[f64] {
        match self {
            Self::Implicit(normal) => normal.diag(),
            Self::Assembled(normal) => &normal.diag,
        }
    }

    fn rhs(&self) -> &[f64] {
        match self {
            Self::Implicit(normal) => normal.rhs(),
            Self::Assembled(normal) => &normal.rhs,
        }
    }
}

impl SparseProblem {
    /// Solve the problem with its bound rows. Return the solution and the report.
    ///
    /// With no bound rows this is `solve`. `iterations` of the report is the
    /// sum of all CG iterations. A solve that stops at `max_iter` outer
    /// iterations returns the last iterate with `converged = false` and a
    /// warning. The error `Infeasible` comes only from a stall: the primal
    /// residual does not fall by 1 percent in 20 outer iterations, and a bound
    /// is violated by more than 1e-4 of the range of the solution.
    pub fn solve_bounded(self, s: &Settings) -> Result<(Vec<f64>, SolveReport), CoreError> {
        self.solve_bounded_cancellable(s, None)
    }

    /// As `solve_bounded`, but read the cancel flag before each iteration.
    pub(crate) fn solve_bounded_cancellable(
        self,
        s: &Settings,
        cancel: Option<&AtomicBool>,
    ) -> Result<(Vec<f64>, SolveReport), CoreError> {
        if self.n_bounds() == 0 {
            return self.solve_cancellable(s, cancel);
        }
        self.solve_admm(s, false, cancel)
    }

    pub(crate) fn solve_admm(
        self,
        s: &Settings,
        assemble: bool,
        cancel: Option<&AtomicBool>,
    ) -> Result<(Vec<f64>, SolveReport), CoreError> {
        if s.precision != Precision::F64 {
            return Err(CoreError::Unsupported {
                setting: "precision".into(),
            });
        }
        check_stop_settings(s)?;
        if self.n_rows() == 0 {
            return Err(CoreError::NoConstraints);
        }
        let (dof, m) = (self.dof(), self.n_bounds());
        let (lower, upper) = self.bound_limits();
        let (data, data_bytes) = if assemble {
            let (normal, bytes) = AssembledNormal::from_problem(&self);
            (DataNormal::Assembled(normal), bytes)
        } else {
            (DataNormal::Implicit(NormalOperator::from_problem(&self)), 0)
        };
        let bound_rows = self.bound_problem();
        let q = NormalOperator::from_problem(&bound_rows);
        // ADMM still needs Q and Qᵀ for projecting bounds and updating the RHS.
        let (bound_normal, bound_bytes) = if assemble {
            let (normal, bytes) = AssembledNormal::from_problem(&bound_rows);
            (Some(normal), bytes)
        } else {
            (None, 0)
        };
        // Constant for all iterations, thus the scaled dual `u` stays valid.
        let rho = scaled_rho(s.rho, data.diag(), q.diag());

        // Pre-solve without the bounds.
        let mut cg = pcg(
            |x: &[f64], out: &mut [f64]| data.apply(x, out),
            |r: &[f64], out: &mut [f64]| jacobi(data.diag(), r, out),
            data.rhs(),
            self.start().map(<[f64]>::to_vec),
            s.max_iter,
            s.tol,
            cancel,
        )?;
        let mut iterations = cg.iterations;

        let diag: Vec<f64> = data
            .diag()
            .iter()
            .zip(q.diag())
            .map(|(d, qd)| d + rho * qd)
            .collect();
        let mut qx = vec![0.0; m];
        q.forward(&cg.x, &mut qx);
        let mut z: Vec<f64> = qx
            .iter()
            .zip(lower.iter().zip(upper))
            .map(|(v, (lo, hi))| v.max(*lo).min(*hi))
            .collect();
        let mut u = vec![0.0; m];
        let mut work = vec![0.0; m];
        let mut rhs = vec![0.0; dof];
        let mut tmp = vec![0.0; dof];
        let sqrt_m = (m as f64).sqrt();
        let mut outer = 0;
        let mut converged = false;
        let mut best_primal = f64::INFINITY;
        let mut stall = 0;
        let mut stalled = false;

        while !converged && !stalled && outer < s.max_iter {
            // The inner solve reads no flag when its start is already good enough.
            check_cancel(cancel)?;
            for ((w, z), u) in work.iter_mut().zip(&z).zip(&u) {
                *w = z - u;
            }
            q.transpose(&work, &mut rhs);
            for (r, d) in rhs.iter_mut().zip(data.rhs()) {
                *r = d + rho * *r;
            }
            cg = pcg(
                |x: &[f64], out: &mut [f64]| {
                    data.apply(x, out);
                    if let Some(normal) = &bound_normal {
                        normal.apply(x, &mut tmp);
                    } else {
                        q.apply(x, &mut tmp);
                    }
                    for (o, t) in out.iter_mut().zip(&tmp) {
                        *o += rho * t;
                    }
                },
                |r: &[f64], out: &mut [f64]| jacobi(&diag, r, out),
                &rhs,
                Some(cg.x),
                s.inner_max_iter,
                s.inner_tol,
                cancel,
            )?;
            iterations += cg.iterations;
            outer += 1;

            q.forward(&cg.x, &mut qx);
            let mut primal2 = 0.0;
            let mut violation = 0.0f64;
            for i in 0..m {
                let z_new = (qx[i] + u[i]).max(lower[i]).min(upper[i]);
                work[i] = z_new - z[i];
                z[i] = z_new;
                u[i] += qx[i] - z_new;
                primal2 += (qx[i] - z_new).powi(2);
                violation = violation.max(lower[i] - qx[i]).max(qx[i] - upper[i]);
            }
            q.transpose(&work, &mut tmp);
            let dual = rho * norm(&tmp);
            q.transpose(&u, &mut tmp);
            let eps_pri = sqrt_m * s.admm_abs_tol + s.admm_rel_tol * norm(&qx).max(norm(&z));
            let eps_dual = sqrt_m * s.admm_abs_tol + s.admm_rel_tol * rho * norm(&tmp);
            let primal = primal2.sqrt();
            let holds = violation <= violation_limit(&cg.x);
            // Converged only if the bounds also hold.
            converged = primal <= eps_pri && dual <= eps_dual && holds;
            // Stall test, as `AdmmState::end_outer`.
            if primal < best_primal * 0.99 {
                best_primal = primal;
                stall = 0;
            } else {
                stall += 1;
            }
            stalled = !converged && stall >= STALL_OUTER && !holds;
        }

        let x = cg.x;
        let mut worst: Vec<ViolatedConstraint> = qx
            .iter()
            .enumerate()
            .map(|(index, v)| ViolatedConstraint {
                index,
                kind: BoundKind::Value,
                violation: (lower[index] - v).max(v - upper[index]).max(0.0),
            })
            .collect();
        // Largest first.
        worst.sort_by(|a, b| b.violation.total_cmp(&a.violation));
        let max_violation = worst.first().map_or(0.0, |v| v.violation);
        if stalled {
            let limit = violation_limit(&x);
            worst.retain(|v| v.violation > limit);
            worst.truncate(MAX_WORST);
            return Err(CoreError::Infeasible { worst });
        }

        // Include the bound row and column copies used by ADMM projections.
        let row_bytes = if assemble {
            data_bytes + bound_bytes + bound_rows.row_bytes() as u64
        } else {
            (self.row_bytes() * 3) as u64
        };
        let peak_bytes = row_bytes + (m * 8 * 4 + dof * 8 * 12) as u64;
        drop(data);
        let mut warnings = self.warnings().to_vec();
        warnings.extend(ignored_stop_warning(s));
        if !converged {
            warnings.push(format!("admm did not converge: outer_iterations={outer}"));
        }
        let report = SolveReport {
            converged,
            iterations,
            residual: cg.residual_norm,
            max_violation,
            peak_bytes,
            warnings,
            dropped: Vec::new(),
        };
        Ok((x, report))
    }
}
