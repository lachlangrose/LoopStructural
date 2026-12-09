//! The cuts and base restrictions of the features of a recipe.

use crate::model::Model;
use crate::recipe::{Keep, Recipe};
use std::collections::{BTreeSet, HashMap};

/// One limit of a feature: it has values only where the solved field of `source` is on
/// the side `keep` of `value`.
#[derive(Debug, Clone, PartialEq)]
pub struct Extent {
    /// The name of the feature whose solved field gives the limit.
    pub source: String,
    /// The value of the source field at the limit.
    pub value: f64,
    /// The side of the value that the feature keeps.
    pub keep: Keep,
}

/// Return the extents of a feature. This is a stub: the list is empty.
pub(crate) fn extents_of(_recipe: &Recipe, _feature: &str) -> Vec<Extent> {
    Vec::new()
}

/// Set the regions of each foliation of `recipe` that is not in `blocked` and has a
/// field. Return the names of the foliations that lose their field because a source has
/// none. This is a stub: it changes nothing.
pub(crate) fn apply_extents(
    _recipe: &Recipe,
    _blocked: &BTreeSet<String>,
    _indices: &HashMap<String, usize>,
    _model: &mut Model,
) -> Vec<String> {
    Vec::new()
}
