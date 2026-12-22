//! The definition of a model: the source of its history, the resolved recipe and its raw data.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::data::{
    CellValue, DataTarget, InlineFrame, PreparedData, RawColumn, RawTable, check_vector_table,
    from_inline, prepare_data, read_csv,
};
use crate::error::ModelError;
use crate::history::resolve::{CutPlace, CutSlot, resolve_history};
use crate::history::{History, HistoryEvent, HistoryRecipe};
use crate::observations::{MethodClass, check_intrusion_rows, group_data};
use crate::recipe::{DataSource, Feature, InterpolatorType, Recipe, SuppliedProfile};

/// The values of the boundaries of the groups. The key is the name of the group.
pub type BoundaryValues = BTreeMap<String, Vec<f64>>;

/// The source of a model, its resolved recipe and its raw data. A clone shares the tables.
///
/// Equality compares the source and the tables. It ignores the folder.
#[derive(Debug, Clone)]
pub struct Definition {
    /// The version 3 source, as it is in the file.
    pub(crate) source: HistoryRecipe,
    /// The recipe that the resolve makes from the source.
    pub(crate) recipe: Recipe,
    /// The groups, the units and the levels that the resolve derives.
    pub(crate) history: History,
    /// The cut entries of the recipe that take a boundary value.
    pub(crate) slots: Vec<CutSlot>,
    /// The raw table of each data source.
    pub(crate) tables: BTreeMap<DataTarget, Arc<RawTable>>,
    /// The folder for relative paths.
    pub(crate) folder: Option<PathBuf>,
    /// The table that the load or an edit read from each data file. A save uses it to find a
    /// change.
    pub(crate) read: HashMap<PathBuf, Arc<RawTable>>,
    /// The inline sources that write NaN for a number. A JSON save must reject them.
    pub(crate) written_nan: BTreeSet<DataTarget>,
}

impl PartialEq for Definition {
    fn eq(&self, other: &Self) -> bool {
        self.source == other.source && self.tables == other.tables
    }
}

/// The data source of a feature. A domain fault has none.
pub(crate) fn source_of(feature: &Feature) -> Option<&DataSource> {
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

/// The data source of a feature, to change it. A domain fault has none.
pub(crate) fn source_of_mut(feature: &mut Feature) -> Option<&mut DataSource> {
    match feature {
        Feature::Foliation(e) => e.data_source.as_mut(),
        Feature::Fault(e) => e.data_source.as_mut(),
        Feature::DomainFault(_) => None,
        Feature::FoldFrame(e) => e.data_source.as_mut(),
        Feature::FoldedFoliation(e) => e.data_source.as_mut(),
        Feature::FoldedFoldFrame(e) => e.data_source.as_mut(),
        Feature::Intrusion(_) => None,
    }
}

/// Give each null cell of a column of numbers the value NaN, as an edit does.
///
/// Return `true` if the frame already had NaN in a column of numbers.
pub(crate) fn fill_missing(frame: &mut InlineFrame, table: &RawTable) -> bool {
    let mut written = false;
    for row in &mut frame.data {
        for (cell, column) in row.iter_mut().zip(&table.columns) {
            if matches!(column, RawColumn::Number(_)) {
                match cell {
                    CellValue::Null => *cell = CellValue::Float(f64::NAN),
                    CellValue::Float(v) => written |= v.is_nan(),
                    _ => {}
                }
            }
        }
    }
    written
}

/// An error about a data source as a whole.
fn source_error(file: String, column: &str, reason: &str) -> ModelError {
    ModelError::Data {
        file,
        line: 0,
        column: column.to_string(),
        reason: reason.to_string(),
    }
}

/// The file of a reference. A relative path starts at `folder`.
pub(crate) fn resolve(path: &str, folder: Option<&Path>) -> Result<PathBuf, ModelError> {
    match folder {
        Some(folder) => Ok(folder.join(path)),
        None if Path::new(path).is_absolute() => Ok(PathBuf::from(path)),
        None => Err(source_error(
            path.to_string(),
            "",
            "a relative path needs the folder of the recipe",
        )),
    }
}

/// The identity of a file, to find two references to one file.
///
/// An absent file has no canonical path. `read_csv` then gives the error.
pub(crate) fn file_key(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// The number of rows of a table.
pub(crate) fn row_count(table: &RawTable) -> usize {
    table.columns.first().map_or(0, |column| match column {
        RawColumn::Number(values) => values.len(),
        RawColumn::Value(values) => values.len(),
    })
}

/// The column of the model table that names the feature of each row.
pub(crate) fn owners(table: &RawTable) -> Option<&[CellValue]> {
    ["feature_name", "type"].iter().find_map(|wanted| {
        let i = table.names.iter().position(|n| n == wanted)?;
        match table.columns.get(i)? {
            RawColumn::Value(values) => Some(values.as_slice()),
            RawColumn::Number(_) => None,
        }
    })
}

/// The cut list of a feature, to change it.
fn cut_list_mut(feature: &mut Feature) -> Option<&mut Vec<crate::recipe::CutEntry>> {
    match feature {
        Feature::Foliation(e) => e.cut_by.as_mut(),
        Feature::Fault(e) => e.cut_by.as_mut(),
        Feature::DomainFault(e) => e.cut_by.as_mut(),
        Feature::FoldFrame(e) => e.cut_by.as_mut(),
        Feature::FoldedFoliation(e) => e.cut_by.as_mut(),
        Feature::FoldedFoldFrame(e) => e.cut_by.as_mut(),
        Feature::Intrusion(e) => e.cut_by.as_mut(),
    }
}

/// The interpolator type of a group function. A feature with no type uses FDI.
fn interpolator_of(feature: &Feature) -> Option<InterpolatorType> {
    match feature {
        Feature::Foliation(e) => e.settings.as_ref().and_then(|s| s.interpolatortype),
        Feature::FoldedFoliation(e) => e.settings.as_ref().and_then(|s| s.interpolatortype),
        _ => None,
    }
}

/// The text of a cell of a column, if it is a not empty text.
fn text_cell(column: &RawColumn, row: usize) -> Option<&str> {
    match column {
        RawColumn::Value(values) => match values.get(row) {
            Some(CellValue::Text(t)) if !t.is_empty() => Some(t.as_str()),
            _ => None,
        },
        RawColumn::Number(_) => None,
    }
}

/// The column of a table with this name.
fn column_of<'a>(table: &'a RawTable, name: &str) -> Option<&'a RawColumn> {
    let i = table.names.iter().position(|n| n == name)?;
    table.columns.get(i)
}

/// Check the data rules of the model table.
///
/// The table needs the columns `unit` and `kind`, or a column `feature_name` or `type`. A row
/// must not have both a `unit` cell and a `feature_name` cell.
fn check_model_table(table: &RawTable, file: &str) -> Result<(), ModelError> {
    let units = column_of(table, "unit");
    let by_unit = units.is_some() && column_of(table, "kind").is_some();
    if owners(table).is_none() && !by_unit {
        return Err(source_error(
            file.to_string(),
            "feature_name",
            "the model table has no columns `unit` and `kind`, and no column `feature_name` or `type`",
        ));
    }
    if let (Some(units), Some(names)) = (units, column_of(table, "feature_name")) {
        for row in 0..row_count(table) {
            if text_cell(units, row).is_some() && text_cell(names, row).is_some() {
                return Err(ModelError::Data {
                    file: file.to_string(),
                    line: row as u64 + 2,
                    column: "unit".to_string(),
                    reason: "a row has a `unit` cell and a `feature_name` cell".to_string(),
                });
            }
        }
    }
    Ok(())
}

/// Check one supplied profile. Each value is finite, a Fourier `w` is above zero and a
/// trigonometric `wavelength` is not zero. The error names the first bad value.
fn check_profile(feature: &str, key: &str, profile: &SuppliedProfile) -> Result<(), ModelError> {
    let fail = |reason: String| ModelError::Recipe {
        path: format!("{feature}.settings.{key}"),
        reason,
    };
    let (values, rule): (Vec<(&str, f64)>, Option<String>) = match profile {
        SuppliedProfile::FourierSeries(p) => (
            vec![("c0", p.c0), ("c1", p.c1), ("c2", p.c2), ("w", p.w)],
            (p.w <= 0.0).then(|| format!("`w` is {} and must be above 0", p.w)),
        ),
        SuppliedProfile::Trigonometric(p) => (
            vec![
                ("origin", p.origin),
                ("wavelength", p.wavelength),
                ("inflectionpointangle_min", p.inflectionpointangle_min),
                ("inflectionpointangle_max", p.inflectionpointangle_max),
            ],
            (p.wavelength == 0.0).then(|| "`wavelength` is 0 and must not be 0".to_string()),
        ),
    };
    if let Some((name, value)) = values.iter().find(|(_, v)| !v.is_finite()) {
        return Err(fail(format!("`{name}` is {value} and must be finite")));
    }
    rule.map_or(Ok(()), |reason| Err(fail(reason)))
}

/// Check the values of the supplied profiles of all features of the resolved recipe.
fn check_profiles(recipe: &Recipe) -> Result<(), ModelError> {
    for feature in recipe.model.features.iter().flatten() {
        let name = feature.name();
        let (limb, axis) = match feature {
            Feature::FoldedFoliation(e) => e
                .settings
                .as_ref()
                .map(|s| (&s.limb_profile, &s.axis_profile)),
            Feature::FoldedFoldFrame(e) => e
                .settings
                .as_ref()
                .map(|s| (&s.limb_profile, &s.axis_profile)),
            Feature::Foliation(e) => e
                .fold
                .as_ref()
                .and_then(|f| f.settings.as_ref())
                .map(|s| (&s.limb_profile, &s.axis_profile)),
            _ => None,
        }
        .unwrap_or((&None, &None));
        for (key, profile) in [("limb_profile", limb), ("axis_profile", axis)] {
            if let Some(profile) = profile {
                check_profile(name, key, profile)?;
            }
        }
    }
    Ok(())
}

impl Definition {
    /// Make the definition of a version 3 source and read all its data.
    ///
    /// The function reads the model table, the table of each unit and of the basement, and
    /// the table of each declared feature. Two references to one file share one table. It
    /// then resolves the history.
    pub(crate) fn load(
        mut source: HistoryRecipe,
        folder: Option<&Path>,
    ) -> Result<Self, ModelError> {
        let section = &mut source.model;
        let model = section.data_source.as_mut();
        let units = section
            .history
            .iter_mut()
            .filter_map(|event| match event {
                HistoryEvent::Unit(u) => u.data_source.as_mut().map(|s| (u.name.clone(), s)),
                HistoryEvent::Basement(b) => b.data_source.as_mut().map(|s| {
                    let name = b.name.clone().unwrap_or_else(|| "basement".to_string());
                    (name, s)
                }),
                HistoryEvent::Intrusion(i) => i.data_source.as_mut().map(|s| (i.name.clone(), s)),
                _ => None,
            })
            .map(|(name, s)| (DataTarget::Unit(name), s));
        let features = section.features.iter_mut().flatten().filter_map(|f| {
            let target = DataTarget::Feature(f.name().to_string());
            source_of_mut(f).map(|s| (target, s))
        });
        let sources = model
            .map(|s| (DataTarget::Model, s))
            .into_iter()
            .chain(units)
            .chain(features);
        let mut written_nan = BTreeSet::new();
        let mut files: HashMap<PathBuf, Arc<RawTable>> = HashMap::new();
        let mut tables = BTreeMap::new();
        for (target, source) in sources {
            let table = match source {
                DataSource::Inline(inline) => {
                    let table = from_inline(&inline.dataframe)?;
                    if fill_missing(&mut inline.dataframe, &table) {
                        written_nan.insert(target.clone());
                    }
                    Arc::new(table)
                }
                DataSource::Reference(reference) => {
                    let path = resolve(&reference.path, folder)?;
                    let key = file_key(&path);
                    match files.get(&key) {
                        Some(table) => table.clone(),
                        None => {
                            let table = Arc::new(read_csv(&path)?);
                            files.insert(key, table.clone());
                            table
                        }
                    }
                }
            };
            tables.insert(target, table);
        }
        check_tables(&source, &tables, folder)?;
        check_intrusion_rows(&source, &tables)?;
        let resolved = resolve_history(&source, &tables)?;
        check_profiles(&resolved.recipe)?;
        Ok(Definition {
            source,
            recipe: resolved.recipe,
            history: resolved.history,
            slots: resolved.slots,
            tables,
            folder: folder.map(Path::to_path_buf),
            read: files,
            written_nan,
        })
    }

    /// Check the data rules: the model table names the unit or the feature of each row.
    pub(crate) fn check_data(&self) -> Result<(), ModelError> {
        check_tables(&self.source, &self.tables, self.folder.as_deref())
    }

    /// Return the version 3 source.
    pub fn source(&self) -> &HistoryRecipe {
        &self.source
    }

    /// Return the resolved recipe. The derived boundary values that are NaN are not filled.
    pub fn recipe(&self) -> &Recipe {
        &self.recipe
    }

    /// Return the history that the resolve derives from the source.
    pub fn history(&self) -> &History {
        &self.history
    }

    /// Return the resolved recipe with each cut slot filled from `values`.
    ///
    /// `values[group][boundary]` is the value of a slot. A slot with no value in `values` keeps
    /// its value.
    pub fn recipe_with(&self, values: &BoundaryValues) -> Recipe {
        let mut recipe = self.recipe.clone();
        for slot in &self.slots {
            let Some(value) = values
                .get(&slot.group)
                .and_then(|boundaries| boundaries.get(slot.boundary))
            else {
                continue;
            };
            match slot.place {
                CutPlace::CutBy(i) => {
                    let list = recipe
                        .model
                        .features
                        .iter_mut()
                        .flatten()
                        .find(|f| f.name() == slot.target)
                        .and_then(cut_list_mut);
                    if let Some(entry) = list.and_then(|l| l.get_mut(i)) {
                        entry.value = *value;
                    }
                }
                CutPlace::Unconformity(i) => {
                    let list = recipe.model.unconformities.as_mut();
                    if let Some(entry) = list.and_then(|l| l.get_mut(i)) {
                        entry.value = *value;
                    }
                }
            }
        }
        recipe
    }

    /// Return the raw table of `target`, if there is one.
    pub fn raw_data(&self, target: &DataTarget) -> Option<&RawTable> {
        self.tables.get(target).map(Arc::as_ref)
    }

    /// Return the prepared data of a feature.
    ///
    /// A group function uses the rows of its group. A feature with its own data source uses all
    /// its rows. Each other feature uses the rows of the model table that have its name. With no
    /// table, the result has no rows.
    pub fn prepared_data(&self, feature: &str) -> Result<PreparedData, ModelError> {
        let mut features = self.recipe.model.features.iter().flatten();
        let Some(entry) = features.find(|f| f.name() == feature) else {
            return Err(ModelError::UnknownFeature {
                name: feature.to_string(),
            });
        };
        if let Some(group) = self.history.groups.iter().find(|g| g.function == feature) {
            let method = match interpolator_of(entry) {
                None | Some(InterpolatorType::FDI) => MethodClass::Grid,
                Some(_) => MethodClass::Mesh,
            };
            return group_data(self, &group.name, method);
        }
        if let Some(table) = self.raw_data(&DataTarget::Feature(feature.to_string())) {
            return prepare_data(table, &(0..row_count(table)).collect::<Vec<_>>());
        }
        let Some(table) = self.raw_data(&DataTarget::Model) else {
            let empty = RawTable {
                names: Vec::new(),
                columns: Vec::new(),
            };
            return prepare_data(&empty, &[]);
        };
        let rows: Vec<usize> = owners(table)
            .into_iter()
            .flatten()
            .enumerate()
            .filter(|(_, owner)| matches!(owner, CellValue::Text(name) if name == feature))
            .map(|(row, _)| row)
            .collect();
        prepare_data(table, &rows)
    }
}

/// Check the data rules of the tables of a source.
fn check_tables(
    source: &HistoryRecipe,
    tables: &BTreeMap<DataTarget, Arc<RawTable>>,
    folder: Option<&Path>,
) -> Result<(), ModelError> {
    let section = &source.model;
    for (target, table) in tables {
        let data_source = match target {
            DataTarget::Model => section.data_source.as_ref(),
            DataTarget::Unit(name) => section.history.iter().find_map(|event| match event {
                HistoryEvent::Unit(u) if &u.name == name => u.data_source.as_ref(),
                HistoryEvent::Basement(b) if b.name.as_deref().unwrap_or("basement") == name => {
                    b.data_source.as_ref()
                }
                _ => None,
            }),
            DataTarget::Feature(name) => section
                .features
                .iter()
                .flatten()
                .find(|f| f.name() == name)
                .and_then(source_of),
        };
        let file = match data_source {
            Some(DataSource::Reference(r)) => resolve(&r.path, folder)?.display().to_string(),
            _ => "inline data".to_string(),
        };
        check_vector_table(table, &file)?;
        if *target == DataTarget::Model {
            check_model_table(table, &file)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A profile from a history fold event is checked after the resolve.
    #[test]
    fn a_profile_of_a_fold_event_is_checked() {
        let text = json!({
            "schema": "LoopStructural.GeologicalModelRecipe",
            "version": 3,
            "model": {
                "bounding_box": {
                    "origin": [0, 0, 0], "maximum": [1000, 1000, 1000], "nsteps": [5, 5, 5]},
                "data_source": {"kind": "inline", "dataframe": {
                    "columns": ["unit", "kind", "X", "Y", "Z", "vx", "vy", "vz", "thickness"],
                    "data": [["u0", "inside", 100.0, 100.0, 100.0, null, null, null, null]]}},
                "history": [
                    {"kind": "unit", "name": "u0", "thickness": 10.0,
                        "group": {"name": "s0", "feature": "s0"}},
                    {"kind": "fold", "name": "f1", "frame": "s1", "settings": {
                        "limb_profile": {"type": "FOURIER_SERIES",
                            "c0": 0, "c1": 0, "c2": 0, "w": 0}}},
                ],
                "features": [
                    {"kind": "fold_frame", "name": "s1"},
                    {"kind": "foliation", "name": "s0"},
                ],
            },
        })
        .to_string();
        let source = crate::history::parse_history(&text, true).expect("history");
        match Definition::load(source, None) {
            Err(ModelError::Recipe { path, .. }) => assert_eq!(path, "s0.settings.limb_profile"),
            other => panic!("expected a Recipe error, got {:?}", other.map(|_| ())),
        }
    }
}
