//! The instructions of a fold frame and of a folded feature.

use crate::model::build::Job;
use crate::model::fold::FoldReport;

/// The default buffer of a fold frame, a folded foliation and a folded fold frame.
// No code uses this constant until the fold instructions are built.
#[allow(dead_code)]
pub(crate) const FOLD_BUFFER: f64 = 0.1;

/// The instructions of a fold frame or a folded feature. They solve nothing.
#[derive(Debug, Clone)]
pub struct FoldInstructions {
    /// 3 jobs for a frame (coordinates 0, 1, 2), 1 job for a folded foliation.
    pub jobs: Vec<Job>,
    /// The fold of a folded feature. `None` for a fold frame.
    pub fold: Option<FoldReport>,
    /// The warnings (method change, fit failure, settings with no effect).
    pub warnings: Vec<String>,
}
