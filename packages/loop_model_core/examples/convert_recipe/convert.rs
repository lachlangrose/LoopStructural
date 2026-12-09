//! Convert a version 2 recipe to a version 3 recipe.
//!
//! The module has no state. The tests include this file with `#[path]`.
#![allow(dead_code)]

use loop_model_core::ContactType;
use loop_model_core::HistoryRecipe;
use loop_model_core::history::{
    BasementEvent, GroupBlock, HistoryEvent, HistorySection, UnconformityEvent, UnitEvent,
};
use loop_model_core::recipe::{
    ColumnElement, ColumnEntry, CutEntry, Feature, Keep, ModelSection, UnconformityEntry,
    UnconformityType, UnitEntry,
};
use std::collections::BTreeSet;
use std::path::Path;

/// The schema name of a recipe file.
const SCHEMA_NAME: &str = "LoopStructural.GeologicalModelRecipe";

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
    /// The units of the group, the oldest first.
    units: Vec<UnitEntry>,
}

/// Convert the text of a version 2 recipe.
///
/// `json` is true for JSON text and false for YAML text. `folder` is the folder
/// that holds the data files of the source, if known.
pub fn convert(v2_text: &str, json: bool, folder: Option<&Path>) -> Result<Converted, String> {
    let _ = folder;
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
    let model: ModelSection =
        serde_yaml_ng::from_value(model_value).map_err(|e| format!("model: {e}"))?;

    let mut notes = Vec::new();
    let mut features = model.features.clone().unwrap_or_default();
    let entries = model.unconformities.clone().unwrap_or_default();
    let column_groups = column_groups(&model.stratigraphic_column, &features)?;
    let ordered = age_order(column_groups, &features)?;
    let (kept, basement) = keep_groups(ordered, &entries, &mut notes);

    // Rule R2: the declared features. A group that stays a group of a foliation has no
    // declared feature. Its group block holds the settings.
    let kept_names: BTreeSet<&str> = kept.iter().map(|g| g.feature.as_str()).collect();
    features
        .retain(|f| !(matches!(f, Feature::Foliation(_)) && kept_names.contains(feature_name(f))));
    for feature in &mut features {
        let name = feature_name(feature).to_string();
        if kept_names.contains(name.as_str()) {
            continue;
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
    for group in &kept {
        if let Some(kind) = group.contact {
            history.push(HistoryEvent::Unconformity(UnconformityEvent {
                name: format!("{}_unconformity", group.feature),
                kind,
                truncates: None,
            }));
        }
        let (block_feature, block_settings) = block_keys(&model, &group.feature);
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
    }
    rename_duplicates(&mut history, &mut notes);

    let recipe = HistoryRecipe {
        schema: SCHEMA_NAME.to_string(),
        version: 3,
        model: HistorySection {
            bounding_box: model.bounding_box,
            data_source: model.data_source,
            position_tolerance: model.position_tolerance,
            history,
            features: (!features.is_empty()).then_some(features),
        },
    };
    Ok(Converted {
        recipe,
        tables: Vec::new(),
        notes,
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

/// The `feature` key and the `settings` key of the group block of a group feature.
/// A foliation gives the settings. A folded foliation gives its name.
fn block_keys(
    model: &ModelSection,
    name: &str,
) -> (
    Option<String>,
    Option<loop_model_core::recipe::ScalarSettings>,
) {
    for feature in model.features.iter().flatten() {
        match feature {
            Feature::Foliation(e) if e.name == name => return (None, e.settings.clone()),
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
fn column_groups(column: &ColumnEntry, features: &[Feature]) -> Result<Vec<ColumnGroup>, String> {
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
            return Err(format!(
                "the feature {feature} of a group of the column is not a foliation"
            ));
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
            None => None,
            Some(below) => {
                if let Some(entry) = entry_of(&group.feature, UnconformityType::Erosional) {
                    erode_value = Some(entry.value);
                    Some(ContactType::Erode)
                } else if entry_of(&below.feature, UnconformityType::Onlap).is_some() {
                    Some(ContactType::Onlap)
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
            units,
        });
    }
    (kept, basement)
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
            _ => None,
        })
        .collect();
    let mut number = 0;
    for event in history.iter_mut() {
        if let HistoryEvent::Unit(unit) = event {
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
pub fn write(converted: &Converted, recipe_path: &Path) -> Result<(), String> {
    let text = if is_json(recipe_path) {
        serde_json::to_string_pretty(&converted.recipe).map_err(|e| e.to_string())?
    } else {
        serde_yaml_ng::to_string(&converted.recipe).map_err(|e| e.to_string())?
    };
    std::fs::write(recipe_path, text)
        .map_err(|e| format!("cannot write {}: {e}", recipe_path.display()))?;
    let folder = recipe_path.parent().unwrap_or(Path::new("."));
    for (name, rows) in &converted.tables {
        let path = folder.join(name);
        let mut writer = csv::WriterBuilder::new()
            .flexible(true)
            .from_path(&path)
            .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
        for row in rows {
            writer
                .write_record(row)
                .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
        }
        writer
            .flush()
            .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    }
    Ok(())
}

/// True if the path has the extension `json`.
fn is_json(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "json")
}
