//! The derived view of a history: groups, units and levels.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::data::{DataTarget, RawTable};
use crate::error::ModelError;
use crate::recipe::{Colour, Recipe};

use super::{ContactType, GroupMode, HistoryRecipe};

/// The groups, units and levels that the history gives.
#[derive(Debug, Clone, PartialEq)]
pub struct History {
    /// The groups, oldest first.
    pub groups: Vec<HistoryGroup>,
    /// The basement. `None` when it is turned off.
    pub basement: Option<HistoryUnit>,
    /// The structural events of each level, oldest level first.
    pub levels: Vec<Vec<String>>,
    /// The index in `model.history` of each event name.
    pub positions: BTreeMap<String, usize>,
}

/// A derived group of units.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryGroup {
    /// The name of the group.
    pub name: String,
    /// The feature name of the group function.
    pub function: String,
    /// True when the group uses a declared feature.
    pub declared: bool,
    /// The units, oldest first.
    pub units: Vec<HistoryUnit>,
    /// The mode that the build uses.
    pub mode: GroupMode,
    /// True when the recipe forces the mode.
    pub forced: bool,
    /// The used thickness of each unit.
    pub thicknesses: Vec<Option<f64>>,
    /// The base value of the group.
    pub base_value: f64,
    /// The boundaries. The length is the unit count plus 1. NaN: not known before a solve.
    pub boundaries: Vec<f64>,
    /// The group below, and the contact type.
    pub below: Option<(String, ContactType)>,
    /// The group above, and the contact type.
    pub above: Option<(String, ContactType)>,
    /// The reason why the group cannot be built.
    pub blocked: Option<String>,
}

/// A unit of a group.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryUnit {
    /// The name of the unit.
    pub name: String,
    /// The unit id.
    pub id: i64,
    /// The colour.
    pub colour: Option<Colour>,
    /// The thickness. It comes from the history only.
    pub thickness: Option<f64>,
}

/// The result of `resolve_history`.
// The fields are read by later tasks.
#[allow(dead_code)]
pub(crate) struct Resolved {
    /// The resolved version 2 recipe.
    pub recipe: Recipe,
    /// The derived history.
    pub history: History,
    /// The cut slots that a solve fills.
    pub slots: Vec<CutSlot>,
}

/// A place in the recipe where a boundary cuts a feature.
// The fields are read by later tasks.
#[allow(dead_code)]
pub(crate) struct CutSlot {
    /// The name of the cut feature.
    pub target: String,
    /// The place of the entry.
    pub place: CutPlace,
    /// The name of the group.
    pub group: String,
    /// The index of the boundary.
    pub boundary: usize,
}

/// The list that holds a cut entry.
// The fields are read by later tasks.
#[allow(dead_code)]
pub(crate) enum CutPlace {
    /// An index in the `cut_by` list.
    CutBy(usize),
    /// An index in the unconformity list.
    Unconformity(usize),
}

/// Resolve a history into a recipe and a derived history.
// The body is a stub. A later task writes it.
#[allow(dead_code, unused_variables)]
pub(crate) fn resolve_history(
    source: &HistoryRecipe,
    tables: &BTreeMap<DataTarget, Arc<RawTable>>,
) -> Result<Resolved, ModelError> {
    Err(ModelError::Recipe {
        path: String::new(),
        reason: "not implemented".into(),
    })
}
