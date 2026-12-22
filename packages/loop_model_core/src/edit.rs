//! The edits of a model definition.

use std::collections::HashSet;
use std::sync::Arc;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_yaml_ng::{Mapping, Value as Yaml};

use crate::data::{CellValue, DataTarget, RawColumn, RawTable, from_inline, read_csv, to_inline};
use crate::definition::{
    Definition, file_key, fill_missing, owners, resolve, row_count, source_of, source_of_mut,
};
use crate::error::ModelError;
use crate::history::resolve::resolve_history_keeping;
use crate::history::{GroupBlock, HistoryEvent, HistorySection};
pub use crate::history_edit::HistoryEdit;
use crate::history_edit::apply_history;
use crate::impact::{Effect, history_effects};
use crate::recipe::Recipe;
use crate::recipe::{
    self, BoundingBoxEntry, CutEntry, DataSource, Feature, FoldBlock, GeometryUpdate,
    InlineDataSource, RegionEntry,
};
use crate::relations::Relationship;

/// A change of a model definition.
#[derive(Debug, Clone, PartialEq)]
// The tests and the callers build `History` with the edit as it is. The size difference is small.
#[allow(clippy::large_enum_variant)]
pub enum Edit {
    /// Change the rows of a data table.
    Data { target: DataTarget, rows: RowEdit },
    /// Set a setting of a feature. A `value` of `None` removes it.
    Setting {
        feature: String,
        block: SettingsBlock,
        key: String,
        value: Option<serde_json::Value>,
    },
    /// Replace the bounding box.
    BoundingBox(BoundingBoxEntry),
    /// Add a feature. `data` becomes its inline data source.
    AddFeature {
        entry: Box<Feature>,
        data: Option<RawTable>,
    },
    /// Remove a feature.
    RemoveFeature { name: String },
    /// Add a relationship.
    AddRelationship(Relationship),
    /// Remove a relationship.
    RemoveRelationship(Relationship),
    /// Change the history of the geological events.
    History(HistoryEdit),
    /// Change the displacement of a fault.
    FaultDisplacement { fault: String, value: f64 },
    /// Change the profile of a fault. `None` removes it.
    FaultProfile {
        fault: String,
        profile: Option<recipe::Profile>,
    },
    /// Change the number of steps of a fault. `None` removes it.
    FaultSteps { fault: String, steps: Option<i64> },
    /// Change the geometry updates of a fault. `None` removes them.
    GeometryUpdates {
        fault: String,
        updates: Option<Vec<GeometryUpdate>>,
    },
}

/// A change of the rows of a table.
#[derive(Debug, Clone, PartialEq)]
pub enum RowEdit {
    /// Set one cell.
    Set {
        row: usize,
        column: String,
        value: CellValue,
    },
    /// Add the rows of a table.
    Add(RawTable),
    /// Remove the rows with these indices.
    Remove(Vec<usize>),
}

/// The settings block of a feature.
#[derive(Debug, Clone, PartialEq)]
pub enum SettingsBlock {
    /// The settings of the feature.
    Main,
    /// The settings of the fold.
    Fold,
    /// The settings of the frame.
    Frame,
}

/// The direct effects of an edit. Each feature is in the list one time.
type Effects = Vec<(String, Effect)>;

/// Apply `edit` to `def`. Return the direct effects.
///
/// The edit changes the source and the tables. The function then resolves the history again.
/// On an error, `def` can have a part of the change. The caller must discard it.
pub(crate) fn apply(def: &mut Definition, edit: Edit) -> Result<Effects, ModelError> {
    let effects = change(def, edit)?;
    // A basement with no event keeps its id.
    let kept = def.history.basement.as_ref().map(|b| b.id);
    let resolved = resolve_history_keeping(&def.source, &def.tables, kept)?;
    def.recipe = resolved.recipe;
    def.history = resolved.history;
    def.slots = resolved.slots;
    Ok(effects)
}

/// Change the source and the tables of `def`.
fn change(def: &mut Definition, edit: Edit) -> Result<Effects, ModelError> {
    match edit {
        Edit::Data { target, rows } => edit_data(def, &target, rows),
        Edit::Setting {
            feature,
            block,
            key,
            value,
        } => edit_setting(def, &feature, block, &key, value),
        Edit::BoundingBox(entry) => {
            check_finite(&entry)?;
            def.source.model.bounding_box = entry;
            let features = def.recipe.model.features.iter().flatten();
            Ok(features
                .map(|f| (f.name().to_string(), Effect::NewSolve))
                .collect())
        }
        Edit::AddFeature { entry, data } => add_feature(def, *entry, data),
        Edit::RemoveFeature { name } => remove_feature(def, &name),
        Edit::AddRelationship(relationship) => add_relationship(def, relationship),
        Edit::RemoveRelationship(relationship) => remove_relationship(def, relationship),
        Edit::History(edit) => edit_history(def, &edit),
        Edit::FaultDisplacement { fault, value } => {
            check_finite(&value)?;
            edit_fault(def, &fault, Effect::ExtentOnly, |e| e.displacement = value)
        }
        Edit::FaultProfile { fault, profile } => {
            check_finite(&profile)?;
            edit_fault(def, &fault, Effect::ExtentOnly, |e| e.profile = profile)
        }
        Edit::FaultSteps { fault, steps } => {
            if steps.is_some_and(|n| n < 1) {
                return Err(edit_error("the steps of a fault must be 1 or more"));
            }
            edit_fault(def, &fault, Effect::ExtentOnly, |e| e.steps = steps)
        }
        Edit::GeometryUpdates { fault, updates } => {
            check_finite(&updates)?;
            edit_fault(def, &fault, Effect::NewSolve, |e| {
                e.geometry_updates = updates
            })
        }
    }
}

/// Change the entry of the fault `name` with `change`. Return the direct effect `effect`.
///
/// The change is checked on a copy first: a rejected edit leaves `def` as it was.
fn edit_fault(
    def: &mut Definition,
    name: &str,
    effect: Effect,
    change: impl FnOnce(&mut recipe::FaultEntry),
) -> Result<Effects, ModelError> {
    let Feature::Fault(entry) = feature_mut(&mut def.source.model, name)? else {
        return Err(edit_error(format!("{name} is not a fault")));
    };
    let mut changed = entry.clone();
    change(&mut changed);
    crate::instructions::profile_of(&changed)?;
    *entry = changed;
    Ok(vec![(name.to_string(), effect)])
}

/// Apply a history edit. The direct effects come from a comparison of the old and the new
/// resolved definitions.
fn edit_history(def: &mut Definition, edit: &HistoryEdit) -> Result<Effects, ModelError> {
    let old = def.clone();
    let units = apply_history(def, edit)?;
    Ok(history_effects(&old, def, &units))
}

/// Make the error of an edit.
pub(crate) fn edit_error(reason: impl Into<String>) -> ModelError {
    ModelError::Edit {
        reason: reason.into(),
    }
}

/// Return `true` if each number of `value` is finite.
fn is_finite(value: &Yaml) -> bool {
    match value {
        Yaml::Number(n) => n.as_f64().is_none_or(f64::is_finite),
        Yaml::Sequence(items) => items.iter().all(is_finite),
        Yaml::Mapping(map) => map.iter().all(|(_, v)| is_finite(v)),
        Yaml::Tagged(tagged) => is_finite(&tagged.value),
        _ => true,
    }
}

/// Serialise `item` for an edit.
fn to_yaml(item: &impl Serialize) -> Result<Yaml, ModelError> {
    serde_yaml_ng::to_value(item).map_err(|e| edit_error(e.to_string()))
}

/// Each number of `item` must be finite.
fn check_finite(item: &impl Serialize) -> Result<(), ModelError> {
    if is_finite(&to_yaml(item)?) {
        Ok(())
    } else {
        Err(edit_error("a number is not finite"))
    }
}

/// Return the declared entry of the feature `name`.
///
/// A group function that the history makes has no declared entry.
pub(crate) fn feature_mut<'a>(
    section: &'a mut HistorySection,
    name: &str,
) -> Result<&'a mut Feature, ModelError> {
    let mut features = section.features.iter_mut().flatten();
    features.find(|f| f.name() == name).ok_or_else(|| {
        edit_error(format!(
            "the feature {name} is unknown or the history makes it"
        ))
    })
}

/// Return `true` if the resolved recipe has a feature `name`.
pub(crate) fn has_feature(recipe: &Recipe, name: &str) -> bool {
    let mut features = recipe.model.features.iter().flatten();
    features.any(|f| f.name() == name)
}

/// Return the place of the data source of a unit or of the basement.
pub(crate) fn unit_slot<'a>(
    section: &'a mut HistorySection,
    name: &str,
) -> Option<&'a mut Option<DataSource>> {
    section.history.iter_mut().find_map(|event| match event {
        HistoryEvent::Unit(u) if u.name == name => Some(&mut u.data_source),
        HistoryEvent::Basement(b) if b.name.as_deref().unwrap_or("basement") == name => {
            Some(&mut b.data_source)
        }
        _ => None,
    })
}

// ---------------------------------------------------------------- data

/// Check the shape of a table and give each column the type that its name needs.
pub(crate) fn typed(table: &RawTable) -> Result<RawTable, ModelError> {
    let rows = row_count(table);
    let same_length = table.columns.iter().all(|column| match column {
        RawColumn::Number(values) => values.len() == rows,
        RawColumn::Value(values) => values.len() == rows,
    });
    if table.names.len() != table.columns.len() || !same_length {
        return Err(edit_error("the columns of the table do not agree"));
    }
    from_inline(&to_inline(table)).map_err(|e| edit_error(e.to_string()))
}

/// Set one cell of `table`.
fn set_cell(
    table: &mut RawTable,
    row: usize,
    name: &str,
    value: CellValue,
) -> Result<(), ModelError> {
    if row >= row_count(table) {
        return Err(edit_error(format!("the table has no row {row}")));
    }
    let i = table
        .names
        .iter()
        .position(|n| n == name)
        .ok_or_else(|| edit_error(format!("the table has no column {name}")))?;
    let cell = typed(&RawTable {
        names: vec![name.to_string()],
        columns: vec![RawColumn::Value(vec![value])],
    })?;
    match (table.columns.get_mut(i), cell.columns.into_iter().next()) {
        (Some(RawColumn::Number(values)), Some(RawColumn::Number(new))) => {
            values.splice(row..=row, new);
        }
        (Some(RawColumn::Value(values)), Some(RawColumn::Value(new))) => {
            values.splice(row..=row, new);
        }
        _ => return Err(edit_error(format!("wrong value for the column {name}"))),
    }
    Ok(())
}

/// Add the rows of `added` to `table`. Both must have the same column names.
fn append_rows(table: &mut RawTable, added: &RawTable) -> Result<(), ModelError> {
    let added = typed(added)?;
    let differ = || edit_error("the new rows do not have the columns of the table");
    if added.names.len() != table.names.len() {
        return Err(differ());
    }
    for (name, column) in table.names.iter().zip(&mut table.columns) {
        let i = added.names.iter().position(|n| n == name);
        match (column, i.and_then(|i| added.columns.get(i))) {
            (RawColumn::Number(values), Some(RawColumn::Number(new))) => {
                values.extend_from_slice(new);
            }
            (RawColumn::Value(values), Some(RawColumn::Value(new))) => {
                values.extend_from_slice(new);
            }
            _ => return Err(differ()),
        }
    }
    Ok(())
}

/// Remove the rows `rows` of `table`.
fn remove_rows(table: &mut RawTable, rows: &HashSet<usize>) {
    fn keep<T>(values: &mut Vec<T>, rows: &HashSet<usize>) {
        let mut row = 0;
        values.retain(|_| {
            row += 1;
            !rows.contains(&(row - 1))
        });
    }
    for column in &mut table.columns {
        match column {
            RawColumn::Number(values) => keep(values, rows),
            RawColumn::Value(values) => keep(values, rows),
        }
    }
}

/// Return the feature names in the owner column of `table`, for the rows `rows`.
fn owner_names(table: &RawTable, rows: impl IntoIterator<Item = usize>) -> HashSet<&str> {
    let column = owners(table).unwrap_or(&[]);
    rows.into_iter()
        .filter_map(|row| match column.get(row) {
            Some(CellValue::Text(name)) => Some(name.as_str()),
            _ => None,
        })
        .collect()
}

/// Return the unit names in the `unit` column of `table`, for the rows `rows`.
fn unit_names(table: &RawTable, rows: impl IntoIterator<Item = usize>) -> HashSet<&str> {
    let i = table.names.iter().position(|n| n == "unit");
    let column = match i.and_then(|i| table.columns.get(i)) {
        Some(RawColumn::Value(values)) => values.as_slice(),
        _ => &[],
    };
    rows.into_iter()
        .filter_map(|row| match column.get(row) {
            Some(CellValue::Text(name)) if !name.is_empty() => Some(name.as_str()),
            _ => None,
        })
        .collect()
}

/// Change the rows of the table of `target`.
///
/// Each target that shares the table gets the same new table.
fn edit_data(
    def: &mut Definition,
    target: &DataTarget,
    edit: RowEdit,
) -> Result<Effects, ModelError> {
    let old = def
        .tables
        .get(target)
        .cloned()
        .ok_or_else(|| edit_error(format!("there is no data table for {target:?}")))?;
    let mut table = RawTable::clone(&old);
    let count = row_count(&old);
    // The rows that change, in the old table and in the new table.
    let (before, after): (Vec<usize>, Vec<usize>) = match edit {
        RowEdit::Set { row, column, value } => {
            set_cell(&mut table, row, &column, value)?;
            (vec![row], vec![row])
        }
        RowEdit::Add(added) => {
            append_rows(&mut table, &added)?;
            (Vec::new(), (count..row_count(&table)).collect())
        }
        RowEdit::Remove(rows) => {
            if let Some(row) = rows.iter().find(|&&row| row >= count) {
                return Err(edit_error(format!("the table has no row {row}")));
            }
            remove_rows(&mut table, &rows.iter().copied().collect());
            (rows, Vec::new())
        }
    };
    let shared: Vec<DataTarget> = def
        .tables
        .iter()
        .filter(|(_, t)| Arc::ptr_eq(t, &old))
        .map(|(target, _)| target.clone())
        .collect();
    let mut changed = owner_names(&old, before.iter().copied());
    changed.extend(owner_names(&table, after.iter().copied()));
    let mut changed_units = unit_names(&old, before);
    changed_units.extend(unit_names(&table, after));
    let had = owner_names(&old, 0..count);
    let has = owner_names(&table, 0..row_count(&table));
    let mut effects = Effects::new();
    for feature in def.recipe.model.features.iter().flatten() {
        let name = feature.name();
        let own = DataTarget::Feature(name.to_string());
        let (affected, emptied) = if def.tables.contains_key(&own) {
            let affected = shared.contains(&own);
            (affected, affected && count > 0 && row_count(&table) == 0)
        } else if shared.contains(&DataTarget::Model) {
            let emptied = had.contains(name) && !has.contains(name);
            (changed.contains(name), emptied)
        } else {
            (false, false)
        };
        if emptied {
            return Err(edit_error(format!("the feature {name} would have no data")));
        }
        if affected {
            effects.push((name.to_string(), Effect::NewSolve));
        }
    }
    // A change of the rows of a unit makes a new solve of the function of its group.
    for target in &shared {
        if let DataTarget::Unit(name) = target {
            changed_units.insert(name.as_str());
        }
    }
    // The lowest group function also uses the `top` rows of the basement.
    let basement = def.history.basement.as_ref().map(|b| b.name.as_str());
    for (index, group) in def.history.groups.iter().enumerate() {
        let has_unit = group
            .units
            .iter()
            .any(|u| changed_units.contains(u.name.as_str()))
            || (index == 0 && basement.is_some_and(|name| changed_units.contains(name)));
        if has_unit && !effects.iter().any(|(name, _)| *name == group.function) {
            effects.push((group.function.clone(), Effect::NewSolve));
        }
    }
    // A change of the rows of an intrusion unit makes a new solve of its intrusion.
    for feature in def.recipe.model.features.iter().flatten() {
        let name = feature.name();
        if let Feature::Intrusion(_) = feature
            && crate::impact::intrusion_unit(def, name).is_some_and(|u| changed_units.contains(u))
            && !effects.iter().any(|(n, _)| n == name)
        {
            effects.push((name.to_string(), Effect::NewSolve));
        }
    }
    let table = Arc::new(table);
    for target in shared {
        set_table(def, target, &table)?;
    }
    Ok(effects)
}

/// Give `target` the table `table`. An inline source of the target holds the new rows.
pub(crate) fn set_table(
    def: &mut Definition,
    target: DataTarget,
    table: &Arc<RawTable>,
) -> Result<(), ModelError> {
    let section = &mut def.source.model;
    let source = match &target {
        DataTarget::Model => section.data_source.as_mut(),
        DataTarget::Feature(name) => {
            source_slot(feature_mut(section, name)?).and_then(Option::as_mut)
        }
        DataTarget::Unit(name) => unit_slot(section, name).and_then(Option::as_mut),
    };
    if let Some(DataSource::Inline(inline)) = source {
        inline.dataframe = to_inline(table);
    }
    def.tables.insert(target, table.clone());
    Ok(())
}

// ---------------------------------------------------------------- settings

/// Return `true` if `value` is null or contains a null.
///
/// `serde_json` changes a number that is not finite into null.
fn has_null(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::Null => true,
        serde_json::Value::Array(items) => items.iter().any(has_null),
        serde_json::Value::Object(map) => map.values().any(has_null),
        _ => false,
    }
}

/// Set or remove one key of a settings block.
///
/// The map is a YAML value, because it keeps a number that is not finite.
fn set_key<T: Serialize + DeserializeOwned>(
    settings: &mut Option<T>,
    key: &str,
    value: Option<serde_json::Value>,
) -> Result<(), ModelError> {
    if value.as_ref().is_some_and(has_null) {
        return Err(edit_error(format!(
            "the setting {key} is null or not finite"
        )));
    }
    let read = |map: Mapping| {
        serde_yaml_ng::from_value::<T>(Yaml::Mapping(map))
            .map_err(|e| edit_error(format!("setting {key}: {e}")))
    };
    // A null value tells if the block has the key.
    read(Mapping::from_iter([(key.into(), Yaml::Null)]))?;
    let mut map = match settings.as_ref().map(|s| to_yaml(s)).transpose()? {
        Some(Yaml::Mapping(map)) => map,
        _ => Mapping::new(),
    };
    match value {
        Some(value) => {
            map.insert(key.into(), to_yaml(&value)?);
        }
        None => {
            map.remove(key);
        }
    }
    *settings = if map.is_empty() {
        None
    } else {
        Some(read(map)?)
    };
    Ok(())
}

/// Set a setting of the feature `name`.
fn edit_setting(
    def: &mut Definition,
    name: &str,
    block: SettingsBlock,
    key: &str,
    value: Option<serde_json::Value>,
) -> Result<Effects, ModelError> {
    let group = def
        .history
        .groups
        .iter()
        .find(|g| g.function == name && !g.declared);
    if let Some(group) = group {
        if !matches!(block, SettingsBlock::Main) {
            return Err(edit_error(format!(
                "the feature {name} has no such settings block"
            )));
        }
        let names: HashSet<&str> = group.units.iter().map(|u| u.name.as_str()).collect();
        let group_name = group.name.clone();
        let mut units = def.source.model.history.iter_mut().filter_map(|e| match e {
            HistoryEvent::Unit(u) if names.contains(u.name.as_str()) => Some(u),
            _ => None,
        });
        let first = units
            .next()
            .ok_or_else(|| edit_error("the group has no unit"))?;
        let holder = match units.find(|u| u.group.is_some()) {
            Some(unit) => unit,
            None => first,
        };
        let block = holder.group.get_or_insert(GroupBlock {
            name: Some(group_name),
            feature: None,
            settings: None,
            mode: None,
            base_value: None,
            exclude: None,
        });
        set_key(&mut block.settings, key, value)?;
        return Ok(vec![(name.to_string(), Effect::NewSolve)]);
    }
    let feature = feature_mut(&mut def.source.model, name)?;
    let absent = || edit_error(format!("the feature {name} has no such settings block"));
    match block {
        SettingsBlock::Main => match feature {
            Feature::Foliation(e) => set_key(&mut e.settings, key, value)?,
            Feature::Fault(e) => set_key(&mut e.settings, key, value)?,
            Feature::DomainFault(e) => set_key(&mut e.settings, key, value)?,
            Feature::FoldFrame(e) => set_key(&mut e.settings, key, value)?,
            Feature::FoldedFoliation(e) => set_key(&mut e.settings, key, value)?,
            Feature::FoldedFoldFrame(e) => set_key(&mut e.settings, key, value)?,
            Feature::Intrusion(e) => set_key(&mut e.settings, key, value)?,
        },
        SettingsBlock::Fold => {
            let Feature::Foliation(e) = feature else {
                return Err(absent());
            };
            let fold = e.fold.as_mut().ok_or_else(absent)?;
            set_key(&mut fold.settings, key, value)?;
        }
        SettingsBlock::Frame => {
            let Feature::Foliation(e) = feature else {
                return Err(absent());
            };
            let frame = e.frame.as_mut().ok_or_else(absent)?;
            set_key(&mut frame.settings, key, value)?;
        }
    }
    Ok(vec![(name.to_string(), Effect::NewSolve)])
}

// ---------------------------------------------------------------- features

/// Return the place of the data source of a feature. A domain fault has none.
pub(crate) fn source_slot(feature: &mut Feature) -> Option<&mut Option<DataSource>> {
    match feature {
        Feature::Foliation(e) => Some(&mut e.data_source),
        Feature::Fault(e) => Some(&mut e.data_source),
        Feature::DomainFault(_) => None,
        Feature::FoldFrame(e) => Some(&mut e.data_source),
        Feature::FoldedFoliation(e) => Some(&mut e.data_source),
        Feature::FoldedFoldFrame(e) => Some(&mut e.data_source),
        Feature::Intrusion(_) => None,
    }
}

/// Return the table of a new data source, with the rules of the load.
///
/// A reference to a file that a source already uses shares its table. `def` records a table
/// that comes from the disk, so that a save does not write it again.
pub(crate) fn read_source(
    def: &mut Definition,
    source: &DataSource,
) -> Result<Arc<RawTable>, ModelError> {
    let reference = match source {
        DataSource::Inline(inline) => return Ok(Arc::new(from_inline(&inline.dataframe)?)),
        DataSource::Reference(reference) => reference,
    };
    let folder = def.folder.as_deref();
    let path = resolve(&reference.path, folder)?;
    let key = file_key(&path);
    let section = &def.source.model;
    let model = section.data_source.as_ref();
    let units = section.history.iter().filter_map(|event| match event {
        HistoryEvent::Unit(u) => u
            .data_source
            .as_ref()
            .map(|s| (DataTarget::Unit(u.name.clone()), s)),
        HistoryEvent::Basement(b) => b.data_source.as_ref().map(|s| {
            let name = b.name.clone().unwrap_or_else(|| "basement".to_string());
            (DataTarget::Unit(name), s)
        }),
        _ => None,
    });
    let features = section.features.iter().flatten();
    let loaded =
        model
            .map(|s| (DataTarget::Model, s))
            .into_iter()
            .chain(units)
            .chain(features.filter_map(|f| {
                source_of(f).map(|s| (DataTarget::Feature(f.name().to_string()), s))
            }));
    for (target, source) in loaded {
        if let DataSource::Reference(other) = source
            && file_key(&resolve(&other.path, folder)?) == key
            && let Some(table) = def.tables.get(&target)
        {
            return Ok(table.clone());
        }
    }
    let table = Arc::new(read_csv(&path)?);
    def.read.insert(key, table.clone());
    Ok(table)
}

/// Add a feature. `data` becomes its inline data source.
///
/// The feature must have data rows: in its own table, or in the model table. A domain
/// fault only needs a model table. These are the rules of the Python loader.
fn add_feature(
    def: &mut Definition,
    mut entry: Feature,
    data: Option<RawTable>,
) -> Result<Effects, ModelError> {
    let name = entry.name().to_string();
    if has_feature(&def.recipe, &name) {
        return Err(edit_error(format!(
            "the feature name {name} is already in use"
        )));
    }
    // Data cells can be NaN. Each other number of the entry must be finite.
    let mut settings = to_yaml(&entry)?;
    if let Yaml::Mapping(map) = &mut settings {
        map.remove("data_source");
    }
    if !is_finite(&settings) {
        return Err(edit_error("a number is not finite"));
    }
    if matches!(entry, Feature::Fault(_)) {
        return Err(edit_error("insert a fault event"));
    }
    if let Feature::Foliation(e) = &entry
        && e.fold.is_some()
        && e.frame.is_some()
    {
        return Err(edit_error("fold and frame are not allowed together"));
    }
    let table = match data {
        Some(data) => {
            let table = typed(&data)?;
            let slot = source_slot(&mut entry)
                .ok_or_else(|| edit_error("this kind of feature has no data"))?;
            if slot.is_some() {
                return Err(edit_error("the entry already has a data source"));
            }
            *slot = Some(DataSource::Inline(InlineDataSource {
                dataframe: to_inline(&table),
            }));
            Some(Arc::new(table))
        }
        None => {
            let table = source_of(&entry)
                .map(|source| read_source(def, source))
                .transpose()?;
            // An inline source holds a missing number as the load does.
            if let Some(table) = &table
                && let Some(DataSource::Inline(inline)) = source_of_mut(&mut entry)
            {
                fill_missing(&mut inline.dataframe, table);
            }
            table
        }
    };
    let has_data = match &table {
        Some(table) => row_count(table) > 0,
        None => def.tables.get(&DataTarget::Model).is_some_and(|model| {
            matches!(entry, Feature::DomainFault(_))
                || owner_names(model, 0..row_count(model)).contains(name.as_str())
        }),
    };
    if !has_data {
        return Err(edit_error(format!("the feature {name} has no data")));
    }
    if let Some(table) = table {
        def.tables.insert(DataTarget::Feature(name.clone()), table);
    }
    push(&mut def.source.model.features, entry);
    Ok(vec![(name, Effect::NewSolve)])
}

/// Remove a feature that no other feature uses.
///
/// A fault also loses its event. A group function gives `InUse`, because its units use it.
fn remove_feature(def: &mut Definition, name: &str) -> Result<Effects, ModelError> {
    if !has_feature(&def.recipe, name) {
        return Err(edit_error(format!("unknown feature {name}")));
    }
    if let Some(group) = def.history.groups.iter().find(|g| g.function == name) {
        return Err(ModelError::InUse {
            name: name.to_string(),
            users: group.units.iter().map(|u| u.name.clone()).collect(),
        });
    }
    let mut users: Vec<String> = Vec::new();
    for relationship in def.relationships() {
        let (target, source) = ends(&relationship);
        let derived = is_group_function(def, target);
        if source == Some(name) && target != name && !derived && !users.iter().any(|u| u == target)
        {
            users.push(target.to_string());
        }
    }
    if !users.is_empty() {
        return Err(ModelError::InUse {
            name: name.to_string(),
            users,
        });
    }
    let section = &mut def.source.model;
    if let Some(features) = &mut section.features {
        features.retain(|f| f.name() != name);
    }
    section.history.retain(|e| match e {
        HistoryEvent::Fault(f) => f.feature != name,
        HistoryEvent::DomainFault(f) => f.feature != name,
        _ => true,
    });
    let target = DataTarget::Feature(name.to_string());
    def.tables.remove(&target);
    def.written_nan.remove(&target);
    Ok(Effects::new())
}

// ---------------------------------------------------------------- relationships

/// Return the target of a relationship and the feature that the target uses.
fn ends(relationship: &Relationship) -> (&str, Option<&str>) {
    match relationship {
        Relationship::FaultActs { target, fault } => (target, Some(fault)),
        Relationship::Abut { target, entry } => (target, Some(&entry.fault)),
        Relationship::Splay { target, host } => (target, Some(host)),
        Relationship::Folds { target, frame } => (target, Some(frame)),
        Relationship::Cut { target, entry } => (target, Some(&entry.feature)),
        Relationship::Region { target, entry } => (target, entry.feature.as_deref()),
        Relationship::UnconformityBase { feature, .. } => (feature, None),
    }
}

/// Return the list of the faults that displace a feature.
fn faults_slot(feature: &mut Feature) -> &mut Option<Vec<String>> {
    match feature {
        Feature::Foliation(e) => &mut e.faults,
        Feature::Fault(e) => &mut e.faults,
        Feature::DomainFault(e) => &mut e.faults,
        Feature::FoldFrame(e) => &mut e.faults,
        Feature::FoldedFoliation(e) => &mut e.faults,
        Feature::FoldedFoldFrame(e) => &mut e.faults,
        Feature::Intrusion(e) => &mut e.faults,
    }
}

/// Return the list of the cuts of a feature.
fn cuts_slot(feature: &mut Feature) -> &mut Option<Vec<CutEntry>> {
    match feature {
        Feature::Foliation(e) => &mut e.cut_by,
        Feature::Fault(e) => &mut e.cut_by,
        Feature::DomainFault(e) => &mut e.cut_by,
        Feature::FoldFrame(e) => &mut e.cut_by,
        Feature::FoldedFoliation(e) => &mut e.cut_by,
        Feature::FoldedFoldFrame(e) => &mut e.cut_by,
        Feature::Intrusion(e) => &mut e.cut_by,
    }
}

/// Return the list of the regions of a feature. An intrusion has none.
fn regions_slot(feature: &mut Feature) -> Result<&mut Option<Vec<RegionEntry>>, ModelError> {
    match feature {
        Feature::Foliation(e) => Ok(&mut e.regions),
        Feature::Fault(e) => Ok(&mut e.regions),
        Feature::DomainFault(e) => Ok(&mut e.regions),
        Feature::FoldFrame(e) => Ok(&mut e.regions),
        Feature::FoldedFoliation(e) => Ok(&mut e.regions),
        Feature::FoldedFoldFrame(e) => Ok(&mut e.regions),
        Feature::Intrusion(e) => Err(edit_error(format!("the feature {} has no regions", e.name))),
    }
}

/// Add `item` to an optional list.
pub(crate) fn push<T>(list: &mut Option<Vec<T>>, item: T) {
    list.get_or_insert_with(Vec::new).push(item);
}

/// Remove `item` from an optional list.
fn remove_item<T: PartialEq>(list: &mut Option<Vec<T>>, item: &T) {
    if let Some(list) = list {
        list.retain(|other| other != item);
    }
}

/// Return `true` if the history makes the group function `name`.
fn is_group_function(def: &Definition, name: &str) -> bool {
    def.history.groups.iter().any(|g| g.function == name)
}

/// Return the error for a relation that the history gives.
fn history_gives() -> ModelError {
    edit_error("the history gives this relation")
}

/// Add a relationship to the entry of its target.
fn add_relationship(
    def: &mut Definition,
    relationship: Relationship,
) -> Result<Effects, ModelError> {
    let (target, source) = ends(&relationship);
    for name in std::iter::once(target).chain(source) {
        if !has_feature(&def.recipe, name) {
            return Err(edit_error(format!("unknown feature {name}")));
        }
    }
    let gives = match &relationship {
        Relationship::UnconformityBase { .. } => true,
        Relationship::FaultActs { target, .. } | Relationship::Cut { target, .. } => {
            is_group_function(def, target)
        }
        _ => false,
    };
    if gives {
        return Err(history_gives());
    }
    let present = || edit_error("the model already has this relationship");
    if def.relationships().contains(&relationship) {
        return Err(present());
    }
    let wrong_kind = || edit_error("the target cannot have this relationship");
    let new_solve = |target: String| vec![(target, Effect::NewSolve)];
    let extent = |target: String| vec![(target, Effect::ExtentOnly)];
    let section = &mut def.source.model;
    Ok(match relationship {
        Relationship::FaultActs { target, fault } => {
            push(faults_slot(feature_mut(section, &target)?), fault);
            new_solve(target)
        }
        Relationship::Abut { target, entry } => {
            let Feature::Fault(e) = feature_mut(section, &target)? else {
                return Err(wrong_kind());
            };
            // An entry with the same fault and the other side changes its side.
            match e
                .abuts
                .iter_mut()
                .flatten()
                .find(|other| other.fault == entry.fault)
            {
                Some(other) => other.side = entry.side,
                None => push(&mut e.abuts, entry),
            }
            extent(target)
        }
        Relationship::Splay { target, host } => {
            let Feature::Fault(e) = feature_mut(section, &target)? else {
                return Err(wrong_kind());
            };
            push(&mut e.splays, host);
            new_solve(target)
        }
        Relationship::Folds { target, frame } => {
            // A folded kind always has its fold frame, so only a foliation can get one.
            let Feature::Foliation(e) = feature_mut(section, &target)? else {
                return Err(wrong_kind());
            };
            // A foliation cannot have a fold and a frame together.
            if e.fold.is_some() || e.frame.is_some() {
                return Err(wrong_kind());
            }
            e.fold = Some(FoldBlock {
                fold_frame: frame,
                settings: None,
            });
            new_solve(target)
        }
        Relationship::Cut { target, entry } => {
            check_finite(&entry)?;
            push(cuts_slot(feature_mut(section, &target)?), entry);
            extent(target)
        }
        Relationship::Region { target, entry } => {
            check_finite(&entry)?;
            push(regions_slot(feature_mut(section, &target)?)?, entry);
            extent(target)
        }
        Relationship::UnconformityBase { .. } => return Err(history_gives()),
    })
}

/// Remove a relationship from the entry of its target.
fn remove_relationship(
    def: &mut Definition,
    relationship: Relationship,
) -> Result<Effects, ModelError> {
    let gives = match &relationship {
        Relationship::UnconformityBase { .. } => true,
        Relationship::FaultActs { target, .. } | Relationship::Cut { target, .. } => {
            is_group_function(def, target)
        }
        _ => false,
    };
    if gives {
        return Err(history_gives());
    }
    if !def.relationships().contains(&relationship) {
        return Err(edit_error("the model does not have this relationship"));
    }
    let new_solve = |target: String| vec![(target, Effect::NewSolve)];
    let extent = |target: String| vec![(target, Effect::ExtentOnly)];
    let section = &mut def.source.model;
    Ok(match relationship {
        Relationship::FaultActs { target, fault } => {
            remove_item(faults_slot(feature_mut(section, &target)?), &fault);
            new_solve(target)
        }
        Relationship::Abut { target, entry } => {
            if let Feature::Fault(e) = feature_mut(section, &target)? {
                remove_item(&mut e.abuts, &entry);
            }
            extent(target)
        }
        Relationship::Splay { target, host } => {
            if let Feature::Fault(e) = feature_mut(section, &target)? {
                remove_item(&mut e.splays, &host);
            }
            new_solve(target)
        }
        Relationship::Folds { target, .. } => {
            let Feature::Foliation(e) = feature_mut(section, &target)? else {
                return Err(edit_error("a folded feature must have a fold frame"));
            };
            e.fold = None;
            new_solve(target)
        }
        Relationship::Cut { target, entry } => {
            remove_item(cuts_slot(feature_mut(section, &target)?), &entry);
            extent(target)
        }
        Relationship::Region { target, entry } => {
            remove_item(regions_slot(feature_mut(section, &target)?)?, &entry);
            extent(target)
        }
        Relationship::UnconformityBase { .. } => return Err(history_gives()),
    })
}
