//! The file of solved fields.

use crate::error::ModelError;

/// The solved fields that a fields file holds.
#[derive(Debug, Clone)]
pub struct SolvedFields;

/// Read a fields file. `recipe_digest` must equal the digest in the file.
pub fn load_solved_fields(
    path: &std::path::Path,
    recipe_digest: &str,
) -> Result<SolvedFields, ModelError> {
    let _ = (path, recipe_digest);
    todo!()
}
