//! Axis-aligned bounding box.

use crate::error::CoreError;

/// Axis-aligned box in world coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundingBox {
    /// Corner with the smallest coordinates.
    pub origin: [f64; 3],
    /// Corner with the largest coordinates.
    pub maximum: [f64; 3],
}

impl BoundingBox {
    /// Make a box. The maximum must be more than the origin on all axes, and all values must be finite.
    pub fn new(origin: [f64; 3], maximum: [f64; 3]) -> Result<Self, CoreError> {
        let reason = if origin.iter().chain(maximum.iter()).any(|v| !v.is_finite()) {
            Some("all values must be finite")
        } else if (0..3).any(|i| maximum[i] <= origin[i]) {
            Some("the maximum must be more than the origin on each axis")
        } else {
            None
        };
        match reason {
            Some(reason) => Err(CoreError::InvalidInput {
                constraint: "bounding_box".into(),
                reason: reason.into(),
            }),
            None => Ok(Self { origin, maximum }),
        }
    }

    /// Return true when the point is inside the box.
    pub fn contains(&self, p: [f64; 3]) -> bool {
        (0..3).all(|i| self.origin[i] <= p[i] && p[i] <= self.maximum[i])
    }

    /// Return the size of the box on each axis.
    pub fn extent(&self) -> [f64; 3] {
        [
            self.maximum[0] - self.origin[0],
            self.maximum[1] - self.origin[1],
            self.maximum[2] - self.origin[2],
        ]
    }
}
