//! P1 meshes: element search and shape functions.

use super::{Location, TetraSupport};

/// Find the element of a local point in a P1 mesh.
pub fn locate(_support: &TetraSupport, _p: [f64; 3]) -> Option<Location> {
    unimplemented!()
}

/// Find the elements of many local points. Use the pool for many points.
pub fn locate_points(
    _support: &TetraSupport,
    _points: &[[f64; 3]],
    _threads: usize,
) -> Vec<Option<Location>> {
    unimplemented!()
}

/// Return the P1 shape function values: the barycentric coordinates.
pub fn shape(_support: &TetraSupport, _e: usize, _p: [f64; 3]) -> [f64; 10] {
    unimplemented!()
}

/// Return the P1 shape function derivatives: the element gradients.
pub fn shape_derivatives(_support: &TetraSupport, _e: usize, _p: [f64; 3]) -> [[f64; 3]; 10] {
    unimplemented!()
}

/// Return the barycentre of a P1 element.
pub fn barycentre(_support: &TetraSupport, _e: usize) -> [f64; 3] {
    unimplemented!()
}

/// Return the volume of a P1 element.
pub fn volume(_support: &TetraSupport, _e: usize) -> f64 {
    unimplemented!()
}
