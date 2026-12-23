//! Tests of the setting `multigrid_levels` of `FdiMethod`: solve on coarse grids
//! first, and use each field as the start of the next finer grid.

use std::sync::Arc;

use loop_common_core::evaluate::VectorEvaluator;
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::interpolator::{Interpolator, SettingValue};
use loop_common_core::observation::Observation;
use loop_common_core::report::SolveReport;
use loop_common_core::support_constraint::SupportConstraint;
use loop_interpolation_core::fdi_method::FdiMethod;

/// The z direction at each point.
struct Vertical;

impl VectorEvaluator for Vertical {
    fn vectors(&self, points: &[f64]) -> Vec<f64> {
        [0.0, 0.0, 1.0].repeat(points.len() / 3)
    }
}

/// Always `n` vectors, so only a grid with `n` nodes accepts them.
struct FixedCount(usize);

impl VectorEvaluator for FixedCount {
    fn vectors(&self, _points: &[f64]) -> Vec<f64> {
        [0.0, 0.0, 1.0].repeat(self.0)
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

fn solve(mut m: FdiMethod, levels: i64) -> (Vec<f64>, SolveReport) {
    m.set_setting("tol", SettingValue::Float(1e-10)).unwrap();
    m.set_setting("max_iter", SettingValue::Int(100_000))
        .unwrap();
    m.set_setting("multigrid_levels", SettingValue::Int(levels))
        .unwrap();
    let report = m.solve().unwrap();
    assert!(report.converged);
    (m.values().to_vec(), report)
}

fn assert_same(a: &[f64], b: &[f64]) {
    assert_eq!(a.len(), b.len());
    for (n, (x, y)) in a.iter().zip(b).enumerate() {
        assert!((x - y).abs() < 1e-5, "node {n}: {x} and {y}");
    }
}

/// The last axis of the grid is too thin to lose cells. The origin is large, and the
/// steps are not exact in binary, so a border node must not round out of the coarse grid.
#[test]
fn field_is_the_plain_field_with_fewer_iterations() {
    let grid = StructuredGrid3D::new([7.1e6, -3.3e5, 0.7], [20, 17, 6], [0.1, 0.3, 0.7]);
    let (plain, plain_report) = solve(method(grid, wave), 1);
    for levels in [2, 3, 9] {
        let (values, report) = solve(method(grid, wave), levels);
        assert_same(&values, &plain);
        assert!(report.warnings.is_empty(), "{:?}", report.warnings);
        assert!(
            report.iterations < plain_report.iterations,
            "{levels} levels: {} iterations, plain: {}",
            report.iterations,
            plain_report.iterations
        );
    }
}

/// A plane has no curvature: the coarse field is the solution of all grids.
#[test]
fn plane_is_solved_on_the_coarse_grid() {
    let grid = StructuredGrid3D::new([0.0; 3], [17; 3], [1.0; 3]);
    let plane = |u: [f64; 3]| 0.3 * u[0] + 0.2 * u[1] + 0.9 * u[2];
    let (values, report) = solve(method(grid, plane), 3);
    for (flat, v) in values.iter().enumerate() {
        let (i, j, k) = grid.node_ijk(flat);
        let want = plane([i, j, k].map(|n| n as f64 / 16.0));
        assert!((v - want).abs() < 1e-5, "node {flat}: {v}, want {want}");
    }
    assert!(report.iterations <= 10, "{} iterations", report.iterations);
}

#[test]
fn support_constraints_are_evaluated_on_each_grid() {
    let grid = StructuredGrid3D::new([0.0; 3], [17; 3], [1.0; 3]);
    let with = |directions: Arc<dyn VectorEvaluator>| {
        let mut m = method(grid, wave);
        m.add_support_constraint(SupportConstraint::DirectionalRegularisation {
            directions,
            weight: 2.0,
        })
        .unwrap();
        m
    };
    let (plain, _) = solve(with(Arc::new(Vertical)), 1);
    let (values, report) = solve(with(Arc::new(Vertical)), 3);
    assert_same(&values, &plain);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);

    // The coarse solves fail here. The solve goes on without a start value.
    let (values, report) = solve(with(Arc::new(FixedCount(grid.n_nodes()))), 3);
    assert_same(&values, &plain);
    assert_eq!(report.warnings.len(), 2, "{:?}", report.warnings);
    assert!(report.warnings[0].starts_with("multigrid"));
}

/// The multipliers of the bounds go from grid to grid, so the ADMM loop does not
/// start again on the support grid.
#[test]
fn bounds_need_fewer_iterations() {
    let grid = StructuredGrid3D::new([0.0; 3], [17; 3], [1.0; 3]);
    let with_bounds = || {
        let mut m = method(grid, wave);
        // The free field breaks both bounds.
        m.add_observation(Observation::ValueBound {
            points: vec![8.3, 8.1, 7.7, 4.2, 11.6, 3.4],
            lower: vec![0.9, f64::NEG_INFINITY],
            upper: vec![f64::INFINITY, 0.0],
            weights: vec![1.0; 2],
        })
        .unwrap();
        m.add_observation(Observation::PairBound {
            points_a: vec![2.5, 3.5, 6.0],
            points_b: vec![12.5, 3.5, 6.0],
            lower: vec![0.8],
            upper: vec![f64::INFINITY],
            weights: vec![1.0],
        })
        .unwrap();
        m
    };
    let (plain, plain_report) = solve(with_bounds(), 1);
    let (values, report) = solve(with_bounds(), 3);
    for (n, (x, y)) in values.iter().zip(&plain).enumerate() {
        // The default ADMM tolerance is loose, so the two fields are not closer.
        assert!((x - y).abs() < 1e-2, "node {n}: {x} and {y}");
    }
    assert!(report.max_violation < 1e-4, "{}", report.max_violation);
    assert!(
        4 * report.iterations < 3 * plain_report.iterations,
        "{} iterations, plain: {}",
        report.iterations,
        plain_report.iterations
    );
}

#[test]
fn levels_must_be_one_or_more() {
    let grid = StructuredGrid3D::new([0.0; 3], [5; 3], [1.0; 3]);
    let mut m = FdiMethod::new(grid, None).unwrap();
    for bad in [SettingValue::Int(0), SettingValue::Float(2.0)] {
        assert!(m.set_setting("multigrid_levels", bad).is_err());
    }
}
