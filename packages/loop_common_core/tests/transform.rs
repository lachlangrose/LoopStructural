//! Tests of the `RigidTransform` rules (FR-002, spec 005 contract).

use loop_common_core::error::CoreError;
use loop_common_core::transform::RigidTransform;

const TOL: f64 = 1e-12;

/// Rotation matrix with determinant +1.
const R: [[f64; 3]; 3] = [[0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];

/// Rotation about the z axis by 0.7 radians.
fn rotation_z(theta: f64) -> [[f64; 3]; 3] {
    let (s, c) = theta.sin_cos();
    [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]]
}

/// Check that two points are equal within `TOL`.
fn assert_close(actual: [f64; 3], expected: [f64; 3]) {
    for k in 0..3 {
        assert!(
            (actual[k] - expected[k]).abs() < TOL,
            "component {k}: actual {actual:?}, expected {expected:?}"
        );
    }
}

#[test]
fn to_local_applies_rotation_after_origin_shift() {
    // The shifted point is [1, 0, 0]. R times it is the first column of R.
    let t = RigidTransform::new([1.0, 2.0, 3.0], R).expect("valid transform");
    assert_close(t.to_local([2.0, 2.0, 3.0]), [0.0, -1.0, 0.0]);
}

#[test]
fn to_world_inverts_to_local() {
    let t = RigidTransform::new([1.0, 2.0, 3.0], rotation_z(0.7)).expect("valid transform");
    for i in 0..100 {
        let f = i as f64;
        let p = [
            f * 0.37 - 18.5,
            ((i * 7) % 13) as f64 * 1.1 - 6.0,
            f.sin() * 5.0,
        ];
        assert_close(t.to_world(t.to_local(p)), p);
    }
}

#[test]
fn vector_to_local_ignores_origin() {
    // The expected result is R v. The origin must not change it.
    let v = [1.0, 2.0, 3.0];
    let expected = [2.0, -1.0, 3.0];
    let with_origin = RigidTransform::new([1.0, 2.0, 3.0], R).expect("valid transform");
    let without_origin = RigidTransform::new([0.0, 0.0, 0.0], R).expect("valid transform");
    assert_close(with_origin.vector_to_local(v), expected);
    assert_close(without_origin.vector_to_local(v), expected);
}

#[test]
fn new_rejects_determinant_minus_one_and_bad_row_length() {
    // Determinant -1: a reflection.
    let reflection = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]];
    let result = RigidTransform::new([0.0; 3], reflection);
    assert!(
        matches!(result, Err(CoreError::InvalidInput { .. })),
        "reflection gave {result:?}"
    );

    // A row of length 2 is not orthonormal.
    let bad_row = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 2.0]];
    let result = RigidTransform::new([0.0; 3], bad_row);
    assert!(
        matches!(result, Err(CoreError::InvalidInput { .. })),
        "bad row gave {result:?}"
    );
}

#[test]
fn identity_leaves_points_unchanged() {
    let p = [3.5, -2.25, 7.0];
    assert_close(RigidTransform::IDENTITY.to_local(p), p);
}

#[test]
fn from_optional_fills_missing_parts() {
    // Only the origin is given: the rotation is the identity.
    let origin_only = RigidTransform::from_optional(Some([1.0, 2.0, 3.0]), None)
        .expect("valid parts")
        .expect("one part is present");
    assert_close(origin_only.to_local([4.0, 5.0, 6.0]), [3.0, 3.0, 3.0]);

    // Only the rotation is given: the origin is zero.
    let rotation_only = RigidTransform::from_optional(None, Some(R))
        .expect("valid parts")
        .expect("one part is present");
    assert_close(rotation_only.to_local([1.0, 2.0, 3.0]), [2.0, -1.0, 3.0]);
}
