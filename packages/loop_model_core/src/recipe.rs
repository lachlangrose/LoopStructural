//! The reader of the model recipe.

use crate::error::ModelError;

/// A parsed recipe.
#[derive(Debug, Clone)]
pub struct Recipe;

/// Parse recipe text. `json` is true for JSON and false for YAML.
pub fn parse(text: &str, json: bool) -> Result<Recipe, ModelError> {
    let _ = (text, json);
    todo!()
}

impl Recipe {
    /// Return the feature names in build order.
    pub fn build_order(&self) -> Result<Vec<String>, ModelError> {
        todo!()
    }
}
