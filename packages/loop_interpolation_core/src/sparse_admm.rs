//! Solve of a `SparseProblem` with bound rows.

use crate::error::CoreError;
use crate::report::SolveReport;
use crate::settings::Settings;
use crate::sparse::SparseProblem;

impl SparseProblem {
    /// Solve the problem with its bound rows. Return the solution and the report.
    ///
    /// This is a stub. It returns the error `Unsupported`.
    pub fn solve_bounded(self, _s: &Settings) -> Result<(Vec<f64>, SolveReport), CoreError> {
        Err(CoreError::Unsupported {
            setting: "bounds".into(),
        })
    }
}
