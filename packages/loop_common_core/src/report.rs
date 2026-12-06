//! Result report of a solve.

/// Result report of a solve.
#[derive(Debug, Clone)]
pub struct SolveReport {
    pub converged: bool,
    pub iterations: usize,
    pub residual: f64,
    pub max_violation: f64,
    pub peak_bytes: u64,
    pub warnings: Vec<String>,
}
