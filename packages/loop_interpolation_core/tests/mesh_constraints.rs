//! Settings, capabilities and input checks of the mesh methods.

use std::sync::Arc;

use loop_common_core::error::CoreError;
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::interpolator::{Interpolator, SettingValue, setting};
use loop_common_core::mesh::{Order, TetraSupport};
use loop_common_core::observation::{Observation, ObservationKind};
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
