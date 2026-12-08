//! Tests for the support rules that all methods share.

use loop_common_core::report::DroppedCount;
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
    let report = drop_report("fixed_values", 3);

    assert_eq!(
        report,
        Some(DroppedCount {
            constraint: "fixed_values".to_string(),
            count: 3,
        })
    );
}

// Test: no report is made when nothing is dropped.
#[test]
fn drop_report_is_none_when_nothing_is_dropped() {
    assert_eq!(drop_report("x", 0), None);
}
