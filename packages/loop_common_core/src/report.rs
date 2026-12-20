//! Result report of a solve.

/// Count of locations that a method dropped for one kind of constraint.
#[derive(Debug, Clone, PartialEq)]
pub struct DroppedCount {
    /// Name of the constraint kind, in snake case.
    pub constraint: String,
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
