//! The edits of the history of a model definition.

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::data::{CellValue, DataTarget, RawColumn, RawTable, to_inline};
use crate::definition::{Definition, fill_missing};
use crate::edit::{edit_error, push, read_source, set_table, source_slot, typed};
use crate::error::ModelError;
use crate::history::resolve::{resolve_history_keeping, write_ids};
use crate::history::{GroupBlock, HistoryEvent};
use crate::recipe::{DataSource, Feature, InlineDataSource};

/// The name of the basement when the event gives none.
const BASEMENT_NAME: &str = "basement";

/// A change of the history of a model.
///
/// An event is named by its unit name, its unconformity name, its fold or intrusion name, or
/// the feature name of its fault.
#[derive(Debug, Clone, PartialEq)]
pub enum HistoryEdit {
    /// Add an event at `index`. `index` is the position in the list after the insert, and it can
    /// be the length of the list. `feature` and `data` are the declared fault of a new fault
    /// event. For a unit event, `data` is the table of the unit.
    Insert {
        index: usize,
        event: HistoryEvent,
        feature: Option<Box<Feature>>,
        data: Option<RawTable>,
    },
    /// Remove a unit, an unconformity, a placeholder or a fault. The fault is named by its
    /// feature name, and the edit also removes the declared fault.
    Remove { name: String },
    /// Move an event. `index` is in the list after the removal of the event.
    Move { name: String, index: usize },
    /// Replace an event with an event of the same kind and the same name. It can change the
    /// colour, the thickness, the type, `truncates`, `acts_on`, the group block and the
    /// basement. A new unit `id` gives `Edit`.
    Replace { name: String, event: HistoryEvent },
    /// Rename a unit. The edit also renames the `unit` cells of the tables, the key of the
    /// table of the unit and the names in each `exclude` filter.
    RenameUnit { name: String, new_name: String },
}

/// Apply `edit` to `def` and resolve the history again.
///
/// On an error, `def` does not change. The result holds the names of the units whose
/// observations change.
pub(crate) fn apply_history(
    def: &mut Definition,
    edit: &HistoryEdit,
) -> Result<BTreeSet<String>, ModelError> {
    let mut next = def.clone();
    write_group_names(&mut next);
    let changed = change(&mut next, edit)?;
    // A recipe error of the new history is an edit error.
    // A basement with no event keeps its id.
    let kept = match next.source.model.history.first() {
        Some(HistoryEvent::Basement(_)) => None,
        _ => def.history.basement.as_ref().map(|b| b.id),
    };
    let resolved =
        resolve_history_keeping(&next.source, &next.tables, kept).map_err(|e| match e {
            ModelError::Recipe { .. } => edit_error(e.to_string()),
            other => other,
        })?;
    next.recipe = resolved.recipe;
    next.history = resolved.history;
    write_ids(&mut next.source, &next.history);
    next.slots = resolved.slots;
    *def = next;
    Ok(changed)
}

/// Write the default name of each group into a group block.
///
/// The block goes on the oldest unit of each group that has no block (OP11). A later edit
/// then cannot change the name of a group.
fn write_group_names(def: &mut Definition) {
    for group in &def.history.groups {
        let mut units = def.source.model.history.iter_mut().filter_map(|e| match e {
            HistoryEvent::Unit(u) if group.units.iter().any(|g| g.name == u.name) => Some(u),
            _ => None,
        });
        let first = units.next();
        if let Some(first) = first
            && units.all(|u| u.group.is_none())
        {
            match &mut first.group {
                None => {
                    first.group = Some(GroupBlock {
                        name: Some(group.name.clone()),
                        feature: None,
                        settings: None,
                        mode: None,
                        base_value: None,
                        exclude: None,
                    });
                }
                Some(block) if block.name.is_none() => block.name = Some(group.name.clone()),
                Some(_) => {}
            }
        }
    }
}

/// The name of an event.
fn event_name(event: &HistoryEvent) -> &str {
    match event {
        HistoryEvent::Basement(b) => b.name.as_deref().unwrap_or(BASEMENT_NAME),
        HistoryEvent::Unit(u) => &u.name,
        HistoryEvent::Unconformity(u) => &u.name,
        HistoryEvent::Fault(f) => &f.feature,
        HistoryEvent::DomainFault(f) => &f.feature,
        HistoryEvent::Fold(f) => &f.name,
        HistoryEvent::Intrusion(i) => &i.name,
    }
}

/// The index of the event `name`.
fn find(def: &Definition, name: &str) -> Result<usize, ModelError> {
    let history = &def.source.model.history;
    history
        .iter()
        .position(|e| event_name(e) == name)
        .ok_or_else(|| edit_error(format!("the history has no event {name}")))
}

/// The place of the data source of a unit event or a basement event, and its name.
fn unit_source(event: &mut HistoryEvent) -> Option<(String, &mut Option<DataSource>)> {
    match event {
        HistoryEvent::Unit(u) => Some((u.name.clone(), &mut u.data_source)),
        HistoryEvent::Basement(b) => {
            let name = b.name.clone().unwrap_or_else(|| BASEMENT_NAME.to_string());
            Some((name, &mut b.data_source))
        }
        _ => None,
    }
}

/// Read the table of a new source. An inline source holds a missing number as the load does.
fn load_source(def: &mut Definition, source: &mut DataSource) -> Result<Arc<RawTable>, ModelError> {
    let table = read_source(def, source)?;
    if let DataSource::Inline(inline) = source {
        fill_missing(&mut inline.dataframe, &table);
    }
    Ok(table)
}

/// Give a source to `slot`. `data` is an inline table. Then read the table of the source.
fn read_slot(
    def: &mut Definition,
    slot: &mut Option<DataSource>,
    data: Option<RawTable>,
) -> Result<Option<Arc<RawTable>>, ModelError> {
    if let Some(data) = data {
        if slot.is_some() {
            return Err(edit_error("the entry already has a data source"));
        }
        let table = typed(&data)?;
        *slot = Some(DataSource::Inline(InlineDataSource {
            dataframe: to_inline(&table),
        }));
        return Ok(Some(Arc::new(table)));
    }
    slot.as_mut().map(|s| load_source(def, s)).transpose()
}

/// Change the source and the tables of `def`. Return the names of the changed units.
fn change(def: &mut Definition, edit: &HistoryEdit) -> Result<BTreeSet<String>, ModelError> {
    match edit {
        HistoryEdit::Insert {
            index,
            event,
            feature,
            data,
        } => insert(def, *index, event.clone(), feature.as_deref(), data.clone()),
        HistoryEdit::Remove { name } => remove(def, name),
        HistoryEdit::Move { name, index } => {
            let history = &mut def.source.model.history;
            let from = find_in(history, name)?;
            let event = history.remove(from);
            if *index > history.len() {
                return Err(edit_error(format!("the history has no place {index}")));
            }
            history.insert(*index, event);
            Ok(BTreeSet::new())
        }
        HistoryEdit::Replace { name, event } => replace(def, name, event.clone()),
        HistoryEdit::RenameUnit { name, new_name } => rename(def, name, new_name),
    }
}

/// The index of the event `name` in a list of events.
fn find_in(history: &[HistoryEvent], name: &str) -> Result<usize, ModelError> {
    history
        .iter()
        .position(|e| event_name(e) == name)
        .ok_or_else(|| edit_error(format!("the history has no event {name}")))
}

/// Add an event.
fn insert(
    def: &mut Definition,
    index: usize,
    mut event: HistoryEvent,
    feature: Option<&Feature>,
    data: Option<RawTable>,
) -> Result<BTreeSet<String>, ModelError> {
    if index > def.source.model.history.len() {
        return Err(edit_error(format!("the history has no place {index}")));
    }
    let mut changed = BTreeSet::new();
    match &mut event {
        HistoryEvent::Fault(fault) => {
            let Some(entry) = feature else {
                return Err(edit_error("a fault event needs its declared fault"));
            };
            let mut entry = entry.clone();
            let name = entry.name().to_string();
            if !matches!(entry, Feature::Fault(_)) || name != fault.feature {
                return Err(edit_error(
                    "the declared feature must be a fault with the name of the event",
                ));
            }
            let declared = def.source.model.features.iter().flatten();
            if declared.into_iter().any(|f| f.name() == name) {
                return Err(edit_error(format!(
                    "the feature name {name} is already in use"
                )));
            }
            let slot = source_slot(&mut entry)
                .ok_or_else(|| edit_error("this kind of feature has no data"))?;
            let mut slot = std::mem::take(slot);
            let table = read_slot(def, &mut slot, data)?;
            if let Some(slot_entry) = source_slot(&mut entry) {
                *slot_entry = slot;
            }
            if let Some(table) = table {
                def.tables.insert(DataTarget::Feature(name), table);
            }
            push(&mut def.source.model.features, entry);
        }
        HistoryEvent::Basement(_) | HistoryEvent::Unit(_) => {
            if feature.is_some() {
                return Err(edit_error("only a fault event has a declared feature"));
            }
            let Some((name, slot)) = unit_source(&mut event) else {
                return Err(edit_error("the event has no data"));
            };
            let mut taken = std::mem::take(slot);
            let table = read_slot(def, &mut taken, data)?;
            if let Some((_, slot)) = unit_source(&mut event) {
                *slot = taken;
            }
            if let Some(table) = table {
                def.tables.insert(DataTarget::Unit(name.clone()), table);
            }
            changed.insert(name);
        }
        _ => {
            if feature.is_some() || data.is_some() {
                return Err(edit_error("this event has no feature and no data"));
            }
        }
    }
    def.source.model.history.insert(index, event);
    Ok(changed)
}

/// Remove an event.
fn remove(def: &mut Definition, name: &str) -> Result<BTreeSet<String>, ModelError> {
    let at = find(def, name)?;
    let mut changed = BTreeSet::new();
    match &def.source.model.history[at] {
        HistoryEvent::Basement(_) => return Err(edit_error("the basement cannot be removed")),
        HistoryEvent::Unit(_) => {
            move_block(def, at, name);
            changed.insert(name.to_string());
            let target = DataTarget::Unit(name.to_string());
            def.tables.remove(&target);
            def.written_nan.remove(&target);
        }
        HistoryEvent::Unconformity(_) => join_groups(def, at),
        HistoryEvent::Fault(_) | HistoryEvent::DomainFault(_) => {
            let section = &mut def.source.model;
            if let Some(features) = &mut section.features {
                features.retain(|f| f.name() != name);
            }
            let target = DataTarget::Feature(name.to_string());
            def.tables.remove(&target);
            def.written_nan.remove(&target);
        }
        HistoryEvent::Fold(_) | HistoryEvent::Intrusion(_) => {}
    }
    def.source.model.history.remove(at);
    Ok(changed)
}

/// Give the group block of the unit at `at` to the next unit of its group.
///
/// The call comes before the removal of the unit.
fn move_block(def: &mut Definition, at: usize, name: &str) {
    let Some(group) = def
        .history
        .groups
        .iter()
        .find(|g| g.units.iter().any(|u| u.name == name))
    else {
        return;
    };
    let names: Vec<&str> = group.units.iter().map(|u| u.name.as_str()).collect();
    let history = &mut def.source.model.history;
    let block = match &mut history[at] {
        HistoryEvent::Unit(u) => u.group.take(),
        _ => None,
    };
    let Some(block) = block else {
        return;
    };
    let next = history.iter_mut().skip(at + 1).find_map(|e| match e {
        HistoryEvent::Unit(u) if names.contains(&u.name.as_str()) => Some(u),
        _ => None,
    });
    if let Some(next) = next {
        next.group = Some(block);
    } else if let HistoryEvent::Unit(u) = &mut history[at] {
        // The group has no other unit. The block goes with the unit.
        u.group = Some(block);
    }
}

/// Prepare the removal of the unconformity at `at`.
///
/// When the unconformity joins two groups, the block of the older group stays and the block
/// of the younger group goes.
fn join_groups(def: &mut Definition, at: usize) {
    let history = &mut def.source.model.history;
    let before = history[..at]
        .iter()
        .any(|e| matches!(e, HistoryEvent::Unit(_)));
    if !before {
        return;
    }
    // The search stops at the next unconformity: a unit after it starts its own group.
    let next = history
        .iter_mut()
        .skip(at + 1)
        .take_while(|e| !matches!(e, HistoryEvent::Unconformity(_)))
        .find_map(|e| match e {
            HistoryEvent::Unit(u) => Some(u),
            _ => None,
        });
    if let Some(next) = next {
        next.group = None;
    }
}

/// The id of the unit `name` in the resolved history.
fn resolved_id(def: &Definition, name: &str) -> Option<i64> {
    let basement = def.history.basement.iter();
    let units = def.history.groups.iter().flat_map(|g| &g.units);
    basement.chain(units).find(|u| u.name == name).map(|u| u.id)
}

/// Replace an event.
fn replace(
    def: &mut Definition,
    name: &str,
    mut event: HistoryEvent,
) -> Result<BTreeSet<String>, ModelError> {
    let at = find(def, name)?;
    let old = def.source.model.history[at].clone();
    if std::mem::discriminant(&old) != std::mem::discriminant(&event) {
        return Err(edit_error("a replace cannot change the kind of the event"));
    }
    if event_name(&event) != name {
        return Err(edit_error("a replace cannot change the name of the event"));
    }
    let old_id = match &old {
        HistoryEvent::Basement(b) => b.id,
        HistoryEvent::Unit(u) => u.id,
        _ => None,
    };
    // A new event with no id keeps the id of the old event.
    match &mut event {
        HistoryEvent::Basement(b) if b.id.is_none() => b.id = old_id,
        HistoryEvent::Unit(u) if u.id.is_none() => u.id = old_id,
        _ => {}
    }
    let new_id = match &event {
        HistoryEvent::Basement(b) => b.id,
        HistoryEvent::Unit(u) => u.id,
        _ => None,
    };
    if new_id != old_id && new_id != resolved_id(def, name) {
        return Err(edit_error("a replace cannot change the id of a unit"));
    }
    let mut changed = BTreeSet::new();
    let old_source = unit_source(&mut old.clone()).and_then(|(_, s)| s.clone());
    if let Some((unit, slot)) = unit_source(&mut event)
        && *slot != old_source
    {
        let mut taken = std::mem::take(slot);
        let table = match &mut taken {
            Some(source) => Some(load_source(def, source)?),
            None => None,
        };
        if let Some((_, slot)) = unit_source(&mut event) {
            *slot = taken;
        }
        let target = DataTarget::Unit(unit.clone());
        def.tables.remove(&target);
        if let Some(table) = table {
            def.tables.insert(target, table);
        }
        changed.insert(unit);
    }
    def.source.model.history[at] = event;
    Ok(changed)
}

/// Change a name in a list of names.
fn rename_in(names: &mut Option<Vec<String>>, name: &str, new_name: &str) {
    for item in names.iter_mut().flatten() {
        if item == name {
            *item = new_name.to_string();
        }
    }
}

/// Rename a unit.
fn rename(
    def: &mut Definition,
    name: &str,
    new_name: &str,
) -> Result<BTreeSet<String>, ModelError> {
    let at = find(def, name)?;
    if !matches!(
        def.source.model.history[at],
        HistoryEvent::Unit(_) | HistoryEvent::Basement(_)
    ) {
        return Err(edit_error(format!("{name} is not a unit")));
    }
    let used = def.source.model.history.iter().any(|e| {
        event_name(e) == new_name
            || matches!(e, HistoryEvent::Basement(_)) && new_name == BASEMENT_NAME
    });
    let declared = def.source.model.features.iter().flatten();
    if used
        || new_name.is_empty()
        || new_name == BASEMENT_NAME
        || declared.into_iter().any(|f| f.name() == new_name)
    {
        return Err(edit_error(format!("the name {new_name} is already in use")));
    }
    match &mut def.source.model.history[at] {
        HistoryEvent::Unit(u) => u.name = new_name.to_string(),
        HistoryEvent::Basement(b) => b.name = Some(new_name.to_string()),
        _ => {}
    }
    let old_target = DataTarget::Unit(name.to_string());
    let new_target = DataTarget::Unit(new_name.to_string());
    if let Some(table) = def.tables.remove(&old_target) {
        def.tables.insert(new_target.clone(), table);
    }
    if def.written_nan.remove(&old_target) {
        def.written_nan.insert(new_target);
    }
    for event in &mut def.source.model.history {
        let HistoryEvent::Unit(u) = event else {
            continue;
        };
        let Some(filter) = u.group.as_mut().and_then(|g| g.exclude.as_mut()) else {
            continue;
        };
        rename_in(&mut filter.units, name, new_name);
        for row in filter.rows.iter_mut().flatten() {
            if row.unit.as_deref() == Some(name) {
                row.unit = Some(new_name.to_string());
            }
        }
    }
    rename_cells(def, name, new_name)?;
    Ok(BTreeSet::new())
}

/// Rename the `unit` cells of the tables.
fn rename_cells(def: &mut Definition, name: &str, new_name: &str) -> Result<(), ModelError> {
    let targets: Vec<DataTarget> = def.tables.keys().cloned().collect();
    for target in targets {
        let Some(old) = def.tables.get(&target).cloned() else {
            continue;
        };
        let Some(i) = old.names.iter().position(|n| n == "unit") else {
            continue;
        };
        let has_name = match old.columns.get(i) {
            Some(RawColumn::Value(values)) => values
                .iter()
                .any(|c| matches!(c, CellValue::Text(t) if t == name)),
            _ => false,
        };
        if !has_name {
            continue;
        }
        let mut table = RawTable::clone(&old);
        if let Some(RawColumn::Value(values)) = table.columns.get_mut(i) {
            for cell in values {
                if matches!(cell, CellValue::Text(t) if t == name) {
                    *cell = CellValue::Text(new_name.to_string());
                }
            }
        }
        let table = Arc::new(table);
        let shared: Vec<DataTarget> = def
            .tables
            .iter()
            .filter(|(_, t)| Arc::ptr_eq(t, &old))
            .map(|(target, _)| target.clone())
            .collect();
        for target in shared {
            set_table(def, target, &table)?;
        }
    }
    Ok(())
}
