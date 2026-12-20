//! Tests of `FdiMethod` behind the common `Interpolator` trait (FR-014, FR-015, FR-023).
//! The stubs panic with `todo!()` until the method exists.

use std::sync::Arc;

use loop_common_core::error::CoreError;
use loop_common_core::evaluate::VectorEvaluator;
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::interpolator::{Interpolator, SettingValue, setting};
use loop_common_core::observation::{Observation, ObservationKind};
use loop_common_core::support_constraint::SupportConstraint;
use loop_interpolation_core::fdi_method::FdiMethod;
use loop_interpolation_core::{Problem, Settings};

/// Vector evaluator that gives the same vector at all points.
struct ConstVectors;

impl VectorEvaluator for ConstVectors {
    fn vectors(&self, points: &[f64]) -> Vec<f64> {
        [0.0, 0.0, 1.0].repeat(points.len() / 3)
    }
}

fn grid() -> StructuredGrid3D {
    StructuredGrid3D::new([0.0; 3], [6, 6, 6], [1.0; 3])
}

/// 20 points inside the grid and the plane `z` at these points.
fn plane_data() -> (Vec<f64>, Vec<f64>) {
    let mut pts = Vec::new();
    let mut vals = Vec::new();
    for n in 0..20usize {
        let p = [
            0.3 + (n % 5) as f64,
            0.6 + ((n * 3) % 4) as f64,
            0.2 + (n as f64) * 0.24,
        ];
        vals.push(p[2]);
        pts.extend_from_slice(&p);
    }
    (pts, vals)
}

fn value_observation(pts: &[f64], vals: &[f64]) -> Observation {
    Observation::Value {
        points: pts.to_vec(),
        values: vals.to_vec(),
        weights: vec![1.0; vals.len()],
    }
}

#[test]
fn capabilities_name_and_observation_kinds() {
    let m = FdiMethod::new(grid(), None).unwrap();
    let caps = m.capabilities();
    assert_eq!(caps.method, "fdi");
    for kind in [
        ObservationKind::Value,
        ObservationKind::Gradient,
        ObservationKind::Normal,
        ObservationKind::Tangent,
        ObservationKind::Interface,
        ObservationKind::ValueBound,
        ObservationKind::PairBound,
    ] {
        assert!(caps.observations.contains(&kind), "missing {kind:?}");
    }
    assert_eq!(caps.observations.len(), 7);
}

#[test]
fn gradient_norm_constraint_is_unsupported() {
    let mut m = FdiMethod::new(grid(), None).unwrap();
    let err = m
        .add_support_constraint(SupportConstraint::GradientNorm {
            vectors: Arc::new(ConstVectors),
            weight: 1.0,
        })
        .unwrap_err();
    assert_eq!(
        err,
        CoreError::UnsupportedConstraint {
            kind: "gradient_norm".to_string(),
            method: "fdi".to_string(),
        }
    );
}

#[test]
fn constant_norm_setting_is_unsupported() {
    let mut m = FdiMethod::new(grid(), None).unwrap();
    let err = m
        .set_setting(setting::CONSTANT_NORM, SettingValue::Bool(true))
        .unwrap_err();
    assert_eq!(
        err,
        CoreError::UnsupportedSetting {
            setting: "constant_norm".to_string(),
            method: "fdi".to_string(),
        }
    );
}

#[test]
fn plane_values_match_data_and_direct_problem() {
    let (pts, vals) = plane_data();
    let mut m = FdiMethod::new(grid(), None).unwrap();
    m.add_observation(value_observation(&pts, &vals)).unwrap();
    m.solve().unwrap();
    let got = m.evaluate(&pts).unwrap();
    for (g, v) in got.iter().zip(&vals) {
        assert!((g - v).abs() < 1e-4, "got {g}, want {v}");
    }

    let mut p = Problem::new([0.0; 3], [6, 6, 6], [1.0; 3]).unwrap();
    p.add_value(&pts, &vals, &[1.0; 20]).unwrap();
    let (field, _) = p.solve(Settings::default()).unwrap();
    let direct = field.evaluate(&pts).unwrap();
    for (g, d) in got.iter().zip(&direct) {
        assert!((g - d).abs() < 1e-12, "got {g}, direct {d}");
    }

    // The full node vector must match the direct solution too.
    let direct_nodes = field.values_f64();
    assert_eq!(m.values().len(), direct_nodes.len(), "node count");
    for (i, (g, d)) in m.values().iter().zip(&direct_nodes).enumerate() {
        assert!((g - d).abs() < 1e-12, "node {i}: got {g}, direct {d}");
    }
}

#[test]
fn warm_start_from_solution_needs_at_most_two_iterations() {
    let (pts, vals) = plane_data();
    let mut m = FdiMethod::new(grid(), None).unwrap();
    m.add_observation(value_observation(&pts, &vals)).unwrap();
    m.solve().unwrap();
    let x0 = m.values().to_vec();
    m.set_start(&x0).unwrap();
    let report = m.solve().unwrap();
    assert!(report.iterations <= 2, "iterations: {}", report.iterations);
}
