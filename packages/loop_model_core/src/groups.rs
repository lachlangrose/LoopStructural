//! The stratigraphic groups of a model, from the recipe column.

use crate::error::ModelError;
use crate::instructions::not_implemented;
use crate::model::Group;
use crate::recipe::Recipe;
use std::collections::HashMap;

/// Return the groups of the column, in the order of evaluation. `indices` gives the model
/// index of each built feature.
///
/// Not implemented: it returns `Instructions`.
pub(crate) fn column_groups(
    _recipe: &Recipe,
    _indices: &HashMap<String, usize>,
) -> Result<Vec<Group>, ModelError> {
    Err(not_implemented(""))
}
