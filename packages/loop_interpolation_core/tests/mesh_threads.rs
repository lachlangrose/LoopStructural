//! The number of threads does not change the result of the mesh methods (SC-008, FR-015).
#![cfg(feature = "parallel")]

mod common;

use common::mesh_fixture::{MeshFixture, load};
use loop_common_core::interpolator::Interpolator;

/// Node values, and values and gradients at the evaluation points.
struct Field {
    nodes: Vec<f64>,
    values: Vec<f64>,
    gradients: Vec<f64>,
}

/// Solve the fixture and evaluate it in a pool of `threads` threads.
fn run(f: &MeshFixture, threads: usize) -> Field {
    let case = format!("{}, {threads} threads", f.name);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .unwrap();
    pool.install(|| {
        let mut m = f.method();
        let report = m.solve().unwrap_or_else(|e| panic!("{case}: solve: {e}"));
        assert!(report.converged, "{case}: the solve did not converge");
        Field {
            nodes: m.values().to_vec(),
            values: m.evaluate(&f.eval_points).expect("evaluate"),
            gradients: m
                .evaluate_gradient(&f.eval_points)
                .expect("evaluate_gradient"),
        }
    })
}

/// Euclidean norm.
fn norm(v: impl Iterator<Item = f64>) -> f64 {
    v.map(|x| x * x).sum::<f64>().sqrt()
}

/// Assert that each item of `a` is within `tol` of the item of `b`.
/// An item is `width` numbers, and its error is the Euclidean norm of the difference.
/// A NaN fails.
fn assert_close(what: &str, a: &[f64], b: &[f64], width: usize, tol: f64) {
    assert_eq!(a.len(), b.len(), "{what}: length");
    for (i, (x, y)) in a.chunks(width).zip(b.chunks(width)).enumerate() {
        let error = norm(x.iter().zip(y).map(|(x, y)| x - y));
        assert!(
            error <= tol,
            "{what}: item {i}: error {error:e} > tolerance {tol:e}"
        );
    }
}

/// Compare the runs with 1 and 4 threads, with the tolerances of SC-001.
fn check(name: &str) {
    let f = load(name);
    let max = f.expected_values.iter().copied().fold(f64::MIN, f64::max);
    let min = f.expected_values.iter().copied().fold(f64::MAX, f64::min);
    let value_tol = 1e-8 * (max - min);
    let gradient_tol = 1e-6
        * f.expected_gradients
            .chunks(3)
            .map(|g| norm(g.iter().copied()))
            .fold(0.0, f64::max);

    let one = run(&f, 1);
    let four = run(&f, 4);
    assert_close(
        &format!("{name}: node values"),
        &four.nodes,
        &one.nodes,
        1,
        value_tol,
    );
    assert_close(
        &format!("{name}: values"),
        &four.values,
        &one.values,
        1,
        value_tol,
    );
    assert_close(
        &format!("{name}: gradients"),
        &four.gradients,
        &one.gradients,
        3,
        gradient_tol,
    );
}

#[test]
fn box_delaunay_p1() {
    check("box_delaunay_p1");
}

#[test]
fn box_split_long_p1() {
    check("box_split_long_p1");
}

#[test]
fn box_delaunay_p2() {
    check("box_delaunay_p2");
}

#[test]
fn box_split_long_p2() {
    check("box_split_long_p2");
}
