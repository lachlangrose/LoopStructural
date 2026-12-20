//! The version 3 recipe: one ordered history of the geological events.

use serde::{Deserialize, Serialize};

use crate::error::ModelError;
use crate::recipe::{BoundingBoxEntry, Colour, DataSource, Feature, FoldSettings, ScalarSettings};

pub(crate) mod closure;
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
    /// A domain fault.
    DomainFault(DomainFaultEvent),
    /// A fold. The engine builds no fold for it. It folds the foliation of each older group (FR-018).
    Fold(FoldPlaceholder),
    /// An intrusion. It is a placeholder.
    Intrusion(IntrusionEvent),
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
    /// A point on the contact of an intrusion.
    Contact,
    /// A point outside an intrusion.
    Outside,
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

/// A domain fault event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DomainFaultEvent {
    /// The name of a declared domain fault.
    pub feature: String,
    /// The names of the features on the positive side.
    pub positive: Vec<String>,
    /// The names of the features on the negative side.
    pub negative: Vec<String>,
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
    /// The default fold settings of the features that the event folds (FR-018, FR-022).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub settings: Option<FoldSettings>,
}

/// An intrusion event. With no `feature` it is a placeholder, as before.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IntrusionEvent {
    /// The name of the event. It is also the name of the intrusion unit.
    pub name: String,
    /// The name of a declared intrusion feature. None: a placeholder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feature: Option<String>,
    /// The unit id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<i64>,
    /// The colour of the unit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colour: Option<Colour>,
    /// The table of the unit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data_source: Option<DataSource>,
    /// The faults that the intrusion cuts. None: each older fault.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub truncates: Option<Vec<String>>,
}

/// The schema name of a recipe file.
const SCHEMA_NAME: &str = "LoopStructural.GeologicalModelRecipe";

/// Return the position of an error in the recipe text.
fn at(line: usize, column: usize) -> String {
    format!("line {line}, column {column}")
}

/// Make a recipe error from a key path and a reason.
fn recipe_error(path: &str, reason: String) -> ModelError {
    ModelError::Recipe {
        path: path.to_string(),
        reason,
    }
}

/// Make a recipe error from a YAML error.
fn yaml_error(e: &serde_yaml_ng::Error) -> ModelError {
    let path = e
        .location()
        .map(|l| at(l.line(), l.column()))
        .unwrap_or_default();
    recipe_error(&path, e.to_string())
}

/// Check the schema name and the version. `schema` and `version` are the
/// values of the two keys, if they exist.
fn check_header(schema: Option<&str>, version: Option<u64>) -> Result<(), ModelError> {
    if schema != Some(SCHEMA_NAME) {
        return Err(recipe_error(
            "schema",
            format!("the schema name must be {SCHEMA_NAME}"),
        ));
    }
    match version {
        Some(v) if v == u64::from(HISTORY_VERSION) => Ok(()),
        Some(found) => Err(ModelError::RecipeVersion {
            found: u32::try_from(found).unwrap_or(u32::MAX),
            supported: HISTORY_VERSION,
        }),
        None => Err(recipe_error(
            "version",
            "the version must be an integer".into(),
        )),
    }
}

/// Make a recipe error from the error of a typed read. `entry` gives the
/// `name` and the `kind` of the feature entry with a given index in the raw
/// document. The names go in the text only. They do not change what is read.
fn path_error<E: std::fmt::Display>(
    e: &serde_path_to_error::Error<E>,
    entry: impl Fn(usize) -> (Option<String>, Option<String>),
) -> ModelError {
    let mut path = e.path().to_string();
    if let Some(rest) = path.strip_prefix("model.features[")
        && let Some((digits, tail)) = rest.split_once(']')
        && let Ok(index) = digits.parse::<usize>()
        && let (Some(name), kind) = entry(index)
    {
        let label = match kind {
            Some(kind) => format!(" ({kind} '{name}')"),
            None => format!(" ('{name}')"),
        };
        path = format!("model.features[{index}]{label}{tail}");
    }
    recipe_error(&path, e.inner().to_string())
}

/// The name of a feature and its abut entries, as `check_abut_sides` reads them.
type AbutFeature<'a> = (Option<&'a str>, Vec<(Option<&'a str>, bool)>);

/// Check that each abut entry of each feature has a side. `features` has one
/// item for each feature: its name and its abut entries. An abut entry is the
/// name of the fault that is abutted and a flag that is true if the entry has
/// the key `side`. An entry that is not a map has the flag true, so that the
/// typed read gives its error. The first entry with no side gives an error.
fn check_abut_sides(features: &[AbutFeature<'_>]) -> Result<(), ModelError> {
    for (k, (name, abuts)) in features.iter().enumerate() {
        if let Some(j) = abuts.iter().position(|(_, has_side)| !has_side) {
            let a = name.unwrap_or("?");
            let b = abuts[j].0.unwrap_or("?");
            return Err(recipe_error(
                &format!("model.features[{k}].abuts[{j}]"),
                format!("the fault '{a}' abuts the fault '{b}' with no side; give side 1 or -1"),
            ));
        }
    }
    Ok(())
}

/// Read version 3 text. `json` is true for JSON and false for YAML.
/// Version 2 gives `RecipeVersion`.
pub fn parse_history(text: &str, json: bool) -> Result<HistoryRecipe, ModelError> {
    if json {
        let value: serde_json::Value = serde_json::from_str(text)
            .map_err(|e| recipe_error(&at(e.line(), e.column()), e.to_string()))?;
        check_header(
            value.get("schema").and_then(serde_json::Value::as_str),
            value.get("version").and_then(serde_json::Value::as_u64),
        )?;
        let features: Vec<AbutFeature<'_>> = value
            .pointer("/model/features")
            .and_then(serde_json::Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .map(|f| {
                        let abuts = f
                            .get("abuts")
                            .and_then(serde_json::Value::as_array)
                            .map(|a| {
                                a.iter()
                                    .map(|e| match e.as_object() {
                                        Some(m) => (
                                            m.get("fault").and_then(serde_json::Value::as_str),
                                            m.contains_key("side"),
                                        ),
                                        None => (None, true),
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        (f.get("name").and_then(serde_json::Value::as_str), abuts)
                    })
                    .collect()
            })
            .unwrap_or_default();
        check_abut_sides(&features)?;
        let mut de = serde_json::Deserializer::from_str(text);
        serde_path_to_error::deserialize(&mut de).map_err(|e| {
            path_error(&e, |i| {
                let f = value.pointer(&format!("/model/features/{i}"));
                let text = |k: &str| {
                    f.and_then(|f| f.get(k))
                        .and_then(serde_json::Value::as_str)
                        .map(str::to_string)
                };
                (text("name"), text("kind"))
            })
        })
    } else {
        let value: serde_yaml_ng::Value =
            serde_yaml_ng::from_str(text).map_err(|e| yaml_error(&e))?;
        check_header(
            value.get("schema").and_then(serde_yaml_ng::Value::as_str),
            value.get("version").and_then(serde_yaml_ng::Value::as_u64),
        )?;
        let features: Vec<AbutFeature<'_>> = value
            .get("model")
            .and_then(|m| m.get("features"))
            .and_then(serde_yaml_ng::Value::as_sequence)
            .map(|items| {
                items
                    .iter()
                    .map(|f| {
                        let abuts = f
                            .get("abuts")
                            .and_then(serde_yaml_ng::Value::as_sequence)
                            .map(|a| {
                                a.iter()
                                    .map(|e| match e.as_mapping() {
                                        Some(_) => (
                                            e.get("fault").and_then(serde_yaml_ng::Value::as_str),
                                            e.get("side").is_some(),
                                        ),
                                        None => (None, true),
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        (f.get("name").and_then(serde_yaml_ng::Value::as_str), abuts)
                    })
                    .collect()
            })
            .unwrap_or_default();
        check_abut_sides(&features)?;
        let de = serde_yaml_ng::Deserializer::from_str(text);
        serde_path_to_error::deserialize(de).map_err(|e| {
            path_error(&e, |i| {
                let f = value
                    .get("model")
                    .and_then(|m| m.get("features"))
                    .and_then(|f| f.get(i));
                let text = |k: &str| {
                    f.and_then(|f| f.get(k))
                        .and_then(serde_yaml_ng::Value::as_str)
                        .map(str::to_string)
                };
                (text("name"), text("kind"))
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Return version 3 text with 2 faults. `A` abuts `B` with the `abut` entry.
    fn abut_text(abut: &str, json: bool) -> String {
        if json {
            format!(
                r#"{{"schema":"LoopStructural.GeologicalModelRecipe","version":3,
"model":{{"bounding_box":{{"origin":[0,0,0],"maximum":[1,1,1],"nsteps":[2,2,2]}},
"features":[
{{"kind":"fault","name":"A","displacement":5,"abuts":[{abut}]}},
{{"kind":"fault","name":"B","displacement":3}}]}}}}"#
            )
        } else {
            format!(
                r#"
schema: LoopStructural.GeologicalModelRecipe
version: 3
model:
  bounding_box: {{origin: [0, 0, 0], maximum: [1, 1, 1], nsteps: [2, 2, 2]}}
  features:
    - {{kind: fault, name: A, displacement: 5, abuts: [{abut}]}}
    - {{kind: fault, name: B, displacement: 3}}
"#
            )
        }
    }

    /// Check that an abut with no side gives an error that names the 2 faults.
    fn check_no_side(json: bool) {
        let text = abut_text(
            if json {
                r#"{"fault":"B"}"#
            } else {
                "{fault: B}"
            },
            json,
        );
        match parse_history(&text, json) {
            Err(ModelError::Recipe { path, reason }) => {
                assert_eq!(path, "model.features[0].abuts[0]", "reason: {reason}");
                assert!(reason.contains("'A'"), "reason: {reason}");
                assert!(reason.contains("'B'"), "reason: {reason}");
                assert!(reason.contains("no side"), "reason: {reason}");
            }
            other => panic!("expected a recipe error, found {other:?}"),
        }
    }

    #[test]
    fn abut_with_no_side_names_the_faults_yaml() {
        check_no_side(false);
    }

    #[test]
    fn abut_with_no_side_names_the_faults_json() {
        check_no_side(true);
    }

    #[test]
    fn abut_with_side_2_keeps_the_present_error() {
        for json in [false, true] {
            let abut = if json {
                r#"{"fault":"B","side":2}"#
            } else {
                "{fault: B, side: 2}"
            };
            match parse_history(&abut_text(abut, json), json) {
                Err(ModelError::Recipe { reason, .. }) => {
                    assert!(reason.contains("side must be 1 or -1"), "reason: {reason}");
                }
                other => panic!("expected a recipe error, found {other:?}"),
            }
        }
    }
}
