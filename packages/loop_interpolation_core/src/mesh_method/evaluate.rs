//! Evaluation of the field of a mesh method.
//!
//! All points and results are in the local frame of the support. `u` has one value for each
//! node. A point that is outside the mesh, or that is not finite, gives NaN.
//!
//! The number of values in `points` must be a multiple of 3. These functions return no
//! error: the caller must check the length first. If not, `MeshView::locate_batch` panics.

use super::rows::par_map;
use super::view::MeshView;
use loop_common_core::mesh::{NO_ELEMENT, Order};

/// Return the field value at each point (n values).
pub(crate) fn values(v: &MeshView, u: &[f64], points: &[f64]) -> Vec<f64> {
    at_points(v, points, |e, bary| [dot(v.element(e), u, &v.shape(bary))])
}

/// Return the field gradient at each point (3n values).
pub(crate) fn gradients(v: &MeshView, u: &[f64], points: &[f64]) -> Vec<f64> {
    at_points(v, points, |e, bary| {
        let d = v.shape_gradients(e, bary);
        let nodes = v.element(e);
        std::array::from_fn::<f64, 3, _>(|axis| dot(nodes, u, &d.map(|g| g[axis])))
    })
}

/// Return the second derivatives `[xx, xy, xz, yy, yz, zz]` of the field at each point
/// (6n values). Use this for a P2 mesh only: the caller must check the order.
pub(crate) fn second_derivatives(v: &MeshView, u: &[f64], points: &[f64]) -> Vec<f64> {
    debug_assert!(v.order() == Order::P2, "the mesh must be P2");
    at_points(v, points, |e, _| {
        v.shape_d2(e).map(|d2| dot(v.element(e), u, &d2))
    })
}

/// Sum `coefs[k] * u[nodes[k]]` over the nodes of one element.
fn dot(nodes: &[u32], u: &[f64], coefs: &[f64; 10]) -> f64 {
    nodes
        .iter()
        .zip(coefs)
        .map(|(&n, &a)| a * u[n as usize])
        .sum()
}

/// Locate the points and join the `N` results of `f(element, bary)` for each point.
/// A point with no element gives `N` NaN values.
fn at_points<const N: usize>(
    v: &MeshView,
    points: &[f64],
    f: impl Fn(usize, [f64; 4]) -> [f64; N] + Sync + Send,
) -> Vec<f64> {
    let loc = v.locate_batch(points);
    par_map(loc.element.len(), |i| match loc.element[i] {
        NO_ELEMENT => [f64::NAN; N],
        e => f(e as usize, loc.bary[i]),
    })
    .into_flattened()
}

#[cfg(test)]
mod tests {
    use super::*;
    use loop_common_core::grid::StructuredGrid3D;
    use loop_common_core::mesh::{Order, TetraSupport};
    use loop_common_core::transform::RigidTransform;
    use std::sync::Arc;

    /// Local points in the mesh, not on a node.
    const POINTS: [f64; 9] = [0.3, 0.4, 0.5, 1.7, 0.2, 1.1, 1.25, 1.75, 0.65];

    /// Mesh of 2x2x2 cells over `[0,2]^3`.
    fn view(order: Order, frame: Option<RigidTransform>) -> MeshView {
        let grid = StructuredGrid3D::new([0.0; 3], [3; 3], [1.0; 3]);
        MeshView::new(Arc::new(
            TetraSupport::from_grid(&grid, order, frame).unwrap(),
        ))
    }

    fn field(v: &MeshView, f: impl Fn([f64; 3]) -> f64) -> Vec<f64> {
        (0..v.n_nodes()).map(|i| f(v.node(i))).collect()
    }

    fn linear([x, y, z]: [f64; 3]) -> f64 {
        x + 2.0 * y - z + 0.5
    }

    /// Hessian: xx 2, xy 3, xz 4, yy 10, yz 6, zz 14.
    fn quadratic([x, y, z]: [f64; 3]) -> f64 {
        x * x + 3.0 * x * y + 4.0 * x * z + 5.0 * y * y + 6.0 * y * z + 7.0 * z * z + x
    }

    fn quadratic_gradient([x, y, z]: [f64; 3]) -> [f64; 3] {
        [
            2.0 * x + 3.0 * y + 4.0 * z + 1.0,
            3.0 * x + 10.0 * y + 6.0 * z,
            4.0 * x + 6.0 * y + 14.0 * z,
        ]
    }

    fn assert_close(a: &[f64], b: &[f64]) {
        assert_eq!(a.len(), b.len());
        for (i, (x, y)) in a.iter().zip(b).enumerate() {
            assert!((x - y).abs() < 1e-10, "entry {i}: {x} and {y}");
        }
    }

    fn points() -> &'static [[f64; 3]] {
        POINTS.as_chunks::<3>().0
    }

    #[test]
    fn linear_field_is_exact_on_p1_and_p2() {
        for order in [Order::P1, Order::P2] {
            let v = view(order, None);
            let u = field(&v, linear);
            let expected: Vec<f64> = points().iter().map(|&p| linear(p)).collect();
            assert_close(&values(&v, &u, &POINTS), &expected);
            assert_close(&gradients(&v, &u, &POINTS), &[1.0, 2.0, -1.0].repeat(3));
        }
    }

    #[test]
    fn quadratic_field_is_exact_on_p2() {
        let v = view(Order::P2, None);
        let u = field(&v, quadratic);
        let expected: Vec<f64> = points().iter().map(|&p| quadratic(p)).collect();
        assert_close(&values(&v, &u, &POINTS), &expected);
        let expected: Vec<f64> = points()
            .iter()
            .flat_map(|&p| quadratic_gradient(p))
            .collect();
        assert_close(&gradients(&v, &u, &POINTS), &expected);
        let hessian = [2.0, 3.0, 4.0, 10.0, 6.0, 14.0];
        assert_close(&second_derivatives(&v, &u, &POINTS), &hessian.repeat(3));
    }

    #[test]
    fn second_derivative_of_x_squared() {
        let v = view(Order::P2, None);
        let u = field(&v, |p| p[0] * p[0]);
        let expected = [2.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        assert_close(&second_derivatives(&v, &u, &POINTS[..3]), &expected);
    }

    #[test]
    fn point_outside_or_not_finite_gives_nan() {
        let v = view(Order::P2, None);
        let u = field(&v, linear);
        let p = [9.0, 0.0, 0.0, f64::NAN, 0.5, 0.5, 0.3, 0.4, 0.5];
        for (out, width) in [
            (values(&v, &u, &p), 1),
            (gradients(&v, &u, &p), 3),
            (second_derivatives(&v, &u, &p), 6),
        ] {
            assert_eq!(out.len(), 3 * width);
            assert!(out[..2 * width].iter().all(|x| x.is_nan()), "{out:?}");
            assert!(out[2 * width..].iter().all(|x| x.is_finite()), "{out:?}");
        }
    }

    #[test]
    fn frame_does_not_change_local_results() {
        let turn = [[0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
        let frame = RigidTransform::new([10.0, 20.0, 30.0], turn).unwrap();
        let (plain, turned) = (view(Order::P2, None), view(Order::P2, Some(frame)));
        let u = field(&plain, quadratic);
        for f in [values, gradients, second_derivatives] {
            assert_close(&f(&turned, &u, &POINTS), &f(&plain, &u, &POINTS));
        }
    }
}
