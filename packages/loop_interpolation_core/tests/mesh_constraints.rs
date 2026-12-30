//! Settings, capabilities and input checks of the mesh methods, and the solve
//! scenarios and edge cases of user story 1.
//!
//! Most solves use the mesh of 4x4x4 cells over `[0, 4]^3` and the field
//! `f = x + 2y - z`. A linear field has no regularisation cost, so exact data
//! give the exact field.

use std::sync::Arc;

use loop_common_core::error::CoreError;
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::interpolator::{Interpolator, SettingValue, setting};
use loop_common_core::mesh::{NO_NEIGHBOUR, Order, Orientation, TetraSupport};
use loop_common_core::observation::{Observation, ObservationKind};
use loop_common_core::report::{DroppedCount, SolveReport};
use loop_common_core::support_constraint::SupportConstraintKind;
use loop_interpolation_core::mesh_method::MeshMethod;
use loop_interpolation_core::mesh_method::method::{SAMPLE_RULE, STEEPNESS_WEIGHT};

/// A mesh of 3x3x3 cells on the unit cube.
fn mesh(order: Order) -> Arc<TetraSupport> {
    // `nsteps` counts nodes.
    let grid = StructuredGrid3D::new([0.0; 3], [4; 3], [1.0 / 3.0; 3]);
    Arc::new(TetraSupport::from_grid(&grid, order, None).expect("a mesh"))
}

fn pli() -> MeshMethod {
    MeshMethod::new_pli(mesh(Order::P1)).expect("a PLI method")
}

fn p2() -> MeshMethod {
    MeshMethod::new_p2(mesh(Order::P2)).expect("a P2 method")
}

/// Check that `result` is `InvalidInput` for `name`.
fn assert_invalid<T>(result: Result<T, CoreError>, name: &str) {
    match result.err() {
        Some(CoreError::InvalidInput { constraint, .. }) => assert_eq!(constraint, name),
        other => panic!("expected InvalidInput for {name}, got {other:?}"),
    }
}

/// Check that `m` does not accept the setting `name`.
fn assert_unsupported(m: &mut MeshMethod, name: &str, value: SettingValue) {
    let method = m.capabilities().method.to_string();
    assert_eq!(
        m.set_setting(name, value),
        Err(CoreError::UnsupportedSetting {
            setting: name.into(),
            method,
        })
    );
}

#[test]
fn constructors_reject_a_mesh_of_the_wrong_order() {
    assert_invalid(MeshMethod::new_pli(mesh(Order::P2)), "mesh");
    assert_invalid(MeshMethod::new_p2(mesh(Order::P1)), "mesh");
}

#[test]
fn capabilities_list_the_kinds_and_settings() {
    let pli_settings = [
        setting::TOL,
        setting::RTOL,
        setting::ATOL,
        setting::MAX_ITER,
        setting::RIDGE_FACTOR,
        setting::REGULARISATION,
    ];
    let mut p2_settings = pli_settings.to_vec();
    p2_settings.extend([STEEPNESS_WEIGHT, SAMPLE_RULE]);

    for (m, name, settings) in [
        (pli(), "pli", pli_settings.to_vec()),
        (p2(), "p2", p2_settings),
    ] {
        let caps = m.capabilities();
        assert_eq!(caps.method, name);
        assert_eq!(caps.settings, settings);
        assert_eq!(caps.observations.len(), 7);
        for kind in [
            ObservationKind::Value,
            ObservationKind::Gradient,
            ObservationKind::Normal,
            ObservationKind::Tangent,
            ObservationKind::Interface,
            ObservationKind::ValueBound,
            ObservationKind::PairBound,
        ] {
            assert!(caps.observations.contains(&kind), "{name}: {kind:?}");
        }
        assert_eq!(caps.support_constraints.len(), 4);
        for kind in [
            SupportConstraintKind::FixedValues,
            SupportConstraintKind::GradientOrthogonal,
            SupportConstraintKind::GradientNorm,
            SupportConstraintKind::DirectionalRegularisation,
        ] {
            assert!(caps.support_constraints.contains(&kind), "{name}: {kind:?}");
        }
    }
}

#[test]
fn supported_settings_are_accepted() {
    for mut m in [pli(), p2()] {
        for (name, value) in [
            (setting::TOL, SettingValue::Float(1e-6)),
            (setting::MAX_ITER, SettingValue::Int(100)),
            (setting::RIDGE_FACTOR, SettingValue::Float(1e-8)),
            (setting::REGULARISATION, SettingValue::Float(0.1)),
        ] {
            assert_eq!(m.set_setting(name, value), Ok(()), "{name}");
        }
    }
    let mut m = p2();
    assert_eq!(
        m.set_setting(STEEPNESS_WEIGHT, SettingValue::Float(0.02)),
        Ok(())
    );
    for rule in ["centroid", "gauss4"] {
        let value = SettingValue::Text(rule.into());
        assert_eq!(m.set_setting(SAMPLE_RULE, value), Ok(()), "{rule}");
    }
}

#[test]
fn pli_rejects_the_p2_settings() {
    let mut m = pli();
    assert_unsupported(&mut m, STEEPNESS_WEIGHT, SettingValue::Float(0.02));
    assert_unsupported(&mut m, SAMPLE_RULE, SettingValue::Text("centroid".into()));
}

#[test]
fn constant_norm_is_accepted_only_when_off() {
    for mut m in [pli(), p2()] {
        assert_unsupported(&mut m, setting::CONSTANT_NORM, SettingValue::Bool(true));
        assert_eq!(
            m.set_setting(setting::CONSTANT_NORM, SettingValue::Bool(false)),
            Ok(())
        );
        assert_unsupported(
            &mut m,
            setting::CONSTANT_NORM_ITERATIONS,
            SettingValue::Int(2),
        );
        assert_unsupported(&mut m, setting::PRECISION, SettingValue::Text("f64".into()));
    }
}

#[test]
fn wrong_setting_values_are_rejected() {
    let mut m = pli();
    let value = SettingValue::Text("0.1".into());
    assert_invalid(
        m.set_setting(setting::REGULARISATION, value),
        setting::REGULARISATION,
    );
    let mut m = p2();
    let value = SettingValue::Text("bogus".into());
    assert_invalid(m.set_setting(SAMPLE_RULE, value), SAMPLE_RULE);
}

#[test]
fn unsupported_setting_text_names_the_setting_and_the_method() {
    let error = pli()
        .set_setting(STEEPNESS_WEIGHT, SettingValue::Float(0.02))
        .expect_err("PLI has no steepness weight");
    let text = error.to_string();
    assert!(text.contains(STEEPNESS_WEIGHT), "{text}");
    assert!(text.contains("pli"), "{text}");
}

#[test]
fn set_start_checks_the_length() {
    for mut m in [pli(), p2()] {
        assert_invalid(m.set_start(&[0.0; 3]), "start");
    }
    let n_nodes = mesh(Order::P1).n_nodes();
    assert_eq!(pli().set_start(&vec![0.0; n_nodes]), Ok(()));
}

#[test]
fn set_start_rejects_values_that_are_not_finite() {
    for (mut m, order) in [(pli(), Order::P1), (p2(), Order::P2)] {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut x0 = vec![0.0; mesh(order).n_nodes()];
            x0[1] = bad;
            assert_invalid(m.set_start(&x0), "start");
        }
    }
}

#[test]
fn values_are_empty_before_solve() {
    assert!(pli().values().is_empty());
    assert!(p2().values().is_empty());
}

#[test]
fn evaluation_before_solve_is_an_error() {
    let point = [0.5; 3];
    for m in [pli(), p2()] {
        assert_invalid(m.evaluate(&point), "solution");
        assert_invalid(m.evaluate_gradient(&point), "solution");
        assert_invalid(m.evaluate_d2(&point), "solution");
    }
}

#[test]
fn value_observation_checks_the_array_lengths() {
    let observation = |values: Vec<f64>, weights: Vec<f64>| Observation::Value {
        points: vec![0.25, 0.25, 0.25, 0.75, 0.75, 0.75],
        values,
        weights,
    };
    for mut m in [pli(), p2()] {
        assert_eq!(
            m.add_observation(observation(vec![0.0, 1.0], vec![1.0, 1.0])),
            Ok(())
        );
        for bad in [
            observation(vec![0.0], vec![1.0, 1.0]),
            observation(vec![0.0, 1.0], vec![1.0]),
        ] {
            let result = m.add_observation(bad);
            assert!(
                matches!(result, Err(CoreError::InvalidInput { .. })),
                "{result:?}"
            );
        }
    }
}

/// Number of field data points.
const N_DATA: usize = 30;

/// Points inside `[0, 4]^3` that are not data points.
const PROBES: [f64; 12] = [
    0.3, 0.4, 0.2, //
    1.7, 2.9, 0.6, //
    3.8, 1.2, 3.3, //
    2.4, 2.1, 2.6,
];

/// The gradient of `linear`.
const DIRECTION: [f64; 3] = [1.0, 2.0, -1.0];

fn linear([x, y, z]: [f64; 3]) -> f64 {
    x + 2.0 * y - z
}

/// A field that the mesh cannot give without a regularisation cost.
fn curved([x, y, z]: [f64; 3]) -> f64 {
    0.5 * x * x + 0.25 * y * z - z
}

/// A mesh of 4x4x4 cells over `[0, 4]^3`.
fn box_mesh(order: Order) -> Arc<TetraSupport> {
    // `nsteps` counts nodes.
    let grid = StructuredGrid3D::new([0.0; 3], [5; 3], [1.0; 3]);
    Arc::new(TetraSupport::from_grid(&grid, order, None).expect("a mesh"))
}

/// A method for the order of `mesh`, with a tight solver tolerance, so that
/// the tests see the field and not the solver error.
fn method_on(mesh: Arc<TetraSupport>) -> MeshMethod {
    let mut m = match mesh.order() {
        Order::P1 => MeshMethod::new_pli(mesh),
        Order::P2 => MeshMethod::new_p2(mesh),
    }
    .expect("a method");
    set(&mut m, setting::TOL, SettingValue::Float(1e-12));
    set(&mut m, setting::MAX_ITER, SettingValue::Int(100_000));
    m
}

/// `N_DATA` points inside `[0, 4]^3`.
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
    assert!(points.len() < 3 * N_DATA);
    let mut i = 0;
    while points.len() < 3 * N_DATA {
        i += 1;
        for step in [0.819_172_5, 0.671_043_6, 0.549_700_5] {
            points.push(4.0 * (f64::from(i) * step).fract());
        }
    }
    points
}

/// Value observations with weight 1.
fn value(points: &[f64], values: Vec<f64>) -> Observation {
    Observation::Value {
        points: points.to_vec(),
        weights: vec![1.0; values.len()],
        values,
    }
}

fn field_at(points: &[f64], f: fn([f64; 3]) -> f64) -> Vec<f64> {
    points.as_chunks::<3>().0.iter().map(|&p| f(p)).collect()
}

/// A method on the box mesh with `N_DATA` values of `f`.
fn with_data(order: Order, f: fn([f64; 3]) -> f64) -> MeshMethod {
    let mesh = box_mesh(order);
    let points = data_points(&mesh);
    let mut m = method_on(mesh);
    m.add_observation(value(&points, field_at(&points, f)))
        .expect("good data");
    m
}

fn set(m: &mut MeshMethod, name: &str, value: SettingValue) {
    m.set_setting(name, value).expect(name);
}

/// Solve and check that the solver converged.
fn solve(m: &mut MeshMethod) -> SolveReport {
    let report = m.solve().expect("a solve");
    assert!(report.converged, "{report:?}");
    report
}

fn dropped(constraint: ObservationKind, count: usize) -> DroppedCount {
    DroppedCount {
        constraint: constraint.into(),
        count,
    }
}

fn assert_close(actual: &[f64], expected: &[f64], tol: f64) {
    assert_eq!(actual.len(), expected.len());
    for (i, (a, e)) in actual.iter().zip(expected).enumerate() {
        assert!((a - e).abs() <= tol, "index {i}: {a} and {e}");
    }
}

/// Largest difference of two slices of the same length.
fn max_difference(a: &[f64], b: &[f64]) -> f64 {
    assert_eq!(a.len(), b.len());
    a.iter().zip(b).fold(0.0, |m, (a, b)| m.max((a - b).abs()))
}

#[test]
fn a_point_outside_the_mesh_has_no_value() {
    let mut m = with_data(Order::P1, linear);
    solve(&mut m);
    // Two points outside, one point that is not finite and one point inside.
    #[rustfmt::skip]
    let points = [
        -1.0, 1.0, 1.0,
        9.0, 1.0, 1.0,
        f64::NAN, 1.0, 1.0,
        1.0, 1.5, 2.0,
    ];

    let values = m.evaluate(&points).expect("values");
    assert!(values[..3].iter().all(|v| v.is_nan()), "{values:?}");
    assert_close(&values[3..], &[linear([1.0, 1.5, 2.0])], 1e-6);

    let gradients = m.evaluate_gradient(&points).expect("gradients");
    assert!(gradients[..9].iter().all(|v| v.is_nan()), "{gradients:?}");
    assert_close(&gradients[9..], &DIRECTION, 1e-6);
}

#[test]
fn evaluation_checks_the_number_of_values() {
    for order in [Order::P1, Order::P2] {
        let mut m = with_data(order, linear);
        solve(&mut m);
        let bad = [1.0; 4];
        for result in [m.evaluate(&bad), m.evaluate_gradient(&bad)] {
            assert!(
                matches!(result, Err(CoreError::InvalidInput { .. })),
                "{result:?}"
            );
        }
    }
}

#[test]
fn points_outside_the_mesh_are_dropped_and_counted() {
    let mut m = with_data(Order::P1, linear);
    let outside = [-1.0, 1.0, 1.0, 1.0, 5.0, 1.0, 1.0, 1.0, 9.0];
    m.add_observation(value(&outside, vec![100.0; 3]))
        .expect("an outside point is not an error");

    let report = solve(&mut m);

    assert_eq!(report.dropped, vec![dropped(ObservationKind::Value, 3)]);
    // The dropped points have no effect on the field.
    let values = m.evaluate(&PROBES).expect("values");
    assert_close(&values, &field_at(&PROBES, linear), 1e-6);
}

#[test]
fn non_finite_data_are_dropped_and_counted() {
    let mut m = with_data(Order::P1, linear);
    // A NaN value and a NaN point.
    let points = [1.0, 1.5, 2.0, f64::NAN, 1.0, 1.0];
    m.add_observation(value(&points, vec![f64::NAN, 100.0]))
        .expect("a NaN value is not an error");
    m.add_observation(Observation::Normal {
        points: vec![2.5, 1.5, 0.5],
        vectors: vec![f64::NAN, 0.0, 1.0],
        weights: vec![1.0],
    })
    .expect("a NaN vector is not an error");

    let report = solve(&mut m);

    assert_eq!(report.dropped.len(), 2, "{:?}", report.dropped);
    assert!(report.dropped.contains(&dropped(ObservationKind::Value, 2)));
    assert!(
        report
            .dropped
            .contains(&dropped(ObservationKind::Normal, 1))
    );
    let values = m.evaluate(&PROBES).expect("values");
    assert_close(&values, &field_at(&PROBES, linear), 1e-6);
}

#[test]
fn warm_start_needs_fewer_iterations() {
    let mut warm = with_data(Order::P1, linear);
    solve(&mut warm);
    set(
        &mut warm,
        setting::REGULARISATION,
        SettingValue::Float(0.05),
    );
    let second = solve(&mut warm);

    let mut cold = with_data(Order::P1, linear);
    set(
        &mut cold,
        setting::REGULARISATION,
        SettingValue::Float(0.05),
    );
    let from_zero = solve(&mut cold);

    assert!(
        second.iterations < from_zero.iterations,
        "{} and {}",
        second.iterations,
        from_zero.iterations
    );
}

#[test]
fn a_point_on_a_shared_node_is_in_the_lowest_element() {
    let mesh = box_mesh(Order::P1);
    let point = [1.0; 3];
    let node = mesh
        .nodes()
        .iter()
        .position(|&p| p == point)
        .expect("a node at the point");
    // In the order of the element index.
    let holders: Vec<usize> = (0..mesh.n_elements())
        .filter(|&e| mesh.element(e).contains(&(node as u32)))
        .collect();
    assert!(holders.len() > 1);
    let mut m = with_data(Order::P1, curved);
    solve(&mut m);

    // A P1 field is continuous, but its gradient is constant in each element.
    // So the gradient shows which element holds the point.
    let centres: Vec<f64> = holders.iter().flat_map(|&e| mesh.barycentre(e)).collect();
    let inside = m.evaluate_gradient(&centres).expect("gradients");
    let (lowest, others) = inside.split_at(3);
    assert!(
        others
            .as_chunks::<3>()
            .0
            .iter()
            .any(|g| max_difference(g, lowest) > 1e-3),
        "all elements at the node have the same gradient"
    );

    let gradient = m.evaluate_gradient(&point).expect("a gradient");
    assert_close(&gradient, lowest, 1e-10);
    let at_node = m.evaluate(&point).expect("a value");
    assert_close(&at_node, &[m.values()[node]], 1e-10);
    // The second run gives the same result.
    assert_eq!(m.evaluate_gradient(&point).expect("a gradient"), gradient);
    assert_eq!(m.evaluate(&point).expect("a value"), at_node);
}

#[test]
fn interface_points_have_equal_values() {
    // Three points of the plane x = 2.
    let interface = [2.0, 0.5, 0.7, 2.0, 3.2, 1.1, 2.0, 1.4, 3.6];
    // One value on each side. These two values do not fix the linear field:
    // the interface fixes the rest, and the solution is f = x.
    let sides = [0.5, 0.5, 0.5, 3.5, 3.5, 3.5];
    let method = || {
        let mut m = method_on(box_mesh(Order::P1));
        m.add_observation(value(&sides, vec![0.5, 3.5]))
            .expect("good data");
        m
    };
    let spread = |m: &MeshMethod| {
        let v = m.evaluate(&interface).expect("values");
        max_difference(&v, &[v[0]; 3])
    };

    // Without the interface the 3 values are not equal.
    let mut free = method();
    solve(&mut free);
    assert!(spread(&free) > 0.1, "{}", spread(&free));

    let mut m = method();
    m.add_observation(Observation::Interface {
        points: interface.to_vec(),
        ids: vec![1.0; 3],
        weight: 1.0,
    })
    .expect("good data");
    let report = solve(&mut m);

    assert!(report.dropped.is_empty(), "{:?}", report.dropped);
    assert!(spread(&m) <= 1e-6, "{}", spread(&m));
}

/// Ten points inside `[0, 4]^3`.
fn ten_points() -> Vec<f64> {
    (0..10)
        .flat_map(|i| {
            let t = f64::from(i);
            [0.2 + 0.37 * t, 3.7 - 0.33 * t, 0.3 + (0.71 * t) % 3.4]
        })
        .collect()
}

/// Check that the gradient is `DIRECTION` at the data points and at `PROBES`.
fn assert_direction(m: &MeshMethod) {
    for points in [ten_points(), PROBES.to_vec()] {
        let gradients = m.evaluate_gradient(&points).expect("gradients");
        assert_close(&gradients, &DIRECTION.repeat(points.len() / 3), 1e-3);
    }
}

#[test]
fn normal_data_give_the_gradient() {
    let mut m = method_on(box_mesh(Order::P1));
    m.add_observation(Observation::Normal {
        points: ten_points(),
        vectors: DIRECTION.repeat(10),
        weights: vec![1.0; 10],
    })
    .expect("good data");

    solve(&mut m);

    assert_direction(&m);
}

/// A method with only two values of `linear`. They do not fix the field: the
/// direction data of the caller must fix the direction of the gradient.
fn two_values() -> MeshMethod {
    let points = [0.5, 0.5, 0.5, 3.5, 3.5, 0.5];
    let mut m = method_on(box_mesh(Order::P1));
    m.add_observation(value(&points, field_at(&points, linear)))
        .expect("good data");
    m
}

#[test]
fn gradient_data_give_the_direction_of_the_gradient() {
    let mut m = two_values();
    m.add_observation(Observation::Gradient {
        points: ten_points(),
        vectors: DIRECTION.repeat(10),
        weights: vec![1.0; 10],
    })
    .expect("good data");

    solve(&mut m);

    assert_direction(&m);
}

#[test]
fn tangent_data_are_orthogonal_to_the_gradient() {
    let mut m = two_values();
    // Two vectors that are orthogonal to `DIRECTION`.
    for tangent in [[2.0, -1.0, 0.0], [1.0, 0.0, 1.0]] {
        m.add_observation(Observation::Tangent {
            points: ten_points(),
            vectors: tangent.repeat(10),
            weights: vec![1.0; 10],
            element_weighted: false,
        })
        .expect("good data");
    }

    solve(&mut m);

    assert_direction(&m);
}

/// Two copies of the box mesh in one support, with no shared node. The second
/// copy starts at x = 10.
fn two_boxes() -> Arc<TetraSupport> {
    let one = box_mesh(Order::P1);
    let n = one.n_nodes() as u32;
    let mut nodes = one.nodes().to_vec();
    nodes.extend(one.nodes().iter().map(|&[x, y, z]| [x + 10.0, y, z]));
    let mut elements: Vec<u32> = (0..one.n_elements())
        .flat_map(|e| one.element(e).to_vec())
        .collect();
    let second: Vec<u32> = elements.iter().map(|&i| i + n).collect();
    elements.extend(second);
    let mesh = TetraSupport::new(Order::P1, nodes, elements, None, Orientation::Any, None);
    Arc::new(mesh.expect("a mesh"))
}

#[test]
fn a_part_with_no_constraint_gives_a_warning() {
    let points = data_points(&box_mesh(Order::P1));
    let mut m = method_on(two_boxes());
    m.add_observation(value(&points, field_at(&points, linear)))
        .expect("good data");

    let report = solve(&mut m);

    let has = |part: &str| report.warnings.iter().any(|w| w.contains(part));
    assert!(has("mesh part 1"), "{:?}", report.warnings);
    assert!(!has("mesh part 0"), "{:?}", report.warnings);
    assert!(m.values().iter().all(|v| v.is_finite()));
    let values = m.evaluate(&PROBES).expect("values");
    assert_close(&values, &field_at(&PROBES, linear), 1e-6);
}

#[test]
fn non_convergence_keeps_the_last_iterate() {
    let mut m = with_data(Order::P1, linear);
    set(&mut m, setting::MAX_ITER, SettingValue::Int(3));

    let report = m.solve().expect("non-convergence is not an error");

    assert!(!report.converged);
    assert_eq!(m.values().len(), box_mesh(Order::P1).n_nodes());
    assert!(m.values().iter().all(|v| v.is_finite()));
    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.contains("did not converge")),
        "{:?}",
        report.warnings
    );
}

/// Solve, change the setting `name` to `new`, solve again and check that the
/// node values change.
fn assert_has_effect(order: Order, name: &str, new: f64) {
    let mut m = with_data(order, curved);
    solve(&mut m);
    let before = m.values().to_vec();

    set(&mut m, name, SettingValue::Float(new));
    solve(&mut m);

    let change = max_difference(&before, m.values());
    assert!(change > 1e-3, "{name}: the change is {change}");
}

#[test]
fn regularisation_changes_the_pli_values() {
    assert_has_effect(Order::P1, setting::REGULARISATION, 1.0);
}

#[test]
fn steepness_weight_changes_the_p2_values() {
    assert_has_effect(Order::P2, STEEPNESS_WEIGHT, 1.0);
}

#[test]
fn ridge_factor_changes_the_values() {
    assert_has_effect(Order::P1, setting::RIDGE_FACTOR, 1.0);
}

#[test]
fn setting_values_out_of_range_are_rejected() {
    for mut m in [pli(), p2()] {
        for (name, value) in [
            (setting::MAX_ITER, SettingValue::Int(0)),
            (setting::MAX_ITER, SettingValue::Int(-1)),
            (setting::REGULARISATION, SettingValue::Float(-1.0)),
            (setting::RIDGE_FACTOR, SettingValue::Float(-1.0)),
        ] {
            assert_invalid(m.set_setting(name, value), name);
        }
    }
    let value = SettingValue::Float(-1.0);
    assert_invalid(p2().set_setting(STEEPNESS_WEIGHT, value), STEEPNESS_WEIGHT);
}

/// Observations that `add_observation` must reject.
fn bad_observations() -> Vec<Observation> {
    let point = vec![0.5; 3];
    let two = vec![0.5; 6];
    let one = vec![1.0];
    let value_bound = |lower: f64, upper: f64| Observation::ValueBound {
        points: point.clone(),
        lower: vec![lower],
        upper: vec![upper],
        weights: one.clone(),
    };
    let pair_bound = |points_b: Vec<f64>, upper: f64| Observation::PairBound {
        points_a: point.clone(),
        points_b,
        lower: vec![0.0],
        upper: vec![upper],
        weights: one.clone(),
    };
    let weighted = |weight: f64| Observation::Value {
        points: point.clone(),
        values: one.clone(),
        weights: vec![weight],
    };
    vec![
        // `points` does not have 3 values for each point.
        value(&[0.5; 4], one.clone()),
        // `vectors` does not have 3 values for each point.
        Observation::Gradient {
            points: two.clone(),
            vectors: vec![1.0; 3],
            weights: vec![1.0; 2],
        },
        Observation::Normal {
            points: point.clone(),
            vectors: vec![1.0; 2],
            weights: one.clone(),
        },
        Observation::Tangent {
            points: point.clone(),
            vectors: vec![1.0; 6],
            weights: one.clone(),
            element_weighted: false,
        },
        // Other arrays with the wrong length.
        Observation::Interface {
            points: two.clone(),
            ids: one.clone(),
            weight: 1.0,
        },
        pair_bound(two.clone(), 1.0),
        // Bad bounds.
        value_bound(f64::NAN, 1.0),
        value_bound(0.0, f64::NAN),
        value_bound(2.0, 1.0),
        pair_bound(point.clone(), f64::NAN),
        // Bad weights.
        weighted(0.0),
        weighted(-1.0),
        weighted(f64::NAN),
    ]
}

#[test]
fn bad_observations_are_rejected() {
    for mut m in [pli(), p2()] {
        for (i, bad) in bad_observations().into_iter().enumerate() {
            let result = m.add_observation(bad);
            assert!(
                matches!(result, Err(CoreError::InvalidInput { .. })),
                "case {i}: {result:?}"
            );
        }
    }
}

#[test]
fn a_rejected_observation_is_not_stored() {
    for mut m in [pli(), p2()] {
        for bad in bad_observations() {
            assert!(m.add_observation(bad).is_err());
        }
        // With no regularisation and no stored data there is no row.
        set(&mut m, setting::REGULARISATION, SettingValue::Float(0.0));
        assert_eq!(m.solve().err(), Some(CoreError::NoConstraints));
        assert!(m.values().is_empty());
    }
}
