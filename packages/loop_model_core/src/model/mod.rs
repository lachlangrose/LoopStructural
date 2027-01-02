//! Native model snapshot: the data that the native evaluation reads.

pub mod build;
pub mod constraints;
pub mod eval;
pub mod fold;
pub mod mesh_extra;
pub mod restore_data;

use crate::fault::{FaultChain, Region};
use crate::frame_direction::FrameDirection;
use crate::mesh::field::SupportField;
use loop_common_core::bbox::BoundingBox;
use std::collections::HashMap;
use std::sync::Arc;

/// One snapshot of a model. It is read only after it is made.
#[derive(Debug, Clone)]
pub struct ModelSnapshot {
    /// All supported faults of the model; a fault index is its index here.
    pub chain: FaultChain,
    /// One entry for each model feature index; None: not supported (Python evaluates it).
    pub features: Vec<Option<Arc<Feature>>>,
    /// Stratigraphic groups, oldest first.
    pub groups: Arc<Vec<Group>>,
    /// The bounding box of the model, world coordinates.
    pub bounds: BoundingBox,
    /// The id of the basement unit. None: the basement is off.
    pub basement: Option<i64>,
    /// The directions of each fold frame (spec 035), by the feature slot of coordinate 0.
    /// Empty: the old model.
    pub frame_directions: HashMap<usize, FrameDirection>,
}

/// A feature with a field on a structured grid or a tetrahedral mesh.
#[derive(Debug, Clone)]
pub struct Feature {
    /// The name, for error messages only.
    pub name: String,
    /// The solved field.
    pub field: SupportField,
    /// The faults that act on the feature, in restore order (youngest first).
    pub order: Vec<usize>,
    /// The feature has a value only where all regions contain the point.
    pub regions: Vec<Region>,
}

/// A stratigraphic group: the units that one feature defines.
#[derive(Debug, Clone)]
pub struct Group {
    /// The name of the group.
    pub name: String,
    /// Feature index, or None if the model has no feature for the group function.
    pub feature: Option<usize>,
    /// The unit ids of the group, oldest first.
    pub ids: Vec<i64>,
    /// The boundaries of the units. The length is the unit count plus 1. The last one is the
    /// top boundary. NaN: the boundary has no value.
    pub boundaries: Vec<f64>,
    /// The domain path of the group: empty for a group outside all domains.
    pub path: Vec<DomainSide>,
}

/// One step of a domain path: a domain fault and the side of its list.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct DomainSide {
    /// The name of the domain fault.
    pub fault: String,
    /// True for the positive list.
    pub positive: bool,
}

/// Below this count of points the batch functions do not use the thread pool.
pub const PAR_MIN_POINTS: usize = 512;
