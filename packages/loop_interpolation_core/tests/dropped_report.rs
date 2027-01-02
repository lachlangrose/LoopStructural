//! Test of the dropped count in the solve report (FR-023, spec acceptance scenario 4).
//! The stubs panic with `todo!()` until the method exists.

use std::sync::Arc;

use loop_common_core::evaluate::{RegionEvaluator, ScalarEvaluator};
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::interpolator::Interpolator;
use loop_common_core::observation::{Observation, ObservationKind};
use loop_common_core::report::DroppedCount;
use loop_common_core::support_constraint::{SupportConstraint, SupportConstraintKind};
use loop_interpolation_core::fdi_method::FdiMethod;

/// Reference field `z` that gives NaN at three grid nodes.
struct NanAtThreeNodes;

impl ScalarEvaluator for NanAtThreeNodes {
    fn values(&self, points: &[f64]) -> Vec<f64> {
        points
            .chunks(3)
            .map(|p| {
                let on_diagonal = (1..=3).any(|k| p.iter().all(|c| (c - k as f64).abs() < 1e-9));
                if on_diagonal { f64::NAN } else { p[2] }
            })
            .collect()
    }
}

/// Region that holds all points.
struct AllRegion;

impl RegionEvaluator for AllRegion {
    fn contains(&self, points: &[f64]) -> Vec<bool> {
        vec![true; points.len() / 3]
    }
}

#[test]
fn fixed_values_with_nan_reference_reports_dropped_nodes() {
    let grid = StructuredGrid3D::new([0.0; 3], [5, 5, 5], [1.0; 3]);
    let mut m = FdiMethod::new(grid, None).unwrap();
    m.add_observation(Observation::Value {
        points: vec![2.5, 2.5, 2.5],
        values: vec![2.5],
        weights: vec![1.0],
    })
    .unwrap();
    m.add_support_constraint(SupportConstraint::FixedValues {
        reference: Arc::new(NanAtThreeNodes),
        scale: 1.0,
        region: Arc::new(AllRegion),
        weight: 1.0,
    })
    .unwrap();
    let report = m.solve().unwrap();
    assert_eq!(
        report.dropped,
        vec![DroppedCount {
            constraint: SupportConstraintKind::FixedValues.into(),
            count: 3,
        }]
    );
}

/// The first point is outside the grid: the other points keep their ties.
#[test]
fn interface_reports_the_points_outside_the_grid() {
    let grid = StructuredGrid3D::new([0.0; 3], [5, 5, 5], [1.0; 3]);
    let mut m = FdiMethod::new(grid, None).unwrap();
    m.add_observation(Observation::Value {
        points: vec![1.0, 1.0, 1.0, 3.0, 3.0, 3.5],
        values: vec![0.0, 5.0],
        weights: vec![1.0; 2],
    })
    .unwrap();
    let tied = [3.0, 1.0, 1.0, 1.0, 3.0, 3.0];
    m.add_observation(Observation::Interface {
        points: [vec![9.0, 1.0, 1.0], tied.to_vec()].concat(),
        ids: vec![1.0; 3],
        weight: 1000.0,
    })
    .unwrap();
    let report = m.solve().unwrap();
    assert_eq!(
        report.dropped,
        vec![DroppedCount {
            constraint: ObservationKind::Interface.into(),
            count: 1,
        }]
    );
    let v = m.evaluate(&tied).unwrap();
    assert!((v[0] - v[1]).abs() < 1e-3, "{v:?}");
}
