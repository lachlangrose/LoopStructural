//! Convert a version 2 recipe to a version 3 recipe.
//!
//! The module has no state.

use crate::ContactType;
use crate::HistoryRecipe;
use crate::api::{LoadOptions, Model};
use crate::data::{CellValue, RawColumn, RawTable, VectorType};
use crate::error::ModelError;
use crate::history::{
    BasementEvent, FaultEvent, GroupBlock, HistoryEvent, HistorySection, UnconformityEvent,
    UnitEvent,
};
use crate::orientation::import_orientations;
use crate::recipe::{
    BoundingBoxEntry, Colour, CutEntry, DataSource, Feature, FrameModel, Keep, ReferenceDataSource,
    UnconformityEntry, UnconformityType,
};
use crate::{load_solved_fields, recipe_digest, write_solved_fields};
use loop_common_core::error::CoreError;
use loop_common_core::factory::{MethodFactory, SupportSpec};
use loop_common_core::interpolator::Interpolator;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The schema name of a recipe file.
const SCHEMA_NAME: &str = "LoopStructural.GeologicalModelRecipe";

/// The `model` section of a version 2 recipe. The library no longer reads version 2.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct ModelSection {
    bounding_box: BoundingBoxEntry,
    data_source: Option<DataSource>,
    features: Option<Vec<Feature>>,
    position_tolerance: Option<f64>,
    stratigraphic_column: ColumnEntry,
    unconformities: Option<Vec<UnconformityEntry>>,
}

/// The `stratigraphic_column` of a version 2 recipe.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct ColumnEntry {
    elements: Vec<ColumnElement>,
    group_mapping: BTreeMap<String, String>,
}

/// An element of a version 2 column: a unit or an unconformity.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum ColumnElement {
    Unit(UnitEntry),
    #[expect(
        dead_code,
        reason = "serde checks the keys, the converter needs only the place"
    )]
    Unconformity(ColumnUnconformityEntry),
}

/// An unconformity of a version 2 column.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    dead_code,
    reason = "serde checks the keys, the converter does not use them"
)]
struct ColumnUnconformityEntry {
    name: String,
    unconformity_type: ColumnUnconformityType,
    uuid: Option<String>,
}

/// The type of an unconformity in a version 2 column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ColumnUnconformityType {
    Erode,
    Onlap,
}

/// A unit of a version 2 column.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct UnitEntry {
    colour: Option<Colour>,
    id: Option<i64>,
    max_value: Option<f64>,
    min_value: Option<f64>,
    name: String,
    #[expect(dead_code, reason = "version 3 has no such key")]
    thickness: Option<f64>,
    #[expect(dead_code, reason = "version 3 has no such key")]
    uuid: Option<String>,
}

/// An error of the conversion.
#[derive(Debug, Clone)]
pub enum ConvertError {
    /// The version 2 recipe is not valid, or the engine cannot convert it.
    Recipe(String),
    /// A file cannot be read.
    Read { path: PathBuf, reason: String },
    /// A file cannot be written.
    Write { path: PathBuf, reason: String },
    /// The model at `path` cannot be loaded for the check.
    Load { path: PathBuf, source: ModelError },
    /// The solved fields cannot be copied.
    Fields(ModelError),
}

impl ConvertError {
    fn read(path: &Path, e: impl fmt::Display) -> Self {
        ConvertError::Read {
            path: path.to_path_buf(),
            reason: e.to_string(),
        }
    }

    fn write(path: &Path, e: impl fmt::Display) -> Self {
        ConvertError::Write {
            path: path.to_path_buf(),
            reason: e.to_string(),
        }
    }
}

impl From<String> for ConvertError {
    fn from(reason: String) -> Self {
        ConvertError::Recipe(reason)
    }
}

impl fmt::Display for ConvertError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConvertError::Recipe(reason) => f.write_str(reason),
            ConvertError::Read { path, reason } => {
                write!(f, "cannot read {}: {reason}", path.display())
            }
            ConvertError::Write { path, reason } => {
                write!(f, "cannot write {}: {reason}", path.display())
            }
            ConvertError::Load { path, source } => {
                write!(f, "cannot load {}: {source}", path.display())
            }
            ConvertError::Fields(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for ConvertError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ConvertError::Load { source, .. } | ConvertError::Fields(source) => Some(source),
            _ => None,
        }
    }
}

/// The result of a conversion.
pub struct Converted {
    /// The version 3 recipe.
    pub recipe: HistoryRecipe,
    /// The tables that the recipe uses. Each entry is a file name and the rows of cells.
    pub tables: Vec<(String, Vec<Vec<String>>)>,
    /// The notes for the user about the conversion.
    pub notes: Vec<String>,
}

/// A group of the column, as the rule R1 makes it.
struct ColumnGroup {
    /// The name of the mapped feature.
    feature: String,
    /// The units of the group, the oldest first.
    units: Vec<UnitEntry>,
}

/// A group that stays a group of the version 3 history.
struct KeptGroup {
    /// The name of the mapped feature.
    feature: String,
    /// The contact below the group. `None` for the lowest group.
    contact: Option<ContactType>,
    /// The base value of the group.
    base: Option<f64>,
    /// True if an onlap event goes directly above the units of the group.
    onlap_above: bool,
    /// The units of the group, the oldest first.
    units: Vec<UnitEntry>,
}

/// Convert the text of a version 2 recipe.
///
/// `json` is true for JSON text and false for YAML text. `folder` is the folder
/// that holds the data files of the source, if known.
pub fn convert(
    v2_text: &str,
    json: bool,
    folder: Option<&Path>,
) -> Result<Converted, ConvertError> {
    let model = read_model(v2_text, json)?;
    let mut notes = Vec::new();
    let mut features = model.features.clone().unwrap_or_default();
    let entries = model.unconformities.clone().unwrap_or_default();
    let column_groups = column_groups(&model.stratigraphic_column, &features, &mut notes)?;
    let ordered = age_order(column_groups, &features)?;
    let domains = domain_fault_names(&features);
    let (kept, basement) = keep_groups(ordered, &entries, &features, &domains, &mut notes);

    // The version 2 faults of each kept group, before the declared features change.
    let group_faults: Vec<Vec<String>> = kept
        .iter()
        .map(|g| faults_of(&model.features, &g.feature))
        .collect();
    let fault_cuts: Vec<(String, Vec<CutEntry>)> = model
        .features
        .iter()
        .flatten()
        .filter(|f| matches!(f, Feature::Fault(_)))
        .map(|f| {
            // A domain crop is not a cut that an erode gives. The declared fault keeps it.
            let cuts = cuts_of(f)
                .iter()
                .filter(|c| !domains.contains(&c.feature))
                .cloned()
                .collect();
            (feature_name(f).to_string(), cuts)
        })
        .collect();

    declare_features(&mut features, &kept, &entries, &domains, &mut notes)?;
    for group in &kept {
        let source = model
            .features
            .iter()
            .flatten()
            .find(|f| matches!(f, Feature::Foliation(_)) && feature_name(f) == group.feature);
        if let Some(Feature::Foliation(e)) = source
            && e.data_source.is_some()
        {
            return Err(ConvertError::Recipe(format!(
                "the group function {} has a data_source key: the converter does not move it",
                group.feature
            )));
        }
    }

    let places = fault_places(&kept, &group_faults, &fault_cuts, &mut notes);
    check_fault_cuts(&kept, &places, &fault_cuts)?;
    let history = history_events(
        &model,
        &kept,
        basement,
        &domains,
        &places,
        &fault_cuts,
        &mut notes,
    );

    // Rule R8: the model table.
    let mut tables = Vec::new();
    let mut data_source = model.data_source;
    if let Some(source) = &data_source {
        let names = final_unit_names(&history, &kept);
        let (name, rows) = convert_table(source, folder, &kept, &names, &mut notes)?;
        data_source = Some(DataSource::Reference(ReferenceDataSource {
            path: name.clone(),
        }));
        tables.push((name, rows));
    }

    feature_tables(&mut features, folder, &mut tables, &mut notes)?;

    let recipe = HistoryRecipe {
        schema: SCHEMA_NAME.to_string(),
        version: 3,
        model: HistorySection {
            bounding_box: model.bounding_box,
            data_source,
            position_tolerance: model.position_tolerance,
            frame_model: None,
            history,
            features: (!features.is_empty()).then_some(features),
        },
    };
    Ok(Converted {
        recipe,
        tables,
        notes,
    })
}

/// Read the model section of a version 2 recipe.
fn read_model(v2_text: &str, json: bool) -> Result<ModelSection, String> {
    // A YAML reader reads JSON text too, but a JSON reader gives better messages.
    let root: serde_yaml_ng::Value = if json {
        serde_json::from_str(v2_text).map_err(|e| e.to_string())?
    } else {
        serde_yaml_ng::from_str(v2_text).map_err(|e| e.to_string())?
    };
    if root.get("schema").and_then(serde_yaml_ng::Value::as_str) != Some(SCHEMA_NAME) {
        return Err(format!("the schema name must be {SCHEMA_NAME}"));
    }
    match root.get("version").and_then(serde_yaml_ng::Value::as_u64) {
        Some(2) => {}
        Some(found) => return Err(format!("the version must be 2, not {found}")),
        None => return Err("the version must be an integer".into()),
    }
    let mut model_value = root.get("model").ok_or("the key model is missing")?.clone();
    // The key `group_mapping` can be absent in a version 2 recipe. The names are `Group_<i>`.
    if let Some(column) = model_value
        .get_mut("stratigraphic_column")
        .and_then(serde_yaml_ng::Value::as_mapping_mut)
    {
        let key = serde_yaml_ng::Value::from("group_mapping");
        if !column.contains_key(&key) {
            column.insert(key, serde_yaml_ng::Value::Mapping(Default::default()));
        }
    }
    serde_yaml_ng::from_value(model_value).map_err(|e| format!("model: {e}"))
}

/// Rule R2: the declared features. A group that stays a group of a foliation has no
/// declared feature, unless it has domain crops. Its group block holds the settings.
/// A group function that has domain crops stays a declared feature with its settings
/// and only its domain crops. The group block names it.
fn declare_features(
    features: &mut Vec<Feature>,
    kept: &[KeptGroup],
    entries: &[UnconformityEntry],
    domains: &BTreeSet<String>,
    notes: &mut Vec<String>,
) -> Result<(), String> {
    let kept_names: BTreeSet<&str> = kept.iter().map(|g| g.feature.as_str()).collect();
    features.retain(|f| {
        !(matches!(f, Feature::Foliation(_))
            && kept_names.contains(feature_name(f))
            && domain_crops_of(f, domains).is_empty())
    });
    for feature in features.iter_mut() {
        let name = feature_name(feature).to_string();
        if kept_names.contains(name.as_str()) {
            // The history gives the faults and the cuts of a group function.
            let crops = domain_crops_of(feature, domains);
            if !crops.is_empty() {
                notes.push(format!(
                    "the group function {name} keeps its domain crops: {}",
                    crop_text(&crops)
                ));
            }
            let crops = (!crops.is_empty()).then_some(crops);
            if let Feature::Foliation(e) = feature {
                e.cut_by = crops.clone();
                e.faults = None;
            }
            if let Feature::FoldedFoliation(e) = feature {
                if e.data_source.is_some() {
                    return Err(format!(
                        "the group function {name} has a data_source key: the converter does not move it"
                    ));
                }
                e.cut_by = crops;
                e.faults = None;
            }
            continue;
        }
        if let Feature::Fault(e) = feature {
            // The history derives the cuts of a fault (rule R7). The fault keeps its
            // domain crops.
            let crops: Vec<CutEntry> = e
                .cut_by
                .iter()
                .flatten()
                .filter(|c| domains.contains(&c.feature))
                .cloned()
                .collect();
            if !crops.is_empty() {
                notes.push(format!(
                    "the fault {name} keeps its domain crops: {}",
                    crop_text(&crops)
                ));
            }
            e.cut_by = (!crops.is_empty()).then_some(crops);
        }
        if let Some(entry) = entries.iter().find(|e| e.feature == name) {
            let cut = CutEntry {
                feature: name.clone(),
                keep: match entry.kind {
                    UnconformityType::Erosional => Keep::Above,
                    UnconformityType::Onlap => Keep::Below,
                },
                value: entry.value,
            };
            match cut_by_mut(feature) {
                Some(list) => list.get_or_insert_with(Vec::new).insert(0, cut),
                None => notes.push(format!(
                    "the list entry of {name} is not used: the feature has no cut_by key"
                )),
            }
        }
    }
    Ok(())
}

/// The version 2 cuts of each fault, without its domain crops.
type FaultCuts = [(String, Vec<CutEntry>)];

/// The places of the faults in the history (rules R6 and R7).
struct FaultPlaces<'a> {
    /// The faults directly after each kept group, in the order of the history. The group is
    /// the youngest one that lists the fault.
    at_group: Vec<Vec<&'a str>>,
    /// The faults after the last group.
    at_end: Vec<&'a str>,
    /// The explicit `acts_on` list of each fault. `None`: the derived set is correct.
    acts_on: Vec<(&'a str, Option<Vec<String>>)>,
}

impl FaultPlaces<'_> {
    /// The faults before the erode below the group `g`. An erode truncates them.
    fn before_erode(&self, g: usize) -> Vec<&str> {
        self.at_group[..g.min(self.at_group.len())]
            .iter()
            .flatten()
            .copied()
            .collect()
    }
}

/// Find the place and the explicit list of each fault.
fn fault_places<'a>(
    kept: &[KeptGroup],
    group_faults: &'a [Vec<String>],
    fault_cuts: &'a FaultCuts,
    notes: &mut Vec<String>,
) -> FaultPlaces<'a> {
    // Rule R6: the place of each fault. `place[i]` is the index of the youngest kept group
    // that lists the fault, or `None` for a fault after the last group.
    let fault_names: Vec<&str> = fault_cuts.iter().map(|(n, _)| n.as_str()).collect();
    let place_of = |name: &str| {
        group_faults
            .iter()
            .rposition(|l| l.iter().any(|f| f == name))
    };
    // The faults of each place, in the order of the history.
    let mut at_group: Vec<Vec<&str>> = vec![Vec::new(); kept.len()];
    let mut at_end: Vec<&str> = Vec::new();
    for (g, list) in group_faults.iter().enumerate() {
        for name in list.iter().rev() {
            let name = name.as_str();
            if fault_names.contains(&name)
                && place_of(name) == Some(g)
                && !at_group[g].contains(&name)
            {
                at_group[g].push(name);
            }
        }
    }
    for name in &fault_names {
        if place_of(name).is_none() {
            at_end.push(name);
        }
    }

    // Rule R7: the explicit lists.
    let mut acts_on: Vec<(&str, Option<Vec<String>>)> = Vec::new();
    for (g, names) in at_group.iter().enumerate() {
        for &name in names {
            // The derived set is each group up to `g`.
            let derived: Vec<usize> = (0..=g).collect();
            acts_on.push((
                name,
                acts_on_list(name, &derived, kept, group_faults, notes),
            ));
        }
    }
    for &name in &at_end {
        let derived: Vec<usize> = (0..kept.len()).collect();
        acts_on.push((
            name,
            acts_on_list(name, &derived, kept, group_faults, notes),
        ));
    }
    FaultPlaces {
        at_group,
        at_end,
        acts_on,
    }
}

/// Check that each cut of a fault comes from an erode of the history. A cut must name the group
/// function above an erode, and the fault must be before that erode.
fn check_fault_cuts(
    kept: &[KeptGroup],
    places: &FaultPlaces<'_>,
    fault_cuts: &FaultCuts,
) -> Result<(), String> {
    for (fault, cuts) in fault_cuts {
        for cut in cuts {
            let erode = kept
                .iter()
                .position(|g| g.feature == cut.feature && g.contact == Some(ContactType::Erode));
            let valid = cut.keep == Keep::Below
                && erode.is_some_and(|g| places.before_erode(g).contains(&fault.as_str()));
            if !valid {
                return Err(format!(
                    "the cut of the fault {fault} by {} cannot come from an erode of the history",
                    cut.feature
                ));
            }
        }
    }
    Ok(())
}

/// Make the events of the version 3 history, the oldest first.
fn history_events(
    model: &ModelSection,
    kept: &[KeptGroup],
    basement: Option<UnitEntry>,
    domains: &BTreeSet<String>,
    places: &FaultPlaces<'_>,
    fault_cuts: &FaultCuts,
    notes: &mut Vec<String>,
) -> Vec<HistoryEvent> {
    let truncates_of = |g: usize, notes: &mut Vec<String>| -> Option<Vec<String>> {
        let derived = places.before_erode(g);
        let wanted: Vec<&str> = derived
            .iter()
            .copied()
            .filter(|name| {
                fault_cuts
                    .iter()
                    .any(|(n, c)| n == name && c.iter().any(|c| c.feature == kept[g].feature))
            })
            .collect();
        (wanted != derived).then(|| {
            let list: Vec<String> = wanted.iter().map(|n| (*n).to_string()).collect();
            notes.push(format!(
                "the erode of group {} has an explicit truncates list: {}",
                kept[g].feature,
                list.join(", ")
            ));
            list
        })
    };

    let mut history = Vec::new();
    if let Some(unit) = basement {
        history.push(HistoryEvent::Basement(BasementEvent {
            enabled: None,
            name: Some(unit.name),
            id: unit.id,
            colour: unit.colour,
            data_source: None,
        }));
    }
    let fault_event = |name: &str| {
        let list = places
            .acts_on
            .iter()
            .find(|(n, _)| *n == name)
            .and_then(|(_, l)| l.clone());
        HistoryEvent::Fault(FaultEvent {
            feature: name.to_string(),
            acts_on: list,
        })
    };
    for (g, group) in kept.iter().enumerate() {
        if let Some(kind) = group.contact {
            let truncates = match kind {
                ContactType::Erode => truncates_of(g, notes),
                ContactType::Onlap => None,
            };
            history.push(HistoryEvent::Unconformity(UnconformityEvent {
                name: format!("{}_unconformity", group.feature),
                kind,
                truncates,
            }));
        }
        let (block_feature, block_settings) = block_keys(model, &group.feature, domains);
        for (i, unit) in group.units.iter().enumerate() {
            history.push(HistoryEvent::Unit(UnitEvent {
                name: unit.name.clone(),
                id: unit.id,
                colour: unit.colour.clone(),
                thickness: thickness(unit, group.base),
                data_source: None,
                group: (i == 0).then(|| GroupBlock {
                    name: Some(group.feature.clone()),
                    feature: block_feature.clone(),
                    settings: block_settings.clone(),
                    mode: None,
                    base_value: group.base,
                    exclude: None,
                }),
            }));
        }
        if group.onlap_above {
            history.push(HistoryEvent::Unconformity(UnconformityEvent {
                name: format!("{}_onlap", group.feature),
                kind: ContactType::Onlap,
                truncates: None,
            }));
        }
        history.extend(places.at_group[g].iter().map(|name| fault_event(name)));
    }
    history.extend(places.at_end.iter().map(|name| fault_event(name)));
    rename_duplicates(&mut history, notes);
    history
}

/// Convert the tables of the features and add them to `tables`.
fn feature_tables(
    features: &mut [Feature],
    folder: Option<&Path>,
    tables: &mut Vec<(String, Vec<Vec<String>>)>,
    notes: &mut Vec<String>,
) -> Result<(), String> {
    for feature in features {
        let name = feature_name(feature).to_string();
        let Some(slot) = feature_source_mut(feature) else {
            continue;
        };
        let Some(source) = slot.as_ref() else {
            continue;
        };
        let (file, rows) = read_rows(source, folder)?;
        let file = match source {
            DataSource::Inline(_) => format!("{name}_data.csv"),
            DataSource::Reference(_) => file,
        };
        if tables.iter().any(|(n, _)| *n == file) {
            return Err(format!(
                "the table {file} of the feature {name} has the name of another table: the converter does not support it"
            ));
        }
        let rows = vector_rows(rows, &file, notes)?;
        *slot = Some(DataSource::Reference(ReferenceDataSource {
            path: file.clone(),
        }));
        tables.push((file, rows));
    }
    Ok(())
}

/// The `faults` list of a foliation or folded foliation.
fn faults_of(features: &Option<Vec<Feature>>, name: &str) -> Vec<String> {
    for feature in features.iter().flatten() {
        match feature {
            Feature::Foliation(e) if e.name == name => return e.faults.clone().unwrap_or_default(),
            Feature::FoldedFoliation(e) if e.name == name => {
                return e.faults.clone().unwrap_or_default();
            }
            _ => {}
        }
    }
    Vec::new()
}

/// Rule R7: the `acts_on` list of a fault. `derived` holds the indexes of the groups on
/// which the history makes the fault act. The result is `None` if version 2 has the same set.
fn acts_on_list(
    fault: &str,
    derived: &[usize],
    kept: &[KeptGroup],
    group_faults: &[Vec<String>],
    notes: &mut Vec<String>,
) -> Option<Vec<String>> {
    let wanted: Vec<usize> = (0..kept.len())
        .filter(|&g| group_faults[g].iter().any(|f| f == fault))
        .collect();
    if wanted == derived {
        return None;
    }
    let list: Vec<String> = wanted.iter().map(|&g| kept[g].feature.clone()).collect();
    notes.push(format!(
        "the fault {fault} has an explicit acts_on list: {}",
        list.join(", ")
    ));
    Some(list)
}

/// The final names of the units of each kept group, after the renames.
fn final_unit_names(history: &[HistoryEvent], kept: &[KeptGroup]) -> Vec<Vec<String>> {
    let mut names = history.iter().filter_map(|e| match e {
        HistoryEvent::Unit(u) => Some(u.name.clone()),
        _ => None,
    });
    kept.iter()
        .map(|g| names.by_ref().take(g.units.len()).collect())
        .collect()
}

/// The text of a cell, as a CSV file has it.
fn cell_text(cell: &CellValue) -> String {
    match cell {
        CellValue::Null => String::new(),
        CellValue::Bool(b) => b.to_string(),
        CellValue::Int(i) => i.to_string(),
        CellValue::Float(f) if f.is_nan() => String::new(),
        CellValue::Float(f) => f.to_string(),
        CellValue::Text(t) => t.clone(),
    }
}

/// The rows of a table with a header row. The cells are text.
fn read_rows(
    source: &DataSource,
    folder: Option<&Path>,
) -> Result<(String, Vec<Vec<String>>), String> {
    match source {
        DataSource::Inline(inline) => {
            let frame = &inline.dataframe;
            let mut rows = vec![frame.columns.clone()];
            rows.extend(
                frame
                    .data
                    .iter()
                    .map(|row| row.iter().map(cell_text).collect()),
            );
            Ok(("model_data.csv".to_string(), rows))
        }
        DataSource::Reference(reference) => {
            let path = match folder {
                Some(folder) => folder.join(&reference.path),
                None => Path::new(&reference.path).to_path_buf(),
            };
            let mut reader = csv::ReaderBuilder::new()
                .has_headers(false)
                .flexible(true)
                .from_path(&path)
                .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
            let mut rows = Vec::new();
            for record in reader.records() {
                let record = record.map_err(|e| format!("cannot read {}: {e}", path.display()))?;
                rows.push(record.iter().map(str::to_string).collect());
            }
            let name = Path::new(&reference.path).file_name().map_or_else(
                || "model_data.csv".to_string(),
                |n| n.to_string_lossy().into(),
            );
            Ok((name, rows))
        }
    }
}

/// The columns that a row of a group function must not have.
const UNSUPPORTED_COLUMNS: [&str; 5] = ["tangent", "interface", "l", "u", "pair_id"];
/// The columns of an orientation.
const VECTOR_COLUMNS: [&str; 4] = ["vx", "vy", "vz", "vector_type"];
/// The old vector columns and the polarity column of a version 2 table.
const OLD_VECTOR_NAMES: [&str; 9] = ["nx", "ny", "nz", "gx", "gy", "gz", "tx", "ty", "tz"];

/// True if the cell has a number.
fn has_number(cell: &str) -> bool {
    cell.trim().parse::<f64>().is_ok_and(|v| !v.is_nan())
}

/// The number of rows with an old vector set and a polarity that flips the vector.
fn polarity_rows(rows: &[Vec<String>]) -> usize {
    let Some(header) = rows.first() else {
        return 0;
    };
    let Some(polarity) = header.iter().position(|h| h == "polarity") else {
        return 0;
    };
    let old: Vec<usize> = OLD_VECTOR_NAMES
        .iter()
        .filter_map(|n| header.iter().position(|h| h == n))
        .collect();
    rows.iter()
        .skip(1)
        .filter(|row| {
            let cell = |c: usize| row.get(c).map_or("", String::as_str);
            let flips = cell(polarity)
                .trim()
                .parse::<f64>()
                .is_ok_and(|p| p == 0.0 || p == -1.0);
            flips && old.iter().any(|&c| has_number(cell(c)))
        })
        .count()
}

/// The text of a cell of an imported table.
fn imported_text(cell: CellValue) -> String {
    match cell {
        CellValue::Float(v) if v.is_nan() => String::new(),
        CellValue::Float(v) => format!("{v:?}"),
        other => cell_text(&other),
    }
}

/// Convert the vector columns of a table with a header row (rule R8 and the feature tables):
/// the old vector sets, strike, dip and polarity become `vx`, `vy`, `vz` and `vector_type`.
/// `file` names the table in notes and errors.
fn vector_rows(
    rows: Vec<Vec<String>>,
    file: &str,
    notes: &mut Vec<String>,
) -> Result<Vec<Vec<String>>, String> {
    let Some(header) = rows.first() else {
        return Ok(rows);
    };
    let columns = (0..header.len())
        .map(|c| {
            RawColumn::Value(
                rows.iter()
                    .skip(1)
                    .map(|row| CellValue::Text(row.get(c).cloned().unwrap_or_default()))
                    .collect(),
            )
        })
        .collect();
    let table = RawTable {
        names: header.clone(),
        columns,
    };
    let flipped = polarity_rows(&rows);
    let report = import_orientations(&table, VectorType::Gradient, file)
        .map_err(|e| format!("{file}: {e}"))?;
    if report.split_rows > 0 {
        notes.push(format!(
            "split {} rows with two or more vector sets of {file} into one row for each set",
            report.split_rows
        ));
    }
    if flipped > 0 {
        notes.push(format!(
            "applied the polarity of {file} to {flipped} rows with a vector; version 2 applied it only to strike and dip rows"
        ));
    }
    let table = report.table;
    let count = table.columns.first().map_or(0, |column| match column {
        RawColumn::Number(values) => values.len(),
        RawColumn::Value(values) => values.len(),
    });
    let mut out = vec![table.names.clone()];
    for row in 0..count {
        out.push(
            table
                .columns
                .iter()
                .map(|column| match column {
                    RawColumn::Number(values) => imported_text(CellValue::Float(values[row])),
                    RawColumn::Value(values) => imported_text(values[row].clone()),
                })
                .collect(),
        );
    }
    Ok(out)
}

/// Rule R8: the model table. A row of a group function gets the columns `unit` and `kind` and
/// no `feature_name`. The other rows stay as written. Returns the file name and the rows.
fn convert_table(
    source: &DataSource,
    folder: Option<&Path>,
    kept: &[KeptGroup],
    unit_names: &[Vec<String>],
    notes: &mut Vec<String>,
) -> Result<(String, Vec<Vec<String>>), String> {
    let (name, rows) = read_rows(source, folder)?;
    let mut rows = vector_rows(rows, &name, notes)?;
    let Some(header) = rows.first().cloned() else {
        return Ok((name, rows));
    };
    let column = |n: &str| header.iter().position(|h| h == n);
    let feature_column = column("feature_name");
    let val_column = column("val");
    let vector_columns: Vec<usize> = VECTOR_COLUMNS.iter().filter_map(|n| column(n)).collect();
    let unsupported: Vec<usize> = UNSUPPORTED_COLUMNS
        .iter()
        .filter_map(|n| column(n))
        .collect();
    let unit_column = header.len();
    let mut out = vec![header.clone()];
    out[0].extend(["unit".to_string(), "kind".to_string()]);
    for (number, row) in rows.drain(..).enumerate().skip(1) {
        let group = feature_column
            .and_then(|c| row.get(c))
            .and_then(|f| kept.iter().position(|g| g.feature == *f));
        let (Some(group), Some(feature_column)) = (group, feature_column) else {
            let mut row = row;
            row.resize(unit_column, String::new());
            row.extend([String::new(), String::new()]);
            out.push(row);
            continue;
        };
        let cell = |c: usize| row.get(c).map_or("", String::as_str);
        if let Some(&c) = unsupported.iter().find(|&&c| !cell(c).trim().is_empty()) {
            return Err(format!(
                "row {number} of the model table has a value in the column {}: the converter does not support it",
                header[c]
            ));
        }
        let value = val_column.filter(|&c| has_number(cell(c)));
        let has_vector = vector_columns.iter().any(|&c| has_number(cell(c)));
        if value.is_none() && !has_vector {
            notes.push(format!(
                "dropped row {number} of the model table: the row of group {} has no val and no vector",
                kept[group].feature
            ));
            continue;
        }
        let units = &kept[group].units;
        let names = &unit_names[group];
        let mut base = row.clone();
        base.resize(unit_column, String::new());
        base[feature_column] = String::new();
        if let Some(c) = value {
            let val: f64 = cell(c).trim().parse().unwrap_or(f64::NAN);
            let at = units
                .iter()
                .position(|u| {
                    u.min_value.unwrap_or(f64::NEG_INFINITY) <= val
                        && val < u.max_value.unwrap_or(f64::INFINITY)
                })
                .unwrap_or(0);
            let mut line = base.clone();
            for &v in &vector_columns {
                line[v] = String::new();
            }
            line.extend([names[at].clone(), "value".to_string()]);
            out.push(line);
        }
        if has_vector {
            let mut line = base;
            if let Some(c) = val_column {
                line[c] = String::new();
            }
            line.extend([names[0].clone(), "orientation".to_string()]);
            out.push(line);
        }
    }
    Ok((name, out))
}

/// The `data_source` key of a feature.
fn feature_source_mut(feature: &mut Feature) -> Option<&mut Option<DataSource>> {
    Some(match feature {
        Feature::DomainFault(_) => return None,
        Feature::Foliation(e) => &mut e.data_source,
        Feature::Fault(e) => &mut e.data_source,
        Feature::FoldFrame(e) => &mut e.data_source,
        Feature::FoldedFoliation(e) => &mut e.data_source,
        Feature::FoldedFoldFrame(e) => &mut e.data_source,
    })
}

/// The name of a feature.
fn feature_name(feature: &Feature) -> &str {
    match feature {
        Feature::Foliation(e) => &e.name,
        Feature::Fault(e) => &e.name,
        Feature::DomainFault(e) => &e.name,
        Feature::FoldFrame(e) => &e.name,
        Feature::FoldedFoliation(e) => &e.name,
        Feature::FoldedFoldFrame(e) => &e.name,
    }
}

/// The `cut_by` key of a feature, if the kind of the feature has it.
fn cut_by_mut(feature: &mut Feature) -> Option<&mut Option<Vec<CutEntry>>> {
    match feature {
        Feature::Foliation(e) => Some(&mut e.cut_by),
        Feature::Fault(e) => Some(&mut e.cut_by),
        Feature::DomainFault(e) => Some(&mut e.cut_by),
        Feature::FoldFrame(e) => Some(&mut e.cut_by),
        Feature::FoldedFoliation(e) => Some(&mut e.cut_by),
        Feature::FoldedFoldFrame(e) => Some(&mut e.cut_by),
    }
}

/// The `cut_by` entries of a feature.
fn cuts_of(feature: &Feature) -> &[CutEntry] {
    let list = match feature {
        Feature::Foliation(e) => &e.cut_by,
        Feature::Fault(e) => &e.cut_by,
        Feature::DomainFault(e) => &e.cut_by,
        Feature::FoldFrame(e) => &e.cut_by,
        Feature::FoldedFoliation(e) => &e.cut_by,
        Feature::FoldedFoldFrame(e) => &e.cut_by,
    };
    list.as_deref().unwrap_or_default()
}

/// The names of the domain faults of the features.
fn domain_fault_names(features: &[Feature]) -> BTreeSet<String> {
    features
        .iter()
        .filter(|f| matches!(f, Feature::DomainFault(_)))
        .map(|f| feature_name(f).to_string())
        .collect()
}

/// The `cut_by` entries of a feature whose source is a domain fault (the domain crops).
fn domain_crops_of(feature: &Feature, domains: &BTreeSet<String>) -> Vec<CutEntry> {
    cuts_of(feature)
        .iter()
        .filter(|c| domains.contains(&c.feature))
        .cloned()
        .collect()
}

/// The text of domain crops for a note.
fn crop_text(crops: &[CutEntry]) -> String {
    let items: Vec<String> = crops
        .iter()
        .map(|c| format!("{} keep {:?}", c.feature, c.keep))
        .collect();
    items.join(", ")
}

/// The `feature` key and the `settings` key of the group block of a group feature.
/// A foliation gives the settings. A folded foliation gives its name.
/// A group function with domain crops is a declared feature: the block names it.
fn block_keys(
    model: &ModelSection,
    name: &str,
    domains: &BTreeSet<String>,
) -> (Option<String>, Option<crate::recipe::ScalarSettings>) {
    for feature in model.features.iter().flatten() {
        match feature {
            Feature::Foliation(e) if e.name == name => {
                return if domain_crops_of(feature, domains).is_empty() {
                    (None, e.settings.clone())
                } else {
                    (Some(name.to_string()), None)
                };
            }
            Feature::FoldedFoliation(e) if e.name == name => {
                return (Some(name.to_string()), None);
            }
            _ => {}
        }
    }
    (None, None)
}

/// Rule R1: the groups of the column, the oldest first.
///
/// The column rule of version 2: split the elements at the unconformity elements, reverse
/// the parts, drop the empty parts and number them `Group_0` (top) and up.
fn column_groups(
    column: &ColumnEntry,
    features: &[Feature],
    notes: &mut Vec<String>,
) -> Result<Vec<ColumnGroup>, String> {
    let mut parts: Vec<Vec<UnitEntry>> = vec![Vec::new()];
    for element in &column.elements {
        match element {
            ColumnElement::Unit(unit) => {
                if let Some(last) = parts.last_mut() {
                    last.push(unit.clone());
                }
            }
            ColumnElement::Unconformity(_) => parts.push(Vec::new()),
        }
    }
    parts.retain(|p| !p.is_empty());
    let count = parts.len();
    let mut groups = Vec::with_capacity(count);
    for (k, units) in parts.into_iter().enumerate() {
        let default = format!("Group_{}", count - 1 - k);
        let feature = column
            .group_mapping
            .get(&default)
            .cloned()
            .unwrap_or(default);
        let is_group_feature = features.iter().any(|f| {
            matches!(f, Feature::Foliation(_) | Feature::FoldedFoliation(_))
                && feature_name(f) == feature
        });
        if !is_group_feature {
            // Version 2 gives no unit to a group with no built foliation.
            let names: Vec<&str> = units.iter().map(|u| u.name.as_str()).collect();
            notes.push(format!(
                "the feature {feature} of a group of the column is not a foliation: the group has no unit and its units are dropped: {}",
                names.join(", ")
            ));
            continue;
        }
        groups.push(ColumnGroup { feature, units });
    }
    Ok(groups)
}

/// Rule R3: sort the groups by age, the oldest first.
///
/// A group feature that a group feature F cuts with `keep: below` is older than F. With
/// `keep: above` it is younger. Groups with no order between them keep the column order.
fn age_order(groups: Vec<ColumnGroup>, features: &[Feature]) -> Result<Vec<ColumnGroup>, String> {
    let count = groups.len();
    let index_of = |name: &str| groups.iter().position(|g| g.feature == name);
    // `older[i]` is the list of groups that are younger than group `i`.
    let mut younger: Vec<Vec<usize>> = vec![Vec::new(); count];
    let mut blockers = vec![0_usize; count];
    for (i, group) in groups.iter().enumerate() {
        let Some(feature) = features.iter().find(|f| feature_name(f) == group.feature) else {
            continue;
        };
        for cut in cuts_of(feature) {
            let Some(j) = index_of(&cut.feature) else {
                continue;
            };
            if i == j {
                continue;
            }
            let (old, young) = match cut.keep {
                Keep::Below => (i, j),
                Keep::Above => (j, i),
            };
            younger[old].push(young);
            blockers[young] += 1;
        }
    }
    let mut done = vec![false; count];
    let mut order = Vec::with_capacity(count);
    while order.len() < count {
        let next = (0..count)
            .find(|&i| !done[i] && blockers[i] == 0)
            .ok_or("the cut_by lists of the group features have a cycle")?;
        done[next] = true;
        order.push(next);
        for &y in &younger[next] {
            blockers[y] = blockers[y].saturating_sub(1);
        }
    }
    let mut slots: Vec<Option<ColumnGroup>> = groups.into_iter().map(Some).collect();
    Ok(order.into_iter().filter_map(|i| slots[i].take()).collect())
}

/// Rules R4 and R5: find the contact below each group, the base value and the units.
///
/// A group with no contact to the group below, or with no unit left, becomes a free
/// feature. The second value is the basement unit, if the column has one.
fn keep_groups(
    ordered: Vec<ColumnGroup>,
    entries: &[UnconformityEntry],
    features: &[Feature],
    domains: &BTreeSet<String>,
    notes: &mut Vec<String>,
) -> (Vec<KeptGroup>, Option<UnitEntry>) {
    let mut kept: Vec<KeptGroup> = Vec::new();
    let mut basement = None;
    for group in ordered {
        let entry_of = |name: &str, kind: UnconformityType| {
            entries.iter().find(|e| e.feature == name && e.kind == kind)
        };
        let mut erode_value = None;
        let contact = match kept.last() {
            None => {
                // The lowest group: an erosional entry gives an erode below its units.
                let entry = entry_of(&group.feature, UnconformityType::Erosional);
                entry.map(|entry| {
                    erode_value = Some(entry.value);
                    notes.push(format!(
                        "the list entry of {} gives an erode event below its units",
                        group.feature
                    ));
                    ContactType::Erode
                })
            }
            Some(below) => {
                if let Some(entry) = entry_of(&group.feature, UnconformityType::Erosional) {
                    erode_value = Some(entry.value);
                    Some(ContactType::Erode)
                } else if entry_of(&below.feature, UnconformityType::Onlap).is_some() {
                    Some(ContactType::Onlap)
                } else if opposite_crops(features, domains, &group.feature, &below.feature) {
                    // Two groups that one domain fault crops on opposite sides stay two
                    // groups. The history has no unconformity event between them.
                    notes.push(format!(
                        "group {} has no unconformity to the group below: it stays a group because both groups have domain crops of one domain fault with opposite keep",
                        group.feature
                    ));
                    None
                } else {
                    let names: Vec<&str> = group.units.iter().map(|u| u.name.as_str()).collect();
                    notes.push(format!(
                        "group {} has no unconformity to the group below: it becomes a free                          feature and its units are dropped: {}",
                        group.feature,
                        names.join(", ")
                    ));
                    for unit in &group.units {
                        notes.push(format!(
                            "dropped unit {}: its group {} is a free feature",
                            unit.name, group.feature
                        ));
                    }
                    continue;
                }
            }
        };
        let lowest = kept.is_empty();
        let mut units = group.units;
        // The lowest unit of the lowest group is the basement if it has no lower limit.
        if lowest && units.first().and_then(|u| u.min_value) == Some(f64::NEG_INFINITY) {
            let unit = units.remove(0);
            notes.push(format!(
                "unit {} has no lower limit: it becomes the basement",
                unit.name
            ));
            basement = Some(unit);
        }
        let base = erode_value.or_else(|| {
            units
                .first()
                .and_then(|u| u.min_value)
                .filter(|m| m.is_finite())
        });
        if let Some(base) = base {
            let (below, rest): (Vec<_>, Vec<_>) = units
                .into_iter()
                .partition(|u| u.max_value.is_some_and(|m| m <= base));
            units = rest;
            let mut youngest = None;
            for unit in below {
                notes.push(format!(
                    "dropped unit {}: it lies below the base value {base} of group {}",
                    unit.name, group.feature
                ));
                youngest = Some(unit);
            }
            // In the lowest group the youngest dropped unit is the basement.
            if lowest && basement.is_none() {
                basement = youngest;
            }
        }
        if units.is_empty() {
            notes.push(format!(
                "group {} has no unit left: it becomes a free feature",
                group.feature
            ));
            continue;
        }
        kept.push(KeptGroup {
            feature: group.feature,
            contact,
            base,
            onlap_above: false,
            units,
        });
    }
    // The highest group: an onlap entry gives an onlap above its units.
    if let Some(top) = kept.last_mut()
        && entries
            .iter()
            .any(|e| e.feature == top.feature && e.kind == UnconformityType::Onlap)
    {
        top.onlap_above = true;
        notes.push(format!(
            "the list entry of {} gives an onlap event above its units",
            top.feature
        ));
    }
    (kept, basement)
}

/// True if the two group functions have domain crops of one domain fault with opposite `keep`.
fn opposite_crops(
    features: &[Feature],
    domains: &BTreeSet<String>,
    first: &str,
    second: &str,
) -> bool {
    let crops = |name: &str| {
        features
            .iter()
            .find(|f| feature_name(f) == name)
            .map(|f| domain_crops_of(f, domains))
            .unwrap_or_default()
    };
    let (a, b) = (crops(first), crops(second));
    a.iter()
        .any(|x| b.iter().any(|y| x.feature == y.feature && x.keep != y.keep))
}

/// Rule R5: `max_value - max(min_value, base_value)` if the result is finite.
fn thickness(unit: &UnitEntry, base: Option<f64>) -> Option<f64> {
    let max = unit.max_value?;
    let low = match (unit.min_value, base) {
        (Some(m), Some(b)) => m.max(b),
        (Some(m), None) => m,
        (None, Some(b)) => b,
        (None, None) => return None,
    };
    let value = max - low;
    value.is_finite().then_some(value)
}

/// Rule R5: a unit name that two units have gets the suffix `_<id>`.
fn rename_duplicates(history: &mut [HistoryEvent], notes: &mut Vec<String>) {
    let names: Vec<String> = history
        .iter()
        .filter_map(|e| match e {
            HistoryEvent::Unit(u) => Some(u.name.clone()),
            HistoryEvent::Basement(b) => b.name.clone(),
            _ => None,
        })
        .collect();
    let mut number = 0;
    for event in history.iter_mut() {
        if let HistoryEvent::Basement(basement) = event
            && let Some(name) = &basement.name
            && names.iter().filter(|n| *n == name).count() > 1
        {
            let suffix = basement
                .id
                .map_or_else(|| "basement".to_string(), |id| id.to_string());
            let new_name = format!("{name}_{suffix}");
            notes.push(format!("renamed unit {name} to {new_name}"));
            basement.name = Some(new_name);
        } else if let HistoryEvent::Unit(unit) = event {
            number += 1;
            if names.iter().filter(|n| **n == unit.name).count() > 1 {
                let suffix = unit
                    .id
                    .map_or_else(|| number.to_string(), |id| id.to_string());
                let new_name = format!("{}_{suffix}", unit.name);
                notes.push(format!("renamed unit {} to {new_name}", unit.name));
                unit.name = new_name;
            }
        }
    }
}

/// Write the recipe to `recipe_path`, as JSON for a `.json` file and as YAML for other files.
/// Write each table as a CSV file in the same folder. The cells are written as they are.
pub fn write(converted: &Converted, recipe_path: &Path) -> Result<(), ConvertError> {
    let text = if is_json(recipe_path) {
        serde_json::to_string_pretty(&converted.recipe)
            .map_err(|e| ConvertError::write(recipe_path, e))?
    } else {
        serde_yaml_ng::to_string(&converted.recipe)
            .map_err(|e| ConvertError::write(recipe_path, e))?
    };
    std::fs::write(recipe_path, text).map_err(|e| ConvertError::write(recipe_path, e))?;
    let folder = recipe_path.parent().unwrap_or(Path::new("."));
    for (name, rows) in &converted.tables {
        let path = folder.join(name);
        let mut writer = csv::WriterBuilder::new()
            .flexible(true)
            .from_path(&path)
            .map_err(|e| ConvertError::write(&path, e))?;
        for row in rows {
            writer
                .write_record(row)
                .map_err(|e| ConvertError::write(&path, e))?;
        }
        writer.flush().map_err(|e| ConvertError::write(&path, e))?;
    }
    Ok(())
}

/// True if the path has the extension `json`.
fn is_json(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "json")
}

/// A factory that makes no method. The check builds nothing, so it needs none.
struct NoSolve;

impl MethodFactory for NoSolve {
    fn create(
        &self,
        method: &str,
        _support: &SupportSpec,
    ) -> Result<Box<dyn Interpolator>, CoreError> {
        Err(CoreError::UnsupportedSetting {
            setting: "method".to_string(),
            method: method.to_string(),
        })
    }
}

/// The relations of one feature, as text. The check compares them.
#[derive(Default)]
struct Relations {
    /// True for a fault or a domain fault.
    fault: bool,
    /// The `faults` list, in order.
    faults: Vec<String>,
    /// The `cut_by` entries of other features.
    cuts: BTreeSet<String>,
    /// The own restrictions: the list entries and the self cuts.
    own: BTreeSet<String>,
}

/// The text of a number of a recipe value.
fn number_text(value: Option<&serde_yaml_ng::Value>) -> String {
    value
        .and_then(serde_yaml_ng::Value::as_f64)
        .map_or_else(|| "?".to_string(), |v| v.to_string())
}

/// The text of a string key of a recipe value.
fn key_text<'a>(value: &'a serde_yaml_ng::Value, key: &str) -> &'a str {
    value
        .get(key)
        .and_then(serde_yaml_ng::Value::as_str)
        .unwrap_or("?")
}

/// The relations of each feature of a recipe value (version 2 or the derived recipe).
fn relations_of(model: &serde_yaml_ng::Value) -> BTreeMap<String, Relations> {
    let mut result: BTreeMap<String, Relations> = BTreeMap::new();
    let mut moves: Vec<(String, String)> = Vec::new();
    let list = |value: Option<&serde_yaml_ng::Value>| -> Vec<serde_yaml_ng::Value> {
        value
            .and_then(serde_yaml_ng::Value::as_sequence)
            .cloned()
            .unwrap_or_default()
    };
    for feature in list(model.get("features")) {
        let name = key_text(&feature, "name").to_string();
        let entry = result.entry(name.clone()).or_default();
        entry.fault = matches!(key_text(&feature, "kind"), "fault" | "domain_fault");
        for fault in list(feature.get("faults")) {
            entry.faults.push(fault.as_str().unwrap_or("?").to_string());
        }
        for cut in list(feature.get("cut_by")) {
            let keep = key_text(&cut, "keep");
            let value = number_text(cut.get("value"));
            if key_text(&cut, "feature") == name {
                entry.own.insert(format!("{keep} at {value}"));
            } else if !entry.fault && keep == "below" {
                moves.push((
                    key_text(&cut, "feature").to_string(),
                    format!("above at {value}"),
                ));
            } else {
                entry
                    .cuts
                    .insert(format!("{} {keep} at {value}", key_text(&cut, "feature")));
            }
        }
    }
    for item in list(model.get("unconformities")) {
        let keep = match key_text(&item, "type") {
            "erosional" => "above",
            "onlap" => "below",
            other => other,
        };
        let value = number_text(item.get("value"));
        result
            .entry(key_text(&item, "feature").to_string())
            .or_default()
            .own
            .insert(format!("{keep} at {value}"));
    }
    // A foliation that a feature cuts from above is the way of the derived recipe to give
    // the own restriction of the cutter. Version 2 gives it in the list of unconformities.
    for (cutter, text) in moves {
        result.entry(cutter).or_default().own.insert(text);
    }
    result
}

/// The text of a set or list, for a message.
fn join_text<'a>(items: impl IntoIterator<Item = &'a String>) -> String {
    let items: Vec<&str> = items.into_iter().map(String::as_str).collect();
    format!("[{}]", items.join(", "))
}

/// Rule R9: check the converted recipe against the version 2 text.
///
/// The function loads the recipe at `v3_path` and compares the `faults`, the `cut_by`
/// entries, the own restrictions and the order of the `faults` of each feature of the
/// derived recipe with the version 2 text. Each difference is one text that names the
/// feature. An empty list means no difference.
pub fn check(v2_text: &str, json: bool, v3_path: &Path) -> Result<Vec<String>, ConvertError> {
    let root: serde_yaml_ng::Value = if json {
        serde_json::from_str(v2_text).map_err(|e| e.to_string())?
    } else {
        serde_yaml_ng::from_str(v2_text).map_err(|e| e.to_string())?
    };
    let v2_model = root
        .get("model")
        .ok_or_else(|| "the key model is missing".to_string())?;
    let options = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    let model = Model::from_recipe_file(v3_path, Arc::new(NoSolve), options).map_err(|source| {
        ConvertError::Load {
            path: v3_path.to_path_buf(),
            source,
        }
    })?;
    let v3_model = serde_yaml_ng::to_value(&model.recipe().model).map_err(|e| e.to_string())?;
    let old = relations_of(v2_model);
    let new = relations_of(&v3_model);
    let empty = Relations::default();
    let mut differences = Vec::new();
    for (name, now) in &new {
        let was = old.get(name).unwrap_or(&empty);
        let faults_was: BTreeSet<&String> = was.faults.iter().collect();
        let faults_now: BTreeSet<&String> = now.faults.iter().collect();
        if faults_was != faults_now {
            differences.push(format!(
                "feature {name}: the faults changed from {} to {}",
                join_text(&was.faults),
                join_text(&now.faults)
            ));
        } else if was.faults != now.faults {
            differences.push(format!(
                "feature {name}: the order of the faults changed from {} to {}",
                join_text(&was.faults),
                join_text(&now.faults)
            ));
        }
        if was.cuts != now.cuts {
            differences.push(format!(
                "feature {name}: the cut_by entries changed from {} to {}",
                join_text(&was.cuts),
                join_text(&now.cuts)
            ));
        }
        if was.own != now.own {
            differences.push(format!(
                "feature {name}: the own restrictions changed from {} to {}",
                join_text(&was.own),
                join_text(&now.own)
            ));
        }
    }
    // A feature of the version 2 text that the converted recipe does not hold.
    for name in old.keys().filter(|name| !new.contains_key(*name)) {
        differences.push(format!(
            "feature {name}: the feature is in the version 2 recipe and not in the converted recipe"
        ));
    }
    Ok(differences)
}

/// The path of the fields file of a recipe: `<stem>.fields.npz` next to the recipe.
fn fields_path(recipe: &Path) -> PathBuf {
    let stem = recipe.file_stem().unwrap_or_default().to_string_lossy();
    recipe.with_file_name(format!("{stem}.fields.npz"))
}

/// Convert a version 2 recipe file to a version 3 recipe file.
///
/// If `<stem>.fields.npz` is next to `input`, the function copies the solved fields to the
/// fields file of `output`. Returns the notes of the conversion and the differences that
/// the check of the result finds.
pub fn convert_file(
    input: &Path,
    output: &Path,
) -> Result<(Vec<String>, Vec<String>), ConvertError> {
    convert_file_with(input, output, None)
}

/// Do [`convert_file`] and set the key `frame_model` of the result. With `Scalar`, the engine
/// also uses the solved fields of the faults and the fold frames of a version 2 recipe.
pub fn convert_file_with(
    input: &Path,
    output: &Path,
    frame_model: Option<FrameModel>,
) -> Result<(Vec<String>, Vec<String>), ConvertError> {
    let v2_text = std::fs::read_to_string(input).map_err(|e| ConvertError::read(input, e))?;
    let (in_json, out_json) = (is_json(input), is_json(output));
    let mut converted = convert(&v2_text, in_json, input.parent())?;
    converted.recipe.model.frame_model = frame_model;
    write(&converted, output)?;
    let differences = check(&v2_text, in_json, output)?;
    let in_fields = fields_path(input);
    if in_fields.exists() {
        let v3_text = std::fs::read_to_string(output).map_err(|e| ConvertError::read(output, e))?;
        let old_digest = recipe_digest(&v2_text, in_json).map_err(ConvertError::Fields)?;
        let new_digest = recipe_digest(&v3_text, out_json).map_err(ConvertError::Fields)?;
        let fields = load_solved_fields(&in_fields, &old_digest).map_err(ConvertError::Fields)?;
        write_solved_fields(
            &fields_path(output),
            &new_digest,
            &fields.fields,
            &fields.folds,
        )
        .map_err(ConvertError::Fields)?;
    }
    Ok((converted.notes, differences))
}
