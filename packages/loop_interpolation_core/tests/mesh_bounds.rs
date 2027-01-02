//! Value bounds and pair bounds with the mesh methods (FR-013).
//!
//! The field data are values of `f = x`. A constant gradient has no
//! regularisation cost, so the solve without bounds gives `f = x`. The bounds
//! are active (they move the field away from `f = x`) or inactive (`f = x`
//! obeys them, so the field does not change).

use std::sync::Arc;

use loop_common_core::error::CoreError;
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::interpolator::{Interpolator, SettingValue, setting};
use loop_common_core::mesh::{NO_NEIGHBOUR, Order, TetraSupport};
use loop_common_core::observation::Observation;
use loop_common_core::report::SolveReport;
use loop_interpolation_core::mesh_method::MeshMethod;

const ORDERS: [Order; 2] = [Order::P1, Order::P2];

/// Number of field data points.
const N_DATA: usize = 30;

/// Range of the field data `f = x` on `[0, 4]^3`.
const RANGE: f64 = 4.0;

/// Permitted error of a bound and of the field without bounds.
const TOL: f64 = 1e-3 * RANGE;

/// Points where the field data want a value of 3.
const BOUND_POINTS: [f64; 15] = [
    3.0, 0.7, 0.6, //
    3.0, 1.4, 2.7, //
    3.0, 2.2, 1.3, //
    3.0, 3.1, 3.4, //
    3.0, 2.6, 2.1,
];

/// Points where the field data want a value of 1.
const LOWER_POINTS: [f64; 15] = [
    1.0, 0.7, 0.6, //
    1.0, 1.4, 2.7, //
    1.0, 2.2, 1.3, //
    1.0, 3.1, 3.4, //
    1.0, 2.6, 2.1,
];

/// Points of the pair bound. The field data want `f(a) = 1` and `f(b) = 0`.
const A: [f64; 3] = [1.0, 2.3, 1.7];
const B: [f64; 3] = [0.0, 1.6, 2.4];

const OUTSIDE: [f64; 3] = [9.0, 1.0, 1.0];

/// A method on a mesh of 4x4x4 cells over `[0, 4]^3`, with the field data.
fn method(order: Order) -> MeshMethod {
    // `nsteps` counts nodes.
    let grid = StructuredGrid3D::new([0.0; 3], [5; 3], [1.0; 3]);
    let mesh = Arc::new(TetraSupport::from_grid(&grid, order, None).expect("a mesh"));
    let points = data_points(&mesh);
    let mut m = match order {
        Order::P1 => MeshMethod::new_pli(mesh),
        Order::P2 => MeshMethod::new_p2(mesh),
    }
    .expect("a method");
    add_values(&mut m, points);
    m
}

/// `N_DATA` points inside the box.
///
/// The first points are in the elements that have only one neighbour (the
/// corners of the box). Without them the P2 system of a split grid is singular.
fn data_points(mesh: &TetraSupport) -> Vec<f64> {
    let mut points: Vec<f64> = (0..mesh.n_elements())
        .filter(|&e| {
            let n = mesh.neighbours(e);
            n.iter().filter(|&&i| i != NO_NEIGHBOUR).count() == 1
        })
        .flat_map(|e| mesh.barycentre(e))
        .collect();
    assert!(!points.is_empty() && points.len() < 3 * N_DATA);
    // A low discrepancy sequence for the other points.
    let mut i = 0.0;
    while points.len() < 3 * N_DATA {
        i += 1.0;
        points.extend([2f64, 3.0, 5.0].map(|p| 0.1 + 3.8 * (i * p.sqrt()).fract()));
    }
    points
}

/// Add value data of `f = x` at `points`.
fn add_values(m: &mut MeshMethod, points: Vec<f64>) {
    let values: Vec<f64> = points.chunks(3).map(|p| p[0]).collect();
    let weights = vec![1.0; values.len()];
    m.add_observation(Observation::Value {
        points,
        values,
        weights,
    })
    .expect("the field data");
}

/// A bound `lower <= f <= upper` at `points`.
fn value_bound(points: &[f64], lower: f64, upper: f64, weight: f64) -> Observation {
    let n = points.len() / 3;
    Observation::ValueBound {
        points: points.to_vec(),
        lower: vec![lower; n],
        upper: vec![upper; n],
        weights: vec![weight; n],
    }
}

/// A bound `lower <= f(a) - f(b) <= upper` for each pair of points.
fn pair_bound(a: &[f64], b: &[f64], lower: f64, upper: f64, weight: f64) -> Observation {
    let n = a.len() / 3;
    Observation::PairBound {
        points_a: a.to_vec(),
        points_b: b.to_vec(),
        lower: vec![lower; n],
        upper: vec![upper; n],
        weights: vec![weight; n],
    }
}

fn solve(m: &mut MeshMethod, order: Order) -> SolveReport {
    m.solve()
        .unwrap_or_else(|e| panic!("{order:?}: solve: {e}"))
}

fn evaluate(m: &MeshMethod, points: &[f64]) -> Vec<f64> {
    m.evaluate(points).expect("evaluate")
}

/// Number of items that the report gives as dropped for `name`.
fn dropped(report: &SolveReport, name: &str) -> usize {
    report
        .dropped
        .iter()
        .filter(|d| d.constraint.as_str() == name)
        .map(|d| d.count)
        .sum()
}

#[test]
fn value_bound_holds_the_field_below_the_upper_bound() {
    for order in ORDERS {
        let mut free = method(order);
        solve(&mut free, order);
        for f in evaluate(&free, &BOUND_POINTS) {
            assert!((f - 3.0).abs() <= TOL, "{order:?}: free value {f}");
        }

        let mut m = method(order);
        m.add_observation(value_bound(&BOUND_POINTS, f64::NEG_INFINITY, 1.0, 1.0))
            .expect("a value bound");
        solve(&mut m, order);
        for f in evaluate(&m, &BOUND_POINTS) {
            assert!(f <= 1.0 + TOL, "{order:?}: bounded value {f}");
        }
    }
}

#[test]
fn pair_bound_holds_the_difference_below_the_upper_bound() {
    for order in ORDERS {
        let difference = |m: &MeshMethod| evaluate(m, &A)[0] - evaluate(m, &B)[0];
        let with_pair_data = || {
            let mut m = method(order);
            add_values(&mut m, [A, B].concat());
            m
        };

        let mut free = with_pair_data();
        solve(&mut free, order);
        let d = difference(&free);
        assert!((d - 1.0).abs() <= TOL, "{order:?}: free difference {d}");

        let mut m = with_pair_data();
        m.add_observation(pair_bound(&A, &B, f64::NEG_INFINITY, 0.0, 1.0))
            .expect("a pair bound");
        solve(&mut m, order);
        let d = difference(&m);
        assert!(d <= TOL, "{order:?}: bounded difference {d}");
    }
}

#[test]
fn value_bound_holds_the_field_above_the_lower_bound() {
    for order in ORDERS {
        let mut free = method(order);
        solve(&mut free, order);
        for f in evaluate(&free, &LOWER_POINTS) {
            assert!((f - 1.0).abs() <= TOL, "{order:?}: free value {f}");
        }

        let mut m = method(order);
        m.add_observation(value_bound(&LOWER_POINTS, 2.0, f64::INFINITY, 1.0))
            .expect("a value bound");
        solve(&mut m, order);
        for f in evaluate(&m, &LOWER_POINTS) {
            assert!(f >= 2.0 - TOL, "{order:?}: bounded value {f}");
        }
    }
}

#[test]
fn pair_bound_holds_the_difference_above_the_lower_bound() {
    for order in ORDERS {
        let mut m = method(order);
        add_values(&mut m, [A, B].concat());
        // The field data want a difference of 1.
        m.add_observation(pair_bound(&A, &B, 2.0, f64::INFINITY, 1.0))
            .expect("a pair bound");
        solve(&mut m, order);
        let d = evaluate(&m, &A)[0] - evaluate(&m, &B)[0];
        assert!(d >= 2.0 - TOL, "{order:?}: bounded difference {d}");
    }
}

#[test]
fn inactive_bounds_do_not_change_the_field() {
    let points = [BOUND_POINTS.as_slice(), &A, &B].concat();
    for order in ORDERS {
        let mut free = method(order);
        solve(&mut free, order);
        let expected = evaluate(&free, &points);

        // A loose upper bound only, then loose bounds on the two sides.
        for lower in [f64::NEG_INFINITY, -10.0] {
            let mut m = method(order);
            m.add_observation(value_bound(&BOUND_POINTS, lower, 10.0, 1.0))
                .expect("a value bound");
            m.add_observation(pair_bound(&A, &B, lower, 10.0, 1.0))
                .expect("a pair bound");
            solve(&mut m, order);
            for (f, e) in evaluate(&m, &points).iter().zip(&expected) {
                assert!(
                    (f - e).abs() <= TOL,
                    "{order:?}: lower {lower}: value {f}, without bounds {e}"
                );
            }
        }
    }
}

#[test]
fn lower_above_upper_is_rejected() {
    for order in ORDERS {
        let mut m = method(order);
        for bad in [
            Observation::ValueBound {
                points: A.to_vec(),
                lower: vec![3.0],
                upper: vec![1.0],
                weights: vec![1.0],
            },
            Observation::PairBound {
                points_a: A.to_vec(),
                points_b: B.to_vec(),
                lower: vec![3.0],
                upper: vec![1.0],
                weights: vec![1.0],
            },
        ] {
            let result = m.add_observation(bad);
            assert!(
                matches!(result, Err(CoreError::InvalidInput { .. })),
                "{order:?}: {result:?}"
            );
        }
    }
}

#[test]
fn bounds_outside_the_mesh_are_dropped_and_counted() {
    for order in ORDERS {
        let mut m = method(order);
        let points = [A, OUTSIDE].concat();
        m.add_observation(value_bound(&points, f64::NEG_INFINITY, 10.0, 1.0))
            .expect("a value bound");
        // Pair 1: `a` is outside. Pair 2: `b` is outside. Pair 3 is inside.
        let a = [OUTSIDE, A, A].concat();
        let b = [B, OUTSIDE, B].concat();
        m.add_observation(pair_bound(&a, &b, f64::NEG_INFINITY, 10.0, 1.0))
            .expect("a pair bound");
        let report = solve(&mut m, order);
        assert_eq!(dropped(&report, "value_bound"), 1, "{order:?}");
        assert_eq!(dropped(&report, "pair_bound"), 2, "{order:?}");
    }
}

#[test]
fn bound_weights_are_checked() {
    for order in ORDERS {
        let mut m = method(order);
        for weight in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            for bad in [
                value_bound(&A, f64::NEG_INFINITY, 1.0, weight),
                pair_bound(&A, &B, f64::NEG_INFINITY, 0.0, weight),
            ] {
                let result = m.add_observation(bad);
                assert!(
                    matches!(result, Err(CoreError::InvalidInput { .. })),
                    "{order:?}: weight {weight}: {result:?}"
                );
            }
        }
    }
}

#[test]
fn bound_weights_are_not_used() {
    for order in ORDERS {
        let values = |weight: f64| {
            let mut m = method(order);
            m.add_observation(value_bound(&BOUND_POINTS, f64::NEG_INFINITY, 1.0, weight))
                .expect("a value bound");
            m.add_observation(pair_bound(&A, &B, f64::NEG_INFINITY, 0.0, weight))
                .expect("a pair bound");
            solve(&mut m, order);
            m.values().to_vec()
        };
        assert_eq!(values(1.0), values(100.0), "{order:?}");
    }
}

#[test]
fn solve_stopped_at_max_iter_keeps_the_last_iterate() {
    for order in ORDERS {
        let mut m = method(order);
        m.add_observation(value_bound(&BOUND_POINTS, f64::NEG_INFINITY, 1.0, 1.0))
            .expect("a value bound");
        m.set_setting(setting::MAX_ITER, SettingValue::Int(3))
            .expect("max_iter");
        let report = solve(&mut m, order);
        assert!(!report.converged, "{order:?}");
        // The report is that of the last iterate, which is the stored field.
        let violation = evaluate(&m, &BOUND_POINTS)
            .iter()
            .fold(0.0f64, |a, f| a.max(f - 1.0));
        assert!(
            (report.max_violation - violation).abs() <= 1e-9,
            "{order:?}: report {}, field {violation}",
            report.max_violation
        );
        assert!(
            report
                .warnings
                .iter()
                .any(|w| w == "admm did not converge: outer_iterations=3"),
            "{order:?}: {:?}",
            report.warnings
        );
        assert!(m.values().iter().all(|v| v.is_finite()), "{order:?}");
    }
}

#[test]
fn contradictory_bounds_are_infeasible() {
    for order in ORDERS {
        let mut m = method(order);
        m.add_observation(value_bound(&BOUND_POINTS, f64::NEG_INFINITY, 1.0, 1.0))
            .expect("an upper bound");
        m.add_observation(value_bound(&BOUND_POINTS, 3.0, f64::INFINITY, 1.0))
            .expect("a lower bound");
        let result = m.solve();
        assert!(
            matches!(result, Err(CoreError::Infeasible { .. })),
            "{order:?}: {result:?}"
        );
    }
}

/// The field data have a large weight and the bound is feasible.
#[test]
fn large_data_weight_is_not_infeasible() {
    for order in ORDERS {
        for weight in [1e2, 1e4] {
            let mut m = method(order);
            m.add_observation(Observation::Value {
                points: BOUND_POINTS.to_vec(),
                values: vec![3.0; 5],
                weights: vec![weight; 5],
            })
            .expect("the heavy data");
            m.add_observation(value_bound(&BOUND_POINTS, f64::NEG_INFINITY, 1.0, 1.0))
                .expect("a value bound");
            let report = solve(&mut m, order);
            assert!(
                report.converged,
                "{order:?}: weight {weight}: {:?}",
                report.warnings
            );
            for f in evaluate(&m, &BOUND_POINTS) {
                assert!(f <= 1.0 + TOL, "{order:?}: weight {weight}: value {f}");
            }
        }
    }
}
