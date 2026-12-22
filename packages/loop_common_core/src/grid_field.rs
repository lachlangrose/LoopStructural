//! A scalar field on a regular 3D grid: the grid, an optional rigid frame and the node values.
//!
//! The interpolation crate returns this type from a solve. The model crate uses it for the
//! fault, fold and region fields.

use std::borrow::Cow;

use crate::error::CoreError;
use crate::grid::StructuredGrid3D;
use crate::transform::RigidTransform;

/// The node values of a field, in the solver precision.
#[derive(Debug, Clone)]
pub enum FieldData {
    F64(Vec<f64>),
    F32(Vec<f32>),
}

impl FieldData {
    /// Return the number of node values.
    pub fn len(&self) -> usize {
        match self {
            FieldData::F64(v) => v.len(),
            FieldData::F32(v) => v.len(),
        }
    }

    /// Return true if there are no node values.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Return node value `i` as `f64`.
    #[inline]
    pub fn get(&self, i: usize) -> f64 {
        match self {
            FieldData::F64(v) => v[i],
            FieldData::F32(v) => v[i] as f64,
        }
    }

    /// Return the values as an `f64` slice. Copy only for `F32` data.
    pub fn as_f64(&self) -> Cow<'_, [f64]> {
        match self {
            FieldData::F64(v) => Cow::Borrowed(v),
            FieldData::F32(v) => Cow::Owned(v.iter().map(|x| *x as f64).collect()),
        }
    }

    /// Return the values as `f64`.
    pub fn to_f64(&self) -> Vec<f64> {
        match self {
            FieldData::F64(v) => v.clone(),
            FieldData::F32(v) => v.iter().map(|x| *x as f64).collect(),
        }
    }
}

impl From<Vec<f64>> for FieldData {
    fn from(v: Vec<f64>) -> Self {
        FieldData::F64(v)
    }
}

impl From<Vec<f32>> for FieldData {
    fn from(v: Vec<f32>) -> Self {
        FieldData::F32(v)
    }
}

/// A scalar field on a regular 3D grid with trilinear interpolation.
#[derive(Debug, Clone)]
pub struct GridField {
    /// The grid, in the local frame.
    pub grid: StructuredGrid3D,
    /// The transform from the world frame to the local frame, if the grid has one.
    pub frame: Option<RigidTransform>,
    /// The node values.
    pub data: FieldData,
}

impl GridField {
    /// Make a field with no frame.
    pub fn new(grid: StructuredGrid3D, data: impl Into<FieldData>) -> Self {
        Self {
            grid,
            frame: None,
            data: data.into(),
        }
    }

    /// Make a field with a frame.
    pub fn with_frame(
        grid: StructuredGrid3D,
        frame: Option<RigidTransform>,
        data: impl Into<FieldData>,
    ) -> Self {
        Self {
            grid,
            frame,
            data: data.into(),
        }
    }

    /// Return the values as `f64`.
    pub fn values_f64(&self) -> Vec<f64> {
        self.data.to_f64()
    }

    /// Move a world point to the local frame of the grid.
    #[inline]
    fn local(&self, p: [f64; 3]) -> [f64; 3] {
        // World to local frame: R (p - origin).
        self.frame.map_or(p, |f| f.to_local(p))
    }

    /// Return the field value at `p`. Return NaN outside the grid or for NaN input.
    pub fn value(&self, p: [f64; 3]) -> f64 {
        match self.grid.trilinear_coeffs(self.local(p)) {
            Some((corners, w)) => (0..8).map(|c| w[c] * self.data.get(corners[c])).sum(),
            None => f64::NAN,
        }
    }

    /// Return the field gradient at `p`, in world axes.
    /// Return NaN for NaN input. Return zero outside the grid (as the Python code does).
    pub fn gradient(&self, p: [f64; 3]) -> [f64; 3] {
        if p.iter().any(|v| v.is_nan()) {
            return [f64::NAN; 3];
        }
        let Some((corners, w)) = self.grid.trilinear_gradient(self.local(p)) else {
            return [0.0; 3];
        };
        let mut g = [0.0; 3];
        for c in 0..8 {
            let v = self.data.get(corners[c]);
            for (axis, ga) in g.iter_mut().enumerate() {
                *ga += w[c][axis] * v;
            }
        }
        // Rotate the gradient from the local frame to the world frame (transpose of R).
        self.frame.map_or(g, |f| f.vector_to_world(g))
    }

    /// Check the length of the points and that each point is inside the grid.
    /// Return the points as 3-value arrays, in the world frame.
    fn check_points(&self, points: &[f64]) -> Result<Vec<[f64; 3]>, CoreError> {
        if !points.len().is_multiple_of(3) {
            return Err(CoreError::InvalidInput {
                constraint: "points".into(),
                reason: format!("length {} is not a multiple of 3", points.len()),
            });
        }
        // The length is a multiple of 3, so there is no remainder.
        let pts: Vec<[f64; 3]> = points.as_chunks::<3>().0.to_vec();
        // The grid code computes (p - origin) / step in f64. NaN is outside.
        for (index, p) in pts.iter().enumerate() {
            if self.grid.trilinear_coeffs(self.local(*p)).is_none() {
                return Err(CoreError::PointOutsideGrid { index });
            }
        }
        Ok(pts)
    }

    /// Evaluate the field. `points` has 3m values. The result has m values.
    /// Return an error if a point is outside the grid.
    pub fn evaluate(&self, points: &[f64]) -> Result<Vec<f64>, CoreError> {
        let pts = self.check_points(points)?;
        Ok(pts.iter().map(|p| self.value(*p)).collect())
    }

    /// Evaluate the gradient, in world axes. `points` has 3m values. The result has 3m values.
    /// Return an error if a point is outside the grid.
    pub fn evaluate_gradient(&self, points: &[f64]) -> Result<Vec<f64>, CoreError> {
        let pts = self.check_points(points)?;
        Ok(pts.iter().flat_map(|p| self.gradient(*p)).collect())
    }
}
