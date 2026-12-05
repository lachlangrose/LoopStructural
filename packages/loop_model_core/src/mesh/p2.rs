//! P2 meshes: bucket search, shape functions and quadrature.

use super::{Location, TetraSupport};
use crate::model::build::SampleRule;

/// Find the element of a local point in a P2 mesh.
pub fn locate(_support: &TetraSupport, _p: [f64; 3]) -> Option<Location> {
    unimplemented!()
}

/// Return the P2 shape function values.
pub fn shape(_support: &TetraSupport, _e: usize, _p: [f64; 3]) -> [f64; 10] {
    unimplemented!()
}

/// Return the P2 shape function derivatives.
pub fn shape_derivatives(_support: &TetraSupport, _e: usize, _p: [f64; 3]) -> [[f64; 3]; 10] {
    unimplemented!()
}

/// Return the second derivatives of the P2 shape functions (6 components).
pub fn shape_d2(_support: &TetraSupport, _e: usize) -> [[f64; 10]; 6] {
    unimplemented!()
}

/// Return the barycentre of a P2 element.
pub fn barycentre(_support: &TetraSupport, _e: usize) -> [f64; 3] {
    unimplemented!()
}

/// Return the volume of a P2 element.
pub fn volume(_support: &TetraSupport, _e: usize) -> f64 {
    unimplemented!()
}

/// Return the quadrature points (barycentric) and weights of a tetrahedron. The weights sum to 1.
pub fn tet_quadrature(_rule: SampleRule) -> &'static [([f64; 4], f64)] {
    unimplemented!()
}
