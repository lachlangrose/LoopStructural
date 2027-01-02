//! Result report of a solve.

use crate::observation::ObservationKind;
use crate::support_constraint::SupportConstraintKind;

/// What a dropped location belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DroppedKind {
    /// An observation that a method dropped.
    Observation(ObservationKind),
    /// A support constraint that a method dropped.
    Support(SupportConstraintKind),
    /// A row of a model job that is orthogonal to another field.
    Orthogonal,
    /// A row of a model job that is equal to another field.
    Equality,
    /// A row of the distance of a model job.
    Distance,
}

impl DroppedKind {
    /// Return the snake case name of the kind. Reports for Python and JavaScript use it.
    pub fn as_str(self) -> &'static str {
        match self {
            DroppedKind::Observation(kind) => kind.as_str(),
            DroppedKind::Support(kind) => kind.as_str(),
            DroppedKind::Orthogonal => "orthogonal",
            DroppedKind::Equality => "equality",
            DroppedKind::Distance => "distance",
        }
    }
}

impl From<ObservationKind> for DroppedKind {
    fn from(kind: ObservationKind) -> Self {
        DroppedKind::Observation(kind)
    }
}

impl From<SupportConstraintKind> for DroppedKind {
    fn from(kind: SupportConstraintKind) -> Self {
        DroppedKind::Support(kind)
    }
}

/// Count of locations that a method dropped for one kind of constraint.
#[derive(Debug, Clone, PartialEq)]
pub struct DroppedCount {
    /// The kind of the constraint.
    pub constraint: DroppedKind,
    /// Number of locations that were dropped.
    pub count: usize,
}

/// Result report of a solve.
#[derive(Debug, Clone)]
pub struct SolveReport {
    pub converged: bool,
    pub iterations: usize,
    pub residual: f64,
    pub max_violation: f64,
    pub peak_bytes: u64,
    pub warnings: Vec<String>,
    /// Locations that were dropped. Empty when nothing is dropped.
    pub dropped: Vec<DroppedCount>,
}
