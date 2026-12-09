//! Tests of the `rtol` and `atol` stop rule in all solve paths (spec 019, FR-005).
//!
//! Rule: with `rtol` and `atol` both `None`, a solve stops at
//! `norm(r) / norm(b) <= tol`. Else it stops at
//! `norm(r) <= max(rtol * norm(b), atol)`, with `rtol = 1e-8` if it is absent
//! and `atol = tol` if it is absent. A solve with inequality rows (ADMM) does
//! not read the 2 settings and gives a warning.

use std::sync::Arc;

use loop_common_core::error::CoreError;
use loop_common_core::factory::{MethodFactory, SupportSpec};
use loop_common_core::interpolator::{Interpolator, SettingValue, setting};
use loop_common_core::mesh::{Order, TetraSupport};
use loop_common_core::observation::Observation;
use loop_common_core::report::SolveReport;
use loop_interpolation_core::{
    Precision, Problem, Settings, SparseProblem, StandardFactory, StructuredGrid3D,
};

/// A limit that is far above any residual of these problems.
const HUGE: f64 = 1e12;

/// Settings with a tight `tol`, so that the default rule needs many iterations.
fn tight(rtol: Option<f64>, atol: Option<f64>) -> Settings {
    Settings {
        tol: 1e-12,
        max_iter: 20000,
        rtol,
        atol,
        ..Settings::default()
    }
}

/// Points and values of a smooth field in the cube `[0, 5]^3`.
fn points() -> (Vec<f64>, Vec<f64>) {
    let mut pts = Vec::new();
    let mut vals = Vec::new();
    for n in 0..40usize {
        let p = [
            0.4 + (n % 5) as f64 * 0.9,
            0.7 + ((n * 3) % 7) as f64 * 0.55,
            0.3 + (n as f64) * 0.11,
        ];
        vals.push(p[0] + 0.5 * p[1] + 0.25 * p[2] + 0.1 * (p[0] * 0.7).sin());
        pts.extend_from_slice(&p);
    }
    (pts, vals)
}

/// A problem on 6x6x6 nodes with value rows.
fn fdi_problem() -> Problem {
    let (pts, vals) = points();
    let mut p = Problem::new([0.0; 3], [6, 6, 6], [1.0; 3]).unwrap();
    p.add_value(&pts, &vals, &[1.0; 40]).unwrap();
    p
}

/// The same problem with 2 bound rows, so that the solve uses ADMM.
fn fdi_bounded_problem() -> Problem {
    let mut p = fdi_problem();
    p.add_value_bound(&[2.5, 2.5, 2.5], &[-1.0], &[1.0], &[1.0])
        .unwrap();
    p
}

/// The chain of 50 unknowns: 49 rows `x[i] - x[i+1] = 0` and 2 value rows.
fn chain() -> SparseProblem {
    const N: usize = 50;
    let mut p = SparseProblem::new(N).unwrap();
    let mut cols = Vec::new();
    let mut coefs = Vec::new();
    for i in 0..N - 1 {
        cols.extend([i, i + 1]);
        coefs.extend([1.0, -1.0]);
    }
    p.add_rows("chain", 2, &cols, &coefs, &[0.0; N - 1], &[1.0; N - 1])
        .unwrap();
    p.add_rows(
        "value",
        1,
        &[0, N - 1],
        &[1.0, 1.0],
        &[0.0, 1.0],
        &[10.0, 10.0],
    )
    .unwrap();
    p
}

/// The chain with 1 bound row, so that the solve uses ADMM.
fn chain_bounded() -> SparseProblem {
    let mut p = chain();
    p.add_bounds("upper", 1, &[0], &[1.0], &[-f64::INFINITY], &[0.5])
        .unwrap();
    p
}

fn fdi_report(s: Settings) -> SolveReport {
    fdi_problem().solve(s).unwrap().1
}

fn sparse_report(s: &Settings) -> SolveReport {
    chain().solve(s).unwrap().1
}

fn mentions_tolerance(report: &SolveReport) -> bool {
    report
        .warnings
        .iter()
        .any(|w| w.contains("rtol") || w.contains("atol"))
}

// --- FDI: Problem::solve ---

#[test]
fn fdi_without_rtol_and_atol_keeps_the_tol_rule() {
    let a = fdi_report(tight(None, None));
    let b = fdi_report(tight(None, None));
    assert!(a.converged);
    assert!(a.iterations > 5, "iterations: {}", a.iterations);
    assert_eq!(a.iterations, b.iterations);
    assert!(!mentions_tolerance(&a), "{:?}", a.warnings);
}

#[test]
fn fdi_loose_rtol_gives_fewer_iterations() {
    let tol_rule = fdi_report(tight(None, None));
    let loose = fdi_report(tight(Some(1e-3), None));
    assert!(loose.converged);
    assert!(
        loose.iterations < tol_rule.iterations,
        "rtol {} tol {}",
        loose.iterations,
        tol_rule.iterations
    );
}

#[test]
fn fdi_atol_alone_leaves_rtol_at_its_default() {
    // Default rtol is 1e-8: it is looser than tol = 1e-12.
    let tol_rule = fdi_report(tight(None, None));
    let atol_only = fdi_report(tight(None, Some(1e-30)));
    assert!(
        atol_only.iterations < tol_rule.iterations,
        "atol {} tol {}",
        atol_only.iterations,
        tol_rule.iterations
    );
}

#[test]
fn fdi_large_atol_stops_at_the_start() {
    let report = fdi_report(tight(Some(1e-14), Some(HUGE)));
    assert!(report.converged);
    assert!(report.iterations <= 1, "iterations: {}", report.iterations);
}

#[test]
fn fdi_f32_accepts_a_residual_below_the_limit() {
    // The f32 session cannot reach tol = 1e-12. A loose limit must be accepted.
    let s = Settings {
        precision: Precision::F32,
        ..tight(None, None)
    };
    assert!(!fdi_report(s.clone()).converged);
    let s = Settings {
        rtol: Some(1e-4),
        ..s
    };
    let report = fdi_report(s);
    assert!(report.converged, "residual {}", report.residual);
}

#[test]
fn fdi_rejects_a_negative_or_not_finite_value() {
    for bad in [-1.0, f64::NAN, f64::INFINITY] {
        assert!(
            fdi_problem().solve(tight(Some(bad), None)).is_err(),
            "rtol {bad}"
        );
        assert!(
            fdi_problem().solve(tight(None, Some(bad))).is_err(),
            "atol {bad}"
        );
    }
}

// --- SparseProblem::solve (the PLI and P2 path) ---

#[test]
fn sparse_without_rtol_and_atol_keeps_the_tol_rule() {
    let a = sparse_report(&tight(None, None));
    let b = sparse_report(&tight(None, None));
    assert!(a.converged);
    assert_eq!(a.iterations, b.iterations);
    assert!(!mentions_tolerance(&a), "{:?}", a.warnings);
}

#[test]
fn sparse_loose_rtol_gives_fewer_iterations() {
    let tol_rule = sparse_report(&tight(None, None));
    let loose = sparse_report(&tight(Some(1e-3), None));
    assert!(loose.converged);
    assert!(
        loose.iterations < tol_rule.iterations,
        "rtol {} tol {}",
        loose.iterations,
        tol_rule.iterations
    );
}

#[test]
fn sparse_large_atol_stops_at_the_start() {
    let report = sparse_report(&tight(Some(1e-14), Some(HUGE)));
    assert!(report.converged);
    assert!(report.iterations <= 1, "iterations: {}", report.iterations);
}

#[test]
fn sparse_rejects_a_negative_or_not_finite_value() {
    for bad in [-1.0, f64::NAN, f64::INFINITY] {
        assert!(
            chain().solve(&tight(Some(bad), None)).is_err(),
            "rtol {bad}"
        );
        assert!(
            chain().solve(&tight(None, Some(bad))).is_err(),
            "atol {bad}"
        );
    }
}

// --- set_setting of the methods of the standard factory ---

fn grid() -> StructuredGrid3D {
    // `nsteps` counts nodes.
    StructuredGrid3D::new([0.0; 3], [6; 3], [1.0; 3])
}

fn method(name: &str) -> Box<dyn Interpolator> {
    let support = match name {
        "fdi" => SupportSpec::Grid {
            grid: grid(),
            frame: None,
        },
        _ => SupportSpec::Tetra(Arc::new(
            TetraSupport::from_grid(&grid(), Order::P1, None).expect("a mesh"),
        )),
    };
    let factory: Arc<dyn MethodFactory> = Arc::new(StandardFactory);
    let mut m = match factory.create(name, &support) {
        Ok(m) => m,
        Err(e) => panic!("{name}: {e:?}"),
    };
    let (pts, vals) = points();
    m.add_observation(Observation::Value {
        points: pts,
        values: vals,
        weights: vec![1.0; 40],
    })
    .unwrap();
    m.set_setting(setting::TOL, SettingValue::Float(1e-12))
        .unwrap();
    m.set_setting(setting::MAX_ITER, SettingValue::Int(20000))
        .unwrap();
    m
}

#[test]
fn methods_accept_rtol_and_atol_and_stop_by_them() {
    for name in ["fdi", "pli"] {
        let tol_rule = method(name).solve().unwrap();
        assert!(tol_rule.iterations > 5, "{name}: {}", tol_rule.iterations);

        let mut m = method(name);
        let r = m.set_setting(setting::RTOL, SettingValue::Float(1e-3));
        assert_eq!(r, Ok(()), "{name} rtol");
        let loose = m.solve().unwrap();
        assert!(
            loose.iterations < tol_rule.iterations,
            "{name}: rtol {} tol {}",
            loose.iterations,
            tol_rule.iterations
        );

        let mut m = method(name);
        let r = m.set_setting(setting::ATOL, SettingValue::Float(HUGE));
        assert_eq!(r, Ok(()), "{name} atol");
        let report = m.solve().unwrap();
        assert!(report.iterations <= 1, "{name}: {}", report.iterations);
    }
}

#[test]
fn methods_reject_a_negative_or_not_finite_value() {
    for name in ["fdi", "pli"] {
        for setting_name in [setting::RTOL, setting::ATOL] {
            for bad in [-1.0, f64::NAN, f64::INFINITY] {
                let mut m = method(name);
                match m.set_setting(setting_name, SettingValue::Float(bad)) {
                    Err(CoreError::InvalidInput { .. }) => {}
                    other => panic!("{name} {setting_name} {bad}: got {other:?}"),
                }
            }
        }
    }
}

// --- ADMM: the 2 settings have no effect and the report has a warning ---

#[test]
fn dense_admm_ignores_the_settings_and_warns() {
    let with = Settings {
        tol: 1e-10,
        rtol: Some(1e-3),
        atol: Some(1e-3),
        ..Settings::default()
    };
    let without = Settings {
        rtol: None,
        atol: None,
        ..with.clone()
    };
    let (f_with, r_with) = fdi_bounded_problem().solve(with).unwrap();
    let (f_without, r_without) = fdi_bounded_problem().solve(without).unwrap();
    assert!(mentions_tolerance(&r_with), "{:?}", r_with.warnings);
    assert!(!mentions_tolerance(&r_without), "{:?}", r_without.warnings);
    for (a, b) in f_with.values_f64().iter().zip(&f_without.values_f64()) {
        assert!((a - b).abs() <= 1e-12, "{a} {b}");
    }
}

#[test]
fn sparse_admm_ignores_the_settings_and_warns() {
    let with = Settings {
        tol: 1e-10,
        rtol: Some(1e-3),
        atol: Some(1e-3),
        ..Settings::default()
    };
    let without = Settings {
        rtol: None,
        atol: None,
        ..with.clone()
    };
    let (x_with, r_with) = chain_bounded().solve_bounded(&with).unwrap();
    let (x_without, r_without) = chain_bounded().solve_bounded(&without).unwrap();
    assert!(mentions_tolerance(&r_with), "{:?}", r_with.warnings);
    assert!(!mentions_tolerance(&r_without), "{:?}", r_without.warnings);
    for (a, b) in x_with.iter().zip(&x_without) {
        assert!((a - b).abs() <= 1e-12, "{a} {b}");
    }
}
