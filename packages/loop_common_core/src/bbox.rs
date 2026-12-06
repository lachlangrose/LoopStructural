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
        let _ = (origin, maximum);
        todo!()
    }

    /// Return true when the point is inside the box.
    pub fn contains(&self, p: [f64; 3]) -> bool {
        let _ = p;
        todo!()
    }

    /// Return the size of the box on each axis.
    pub fn extent(&self) -> [f64; 3] {
        todo!()
    }
}
