//! Tests of the rules of `BoundingBox`.

use loop_common_core::bbox::BoundingBox;
use loop_common_core::error::CoreError;

// Make a box from 0 to 1, 2 and 3 on the three axes.
fn unit_box() -> BoundingBox {
    BoundingBox::new([0.0, 0.0, 0.0], [1.0, 2.0, 3.0]).expect("valid box")
}

#[test]
fn new_accepts_valid_box_and_reports_extent() {
    // A valid box has the expected size on each axis.
    let bbox = BoundingBox::new([0.0, 0.0, 0.0], [1.0, 2.0, 3.0]);
    assert!(bbox.is_ok());
    assert_eq!(bbox.unwrap().extent(), [1.0, 2.0, 3.0]);
}

#[test]
fn new_rejects_maximum_equal_to_origin_on_one_axis() {
    // The maximum must be more than the origin on all axes.
    let result = BoundingBox::new([0.0, 0.0, 0.0], [1.0, 0.0, 3.0]);
    assert!(
        matches!(result, Err(CoreError::InvalidInput { .. })),
        "expected InvalidInput, got {result:?}"
    );
}

#[test]
fn new_rejects_nan_in_origin() {
    // A NaN value is not a finite value, so the box is not valid.
    let result = BoundingBox::new([f64::NAN, 0.0, 0.0], [1.0, 2.0, 3.0]);
    assert!(result.is_err(), "expected Err, got {result:?}");
}

#[test]
fn contains_is_true_on_all_corners() {
    // Every corner of the box is inside the box.
    let bbox = unit_box();
    for x in [bbox.origin[0], bbox.maximum[0]] {
        for y in [bbox.origin[1], bbox.maximum[1]] {
            for z in [bbox.origin[2], bbox.maximum[2]] {
                assert!(
                    bbox.contains([x, y, z]),
                    "corner [{x}, {y}, {z}] is not inside"
                );
            }
        }
    }
}

#[test]
fn contains_is_false_just_outside_the_box() {
    // A point just past the maximum on the x axis is outside the box.
    let bbox = unit_box();
    assert!(!bbox.contains([1.0001, 0.0, 0.0]));
}

#[test]
fn contains_is_false_for_nan_point() {
    // A NaN point is never inside the box.
    let bbox = unit_box();
    assert!(!bbox.contains([f64::NAN, 0.0, 0.0]));
}
