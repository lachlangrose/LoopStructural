//! Support constraint rows of a mesh method.
//!
//! The evaluators take world points and give world vectors. The rows use local vectors.
//! A location with a result that is not finite has no row. `asm.dropped` counts these
//! locations.

use crate::CoreError;

use super::regularise::{edge_jumps_p1, edge_jumps_p2};
use super::rows::{Assembly, MeshSettings, Row, SampleRule, block, contract, par_map};
use super::view::MeshView;
use loop_common_core::evaluate::{RegionEvaluator, ScalarEvaluator, VectorEvaluator};
use loop_common_core::mesh::Order;
use loop_common_core::support_constraint::{SupportConstraint, SupportConstraintKind};
use loop_common_core::support_rules::{drop_report, finite_locations};

/// Start of the names of the blocks of the directional regularisation. These blocks are not
/// data.
pub(crate) const DIRECTIONAL_BLOCK: &str = "directional regularisation";

/// Barycentric coordinate of the 3 far corners of a `gauss4` point.
const GAUSS_A: f64 = 0.138_196_601_125_010_5;
/// Barycentric coordinate of the near corner of a `gauss4` point.
const GAUSS_B: f64 = 0.585_410_196_624_968_5;

/// Add the rows of a support constraint to `asm`.
pub(crate) fn support_rows(
    v: &MeshView,
    cfg: &MeshSettings,
    c: &SupportConstraint,
    asm: &mut Assembly,
) -> Result<(), CoreError> {
    match c {
        SupportConstraint::FixedValues {
            reference,
            scale,
            region,
            weight,
        } => fixed_values(v, &**reference, *scale, &**region, *weight, asm),
        SupportConstraint::GradientOrthogonal { vectors, weight } => {
            // The row is "gradient . t = 0".
            let target = |t: [f64; 3]| finite(t).then_some((t, 0.0));
            let kind = c.kind();
            gradient_rows(v, cfg, &**vectors, *weight, kind, target, asm)
        }
        SupportConstraint::GradientNorm { vectors, weight } => {
            // The row is "gradient . t / |t| = |t|".
            let target = |t: [f64; 3]| {
                let length = t.iter().map(|x| x * x).sum::<f64>().sqrt();
                (length.is_finite() && length > 0.0).then(|| (t.map(|x| x / length), length))
            };
            let kind = c.kind();
            gradient_rows(v, cfg, &**vectors, *weight, kind, target, asm)
        }
        SupportConstraint::DirectionalRegularisation { directions, weight } => {
            directional_rows(v, &**directions, *weight, asm)
        }
    }
}

/// Return true if all components are finite.
fn finite(v: [f64; 3]) -> bool {
    v.iter().all(|x| x.is_finite())
}

/// Return the world positions of the local points, flat.
fn world_points(v: &MeshView, local: &[[f64; 3]]) -> Vec<f64> {
    par_map(local.len(), |i| v.to_world(local[i])).into_flattened()
}

/// Return the local vectors of `vectors` at the local points `local`.
fn local_vectors(
    v: &MeshView,
    vectors: &dyn VectorEvaluator,
    local: &[[f64; 3]],
) -> Result<Vec<[f64; 3]>, CoreError> {
    Ok(vectors
        .try_vectors(&world_points(v, local))?
        .as_chunks::<3>()
        .0
        .iter()
        .map(|&x| v.vector_to_local(x))
        .collect())
}

/// Add the rows "node value = reference * scale" for the nodes in the region. A node outside
/// the region has no row and is not counted.
fn fixed_values(
    v: &MeshView,
    reference: &dyn ScalarEvaluator,
    scale: f64,
    region: &dyn RegionEvaluator,
    weight: f64,
    asm: &mut Assembly,
) -> Result<(), CoreError> {
    let nodes: Vec<[f64; 3]> = par_map(v.n_nodes(), |i| v.node(i));
    let world = world_points(v, &nodes);
    let inside: Vec<usize> = region
        .try_contains(&world)?
        .iter()
        .enumerate()
        .filter_map(|(i, &b)| b.then_some(i))
        .collect();
    let kept_world: Vec<f64> = inside
        .iter()
        .flat_map(|&i| world[3 * i..3 * i + 3].iter().copied())
        .collect();
    let values: Vec<f64> = reference
        .try_values(&kept_world)?
        .iter()
        .map(|x| x * scale)
        .collect();
    let (kept, dropped) = finite_locations(&values);
    let rows = kept
        .iter()
        .map(|&k| Row::new(&[(&[inside[k] as u32], &[1.0])], values[k], weight));
    asm.blocks.extend(block("fixed_values", 1, rows));
    asm.dropped
        .extend(drop_report(SupportConstraintKind::FixedValues, dropped));
    Ok(())
}

/// Add one row on the gradient for each sample point of each element. `target` gives the
/// direction and the right side of the row from the local vector, or None to drop the point.
/// A PLI method has one sample point, at the centre.
/// Each row has the volume factor of its element (spec 025 FR-021).
fn gradient_rows(
    v: &MeshView,
    cfg: &MeshSettings,
    vectors: &dyn VectorEvaluator,
    weight: f64,
    kind: SupportConstraintKind,
    target: impl Fn([f64; 3]) -> Option<([f64; 3], f64)> + Sync + Send,
    asm: &mut Assembly,
) -> Result<(), CoreError> {
    // (barycentric coordinates, square root of the rule weight)
    let rule: Vec<([f64; 4], f64)> = match (v.order(), cfg.sample_rule) {
        (Order::P2, SampleRule::Gauss4) => (0..4)
            .map(|i| {
                let bary = std::array::from_fn(|c| if c == i { GAUSS_B } else { GAUSS_A });
                (bary, 0.5)
            })
            .collect(),
        _ => vec![([0.25; 4], 1.0)],
    };
    let q = rule.len();
    let points: Vec<[f64; 3]> = par_map(q * v.n_elements(), |p| {
        let (e, bary) = (p / q, rule[p % q].0);
        if q == 1 {
            return v.barycentre(e);
        }
        let x: [[f64; 3]; 4] = std::array::from_fn(|c| v.node(v.element(e)[c] as usize));
        std::array::from_fn(|k| (0..4).map(|c| bary[c] * x[c][k]).sum())
    });
    let t = local_vectors(v, vectors, &points)?;
    let n = v.width();
    let rows = par_map(points.len(), |p| {
        let (e, (bary, factor)) = (p / q, rule[p % q]);
        target(t[p]).map(|(direction, rhs)| {
            let a = contract(&v.shape_gradients(e, bary), direction, n);
            Row::new(
                &[(v.element(e), &a[..n])],
                rhs,
                weight * factor * v.volume_factor(e),
            )
        })
    });
    let dropped = rows.iter().filter(|r| r.is_none()).count();
    asm.blocks
        .extend(block(kind.as_str(), n, rows.into_iter().flatten()));
    asm.dropped.extend(drop_report(kind, dropped));
    Ok(())
}

/// Add the jump rows of the shared faces along the directions. The vectors are not
/// normalised. PLI has one location for each face, P2 has one for each face sample.
fn directional_rows(
    v: &MeshView,
    directions: &dyn VectorEvaluator,
    weight: f64,
    asm: &mut Assembly,
) -> Result<(), CoreError> {
    let name = DIRECTIONAL_BLOCK;
    let t = match v.order() {
        Order::P1 => {
            let t = local_vectors(v, directions, &v.face_centres())?;
            asm.blocks.extend(edge_jumps_p1(v, weight, Some(&t), name));
            t
        }
        Order::P2 => {
            let fs = v.face_samples();
            let t = local_vectors(v, directions, &fs.local)?;
            asm.blocks
                .extend(edge_jumps_p2(v, &fs, weight, Some(&t), name));
            t
        }
    };
    let dropped = t.iter().filter(|&&x| !finite(x)).count();
    asm.dropped.extend(drop_report(
        SupportConstraintKind::DirectionalRegularisation,
        dropped,
    ));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use loop_common_core::mesh::{Orientation, TetraSupport};
    use loop_common_core::report::DroppedCount;
    use std::sync::Arc;

    /// Two tetrahedra with one shared face.
    fn view(order: Order) -> MeshView {
        let nodes = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            [1.0, 1.0, 1.0],
        ];
        let elements = vec![0, 1, 2, 3, 4, 3, 2, 1];
        let mesh = match order {
            Order::P1 => TetraSupport::new(order, nodes, elements, None, Orientation::Any, None),
            Order::P2 => {
                TetraSupport::new_p2_from_p1(nodes, elements, None, Orientation::Any, None)
            }
        };
        MeshView::new(Arc::new(mesh.unwrap()))
    }

    /// NaN at the first point, x at the other points.
    struct FirstIsNan;

    impl VectorEvaluator for FirstIsNan {
        fn vectors(&self, points: &[f64]) -> Vec<f64> {
            let mut t = [1.0, 0.0, 0.0].repeat(points.len() / 3);
            t[1] = f64::NAN;
            t
        }
    }

    /// NaN at all points.
    struct NoValue;

    impl ScalarEvaluator for NoValue {
        fn values(&self, points: &[f64]) -> Vec<f64> {
            vec![f64::NAN; points.len() / 3]
        }
    }

    /// All points.
    struct All;

    impl RegionEvaluator for All {
        fn contains(&self, points: &[f64]) -> Vec<bool> {
            vec![true; points.len() / 3]
        }
    }

    fn rows(v: &MeshView, c: SupportConstraint) -> Assembly {
        let mut asm = Assembly::default();
        support_rows(v, &MeshSettings::default(), &c, &mut asm).unwrap();
        asm
    }

    fn dropped(constraint: SupportConstraintKind, count: usize) -> Vec<DroppedCount> {
        vec![DroppedCount {
            constraint: constraint.into(),
            count,
        }]
    }

    #[test]
    fn a_direction_that_is_not_finite_has_no_row() {
        // (order, locations of the one shared face)
        for (order, n) in [(Order::P1, 1), (Order::P2, 3)] {
            let c = SupportConstraint::DirectionalRegularisation {
                directions: Arc::new(FirstIsNan),
                weight: 1.0,
            };
            let asm = rows(&view(order), c);
            assert_eq!(asm.blocks.iter().map(|b| b.rhs.len()).sum::<usize>(), n - 1);
            for b in &asm.blocks {
                assert!(b.name.starts_with(DIRECTIONAL_BLOCK));
                assert!(b.coefs.iter().all(|a| a.is_finite()));
            }
            assert_eq!(
                asm.dropped,
                dropped(SupportConstraintKind::DirectionalRegularisation, 1)
            );
        }
    }

    #[test]
    fn gradient_norm_drops_a_vector_that_is_not_finite() {
        let c = SupportConstraint::GradientNorm {
            vectors: Arc::new(FirstIsNan),
            weight: 2.0,
        };
        // 2 elements with 4 `gauss4` points each.
        let v = view(Order::P2);
        let asm = rows(&v, c);
        assert_eq!(asm.blocks[0].rhs, [1.0; 7]);
        // The weight is `weight * 0.5 * volume_factor`.
        let expected: Vec<f64> = (0..2)
            .flat_map(|e| std::iter::repeat_n(v.volume_factor(e), 4))
            .skip(1)
            .collect();
        assert_eq!(asm.blocks[0].weights, expected);
        assert_eq!(asm.dropped, dropped(SupportConstraintKind::GradientNorm, 1));
    }

    #[test]
    fn a_reference_that_is_not_finite_is_dropped() {
        let c = SupportConstraint::FixedValues {
            reference: Arc::new(NoValue),
            scale: 2.0,
            region: Arc::new(All),
            weight: 1.0,
        };
        let asm = rows(&view(Order::P1), c);
        assert!(asm.blocks.is_empty());
        assert_eq!(asm.dropped, dropped(SupportConstraintKind::FixedValues, 5));
    }
}
