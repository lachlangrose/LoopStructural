//! Tests: the batch lookup gives the same result for each thread count.
#![cfg(feature = "parallel")]

mod common;

use loop_common_core::{
    Located, NO_ELEMENT, Order, Orientation, StructuredGrid3D, TetgenSource, TetraSupport,
    read_tetgen,
};

/// The number of random points. A debug build uses fewer points.
const N_POINTS: usize = if cfg!(debug_assertions) {
    100_000
} else {
    1_000_000
};

/// A mesh and the box of its unturned nodes.
struct Case {
    mesh: TetraSupport,
    lo: [f64; 3],
    hi: [f64; 3],
    turn: bool,
}

/// Make the straight mesh of a grid.
fn grid_mesh() -> TetraSupport {
    let grid = StructuredGrid3D::new([0.0; 3], [41, 41, 41], [1.0; 3]);
    TetraSupport::from_grid(&grid, Order::P1, None).expect("grid mesh")
}

/// Make the mesh of the fixture files.
fn fixture_mesh() -> TetraSupport {
    let node = common::fixture_text("box.node");
    let ele = common::fixture_text("box.ele");
    read_tetgen(
        TetgenSource {
            name: "box.node",
            text: &node,
        },
        TetgenSource {
            name: "box.ele",
            text: &ele,
        },
        None,
        Order::P1,
        None,
    )
    .expect("fixture mesh")
}

/// Make a case from a mesh, with or without a turn of 45 degrees.
fn make_case(straight: TetraSupport, turn: bool) -> Case {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for p in straight.nodes() {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    let mesh = if turn {
        let nodes: Vec<[f64; 3]> = straight
            .nodes()
            .iter()
            .map(|&p| common::rotate_xy(p, 45.0))
            .collect();
        let mut elements = Vec::new();
        for e in 0..straight.n_elements() {
            elements.extend_from_slice(straight.element(e));
        }
        TetraSupport::new(Order::P1, nodes, elements, None, Orientation::Any, None)
            .expect("turned mesh")
    } else {
        straight
    };
    Case { mesh, lo, hi, turn }
}

/// Make random points in the box of the nodes, 5 percent larger on each
/// side, flat as x, y, z. For a turned mesh, turn the points too.
fn points(case: &Case) -> Vec<f64> {
    let mut rng = common::Rng::new(16);
    let mut out = Vec::with_capacity(3 * N_POINTS);
    for _ in 0..N_POINTS {
        let mut p = [0.0; 3];
        for (k, v) in p.iter_mut().enumerate() {
            let extent = case.hi[k] - case.lo[k];
            let pad = 0.05 * extent;
            *v = case.lo[k] - pad + (extent + 2.0 * pad) * rng.next_f64();
        }
        let p = if case.turn {
            common::rotate_xy(p, 45.0)
        } else {
            p
        };
        out.extend_from_slice(&p);
    }
    out
}

/// Run the batch lookup in a pool with `n` threads.
fn run_in_pool(mesh: &TetraSupport, pts: &[f64], n: usize) -> Located {
    rayon::ThreadPoolBuilder::new()
        .num_threads(n)
        .build()
        .expect("thread pool")
        .install(|| mesh.locate_batch(pts))
}

/// Assert that two results are equal bit for bit (NaN included).
fn assert_same(a: &Located, b: &Located, label: &str) {
    assert_eq!(a.element, b.element, "{label}: elements");
    assert_eq!(a.bary.len(), b.bary.len(), "{label}: bary length");
    for (i, (x, y)) in a.bary.iter().zip(&b.bary).enumerate() {
        for k in 0..4 {
            assert_eq!(
                x[k].to_bits(),
                y[k].to_bits(),
                "{label}: point {i} bary {k}"
            );
        }
    }
}

fn check(case: &Case, label: &str) {
    let mesh = &case.mesh;
    let pts = points(case);
    let one = run_in_pool(mesh, &pts, 1);
    let eight = run_in_pool(mesh, &pts, 8);
    let global = mesh.locate_batch(&pts);
    assert_eq!(one.element.len(), N_POINTS, "{label}: result length");
    assert!(
        one.element.contains(&NO_ELEMENT),
        "{label}: no point outside the mesh"
    );
    assert!(
        one.element.iter().any(|&e| e != NO_ELEMENT),
        "{label}: no point inside the mesh"
    );
    assert!(
        one.bary.iter().any(|b| b.iter().any(|v| v.is_nan())),
        "{label}: no NaN in the coordinates"
    );
    assert_same(&one, &eight, &format!("{label}: 1 and 8 threads"));
    assert_same(&one, &global, &format!("{label}: 1 thread and global pool"));
}

#[test]
fn same_result_for_each_thread_count() {
    check(&make_case(grid_mesh(), false), "straight");
}

#[test]
fn same_result_for_each_thread_count_turned() {
    check(&make_case(grid_mesh(), true), "turned");
}

#[test]
fn same_result_for_each_thread_count_fixture() {
    check(&make_case(fixture_mesh(), false), "fixture");
}

#[test]
fn same_result_for_each_thread_count_fixture_turned() {
    check(&make_case(fixture_mesh(), true), "fixture turned");
}
