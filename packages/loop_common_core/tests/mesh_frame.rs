//! A rigid transform of the mesh must not change the lookup (FR-013, SC-010).

mod common;

use common::Rng;
use loop_common_core::StructuredGrid3D;
use loop_common_core::mesh::{Order, Orientation, TetgenSource, TetraSupport, read_tetgen};
use loop_common_core::transform::RigidTransform;

const N_POINTS: usize = 10_000;

/// The rotation of 30 degrees about z, then 20 degrees about x, and the origin.
fn transform() -> RigidTransform {
    let (sz, cz) = 30f64.to_radians().sin_cos();
    let (sx, cx) = 20f64.to_radians().sin_cos();
    let rz = [[cz, -sz, 0.0], [sz, cz, 0.0], [0.0, 0.0, 1.0]];
    let rx = [[1.0, 0.0, 0.0], [0.0, cx, -sx], [0.0, sx, cx]];
    let mut r = [[0.0; 3]; 3];
    for (i, row) in r.iter_mut().enumerate() {
        for (j, v) in row.iter_mut().enumerate() {
            *v = (0..3).map(|k| rx[i][k] * rz[k][j]).sum();
        }
    }
    RigidTransform::new([5.0, -2.0, 7.0], r).expect("rotation")
}

/// Mesh A has the nodes in the local frame and the frame set.
/// Mesh B has the nodes in the world frame and no frame.
fn pair(base: &TetraSupport, t: &RigidTransform) -> (TetraSupport, TetraSupport) {
    let elements: Vec<u32> = (0..base.n_elements())
        .flat_map(|e| base.element(e).to_vec())
        .collect();
    let a = TetraSupport::new(
        Order::P1,
        base.nodes().to_vec(),
        elements.clone(),
        None,
        Orientation::Any,
        Some(*t),
    )
    .expect("mesh A");
    let world: Vec<[f64; 3]> = base.nodes().iter().map(|&p| t.to_world(p)).collect();
    let b = TetraSupport::new(Order::P1, world, elements, None, Orientation::Any, None)
        .expect("mesh B");
    (a, b)
}

/// Return the minimum and the maximum of the nodes.
fn bounds(mesh: &TetraSupport) -> ([f64; 3], [f64; 3]) {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for p in mesh.nodes() {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    (lo, hi)
}

fn aniso() -> TetraSupport {
    let grid = StructuredGrid3D {
        origin: [10.0, -3.0, 2.0],
        nsteps: [11, 8, 6],
        step_vector: [0.5, 2.0, 1.5],
    };
    TetraSupport::from_grid(&grid, Order::P1, None).expect("aniso mesh")
}

fn fixture() -> TetraSupport {
    let node = common::fixture_text("box.node");
    let ele = common::fixture_text("box.ele");
    let neigh = common::fixture_text("box.neigh");
    read_tetgen(
        TetgenSource {
            name: "box.node",
            text: &node,
        },
        TetgenSource {
            name: "box.ele",
            text: &ele,
        },
        Some(TetgenSource {
            name: "box.neigh",
            text: &neigh,
        }),
        Order::P1,
        None,
    )
    .expect("fixture mesh")
}

fn check(base: &TetraSupport) {
    let t = transform();
    let (a, b) = pair(base, &t);
    assert!(a.frame().is_some());
    assert!(b.frame().is_none());
    let (lo, hi) = bounds(base);
    let mut rng = Rng::new(15);
    let mut found = 0;
    for _ in 0..N_POINTS {
        let q: [f64; 3] = std::array::from_fn(|k| lo[k] + rng.next_f64() * (hi[k] - lo[k]));
        let w = t.to_world(q);
        let (la, lb) = (a.locate(w), b.locate(w));
        assert_eq!(la.is_some(), lb.is_some(), "inside test differs at {w:?}");
        if let (Some(la), Some(lb)) = (la, lb) {
            found += 1;
            assert_eq!(la.element, lb.element, "element differs at {w:?}");
            for k in 0..4 {
                assert!((la.bary[k] - lb.bary[k]).abs() <= 1e-9, "bary differs");
            }
        }
    }
    assert!(found > N_POINTS / 2, "too few points inside: {found}");
    // A point outside gives None for both meshes.
    let out = t.to_world(std::array::from_fn(|k| hi[k] + 1.0));
    assert!(a.locate(out).is_none());
    assert!(b.locate(out).is_none());
}

fn check_gradients(base: &TetraSupport) {
    let t = transform();
    let (a, b) = pair(base, &t);
    for e in 0..base.n_elements() {
        let (ga, gb) = (a.bary_gradients(e), b.bary_gradients(e));
        for i in 0..4 {
            let g = t.vector_to_world(ga[i]);
            for k in 0..3 {
                assert!((g[k] - gb[i][k]).abs() <= 1e-9, "gradient differs");
            }
        }
    }
}

#[test]
fn frame_gives_same_lookup_on_split_grid() {
    check(&aniso());
}

#[test]
fn frame_gives_same_lookup_on_fixture() {
    check(&fixture());
}

#[test]
fn frame_changes_gradients_by_the_transform_only() {
    check_gradients(&aniso());
    check_gradients(&fixture());
}
