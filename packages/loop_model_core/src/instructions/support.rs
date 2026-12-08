//! The support of a build job.

use super::not_implemented;
use crate::error::ModelError;
use crate::recipe::BoundingBoxEntry;
use loop_common_core::grid::StructuredGrid3D;

/// Return the support grid of a bounding box. `buffer` is a fraction of the largest side.
/// `nelements` is the target number of cells.
///
/// Not implemented: it returns `Instructions`.
pub(crate) fn support_geometry(
    _bbox: &BoundingBoxEntry,
    _buffer: f64,
    _nelements: f64,
) -> Result<StructuredGrid3D, ModelError> {
    Err(not_implemented(""))
}
