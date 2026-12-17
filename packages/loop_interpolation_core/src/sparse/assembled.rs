//! Assemble and apply the weighted normal equations in CSR form.

use super::{CoreError, Precision, Settings, SolveReport, SparseProblem, jacobi};
use crate::PAR_MIN_LEN;
use crate::cg::{conjugate_gradient_preconditioned, stop_limit};
use crate::par::*;

pub(crate) struct AssembledNormal {
    row_ptr: Vec<usize>,
    cols: Vec<u32>,
    coefs: Vec<f64>,
    pub(crate) rhs: Vec<f64>,
    pub(crate) diag: Vec<f64>,
}

impl AssembledNormal {
    pub(crate) fn from_problem(problem: &SparseProblem) -> (Self, u64) {
        let dof = problem.dof;
        let ridge2 = problem.ridge_factor * problem.ridge_factor;
        let (col_ptr, row_idx, column_coefs) = problem.compressed_columns();
        let mut normal = Self {
            row_ptr: Vec::with_capacity(dof + 1),
            cols: Vec::new(),
            coefs: Vec::new(),
            rhs: Vec::with_capacity(dof),
            diag: Vec::with_capacity(dof),
        };
        let mut sums = vec![0.0; dof];
        let mut seen = vec![false; dof];
        let mut touched = Vec::new();
        normal.row_ptr.push(0);

        // Gather one normal row from the constraint rows that contain its column.
        // The dense scratch is reused, clearing only the entries touched by that row.
        for i in 0..dof {
            let mut rhs = 0.0;
            if ridge2 != 0.0 {
                seen[i] = true;
                sums[i] = ridge2;
                touched.push(i as u32);
            }
            for k in col_ptr[i]..col_ptr[i + 1] {
                let r = row_idx[k] as usize;
                let a_i = column_coefs[k];
                let w2 = problem.weights[r] * problem.weights[r];
                rhs += a_i * (w2 * problem.rhs[r]);
                for j in problem.row_ptr[r]..problem.row_ptr[r + 1] {
                    let col = problem.cols[j];
                    let index = col as usize;
                    if !seen[index] {
                        seen[index] = true;
                        touched.push(col);
                    }
                    sums[index] += w2 * (a_i * problem.coefs[j]);
                }
            }
            normal.rhs.push(rhs);
            normal.diag.push(sums[i]);
            touched.sort_unstable();
            for col in touched.drain(..) {
                let index = col as usize;
                let value = sums[index];
                if value != 0.0 {
                    normal.cols.push(col);
                    normal.coefs.push(value);
                }
                sums[index] = 0.0;
                seen[index] = false;
            }
            normal.row_ptr.push(normal.cols.len());
        }

        let bytes = problem.row_bytes() as u64
            + normal.bytes()
            + (col_ptr.len() * 8
                + row_idx.len() * 4
                + column_coefs.len() * 8
                + dof * 9
                + touched.capacity() * 4) as u64;
        (normal, bytes)
    }

    fn bytes(&self) -> u64 {
        (self.row_ptr.capacity() * 8
            + self.cols.capacity() * 4
            + self.coefs.capacity() * 8
            + (self.rhs.capacity() + self.diag.capacity()) * 8) as u64
    }

    pub(crate) fn apply(&self, x: &[f64], out: &mut [f64]) {
        out.par_iter_mut()
            .enumerate()
            .with_min_len(PAR_MIN_LEN)
            .for_each(|(i, value)| {
                *value = (self.row_ptr[i]..self.row_ptr[i + 1])
                    .map(|k| self.coefs[k] * x[self.cols[k] as usize])
                    .sum();
            });
    }
}

impl SparseProblem {
    /// Solve using explicit weighted normal matrices.
    pub(crate) fn solve_assembled(
        mut self,
        settings: &Settings,
    ) -> Result<(Vec<f64>, SolveReport), CoreError> {
        if self.n_bounds() != 0 {
            return self.solve_admm(settings, true);
        }
        if settings.precision != Precision::F64 {
            return Err(CoreError::Unsupported {
                setting: "precision".into(),
            });
        }
        if self.n_rows() == 0 {
            return Err(CoreError::NoConstraints);
        }
        let (normal, assembly_bytes) = AssembledNormal::from_problem(&self);
        let peak_bytes = assembly_bytes.max(normal.bytes() + (self.dof * 8 * 4) as u64);
        // The stop rule of `solve`: `rtol` and `atol` apply when they are given.
        let b_norm = normal.rhs.iter().map(|v| v * v).sum::<f64>().sqrt();
        let limit = stop_limit(settings, b_norm)?;
        let start = self.start.take();
        let warnings = std::mem::take(&mut self.warnings);
        drop(self);

        let cg = conjugate_gradient_preconditioned(
            |x, out| normal.apply(x, out),
            |r, out| jacobi(&normal.diag, r, out),
            &normal.rhs,
            start,
            settings.max_iter,
            limit,
        );
        let report = SolveReport {
            converged: cg.converged,
            iterations: cg.iterations,
            residual: cg.residual_norm,
            max_violation: 0.0,
            peak_bytes,
            warnings,
            dropped: Vec::new(),
        };
        Ok((cg.x, report))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sparse::NormalOperator;

    #[test]
    fn assembled_matches_implicit_weighted_system_with_ridge_and_warm_start() {
        let mut problem = SparseProblem::new(3).unwrap();
        problem
            .add_rows(
                "test",
                3,
                &[0, 1, 0, 0, 1, 2, 1, 2, 2],
                &[2.0, 1.0, -1.0, -1.0, 1.0, 2.0, 1.0, 1.0, -3.0],
                &[1.0, 2.0, 3.0],
                &[2.0, 0.5, 1.5],
            )
            .unwrap();
        problem.set_ridge_factor(0.3).unwrap();
        problem.set_start(&[0.2, -0.3, 0.8]).unwrap();

        let implicit = NormalOperator::from_problem(&problem);
        let (assembled, _) = AssembledNormal::from_problem(&problem);
        let mut expected = [0.0; 3];
        let mut actual = [0.0; 3];
        implicit.apply(&[2.0, -1.0, 1.0], &mut expected);
        assembled.apply(&[2.0, -1.0, 1.0], &mut actual);
        for (actual, expected) in actual.iter().zip(expected) {
            assert!((actual - expected).abs() < 1e-12);
        }
        assert_eq!(assembled.rhs, implicit.rhs());
        assert_eq!(assembled.diag, implicit.diag());

        let (reference, reference_report) = problem.clone().solve(&Settings::default()).unwrap();
        let (solution, report) = problem.solve_assembled(&Settings::default()).unwrap();
        assert!(reference_report.converged && report.converged);
        for (actual, expected) in solution.iter().zip(reference) {
            assert!((actual - expected).abs() < 1e-12);
        }
    }

    /// A P2 mesh of five tetrahedra: the problem has the regularisation rows and one value
    /// row for each node.
    fn p2_problem() -> SparseProblem {
        use crate::mesh_method::regularise::regularisation_rows;
        use crate::mesh_method::rows::MeshSettings;
        use crate::mesh_method::view::MeshView;
        use loop_common_core::mesh::{Orientation, TetraSupport};
        use std::sync::Arc;

        let mut nodes = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
        ];
        let apices = [
            [1.0, 1.0, 1.0],
            [-1.0, 0.3, 0.3],
            [0.3, -1.0, 0.3],
            [0.3, 0.3, -1.0],
        ];
        let faces = [[3, 2, 1], [0, 2, 3], [0, 3, 1], [0, 1, 2]];
        let mut elements = vec![0, 1, 2, 3];
        for (apex, face) in apices.into_iter().zip(faces) {
            elements.push(nodes.len() as u32);
            elements.extend(face);
            nodes.push(apex);
        }
        let mesh =
            TetraSupport::new_p2_from_p1(nodes, elements, None, Orientation::Any, None).unwrap();
        let view = MeshView::new(Arc::new(mesh));
        let n = view.n_nodes();
        let mut problem = SparseProblem::new(n).unwrap();
        for b in regularisation_rows(&view, &MeshSettings::default()) {
            problem
                .add_rows(&b.name, b.width, &b.cols, &b.coefs, &b.rhs, &b.weights)
                .unwrap();
        }
        let cols: Vec<usize> = (0..n).collect();
        let rhs: Vec<f64> = (0..n)
            .map(|i| {
                let [x, y, z] = view.node(i);
                1.0 + x - 2.0 * y + 0.5 * z + x * y + 0.3 * z * z
            })
            .collect();
        problem
            .add_rows("value", 1, &cols, &vec![1.0; n], &rhs, &vec![1.0; n])
            .unwrap();
        problem
    }

    #[test]
    fn assembled_and_implicit_p2_give_the_same_iterations() {
        let problem = p2_problem();
        let (reference, reference_report) = problem.clone().solve(&Settings::default()).unwrap();
        let (solution, report) = problem.solve_assembled(&Settings::default()).unwrap();
        assert!(reference_report.converged && report.converged);
        let largest = solution
            .iter()
            .zip(&reference)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f64::max);
        eprintln!(
            "iterations implicit={} assembled={} largest difference={:e}",
            reference_report.iterations, report.iterations, largest
        );
        assert_eq!(report.iterations, reference_report.iterations);
        assert!(largest < 1e-10, "largest difference {largest:e}");
    }
}
