//! Tests: the batch lookup gives the same result for each thread count.
#![cfg(feature = "parallel")]

mod common;

use loop_common_core::{Located, Order, Orientation, StructuredGrid3D, TetraSupport};

/// The number of random points. A debug build uses fewer points.
const N_POINTS: usize = if cfg!(debug_assertions) {
    100_000
} else {
    1_000_000
};

/// Make a grid mesh and the same mesh with every node turned by 45 degrees.
fn meshes() -> (TetraSupport, TetraSupport) {
    let grid = StructuredGrid3D::new([0.0; 3], [41, 41, 41], [1.0; 3]);
    let straight = TetraSupport::from_grid(&grid, Order::P1, None).expect("grid mesh");
    let nodes: Vec<[f64; 3]> = straight
        .nodes()
        .iter()
        .map(|&p| common::rotate_xy(p, 45.0))
        .collect();
    let mut elements = Vec::new();
    for e in 0..straight.n_elements() {
        elements.extend_from_slice(straight.element(e));
    }
    let turned = TetraSupport::new(Order::P1, nodes, elements, None, Orientation::Any, None)
        .expect("turned mesh");
    (straight, turned)
}

/// Make random points in the box of the grid, flat as x, y, z.
fn points(turn: bool) -> Vec<f64> {
    let mut rng = common::Rng::new(16);
    let mut out = Vec::with_capacity(3 * N_POINTS);
    for _ in 0..N_POINTS {
        let p = [
            40.0 * rng.next_f64(),
            40.0 * rng.next_f64(),
            40.0 * rng.next_f64(),
        ];
        let p = if turn { common::rotate_xy(p, 45.0) } else { p };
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

fn check(mesh: &TetraSupport, pts: &[f64], label: &str) {
    let one = run_in_pool(mesh, pts, 1);
    let eight = run_in_pool(mesh, pts, 8);
    let global = mesh.locate_batch(pts);
    assert_eq!(one.element.len(), N_POINTS, "{label}: result length");
    assert_same(&one, &eight, &format!("{label}: 1 and 8 threads"));
    assert_same(&one, &global, &format!("{label}: 1 thread and global pool"));
}

#[test]
fn same_result_for_each_thread_count() {
    let (straight, _) = meshes();
    check(&straight, &points(false), "straight");
}

#[test]
fn same_result_for_each_thread_count_turned() {
    let (_, turned) = meshes();
    check(&turned, &points(true), "turned");
}
