//! The unit directions of a frame and the build of a distance coordinate (spec 035).

use crate::mesh::field::SupportField;
use crate::model::ModelSnapshot;
use crate::model::build::{Job, Reference};
use loop_common_core::evaluate::VectorEvaluator;
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::support_constraint::SupportConstraint;
use loop_common_core::transform::RigidTransform;
use std::sync::Arc;

/// An axis (world vector, unit) and a pitch in radians.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameHeading {
    /// The axis, a unit world vector.
    pub axis: [f64; 3],
    /// The pitch in radians.
    pub pitch: f64,
}

/// Gives the unit directions of a frame from the gradient of coordinate 0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameDirection {
    /// The axis and the pitch.
    pub heading: FrameHeading,
    /// Below this gradient length there is no direction (0.1 of the median).
    pub min_gradient: f64,
}

/// The part of the median gradient length that gives `min_gradient`.
pub const MIN_GRADIENT: f64 = 0.1;
/// Below this sine of the angle between the axis and `n0` there is no direction.
pub const MIN_SINE: f64 = 0.05;

impl FrameDirection {
    /// Take the median gradient length of `f0` at the cell centres or the element centroids.
    pub fn new(heading: FrameHeading, f0: &SupportField) -> Self {
        let _ = (heading, f0);
        unimplemented!("spec 035")
    }

    /// `n0`, `t1` or `t2` (coordinate 0, 1, 2) for the gradient `g0`. NaN if not defined.
    pub fn direction(&self, coordinate: usize, g0: [f64; 3]) -> [f64; 3] {
        let _ = (coordinate, g0);
        unimplemented!("spec 035")
    }

    /// The same direction for gradients in the local frame of `frame`.
    pub fn in_frame(&self, frame: Option<&RigidTransform>) -> Self {
        let _ = frame;
        unimplemented!("spec 035")
    }
}

/// How to solve coordinate 1 or 2 of a frame as a distance.
#[derive(Debug, Clone)]
pub struct Distance {
    /// Coordinate 0 of the same frame.
    pub reference: Reference,
    /// The coordinate to solve: 1 or 2.
    pub coordinate: usize,
    /// The axis and the pitch of the frame.
    pub heading: FrameHeading,
    /// `t · ∇(stored value)`: `1 / L` for a fault, 1 for a fold (OP1).
    pub rate: f64,
    /// The box and the cells for the start points and the frame check, local frame.
    pub grid: StructuredGrid3D,
    /// World coordinates, not restored.
    pub start_point: [f64; 3],
    /// The normal of the start surface. `None`: `t2` at the start point.
    pub start_normal: Option<[f64; 3]>,
    /// The weight of the value-0 rows at the start points.
    pub start_weight: f64,
    /// True: remove the median offset of the value rows (OP3).
    pub fit_offset: bool,
}

/// `rate · t` at world points of the frame space.
pub struct FrameVectors {
    /// The field of coordinate 0.
    pub f0: Arc<SupportField>,
    /// The directions of the frame.
    pub direction: FrameDirection,
    /// The coordinate of the direction.
    pub coordinate: usize,
    /// The length of each vector.
    pub rate: f64,
}

impl VectorEvaluator for FrameVectors {
    /// `direction(∇f0(p)) · rate`; NaN if not defined.
    fn vectors(&self, points: &[f64]) -> Vec<f64> {
        let _ = points;
        unimplemented!("spec 035")
    }
}

/// Points on a plane inside the box of `grid`, local frame, at the smallest cell size.
pub fn start_points(grid: &StructuredGrid3D, point: [f64; 3], normal: [f64; 3]) -> Vec<f64> {
    let _ = (grid, point, normal);
    unimplemented!("spec 035")
}

/// The prepared rows of one distance job.
pub struct DistanceRows {
    /// The directions of the frame, with the restored heading.
    pub direction: FrameDirection,
    /// The start points, 3n values.
    pub start: Vec<f64>,
    /// The restored start point.
    pub start_point: [f64; 3],
    /// The restored normal of the start surface.
    pub start_normal: [f64; 3],
    /// The gradient norm constraint of the distance.
    pub constraint: SupportConstraint,
}

/// Prepare the rows of the distance job `d` of `job`.
pub fn distance_rows(
    work: &ModelSnapshot,
    job: &Job,
    d: &Distance,
    f0: &SupportField,
    threads: usize,
) -> Result<DistanceRows, String> {
    let _ = (work, job, d, f0, threads);
    unimplemented!("spec 035")
}
