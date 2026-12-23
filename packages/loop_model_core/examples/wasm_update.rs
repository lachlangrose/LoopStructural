//! Check that a model update runs on `wasm32-unknown-unknown`. The module has no imports, so
//! Node loads it without `wasm-bindgen`. A panic is a trap, and the script `wasm_update.mjs` fails.
use loop_model_core::api::{LoadOptions, Model};
use std::sync::Arc;

const RECIPE: &str = r#"{
  "schema": "LoopStructural.GeologicalModelRecipe", "version": 3,
  "model": {
    "bounding_box": {"origin": [0, 0, 0], "maximum": [1000, 1000, 1000], "nsteps": [5, 5, 5]},
    "history": [
      {"kind": "unit", "name": "p", "group": {"name": "m", "settings": {"nelements": 1000}}},
      {"kind": "unit", "name": "q"}
    ],
    "data_source": {"kind": "inline", "dataframe": {
      "columns": ["unit", "kind", "X", "Y", "Z", "vx", "vy", "vz"],
      "data": [
        ["p", "base", 200, 200, 500, null, null, null],
        ["p", "base", 800, 800, 500, null, null, null],
        ["p", "orientation", 500, 500, 600, 0, 0, 1]
      ]}}
  }
}"#;

/// Update the model. Return the number of the features that the update built.
#[unsafe(no_mangle)]
pub extern "C" fn update() -> usize {
    let opts = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    let factory = Arc::new(loop_interpolation_core::StandardFactory);
    let mut model =
        Model::from_recipe_str(RECIPE, true, None, factory, opts).expect("load the recipe");
    model.update().expect("update").built.len()
}
