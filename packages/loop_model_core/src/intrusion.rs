//! Intrusion frame and shape functions: the frame of the host field and the signed shape value.

use crate::recipe::IntrusionShape;

type V3 = [f64; 3];

/// Smallest accepted length of the host gradient.
const MIN_GRADIENT: f64 = 1e-12;
/// Smallest accepted part of the direction that is normal to the gradient (relative to the direction).
const MIN_NORMAL_PART: f64 = 1e-6;

/// Frame directions at each node, world frame.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct NodeFrame {
    /// The three frame directions e0, e1 and e2 at each node.
    pub e: [Vec<[f64; 3]>; 3],
    /// Nodes that took the frame of the nearest good node.
    pub filled: usize,
}

/// The frame at the centre and the scale of the host field.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CentreFrame {
    /// The centre of the shape.
    pub centre: [f64; 3],
    /// The frame directions e0, e1 and e2 at the centre.
    pub e: [[f64; 3]; 3],
    /// The host field value at the centre.
    pub host_value: f64,
    /// The length of the host gradient at the centre.
    pub host_norm: f64,
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dist2(a: V3, b: V3) -> f64 {
    dot(
        [a[0] - b[0], a[1] - b[1], a[2] - b[2]],
        [a[0] - b[0], a[1] - b[1], a[2] - b[2]],
    )
}

fn norm(a: V3) -> f64 {
    dot(a, a).sqrt()
}

/// The frame of one gradient and one direction, or None when the gradient or the direction is bad.
fn frame_of(grad: V3, direction: V3) -> Option<[V3; 3]> {
    let g = norm(grad);
    if !g.is_finite() || g < MIN_GRADIENT {
        return None;
    }
    let e0 = grad.map(|x| x / g);
    let along = dot(direction, e0);
    let rest = [
        direction[0] - along * e0[0],
        direction[1] - along * e0[1],
        direction[2] - along * e0[2],
    ];
    let r = norm(rest);
    if !r.is_finite() || r < MIN_NORMAL_PART * norm(direction) {
        return None;
    }
    let e1 = rest.map(|x| x / r);
    Some([e0, e1, cross(e0, e1)])
}

/// Find the frame direction at each node. A bad node takes the frame of the nearest good node.
pub(crate) fn node_frame(
    grads: &[[f64; 3]],
    nodes: &[[f64; 3]],
    direction: [f64; 3],
) -> Result<NodeFrame, String> {
    let frames: Vec<Option<[V3; 3]>> = grads.iter().map(|&g| frame_of(g, direction)).collect();
    let good: Vec<usize> = (0..frames.len()).filter(|&i| frames[i].is_some()).collect();
    if good.is_empty() {
        return Err("no node has a usable host gradient for the intrusion frame".to_string());
    }
    let mut e: [Vec<[f64; 3]>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    let mut filled = 0;
    for (i, frame) in frames.iter().enumerate() {
        let f = match frame {
            Some(f) => *f,
            None => {
                filled += 1;
                let p = nodes[i];
                let nearest = good
                    .iter()
                    .copied()
                    .min_by(|&a, &b| {
                        let da = dist2(nodes[a], p);
                        let db = dist2(nodes[b], p);
                        da.total_cmp(&db)
                    })
                    .expect("good is not empty");
                frames[nearest].expect("the node is good")
            }
        };
        for k in 0..3 {
            e[k].push(f[k]);
        }
    }
    Ok(NodeFrame { e, filled })
}

/// Find the frame at the centre. A bad centre is an error.
pub(crate) fn centre_frame(
    value: f64,
    grad: [f64; 3],
    centre: [f64; 3],
    direction: [f64; 3],
) -> Result<CentreFrame, String> {
    let e = frame_of(grad, direction)
        .ok_or_else(|| "the host gradient at the intrusion centre is not usable".to_string())?;
    Ok(CentreFrame {
        centre,
        e,
        host_value: value,
        host_norm: norm(grad),
    })
}

/// Frame coordinates (world distance) of a point.
pub(crate) fn coords(cf: &CentreFrame, p: [f64; 3], host_value: f64) -> [f64; 3] {
    let d = [
        p[0] - cf.centre[0],
        p[1] - cf.centre[1],
        p[2] - cf.centre[2],
    ];
    // shortcut: coordinates 1 and 2 are straight at the centre, upgrade when sills in folded hosts need it
    [
        (host_value - cf.host_value) / cf.host_norm,
        dot(d, cf.e[1]),
        dot(d, cf.e[2]),
    ]
}

/// Below 0 inside, above 0 outside; roughly a distance in world units.
pub(crate) fn shape_value(shape: &IntrusionShape, c: [f64; 3]) -> f64 {
    match *shape {
        IntrusionShape::Tabular {
            length,
            width,
            thickness,
            ..
        } => {
            let (l, w, t) = (length / 2.0, width / 2.0, thickness / 2.0);
            let rho = ((c[1] / l).powi(2) + (c[2] / w).powi(2)).sqrt();
            (c[0].abs() - t).max((rho - 1.0) * l.min(w))
        }
        IntrusionShape::Ellipsoid {
            radii: [a, b, r], ..
        } => {
            let q = ((c[0] / a).powi(2) + (c[1] / b).powi(2) + (c[2] / r).powi(2)).sqrt();
            (q - 1.0) * a.min(b).min(r)
        }
    }
}

/// The gradient in world coordinates of the shape value at a point, by central difference.
pub(crate) fn shape_gradient(
    shape: &IntrusionShape,
    cf: &CentreFrame,
    p: [f64; 3],
    host_value_at: impl Fn([f64; 3]) -> f64,
    step: f64,
) -> [f64; 3] {
    let value_at = |q: [f64; 3]| shape_value(shape, coords(cf, q, host_value_at(q)));
    let mut g = [0.0; 3];
    for k in 0..3 {
        let mut hi = p;
        let mut lo = p;
        hi[k] += step;
        lo[k] -= step;
        g[k] = (value_at(hi) - value_at(lo)) / (2.0 * step);
    }
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIRECTION: [f64; 3] = [1.0, 0.0, 0.0];

    fn tabular() -> IntrusionShape {
        IntrusionShape::Tabular {
            centre: [0.0, 0.0, 0.0],
            length: 40.0,
            width: 20.0,
            thickness: 6.0,
        }
    }

    fn ellipsoid() -> IntrusionShape {
        IntrusionShape::Ellipsoid {
            centre: [0.0, 0.0, 0.0],
            radii: [3.0, 10.0, 5.0],
        }
    }

    /// A host field h = z with the centre at the origin.
    fn centre_frame_z() -> CentreFrame {
        centre_frame(0.0, [0.0, 0.0, 1.0], [0.0, 0.0, 0.0], DIRECTION).unwrap()
    }

    #[test]
    fn centre_frame_is_orthonormal() {
        let cf = centre_frame(2.0, [0.0, 0.0, 2.0], [1.0, 2.0, 3.0], [1.0, 1.0, 0.0]).unwrap();
        assert_eq!(cf.host_value, 2.0);
        assert!((cf.host_norm - 2.0).abs() < 1e-12);
        assert!((cf.e[0][2] - 1.0).abs() < 1e-12);
        for i in 0..3 {
            assert!((norm(cf.e[i]) - 1.0).abs() < 1e-12);
            for j in (i + 1)..3 {
                assert!(dot(cf.e[i], cf.e[j]).abs() < 1e-12);
            }
        }
        // e1 follows the direction, e2 = e0 x e1.
        assert!(cf.e[1][0] > 0.0 && cf.e[1][1] > 0.0);
        let e2 = cross(cf.e[0], cf.e[1]);
        for (k, v) in e2.iter().enumerate() {
            assert!((v - cf.e[2][k]).abs() < 1e-12);
        }
    }

    #[test]
    fn bad_centre_is_an_error() {
        assert!(centre_frame(0.0, [0.0, 0.0, 0.0], [0.0; 3], DIRECTION).is_err());
        assert!(centre_frame(0.0, [f64::NAN, 0.0, 1.0], [0.0; 3], DIRECTION).is_err());
        // The direction is parallel to the gradient.
        assert!(centre_frame(0.0, [1.0, 0.0, 0.0], [0.0; 3], DIRECTION).is_err());
    }

    #[test]
    fn tabular_sign_at_the_centre_and_outside_each_face() {
        let cf = centre_frame_z();
        let s = tabular();
        let at = |p: [f64; 3]| shape_value(&s, coords(&cf, p, p[2]));
        assert!(at([0.0, 0.0, 0.0]) < 0.0);
        // Faces: c0 = +-3, c1 = +-20, c2 = +-10.
        assert!(at([0.0, 0.0, 3.5]) > 0.0);
        assert!(at([0.0, 0.0, -3.5]) > 0.0);
        assert!(at([0.0, 21.0, 0.0]) > 0.0);
        assert!(at([0.0, 0.0, 2.5]) < 0.0);
    }

    #[test]
    fn tabular_plan_faces() {
        // Direction x gives e1 = x, e2 = e0 x e1 = z x x = y.
        let cf = centre_frame_z();
        let s = tabular();
        let at = |p: [f64; 3]| shape_value(&s, coords(&cf, p, p[2]));
        assert!(at([21.0, 0.0, 0.0]) > 0.0);
        assert!(at([-21.0, 0.0, 0.0]) > 0.0);
        assert!(at([19.0, 0.0, 0.0]) < 0.0);
        assert!(at([0.0, 11.0, 0.0]) > 0.0);
        assert!(at([0.0, -11.0, 0.0]) > 0.0);
        assert!(at([0.0, 9.0, 0.0]) < 0.0);
    }

    #[test]
    fn tabular_is_zero_on_the_margin() {
        let cf = centre_frame_z();
        let s = tabular();
        let at = |p: [f64; 3]| shape_value(&s, coords(&cf, p, p[2]));
        assert!(at([0.0, 0.0, 3.0]).abs() <= 1e-9);
        assert!(at([0.0, 0.0, -3.0]).abs() <= 1e-9);
        assert!(at([20.0, 0.0, 0.0]).abs() <= 1e-9);
        assert!(at([0.0, 10.0, 0.0]).abs() <= 1e-9);
    }

    #[test]
    fn ellipsoid_sign_and_margin() {
        let cf = centre_frame_z();
        let s = ellipsoid();
        let at = |p: [f64; 3]| shape_value(&s, coords(&cf, p, p[2]));
        assert!(at([0.0, 0.0, 0.0]) < 0.0);
        assert!(at([0.0, 0.0, 3.5]) > 0.0);
        assert!(at([0.0, 0.0, -3.5]) > 0.0);
        assert!(at([10.5, 0.0, 0.0]) > 0.0);
        assert!(at([0.0, 5.5, 0.0]) > 0.0);
        assert!(at([0.0, 0.0, 3.0]).abs() <= 1e-9);
        assert!(at([10.0, 0.0, 0.0]).abs() <= 1e-9);
        assert!(at([0.0, 5.0, 0.0]).abs() <= 1e-9);
        // The value scales with the smallest radius (3).
        assert!((at([0.0, 0.0, 0.0]) + 3.0).abs() <= 1e-9);
    }

    #[test]
    fn coords_use_the_host_scale() {
        let cf = centre_frame(1.0, [0.0, 0.0, 2.0], [0.0; 3], DIRECTION).unwrap();
        let c = coords(&cf, [4.0, 5.0, 0.0], 3.0);
        assert!((c[0] - 1.0).abs() < 1e-12);
        assert!((c[1] - 4.0).abs() < 1e-12);
        assert!((c[2] - 5.0).abs() < 1e-12);
    }

    #[test]
    fn gradient_of_a_flat_host_points_across_the_layering() {
        let cf = centre_frame_z();
        let s = tabular();
        let g = shape_gradient(&s, &cf, [0.0, 0.0, 2.0], |p| p[2], 1e-3);
        assert!(g[0].abs() < 1e-6 && g[1].abs() < 1e-6);
        assert!((g[2] - 1.0).abs() < 1e-6);
        let g = shape_gradient(&s, &cf, [0.0, 0.0, -2.0], |p| p[2], 1e-3);
        assert!((g[2] + 1.0).abs() < 1e-6);
    }

    #[test]
    fn all_good_nodes_keep_their_own_frame() {
        let grads = [[0.0, 0.0, 1.0], [0.0, 0.0, 2.0]];
        let nodes = [[0.0; 3], [1.0, 0.0, 0.0]];
        let nf = node_frame(&grads, &nodes, DIRECTION).unwrap();
        assert_eq!(nf.filled, 0);
        for k in 0..3 {
            assert_eq!(nf.e[k].len(), 2);
        }
        assert_eq!(nf.e[0][1], [0.0, 0.0, 1.0]);
    }

    #[test]
    fn one_filled_node_takes_the_nearest_good_frame() {
        let grads = [[0.0, 0.0, 1.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]];
        let nodes = [[0.0; 3], [1.0, 0.0, 0.0], [10.0, 0.0, 0.0]];
        // Node 2 has a gradient parallel to the direction, so it is bad too.
        let nf = node_frame(&grads, &nodes, DIRECTION).unwrap();
        assert_eq!(nf.filled, 2);
        for k in 0..3 {
            assert_eq!(nf.e[k][1], nf.e[k][0]);
            assert_eq!(nf.e[k][2], nf.e[k][0]);
        }
        let grads = [[0.0, 0.0, 1.0], [0.0, 0.0, 0.0]];
        let nodes = [[0.0; 3], [1.0, 0.0, 0.0]];
        let nf = node_frame(&grads, &nodes, DIRECTION).unwrap();
        assert_eq!(nf.filled, 1);
        assert_eq!(nf.e[0][1], [0.0, 0.0, 1.0]);
    }

    #[test]
    fn nan_node_is_filled_from_the_nearest() {
        let grads = [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [f64::NAN, 0.0, 1.0]];
        let nodes = [[0.0; 3], [10.0, 0.0, 0.0], [9.0, 0.0, 0.0]];
        let nf = node_frame(&grads, &nodes, DIRECTION).unwrap();
        assert_eq!(nf.filled, 1);
        assert_eq!(nf.e[0][2], [0.0, 1.0, 0.0]);
    }

    #[test]
    fn all_bad_nodes_give_an_error() {
        let grads = [[0.0; 3], [f64::NAN, 0.0, 0.0]];
        let nodes = [[0.0; 3], [1.0, 0.0, 0.0]];
        assert!(node_frame(&grads, &nodes, DIRECTION).is_err());
    }
}
