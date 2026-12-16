//! Tests for the kind and the length of each observation.

use loop_common_core::observation::{Observation, ObservationKind};

// Each observation has two points. Points use 3 values for each point.
#[test]
fn each_variant_reports_its_kind_and_two_points() {
    let points = vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
    let weights = vec![1.0, 1.0];

    let value = Observation::Value {
        points: points.clone(),
        values: vec![1.0, 2.0],
        weights: weights.clone(),
    };
    assert_eq!(value.kind(), ObservationKind::Value);
    assert_eq!(value.len(), 2);

    let gradient = Observation::Gradient {
        points: points.clone(),
        vectors: vec![0.0, 0.0, 1.0, 0.0, 0.0, 1.0],
        weights: weights.clone(),
    };
    assert_eq!(gradient.kind(), ObservationKind::Gradient);
    assert_eq!(gradient.len(), 2);

    let normal = Observation::Normal {
        points: points.clone(),
        vectors: vec![0.0, 0.0, 1.0, 0.0, 0.0, 1.0],
        weights: weights.clone(),
    };
    assert_eq!(normal.kind(), ObservationKind::Normal);
    assert_eq!(normal.len(), 2);

    let tangent = Observation::Tangent {
        points: points.clone(),
        vectors: vec![1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        weights: weights.clone(),
        element_weighted: false,
    };
    assert_eq!(tangent.kind(), ObservationKind::Tangent);
    assert_eq!(tangent.len(), 2);

    let interface = Observation::Interface {
        points: points.clone(),
        ids: vec![3.0, 4.0],
        weight: 1.0,
    };
    assert_eq!(interface.kind(), ObservationKind::Interface);
    assert_eq!(interface.len(), 2);

    let value_bound = Observation::ValueBound {
        points: points.clone(),
        lower: vec![0.0, 0.0],
        upper: vec![1.0, 1.0],
        weights: weights.clone(),
    };
    assert_eq!(value_bound.kind(), ObservationKind::ValueBound);
    assert_eq!(value_bound.len(), 2);

    // A pair bound has two points for each pair. Its length uses points_a.
    let pair_bound = Observation::PairBound {
        points_a: points.clone(),
        points_b: vec![2.0, 0.0, 0.0, 3.0, 1.0, 1.0],
        lower: vec![0.0, 0.0],
        upper: vec![1.0, 1.0],
        weights: weights.clone(),
    };
    assert_eq!(pair_bound.kind(), ObservationKind::PairBound);
    assert_eq!(pair_bound.len(), 2);
}
