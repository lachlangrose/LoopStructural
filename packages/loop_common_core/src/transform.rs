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
        let finite = origin
            .iter()
            .chain(rotation.iter().flatten())
            .all(|x| x.is_finite());
        if !finite {
            return Err(CoreError::InvalidInput {
                constraint: "rotation".into(),
                reason: "every entry must be finite".into(),
            });
        }
        for i in 0..3 {
            for j in 0..3 {
                let rrt: f64 = (0..3).map(|k| rotation[i][k] * rotation[j][k]).sum();
                let expected = if i == j { 1.0 } else { 0.0 };
                if (rrt - expected).abs() > 1e-10 {
                    return Err(CoreError::InvalidInput {
                        constraint: "rotation".into(),
                        reason: "rotation must be orthonormal (R Rᵀ = I)".into(),
                    });
                }
            }
        }
        let det = rotation[0][0]
            * (rotation[1][1] * rotation[2][2] - rotation[1][2] * rotation[2][1])
            - rotation[0][1] * (rotation[1][0] * rotation[2][2] - rotation[1][2] * rotation[2][0])
            + rotation[0][2] * (rotation[1][0] * rotation[2][1] - rotation[1][1] * rotation[2][0]);
        if (det - 1.0).abs() > 1e-10 {
            return Err(CoreError::InvalidInput {
                constraint: "rotation".into(),
                reason: "rotation determinant must be +1".into(),
            });
        }
        Ok(RigidTransform { origin, rotation })
    }

    /// Make a transform from optional parts. Return `None` when both parts are `None`.
    pub fn from_optional(
        origin: Option<[f64; 3]>,
        rotation: Option<[[f64; 3]; 3]>,
    ) -> Result<Option<Self>, CoreError> {
        if origin.is_none() && rotation.is_none() {
            return Ok(None);
        }
        let origin = origin.unwrap_or([0.0; 3]);
        let rotation = rotation.unwrap_or(Self::IDENTITY.rotation);
        Self::new(origin, rotation).map(Some)
    }

    /// Change a world point to a local point: R (p - origin).
    pub fn to_local(&self, p: [f64; 3]) -> [f64; 3] {
        let d = [
            p[0] - self.origin[0],
            p[1] - self.origin[1],
            p[2] - self.origin[2],
        ];
        self.vector_to_local(d)
    }

    /// Change a local point to a world point: Rᵀ q + origin.
    pub fn to_world(&self, q: [f64; 3]) -> [f64; 3] {
        let r = &self.rotation;
        let mut out = [0.0; 3];
        for j in 0..3 {
            out[j] = (0..3).map(|i| r[i][j] * q[i]).sum::<f64>() + self.origin[j];
        }
        out
    }

    /// Change a world vector to a local vector: R v.
    pub fn vector_to_local(&self, v: [f64; 3]) -> [f64; 3] {
        let r = &self.rotation;
        let mut out = [0.0; 3];
        for i in 0..3 {
            out[i] = (0..3).map(|j| r[i][j] * v[j]).sum();
        }
        out
    }

    /// Change a local vector to a world vector: Rᵀ v.
    pub fn vector_to_world(&self, v: [f64; 3]) -> [f64; 3] {
        let r = &self.rotation;
        let mut out = [0.0; 3];
        for j in 0..3 {
            out[j] = (0..3).map(|i| r[i][j] * v[i]).sum();
        }
        out
    }
}
