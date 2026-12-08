//! The definition of a model: the recipe and its raw data.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use crate::data::{DataTarget, PreparedData, RawTable};
use crate::error::ModelError;
use crate::recipe::Recipe;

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

impl Definition {
    /// Return the recipe.
    pub fn recipe(&self) -> &Recipe {
        &self.recipe
    }

    /// Return the raw table of `target`, if there is one.
    pub fn raw_data(&self, target: &DataTarget) -> Option<&RawTable> {
        self.tables.get(target).map(Arc::as_ref)
    }

    /// Return the prepared data of a feature.
    pub fn prepared_data(&self, feature: &str) -> Result<PreparedData, ModelError> {
        let _ = feature;
        Err(ModelError::Edit {
            reason: "not implemented".into(),
        })
    }
}
