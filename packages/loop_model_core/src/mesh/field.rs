//! Fields on grids and on tetrahedral meshes.

use super::TetraSupport;
use crate::fault::GridField;
use std::sync::Arc;

/// Evaluation of a scalar field at local points.
pub trait FieldEval {
    /// Return the value at `p`. NaN outside the support.
    fn value(&self, p: [f64; 3]) -> f64;
    /// Return the gradient at `p`. NaN outside the support.
    fn gradient(&self, p: [f64; 3]) -> [f64; 3];
}

impl FieldEval for GridField {
    fn value(&self, p: [f64; 3]) -> f64 {
        GridField::value(self, p)
    }
    fn gradient(&self, p: [f64; 3]) -> [f64; 3] {
        GridField::gradient(self, p)
    }
}

/// A field with one value at each node of a tetrahedral mesh.
#[derive(Debug, Clone)]
pub struct TetraField {
    pub support: Arc<TetraSupport>,
    pub values: Vec<f64>,
}

impl FieldEval for TetraField {
    fn value(&self, _p: [f64; 3]) -> f64 {
        unimplemented!()
    }
    fn gradient(&self, _p: [f64; 3]) -> [f64; 3] {
        unimplemented!()
    }
}

/// A field on a structured grid or on a tetrahedral mesh.
#[derive(Debug, Clone)]
pub enum SupportField {
    Grid(GridField),
    Tetra(TetraField),
}

impl FieldEval for SupportField {
    fn value(&self, p: [f64; 3]) -> f64 {
        match self {
            Self::Grid(f) => FieldEval::value(f, p),
            Self::Tetra(f) => f.value(p),
        }
    }
    fn gradient(&self, p: [f64; 3]) -> [f64; 3] {
        match self {
            Self::Grid(f) => FieldEval::gradient(f, p),
            Self::Tetra(f) => f.gradient(p),
        }
    }
}
