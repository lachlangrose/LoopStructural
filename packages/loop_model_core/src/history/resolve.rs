//! The derived view of a history: groups, units and levels.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::data::{DataTarget, RawColumn, RawTable};
use crate::error::ModelError;
use crate::recipe::{
    Colour, CutEntry, DataSource, FaultEntry, Feature, FoldBlock, FoldSettings,
    FoldedFoliationSettings, FoliationEntry, InterpolatorType, IntrusionShape, Keep, ModelSection,
    Recipe, UnconformityEntry, UnconformityType,
};

use super::{
    ContactType, GroupBlock, GroupMode, HistoryEvent, HistoryRecipe, IntrusionEvent,
    ObservationFilter, UnconformityEvent, UnitDataKind, UnitEvent,
};
use crate::observations::{MethodClass, RowColumns, RowRules, kind_name, parse_kind};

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
    /// The groups of the intrusions that have a feature, oldest first.
    pub intrusions: Vec<HistoryIntrusion>,
}

/// The group of an intrusion: one unit that the field of the intrusion gives below 0.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryIntrusion {
    /// The name of the intrusion event. It is also the name of the group.
    pub name: String,
    /// The name of the intrusion feature.
    pub function: String,
    /// The unit id.
    pub id: i64,
    /// The colour of the unit.
    pub colour: Option<Colour>,
    /// The domain path of the intrusion event.
    pub path: Vec<DomainSide>,
    /// The number of groups of units that start before the event. The group of the intrusion
    /// follows them in the group order.
    pub at: usize,
}

/// One step of a domain path: a domain fault and the side of its list.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct DomainSide {
    /// The name of the domain fault.
    pub fault: String,
    /// True for the positive list.
    pub positive: bool,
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
        HistoryEvent::Intrusion(i) if i.feature.is_some() => i.id,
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
        // An intrusion with a feature is a unit. A placeholder is not.
        let is_unit = match event {
            HistoryEvent::Basement(_) | HistoryEvent::Unit(_) => true,
            HistoryEvent::Intrusion(i) => i.feature.is_some(),
            _ => false,
        };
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
            HistoryEvent::Intrusion(n) if n.feature.is_some() => {
                if let Some(i) = history.intrusions.iter().find(|i| i.name == n.name) {
                    n.id = Some(i.id);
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

/// The history indexes that the two lists of a domain fault event cover.
struct DomainLists {
    /// The items of the positive list, as indexes. A group item is its units.
    positive: BTreeSet<usize>,
    /// The items of the negative list, as indexes.
    negative: BTreeSet<usize>,
    /// All events that the event covers, with the events of nested domain fault events.
    covered: BTreeSet<usize>,
}

/// The indexes that a list item names. A unit name names one unit. A group name names the unit
/// that has the group block and the units after it that have no group block and are no other
/// item of the event.
fn item_indexes(
    history: &[HistoryEvent],
    at: usize,
    item: &str,
    items: &BTreeSet<&str>,
) -> Option<Vec<usize>> {
    let older = &history[..at];
    // A group name comes first: a group block with no `name` has the name of its first unit.
    let first = older.iter().position(|e| match e {
        HistoryEvent::Unit(u) => u
            .group
            .as_ref()
            .is_some_and(|b| b.name.as_deref().unwrap_or(&u.name) == item),
        _ => false,
    });
    let Some(first) = first else {
        let i = older
            .iter()
            .position(|e| event_name_of(e).is_some_and(|n| n == item))?;
        return Some(vec![i]);
    };
    let mut found = vec![first];
    for (j, e) in older.iter().enumerate().skip(first + 1) {
        match e {
            HistoryEvent::Unit(u) if u.group.is_none() && !items.contains(u.name.as_str()) => {
                found.push(j);
            }
            _ => break,
        }
    }
    Some(found)
}

/// The side of a list in the text of an error.
fn side_name(positive: bool) -> &'static str {
    if positive { "positive" } else { "negative" }
}

/// Check the lists of the domain fault events (plan D1 items 2 to 4) and give the domain path
/// of each event, by history index (plan D2). Outer domain fault first.
fn domain_paths_checked(history: &[HistoryEvent]) -> Result<Vec<Vec<DomainSide>>, ModelError> {
    let mut paths: Vec<Vec<DomainSide>> = vec![Vec::new(); history.len()];
    let mut lists: BTreeMap<usize, DomainLists> = BTreeMap::new();
    for (d, event) in history.iter().enumerate() {
        let HistoryEvent::DomainFault(df) = event else {
            continue;
        };
        let items: BTreeSet<&str> = df
            .positive
            .iter()
            .chain(&df.negative)
            .map(String::as_str)
            .collect();
        let mut sides: [BTreeSet<usize>; 2] = [BTreeSet::new(), BTreeSet::new()];
        let mut covered: [BTreeSet<usize>; 2] = [BTreeSet::new(), BTreeSet::new()];
        for (side, names) in [&df.positive, &df.negative].into_iter().enumerate() {
            for item in names {
                let Some(found) = item_indexes(history, d, item, &items) else {
                    let reason = format!(
                        "the item '{item}' of the domain fault event '{}' is not an older event",
                        df.feature
                    );
                    return Err(history_error(d, reason));
                };
                for i in found {
                    sides[side].insert(i);
                    covered[side].insert(i);
                    if let Some(inner) = lists.get(&i) {
                        covered[side].extend(&inner.covered);
                    }
                }
            }
        }
        let name_at = |i: usize| event_name_of(&history[i]).unwrap_or("");
        if let Some(&i) = covered[0].intersection(&covered[1]).next() {
            let reason = format!(
                "the event '{}' is older than the domain fault event '{}' but is in both lists",
                name_at(i),
                df.feature
            );
            return Err(history_error(d, reason));
        }
        for (side, set) in covered.iter().enumerate() {
            let (Some(&low), Some(&high)) = (set.first(), set.last()) else {
                continue;
            };
            if (low..=high).any(|i| !set.contains(&i)) {
                let reason = format!(
                    "the list '{}' of the domain fault event '{}' is not consecutive",
                    side_name(side == 0),
                    df.feature
                );
                return Err(history_error(d, reason));
            }
        }
        let [positive, negative] = sides;
        let all = covered[0].union(&covered[1]).copied().collect();
        lists.insert(
            d,
            DomainLists {
                positive,
                negative,
                covered: all,
            },
        );
    }
    // The outer event comes later in the history: set the paths from the last event.
    for (&d, list) in lists.iter().rev() {
        let HistoryEvent::DomainFault(df) = &history[d] else {
            continue;
        };
        let base = paths[d].clone();
        for (set, positive) in [(&list.positive, true), (&list.negative, false)] {
            for &i in set {
                let mut path = base.clone();
                path.push(DomainSide {
                    fault: df.feature.clone(),
                    positive,
                });
                paths[i] = path;
            }
        }
    }
    // An event that is in no list is an error. It is checked for the events on the path of the
    // domain fault event itself. An event that an older domain fault event covers is not
    // checked again.
    for (&d, list) in &lists {
        let HistoryEvent::DomainFault(df) = &history[d] else {
            continue;
        };
        let before: BTreeSet<usize> = lists
            .range(..d)
            .flat_map(|(_, l)| l.covered.iter().copied())
            .collect();
        for (i, event) in history.iter().enumerate().take(d) {
            let basement = matches!(event, HistoryEvent::Basement(_));
            if !basement
                && paths[i] == paths[d]
                && !before.contains(&i)
                && !list.covered.contains(&i)
            {
                let reason = format!(
                    "the event '{}' is older than the domain fault event '{}' but is in no list",
                    event_name_of(event).unwrap_or(""),
                    df.feature
                );
                return Err(history_error(d, reason));
            }
        }
    }
    Ok(paths)
}

/// The domain path of each event, by history index. Outer domain fault first. An event in no
/// list has the empty path. The history must be valid: `check_events` checks the lists.
fn domain_paths(history: &[HistoryEvent]) -> Vec<Vec<DomainSide>> {
    domain_paths_checked(history).unwrap_or_else(|_| vec![Vec::new(); history.len()])
}

/// True if the event path `e` is a prefix of the path `x`: the event acts on `x`.
fn acts_on_path(e: &[DomainSide], x: &[DomainSide]) -> bool {
    x.starts_with(e)
}

/// The name of the domain fault where the paths `a` and `b` split, if neither path is a prefix
/// of the other.
fn split_fault<'a>(a: &'a [DomainSide], b: &'a [DomainSide]) -> Option<&'a str> {
    if acts_on_path(a, b) || acts_on_path(b, a) {
        return None;
    }
    let k = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    a.get(k).map(|s| s.fault.as_str())
}

/// A fold event must not be younger than a domain fault event (FR-021).
fn check_fold_events(history: &[HistoryEvent]) -> Result<(), ModelError> {
    let first = history
        .iter()
        .position(|e| matches!(e, HistoryEvent::DomainFault(_)));
    let Some(first) = first else {
        return Ok(());
    };
    for (i, event) in history.iter().enumerate().skip(first + 1) {
        if let HistoryEvent::Fold(f) = event {
            let df = match &history[first] {
                HistoryEvent::DomainFault(d) => d.feature.as_str(),
                _ => "",
            };
            let reason = format!(
                "the fold event '{}' is younger than the domain fault event '{df}'; the engine cannot fold a domain fault",
                f.name
            );
            return Err(history_error(i, reason));
        }
    }
    Ok(())
}

/// The result of step 1.
struct Events {
    /// The index of each event name.
    positions: BTreeMap<String, usize>,
    /// The id of each event. It is 0 for an event that is not a unit.
    ids: Vec<i64>,
    /// The basement, if it is on.
    basement: Option<HistoryUnit>,
}

/// Step 1: check the events and give the unit ids.
fn check_events(source: &HistoryRecipe, kept: Option<i64>) -> Result<Events, ModelError> {
    let history = &source.model.history;
    let declared = source.model.features.as_deref().unwrap_or(&[]);
    let (ids, absent_id) = assign_ids(history, kept)?;
    let mut positions: BTreeMap<String, usize> = BTreeMap::new();
    let mut unit_names: BTreeSet<&str> = BTreeSet::new();
    let mut other_names: BTreeSet<&str> = BTreeSet::new();
    let mut fault_events: BTreeMap<&str, usize> = BTreeMap::new();
    let mut domain_events: BTreeSet<&str> = BTreeSet::new();
    let mut basement = None;
    if !matches!(history.first(), Some(HistoryEvent::Basement(_))) {
        unit_names.insert(BASEMENT_NAME);
        basement = Some(HistoryUnit {
            name: BASEMENT_NAME.to_string(),
            id: absent_id,
            colour: None,
            thickness: None,
        });
    }
    for (i, event) in history.iter().enumerate() {
        match event {
            HistoryEvent::Basement(b) => {
                if i != 0 {
                    return Err(history_error(
                        i,
                        "a basement event must be the first event of the history".into(),
                    ));
                }
                if b.enabled != Some(false) {
                    let name = b.name.as_deref().unwrap_or(BASEMENT_NAME);
                    unit_names.insert(name);
                    positions.entry(name.to_string()).or_insert(i);
                    basement = Some(HistoryUnit {
                        name: name.to_string(),
                        id: ids[i],
                        colour: b.colour.clone(),
                        thickness: None,
                    });
                }
            }
            HistoryEvent::Unit(u) => {
                if let Some(t) = u.thickness
                    && !(t.is_finite() && t > 0.0)
                {
                    let reason = format!(
                        "the thickness of the unit '{}' is {t}; it must be finite and above 0",
                        u.name
                    );
                    return Err(history_error(i, reason));
                }
                if !unit_names.insert(&u.name) {
                    let reason = format!("the unit name '{}' is used twice", u.name);
                    return Err(history_error(i, reason));
                }
                positions.entry(u.name.clone()).or_insert(i);
            }
            HistoryEvent::Unconformity(_) | HistoryEvent::Fold(_) | HistoryEvent::Intrusion(_) => {
                let name = match event {
                    HistoryEvent::Unconformity(u) => &u.name,
                    HistoryEvent::Fold(f) => &f.name,
                    HistoryEvent::Intrusion(n) => &n.name,
                    _ => continue,
                };
                if !other_names.insert(name) {
                    let reason = format!("the event name '{name}' is used twice");
                    return Err(history_error(i, reason));
                }
                positions.insert(name.clone(), i);
            }
            HistoryEvent::Fault(f) => {
                let known = declared
                    .iter()
                    .any(|d| matches!(d, Feature::Fault(_)) && d.name() == f.feature);
                if !known {
                    let reason = format!(
                        "the fault event names '{}', but the recipe declares no fault with this name",
                        f.feature
                    );
                    return Err(history_error(i, reason));
                }
                if fault_events.insert(&f.feature, i).is_some() {
                    let reason = format!("the fault '{}' has two fault events", f.feature);
                    return Err(history_error(i, reason));
                }
                positions.entry(f.feature.clone()).or_insert(i);
            }
            HistoryEvent::DomainFault(f) => {
                let known = declared
                    .iter()
                    .any(|d| matches!(d, Feature::DomainFault(_)) && d.name() == f.feature);
                if !known {
                    let reason = format!(
                        "the domain fault event names '{}', but the recipe declares no domain fault with this name",
                        f.feature
                    );
                    return Err(history_error(i, reason));
                }
                if !domain_events.insert(&f.feature) {
                    let reason = format!(
                        "the domain fault '{}' has two domain fault events",
                        f.feature
                    );
                    return Err(history_error(i, reason));
                }
                positions.entry(f.feature.clone()).or_insert(i);
            }
        }
    }
    domain_paths_checked(history)?;
    check_fold_events(history)?;
    for (j, feature) in declared.iter().enumerate() {
        if !matches!(feature, Feature::Fault(_)) {
            continue;
        }
        let Some(&at) = fault_events.get(feature.name()) else {
            return Err(ModelError::Recipe {
                path: format!("model.features[{j}]"),
                reason: format!(
                    "the fault '{}' has no fault event in the history",
                    feature.name()
                ),
            });
        };
        if has_other_cut(feature, declared) {
            let reason = format!(
                "the fault '{}' has a cut_by list, but the history derives it",
                feature.name()
            );
            return Err(history_error(at, reason));
        }
    }
    Ok(Events {
        positions,
        ids,
        basement,
    })
}

/// A run of units before the group blocks are read.
struct RawGroup {
    /// The indexes in the history of the units, oldest first.
    units: Vec<usize>,
    /// The domain path of the units.
    path: Vec<DomainSide>,
    /// The unconformity below, and its type.
    below: Option<(String, ContactType)>,
    /// The unconformity above, and its type.
    above: Option<(String, ContactType)>,
}

/// True if the unit `u` starts a new group in the open group `group` with no contact: both
/// group functions have explicit crops of one domain fault, and the crops keep opposite sides
/// (plan D3, OP2 b).
fn splits_by_crops(
    history: &[HistoryEvent],
    declared: &[Feature],
    group: &RawGroup,
    u: &UnitEvent,
) -> bool {
    let Some(block) = u.group.as_ref() else {
        return false;
    };
    let open = group.units.iter().find_map(|&i| match &history[i] {
        HistoryEvent::Unit(o) => o.group.as_ref(),
        _ => None,
    });
    let Some(open) = open else {
        return false;
    };
    let own = domain_crops(declared, block.feature.as_deref());
    domain_crops(declared, open.feature.as_deref())
        .iter()
        .any(|(fault, keep)| own.iter().any(|(f, k)| f == fault && k != keep))
}

/// Step 2: split the units into groups.
fn split_groups(
    history: &[HistoryEvent],
    declared: &[Feature],
    paths: &[Vec<DomainSide>],
) -> Result<Vec<RawGroup>, ModelError> {
    let mut groups: Vec<RawGroup> = Vec::new();
    let mut open = false;
    let mut pending: Option<usize> = None;
    let mut last: Option<(usize, &UnconformityEvent)> = None;
    for (i, event) in history.iter().enumerate() {
        match event {
            HistoryEvent::Basement(_) => {}
            HistoryEvent::Unit(u) => {
                // The end of a list ends a group. So does a crop of a domain fault on each side.
                // A unit that is younger than the domain fault event that ended the lists does
                // not end the group: the event lies between the units, and this is an error.
                let splits = groups.last().filter(|_| open).is_some_and(|group| {
                    let after_event = pending.is_some()
                        && group.path.len() > paths[i].len()
                        && group.path.starts_with(&paths[i]);
                    !after_event
                        && (group.path != paths[i] || splits_by_crops(history, declared, group, u))
                });
                match groups.last_mut() {
                    Some(group) if open && !splits => {
                        if let Some(p) = pending {
                            let before = match &history[group.units[group.units.len() - 1]] {
                                HistoryEvent::Unit(b) => b.name.as_str(),
                                _ => "",
                            };
                            let reason = format!(
                                "the {} lies between the units '{before}' and '{}' of one group; \
                                 add an unconformity between them, or move the event",
                                event_label(&history[p]),
                                u.name
                            );
                            return Err(history_error(p, reason));
                        }
                        group.units.push(i);
                    }
                    _ => {
                        groups.push(RawGroup {
                            units: vec![i],
                            path: paths[i].clone(),
                            below: last.map(|(_, c)| (c.name.clone(), c.kind)),
                            above: None,
                        });
                        open = true;
                    }
                }
                pending = None;
                last = None;
            }
            HistoryEvent::Unconformity(c) => {
                if let Some((_, before)) = last {
                    let reason = format!(
                        "the unconformities '{}' and '{}' have no unit between them",
                        before.name, c.name
                    );
                    return Err(history_error(i, reason));
                }
                if c.kind == ContactType::Onlap && groups.is_empty() {
                    let reason = format!("the onlap '{}' has no group below it", c.name);
                    return Err(history_error(i, reason));
                }
                if let Some(group) = groups.last_mut()
                    && open
                {
                    group.above = Some((c.name.clone(), c.kind));
                    open = false;
                }
                pending = None;
                last = Some((i, c));
            }
            HistoryEvent::Fault(_)
            | HistoryEvent::DomainFault(_)
            | HistoryEvent::Fold(_)
            | HistoryEvent::Intrusion(_) => {
                if open && pending.is_none() {
                    pending = Some(i);
                }
            }
        }
    }
    if let Some((i, c)) = last
        && c.kind == ContactType::Erode
    {
        let reason = format!("the erode '{}' has no group above it", c.name);
        return Err(history_error(i, reason));
    }
    Ok(groups)
}

/// Check that the method of an intrusion is FDI. `None` is FDI. Every other method gives the
/// error of the settings check for a method that is not supported.
fn check_intrusion_method(
    feature: &str,
    method: Option<InterpolatorType>,
) -> Result<(), ModelError> {
    let name = match method {
        None | Some(InterpolatorType::FDI) => return Ok(()),
        Some(InterpolatorType::PLI) => "PLI",
        Some(InterpolatorType::P1) => "P1",
        Some(InterpolatorType::P2) => "P2",
        Some(InterpolatorType::P2Fold) => "P2Fold",
        Some(InterpolatorType::DFI) => "DFI",
        Some(InterpolatorType::FdiCn) => "FDI_CN",
        Some(InterpolatorType::P1Cn) => "P1_CN",
    };
    Err(ModelError::Instructions {
        feature: feature.to_string(),
        reason: format!("the method {name} is not supported"),
    })
}

/// Check the intrusion events that name a feature (plan D2). An event with no feature is a
/// placeholder and has no check.
fn check_intrusions(
    history: &[HistoryEvent],
    declared: &[Feature],
    planned: &[Planned<'_>],
) -> Result<(), ModelError> {
    for (i, event) in history.iter().enumerate() {
        let HistoryEvent::Intrusion(e) = event else {
            continue;
        };
        let Some(feature_name) = e.feature.as_deref() else {
            continue;
        };
        let Some(Feature::Intrusion(f)) = declared
            .iter()
            .find(|d| d.name() == feature_name && matches!(d, Feature::Intrusion(_)))
        else {
            let reason = format!(
                "the intrusion event '{}' names the feature '{feature_name}', which is not a declared intrusion",
                e.name
            );
            return Err(history_error(i, reason));
        };
        let in_group = planned
            .iter()
            .find(|g| g.function == f.host)
            .is_some_and(|g| g.units.iter().all(|u| u.0 < i));
        let is_fault = history
            .iter()
            .take(i)
            .any(|h| matches!(h, HistoryEvent::Fault(x) if x.feature == f.host));
        if !in_group && !is_fault {
            let reason = format!(
                "the intrusion '{}' has the host '{}', which is not a group function or a fault that is older than the event",
                e.name, f.host
            );
            return Err(history_error(i, reason));
        }
        let feature_error = |reason: String| ModelError::Instructions {
            feature: f.name.clone(),
            reason,
        };
        let norm = f.direction.iter().map(|v| v * v).sum::<f64>().sqrt();
        if !f.direction.iter().all(|v| v.is_finite()) || norm <= 1e-12 {
            return Err(feature_error(format!(
                "the direction {:?} must be finite and its norm must be above 1e-12",
                f.direction
            )));
        }
        let (centre, sizes, key) = match &f.shape {
            IntrusionShape::Tabular {
                centre,
                length,
                width,
                thickness,
            } => (
                centre,
                vec![*length, *width, *thickness],
                "length, width and thickness",
            ),
            IntrusionShape::Ellipsoid { centre, radii } => (centre, radii.to_vec(), "radii"),
        };
        if sizes.iter().any(|v| !v.is_finite() || *v <= 0.0) {
            return Err(feature_error(format!(
                "the shape values {key} are {sizes:?}; each must be finite and above 0"
            )));
        }
        if !centre.iter().all(|v| v.is_finite()) {
            return Err(feature_error(format!(
                "the shape centre {centre:?} must be finite"
            )));
        }
        check_intrusion_method(
            &f.name,
            f.settings.as_ref().and_then(|s| s.interpolatortype),
        )?;
        if let Some(s) = f.screening
            && !(s.is_finite() && s >= 0.0)
        {
            return Err(feature_error(format!(
                "the screening {s} must be finite and not below 0"
            )));
        }
        if let Some(a) = &f.anisotropy
            && a.iter().any(|v| !v.is_finite() || *v < 0.0)
        {
            return Err(feature_error(format!(
                "the anisotropy {a:?} must be finite and not below 0 in each value"
            )));
        }
    }
    Ok(())
}

/// A group after step 3.
struct Planned<'a> {
    /// The name of the group.
    name: String,
    /// The feature name of the group function.
    function: String,
    /// True when the function is a declared feature.
    declared: bool,
    /// The function that the group makes, when it names no feature.
    new_feature: Option<Feature>,
    /// The forced mode.
    mode: Option<GroupMode>,
    /// The base value.
    base_value: f64,
    /// The index in the history of the event that names the group.
    anchor: usize,
    /// The units, oldest first.
    units: Vec<(usize, &'a UnitEvent)>,
    /// The domain path of the units.
    path: Vec<DomainSide>,
    /// The unconformity below, and its type.
    below: Option<(String, ContactType)>,
    /// The unconformity above, and its type.
    above: Option<(String, ContactType)>,
    /// The filter of the group block.
    filter: Option<&'a ObservationFilter>,
}

/// The table that a feature reads, if it has one.
fn data_source_of(feature: &Feature) -> Option<&DataSource> {
    match feature {
        Feature::Foliation(e) => e.data_source.as_ref(),
        Feature::Fault(e) => e.data_source.as_ref(),
        Feature::DomainFault(_) => None,
        Feature::FoldFrame(e) => e.data_source.as_ref(),
        Feature::FoldedFoliation(e) => e.data_source.as_ref(),
        Feature::FoldedFoldFrame(e) => e.data_source.as_ref(),
        Feature::Intrusion(_) => None,
    }
}

/// Check that a declared feature can be the function of a group.
fn check_group_function(
    feature: &Feature,
    declared: &[Feature],
    anchor: usize,
) -> Result<(), ModelError> {
    let name = feature.name();
    if !matches!(feature, Feature::Foliation(_) | Feature::FoldedFoliation(_)) {
        let reason = format!("the feature '{name}' is not a foliation or a folded foliation");
        return Err(history_error(anchor, reason));
    }
    let key = if data_source_of(feature).is_some() {
        Some("data_source")
    } else if !feature.faults_and_frame().0.is_empty() {
        Some("faults")
    } else if has_other_cut(feature, declared) {
        Some("cut_by")
    } else {
        None
    };
    match key {
        Some(key) => {
            let reason = format!(
                "the group function '{name}' has a {key} key, but the history gives this value"
            );
            Err(history_error(anchor, reason))
        }
        None => Ok(()),
    }
}

/// Step 3: read the group blocks and choose the group functions.
fn plan_groups<'a>(
    history: &'a [HistoryEvent],
    declared: &[Feature],
    raw: Vec<RawGroup>,
) -> Result<Vec<Planned<'a>>, ModelError> {
    let mut used: BTreeSet<&str> = BTreeSet::new();
    let mut group_names: BTreeSet<String> = BTreeSet::new();
    let mut planned = Vec::with_capacity(raw.len());
    for group in raw {
        let units: Vec<(usize, &UnitEvent)> = group
            .units
            .iter()
            .filter_map(|&i| match &history[i] {
                HistoryEvent::Unit(u) => Some((i, u)),
                _ => None,
            })
            .collect();
        let blocks: Vec<(usize, &UnitEvent, &GroupBlock)> = units
            .iter()
            .filter_map(|&(i, u)| u.group.as_ref().map(|b| (i, u, b)))
            .collect();
        if let Some((i, u, _)) = blocks.get(1) {
            let reason = format!(
                "the unit '{}' has a group block, but the group has one already",
                u.name
            );
            return Err(history_error(*i, reason));
        }
        let block = blocks.first().map(|b| b.2);
        let first = units
            .first()
            .ok_or_else(|| history_error(0, "a group has no unit".to_string()))?;
        let anchor = blocks.first().map_or(first.0, |b| b.0);
        let name = block
            .and_then(|b| b.name.clone())
            .unwrap_or_else(|| first.1.name.clone());
        if !group_names.insert(name.clone()) {
            let reason = format!("the group name '{name}' is used twice");
            return Err(history_error(anchor, reason));
        }
        let (function, is_declared, new_feature) = match block.and_then(|b| b.feature.as_deref()) {
            Some(feature_name) => {
                if block.is_some_and(|b| b.settings.is_some()) {
                    let reason = format!(
                        "the group '{name}' names the feature '{feature_name}' and has settings"
                    );
                    return Err(history_error(anchor, reason));
                }
                let Some(feature) = declared.iter().find(|f| f.name() == feature_name) else {
                    let reason = format!(
                        "the group '{name}' names the feature '{feature_name}', which is not declared"
                    );
                    return Err(history_error(anchor, reason));
                };
                check_group_function(feature, declared, anchor)?;
                if !used.insert(feature.name()) {
                    let reason = format!(
                        "the feature '{feature_name}' serves one group only, but the group '{name}' names it too"
                    );
                    return Err(history_error(anchor, reason));
                }
                (feature_name.to_string(), true, None)
            }
            None => {
                let entry = FoliationEntry {
                    cut_by: None,
                    data_source: None,
                    faults: None,
                    fold: None,
                    frame: None,
                    name: name.clone(),
                    regions: None,
                    settings: block.and_then(|b| b.settings.clone()),
                };
                (
                    name.clone(),
                    false,
                    Some(Feature::Foliation(Box::new(entry))),
                )
            }
        };
        planned.push(Planned {
            name,
            function,
            declared: is_declared,
            new_feature,
            mode: block.and_then(|b| b.mode),
            base_value: block.and_then(|b| b.base_value).unwrap_or(0.0),
            anchor,
            units,
            path: group.path,
            below: group.below,
            above: group.above,
            filter: block.and_then(|b| b.exclude.as_ref()),
        });
    }
    for group in &planned {
        let taken = declared.iter().any(|f| f.name() == group.name);
        if taken && (!group.declared || !used.contains(group.name.as_str())) {
            let reason = format!(
                "the group name '{}' is the name of a declared feature that no group names",
                group.name
            );
            return Err(history_error(group.anchor, reason));
        }
    }
    Ok(planned)
}

/// The observations of one unit.
#[derive(Default)]
struct UnitCounts {
    /// The number of rows of each kind.
    kinds: BTreeMap<String, usize>,
    /// The thickness values of the rows of the kind `thickness`.
    thicknesses: Vec<f64>,
    /// The number of `top` rows of the top unit that interfaces mode does not use. They are in
    /// `kinds`.
    open_tops: usize,
}

impl UnitCounts {
    /// The number of rows of all kinds that a group uses.
    ///
    /// `place` is the index of the unit in the group, `None` for the basement. The rows that
    /// `select` leaves out are not in the number: the open top rows in interfaces mode, the
    /// `inside` rows of a method on a mesh, and in values mode the rows of a boundary with no
    /// value. `boundaries` are the boundary values of the group.
    fn total(
        &self,
        place: Option<usize>,
        mode: GroupMode,
        method: MethodClass,
        boundaries: &[f64],
    ) -> usize {
        let kept: usize = self
            .kinds
            .iter()
            .filter_map(|(name, &n)| Some((parse_kind(name)?, n)))
            .filter(|&(kind, _)| {
                RowRules::method_reason(kind, method).is_none()
                    && (mode != GroupMode::Values
                        || RowRules::boundary_reason(
                            RowRules::boundary_of(kind, place.is_none(), place.unwrap_or(0)),
                            boundaries,
                        )
                        .is_none())
            })
            .map(|(_, n)| n)
            .sum();
        match mode {
            GroupMode::Interfaces => kept.saturating_sub(self.open_tops),
            GroupMode::Values => kept,
        }
    }

    /// The number of rows of one kind.
    fn count(&self, kind: &str) -> usize {
        self.kinds.get(kind).copied().unwrap_or(0)
    }
}

/// The column of a table with this name.
fn column<'a>(table: &'a RawTable, name: &str) -> Option<&'a RawColumn> {
    table
        .names
        .iter()
        .zip(&table.columns)
        .find(|(n, _)| *n == name)
        .map(|(_, c)| c)
}

/// The number of rows of a table.
fn row_count(table: &RawTable) -> usize {
    table.columns.first().map_or(0, |c| match c {
        RawColumn::Number(v) => v.len(),
        RawColumn::Value(v) => v.len(),
    })
}

/// Step 4: count the observation rows of each unit name, for each group.
///
/// A group counts only the rows that it keeps by the row rules of `group_data` (the rules that
/// do not depend on the mode, the boundaries or the method). The result has one map for each
/// group, in the order of `planned`.
fn count_observations(
    tables: &BTreeMap<DataTarget, Arc<RawTable>>,
    planned: &[Planned<'_>],
    basement: Option<&str>,
) -> Vec<BTreeMap<String, UnitCounts>> {
    let unit_names: Vec<Vec<&str>> = planned
        .iter()
        .map(|g| g.units.iter().map(|(_, u)| u.name.as_str()).collect())
        .collect();
    let mut result = Vec::with_capacity(planned.len());
    for (index, group) in planned.iter().enumerate() {
        let onlap = matches!(group.above, Some((_, ContactType::Onlap)));
        let rules = RowRules::new(basement, &unit_names, index, onlap, group.filter);
        let mut counts: BTreeMap<String, UnitCounts> = BTreeMap::new();
        for (target, table) in tables {
            let fixed = match target {
                DataTarget::Model => None,
                DataTarget::Unit(name) => Some(name.as_str()),
                DataTarget::Feature(_) => continue,
            };
            let columns = RowColumns::new(table);
            let thickness_column = match column(table, "thickness") {
                Some(RawColumn::Number(values)) => Some(values),
                _ => None,
            };
            for row in 0..row_count(table) {
                let Some(unit) = columns.unit_of(fixed, row) else {
                    continue;
                };
                let Ok((_, _, kind)) = rules.check(&columns, fixed, unit, row, false) else {
                    continue;
                };
                let open = rules.check(&columns, fixed, unit, row, true).is_err();
                let entry = counts.entry(unit.to_string()).or_default();
                *entry.kinds.entry(kind_name(kind).to_string()).or_insert(0) += 1;
                entry.open_tops += usize::from(open);
                if kind == UnitDataKind::Thickness
                    && let Some(&value) = thickness_column.and_then(|v| v.get(row))
                {
                    entry.thicknesses.push(value);
                }
            }
        }
        result.push(counts);
    }
    result
}

/// The class of the method of the function of a group. A function with no type uses FDI. A
/// folded feature (a folded foliation, a folded fold frame or a foliation with a `fold`
/// block) always builds on a mesh, whatever its type. This is the same rule as
/// `instructions::method_class`, but the function can be a new feature of the plan.
fn method_of(group: &Planned<'_>, declared: &[Feature]) -> MethodClass {
    let feature = group
        .new_feature
        .as_ref()
        .or_else(|| declared.iter().find(|f| f.name() == group.function));
    let method = match feature {
        Some(Feature::Foliation(e)) if e.fold.is_some() => return MethodClass::Mesh,
        Some(Feature::FoldedFoliation(_) | Feature::FoldedFoldFrame(_)) => {
            return MethodClass::Mesh;
        }
        Some(Feature::Foliation(e)) => e.settings.as_ref().and_then(|s| s.interpolatortype),
        _ => None,
    };
    match method {
        None | Some(InterpolatorType::FDI) => MethodClass::Grid,
        Some(_) => MethodClass::Mesh,
    }
}

/// The median of the finite values above 0. An even count gives the mean of the two middle
/// values. No such value gives `None`.
fn median_thickness(values: &[f64]) -> Option<f64> {
    let mut good: Vec<f64> = values
        .iter()
        .copied()
        .filter(|v| v.is_finite() && *v > 0.0)
        .collect();
    good.sort_by(f64::total_cmp);
    let n = good.len();
    match n {
        0 => None,
        _ if n % 2 == 1 => Some(good[n / 2]),
        _ => Some((good[n / 2 - 1] + good[n / 2]) / 2.0),
    }
}

/// Steps 5 and 6: the thickness, the mode, the blocked reason and the boundaries of a group.
fn derive_group(
    group: &Planned<'_>,
    ids: &[i64],
    counts: &BTreeMap<String, UnitCounts>,
    extra_unit: Option<&str>,
    method: MethodClass,
) -> HistoryGroup {
    let units: Vec<HistoryUnit> = group
        .units
        .iter()
        .map(|&(i, u)| HistoryUnit {
            name: u.name.clone(),
            id: ids[i],
            colour: u.colour.clone(),
            thickness: u.thickness,
        })
        .collect();
    let thicknesses: Vec<Option<f64>> = units
        .iter()
        .map(|u| {
            u.thickness.or_else(|| {
                counts
                    .get(&u.name)
                    .and_then(|c| median_thickness(&c.thicknesses))
            })
        })
        .collect();
    // Values mode needs the thickness of each unit, but the top unit when nothing lies on it.
    let top_needed = matches!(group.above, Some((_, ContactType::Onlap)));
    let needed = if top_needed {
        units.len()
    } else {
        units.len().saturating_sub(1)
    };
    let missing = (0..needed).find(|&k| thicknesses[k].is_none());
    let mode = group.mode.unwrap_or(if missing.is_none() {
        GroupMode::Values
    } else {
        GroupMode::Interfaces
    });
    let mut boundaries = vec![f64::NAN; units.len() + 1];
    if mode == GroupMode::Values {
        boundaries[0] = group.base_value;
        for k in 0..units.len() {
            boundaries[k + 1] = match thicknesses[k] {
                Some(t) => boundaries[k] + t,
                None => f64::NAN,
            };
        }
    }
    let forced = group.mode.is_some();
    let observed = |name: &str| counts.get(name);
    let any_observation = units
        .iter()
        .enumerate()
        .map(|(k, u)| (u.name.as_str(), Some(k)))
        .chain(extra_unit.map(|n| (n, None)))
        .any(|(n, place)| {
            observed(n).is_some_and(|c| c.total(place, mode, method, &boundaries) > 0)
        });
    let any_orientation = units
        .iter()
        .any(|u| observed(&u.name).is_some_and(|c| c.count("orientation") > 0));
    let blocked = match (mode, missing) {
        (GroupMode::Values, Some(k)) if forced => Some(format!(
            "the group '{}' uses values mode, but the unit '{}' has no thickness",
            group.name, units[k].name
        )),
        _ if !any_observation => Some(format!("the group '{}' has no observation", group.name)),
        (GroupMode::Interfaces, _) if !any_orientation => Some(format!(
            "the group '{}' uses interfaces mode, but it has no orientation observation",
            group.name
        )),
        _ => None,
    };
    HistoryGroup {
        name: group.name.clone(),
        function: group.function.clone(),
        declared: group.declared,
        units,
        path: group.path.clone(),
        mode,
        forced,
        thicknesses,
        base_value: group.base_value,
        boundaries,
        below: group.below.clone(),
        above: group.above.clone(),
        blocked,
    }
}

/// An unconformity event with the groups next to it.
struct Contact<'a> {
    /// The index in the history.
    pos: usize,
    /// The type of the contact.
    kind: ContactType,
    /// The faults that the event names, if it names any.
    truncates: Option<&'a [String]>,
    /// The index of the group directly below.
    below: Option<usize>,
    /// The index of the group directly above.
    above: Option<usize>,
}

/// The result of steps 7 and 8, except the changes in the features.
struct Relations {
    /// The structural events of each level, oldest level first.
    levels: Vec<Vec<String>>,
    /// The own restrictions of the group functions.
    unconformities: Vec<UnconformityEntry>,
    /// The cut slots.
    slots: Vec<CutSlot>,
    /// The derived `faults` and `cut_by` lists of each feature.
    lists: BTreeMap<String, (Vec<String>, Vec<CutEntry>)>,
}

/// The first and the last history index of the units of each group.
fn group_spans(planned: &[Planned<'_>]) -> Vec<(usize, usize)> {
    planned
        .iter()
        .map(|g| {
            let first = g.units.iter().map(|u| u.0).min().unwrap_or(0);
            let last = g.units.iter().map(|u| u.0).max().unwrap_or(0);
            (first, last)
        })
        .collect()
}

/// The levels, and the level of each structural event name.
///
/// A level is a run of consecutive structural events. A unit, a basement or an
/// unconformity ends the run.
fn find_levels(history: &[HistoryEvent]) -> (Vec<Vec<String>>, BTreeMap<String, usize>) {
    let mut levels: Vec<Vec<String>> = Vec::new();
    let mut level_of: BTreeMap<String, usize> = BTreeMap::new();
    let mut open = false;
    for event in history {
        let name = match event {
            HistoryEvent::Fault(f) => Some(f.feature.as_str()),
            HistoryEvent::DomainFault(f) => Some(f.feature.as_str()),
            HistoryEvent::Fold(f) => Some(f.name.as_str()),
            HistoryEvent::Intrusion(i) => Some(i.name.as_str()),
            _ => None,
        };
        let Some(name) = name else {
            open = false;
            continue;
        };
        if !open {
            levels.push(Vec::new());
            open = true;
        }
        level_of.insert(name.to_string(), levels.len().saturating_sub(1));
        if let Some(level) = levels.last_mut() {
            level.push(name.to_string());
        }
    }
    (levels, level_of)
}

/// The unconformity events and the groups next to them.
fn find_contacts<'a>(history: &'a [HistoryEvent], spans: &[(usize, usize)]) -> Vec<Contact<'a>> {
    history
        .iter()
        .enumerate()
        .filter_map(|(pos, event)| match event {
            HistoryEvent::Unconformity(u) => Some(Contact {
                pos,
                kind: u.kind,
                truncates: u.truncates.as_deref(),
                below: (0..spans.len()).rev().find(|&g| spans[g].1 < pos),
                above: (0..spans.len()).find(|&g| spans[g].0 > pos),
            }),
            _ => None,
        })
        .collect()
}

/// Check that an `acts_on` list and a `truncates` list name known items.
fn check_names(
    history: &[HistoryEvent],
    groups: &[HistoryGroup],
    faults: &BTreeSet<&str>,
    paths: &[Vec<DomainSide>],
) -> Result<(), ModelError> {
    for (i, event) in history.iter().enumerate() {
        match event {
            HistoryEvent::Fault(f) => {
                for name in f.acts_on.iter().flatten() {
                    let Some(group) = groups.iter().find(|g| &g.name == name) else {
                        let reason = format!(
                            "the fault '{}' acts on the group '{name}', which does not exist",
                            f.feature
                        );
                        return Err(history_error(i, reason));
                    };
                    check_same_side(&paths[i], &group.path, name, &f.feature, i)?;
                }
            }
            HistoryEvent::Unconformity(u) => {
                for name in u.truncates.iter().flatten() {
                    if !faults.contains(name.as_str()) {
                        let reason = format!(
                            "the unconformity '{}' truncates '{name}', which is not a fault of the history",
                            u.name
                        );
                        return Err(history_error(i, reason));
                    }
                    let at = history
                        .iter()
                        .position(|e| matches!(e, HistoryEvent::Fault(f) if f.feature == *name));
                    if let Some(at) = at {
                        check_same_side(&paths[i], &paths[at], name, &u.name, i)?;
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// Check that an event with the path `event` can act on the item with the path `item` (OP4).
fn check_same_side(
    event: &[DomainSide],
    item: &[DomainSide],
    name: &str,
    owner: &str,
    index: usize,
) -> Result<(), ModelError> {
    if acts_on_path(event, item) {
        return Ok(());
    }
    let k = event.iter().zip(item).take_while(|(a, b)| a == b).count();
    let fault = event.get(k).map_or("", |s| s.fault.as_str());
    let reason = format!(
        "the item '{name}' of '{owner}' is on the other side of the domain fault '{fault}'"
    );
    Err(history_error(index, reason))
}

/// Check that no fault abuts or splays from a fault of a later level, and that no fault
/// displaces a fault of a later level (FR-015, spec 022 FR-009).
fn check_levels(
    history: &[HistoryEvent],
    declared: &BTreeMap<&str, &FaultEntry>,
    level_of: &BTreeMap<String, usize>,
    paths: &[Vec<DomainSide>],
) -> Result<(), ModelError> {
    for (i, event) in history.iter().enumerate() {
        let HistoryEvent::Fault(f) = event else {
            continue;
        };
        let Some(entry) = declared.get(f.feature.as_str()) else {
            continue;
        };
        // A stated relation needs the two faults on one path (edge case of D3).
        let related = entry
            .abuts
            .iter()
            .flatten()
            .map(|a| a.fault.as_str())
            .chain(entry.splays.iter().flatten().map(String::as_str))
            .chain(entry.faults.iter().flatten().map(String::as_str));
        for other in related {
            let at = history
                .iter()
                .position(|e| matches!(e, HistoryEvent::Fault(o) if o.feature == other));
            if let Some(df) = at.and_then(|j| split_fault(&paths[i], &paths[j])) {
                let reason = format!(
                    "the faults '{}' and '{other}' are on the two sides of the domain fault '{df}'",
                    f.feature
                );
                return Err(history_error(i, reason));
            }
        }
        let abuts = entry
            .abuts
            .iter()
            .flatten()
            .map(|a| ("abuts", a.fault.as_str()));
        let splays = entry
            .splays
            .iter()
            .flatten()
            .map(|s| ("splays from", s.as_str()));
        for (verb, other) in abuts.chain(splays) {
            let own = level_of.get(f.feature.as_str());
            if level_of.get(other).zip(own).is_some_and(|(o, l)| o > l) {
                let reason = format!(
                    "the fault '{}' {verb} the fault '{other}', which is in a later level",
                    f.feature
                );
                return Err(history_error(i, reason));
            }
        }
        for displacer in entry.faults.iter().flatten() {
            let own = level_of.get(f.feature.as_str());
            if level_of
                .get(displacer.as_str())
                .zip(own)
                .is_some_and(|(d, l)| d < l)
            {
                let reason = format!(
                    "the fault '{displacer}' displaces the fault '{}', which is in a later level",
                    f.feature
                );
                return Err(history_error(i, reason));
            }
        }
    }
    Ok(())
}

/// Sort faults into the restore order: a topological sort.
///
/// `before(a, b)` is true when the model restores `a` before `b`. Among the faults with no
/// edge left, the fault with the larger history index comes first.
fn restore_order(
    nodes: &[(&str, usize)],
    before: &dyn Fn(&str, &str) -> bool,
) -> Result<Vec<String>, ModelError> {
    let mut left: Vec<usize> = (0..nodes.len()).collect();
    let mut order = Vec::with_capacity(nodes.len());
    while !left.is_empty() {
        let pick = left
            .iter()
            .copied()
            .filter(|&b| {
                !left
                    .iter()
                    .any(|&a| a != b && before(nodes[a].0, nodes[b].0))
            })
            .max_by_key(|&k| nodes[k].1);
        let Some(k) = pick else {
            let names: Vec<&str> = left.iter().map(|&k| nodes[k].0).collect();
            return Err(ModelError::Recipe {
                path: "model.features".to_string(),
                reason: format!("cycle of relations among {}", names.join(", ")),
            });
        };
        order.push(nodes[k].0.to_string());
        left.retain(|&x| x != k);
    }
    Ok(order)
}

/// The builder of the cut entries and of the cut slots.
struct CutBuilder<'a> {
    /// The derived groups.
    groups: &'a [HistoryGroup],
    /// The slots of the entries with a NaN value.
    slots: Vec<CutSlot>,
}

impl CutBuilder<'_> {
    /// The value of a boundary. NaN when the boundary does not exist.
    fn value(&self, group: usize, boundary: usize) -> f64 {
        self.groups
            .get(group)
            .and_then(|g| g.boundaries.get(boundary))
            .copied()
            .unwrap_or(f64::NAN)
    }

    /// The index of the top boundary of a group.
    fn top(&self, group: usize) -> usize {
        self.groups.get(group).map_or(0, |g| g.units.len())
    }

    /// The function name of a group.
    fn function(&self, group: usize) -> String {
        self.groups
            .get(group)
            .map_or_else(String::new, |g| g.function.clone())
    }

    /// Record a slot when the value is NaN.
    fn slot(&mut self, target: &str, place: CutPlace, group: usize, boundary: usize) {
        if self.value(group, boundary).is_nan() {
            let group = self
                .groups
                .get(group)
                .map_or_else(String::new, |g| g.name.clone());
            self.slots.push(CutSlot {
                target: target.to_string(),
                place,
                group,
                boundary,
            });
        }
    }

    /// Add a cut of `target` by a boundary of a group.
    fn cut(
        &mut self,
        target: &str,
        list: &mut Vec<CutEntry>,
        (group, boundary): (usize, usize),
        keep: Keep,
    ) {
        self.slot(target, CutPlace::CutBy(list.len()), group, boundary);
        list.push(CutEntry {
            feature: self.function(group),
            keep,
            value: self.value(group, boundary),
        });
    }

    /// Add an own restriction of a group function.
    fn restriction(
        &mut self,
        list: &mut Vec<UnconformityEntry>,
        (group, boundary): (usize, usize),
        kind: UnconformityType,
    ) {
        let target = self.function(group);
        self.slot(&target, CutPlace::Unconformity(list.len()), group, boundary);
        list.push(UnconformityEntry {
            feature: target,
            kind,
            value: self.value(group, boundary),
        });
    }
}

/// The crops of a feature on the path `path`: one entry for each step of the path, outer
/// first. An explicit crop of the same domain fault in `explicit` replaces the derived entry.
/// Each other explicit crop follows the derived entries.
fn domain_crop_entries(path: &[DomainSide], explicit: &[CutEntry]) -> Vec<CutEntry> {
    let mut crops: Vec<CutEntry> = path
        .iter()
        .map(|step| {
            explicit
                .iter()
                .find(|c| c.feature == step.fault)
                .cloned()
                .unwrap_or_else(|| CutEntry {
                    feature: step.fault.clone(),
                    value: 0.0,
                    keep: if step.positive {
                        Keep::Above
                    } else {
                        Keep::Below
                    },
                })
        })
        .collect();
    let others = explicit
        .iter()
        .filter(|c| !path.iter().any(|step| step.fault == c.feature));
    crops.extend(others.cloned());
    crops
}

/// The explicit crops of the declared feature `name`: its `cut_by` entries whose source is a
/// declared domain fault.
fn explicit_cuts(declared: &[Feature], name: &str) -> Vec<CutEntry> {
    let Some(feature) = declared.iter().find(|f| f.name() == name) else {
        return Vec::new();
    };
    feature
        .cuts_and_regions()
        .0
        .iter()
        .filter(|c| {
            declared
                .iter()
                .any(|d| matches!(d, Feature::DomainFault(_)) && d.name() == c.feature)
        })
        .cloned()
        .collect()
}

/// The cut of an older item by the intrusion feature: it keeps the part outside the intrusion.
fn intrusion_cut(feature: &str) -> CutEntry {
    CutEntry {
        feature: feature.to_string(),
        keep: Keep::Above,
        value: 0.0,
    }
}

/// Steps 7 and 8: the relations that the history gives (plan D4).
fn derive_relations(
    source: &HistoryRecipe,
    groups: &[HistoryGroup],
    spans: &[(usize, usize)],
) -> Result<Relations, ModelError> {
    let history = &source.model.history;
    let declared = source.model.features.as_deref().unwrap_or(&[]);
    let entries: BTreeMap<&str, &FaultEntry> = declared
        .iter()
        .filter_map(|f| match f {
            Feature::Fault(e) => Some((e.name.as_str(), &**e)),
            _ => None,
        })
        .collect();
    let (levels, level_of) = find_levels(history);
    let contacts = find_contacts(history, spans);
    let fault_events: Vec<(usize, &str, Option<&[String]>)> = history
        .iter()
        .enumerate()
        .filter_map(|(i, e)| match e {
            HistoryEvent::Fault(f) => Some((i, f.feature.as_str(), f.acts_on.as_deref())),
            _ => None,
        })
        .collect();
    let fault_names: BTreeSet<&str> = fault_events.iter().map(|f| f.1).collect();
    // The intrusion events that have a feature: the position, the event and the feature name.
    let intrusion_events: Vec<(usize, &IntrusionEvent, &str)> = history
        .iter()
        .enumerate()
        .filter_map(|(i, e)| match e {
            HistoryEvent::Intrusion(n) => n.feature.as_deref().map(|f| (i, n, f)),
            _ => None,
        })
        .collect();
    let paths = domain_paths(history);
    check_names(history, groups, &fault_names, &paths)?;
    check_levels(history, &entries, &level_of, &paths)?;
    // `a` is restored before `b` when `a` displaces `b`, or `a` abuts or splays from `b`.
    let before = |a: &str, b: &str| {
        let displaces = entries
            .get(b)
            .is_some_and(|e| e.faults.iter().flatten().any(|f| f == a));
        let joins = entries.get(a).is_some_and(|e| {
            e.abuts.iter().flatten().any(|x| x.fault == b)
                || e.splays.iter().flatten().any(|s| s == b)
        });
        displaces || joins
    };
    let mut builder = CutBuilder {
        groups,
        slots: Vec::new(),
    };
    let mut lists: BTreeMap<String, (Vec<String>, Vec<CutEntry>)> = BTreeMap::new();
    for (g, group) in groups.iter().enumerate() {
        let last = spans.get(g).map_or(0, |s| s.1);
        let acting: Vec<(&str, usize)> = fault_events
            .iter()
            .filter(|(i, _, acts_on)| match acts_on {
                Some(list) => list.contains(&group.name),
                None => *i > last && acts_on_path(&paths[*i], &group.path),
            })
            .map(|&(i, name, _)| (name, i))
            .collect();
        let faults = restore_order(&acting, &before)?;
        let mut cuts: Vec<CutEntry> = Vec::new();
        for contact in contacts
            .iter()
            .filter(|c| c.pos > last && acts_on_path(&paths[c.pos], &group.path))
        {
            match (contact.kind, contact.above, contact.below) {
                (ContactType::Erode, Some(a), _) => {
                    builder.cut(&group.function, &mut cuts, (a, 0), Keep::Below);
                }
                (ContactType::Onlap, _, below) => {
                    if let Some(b) = below.filter(|&b| b != g) {
                        let top = builder.top(b);
                        builder.cut(&group.function, &mut cuts, (b, top), Keep::Below);
                    }
                    break;
                }
                _ => {}
            }
        }
        let below_onlap = contacts
            .iter()
            .find(|c| c.above == Some(g) && c.kind == ContactType::Onlap);
        if let Some(b) = below_onlap.and_then(|c| c.below) {
            let top = builder.top(b);
            builder.cut(&group.function, &mut cuts, (b, top), Keep::Above);
        }
        // An intrusion that is younger than the group erodes it (plan D7).
        for &(pos, _, feature) in &intrusion_events {
            if pos > last && acts_on_path(&paths[pos], &group.path) {
                cuts.push(intrusion_cut(feature));
            }
        }
        cuts.extend(domain_crop_entries(
            &group.path,
            &explicit_cuts(declared, &group.function),
        ));
        lists.insert(group.function.clone(), (faults, cuts));
    }
    for &(pos, name, _) in &fault_events {
        let mut cuts: Vec<CutEntry> = Vec::new();
        for contact in contacts.iter().filter(|c| c.kind == ContactType::Erode) {
            let truncated = match contact.truncates {
                Some(list) => list.iter().any(|f| f == name),
                None => contact.pos > pos && acts_on_path(&paths[contact.pos], &paths[pos]),
            };
            if let (true, Some(a)) = (truncated, contact.above) {
                builder.cut(name, &mut cuts, (a, 0), Keep::Below);
            }
        }
        // A younger intrusion cuts the faults that it truncates: each older fault, or the
        // faults of its `truncates` list.
        for &(at, event, feature) in &intrusion_events {
            let truncated = match &event.truncates {
                Some(list) => list.iter().any(|f| f == name),
                None => true,
            };
            if truncated && at > pos && acts_on_path(&paths[at], &paths[pos]) {
                cuts.push(intrusion_cut(feature));
            }
        }
        cuts.extend(domain_crop_entries(
            &paths[pos],
            &explicit_cuts(declared, name),
        ));
        lists.insert(name.to_string(), (Vec::new(), cuts));
    }
    // An intrusion gets the faults list of a feature at its place, and the crops of its path.
    for &(pos, event, feature) in &intrusion_events {
        let acting: Vec<(&str, usize)> = fault_events
            .iter()
            .filter(|(i, _, acts_on)| match acts_on {
                Some(list) => list.contains(&event.name),
                None => *i > pos && acts_on_path(&paths[*i], &paths[pos]),
            })
            .map(|&(i, name, _)| (name, i))
            .collect();
        let faults = restore_order(&acting, &before)?;
        let mut cuts: Vec<CutEntry> = Vec::new();
        // A younger erode cuts the intrusion, as it cuts a domain fault.
        for contact in contacts.iter().filter(|c| c.kind == ContactType::Erode) {
            let truncated = match contact.truncates {
                Some(list) => list.iter().any(|f| f == feature),
                None => contact.pos > pos && acts_on_path(&paths[contact.pos], &paths[pos]),
            };
            if let (true, Some(a)) = (truncated, contact.above) {
                builder.cut(feature, &mut cuts, (a, 0), Keep::Below);
            }
        }
        // A younger intrusion cuts the intrusion, as it cuts an older fault.
        for &(at, younger, other) in &intrusion_events {
            let truncated = match &younger.truncates {
                Some(list) => list.iter().any(|f| f == feature),
                None => true,
            };
            if truncated && at > pos && acts_on_path(&paths[at], &paths[pos]) {
                cuts.push(intrusion_cut(other));
            }
        }
        cuts.extend(domain_crop_entries(
            &paths[pos],
            &explicit_cuts(declared, feature),
        ));
        lists.insert(feature.to_string(), (faults, cuts));
    }
    // A domain fault is displaced by the younger faults on a prefix path, and truncated by the
    // younger erodes on a prefix path.
    for (pos, event) in history.iter().enumerate() {
        let HistoryEvent::DomainFault(df) = event else {
            continue;
        };
        let name = df.feature.as_str();
        let acting: Vec<(&str, usize)> = fault_events
            .iter()
            .filter(|(i, _, acts_on)| {
                *i > pos && acts_on.is_none() && acts_on_path(&paths[*i], &paths[pos])
            })
            .map(|&(i, n, _)| (n, i))
            .collect();
        let faults = restore_order(&acting, &before)?;
        let mut cuts: Vec<CutEntry> = Vec::new();
        for contact in contacts.iter().filter(|c| c.kind == ContactType::Erode) {
            let truncated = match contact.truncates {
                Some(list) => list.iter().any(|f| f == name),
                None => contact.pos > pos && acts_on_path(&paths[contact.pos], &paths[pos]),
            };
            if let (true, Some(a)) = (truncated, contact.above) {
                builder.cut(name, &mut cuts, (a, 0), Keep::Below);
            }
        }
        cuts.extend(domain_crop_entries(
            &paths[pos],
            &explicit_cuts(declared, name),
        ));
        lists.insert(name.to_string(), (faults, cuts));
    }
    let mut unconformities: Vec<UnconformityEntry> = Vec::new();
    for contact in &contacts {
        match (contact.kind, contact.above, contact.below) {
            (ContactType::Erode, Some(a), _) => {
                builder.restriction(&mut unconformities, (a, 0), UnconformityType::Erosional);
            }
            (ContactType::Onlap, _, Some(b)) => {
                let top = builder.top(b);
                builder.restriction(&mut unconformities, (b, top), UnconformityType::Onlap);
            }
            _ => {}
        }
    }
    Ok(Relations {
        levels,
        unconformities,
        slots: builder.slots,
        lists,
    })
}

/// Copy each listed key of `defaults` into `own`, when `own` does not set the key.
macro_rules! copy_unset {
    ($own:expr, $defaults:expr, [$($key:ident),* $(,)?]) => {
        $(
            if $own.$key.is_none() {
                $own.$key = $defaults.$key.clone();
            }
        )*
    };
}

/// Copy each key of `defaults` that `own` does not set (FR-018).
fn merge_fold_settings(own: &mut FoldSettings, defaults: &FoldSettings) {
    copy_unset!(
        own,
        defaults,
        [
            av_fold_axis,
            axis_calculate_wavelength,
            axis_profile,
            axis_profile_type,
            axis_wl,
            fold_axis,
            fold_axis_w,
            fold_norm,
            fold_normalisation,
            fold_orientation,
            fold_regularisation,
            fold_weights,
            invert_fold_norm,
            limb_calculate_wavelength,
            limb_profile,
            limb_profile_type,
            limb_wl,
            svario,
        ]
    );
}

/// The same for the settings of a declared folded foliation.
fn merge_into_folded(own: &mut FoldedFoliationSettings, defaults: &FoldSettings) {
    copy_unset!(
        own,
        defaults,
        [
            av_fold_axis,
            axis_calculate_wavelength,
            axis_profile,
            axis_profile_type,
            axis_wl,
            fold_axis,
            fold_axis_w,
            fold_norm,
            fold_normalisation,
            fold_orientation,
            fold_regularisation,
            fold_weights,
            invert_fold_norm,
            limb_calculate_wavelength,
            limb_profile,
            limb_profile_type,
            limb_wl,
            svario,
        ]
    );
}

/// Folded foliation settings that set no key.
fn empty_folded_settings() -> FoldedFoliationSettings {
    FoldedFoliationSettings {
        av_fold_axis: None,
        axis_calculate_wavelength: None,
        axis_profile: None,
        axis_profile_type: None,
        axis_wl: None,
        buffer: None,
        cgw: None,
        cpw: None,
        fold_axis: None,
        fold_axis_w: None,
        fold_norm: None,
        fold_normalisation: None,
        fold_orientation: None,
        fold_regularisation: None,
        fold_weights: None,
        gpw: None,
        interpolatortype: None,
        invert_fold_norm: None,
        ipw: None,
        limb_calculate_wavelength: None,
        limb_profile: None,
        limb_profile_type: None,
        limb_wl: None,
        nelements: None,
        npw: None,
        position_tolerance: None,
        regularisation: None,
        solver: None,
        solver_kwargs: None,
        svario: None,
        tol: None,
        tpw: None,
    }
}

/// Fold the function of each group that is older than a fold event (FR-018).
///
/// `history` is the event list, `groups` and `spans` as in `derive_relations`. A fold
/// event with a frame folds the function of each group whose span ends before the
/// event on a prefix of its domain path. The feature keys win over the defaults of the event.
/// Faults and fold frames are never folded.
fn apply_fold_events(
    history: &[HistoryEvent],
    groups: &[HistoryGroup],
    spans: &[(usize, usize)],
    paths: &[Vec<DomainSide>],
    features: &mut [Feature],
) -> Result<(), ModelError> {
    let frames: BTreeSet<String> = features
        .iter()
        .filter(|f| matches!(f, Feature::FoldFrame(_) | Feature::FoldedFoldFrame(_)))
        .map(|f| f.name().to_string())
        .collect();
    let folds: Vec<(usize, &str, Option<&FoldSettings>)> = history
        .iter()
        .enumerate()
        .filter_map(|(i, e)| match e {
            HistoryEvent::Fold(f) => f.frame.as_deref().map(|n| (i, n, f.settings.as_ref())),
            _ => None,
        })
        .collect();
    for &(i, name, _) in &folds {
        if !frames.contains(name) {
            return Err(ModelError::Recipe {
                path: format!("model.history[{i}].frame"),
                reason: format!("the fold frame {name} is not a declared fold frame"),
            });
        }
    }
    for (g, group) in groups.iter().enumerate() {
        let last = spans.get(g).map_or(0, |s| s.1);
        let events: Vec<&(usize, &str, Option<&FoldSettings>)> = folds
            .iter()
            .filter(|e| e.0 > last && acts_on_path(&paths[e.0], &group.path))
            .collect();
        let Some(&&(_, frame, settings)) = events.first() else {
            continue;
        };
        let Some(feature) = features.iter_mut().find(|f| f.name() == group.function) else {
            continue;
        };
        let own_frame = match feature {
            Feature::FoldedFoliation(_) => true,
            Feature::Foliation(e) => e.fold.is_some(),
            _ => continue,
        };
        if !own_frame && events.len() >= 2 {
            let (a, b) = (events[0], events[1]);
            return Err(ModelError::Recipe {
                path: format!("model.history[{}]", a.0),
                reason: format!(
                    "the group {} is older than the fold events {} and {}; give its feature an \
                     explicit fold_frame key",
                    group.name,
                    event_name(history, a.0),
                    event_name(history, b.0)
                ),
            });
        }
        match feature {
            Feature::Foliation(e) => {
                if e.fold.is_none() && e.frame.is_none() {
                    e.fold = Some(FoldBlock {
                        fold_frame: frame.to_string(),
                        settings: settings.cloned(),
                    });
                } else if let (Some(block), Some(defaults)) = (e.fold.as_mut(), settings) {
                    match block.settings.as_mut() {
                        Some(own) => merge_fold_settings(own, defaults),
                        None => block.settings = Some(defaults.clone()),
                    }
                }
            }
            Feature::FoldedFoliation(e) => {
                if let Some(defaults) = settings {
                    merge_into_folded(
                        e.settings.get_or_insert_with(empty_folded_settings),
                        defaults,
                    );
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// The name of the fold event at `index`.
fn event_name(history: &[HistoryEvent], index: usize) -> &str {
    match history.get(index) {
        Some(HistoryEvent::Fold(f)) => &f.name,
        _ => "",
    }
}

/// Write the derived `faults` and `cut_by` lists into a feature.
///
/// A fault gets its `cut_by` list only. A domain fault or an intrusion keeps its own `faults` list. A feature of another kind is not changed.
fn set_relations(feature: &mut Feature, faults: Vec<String>, cuts: Vec<CutEntry>) {
    let faults = (!faults.is_empty()).then_some(faults);
    let cuts = (!cuts.is_empty()).then_some(cuts);
    match feature {
        Feature::Foliation(e) => {
            e.faults = faults;
            e.cut_by = cuts;
        }
        Feature::FoldedFoliation(e) => {
            e.faults = faults;
            e.cut_by = cuts;
        }
        Feature::Fault(e) => e.cut_by = cuts,
        Feature::Intrusion(e) => {
            if e.faults.is_none() {
                e.faults = faults;
            }
            e.cut_by = cuts;
        }
        Feature::DomainFault(e) => {
            if e.faults.is_none() {
                e.faults = faults;
            }
            e.cut_by = cuts;
        }
        _ => {}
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
    check_intrusions(&source.model.history, declared, &planned)?;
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
    let intrusions: Vec<HistoryIntrusion> = source
        .model
        .history
        .iter()
        .enumerate()
        .filter_map(|(i, e)| match e {
            HistoryEvent::Intrusion(n) => n.feature.as_ref().map(|function| HistoryIntrusion {
                name: n.name.clone(),
                function: function.clone(),
                id: events.ids[i],
                colour: n.colour.clone(),
                path: paths[i].clone(),
                at: spans.iter().filter(|s| s.0 < i).count(),
            }),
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
    recipe.build_order()?;
    Ok(Resolved {
        recipe,
        history: History {
            groups,
            basement: events.basement,
            levels: relations.levels,
            positions: events.positions,
            domains,
            intrusions,
        },
        slots: relations.slots,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{CellValue, RawColumn};
    use crate::recipe::Feature;

    use super::super::HistoryEvent;

    /// Fold settings from JSON text.
    fn fold_settings(text: &str) -> FoldSettings {
        serde_json::from_str(text).expect("the test settings are valid")
    }

    #[test]
    fn merge_fold_settings_copies_only_the_unset_keys() {
        let mut own = fold_settings(r#"{"limb_wl": 10.0}"#);
        let defaults = fold_settings(r#"{"limb_wl": 99.0, "axis_wl": 5.0, "svario": true}"#);
        merge_fold_settings(&mut own, &defaults);
        assert_eq!(own.limb_wl, Some(10.0));
        assert_eq!(own.axis_wl, Some(5.0));
        assert_eq!(own.svario, Some(true));
        assert_eq!(own.fold_norm, None);
    }

    #[test]
    fn merge_into_folded_copies_only_the_unset_keys() {
        let mut own = empty_folded_settings();
        own.axis_wl = Some(1.0);
        own.tol = Some(0.5);
        let defaults = fold_settings(r#"{"axis_wl": 7.0, "limb_wl": 3.0, "fold_axis": [1,0,0]}"#);
        merge_into_folded(&mut own, &defaults);
        assert_eq!(own.axis_wl, Some(1.0));
        assert_eq!(own.limb_wl, Some(3.0));
        assert_eq!(own.fold_axis, Some([1.0, 0.0, 0.0]));
        assert_eq!(own.tol, Some(0.5));
    }

    type Tables = BTreeMap<DataTarget, Arc<RawTable>>;

    /// A source with the given history events and declared features (JSON text).
    fn source(history: &[String], features: &[&str]) -> HistoryRecipe {
        let text = format!(
            r#"{{"schema":"LoopStructural.GeologicalModelRecipe","version":3,"model":{{
            "bounding_box":{{"origin":[0,0,0],"maximum":[10,10,10],"nsteps":[5,5,5]}},
            "history":[{}],"features":[{}]}}}}"#,
            history.join(","),
            features.join(",")
        );
        serde_json::from_str::<HistoryRecipe>(&text).expect("the test recipe is valid")
    }

    /// A unit event with an optional thickness and extra keys (JSON text).
    fn unit(name: &str, thickness: Option<f64>, extra: &str) -> String {
        let mut text = format!(r#"{{"kind":"unit","name":"{name}""#);
        if let Some(t) = thickness {
            text.push_str(&format!(r#","thickness":{t:?}"#));
        }
        if !extra.is_empty() {
            text.push(',');
            text.push_str(extra);
        }
        text.push('}');
        text
    }

    /// A unit event with a group block.
    fn unit_group(name: &str, thickness: Option<f64>, block: &str) -> String {
        unit(name, thickness, &format!(r#""group":{block}"#))
    }

    fn unconformity(name: &str, kind: &str) -> String {
        format!(r#"{{"kind":"unconformity","name":"{name}","type":"{kind}"}}"#)
    }

    fn fault_event(feature: &str) -> String {
        format!(r#"{{"kind":"fault","feature":"{feature}"}}"#)
    }

    fn basement(extra: &str) -> String {
        format!(r#"{{"kind":"basement"{extra}}}"#)
    }

    fn fault_feature(name: &str, extra: &str) -> String {
        format!(r#"{{"kind":"fault","name":"{name}","displacement":1.0{extra}}}"#)
    }

    fn foliation_feature(name: &str, extra: &str) -> String {
        format!(r#"{{"kind":"foliation","name":"{name}"{extra}}}"#)
    }

    /// Tables with a model table of `(unit, kind, thickness)` rows.
    fn tables(rows: &[(&str, &str, f64)]) -> Tables {
        let n = rows.len();
        let text = |f: fn(&(&str, &str, f64)) -> String| {
            RawColumn::Value(rows.iter().map(|r| CellValue::Text(f(r))).collect())
        };
        let number =
            |f: fn(&(&str, &str, f64)) -> f64| RawColumn::Number(rows.iter().map(f).collect());
        let normal = |r: &(&str, &str, f64)| if r.1 == "orientation" { 1.0 } else { f64::NAN };
        let columns = vec![
            text(|r| r.0.to_string()),
            text(|r| r.1.to_string()),
            RawColumn::Number((0..n).map(|i| i as f64).collect()),
            RawColumn::Number(vec![1.0; n]),
            RawColumn::Number(vec![1.0; n]),
            RawColumn::Number(rows.iter().map(|_| f64::NAN).collect()),
            RawColumn::Number(rows.iter().map(|_| f64::NAN).collect()),
            RawColumn::Number(rows.iter().map(normal).collect()),
            number(|r| r.2),
        ];
        let names = ["unit", "kind", "X", "Y", "Z", "nx", "ny", "nz", "thickness"];
        let table = RawTable {
            names: names.iter().map(|s| s.to_string()).collect(),
            columns,
        };
        BTreeMap::from([(DataTarget::Model, Arc::new(table))])
    }

    /// One `inside` row for each unit name.
    fn inside(units: &[&str]) -> Tables {
        let rows: Vec<_> = units.iter().map(|u| (*u, "inside", f64::NAN)).collect();
        tables(&rows)
    }

    /// The resolved result, or a failure of the test.
    fn ok(src: &HistoryRecipe, t: &Tables) -> Resolved {
        match resolve_history(src, t) {
            Ok(r) => r,
            Err(e) => panic!("resolve failed: {e}"),
        }
    }

    /// The `(path, reason)` of the error, or a failure of the test.
    fn err(src: &HistoryRecipe, t: &Tables) -> (String, String) {
        match resolve_history(src, t) {
            Err(ModelError::Recipe { path, reason }) => (path, reason),
            Err(e) => panic!("wrong error: {e}"),
            Ok(_) => panic!("the history was accepted"),
        }
    }

    /// Check an error: the path and the names in the reason.
    fn expect(src: &HistoryRecipe, t: &Tables, path: &str, names: &[&str]) {
        let (p, reason) = err(src, t);
        assert_eq!(p, path, "reason: {reason}");
        for name in names {
            assert!(reason.contains(name), "'{name}' is not in: {reason}");
        }
    }

    fn feature_names(r: &Resolved) -> Vec<String> {
        let features = r.recipe.model.features.as_deref().unwrap_or(&[]);
        features.iter().map(|f| f.name().to_string()).collect()
    }

    fn set_thickness(src: &mut HistoryRecipe, index: usize, value: f64) {
        match &mut src.model.history[index] {
            HistoryEvent::Unit(u) => u.thickness = Some(value),
            _ => panic!("the event is not a unit"),
        }
    }

    #[test]
    fn resolve_two_groups_from_an_erode() {
        let src = source(
            &[
                unit("a", Some(10.0), ""),
                unit("b", Some(20.0), ""),
                unconformity("u", "erode"),
                unit("c", Some(30.0), ""),
                unit("d", None, ""),
            ],
            &[],
        );
        let r = ok(&src, &inside(&["a", "b", "c", "d"]));
        let groups = &r.history.groups;
        assert_eq!(groups.len(), 2);
        let names: Vec<_> = groups[0].units.iter().map(|u| u.name.as_str()).collect();
        assert_eq!(names, ["a", "b"]);
        let names: Vec<_> = groups[1].units.iter().map(|u| u.name.as_str()).collect();
        assert_eq!(names, ["c", "d"]);
        assert_eq!(groups[0].above, Some(("u".to_string(), ContactType::Erode)));
        assert_eq!(groups[1].below, Some(("u".to_string(), ContactType::Erode)));
        assert!(groups[0].below.is_none());
        assert!(groups[1].above.is_none());
        assert_eq!(r.history.positions["u"], 2);
    }

    #[test]
    fn resolve_group_name_from_block() {
        let src = source(
            &[
                unit_group("a", Some(10.0), r#"{"name":"series"}"#),
                unit("b", None, ""),
            ],
            &[],
        );
        let r = ok(&src, &inside(&["a", "b"]));
        assert_eq!(r.history.groups[0].name, "series");
        assert_eq!(r.history.groups[0].function, "series");
    }

    #[test]
    fn resolve_group_name_from_oldest_unit() {
        let src = source(&[unit("a", Some(10.0), ""), unit("b", None, "")], &[]);
        let r = ok(&src, &inside(&["a", "b"]));
        assert_eq!(r.history.groups[0].name, "a");
    }

    #[test]
    fn resolve_group_without_feature_gets_new_foliation() {
        let src = source(&[unit_group("a", Some(10.0), r#"{"name":"series"}"#)], &[]);
        let r = ok(&src, &inside(&["a"]));
        let group = &r.history.groups[0];
        assert!(!group.declared);
        assert_eq!(group.function, "series");
        let features = r.recipe.model.features.as_deref().unwrap_or(&[]);
        let found = features.iter().find(|f| f.name() == "series");
        assert!(matches!(found, Some(Feature::Foliation(_))));
    }

    #[test]
    fn resolve_group_block_uses_declared_folded_foliation() {
        let frame = r#"{"kind":"fold_frame","name":"frame"}"#;
        let folded = r#"{"kind":"folded_foliation","name":"folded","fold_frame":"frame"}"#;
        let src = source(
            &[unit_group("a", Some(10.0), r#"{"feature":"folded"}"#)],
            &[frame, folded],
        );
        let r = ok(&src, &inside(&["a"]));
        let group = &r.history.groups[0];
        assert!(group.declared);
        assert_eq!(group.function, "folded");
        let count = feature_names(&r).iter().filter(|n| *n == "folded").count();
        assert_eq!(count, 1);
    }

    #[test]
    fn resolve_error_basement_not_first() {
        let src = source(&[unit("unit_alpha", Some(1.0), ""), basement("")], &[]);
        expect(
            &src,
            &inside(&["unit_alpha"]),
            "model.history[1]",
            &["basement"],
        );
    }

    #[test]
    fn resolve_error_duplicate_unit_name() {
        let src = source(
            &[
                unit("unit_alpha", Some(1.0), ""),
                unit("unit_beta", Some(1.0), ""),
                unit("unit_alpha", Some(1.0), ""),
            ],
            &[],
        );
        expect(
            &src,
            &inside(&["unit_alpha", "unit_beta"]),
            "model.history[2]",
            &["unit_alpha"],
        );
    }

    #[test]
    fn resolve_error_thickness_zero_negative_nan() {
        for value in [0.0, -1.0, f64::NAN] {
            let mut src = source(
                &[
                    unit("unit_alpha", Some(1.0), ""),
                    unit("bed", Some(1.0), ""),
                ],
                &[],
            );
            set_thickness(&mut src, 1, value);
            expect(
                &src,
                &inside(&["unit_alpha", "bed"]),
                "model.history[1]",
                &["bed"],
            );
        }
    }

    #[test]
    fn resolve_error_equal_ids() {
        let src = source(
            &[
                unit("unit_alpha", Some(1.0), r#""id":4"#),
                unit("unit_beta", Some(1.0), r#""id":4"#),
            ],
            &[],
        );
        expect(
            &src,
            &inside(&["unit_alpha", "unit_beta"]),
            "model.history[1]",
            &["unit_beta"],
        );
    }

    #[test]
    fn resolve_error_fault_between_units_of_one_group() {
        let src = source(
            &[
                unit("unit_alpha", Some(1.0), ""),
                fault_event("flt"),
                unit("unit_beta", Some(1.0), ""),
            ],
            &[&fault_feature("flt", "")],
        );
        expect(
            &src,
            &inside(&["unit_alpha", "unit_beta"]),
            "model.history[1]",
            &[
                "flt",
                "unit_alpha",
                "unit_beta",
                "add an unconformity between them",
                "move the event",
            ],
        );
    }

    #[test]
    fn resolve_error_two_unconformities_without_unit() {
        let src = source(
            &[
                unit("unit_alpha", Some(1.0), ""),
                unconformity("u1", "erode"),
                unconformity("u2", "erode"),
                unit("unit_beta", Some(1.0), ""),
            ],
            &[],
        );
        expect(
            &src,
            &inside(&["unit_alpha", "unit_beta"]),
            "model.history[2]",
            &["u1", "u2"],
        );
    }

    #[test]
    fn resolve_error_erode_without_group_above() {
        let src = source(
            &[
                unit("unit_alpha", Some(1.0), ""),
                unconformity("uncf_one", "erode"),
            ],
            &[],
        );
        expect(
            &src,
            &inside(&["unit_alpha"]),
            "model.history[1]",
            &["uncf_one"],
        );
    }

    #[test]
    fn resolve_error_onlap_without_group_below() {
        let src = source(
            &[
                unconformity("uncf_one", "onlap"),
                unit("unit_alpha", Some(1.0), ""),
            ],
            &[],
        );
        expect(
            &src,
            &inside(&["unit_alpha"]),
            "model.history[0]",
            &["uncf_one"],
        );
    }

    #[test]
    fn resolve_error_two_units_with_group() {
        let src = source(
            &[
                unit_group("unit_alpha", Some(1.0), "{}"),
                unit_group("unit_beta", Some(1.0), "{}"),
            ],
            &[],
        );
        expect(
            &src,
            &inside(&["unit_alpha", "unit_beta"]),
            "model.history[1]",
            &["unit_beta"],
        );
    }

    #[test]
    fn resolve_error_two_groups_name_one_feature() {
        let src = source(
            &[
                unit_group("unit_alpha", Some(1.0), r#"{"feature":"fol"}"#),
                unconformity("uncf_one", "erode"),
                unit_group("unit_beta", Some(1.0), r#"{"feature":"fol"}"#),
            ],
            &[&foliation_feature("fol", "")],
        );
        expect(
            &src,
            &inside(&["unit_alpha", "unit_beta"]),
            "model.history[2]",
            &["fol"],
        );
    }

    #[test]
    fn resolve_error_group_name_is_free_feature() {
        let src = source(
            &[unit("unit_alpha", Some(1.0), "")],
            &[&foliation_feature("unit_alpha", "")],
        );
        expect(
            &src,
            &inside(&["unit_alpha"]),
            "model.history[0]",
            &["unit_alpha"],
        );
    }

    #[test]
    fn resolve_error_group_function_with_data_source() {
        let fol = foliation_feature(
            "fol",
            r#","data_source":{"kind":"reference","path":"x.csv"}"#,
        );
        let src = source(
            &[unit_group("unit_alpha", Some(1.0), r#"{"feature":"fol"}"#)],
            &[&fol],
        );
        expect(
            &src,
            &inside(&["unit_alpha"]),
            "model.history[0]",
            &["fol", "data_source"],
        );
    }

    #[test]
    fn resolve_error_group_function_with_faults() {
        let fol = foliation_feature("fol", r#","faults":["flt"]"#);
        let src = source(
            &[
                unit_group("unit_alpha", Some(1.0), r#"{"feature":"fol"}"#),
                fault_event("flt"),
            ],
            &[&fault_feature("flt", ""), &fol],
        );
        expect(
            &src,
            &inside(&["unit_alpha"]),
            "model.history[0]",
            &["fol", "faults"],
        );
    }

    #[test]
    fn resolve_error_group_function_with_cut_by() {
        let fol = foliation_feature(
            "fol",
            r#","cut_by":[{"feature":"flt","keep":"above","value":0.0}]"#,
        );
        let src = source(
            &[
                unit_group("unit_alpha", Some(1.0), r#"{"feature":"fol"}"#),
                fault_event("flt"),
            ],
            &[&fault_feature("flt", ""), &fol],
        );
        expect(
            &src,
            &inside(&["unit_alpha"]),
            "model.history[0]",
            &["fol", "cut_by"],
        );
    }

    #[test]
    fn resolve_free_domain_fault_keeps_the_explicit_crops() {
        let domain = r#"{"kind":"domain_fault","name":"D"}"#;
        let crop =
            |keep: &str| format!(r#","cut_by":[{{"feature":"D","keep":"{keep}","value":0.0}}]"#);
        let (above, below) = (crop("above"), crop("below"));
        let (f1, f2) = (
            foliation_feature("fol1", &above),
            foliation_feature("fol2", &below),
        );
        let src = source(
            &[
                unit_group("a", Some(1.0), r#"{"feature":"fol1"}"#),
                unconformity("u", "erode"),
                unit_group("b", Some(1.0), r#"{"feature":"fol2"}"#),
            ],
            &[domain, &f1, &f2],
        );
        let r = ok(&src, &inside(&["a", "b"]));
        let find = |name: &str| {
            let features = r.recipe.model.features.as_deref().unwrap_or(&[]);
            let feature = features.iter().find(|f| f.name() == name);
            let cuts = feature.map(|f| f.cuts_and_regions().0.to_vec());
            cuts.unwrap_or_default()
        };
        let has = |name: &str, keep: Keep| {
            find(name)
                .iter()
                .any(|c| c.feature == "D" && c.keep == keep && c.value == 0.0)
        };
        assert!(has("fol1", Keep::Above));
        assert!(has("fol2", Keep::Below));
    }

    #[test]
    fn resolve_error_declared_fault_with_cut_by() {
        let cut = r#","cut_by":[{"feature":"other","keep":"above","value":0.0}]"#;
        let src = source(
            &[
                unit("unit_alpha", Some(1.0), ""),
                fault_event("flt"),
                fault_event("other"),
            ],
            &[&fault_feature("flt", cut), &fault_feature("other", "")],
        );
        expect(
            &src,
            &inside(&["unit_alpha"]),
            "model.history[1]",
            &["flt", "cut_by"],
        );
    }

    #[test]
    fn resolve_error_fault_event_for_unknown_fault() {
        let src = source(
            &[unit("unit_alpha", Some(1.0), ""), fault_event("nope")],
            &[],
        );
        expect(
            &src,
            &inside(&["unit_alpha"]),
            "model.history[1]",
            &["nope"],
        );
    }

    #[test]
    fn resolve_error_declared_fault_without_event() {
        let src = source(
            &[unit("unit_alpha", Some(1.0), "")],
            &[&fault_feature("orphan", "")],
        );
        let (path, reason) = err(&src, &inside(&["unit_alpha"]));
        assert!(path.starts_with("model."), "path: {path}");
        assert!(reason.contains("orphan"), "reason: {reason}");
    }

    #[test]
    fn resolve_ids_follow_the_maximum() {
        let src = source(
            &[
                basement(r#","id":0"#),
                unit("a", Some(1.0), r#""id":3"#),
                unit("b", Some(1.0), ""),
                unconformity("u", "erode"),
                unit("c", Some(1.0), r#""id":7"#),
                unit("d", Some(1.0), ""),
            ],
            &[],
        );
        let r = ok(&src, &inside(&["a", "b", "c", "d"]));
        let ids: Vec<i64> = r
            .history
            .groups
            .iter()
            .flat_map(|g| g.units.iter().map(|u| u.id))
            .collect();
        assert_eq!(ids, [3, 8, 7, 9]);
    }

    #[test]
    fn resolve_ids_stay_when_a_unit_is_added_below() {
        let first = source(
            &[
                basement(r#","id":0"#),
                unit("a", Some(1.0), r#""id":1"#),
                unit("b", Some(1.0), r#""id":2"#),
            ],
            &[],
        );
        let t = inside(&["a", "b", "z"]);
        let r = ok(&first, &t);
        let ids: Vec<i64> = r.history.groups[0].units.iter().map(|u| u.id).collect();
        assert_eq!(ids, [1, 2]);
        let second = source(
            &[
                basement(r#","id":0"#),
                unit("z", Some(1.0), ""),
                unit("a", Some(1.0), r#""id":1"#),
                unit("b", Some(1.0), r#""id":2"#),
            ],
            &[],
        );
        let r = ok(&second, &t);
        let ids: Vec<i64> = r.history.groups[0].units.iter().map(|u| u.id).collect();
        assert_eq!(ids, [3, 1, 2]);
    }

    /// The used thickness of the first unit of a group with observed thicknesses.
    fn observed(values: &[f64], history_value: Option<f64>) -> Option<f64> {
        let src = source(&[unit("a", history_value, ""), unit("b", None, "")], &[]);
        let mut rows: Vec<_> = values.iter().map(|v| ("a", "thickness", *v)).collect();
        rows.push(("b", "inside", f64::NAN));
        let r = ok(&src, &tables(&rows));
        r.history.groups[0].thicknesses[0]
    }

    #[test]
    fn resolve_thickness_from_history() {
        assert_eq!(observed(&[1.0, 5.0, 3.0], Some(10.0)), Some(10.0));
    }

    #[test]
    fn resolve_thickness_median_of_three() {
        assert_eq!(observed(&[1.0, 5.0, 3.0], None), Some(3.0));
    }

    #[test]
    fn resolve_thickness_median_of_even_count() {
        assert_eq!(observed(&[2.0, 10.0, 4.0, 6.0], None), Some(5.0));
    }

    #[test]
    fn resolve_thickness_median_skips_bad_values() {
        assert_eq!(observed(&[2.0, f64::NAN, -1.0, 0.0, 4.0], None), Some(3.0));
    }

    #[test]
    fn resolve_mode_values_when_thicknesses_exist() {
        let src = source(&[unit("a", Some(10.0), ""), unit("b", None, "")], &[]);
        let r = ok(&src, &inside(&["a", "b"]));
        let group = &r.history.groups[0];
        assert_eq!(group.mode, GroupMode::Values);
        assert!(!group.forced);
        assert_eq!(group.thicknesses, [Some(10.0), None]);
        assert!(group.blocked.is_none());
    }

    #[test]
    fn resolve_mode_interfaces_when_thickness_is_missing() {
        let src = source(&[unit("a", None, ""), unit("b", None, "")], &[]);
        let t = tables(&[("a", "inside", f64::NAN), ("b", "orientation", f64::NAN)]);
        let r = ok(&src, &t);
        let group = &r.history.groups[0];
        assert_eq!(group.mode, GroupMode::Interfaces);
        assert!(group.blocked.is_none());
    }

    #[test]
    fn resolve_mode_onlap_needs_thickness_of_top_unit() {
        let t = tables(&[
            ("a", "inside", f64::NAN),
            ("b", "orientation", f64::NAN),
            ("c", "inside", f64::NAN),
        ]);
        let missing = source(
            &[
                unit("a", Some(10.0), ""),
                unit("b", None, ""),
                unconformity("u", "onlap"),
                unit("c", Some(1.0), ""),
            ],
            &[],
        );
        let r = ok(&missing, &t);
        assert_eq!(r.history.groups[0].mode, GroupMode::Interfaces);
        let given = source(
            &[
                unit("a", Some(10.0), ""),
                unit("b", Some(5.0), ""),
                unconformity("u", "onlap"),
                unit("c", Some(1.0), ""),
            ],
            &[],
        );
        let r = ok(&given, &t);
        assert_eq!(r.history.groups[0].mode, GroupMode::Values);
    }

    #[test]
    fn resolve_blocked_forced_values_without_thickness() {
        let src = source(
            &[
                unit_group("lower", None, r#"{"mode":"values"}"#),
                unit("b", None, ""),
            ],
            &[],
        );
        let r = ok(&src, &inside(&["lower", "b"]));
        let group = &r.history.groups[0];
        assert_eq!(group.mode, GroupMode::Values);
        assert!(group.forced);
        let reason = group.blocked.as_deref().expect("the group is blocked");
        assert!(reason.contains("lower"), "reason: {reason}");
    }

    #[test]
    fn resolve_blocked_without_observation() {
        let src = source(&[unit("a", Some(10.0), ""), unit("b", None, "")], &[]);
        let r = ok(&src, &tables(&[]));
        assert!(r.history.groups[0].blocked.is_some());
    }

    #[test]
    fn resolve_blocked_interfaces_without_orientation() {
        let src = source(&[unit("a", None, ""), unit("b", None, "")], &[]);
        let r = ok(&src, &inside(&["a", "b"]));
        let group = &r.history.groups[0];
        assert_eq!(group.mode, GroupMode::Interfaces);
        assert!(group.blocked.is_some());
    }

    #[test]
    fn resolve_boundaries_values_mode() {
        let src = source(
            &[
                unit("a", Some(10.0), ""),
                unit("b", Some(20.0), ""),
                unit("c", None, ""),
            ],
            &[],
        );
        let r = ok(&src, &inside(&["a", "b", "c"]));
        let b = &r.history.groups[0].boundaries;
        assert_eq!(b.len(), 4);
        assert_eq!(b[..3], [0.0, 10.0, 30.0]);
        assert!(b[3].is_nan());
    }

    #[test]
    fn resolve_boundaries_use_base_value() {
        let src = source(
            &[
                unit_group("a", Some(10.0), r#"{"base_value":5.0}"#),
                unit("b", None, ""),
            ],
            &[],
        );
        let r = ok(&src, &inside(&["a", "b"]));
        let group = &r.history.groups[0];
        assert_eq!(group.base_value, 5.0);
        assert_eq!(group.boundaries[..2], [5.0, 15.0]);
        assert!(group.boundaries[2].is_nan());
    }

    #[test]
    fn resolve_boundaries_interfaces_mode_all_nan() {
        let src = source(&[unit("a", None, ""), unit("b", None, "")], &[]);
        let t = tables(&[("a", "inside", f64::NAN), ("b", "orientation", f64::NAN)]);
        let r = ok(&src, &t);
        let b = &r.history.groups[0].boundaries;
        assert_eq!(b.len(), 3);
        assert!(b.iter().all(|v| v.is_nan()));
    }

    #[test]
    fn resolve_basement_absent_event_is_on() {
        let src = source(&[unit("a", Some(1.0), "")], &[]);
        let r = ok(&src, &inside(&["a"]));
        let basement = r.history.basement.expect("the basement is on");
        assert_eq!(basement.name, "basement");
    }

    #[test]
    fn resolve_basement_disabled_is_none() {
        let src = source(
            &[basement(r#","enabled":false"#), unit("a", Some(1.0), "")],
            &[],
        );
        let r = ok(&src, &inside(&["a"]));
        assert!(r.history.basement.is_none());
    }

    // Tests of the relations that the history gives (plan D4).

    use crate::recipe::{CutEntry, Keep, UnconformityEntry, UnconformityType};

    fn cut(feature: &str, keep: Keep, value: f64) -> CutEntry {
        CutEntry {
            feature: feature.to_string(),
            keep,
            value,
        }
    }

    fn fault_acts_on(feature: &str, groups: &[&str]) -> String {
        let list: Vec<String> = groups.iter().map(|g| format!("\"{g}\"")).collect();
        format!(
            r#"{{"kind":"fault","feature":"{feature}","acts_on":[{}]}}"#,
            list.join(",")
        )
    }

    /// An erode with an optional list of the faults that it truncates.
    fn erode_truncating(name: &str, truncates: Option<&[&str]>) -> String {
        match truncates {
            None => unconformity(name, "erode"),
            Some(list) => {
                let list: Vec<String> = list.iter().map(|f| format!("\"{f}\"")).collect();
                format!(
                    r#"{{"kind":"unconformity","name":"{name}","type":"erode","truncates":[{}]}}"#,
                    list.join(",")
                )
            }
        }
    }

    /// The model of story 2. The history is:
    /// 0 a, 1 b (group G0), 2 erode E1, 3 c, 4 d (group G1), 5 fault F1, 6 fault F2,
    /// 7 onlap O1, 8 e (group G2), 9 fault F3.
    /// The base values of the groups are 0, 100 and 200. The boundaries are
    /// G0 `[0, 10, 30]`, G1 `[100, 130, 170]` and G2 `[200, 250]`.
    /// `f1_event` is the fault event of F1.
    fn story_events(f1_event: String) -> Vec<String> {
        vec![
            unit_group("a", Some(10.0), r#"{"name":"G0"}"#),
            unit("b", Some(20.0), ""),
            unconformity("E1", "erode"),
            unit_group("c", Some(30.0), r#"{"name":"G1","base_value":100.0}"#),
            unit("d", Some(40.0), ""),
            f1_event,
            fault_event("F2"),
            unconformity("O1", "onlap"),
            unit_group("e", Some(50.0), r#"{"name":"G2","base_value":200.0}"#),
            fault_event("F3"),
        ]
    }

    fn story_source(events: &[String], faults: [&str; 3], free: &[&str]) -> HistoryRecipe {
        let mut features = vec![
            fault_feature("F1", faults[0]),
            fault_feature("F2", faults[1]),
            fault_feature("F3", faults[2]),
        ];
        features.extend(free.iter().map(|f| f.to_string()));
        let refs: Vec<&str> = features.iter().map(String::as_str).collect();
        source(events, &refs)
    }

    fn story(faults: [&str; 3]) -> HistoryRecipe {
        story_source(&story_events(fault_event("F1")), faults, &[])
    }

    fn story_tables() -> Tables {
        inside(&["a", "b", "c", "d", "e"])
    }

    fn find<'a>(r: &'a Resolved, name: &str) -> &'a Feature {
        let features = r.recipe.model.features.as_deref().unwrap_or(&[]);
        match features.iter().find(|f| f.name() == name) {
            Some(f) => f,
            None => panic!("the resolved recipe has no feature '{name}'"),
        }
    }

    fn faults_of(r: &Resolved, name: &str) -> Vec<String> {
        find(r, name).faults_and_frame().0.to_vec()
    }

    fn cuts_of(r: &Resolved, name: &str) -> Vec<CutEntry> {
        find(r, name).cuts_and_regions().0.to_vec()
    }

    fn restricted(r: &Resolved) -> Vec<UnconformityEntry> {
        let mut list = r.recipe.model.unconformities.clone().unwrap_or_default();
        list.sort_by(|a, b| a.value.total_cmp(&b.value));
        list
    }

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn relations_levels_and_positions() {
        let r = ok(&story(["", "", ""]), &story_tables());
        assert_eq!(r.history.levels, [strings(&["F1", "F2"]), strings(&["F3"])]);
        let positions = &r.history.positions;
        assert_eq!(positions["E1"], 2);
        assert_eq!(positions["F1"], 5);
        assert_eq!(positions["F2"], 6);
        assert_eq!(positions["O1"], 7);
        assert_eq!(positions["F3"], 9);
    }

    #[test]
    fn relations_fault_acts_on_the_groups_before_it() {
        let r = ok(&story(["", "", ""]), &story_tables());
        // The restore order with no stated relation: the larger position first.
        assert_eq!(faults_of(&r, "G0"), strings(&["F3", "F2", "F1"]));
        assert_eq!(faults_of(&r, "G1"), strings(&["F3", "F2", "F1"]));
        assert_eq!(faults_of(&r, "G2"), strings(&["F3"]));
    }

    #[test]
    fn relations_two_faults_of_one_level_have_no_relation() {
        let r = ok(&story(["", "", ""]), &story_tables());
        for name in ["F1", "F2", "F3"] {
            assert!(faults_of(&r, name).is_empty(), "{name} has a faults list");
            assert!(cuts_of(&r, name).is_empty(), "{name} has a cut_by list");
        }
    }

    #[test]
    fn relations_acts_on_replaces_the_position() {
        let events = story_events(fault_acts_on("F1", &["G1"]));
        let r = ok(&story_source(&events, ["", "", ""], &[]), &story_tables());
        assert_eq!(faults_of(&r, "G0"), strings(&["F3", "F2"]));
        assert_eq!(faults_of(&r, "G1"), strings(&["F3", "F2", "F1"]));
        assert_eq!(faults_of(&r, "G2"), strings(&["F3"]));
    }

    #[test]
    fn relations_displaces_sets_the_restore_order() {
        // F1 is in F2.faults: F1 displaces F2, so the model restores F1 before F2.
        let r = ok(&story(["", r#","faults":["F1"]"#, ""]), &story_tables());
        assert_eq!(faults_of(&r, "G0"), strings(&["F3", "F1", "F2"]));
        assert_eq!(faults_of(&r, "G1"), strings(&["F3", "F1", "F2"]));
        assert_eq!(faults_of(&r, "G2"), strings(&["F3"]));
        assert_eq!(faults_of(&r, "F2"), strings(&["F1"]));
    }

    #[test]
    fn relations_abuts_sets_the_restore_order() {
        let abuts = r#","abuts":[{"fault":"F2","side":1}]"#;
        let r = ok(&story([abuts, "", ""]), &story_tables());
        assert_eq!(faults_of(&r, "G0"), strings(&["F3", "F1", "F2"]));
        assert_eq!(faults_of(&r, "G1"), strings(&["F3", "F1", "F2"]));
    }

    #[test]
    fn relations_splays_sets_the_restore_order() {
        let splays = r#","splays":["F2"]"#;
        let r = ok(&story([splays, "", ""]), &story_tables());
        assert_eq!(faults_of(&r, "G0"), strings(&["F3", "F1", "F2"]));
        assert_eq!(faults_of(&r, "G1"), strings(&["F3", "F1", "F2"]));
    }

    #[test]
    fn relations_abuts_an_earlier_level_is_accepted() {
        let abuts = r#","abuts":[{"fault":"F1","side":-1}]"#;
        let r = ok(&story(["", "", abuts]), &story_tables());
        assert_eq!(faults_of(&r, "G0"), strings(&["F3", "F2", "F1"]));
    }

    #[test]
    fn relations_error_cycle_of_faults() {
        let src = story([r#","faults":["F2"]"#, r#","faults":["F1"]"#, ""]);
        let (_, reason) = err(&src, &story_tables());
        assert!(reason.contains("cycle"), "reason: {reason}");
        assert!(reason.contains("F1") && reason.contains("F2"), "{reason}");
    }

    #[test]
    fn relations_error_abuts_a_later_level() {
        let abuts = r#","abuts":[{"fault":"F3","side":1}]"#;
        let (_, reason) = err(&story([abuts, "", ""]), &story_tables());
        assert!(reason.contains("F1") && reason.contains("F3"), "{reason}");
    }

    #[test]
    fn relations_error_splays_from_a_later_level() {
        let splays = r#","splays":["F3"]"#;
        let (_, reason) = err(&story(["", splays, ""]), &story_tables());
        assert!(reason.contains("F2") && reason.contains("F3"), "{reason}");
    }

    #[test]
    fn relations_error_displaces_a_fault_of_a_later_level() {
        // F1 is in level 0 and F3 is in level 1: F1 displaces F3, which is in a later level.
        let faults = r#","faults":["F1"]"#;
        let (_, reason) = err(&story(["", "", faults]), &story_tables());
        assert!(reason.contains("F1") && reason.contains("F3"), "{reason}");
        assert!(reason.contains("later level"), "{reason}");
    }

    #[test]
    fn relations_displaces_a_fault_of_the_same_level_is_accepted() {
        // F1 and F2 are in one level: no error.
        let faults = r#","faults":["F1"]"#;
        ok(&story(["", faults, ""]), &story_tables());
    }

    #[test]
    fn relations_cuts_of_the_group_functions() {
        let r = ok(&story(["", "", ""]), &story_tables());
        // G0: the erode E1 adds a cut. The onlap O1 is not directly above G0,
        // so it adds the cut of the group below it, and the walk stops.
        assert_eq!(
            cuts_of(&r, "G0"),
            [cut("G1", Keep::Below, 100.0), cut("G1", Keep::Below, 170.0)]
        );
        // G1: the onlap O1 is directly above G1. Its own restriction covers it.
        assert!(cuts_of(&r, "G1").is_empty());
        // G2: the onlap O1 is directly below G2.
        assert_eq!(cuts_of(&r, "G2"), [cut("G1", Keep::Above, 170.0)]);
    }

    #[test]
    fn relations_own_restrictions_of_the_unconformities() {
        let r = ok(&story(["", "", ""]), &story_tables());
        let entry = |value: f64, kind: UnconformityType| UnconformityEntry {
            feature: "G1".to_string(),
            kind,
            value,
        };
        assert_eq!(
            restricted(&r),
            [
                entry(100.0, UnconformityType::Erosional),
                entry(170.0, UnconformityType::Onlap)
            ]
        );
    }

    #[test]
    fn relations_no_cut_slot_when_all_values_are_known() {
        let r = ok(&story(["", "", ""]), &story_tables());
        assert!(r.slots.is_empty());
    }

    /// The model of the truncation tests. The history is:
    /// 0 a (group G0), 1 fault F1, 2 erode E1, 3 c (group G1), 4 fault F2,
    /// 5 erode E2, 6 d (group G2). The base values are 0, 100 and 200.
    fn truncation(e1: &str, e2: &str) -> HistoryRecipe {
        let events = [
            unit_group("a", Some(10.0), r#"{"name":"G0"}"#),
            fault_event("F1"),
            e1.to_string(),
            unit_group("c", Some(20.0), r#"{"name":"G1","base_value":100.0}"#),
            fault_event("F2"),
            e2.to_string(),
            unit_group("d", Some(30.0), r#"{"name":"G2","base_value":200.0}"#),
        ];
        let features = [fault_feature("F1", ""), fault_feature("F2", "")];
        let refs: Vec<&str> = features.iter().map(String::as_str).collect();
        source(&events, &refs)
    }

    fn truncation_tables() -> Tables {
        inside(&["a", "c", "d"])
    }

    #[test]
    fn relations_erode_truncates_the_older_faults() {
        let src = truncation(&erode_truncating("E1", None), &erode_truncating("E2", None));
        let r = ok(&src, &truncation_tables());
        // The nearest erode is first.
        assert_eq!(
            cuts_of(&r, "F1"),
            [cut("G1", Keep::Below, 100.0), cut("G2", Keep::Below, 200.0)]
        );
        assert_eq!(cuts_of(&r, "F2"), [cut("G2", Keep::Below, 200.0)]);
        assert_eq!(faults_of(&r, "G0"), strings(&["F2", "F1"]));
        assert_eq!(faults_of(&r, "G1"), strings(&["F2"]));
        assert!(faults_of(&r, "G2").is_empty());
    }

    #[test]
    fn relations_truncates_replaces_the_position() {
        let src = truncation(
            &erode_truncating("E1", Some(&[])),
            &erode_truncating("E2", Some(&["F2"])),
        );
        let r = ok(&src, &truncation_tables());
        assert!(cuts_of(&r, "F1").is_empty());
        assert_eq!(cuts_of(&r, "F2"), [cut("G2", Keep::Below, 200.0)]);
    }

    #[test]
    fn relations_onlap_truncates_no_fault() {
        let src = truncation(&unconformity("E1", "onlap"), &unconformity("E2", "onlap"));
        let r = ok(&src, &truncation_tables());
        assert!(cuts_of(&r, "F1").is_empty());
        assert!(cuts_of(&r, "F2").is_empty());
    }

    #[test]
    fn relations_free_feature_keeps_its_own_lists() {
        let free = foliation_feature(
            "free",
            r#","faults":["F1"],"cut_by":[{"feature":"G0","keep":"below","value":1.0}]"#,
        );
        let src = story_source(&story_events(fault_event("F1")), ["", "", ""], &[&free]);
        let r = ok(&src, &story_tables());
        assert_eq!(faults_of(&r, "free"), strings(&["F1"]));
        assert_eq!(cuts_of(&r, "free"), [cut("G0", Keep::Below, 1.0)]);
        // The group functions do not list the free feature.
        assert!(!faults_of(&r, "G0").contains(&"free".to_string()));
    }

    #[test]
    fn relations_nan_value_gives_a_cut_slot() {
        // G1 has no thickness for c, so its mode is interfaces and its boundaries are NaN.
        let events = [
            unit_group("a", Some(10.0), r#"{"name":"G0"}"#),
            fault_event("F1"),
            unconformity("E1", "erode"),
            unit_group("c", None, r#"{"name":"G1"}"#),
            unit("d", None, ""),
        ];
        let features = [fault_feature("F1", "")];
        let refs: Vec<&str> = features.iter().map(String::as_str).collect();
        let src = source(&events, &refs);
        let t = tables(&[
            ("a", "inside", f64::NAN),
            ("c", "inside", f64::NAN),
            ("d", "orientation", f64::NAN),
        ]);
        let r = ok(&src, &t);
        assert_eq!(r.history.groups[1].mode, GroupMode::Interfaces);
        let mut slots: Vec<(String, String, usize, String, usize)> = r
            .slots
            .iter()
            .map(|s| {
                let place = match s.place {
                    CutPlace::CutBy(i) => ("cut_by".to_string(), i),
                    CutPlace::Unconformity(i) => ("unconformity".to_string(), i),
                };
                (
                    s.target.clone(),
                    place.0,
                    place.1,
                    s.group.clone(),
                    s.boundary,
                )
            })
            .collect();
        slots.sort();
        let expected = |target: &str, place: &str| {
            (
                target.to_string(),
                place.to_string(),
                0,
                "G1".to_string(),
                0,
            )
        };
        assert_eq!(
            slots,
            [
                expected("F1", "cut_by"),
                expected("G0", "cut_by"),
                expected("G1", "unconformity")
            ]
        );
        let cuts = cuts_of(&r, "F1");
        assert_eq!(cuts.len(), 1);
        assert_eq!(cuts[0].feature, "G1");
        assert!(cuts[0].value.is_nan());
    }
}
