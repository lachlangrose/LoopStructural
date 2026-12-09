//! Convert a version 2 recipe to a version 3 recipe.
//!
//! The module has no state. The tests include this file with `#[path]`.
#![allow(dead_code)]

use loop_model_core::HistoryRecipe;
use std::path::Path;

/// The result of a conversion.
pub struct Converted {
    /// The version 3 recipe.
    pub recipe: HistoryRecipe,
    /// The tables that the recipe uses. Each entry is a file name and the rows of cells.
    pub tables: Vec<(String, Vec<Vec<String>>)>,
    /// The notes for the user about the conversion.
    pub notes: Vec<String>,
}

/// Convert the text of a version 2 recipe.
///
/// `json` is true for JSON text and false for YAML text. `folder` is the folder
/// that holds the data files of the source, if known.
pub fn convert(v2_text: &str, json: bool, folder: Option<&Path>) -> Result<Converted, String> {
    let _ = (v2_text, json, folder);
    Err("not implemented".into())
}

/// Write the recipe to `recipe_path`, as JSON for a `.json` file and as YAML for other files.
/// Write each table as a CSV file in the same folder. The cells are written as they are.
pub fn write(converted: &Converted, recipe_path: &Path) -> Result<(), String> {
    let text = if is_json(recipe_path) {
        serde_json::to_string_pretty(&converted.recipe).map_err(|e| e.to_string())?
    } else {
        serde_yaml_ng::to_string(&converted.recipe).map_err(|e| e.to_string())?
    };
    std::fs::write(recipe_path, text)
        .map_err(|e| format!("cannot write {}: {e}", recipe_path.display()))?;
    let folder = recipe_path.parent().unwrap_or(Path::new("."));
    for (name, rows) in &converted.tables {
        let path = folder.join(name);
        let mut writer = csv::WriterBuilder::new()
            .flexible(true)
            .from_path(&path)
            .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
        for row in rows {
            writer
                .write_record(row)
                .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
        }
        writer
            .flush()
            .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    }
    Ok(())
}

/// True if the path has the extension `json`.
fn is_json(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "json")
}
