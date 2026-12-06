//! Rigid transform between world and local coordinates.

use crate::error::CoreError;

/// Rigid transform: a rotation and an origin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RigidTransform {
    origin: [f64; 3],
    rotation: [[f64; 3]; 3],
}

impl RigidTransform {
    /// The transform that changes nothing.
    pub const IDENTITY: RigidTransform = RigidTransform {
        origin: [0.0; 3],
        rotation: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    };

    /// Make a transform. The rotation must be orthonormal with determinant +1 (absolute tolerance 1e-10).
    pub fn new(origin: [f64; 3], rotation: [[f64; 3]; 3]) -> Result<Self, CoreError> {
        let _ = (origin, rotation);
        todo!()
    }

    /// Make a transform from optional parts. Return `None` when both parts are `None`.
    pub fn from_optional(
        origin: Option<[f64; 3]>,
        rotation: Option<[[f64; 3]; 3]>,
    ) -> Result<Option<Self>, CoreError> {
        let _ = (origin, rotation);
        todo!()
    }

    /// Change a world point to a local point: R (p - origin).
    pub fn to_local(&self, p: [f64; 3]) -> [f64; 3] {
        let _ = p;
        todo!()
    }

    /// Change a local point to a world point: Rᵀ q + origin.
    pub fn to_world(&self, q: [f64; 3]) -> [f64; 3] {
        let _ = q;
        todo!()
    }

    /// Change a world vector to a local vector: R v.
    pub fn vector_to_local(&self, v: [f64; 3]) -> [f64; 3] {
        let _ = v;
        todo!()
    }

    /// Change a local vector to a world vector: Rᵀ v.
    pub fn vector_to_world(&self, v: [f64; 3]) -> [f64; 3] {
        let _ = v;
        todo!()
    }
}
