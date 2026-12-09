//! The version 3 recipe: one ordered history of the geological events.

use serde::{Deserialize, Serialize};

use crate::error::ModelError;
use crate::recipe::{BoundingBoxEntry, Colour, DataSource, Feature, ScalarSettings};

pub mod resolve;

pub use resolve::{History, HistoryGroup, HistoryUnit};

/// The version number of the history recipe.
pub const HISTORY_VERSION: u32 = 3;

/// A version 3 recipe as written in the file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HistoryRecipe {
    /// The schema name.
    pub schema: String,
    /// The version of the recipe. It is 3.
    pub version: u32,
    /// The model section.
    pub model: HistorySection,
}

/// The `model` section of a version 3 recipe.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HistorySection {
    /// The bounding box of the model.
    pub bounding_box: BoundingBoxEntry,
    /// The table of the model.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data_source: Option<DataSource>,
    /// The tolerance for the position of data.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position_tolerance: Option<f64>,
    /// The events, oldest first.
    pub history: Vec<HistoryEvent>,
    /// The declared features.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub features: Option<Vec<Feature>>,
}

/// One event of the history.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
// The plan D2 gives the variants as they are. The size difference is small.
#[allow(clippy::large_enum_variant)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HistoryEvent {
    /// The basement.
    Basement(BasementEvent),
    /// A stratigraphic unit.
    Unit(UnitEvent),
    /// An unconformity.
    Unconformity(UnconformityEvent),
    /// A fault.
    Fault(FaultEvent),
    /// A fold. It is a placeholder.
    Fold(FoldPlaceholder),
    /// An intrusion. It is a placeholder.
    Intrusion(IntrusionPlaceholder),
}

/// The basement event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BasementEvent {
    /// Turn the basement on or off. `None` is on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    /// The name. `None` is `basement`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The unit id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<i64>,
    /// The colour.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colour: Option<Colour>,
    /// The table of the unit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data_source: Option<DataSource>,
}

/// A stratigraphic unit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnitEvent {
    /// The name of the unit.
    pub name: String,
    /// The unit id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<i64>,
    /// The colour.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colour: Option<Colour>,
    /// The thickness of the unit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thickness: Option<f64>,
    /// The table of the unit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data_source: Option<DataSource>,
    /// The group block. It starts a new group.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<GroupBlock>,
}

/// The block that starts a group of units.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroupBlock {
    /// The name of the group.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// A declared feature for the group.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feature: Option<String>,
    /// The settings of the group function. Only when `feature` is `None`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub settings: Option<ScalarSettings>,
    /// The forced mode.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<GroupMode>,
    /// The base value. The default is 0.0.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_value: Option<f64>,
    /// The observations to leave out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exclude: Option<ObservationFilter>,
}

/// The mode of a group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GroupMode {
    /// The group function uses values.
    Values,
    /// The group function uses interfaces.
    Interfaces,
}

/// A filter for the observations of a group.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObservationFilter {
    /// The kinds of data to leave out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kinds: Option<Vec<UnitDataKind>>,
    /// The units whose data to leave out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub units: Option<Vec<String>>,
    /// The single rows to leave out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rows: Option<Vec<ExcludedRow>>,
}

/// A row to leave out.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExcludedRow {
    /// `None` is the model table. `Some(name)` is the table of that unit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// The row number.
    pub row: usize,
}

/// The kind of an observation of a unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnitDataKind {
    /// A point on the top of the unit.
    Top,
    /// A point on the base of the unit.
    Base,
    /// A point inside the unit.
    Inside,
    /// An orientation.
    Orientation,
    /// A thickness.
    Thickness,
    /// A scalar value.
    Value,
}

/// An unconformity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnconformityEvent {
    /// The name of the unconformity.
    pub name: String,
    /// The type of the contact.
    #[serde(rename = "type")]
    pub kind: ContactType,
    /// The faults that the unconformity truncates.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub truncates: Option<Vec<String>>,
}

/// The type of a contact.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContactType {
    /// The contact erodes the older units.
    Erode,
    /// The younger units lie on the contact.
    Onlap,
}

/// A fault event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FaultEvent {
    /// The name of a declared fault.
    pub feature: String,
    /// The group names that the fault acts on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub acts_on: Option<Vec<String>>,
}

/// A placeholder for a fold event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FoldPlaceholder {
    /// The name of the fold.
    pub name: String,
    /// The name of the fold frame.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frame: Option<String>,
}

/// A placeholder for an intrusion event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IntrusionPlaceholder {
    /// The name of the intrusion.
    pub name: String,
}

/// Read version 3 text. Version 2 gives `RecipeVersion`.
// The body is a stub. A later task writes it.
#[allow(dead_code, unused_variables)]
pub fn parse_history(text: &str, json: bool) -> Result<HistoryRecipe, ModelError> {
    Err(ModelError::Recipe {
        path: String::new(),
        reason: "not implemented".into(),
    })
}
