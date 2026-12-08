//! The build instructions that the `Engine` makes from a recipe.

mod rows;
mod support;

use crate::definition::Definition;
use crate::error::ModelError;
use crate::model::build::Job;
use support::support_geometry;

/// Return the error of a function that is not implemented.
pub(crate) fn not_implemented(feature: &str) -> ModelError {
    ModelError::Instructions {
        feature: feature.to_string(),
        reason: "not implemented".to_string(),
    }
}

/// Return the build job of a feature and the number of excluded data rows. `slot` is the
/// index of the feature in the model.
///
/// Not implemented: it returns `Instructions`.
pub(crate) fn make_job(
    def: &Definition,
    feature: &str,
    _slot: usize,
) -> Result<(Job, usize), ModelError> {
    support_geometry(&def.recipe().model.bounding_box, 0.0, 0.0)?;
    Err(not_implemented(feature))
}
