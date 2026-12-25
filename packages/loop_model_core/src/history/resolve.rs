//! The derived view of a history: groups, units and levels.

mod events;
mod folds;
mod groups;
mod relations;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::data::{DataTarget, RawColumn, RawTable};
use crate::error::ModelError;
pub use crate::model::DomainSide;
use crate::recipe::{
    Colour, CutEntry, DataSource, FaultEntry, Feature, FoldBlock, FoldSettings,
    FoldedFoliationSettings, FoliationEntry, InterpolatorType, Keep, ModelSection, Recipe,
    UnconformityEntry, UnconformityType,
};

use super::{
    ContactType, GroupBlock, GroupMode, HistoryEvent, HistoryRecipe, ObservationFilter,
    UnconformityEvent, UnitDataKind, UnitEvent,
};
use crate::observations::{MethodClass, RowColumns, RowRules, kind_name, parse_kind};
use events::{acts_on_path, check_events, domain_paths, split_fault};
use folds::apply_fold_events;
use groups::{Planned, count_observations, derive_group, method_of, plan_groups, split_groups};
use relations::{derive_relations, group_spans, set_relations};

/// The version of the recipe that `resolve_history` makes.
const RESOLVED_VERSION: u32 = 2;
/// The name of the basement when the history gives none.
const BASEMENT_NAME: &str = "basement";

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
    /// The domain path of each domain fault event, by the name of its domain fault.
    pub domains: BTreeMap<String, Vec<DomainSide>>,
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
    /// The domain path of the units. It is empty for a group in no list of a domain fault event.
    pub path: Vec<DomainSide>,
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
#[derive(Debug, Clone)]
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
#[derive(Debug, Clone)]
pub(crate) enum CutPlace {
    /// An index in the `cut_by` list.
    CutBy(usize),
    /// An index in the unconformity list.
    Unconformity(usize),
}

/// Make the error of a history event.
fn history_error(index: usize, reason: String) -> ModelError {
    ModelError::Recipe {
        path: format!("model.history[{index}]"),
        reason,
    }
}

/// The text that names an event, for an error.
fn event_label(event: &HistoryEvent) -> String {
    match event {
        HistoryEvent::Basement(_) => "basement".to_string(),
        HistoryEvent::Unit(u) => format!("unit '{}'", u.name),
        HistoryEvent::Unconformity(u) => format!("unconformity '{}'", u.name),
        HistoryEvent::Fault(f) => format!("fault '{}'", f.feature),
        HistoryEvent::DomainFault(f) => format!("domain fault event '{}'", f.feature),
        HistoryEvent::Fold(f) => format!("fold '{}'", f.name),
        HistoryEvent::Intrusion(i) => format!("intrusion '{}'", i.name),
    }
}

/// The id that an event writes, if it writes one.
fn explicit_id(event: &HistoryEvent) -> Option<i64> {
    match event {
        HistoryEvent::Basement(b) => b.id,
        HistoryEvent::Unit(u) => u.id,
        _ => None,
    }
}

/// The next free id after `top`.
fn next_id(top: &mut i64, index: usize) -> Result<i64, ModelError> {
    *top = top
        .checked_add(1)
        .ok_or_else(|| history_error(index, "the next unit id is too large".into()))?;
    Ok(*top)
}

/// The id of each event, and the id of a basement that has no event.
///
/// An event with no `id` gets the largest id of the history plus 1, in the order of the
/// history. A basement with no event gets `kept`, if it is given. Otherwise it gets the
/// smallest id that no event has. A kept id that an event has is an error.
fn assign_ids(history: &[HistoryEvent], kept: Option<i64>) -> Result<(Vec<i64>, i64), ModelError> {
    let mut ids = vec![0; history.len()];
    let mut seen: BTreeMap<i64, usize> = BTreeMap::new();
    for (i, event) in history.iter().enumerate() {
        let Some(id) = explicit_id(event) else {
            continue;
        };
        if let Some(&first) = seen.get(&id) {
            let reason = format!(
                "the {} has the id {id}, and the {} has the same id",
                event_label(event),
                event_label(&history[first])
            );
            return Err(history_error(i, reason));
        }
        seen.insert(id, i);
        ids[i] = id;
    }
    let mut top = seen.keys().next_back().copied().unwrap_or(-1);
    let absent = if matches!(history.first(), Some(HistoryEvent::Basement(_))) {
        0
    } else {
        let free = match kept {
            Some(id) => {
                if let Some(&first) = seen.get(&id) {
                    let reason = format!(
                        "the {} has the id {id}, and the basement that has no event has the same id",
                        event_label(&history[first])
                    );
                    return Err(history_error(first, reason));
                }
                id
            }
            // The smallest id that no event has.
            None => (0..).find(|id| !seen.contains_key(id)).unwrap_or(0),
        };
        top = top.max(free);
        free
    };
    for (i, event) in history.iter().enumerate() {
        let is_unit = matches!(event, HistoryEvent::Basement(_) | HistoryEvent::Unit(_));
        if is_unit && explicit_id(event).is_none() {
            ids[i] = next_id(&mut top, i)?;
        }
    }
    Ok((ids, absent))
}

/// Write the id of each unit and basement event into the source.
///
/// The ids come from the derived `history`. A later edit then keeps the id of each unit.
pub(crate) fn write_ids(source: &mut HistoryRecipe, history: &History) {
    let units: BTreeMap<&str, i64> = history
        .groups
        .iter()
        .flat_map(|g| g.units.iter())
        .chain(history.basement.iter())
        .map(|u| (u.name.as_str(), u.id))
        .collect();
    for event in &mut source.model.history {
        match event {
            HistoryEvent::Unit(u) => {
                if let Some(&id) = units.get(u.name.as_str()) {
                    u.id = Some(id);
                }
            }
            HistoryEvent::Basement(b) => {
                let name = b.name.as_deref().unwrap_or(BASEMENT_NAME);
                if let Some(&id) = units.get(name) {
                    b.id = Some(id);
                }
            }
            _ => {}
        }
    }
}

/// The name of an event, or `None` for a basement.
fn event_name_of(event: &HistoryEvent) -> Option<&str> {
    match event {
        HistoryEvent::Basement(_) => None,
        HistoryEvent::Unit(u) => Some(&u.name),
        HistoryEvent::Unconformity(u) => Some(&u.name),
        HistoryEvent::Fault(f) => Some(&f.feature),
        HistoryEvent::DomainFault(f) => Some(&f.feature),
        HistoryEvent::Fold(f) => Some(&f.name),
        HistoryEvent::Intrusion(i) => Some(&i.name),
    }
}

/// True if the declared feature has a `cut_by` entry that is not a crop of a declared domain
/// fault. The history derives all other entries.
fn has_other_cut(feature: &Feature, declared: &[Feature]) -> bool {
    feature.cuts_and_regions().0.iter().any(|c| {
        !declared
            .iter()
            .any(|d| matches!(d, Feature::DomainFault(_)) && d.name() == c.feature)
    })
}

/// The explicit crops of a declared feature by a declared domain fault: the domain fault and
/// the side that the crop keeps.
fn domain_crops<'a>(declared: &'a [Feature], function: Option<&str>) -> Vec<(&'a str, Keep)> {
    let Some(feature) = function.and_then(|n| declared.iter().find(|f| f.name() == n)) else {
        return Vec::new();
    };
    feature
        .cuts_and_regions()
        .0
        .iter()
        .filter_map(|c| {
            declared
                .iter()
                .find(|d| matches!(d, Feature::DomainFault(_)) && d.name() == c.feature)
                .map(|d| (d.name(), c.keep))
        })
        .collect()
}

/// The name of the fold event at `index`.
fn event_name(history: &[HistoryEvent], index: usize) -> &str {
    match history.get(index) {
        Some(HistoryEvent::Fold(f)) => &f.name,
        _ => "",
    }
}

/// Resolve a history into a recipe and a derived history.
///
/// The function does steps 1 to 9 of the resolve. The recipe has the relations that the
/// history gives, and `slots` holds the cut entries with a NaN value.
// A later task calls it.
#[allow(dead_code)]
pub(crate) fn resolve_history(
    source: &HistoryRecipe,
    tables: &BTreeMap<DataTarget, Arc<RawTable>>,
) -> Result<Resolved, ModelError> {
    resolve_history_keeping(source, tables, None)
}

/// Resolve a history, and keep the id of a basement that has no event.
///
/// `kept` is the id that the basement had in the last resolve. `None` gives the basement the
/// smallest id that no event has.
pub(crate) fn resolve_history_keeping(
    source: &HistoryRecipe,
    tables: &BTreeMap<DataTarget, Arc<RawTable>>,
    kept: Option<i64>,
) -> Result<Resolved, ModelError> {
    let events = check_events(source, kept)?;
    let declared = source.model.features.as_deref().unwrap_or(&[]);
    let paths = domain_paths(&source.model.history);
    let raw = split_groups(&source.model.history, declared, &paths)?;
    let planned = plan_groups(&source.model.history, declared, raw)?;
    let basement_name = events.basement.as_ref().map(|b| b.name.as_str());
    let counts = count_observations(tables, &planned, basement_name);
    let groups: Vec<HistoryGroup> = planned
        .iter()
        .enumerate()
        .map(|(index, group)| {
            let extra = if index == 0 { basement_name } else { None };
            derive_group(
                group,
                &events.ids,
                &counts[index],
                extra,
                method_of(group, declared),
            )
        })
        .collect();
    let spans = group_spans(&planned);
    let relations = derive_relations(source, &groups, &spans)?;
    let mut features = declared.to_vec();
    features.extend(planned.into_iter().filter_map(|g| g.new_feature));
    let mut lists = relations.lists;
    for feature in &mut features {
        if let Some((faults, cuts)) = lists.remove(feature.name()) {
            set_relations(feature, faults, cuts);
        }
    }
    apply_fold_events(
        &source.model.history,
        &groups,
        &spans,
        &paths,
        &mut features,
    )?;
    let domains: BTreeMap<String, Vec<DomainSide>> = source
        .model
        .history
        .iter()
        .enumerate()
        .filter_map(|(i, e)| match e {
            HistoryEvent::DomainFault(f) => Some((f.feature.clone(), paths[i].clone())),
            _ => None,
        })
        .collect();
    let recipe = Recipe {
        model: ModelSection {
            bounding_box: source.model.bounding_box.clone(),
            data_source: source.model.data_source.clone(),
            features: if features.is_empty() {
                None
            } else {
                Some(features)
            },
            frame_model: source.model.frame_model,
            position_tolerance: source.model.position_tolerance,
            unconformities: if relations.unconformities.is_empty() {
                None
            } else {
                Some(relations.unconformities)
            },
        },
        schema: source.schema.clone(),
        version: RESOLVED_VERSION,
    };
    recipe.check_frame_settings()?;
    recipe.build_order()?;
    Ok(Resolved {
        recipe,
        history: History {
            groups,
            basement: events.basement,
            levels: relations.levels,
            positions: events.positions,
            domains,
        },
        slots: relations.slots,
    })
}

#[cfg(test)]
mod tests;
