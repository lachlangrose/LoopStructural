//! A scalar field on a regular 3D grid.

use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::transform::RigidTransform;

/// A scalar field on a regular 3D grid with trilinear interpolation.
#[derive(Debug, Clone)]
pub struct GridField {
    /// The grid, in the local frame.
    pub grid: StructuredGrid3D,
    /// The transform from the world frame to the local frame, if the grid has one.
    pub frame: Option<RigidTransform>,
    /// The node values.
    pub values: Vec<f64>,
}

impl GridField {
    /// Return the field value at `p`. Return NaN outside the grid or for NaN input.
    pub fn value(&self, p: [f64; 3]) -> f64 {
        // World to local frame: R (p - origin).
        let q = self.frame.map_or(p, |f| f.to_local(p));
        match self.grid.trilinear_coeffs(q) {
            Some((corners, w)) => (0..8).map(|c| w[c] * self.values[corners[c]]).sum(),
            None => f64::NAN,
        }
    }

    /// Return the field gradient at `p`, in world axes.
    /// Return NaN for NaN input. Return zero outside the grid (as the Python code does).
    pub fn gradient(&self, p: [f64; 3]) -> [f64; 3] {
        if p.iter().any(|v| v.is_nan()) {
            return [f64::NAN; 3];
        }
        let q = self.frame.map_or(p, |f| f.to_local(p));
        let Some((corners, w)) = self.grid.trilinear_gradient(q) else {
            return [0.0; 3];
        };
        let mut g = [0.0; 3];
        for c in 0..8 {
            for (axis, ga) in g.iter_mut().enumerate() {
                *ga += w[c][axis] * self.values[corners[c]];
            }
        }
        // Rotate the gradient from the local frame to the world frame (transpose of R).
        self.frame.map_or(g, |f| f.vector_to_world(g))
    }
}
