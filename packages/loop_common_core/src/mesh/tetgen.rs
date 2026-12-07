//! Reader of TetGen `.node`, `.ele` and `.neigh` files.

use super::{MeshError, Order, TetraSupport};
use crate::transform::RigidTransform;
use std::path::Path;

/// The text of a TetGen file and its name for error messages.
#[derive(Debug, Clone, Copy)]
pub struct TetgenSource<'a> {
    /// The name of the file, used in error messages.
    pub name: &'a str,
    /// The text of the file.
    pub text: &'a str,
}

/// Make a mesh from the text of the TetGen files.
pub fn read_tetgen(
    _nodes: TetgenSource,
    _elements: TetgenSource,
    _neighbours: Option<TetgenSource>,
    _order: Order,
    _frame: Option<RigidTransform>,
) -> Result<TetraSupport, MeshError> {
    todo!()
}

/// Make a mesh from TetGen files on disk.
pub fn read_tetgen_paths(
    _nodes: &Path,
    _elements: &Path,
    _neighbours: Option<&Path>,
    _order: Order,
    _frame: Option<RigidTransform>,
) -> Result<TetraSupport, MeshError> {
    todo!()
}
