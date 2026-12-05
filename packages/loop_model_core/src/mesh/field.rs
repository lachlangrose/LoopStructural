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

impl TetraField {
    /// Return the element of a world point, and the point in the local frame.
    fn locate(&self, p: [f64; 3]) -> Option<(usize, [f64; 3])> {
        let s = &self.support;
        // World to local frame: R (p - local_origin), the rule of `GridField`.
        let mut q = p;
        if let Some(o) = s.local_origin {
            q = std::array::from_fn(|i| p[i] - o[i]);
        }
        if let Some(r) = s.local_rotation {
            q = std::array::from_fn(|i| (0..3).map(|j| r[i][j] * q[j]).sum());
        }
        s.locate(q).map(|l| (l.element, q))
    }
}

impl FieldEval for TetraField {
    fn value(&self, p: [f64; 3]) -> f64 {
        let Some((e, q)) = self.locate(p) else {
            return f64::NAN;
        };
        let w = self.support.shape(e, q);
        let nodes = self.support.element(e);
        nodes
            .iter()
            .zip(w)
            .map(|(&n, w)| w * self.values[n as usize])
            .sum()
    }
    fn gradient(&self, p: [f64; 3]) -> [f64; 3] {
        let Some((e, q)) = self.locate(p) else {
            return [f64::NAN; 3];
        };
        let d = self.support.shape_derivatives(e, q);
        let nodes = self.support.element(e);
        let g: [f64; 3] = std::array::from_fn(|c| {
            nodes
                .iter()
                .zip(&d)
                .map(|(&n, d)| d[c] * self.values[n as usize])
                .sum()
        });
        // Rotate the gradient from the local frame to the world frame (transpose of R).
        match self.support.local_rotation {
            Some(r) => std::array::from_fn(|i| (0..3).map(|j| r[j][i] * g[j]).sum()),
            None => g,
        }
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
