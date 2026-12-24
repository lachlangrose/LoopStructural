//! Tests of `preconditioner = "multigrid"`: it must give the field of the Jacobi
//! preconditioner with fewer iterations.

use std::sync::Arc;

use loop_common_core::evaluate::VectorEvaluator;
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::interpolator::{Interpolator, SettingValue};
use loop_common_core::observation::Observation;
use loop_common_core::report::SolveReport;
use loop_common_core::support_constraint::SupportConstraint;
use loop_interpolation_core::fdi_method::FdiMethod;
use loop_interpolation_core::{CoreError, Preconditioner, Problem, Settings};

/// The z direction at each point.
struct Vertical;

impl VectorEvaluator for Vertical {
    fn vectors(&self, points: &[f64]) -> Vec<f64> {
        [0.0, 0.0, 1.0].repeat(points.len() / 3)
    }
}

/// Method with 40 values of `f` at points spread over the grid.
fn method(grid: StructuredGrid3D, f: fn([f64; 3]) -> f64) -> FdiMethod {
    let mut points = Vec::new();
    let mut values = Vec::new();
    for n in 1..=40 {
        // A low-discrepancy sequence of points in the unit cube.
        let u = [0.8192, 0.6711, 0.5497].map(|a| (n as f64 * a).fract());
        points
            .extend((0..3).map(|a| {
                grid.origin[a] + u[a] * (grid.nsteps[a] - 1) as f64 * grid.step_vector[a]
            }));
        values.push(f(u));
    }
    let mut m = FdiMethod::new(grid, None).unwrap();
    m.add_observation(Observation::Value {
        points,
        values,
        weights: vec![1.0; 40],
    })
    .unwrap();
    m
}

fn wave(u: [f64; 3]) -> f64 {
    u[2] + 0.2 * (6.0 * u[0]).sin() + 0.1 * (4.0 * u[1]).cos()
}

fn grid(nodes: [usize; 3]) -> StructuredGrid3D {
    StructuredGrid3D::new([5.0e5, 7.0e6, -3.0e3], nodes, [50.0, 40.0, 30.0])
}

/// World point at the fraction `u` of the grid.
fn at(g: &StructuredGrid3D, u: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|a| g.origin[a] + u[a] * (g.nsteps[a] - 1) as f64 * g.step_vector[a])
}

fn solve(mut m: FdiMethod, preconditioner: &str, tol: f64) -> (Vec<f64>, SolveReport) {
    m.set_setting("tol", SettingValue::Float(tol)).unwrap();
    m.set_setting("max_iter", SettingValue::Int(100_000))
        .unwrap();
    m.set_setting("preconditioner", SettingValue::Text(preconditioner.into()))
        .unwrap();
    let report = m.solve().unwrap();
    assert!(report.converged, "{preconditioner}");
    (m.values().to_vec(), report)
}

/// Solve with both preconditioners and compare the fields. The multigrid solve must
/// need less than `part` of the iterations.
fn compare(make: impl Fn() -> FdiMethod, tol: f64, limit: f64, part: f64) {
    let (plain, a) = solve(make(), "jacobi", tol);
    let (values, b) = solve(make(), "multigrid", tol);
    for (n, (x, y)) in values.iter().zip(&plain).enumerate() {
        assert!((x - y).abs() < limit, "node {n}: {x} and {y}");
    }
    let (a, b) = (a.iterations, b.iterations);
    assert!((b as f64) < part * a as f64, "{b} iterations, jacobi: {a}");
}

#[test]
fn values_give_the_same_field_in_fewer_iterations() {
    for nodes in [[17, 17, 17], [24, 18, 15], [20, 20, 4]] {
        compare(|| method(grid(nodes), wave), 1e-10, 1e-6, 0.25);
    }
}

#[test]
fn a_grid_that_is_too_small_uses_jacobi() {
    compare(|| method(grid([4, 4, 4]), wave), 1e-10, 1e-7, 1.01);
}

#[test]
fn interface_and_support_constraints_give_the_same_field() {
    let make = || {
        let g = grid([18, 17, 16]);
        let mut m = method(g, wave);
        let mut points = Vec::new();
        for n in 1..=20 {
            let u = [0.7548, 0.5698].map(|a| (n as f64 * a).fract());
            points.extend(at(&g, [u[0], u[1], if n <= 10 { 0.3 } else { 0.8 }]));
        }
        let ids = (0..20).map(|n| f64::from(u8::from(n < 10))).collect();
        m.add_observation(Observation::Interface {
            points,
            ids,
            weight: 5.0,
        })
        .unwrap();
        m.add_support_constraint(SupportConstraint::DirectionalRegularisation {
            directions: Arc::new(Vertical),
            weight: 0.5,
        })
        .unwrap();
        m
    };
    compare(make, 1e-10, 1e-6, 0.25);
}

/// Active value bounds and an active pair bound.
fn with_bounds() -> FdiMethod {
    let g = grid([17; 3]);
    let mut m = method(g, wave);
    m.add_observation(Observation::ValueBound {
        points: [at(&g, [0.52, 0.51, 0.48]), at(&g, [0.26, 0.72, 0.21])].concat(),
        lower: vec![0.9, f64::NEG_INFINITY],
        upper: vec![f64::INFINITY, 0.0],
        weights: vec![1.0; 2],
    })
    .unwrap();
    m.add_observation(Observation::PairBound {
        points_a: at(&g, [0.16, 0.22, 0.37]).to_vec(),
        points_b: at(&g, [0.78, 0.22, 0.37]).to_vec(),
        lower: vec![0.8],
        upper: vec![f64::INFINITY],
        weights: vec![1.0],
    })
    .unwrap();
    m
}

#[test]
fn bounds_give_the_same_field_in_fewer_iterations() {
    compare(with_bounds, 1e-10, 1e-6, 0.25);
}

#[test]
fn single_precision_converges() {
    for make in [with_bounds, || method(grid([24, 18, 15]), wave)] {
        let (exact, _) = solve(make(), "jacobi", 1e-10);
        let mut m = make();
        m.set_setting("precision", SettingValue::Text("f32".into()))
            .unwrap();
        let (values, _) = solve(m, "multigrid", 1e-5);
        for (x, y) in values.iter().zip(&exact) {
            assert!((x - y).abs() < 1e-2, "{x} and {y}");
        }
    }
}

fn problem() -> Problem {
    let mut p = Problem::new([0.0; 3], [30; 3], [1.0; 3]).unwrap();
    p.add_value(&[3.0, 4.0, 5.0, 20.0, 9.0, 25.0], &[0.0, 1.0], &[1.0; 2])
        .unwrap();
    p.add_normal(&[9.0, 9.0, 9.0], &[0.0, 0.0, 0.1], &[1.0])
        .unwrap();
    p
}

#[test]
fn the_memory_is_in_the_estimate_and_in_the_budget() {
    let mut s = Settings {
        preconditioner: Preconditioner::Multigrid,
        ..Settings::default()
    };
    let estimate = problem().estimate_memory(&s).unwrap().total;
    let (_, report) = problem().solve(s.clone()).unwrap();
    assert!(report.peak_bytes > 150 * 27_000, "{}", report.peak_bytes);
    assert!(
        report.peak_bytes <= estimate,
        "{} of {estimate}",
        report.peak_bytes
    );
    s.budget_bytes = Some(report.peak_bytes / 2);
    let error = problem().solve(s).err();
    assert!(
        matches!(error, Some(CoreError::OverBudget { .. })),
        "{error:?}"
    );
}

#[test]
fn an_unknown_preconditioner_is_an_error() {
    let mut m = method(grid([5; 3]), wave);
    for value in [SettingValue::Text("ilu".into()), SettingValue::Int(1)] {
        assert!(m.set_setting("preconditioner", value).is_err());
    }
}
