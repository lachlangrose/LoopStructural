//! Mesh made by splitting the cells of a structured grid.

use super::{MeshError, Order, TetraSupport};
use crate::grid::StructuredGrid3D;
use crate::transform::RigidTransform;

/// Return the nodes and the elements of the split grid.
#[allow(dead_code)]
pub(super) fn split_grid(
    _grid: &StructuredGrid3D,
    _order: Order,
) -> Result<(Vec<[f64; 3]>, Vec<u32>), MeshError> {
    todo!()
}

impl TetraSupport {
    /// Make the mesh of a split grid. `grid.nsteps` counts nodes.
    pub fn from_grid(
        _grid: &StructuredGrid3D,
        _order: Order,
        _frame: Option<RigidTransform>,
    ) -> Result<TetraSupport, MeshError> {
        todo!()
    }
}
