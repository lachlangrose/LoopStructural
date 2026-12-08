//! The definition of a model: the recipe and its raw data.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::data::{
    CellValue, DataTarget, PreparedData, RawColumn, RawTable, from_inline, prepare_data, read_csv,
};
use crate::error::ModelError;
use crate::recipe::{DataSource, Feature, Recipe};

/// The recipe of a model and its raw data. A clone shares the tables.
///
/// Equality compares the recipe and the tables. It ignores the folder.
#[derive(Debug, Clone)]
pub struct Definition {
    /// The recipe.
    pub(crate) recipe: Recipe,
    /// The raw table of each data source.
    pub(crate) tables: BTreeMap<DataTarget, Arc<RawTable>>,
    /// The folder for relative paths.
    pub(crate) folder: Option<PathBuf>,
}

impl PartialEq for Definition {
    fn eq(&self, other: &Self) -> bool {
        self.recipe == other.recipe && self.tables == other.tables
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
    }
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

impl Definition {
    /// Make the definition of `recipe` and read all its data.
    ///
    /// Two references to one file share one table.
    pub(crate) fn load(recipe: Recipe, folder: Option<&Path>) -> Result<Self, ModelError> {
        let model = recipe.model.data_source.as_ref();
        let features = recipe.model.features.iter().flatten();
        let sources =
            model
                .map(|s| (DataTarget::Model, s))
                .into_iter()
                .chain(features.filter_map(|f| {
                    source_of(f).map(|s| (DataTarget::Feature(f.name().to_string()), s))
                }));
        let mut files: HashMap<PathBuf, Arc<RawTable>> = HashMap::new();
        let mut tables = BTreeMap::new();
        for (target, source) in sources {
            let table = match source {
                DataSource::Inline(inline) => Arc::new(from_inline(&inline.dataframe)?),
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
        let definition = Definition {
            recipe,
            tables,
            folder: folder.map(Path::to_path_buf),
        };
        definition.check_data()?;
        Ok(definition)
    }

    /// Check the data rules: the model table names the feature of each row.
    pub(crate) fn check_data(&self) -> Result<(), ModelError> {
        match self.tables.get(&DataTarget::Model) {
            Some(table) if owners(table).is_none() => {
                let file = match &self.recipe.model.data_source {
                    Some(DataSource::Reference(r)) => resolve(&r.path, self.folder.as_deref())?
                        .display()
                        .to_string(),
                    _ => "inline data".to_string(),
                };
                Err(source_error(
                    file,
                    "feature_name",
                    "the model table has no column `feature_name` or `type`",
                ))
            }
            _ => Ok(()),
        }
    }

    /// Return the recipe.
    pub fn recipe(&self) -> &Recipe {
        &self.recipe
    }

    /// Return the raw table of `target`, if there is one.
    pub fn raw_data(&self, target: &DataTarget) -> Option<&RawTable> {
        self.tables.get(target).map(Arc::as_ref)
    }

    /// Return the prepared data of a feature.
    ///
    /// A feature with its own data source uses all its rows. Each other feature uses the rows of
    /// the model table that have its name. With no table, the result has no rows.
    pub fn prepared_data(&self, feature: &str) -> Result<PreparedData, ModelError> {
        let mut features = self.recipe.model.features.iter().flatten();
        if !features.any(|f| f.name() == feature) {
            return Err(ModelError::UnknownFeature {
                name: feature.to_string(),
            });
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
