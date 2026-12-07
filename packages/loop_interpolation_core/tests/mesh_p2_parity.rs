//! P2 parity with Python P2 on the mesh fixtures, for both sample rules (SC-002).

mod common;

use common::mesh_fixture::load;
use loop_common_core::interpolator::{Interpolator, SettingValue};
use loop_interpolation_core::mesh_method::method::SAMPLE_RULE;

/// Return the difference between the largest and the smallest value.
fn range(v: &[f64]) -> f64 {
    let max = v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let min = v.iter().copied().fold(f64::INFINITY, f64::min);
    max - min
}

/// Return the largest absolute value.
fn max_abs(v: &[f64]) -> f64 {
    v.iter().fold(0.0, |m, x| m.max(x.abs()))
}

/// Assert that each item of `got` is within `tol` of the item of `expected`.
/// A NaN in `got` fails.
fn assert_close(what: &str, got: &[f64], expected: &[f64], tol: f64) {
    assert_eq!(got.len(), expected.len(), "{what}: length");
    let mut worst = 0.0_f64;
    let mut n_bad = 0;
    for (g, e) in got.iter().zip(expected) {
        let diff = (g - e).abs();
        if diff.is_nan() || diff > tol {
            n_bad += 1;
        }
        if diff.is_nan() || diff > worst {
            worst = diff;
        }
    }
    assert!(
        n_bad == 0,
        "{what}: {n_bad} of {} outside the tolerance {tol:e}; largest error {worst:e}",
        got.len()
    );
}

/// Solve the fixture `name` with each sample rule and compare with Python.
/// The plain P2 solve does not use the sample rule, so the expected field is the same.
fn check(name: &str) {
    let f = load(name);
    let d2 = f.expected_d2.as_ref().expect("expected_d2 for order 2");
    let value_tol = 1e-8 * range(&f.expected_values);
    let node_tol = 1e-8 * range(&f.expected_nodes);
    let gradient_tol = 1e-6 * max_abs(&f.expected_gradients);
    let d2_tol = 1e-6 * max_abs(d2);
    for rule in ["centroid", "gauss4"] {
        let case = format!("{name}, {rule}");
        let mut m = f.method();
        m.set_setting(SAMPLE_RULE, SettingValue::Text(rule.to_string()))
            .unwrap_or_else(|e| panic!("{case}: set_setting: {e}"));
        let report = m.solve().unwrap_or_else(|e| panic!("{case}: solve: {e}"));
        assert!(report.converged, "{case}: the solve did not converge");

        assert_close(
            &format!("{case}: nodes"),
            m.values(),
            &f.expected_nodes,
            node_tol,
        );
        let values = m.evaluate(&f.eval_points).expect("evaluate");
        assert_close(
            &format!("{case}: values"),
            &values,
            &f.expected_values,
            value_tol,
        );
        let gradients = m
            .evaluate_gradient(&f.eval_points)
            .expect("evaluate_gradient");
        assert_close(
            &format!("{case}: gradients"),
            &gradients,
            &f.expected_gradients,
            gradient_tol,
        );
        // Component order: xx, xy, xz, yy, yz, zz.
        let second = m.evaluate_d2(&f.eval_points).expect("evaluate_d2");
        assert_close(&format!("{case}: d2"), &second, d2, d2_tol);
    }
}

#[test]
fn cube_split_matches_python() {
    check("cube_split_p2");
}

#[test]
fn box_delaunay_matches_python() {
    check("box_delaunay_p2");
}

#[test]
fn box_split_long_matches_python() {
    check("box_split_long_p2");
}
