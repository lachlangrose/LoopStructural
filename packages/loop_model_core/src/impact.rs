//! The report of the features that an edit affects.

use crate::definition::Definition;
use crate::error::ModelError;

/// The effect of an edit on a feature.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// The feature needs a new solve.
    NewSolve,
    /// Only the extent of the feature changes.
    ExtentOnly,
}

/// The features that an edit affects.
#[derive(Debug, Clone, PartialEq)]
pub struct Impact {
    /// The name and the effect of each feature, in build order.
    pub features: Vec<(String, Effect)>,
}

/// Follow the relationships of `def` from the direct effects.
///
/// It does not follow them yet: the report has only the direct effects.
pub(crate) fn propagate(
    def: &Definition,
    direct: Vec<(String, Effect)>,
) -> Result<Impact, ModelError> {
    let _ = def;
    Ok(Impact { features: direct })
}
