//! Regularisation rows of a mesh method.

use super::rows::{MeshSettings, Row, RowBlock, block, contract, par_map};
use super::view::{FaceSamples, MeshView};
use loop_common_core::mesh::Order;

/// Make the row "jump of the gradient along `nv` is 0" for the point `bary_a` of the element
/// `a`, which is the point `bary_b` of the element `b`.
fn jump_row(
    v: &MeshView,
    [a, b]: [u32; 2],
    bary_a: [f64; 4],
    bary_b: [f64; 4],
    nv: [f64; 3],
    w: f64,
) -> Row {
    let (a, b) = (a as usize, b as usize);
    let n = v.width();
    let ca = contract(&v.shape_gradients(a, bary_a), nv, n);
    let cb = contract(&v.shape_gradients(b, bary_b), nv, n).map(|x| -x);
    Row::new(
        &[(v.element(a), &ca[..n]), (v.element(b), &cb[..n])],
        0.0,
        w,
    )
}

/// Return true if all components are finite.
fn finite(v: [f64; 3]) -> bool {
    v.iter().all(|x| x.is_finite())
}

/// Rows that make the gradient of a P1 field continuous across each shared face.
/// `vectors` (one for each face) replace the face normals. A face with a vector that is not
/// finite has no row. None: no row.
pub(crate) fn edge_jumps_p1(
    v: &MeshView,
    w: f64,
    vectors: Option<&[[f64; 3]]>,
    name: &str,
) -> Option<RowBlock> {
    let f = v.faces();
    let rows = par_map(f.pairs.len(), |k| {
        let nv = vectors.map_or(f.normals[k], |x| x[k]);
        finite(nv).then(|| {
            let w = w * v.area_factor(k);
            jump_row(v, f.pairs[k], [0.25; 4], [0.25; 4], nv, w)
        })
    });
    block(name, 2 * v.width(), rows.into_iter().flatten())
}

/// Rows that make the gradient of a P2 field continuous at the sample points of each shared
/// face. There is one block `"{name} cp{i}"` for each sample point `i`.
/// `vectors` (one for each sample, in the order of `fs`) replace the face normals. A sample
/// with a vector that is not finite has no row.
pub(crate) fn edge_jumps_p2(
    v: &MeshView,
    fs: &FaceSamples,
    w: f64,
    vectors: Option<&[[f64; 3]]>,
    name: &str,
) -> Vec<RowBlock> {
    let f = v.faces();
    (0..fs.q)
        .filter_map(|i| {
            let rows = par_map(f.pairs.len(), |k| {
                let p = k * fs.q + i;
                let nv = vectors.map_or(f.normals[k], |x| x[p]);
                let (a, b) = (fs.bary_a[p], fs.bary_b[p]);
                finite(nv).then(|| {
                    let w = w * fs.weight_at(p) * v.area_factor(k);
                    jump_row(v, f.pairs[k], a, b, nv, w)
                })
            });
            let name = format!("{name} cp{i}");
            block(&name, 2 * v.width(), rows.into_iter().flatten())
        })
        .collect()
}

/// Rows that make each second derivative component of a P2 field small. Only the elements
/// with 4 neighbours have rows. There is one block for each component
/// `[xx, xy, xz, yy, yz, zz]`.
pub(crate) fn steepness(v: &MeshView, w: f64) -> Vec<RowBlock> {
    let inner: Vec<usize> = (0..v.n_elements())
        .filter(|&e| v.n_shared_faces(e) == 4)
        .collect();
    let d2 = par_map(inner.len(), |k| v.shape_d2(inner[k]));
    (0..6)
        .filter_map(|i| {
            let rows = inner
                .iter()
                .zip(&d2)
                .map(|(&e, d)| Row::new(&[(v.element(e), &d[i])], 0.0, w * v.volume_factor(e)));
            block(&format!("gradsteepness_{i}"), v.width(), rows)
        })
        .collect()
}

/// All regularisation rows of a mesh. No rows if `cfg.regularisation` is not more than 0.
pub(crate) fn regularisation_rows(v: &MeshView, cfg: &MeshSettings) -> Vec<RowBlock> {
    let w = cfg.regularisation;
    if w <= 0.0 {
        return vec![];
    }
    match v.order() {
        Order::P1 => edge_jumps_p1(v, w, None, "edge jump").into_iter().collect(),
        Order::P2 => {
            let fs = v.face_samples();
            let mut blocks = edge_jumps_p2(v, &fs, w, None, "shared element jump");
            blocks.extend(steepness(v, cfg.steepness_weight));
            blocks
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use loop_common_core::mesh::{Orientation, TetraSupport};
    use std::sync::Arc;

    /// A central tetrahedron, with a neighbour on each of the first `outer` faces.
    fn view(order: Order, outer: usize) -> MeshView {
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
        for (apex, face) in apices.into_iter().zip(faces).take(outer) {
            elements.push(nodes.len() as u32);
            elements.extend(face);
            nodes.push(apex);
        }
        let mesh = match order {
            Order::P1 => TetraSupport::new(order, nodes, elements, None, Orientation::Any, None),
            Order::P2 => {
                TetraSupport::new_p2_from_p1(nodes, elements, None, Orientation::Any, None)
            }
        };
        MeshView::new(Arc::new(mesh.unwrap()))
    }

    fn field(v: &MeshView, f: impl Fn([f64; 3]) -> f64) -> Vec<f64> {
        (0..v.n_nodes()).map(|i| f(v.node(i))).collect()
    }

    /// Return `a . u` of each row.
    fn apply(b: &RowBlock, u: &[f64]) -> Vec<f64> {
        b.cols
            .chunks_exact(b.width)
            .zip(b.coefs.chunks_exact(b.width))
            .map(|(c, a)| c.iter().zip(a).map(|(&c, a)| a * u[c]).sum())
            .collect()
    }

    fn linear([x, y, z]: [f64; 3]) -> f64 {
        1.0 + 2.0 * x - 3.0 * y + 4.0 * z
    }

    fn quadratic([x, y, z]: [f64; 3]) -> f64 {
        linear([x, y, z])
            + 3.0 * x * x
            + 5.0 * x * y
            + 7.0 * x * z
            + 11.0 * y * y
            + 13.0 * y * z
            + 17.0 * z * z
    }

    fn assert_near(values: &[f64], expected: f64) {
        assert!(!values.is_empty());
        for v in values {
            assert!((v - expected).abs() < 1e-10, "{v} is not {expected}");
        }
    }

    #[test]
    fn p1_jump_of_a_linear_field_is_zero() {
        let v = view(Order::P1, 1);
        let b = edge_jumps_p1(&v, 0.1, None, "edge jump").unwrap();
        assert_eq!((b.name.as_str(), b.width), ("edge jump", 8));
        assert_eq!(
            (&b.rhs, &b.weights),
            (&vec![0.0], &vec![0.1 * v.area_factor(0)])
        );
        assert_near(&apply(&b, &field(&v, linear)), 0.0);
        // A field with a kink at the face has a jump.
        let kink = field(&v, |p| (p[0] + p[1] + p[2] - 1.0).max(0.0));
        assert!(apply(&b, &kink)[0].abs() > 0.1);
        // Given vectors replace the face normals.
        let zero = edge_jumps_p1(&v, 0.1, Some(&[[0.0; 3]]), "edge jump").unwrap();
        assert!(zero.coefs.iter().all(|&a| a == 0.0));
    }

    #[test]
    fn mesh_with_no_shared_face_has_no_rows() {
        let cfg = MeshSettings::default();
        assert!(regularisation_rows(&view(Order::P1, 0), &cfg).is_empty());
        assert!(regularisation_rows(&view(Order::P2, 0), &cfg).is_empty());
    }

    #[test]
    fn p2_jumps_of_a_quadratic_field_are_zero() {
        let v = view(Order::P2, 1);
        let fs = v.face_samples();
        let blocks = edge_jumps_p2(&v, &fs, 0.1, None, "shared element jump");
        assert_eq!(blocks.len(), 3);
        let u = field(&v, quadratic);
        for (i, b) in blocks.iter().enumerate() {
            assert_eq!(b.name, format!("shared element jump cp{i}"));
            assert_eq!(
                (b.width, &b.weights),
                (20, &vec![0.1 / 6.0 * v.area_factor(0)])
            );
            assert_near(&apply(b, &u), 0.0);
        }
        // Given vectors replace the face normals, one for each sample.
        let vectors = [[0.0; 3], [1.0, 0.0, 0.0], [0.0; 3]];
        let blocks = edge_jumps_p2(&v, &fs, 0.1, Some(&vectors), "a");
        let used: Vec<bool> = blocks
            .iter()
            .map(|b| b.coefs.iter().any(|&a| a != 0.0))
            .collect();
        assert_eq!(used, [false, true, false]);
    }

    #[test]
    fn steepness_gives_the_second_derivatives_of_the_inner_elements() {
        assert!(steepness(&view(Order::P2, 3), 0.01).is_empty());
        let v = view(Order::P2, 4);
        let blocks = steepness(&v, 0.01);
        assert_eq!(blocks.len(), 6);
        let u = field(&v, quadratic);
        let expected = [6.0, 5.0, 7.0, 22.0, 13.0, 34.0];
        for (i, (b, d2)) in blocks.iter().zip(expected).enumerate() {
            assert_eq!(b.name, format!("gradsteepness_{i}"));
            assert_eq!(
                (b.width, &b.weights),
                (10, &vec![0.01 * v.volume_factor(0)])
            );
            assert_eq!(b.rhs, [0.0]);
            assert_near(&apply(b, &u), d2);
        }
    }

    #[test]
    fn regularisation_rows_follow_the_order_and_the_settings() {
        let names = |v: &MeshView, cfg: &MeshSettings| -> Vec<String> {
            regularisation_rows(v, cfg)
                .into_iter()
                .map(|b| b.name)
                .collect()
        };
        let mut cfg = MeshSettings::default();
        assert_eq!(names(&view(Order::P1, 4), &cfg), ["edge jump"]);
        let p2 = view(Order::P2, 4);
        let blocks = regularisation_rows(&p2, &cfg);
        assert_eq!(blocks.len(), 9);
        assert_eq!(blocks[0].name, "shared element jump cp0");
        let areas: Vec<f64> = (0..4).map(|k| 0.1 / 6.0 * p2.area_factor(k)).collect();
        assert_eq!(blocks[0].weights, areas);
        assert_eq!(blocks[3].name, "gradsteepness_0");
        assert_eq!(blocks[3].weights, [0.01 * p2.volume_factor(0)]);
        cfg.regularisation = 0.0;
        assert!(names(&p2, &cfg).is_empty());
    }
}
