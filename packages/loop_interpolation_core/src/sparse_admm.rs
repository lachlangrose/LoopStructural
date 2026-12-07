//! Solve of a `SparseProblem` with bound rows.
//!
//! ADMM (Boyd et al., 2011) on `lower <= Q x <= upper`. The inner loop is
//! Jacobi CG on `(N + rho Q^T Q) x = rhs + rho Q^T (z - u)`.

use crate::admm::VIOLATION_LIMIT;
use crate::cg::conjugate_gradient_preconditioned;
use crate::error::{BoundKind, CoreError, ViolatedConstraint};
use crate::report::SolveReport;
use crate::settings::{Precision, Settings};
use crate::sparse::{NormalOperator, SparseProblem, jacobi};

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

fn norm(v: &[f64]) -> f64 {
    v.iter().map(|x| x * x).sum::<f64>().sqrt()
}

impl SparseProblem {
    /// Solve the problem with its bound rows. Return the solution and the report.
    ///
    /// With no bound rows this is `solve`. `iterations` of the report is the
    /// sum of all CG iterations. A bound that the solution violates by more
    /// than 1e-4 of the range of the solution gives the error `Infeasible`.
    pub fn solve_bounded(self, s: &Settings) -> Result<(Vec<f64>, SolveReport), CoreError> {
        if self.n_bounds() == 0 {
            return self.solve(s);
        }
        if s.precision != Precision::F64 {
            return Err(CoreError::Unsupported {
                setting: "precision".into(),
            });
        }
        if self.n_rows() == 0 {
            return Err(CoreError::NoConstraints);
        }
        let (dof, m, rho) = (self.dof(), self.n_bounds(), s.rho);
        let (lower, upper) = self.bound_limits();
        let data = NormalOperator::from_problem(&self);
        let bound_rows = self.bound_problem();
        let q = NormalOperator::from_problem(&bound_rows);

        // Pre-solve without the bounds.
        let mut cg = conjugate_gradient_preconditioned(
            |x: &[f64], out: &mut [f64]| data.apply(x, out),
            |r: &[f64], out: &mut [f64]| jacobi(data.diag(), r, out),
            data.rhs(),
            self.start().map(<[f64]>::to_vec),
            s.max_iter,
            s.tol,
        );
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

        while !converged && outer < s.max_iter {
            for ((w, z), u) in work.iter_mut().zip(&z).zip(&u) {
                *w = z - u;
            }
            q.transpose(&work, &mut rhs);
            for (r, d) in rhs.iter_mut().zip(data.rhs()) {
                *r = d + rho * *r;
            }
            cg = conjugate_gradient_preconditioned(
                |x: &[f64], out: &mut [f64]| {
                    data.apply(x, out);
                    q.apply(x, &mut tmp);
                    for (o, t) in out.iter_mut().zip(&tmp) {
                        *o += rho * t;
                    }
                },
                |r: &[f64], out: &mut [f64]| jacobi(&diag, r, out),
                &rhs,
                Some(cg.x),
                s.inner_max_iter,
                s.inner_tol,
            );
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
            // Converged only if the bounds also hold.
            converged = primal2.sqrt() <= eps_pri
                && dual <= eps_dual
                && violation <= violation_limit(&cg.x);
        }

        let x = cg.x;
        let limit = violation_limit(&x);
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
        if max_violation > limit {
            worst.retain(|v| v.violation > limit);
            worst.truncate(MAX_WORST);
            return Err(CoreError::Infeasible { worst });
        }

        // Rows, their column copies, the row vectors and the unknown vectors.
        let peak_bytes = (self.row_bytes() * 3 + m * 8 * 4 + dof * 8 * 12) as u64;
        drop(data);
        let mut warnings = self.warnings().to_vec();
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
