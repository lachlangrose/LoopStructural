//! The edits of a model definition.

use std::collections::{BTreeMap, HashSet};
use std::hash::{BuildHasher, Hasher, RandomState};
use std::sync::Arc;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_yaml_ng::{Mapping, Value as Yaml};

use crate::data::{CellValue, DataTarget, RawColumn, RawTable, from_inline, read_csv, to_inline};
use crate::definition::{
    Definition, file_key, fill_missing, owners, resolve, row_count, source_of, source_of_mut,
};
use crate::error::ModelError;
use crate::impact::Effect;
use crate::recipe::{
    self, BoundingBoxEntry, ColumnElement, ColumnEntry, CutEntry, DataSource, Feature, FoldBlock,
    GeometryUpdate, InlineDataSource, Recipe, RegionEntry, UnconformityEntry, UnconformityType,
    UnitEntry,
};
use crate::relations::Relationship;

/// A change of a model definition.
#[derive(Debug, Clone, PartialEq)]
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
    /// Change the value and the type of an unconformity.
    SetUnconformity {
        feature: String,
        value: f64,
        new_value: f64,
        kind: UnconformityType,
    },
    /// Change the stratigraphic column.
    Column(ColumnEdit),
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

/// A change of the stratigraphic column.
#[derive(Debug, Clone, PartialEq)]
pub enum ColumnEdit {
    /// Insert an element at `index`.
    Insert {
        index: usize,
        element: ColumnElement,
    },
    /// Remove an element.
    Remove { uuid: String },
    /// Replace an element.
    Replace {
        uuid: String,
        element: ColumnElement,
    },
    /// Set the foliation of the group of a unit.
    MapGroup {
        unit_uuid: String,
        feature: Option<String>,
    },
}

/// The direct effects of an edit. Each feature is in the list one time.
type Effects = Vec<(String, Effect)>;

/// Apply `edit` to `def`. Return the direct effects.
///
/// On an error, `def` can have a part of the change. The caller must discard it.
pub(crate) fn apply(def: &mut Definition, edit: Edit) -> Result<Effects, ModelError> {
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
            def.recipe.model.bounding_box = entry;
            let features = def.recipe.model.features.iter().flatten();
            Ok(features
                .map(|f| (f.name().to_string(), Effect::NewSolve))
                .collect())
        }
        Edit::AddFeature { entry, data } => add_feature(def, *entry, data),
        Edit::RemoveFeature { name } => remove_feature(def, &name),
        Edit::AddRelationship(relationship) => add_relationship(def, relationship),
        Edit::RemoveRelationship(relationship) => remove_relationship(def, relationship),
        Edit::SetUnconformity {
            feature,
            value,
            new_value,
            kind,
        } => set_unconformity(def, &feature, value, new_value, kind),
        Edit::Column(change) => edit_column(def, change),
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
    let Feature::Fault(entry) = feature_mut(&mut def.recipe, name)? else {
        return Err(edit_error(format!("{name} is not a fault")));
    };
    let mut changed = entry.clone();
    change(&mut changed);
    crate::instructions::profile_of(&changed)?;
    *entry = changed;
    Ok(vec![(name.to_string(), effect)])
}

/// Make the error of an edit.
fn edit_error(reason: impl Into<String>) -> ModelError {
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

/// Return the entry of the feature `name`.
fn feature_mut<'a>(recipe: &'a mut Recipe, name: &str) -> Result<&'a mut Feature, ModelError> {
    let mut features = recipe.model.features.iter_mut().flatten();
    features
        .find(|f| f.name() == name)
        .ok_or_else(|| edit_error(format!("unknown feature {name}")))
}

/// Return `true` if the recipe has a feature `name`.
fn has_feature(recipe: &Recipe, name: &str) -> bool {
    let mut features = recipe.model.features.iter().flatten();
    features.any(|f| f.name() == name)
}

// ---------------------------------------------------------------- data

/// Check the shape of a table and give each column the type that its name needs.
fn typed(table: &RawTable) -> Result<RawTable, ModelError> {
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
    let mut changed = owner_names(&old, before);
    changed.extend(owner_names(&table, after));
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
    let table = Arc::new(table);
    for target in shared {
        let source = match &target {
            DataTarget::Model => def.recipe.model.data_source.as_mut(),
            DataTarget::Feature(name) => {
                source_slot(feature_mut(&mut def.recipe, name)?).and_then(Option::as_mut)
            }
        };
        if let Some(DataSource::Inline(inline)) = source {
            inline.dataframe = to_inline(&table);
        }
        def.tables.insert(target, table.clone());
    }
    Ok(effects)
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
    let feature = feature_mut(&mut def.recipe, name)?;
    let absent = || edit_error(format!("the feature {name} has no such settings block"));
    match block {
        SettingsBlock::Main => match feature {
            Feature::Foliation(e) => set_key(&mut e.settings, key, value)?,
            Feature::Fault(e) => set_key(&mut e.settings, key, value)?,
            Feature::DomainFault(e) => set_key(&mut e.settings, key, value)?,
            Feature::FoldFrame(e) => set_key(&mut e.settings, key, value)?,
            Feature::FoldedFoliation(e) => set_key(&mut e.settings, key, value)?,
            Feature::FoldedFoldFrame(e) => set_key(&mut e.settings, key, value)?,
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
fn source_slot(feature: &mut Feature) -> Option<&mut Option<DataSource>> {
    match feature {
        Feature::Foliation(e) => Some(&mut e.data_source),
        Feature::Fault(e) => Some(&mut e.data_source),
        Feature::DomainFault(_) => None,
        Feature::FoldFrame(e) => Some(&mut e.data_source),
        Feature::FoldedFoliation(e) => Some(&mut e.data_source),
        Feature::FoldedFoldFrame(e) => Some(&mut e.data_source),
    }
}

/// Return the table of a new data source, with the rules of the load.
///
/// A reference to a file that a source already uses shares its table. `def` records a table
/// that comes from the disk, so that a save does not write it again.
fn read_source(def: &mut Definition, source: &DataSource) -> Result<Arc<RawTable>, ModelError> {
    let reference = match source {
        DataSource::Inline(inline) => return Ok(Arc::new(from_inline(&inline.dataframe)?)),
        DataSource::Reference(reference) => reference,
    };
    let folder = def.folder.as_deref();
    let path = resolve(&reference.path, folder)?;
    let key = file_key(&path);
    let model = def.recipe.model.data_source.as_ref();
    let features = def.recipe.model.features.iter().flatten();
    let loaded = model.map(|s| (DataTarget::Model, s)).into_iter().chain(
        features
            .filter_map(|f| source_of(f).map(|s| (DataTarget::Feature(f.name().to_string()), s))),
    );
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
    push(&mut def.recipe.model.features, entry);
    Ok(vec![(name, Effect::NewSolve)])
}

/// Remove a feature that no other feature uses. The group mapping does not change.
fn remove_feature(def: &mut Definition, name: &str) -> Result<Effects, ModelError> {
    if !has_feature(&def.recipe, name) {
        return Err(edit_error(format!("unknown feature {name}")));
    }
    let mut users: Vec<String> = Vec::new();
    for relationship in def.relationships() {
        let (target, source) = ends(&relationship);
        if source == Some(name) && target != name && !users.iter().any(|u| u == target) {
            users.push(target.to_string());
        }
    }
    if !users.is_empty() {
        return Err(ModelError::InUse {
            name: name.to_string(),
            users,
        });
    }
    let model = &mut def.recipe.model;
    if let Some(features) = &mut model.features {
        features.retain(|f| f.name() != name);
    }
    if let Some(list) = &mut model.unconformities {
        list.retain(|u| u.feature != name);
    }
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
    }
}

/// Return the list of the regions of a feature.
fn regions_slot(feature: &mut Feature) -> &mut Option<Vec<RegionEntry>> {
    match feature {
        Feature::Foliation(e) => &mut e.regions,
        Feature::Fault(e) => &mut e.regions,
        Feature::DomainFault(e) => &mut e.regions,
        Feature::FoldFrame(e) => &mut e.regions,
        Feature::FoldedFoliation(e) => &mut e.regions,
        Feature::FoldedFoldFrame(e) => &mut e.regions,
    }
}

/// Add `item` to an optional list.
fn push<T>(list: &mut Option<Vec<T>>, item: T) {
    list.get_or_insert_with(Vec::new).push(item);
}

/// Remove `item` from an optional list.
fn remove_item<T: PartialEq>(list: &mut Option<Vec<T>>, item: &T) {
    if let Some(list) = list {
        list.retain(|other| other != item);
    }
}

/// Return the effects of a change of the unconformity of `base` at `value`: the base and
/// each feature that has a cut with this base and value.
fn unconformity_effects(def: &Definition, base: &str, value: f64) -> Effects {
    let features = def.recipe.model.features.iter().flatten();
    let targets = features
        .filter(|f| {
            let (cuts, _) = f.cuts_and_regions();
            cuts.iter().any(|c| c.feature == base && c.value == value)
        })
        .map(Feature::name)
        .filter(|name| *name != base);
    std::iter::once(base)
        .chain(targets)
        .map(|name| (name.to_string(), Effect::ExtentOnly))
        .collect()
}

/// Return `true` if the list of unconformities has the base `feature` at `value`.
fn is_listed(recipe: &Recipe, feature: &str, value: f64) -> bool {
    let mut list = recipe.model.unconformities.iter().flatten();
    list.any(|u| u.feature == feature && u.value == value)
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
    let present = || edit_error("the model already has this relationship");
    if def.relationships().contains(&relationship) {
        return Err(present());
    }
    let wrong_kind = || edit_error("the target cannot have this relationship");
    let new_solve = |target: String| vec![(target, Effect::NewSolve)];
    let extent = |target: String| vec![(target, Effect::ExtentOnly)];
    let recipe = &mut def.recipe;
    Ok(match relationship {
        Relationship::FaultActs { target, fault } => {
            push(faults_slot(feature_mut(recipe, &target)?), fault);
            new_solve(target)
        }
        Relationship::Abut { target, entry } => {
            let Feature::Fault(e) = feature_mut(recipe, &target)? else {
                return Err(wrong_kind());
            };
            push(&mut e.abuts, entry);
            new_solve(target)
        }
        Relationship::Splay { target, host } => {
            let Feature::Fault(e) = feature_mut(recipe, &target)? else {
                return Err(wrong_kind());
            };
            push(&mut e.splays, host);
            new_solve(target)
        }
        Relationship::Folds { target, frame } => {
            // A folded kind always has its fold frame, so only a foliation can get one.
            let Feature::Foliation(e) = feature_mut(recipe, &target)? else {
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
            push(cuts_slot(feature_mut(recipe, &target)?), entry);
            extent(target)
        }
        Relationship::Region { target, entry } => {
            check_finite(&entry)?;
            push(regions_slot(feature_mut(recipe, &target)?), entry);
            extent(target)
        }
        Relationship::UnconformityBase {
            feature,
            value,
            kind,
        } => {
            check_finite(&value)?;
            if is_listed(recipe, &feature, value) {
                return Err(present());
            }
            let entry = UnconformityEntry {
                feature: feature.clone(),
                kind,
                value,
            };
            push(&mut recipe.model.unconformities, entry);
            unconformity_effects(def, &feature, value)
        }
    })
}

/// Remove a relationship from the entry of its target.
fn remove_relationship(
    def: &mut Definition,
    relationship: Relationship,
) -> Result<Effects, ModelError> {
    if !def.relationships().contains(&relationship) {
        return Err(edit_error("the model does not have this relationship"));
    }
    let new_solve = |target: String| vec![(target, Effect::NewSolve)];
    let extent = |target: String| vec![(target, Effect::ExtentOnly)];
    let recipe = &mut def.recipe;
    Ok(match relationship {
        Relationship::FaultActs { target, fault } => {
            remove_item(faults_slot(feature_mut(recipe, &target)?), &fault);
            new_solve(target)
        }
        Relationship::Abut { target, entry } => {
            if let Feature::Fault(e) = feature_mut(recipe, &target)? {
                remove_item(&mut e.abuts, &entry);
            }
            new_solve(target)
        }
        Relationship::Splay { target, host } => {
            if let Feature::Fault(e) = feature_mut(recipe, &target)? {
                remove_item(&mut e.splays, &host);
            }
            new_solve(target)
        }
        Relationship::Folds { target, .. } => {
            let Feature::Foliation(e) = feature_mut(recipe, &target)? else {
                return Err(edit_error("a folded feature must have a fold frame"));
            };
            e.fold = None;
            new_solve(target)
        }
        Relationship::Cut { target, entry } => {
            remove_item(cuts_slot(feature_mut(recipe, &target)?), &entry);
            extent(target)
        }
        Relationship::Region { target, entry } => {
            remove_item(regions_slot(feature_mut(recipe, &target)?), &entry);
            extent(target)
        }
        Relationship::UnconformityBase {
            feature,
            value,
            kind,
        } => {
            let entry = UnconformityEntry {
                feature: feature.clone(),
                kind,
                value,
            };
            remove_item(&mut recipe.model.unconformities, &entry);
            unconformity_effects(def, &feature, value)
        }
    })
}

/// Change a listed unconformity and each cut that has its base and value.
fn set_unconformity(
    def: &mut Definition,
    feature: &str,
    value: f64,
    new_value: f64,
    kind: UnconformityType,
) -> Result<Effects, ModelError> {
    check_finite(&new_value)?;
    if !is_listed(&def.recipe, feature, value) {
        return Err(edit_error(format!(
            "there is no unconformity of {feature} at {value}"
        )));
    }
    if new_value != value && is_listed(&def.recipe, feature, new_value) {
        return Err(edit_error(format!(
            "there is already an unconformity of {feature} at {new_value}"
        )));
    }
    // Find the targets before the cuts get the new value.
    let effects = unconformity_effects(def, feature, value);
    let model = &mut def.recipe.model;
    for u in model.unconformities.iter_mut().flatten() {
        if u.feature == feature && u.value == value {
            (u.value, u.kind) = (new_value, kind);
        }
    }
    for target in model.features.iter_mut().flatten() {
        for cut in cuts_slot(target).iter_mut().flatten() {
            if cut.feature == feature && cut.value == value {
                cut.value = new_value;
            }
        }
    }
    Ok(effects)
}

// ---------------------------------------------------------------- column

/// Return the groups of a column, with the rule of `get_groups` of Python.
///
/// The key of a group is `Group_<i>`. The groups and their units are in the order from
/// the top. A marker closes a group that has units.
pub(crate) fn column_group_units(column: &ColumnEntry) -> Vec<(String, Vec<&UnitEntry>)> {
    let parts = column
        .elements
        .split(|e| matches!(e, ColumnElement::Unconformity(_)));
    parts
        .rev()
        .map(|part| part.iter().rev().filter_map(as_unit).collect::<Vec<_>>())
        .filter(|units| !units.is_empty())
        .enumerate()
        .map(|(i, units)| (format!("Group_{i}"), units))
        .collect()
}

/// Return the unit of an element. A marker has none.
fn as_unit(element: &ColumnElement) -> Option<&UnitEntry> {
    match element {
        ColumnElement::Unit(unit) => Some(unit),
        ColumnElement::Unconformity(_) => None,
    }
}

/// Return the groups of a column with the element index of each unit, from the top.
fn group_rows(column: &ColumnEntry) -> Vec<(String, Vec<usize>)> {
    let row = |unit: &UnitEntry| {
        let mut elements = column.elements.iter();
        elements.position(|e| as_unit(e).is_some_and(|other| std::ptr::eq(other, unit)))
    };
    column_group_units(column)
        .into_iter()
        .map(|(key, units)| (key, units.into_iter().filter_map(row).collect()))
        .collect()
}

/// Return the group mapping of `new`, a changed copy of `old`.
///
/// `origin` gives the index in `old` of each element of `new`. A new element has none.
/// The foliation of a group goes with its oldest unit that stays. A new group takes the
/// foliation that goes with its oldest unit that was in `old`. Thus, after a split the
/// oldest part keeps the foliation, and after a join the older group wins.
fn remap(
    old: &ColumnEntry,
    new: &ColumnEntry,
    origin: &[Option<usize>],
) -> BTreeMap<String, String> {
    let is_unit = |column: &ColumnEntry, row: usize| {
        let element = column.elements.get(row);
        element.and_then(as_unit).is_some()
    };
    let new_row = |old_row: usize| {
        let row = origin.iter().position(|&o| o == Some(old_row))?;
        is_unit(new, row).then_some(row)
    };
    let carried: Vec<(usize, &String)> = group_rows(old)
        .into_iter()
        .filter_map(|(key, rows)| {
            let feature = old.group_mapping.get(&key)?;
            let row = rows.into_iter().rev().find_map(new_row)?;
            Some((row, feature))
        })
        .collect();
    let was_unit = |row: &usize| {
        let old_row = origin.get(*row).copied().flatten();
        old_row.is_some_and(|i| is_unit(old, i))
    };
    group_rows(new)
        .into_iter()
        .filter_map(|(key, rows)| {
            let oldest = rows.into_iter().rev().find(was_unit)?;
            let (_, feature) = carried.iter().find(|(row, _)| *row == oldest)?;
            Some((key, (*feature).clone()))
        })
        .collect()
}

/// Compute `min_value` and `max_value` of each unit, as `update_unit_values` of Python.
///
/// The thickness adds up from the base and starts again at each marker. An infinite unit
/// at the base of a group lies below the value 0.
fn update_unit_values(elements: &mut [ColumnElement]) {
    let mut total = 0.0;
    let mut basal = true;
    for element in elements {
        let ColumnElement::Unit(unit) = element else {
            (total, basal) = (0.0, true);
            continue;
        };
        let (min, max) = if basal && unit.thickness == Some(f64::INFINITY) {
            (f64::NEG_INFINITY, 0.0)
        } else {
            let min = total;
            total += unit.thickness.unwrap_or(0.0);
            (min, total)
        };
        (unit.min_value, unit.max_value) = (Some(min), Some(max));
        basal = false;
    }
}

/// Compute the unit values after the element at `index` replaced `old`, as
/// `update_element` of Python does.
///
/// A value of the new unit that differs from the old one is a direct change, and it is
/// kept. A direct change with the same thickness computes no value.
fn update_replaced_values(elements: &mut [ColumnElement], index: usize, old: Option<&UnitEntry>) {
    let new = elements.get(index).and_then(as_unit);
    let (mut min, mut max, mut same_thickness) = (None, None, false);
    if let (Some(old), Some(new)) = (old, new) {
        min = new.min_value.filter(|&v| Some(v) != old.min_value);
        max = new.max_value.filter(|&v| Some(v) != old.max_value);
        same_thickness = new.thickness == old.thickness;
    }
    if same_thickness && (min.is_some() || max.is_some()) {
        return;
    }
    update_unit_values(elements);
    if let Some(ColumnElement::Unit(unit)) = elements.get_mut(index) {
        unit.min_value = min.or(unit.min_value);
        unit.max_value = max.or(unit.max_value);
    }
}

/// The thickness and the values of a unit can be infinite, but not NaN.
fn check_element(element: &ColumnElement) -> Result<(), ModelError> {
    let Some(unit) = as_unit(element) else {
        return Ok(());
    };
    let values = [unit.thickness, unit.min_value, unit.max_value];
    if values.into_iter().flatten().any(f64::is_nan) {
        return Err(edit_error(format!(
            "a value of the unit {} is NaN",
            unit.name
        )));
    }
    check_finite(&unit.colour)
}

/// Return the uuid of an element.
fn element_uuid(element: &ColumnElement) -> Option<&str> {
    match element {
        ColumnElement::Unit(unit) => unit.uuid.as_deref(),
        ColumnElement::Unconformity(marker) => marker.uuid.as_deref(),
    }
}

/// Return the index of the element with `uuid`.
fn element_index(column: &ColumnEntry, uuid: &str) -> Result<usize, ModelError> {
    let mut elements = column.elements.iter();
    elements
        .position(|e| element_uuid(e) == Some(uuid))
        .ok_or_else(|| edit_error(format!("the column has no element {uuid}")))
}

/// Return the id of a new unit, as `get_new_id` of Python.
fn new_id(column: &ColumnEntry) -> i64 {
    if column.elements.is_empty() {
        return 0;
    }
    let ids = column.elements.iter().filter_map(|e| as_unit(e)?.id);
    ids.max().unwrap_or(0).saturating_add(1)
}

/// Return a new random uuid of version 4.
///
/// The random keys of `RandomState` give the bits. They are not safe for cryptography.
fn new_uuid() -> String {
    let part = || u128::from(RandomState::new().build_hasher().finish());
    let bits = (part() << 64) | part();
    format!(
        "{:08x}-{:04x}-4{:03x}-{:04x}-{:012x}",
        bits >> 96,
        (bits >> 80) & 0xffff,
        (bits >> 64) & 0x0fff,
        ((bits >> 48) & 0x3fff) | 0x8000,
        bits & 0xffff_ffff_ffff,
    )
}

/// Give a new element the keys that it does not have. Python cannot load a unit with
/// no id.
///
/// `replaced` is the element that the new one replaces. Its keys stay, as in
/// `update_element` of Python. `column` is the column before the change.
fn fill_keys(element: &mut ColumnElement, column: &ColumnEntry, replaced: Option<&ColumnElement>) {
    let uuid = match element {
        ColumnElement::Unit(unit) => {
            let old_id = replaced.and_then(as_unit).and_then(|old| old.id);
            unit.id = unit.id.or(old_id).or_else(|| Some(new_id(column)));
            &mut unit.uuid
        }
        ColumnElement::Unconformity(marker) => &mut marker.uuid,
    };
    if uuid.is_none() {
        let old_uuid = replaced.and_then(element_uuid).map(String::from);
        *uuid = Some(old_uuid.unwrap_or_else(new_uuid));
    }
}

/// Set or remove the foliation of the group that has the unit `unit_uuid`.
fn map_group(def: &mut Definition, uuid: &str, feature: Option<String>) -> Result<(), ModelError> {
    if let Some(name) = &feature
        && !has_feature(&def.recipe, name)
    {
        return Err(edit_error(format!("unknown feature {name}")));
    }
    let column = &mut def.recipe.model.stratigraphic_column;
    let index = element_index(column, uuid)?;
    let key = group_rows(column)
        .into_iter()
        .find_map(|(key, rows)| rows.contains(&index).then_some(key))
        .ok_or_else(|| edit_error(format!("the element {uuid} is not a unit")))?;
    match feature {
        Some(name) => column.group_mapping.insert(key, name),
        None => column.group_mapping.remove(&key),
    };
    Ok(())
}

/// Change the column. A column edit has no direct effect.
///
/// The unit values change as in Python: an added unit and a replaced element compute
/// them again. An added marker and a removed element keep them.
fn edit_column(def: &mut Definition, change: ColumnEdit) -> Result<Effects, ModelError> {
    let column = &mut def.recipe.model.stratigraphic_column;
    let old = column.clone();
    let mut origin: Vec<Option<usize>> = (0..old.elements.len()).map(Some).collect();
    match change {
        ColumnEdit::Insert { index, mut element } => {
            check_element(&element)?;
            if index > column.elements.len() {
                return Err(edit_error(format!("the column has no position {index}")));
            }
            fill_keys(&mut element, &old, None);
            let is_unit = as_unit(&element).is_some();
            column.elements.insert(index, element);
            origin.insert(index, None);
            if is_unit {
                update_unit_values(&mut column.elements);
            }
        }
        ColumnEdit::Remove { uuid } => {
            let index = element_index(column, &uuid)?;
            column.elements.remove(index);
            origin.remove(index);
        }
        ColumnEdit::Replace { uuid, mut element } => {
            check_element(&element)?;
            let index = element_index(column, &uuid)?;
            fill_keys(&mut element, &old, old.elements.get(index));
            if let Some(slot) = column.elements.get_mut(index) {
                *slot = element;
            }
            let replaced = old.elements.get(index).and_then(as_unit);
            update_replaced_values(&mut column.elements, index, replaced);
        }
        ColumnEdit::MapGroup { unit_uuid, feature } => {
            map_group(def, &unit_uuid, feature)?;
            return Ok(Effects::new());
        }
    }
    column.group_mapping = remap(&old, column, &origin);
    Ok(Effects::new())
}
