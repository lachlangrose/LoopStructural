//! The save of a model definition to files.

use std::path::Path;

use crate::definition::Definition;
use crate::error::ModelError;

/// Write the recipe of `def` and its data tables. `path` is the recipe file.
pub(crate) fn save(def: &Definition, path: &Path) -> Result<(), ModelError> {
    let _ = (&def.folder, path);
    Err(ModelError::Edit {
        reason: "not implemented".into(),
    })
}
