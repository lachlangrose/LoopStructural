//! Tests for the support rules that all methods share.

use loop_common_core::observation::ObservationKind;
use loop_common_core::report::{DroppedCount, DroppedKind};
use loop_common_core::support_constraint::SupportConstraintKind;
use loop_common_core::support_rules::{drop_report, finite_locations};

// Test: the finite indices and the count of non-finite values are returned.
#[test]
fn finite_locations_returns_finite_indices_and_dropped_count() {
    let values = [1.0, f64::NAN, 2.0, f64::INFINITY, f64::NAN];

    let (indices, dropped) = finite_locations(&values);

    assert_eq!(indices, vec![0, 2]);
    assert_eq!(dropped, 3);
}

// Test: a report is made when values are dropped.
#[test]
fn drop_report_gives_count_when_values_are_dropped() {
    let report = drop_report(SupportConstraintKind::FixedValues, 3);

    assert_eq!(
        report,
        Some(DroppedCount {
            constraint: SupportConstraintKind::FixedValues.into(),
            count: 3,
        })
    );
}

// Test: no report is made when nothing is dropped.
#[test]
fn drop_report_is_none_when_nothing_is_dropped() {
    assert_eq!(drop_report(SupportConstraintKind::FixedValues, 0), None);
}

// Test: Python and JavaScript read these names, so they must not change.
#[test]
fn dropped_kinds_have_stable_names() {
    let kinds: [(DroppedKind, &str); 14] = [
        (ObservationKind::Value.into(), "value"),
        (ObservationKind::Gradient.into(), "gradient"),
        (ObservationKind::Normal.into(), "normal"),
        (ObservationKind::Tangent.into(), "tangent"),
        (ObservationKind::Interface.into(), "interface"),
        (ObservationKind::ValueBound.into(), "value_bound"),
        (ObservationKind::PairBound.into(), "pair_bound"),
        (SupportConstraintKind::FixedValues.into(), "fixed_values"),
        (
            SupportConstraintKind::GradientOrthogonal.into(),
            "gradient_orthogonal",
        ),
        (SupportConstraintKind::GradientNorm.into(), "gradient_norm"),
        (
            SupportConstraintKind::DirectionalRegularisation.into(),
            "directional_regularisation",
        ),
        (DroppedKind::Orthogonal, "orthogonal"),
        (DroppedKind::Equality, "equality"),
        (DroppedKind::Distance, "distance"),
    ];
    for (kind, name) in kinds {
        assert_eq!(kind.as_str(), name);
    }
}
