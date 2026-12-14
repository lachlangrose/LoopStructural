//! The frame of a mesh fault. This module reads no fault type.

use crate::error::ModelError;
use crate::model::build::{Orthogonal, Reference};
use crate::model::mesh_extra::MeshExtra;
use crate::recipe::SampleRule;
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::mesh::{Order, TetraSupport};
use loop_common_core::transform::RigidTransform;
use std::sync::Arc;

/// The orthogonality settings of the three frame coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FrameOrthogonality {
    /// The weight of coordinate 1 against coordinate 0.
    pub w1: f64,
    /// The weight of coordinate 2 against coordinate 0.
    pub w2: f64,
    /// The weight of coordinate 1 against coordinate 2.
    pub w3: f64,
    /// Use one element of each `step` elements.
    pub step: usize,
    /// The rule that samples the elements. `None` gives the element centre.
    pub sample_rule: Option<SampleRule>,
    /// The scale of the gradient.
    pub scale: f64,
}

/// The mesh job data of a fault frame.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub(crate) struct MeshFrame {
    /// The tetrahedral support of the frame.
    pub support: Arc<TetraSupport>,
    /// The parts of the mesh recipe that the support does not hold.
    pub extra: MeshExtra,
    /// The orthogonal rows of each of the three coordinates.
    pub orthogonal: [Vec<Orthogonal>; 3],
}

/// Return the pairs (reference coordinate, weight) of each frame coordinate.
/// Only the coordinates with data and a non-zero weight give a pair.
#[allow(dead_code)]
pub(crate) fn frame_pairs(has_data: [bool; 3], w: &FrameOrthogonality) -> [Vec<(usize, f64)>; 3] {
    let _ = (has_data, w);
    todo!()
}

/// Return the sample points of the elements (3 values each) and the factor of the
/// weight. The points are in the local frame of the support.
#[allow(dead_code)]
pub(crate) fn element_samples(
    support: &TetraSupport,
    step: usize,
    rule: Option<SampleRule>,
) -> (Vec<f64>, f64) {
    let _ = (support, step, rule);
    todo!()
}

/// Make the support and the orthogonal rows of a fault frame.
/// `reference` gives the field of each coordinate.
#[allow(dead_code)]
pub(crate) fn mesh_frame(
    grid: &StructuredGrid3D,
    order: Order,
    frame: Option<RigidTransform>,
    has_data: [bool; 3],
    settings: &FrameOrthogonality,
    reference: impl Fn(usize) -> Reference,
) -> Result<MeshFrame, ModelError> {
    let _ = (grid, order, frame, has_data, settings, reference);
    todo!()
}
