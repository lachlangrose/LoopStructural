//! Observation rows of a mesh method.
//!
//! Observation points and vectors are in the local frame of the support.

use super::rows::{Assembly, Row, block, contract, par_map, strike_dip};
use super::view::MeshView;
use crate::interpolator::interface_tie_scale;
use loop_common_core::mesh::{NO_ELEMENT, Order};
use loop_common_core::observation::{Observation, ObservationKind};
use loop_common_core::support_rules::drop_report;
use std::collections::HashMap;

/// A point in the mesh: its index in the observation, its element and its barycentric
/// coordinates.
#[derive(Clone, Copy)]
struct Point {
    i: usize,
    e: usize,
    bary: [f64; 4],
}

/// Add the rows of a value, gradient, normal, tangent or interface observation to `asm`.
///
/// A point outside the mesh, or with a value, vector or weight that is not finite, has no
/// row. `asm.dropped` counts these points. The bound kinds add nothing here.
pub(crate) fn observation_rows(v: &MeshView, o: &Observation, asm: &mut Assembly) {
    let n = v.width();
    match o {
        Observation::Value {
            points,
            values,
            weights,
        } => {
            let kept = locate(v, points, asm, o.kind(), |i| {
                values[i].is_finite() && weights[i].is_finite()
            });
            let rows = par_map(kept.len(), |k| {
                let Point { i, e, bary } = kept[k];
                Row::new(
                    &[(v.element(e), &v.shape(bary)[..n])],
                    values[i],
                    weights[i],
                )
            });
            asm.blocks.extend(block("value", n, rows));
        }
        Observation::Gradient {
            points,
            vectors,
            weights,
        } => {
            let kept = locate(v, points, asm, o.kind(), |i| {
                finite_vector(vectors, i) && weights[i].is_finite()
            });
            let items = par_map(kept.len(), |k| {
                let Point { i, e, bary } = kept[k];
                let d = v.shape_gradients(e, bary);
                let (s, t) = strike_dip(vector(vectors, i));
                (e, contract(&d, s, n), contract(&d, t, n), weights[i])
            });
            // All strike rows, then all dip rows.
            let strike = items
                .iter()
                .map(|(e, a, _, w)| Row::new(&[(v.element(*e), &a[..n])], 0.0, *w));
            let dip = items
                .iter()
                .map(|(e, _, a, w)| Row::new(&[(v.element(*e), &a[..n])], 0.0, *w));
            asm.blocks.extend(block("gradient", n, strike.chain(dip)));
        }
        Observation::Normal {
            points,
            vectors,
            weights,
        } => {
            let kept = locate(v, points, asm, o.kind(), |i| {
                finite_vector(vectors, i) && weights[i].is_finite()
            });
            let items = par_map(kept.len(), |k| v.shape_gradients(kept[k].e, kept[k].bary));
            let rows = kept
                .iter()
                .zip(&items)
                .flat_map(|(&Point { i, e, .. }, d)| {
                    (0..3).map(move |c| {
                        let a: [f64; 10] = std::array::from_fn(|k| d[k][c]);
                        Row::new(&[(v.element(e), &a[..n])], vectors[3 * i + c], weights[i])
                    })
                });
            asm.blocks.extend(block("norm", n, rows));
        }
        Observation::Tangent {
            points,
            vectors,
            weights,
            element_weighted,
        } => {
            let kept = locate(v, points, asm, o.kind(), |i| {
                finite_vector(vectors, i) && weights[i].is_finite()
            });
            let rows = par_map(kept.len(), |k| {
                let Point { i, e, bary } = kept[k];
                let mut t = vector(vectors, i);
                let mut w = weights[i];
                // P1 uses a unit vector. The orthogonal rows of a frame have the volume factor.
                if v.order() == Order::P1 {
                    let length = t.iter().map(|x| x * x).sum::<f64>().sqrt();
                    if length > 0.0 {
                        t = t.map(|x| x / length);
                    }
                }
                if *element_weighted {
                    w *= v.volume_factor(e);
                }
                let a = contract(&v.shape_gradients(e, bary), t, n);
                Row::new(&[(v.element(e), &a[..n])], 0.0, w)
            });
            asm.blocks.extend(block("tangent", n, rows));
        }
        Observation::Interface {
            points,
            ids,
            weight,
        } => {
            let kept = locate(v, points, asm, o.kind(), |i| {
                !ids[i].is_nan() && weight.is_finite()
            });
            // The groups are in the sequence of their first point.
            let mut index = HashMap::new();
            let mut groups: Vec<Vec<Point>> = vec![];
            for p in kept {
                let g = *index.entry(ids[p.i].to_bits()).or_insert(groups.len());
                if g == groups.len() {
                    groups.push(vec![]);
                }
                groups[g].push(p);
            }
            let rows = groups.iter().flat_map(|group| {
                let first = group[0];
                let minus = v.shape(first.bary).map(|x| -x);
                let weight = *weight * interface_tie_scale(group.len());
                group[1..].iter().map(move |p| {
                    Row::new(
                        &[
                            (v.element(p.e), &v.shape(p.bary)[..n]),
                            (v.element(first.e), &minus[..n]),
                        ],
                        0.0,
                        weight,
                    )
                })
            });
            asm.blocks.extend(block("interface", 2 * n, rows));
        }
        Observation::ValueBound { .. } | Observation::PairBound { .. } => {}
    }
}

/// Return vector `i` of an array of 3 values for each point.
fn vector(vectors: &[f64], i: usize) -> [f64; 3] {
    std::array::from_fn(|c| vectors[3 * i + c])
}

fn finite_vector(vectors: &[f64], i: usize) -> bool {
    vector(vectors, i).iter().all(|x| x.is_finite())
}

/// Locate all points. Return those in the mesh for which `finite` is true, and count the
/// others in `asm.dropped` with the kind `kind`.
fn locate(
    v: &MeshView,
    points: &[f64],
    asm: &mut Assembly,
    kind: ObservationKind,
    finite: impl Fn(usize) -> bool,
) -> Vec<Point> {
    let found = v.locate_batch(points);
    let kept: Vec<Point> = (0..found.element.len())
        .filter(|&i| found.element[i] != NO_ELEMENT && finite(i))
        .map(|i| Point {
            i,
            e: found.element[i] as usize,
            bary: found.bary[i],
        })
        .collect();
    asm.dropped
        .extend(drop_report(kind, found.element.len() - kept.len()));
    kept
}

#[cfg(test)]
mod tests {
    use super::super::rows::{RowBlock, strike_dip};
    use super::*;
    use loop_common_core::mesh::{Order, Orientation, TetraSupport};
    use loop_common_core::report::DroppedCount;
    use loop_common_core::transform::RigidTransform;
    use std::sync::Arc;

    const A: [f64; 3] = [0.1, 0.2, 0.3];
    const B: [f64; 3] = [0.3, 0.1, 0.2];
    const C: [f64; 3] = [0.2, 0.2, 0.1];
    const D: [f64; 3] = [0.5, 0.2, 0.1];
    const OUT: [f64; 3] = [5.0, 5.0, 5.0];
    const G: [f64; 3] = [2.0, 3.0, 4.0];

    /// One tetrahedron with the corners 0, 2x, 2y, 2z. Its volume is 4/3.
    fn view(order: Order, frame: Option<RigidTransform>) -> MeshView {
        let nodes = vec![
            [0.0, 0.0, 0.0],
            [2.0, 0.0, 0.0],
            [0.0, 2.0, 0.0],
            [0.0, 0.0, 2.0],
        ];
        let elements = vec![0, 1, 2, 3];
        let mesh = match order {
            Order::P1 => TetraSupport::new(order, nodes, elements, None, Orientation::Any, frame),
            Order::P2 => {
                TetraSupport::new_p2_from_p1(nodes, elements, None, Orientation::Any, frame)
            }
        };
        MeshView::new(Arc::new(mesh.unwrap()))
    }

    fn frame() -> RigidTransform {
        let turn = [[0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
        RigidTransform::new([10.0, 20.0, 30.0], turn).unwrap()
    }

    fn assemble(v: &MeshView, o: Observation) -> Assembly {
        let mut asm = Assembly::default();
        observation_rows(v, &o, &mut asm);
        asm
    }

    fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }

    /// The linear field `1 + G . p`.
    fn field(p: [f64; 3]) -> f64 {
        1.0 + dot(G, p)
    }

    /// Apply each row of `b` to the node values of `field`.
    fn apply(v: &MeshView, b: &RowBlock) -> Vec<f64> {
        b.cols
            .chunks_exact(b.width)
            .zip(b.coefs.chunks_exact(b.width))
            .map(|(cols, coefs)| {
                cols.iter()
                    .zip(coefs)
                    .map(|(&c, a)| a * field(v.node(c)))
                    .sum()
            })
            .collect()
    }

    fn close(a: &[f64], b: &[f64]) {
        assert_eq!(a.len(), b.len(), "{a:?} and {b:?}");
        assert!(
            a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-12),
            "{a:?} and {b:?}"
        );
    }

    fn dropped(constraint: ObservationKind, count: usize) -> Vec<DroppedCount> {
        vec![DroppedCount {
            constraint: constraint.into(),
            count,
        }]
    }

    #[test]
    fn value_rows_interpolate_the_value() {
        for order in [Order::P1, Order::P2] {
            let v = view(order, None);
            let asm = assemble(
                &v,
                Observation::Value {
                    points: [A, OUT, B, C, C].concat(),
                    values: vec![7.0, 1.0, 8.0, f64::NAN, 1.0],
                    weights: vec![0.5, 1.0, 2.0, 1.0, f64::INFINITY],
                },
            );
            let b = &asm.blocks[0];
            assert_eq!((b.name.as_str(), b.width), ("value", v.width()));
            close(&apply(&v, b), &[field(A), field(B)]);
            assert_eq!(b.rhs, [7.0, 8.0]);
            assert_eq!(b.weights, [0.5, 2.0]);
            assert_eq!(asm.dropped, dropped(ObservationKind::Value, 3));
        }
    }

    #[test]
    fn gradient_rows_are_all_strike_rows_then_all_dip_rows() {
        // The frame has no effect: points and vectors are local.
        for (order, frame) in [(Order::P1, None), (Order::P2, Some(frame()))] {
            let v = view(order, frame);
            let vectors = [[1.0, 0.0, 0.0], [0.0, 1.0, 1.0]];
            let asm = assemble(
                &v,
                Observation::Gradient {
                    points: [A, B, OUT, C].concat(),
                    vectors: [vectors[0], vectors[1], G, [f64::NAN, 0.0, 1.0]].concat(),
                    weights: vec![0.5, 2.0, 1.0, 1.0],
                },
            );
            let b = &asm.blocks[0];
            assert_eq!((b.name.as_str(), b.width), ("gradient", v.width()));
            let (s0, d0) = strike_dip(vectors[0]);
            let (s1, d1) = strike_dip(vectors[1]);
            close(&apply(&v, b), &[s0, s1, d0, d1].map(|t| dot(t, G)));
            assert_eq!(b.rhs, [0.0; 4]);
            assert_eq!(b.weights, [0.5, 2.0, 0.5, 2.0]);
            assert_eq!(asm.dropped, dropped(ObservationKind::Gradient, 2));
        }
    }

    #[test]
    fn normal_rows_are_one_row_for_each_axis() {
        for (order, frame) in [(Order::P1, Some(frame())), (Order::P2, None)] {
            let v = view(order, frame);
            let asm = assemble(
                &v,
                Observation::Normal {
                    points: [A, OUT, B].concat(),
                    vectors: [[1.0, 2.0, 3.0], G, [4.0, 5.0, 6.0]].concat(),
                    weights: vec![0.5, 1.0, 2.0],
                },
            );
            let b = &asm.blocks[0];
            assert_eq!((b.name.as_str(), b.width), ("norm", v.width()));
            close(&apply(&v, b), &[G, G].concat());
            assert_eq!(b.rhs, [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
            assert_eq!(b.weights, [0.5, 0.5, 0.5, 2.0, 2.0, 2.0]);
            assert_eq!(asm.dropped, dropped(ObservationKind::Normal, 1));
        }
    }

    #[test]
    fn tangent_rows_use_a_unit_vector_on_p1_only_and_the_volume_factor_if_element_weighted() {
        let t = [0.0, 3.0, 4.0];
        for (order, length) in [(Order::P1, 5.0), (Order::P2, 1.0)] {
            let v = view(order, Some(frame()));
            for element_weighted in [false, true] {
                let asm = assemble(
                    &v,
                    Observation::Tangent {
                        points: [A, OUT].concat(),
                        vectors: [t, t].concat(),
                        weights: vec![0.5, 1.0],
                        element_weighted,
                    },
                );
                let b = &asm.blocks[0];
                assert_eq!((b.name.as_str(), b.width), ("tangent", v.width()));
                close(&apply(&v, b), &[dot(t, G) / length]);
                assert_eq!(b.rhs, [0.0]);
                let factor = if element_weighted {
                    v.volume_factor(0)
                } else {
                    1.0
                };
                close(&b.weights, &[0.5 * factor]);
                assert_eq!(asm.dropped, dropped(ObservationKind::Tangent, 1));
            }
        }
    }

    #[test]
    fn interface_rows_compare_each_point_with_the_first_of_its_group() {
        for order in [Order::P1, Order::P2] {
            let v = view(order, None);
            // Group 2: points 1 (outside), 2, 4 and 6. Group 1: points 3 and 5.
            // Point 0 has no id. Point 7 is a group of 1 point.
            let asm = assemble(
                &v,
                Observation::Interface {
                    points: [A, OUT, A, B, C, D, B, C].concat(),
                    ids: vec![f64::NAN, 2.0, 2.0, 1.0, 2.0, 1.0, 2.0, 3.0],
                    weight: 0.5,
                },
            );
            let b = &asm.blocks[0];
            assert_eq!((b.name.as_str(), b.width), ("interface", 2 * v.width()));
            let diff = |p: [f64; 3], q: [f64; 3]| field(p) - field(q);
            close(&apply(&v, b), &[diff(C, A), diff(B, A), diff(D, B)]);
            assert_eq!(b.rhs, [0.0; 3]);
            // Group 2 has 3 points inside. Group 1 has 2 points, which is one pair.
            let w = 0.5 * 3.0_f64.sqrt();
            assert_eq!(b.weights, [w, w, 0.5]);
            assert_eq!(asm.dropped, dropped(ObservationKind::Interface, 2));
        }
    }

    #[test]
    fn no_row_gives_no_block() {
        let asm = assemble(
            &view(Order::P1, None),
            Observation::Interface {
                points: A.to_vec(),
                ids: vec![1.0],
                weight: 1.0,
            },
        );
        assert!(asm.blocks.is_empty() && asm.dropped.is_empty());
    }
}
