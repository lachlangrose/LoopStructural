//! PLI parity with Python P1 on the mesh fixtures.

mod common;

use common::mesh_fixture::load;
use loop_common_core::interpolator::Interpolator;

/// Check that each item of `actual` is within `tol` of `expected`.
/// An item is `width` numbers, and its error is the Euclidean norm of the difference.
fn assert_close(what: &str, actual: &[f64], expected: &[f64], width: usize, tol: f64) {
    assert_eq!(actual.len(), expected.len(), "{what}: length");
    let worst = actual
        .chunks(width)
        .zip(expected.chunks(width))
        .map(|(a, e)| norm(a.iter().zip(e).map(|(a, e)| a - e)))
        // `f64::max` ignores NaN: a NaN error must fail.
        .map(|d| if d.is_nan() { f64::INFINITY } else { d })
        .fold(0.0, f64::max);
    assert!(
        worst <= tol,
        "{what}: error {worst:e} > tolerance {tol:e} ({:.1} x)",
        worst / tol
    );
}

/// Euclidean norm.
fn norm(v: impl Iterator<Item = f64>) -> f64 {
    v.map(|x| x * x).sum::<f64>().sqrt()
}

/// Solve the fixture `name` and compare with the Python solution (SC-001).
fn parity(name: &str) {
    let f = load(name);
    let mut m = f.method();
    let report = m.solve().unwrap_or_else(|e| panic!("{name}: solve: {e}"));
    assert!(report.converged, "{name}: the solve did not converge");

    let max = f.expected_values.iter().copied().fold(f64::MIN, f64::max);
    let min = f.expected_values.iter().copied().fold(f64::MAX, f64::min);
    let value_tol = 1e-8 * (max - min);
    let gradient_tol = 1e-6
        * f.expected_gradients
            .chunks(3)
            .map(|g| norm(g.iter().copied()))
            .fold(0.0, f64::max);

    assert_close(
        &format!("{name}: node values"),
        m.values(),
        &f.expected_nodes,
        1,
        value_tol,
    );
    let values = m
        .evaluate(&f.eval_points)
        .unwrap_or_else(|e| panic!("{name}: evaluate: {e}"));
    assert_close(
        &format!("{name}: values"),
        &values,
        &f.expected_values,
        1,
        value_tol,
    );
    let gradients = m
        .evaluate_gradient(&f.eval_points)
        .unwrap_or_else(|e| panic!("{name}: evaluate_gradient: {e}"));
    assert_close(
        &format!("{name}: gradients"),
        &gradients,
        &f.expected_gradients,
        3,
        gradient_tol,
    );
}

#[test]
fn cube_split_p1() {
    parity("cube_split_p1");
}

#[test]
fn box_delaunay_p1() {
    parity("box_delaunay_p1");
}

#[test]
fn box_split_long_p1() {
    parity("box_split_long_p1");
}
