//! Test: read the version 3 recipe (the history recipe).
//!
//! The recipes are YAML and JSON text in this file. Only the public API is used.

#![cfg(feature = "recipe")]

use loop_model_core::error::ModelError;
use loop_model_core::history::{HistoryEvent, HistoryRecipe, parse_history};

/// The head of a valid version 3 recipe, up to the `history` key.
const HEAD: &str = "\
schema: LoopStructural.GeologicalModelRecipe
version: 3
model:
  bounding_box:
    origin: [0.0, 0.0, -500.0]
    maximum: [1000.0, 1000.0, 0.0]
    nsteps: [10, 10, 10]
";

/// The features of a valid recipe.
const FEATURES: &str = "\
  features:
  - kind: foliation
    name: strat_a
  - kind: fault
    name: fault_1
    displacement: 50.0
";

/// The events of a valid recipe, one of each kind.
const EVENTS: &str = "\
  history:
  - kind: basement
    name: basement
  - kind: unit
    name: unit_a
    thickness: 100.0
    colour: red
    group:
      name: group_a
      feature: strat_a
      mode: values
      base_value: 1.0
      exclude:
        kinds: [top, orientation]
        units: [unit_a]
        rows:
        - row: 3
        - unit: unit_a
          row: 4
  - kind: unconformity
    name: base_a
    type: erode
    truncates: [fault_1]
  - kind: unit
    name: unit_b
    thickness: 50.0
  - kind: unconformity
    name: base_b
    type: onlap
  - kind: fault
    feature: fault_1
    acts_on: [group_a]
  - kind: fold
    name: fold_1
    frame: frame_1
  - kind: intrusion
    name: intrusion_1
";

/// Build a recipe text from a header, a history and a feature part.
fn recipe_text(head: &str, events: &str, features: &str) -> String {
    format!("{head}{events}{features}")
}

/// Return the valid recipe as YAML text.
fn valid_yaml() -> String {
    recipe_text(HEAD, EVENTS, FEATURES)
}

/// Return the valid recipe as JSON text.
fn valid_json() -> String {
    let value: serde_json::Value = serde_yaml_ng::from_str(&valid_yaml()).expect("valid YAML");
    serde_json::to_string(&value).expect("JSON text")
}

/// Return the path of a `Recipe` error. Panic for other errors.
fn recipe_path(result: Result<HistoryRecipe, ModelError>) -> String {
    match result {
        Err(ModelError::Recipe { path, .. }) => path,
        other => panic!("expected a Recipe error, got {other:?}"),
    }
}

#[test]
fn valid_history_parses_in_yaml() {
    let recipe = parse_history(&valid_yaml(), false).expect("valid YAML recipe");
    assert_eq!(recipe.version, 3);
    assert_eq!(recipe.model.history.len(), 8);
    assert!(matches!(recipe.model.history[0], HistoryEvent::Basement(_)));
    assert!(matches!(recipe.model.history[1], HistoryEvent::Unit(_)));
    assert!(matches!(
        recipe.model.history[2],
        HistoryEvent::Unconformity(_)
    ));
    assert!(matches!(recipe.model.history[5], HistoryEvent::Fault(_)));
    assert!(matches!(recipe.model.history[6], HistoryEvent::Fold(_)));
    assert!(matches!(
        recipe.model.history[7],
        HistoryEvent::Intrusion(_)
    ));
    assert_eq!(recipe.model.features.as_ref().map(Vec::len), Some(2));
}

#[test]
fn valid_history_parses_in_json() {
    let from_json = parse_history(&valid_json(), true).expect("valid JSON recipe");
    let from_yaml = parse_history(&valid_yaml(), false).expect("valid YAML recipe");
    assert_eq!(from_json, from_yaml);
}

#[test]
fn json_round_trip_gives_an_equal_value() {
    let recipe = parse_history(&valid_yaml(), false).expect("valid YAML recipe");
    let text = serde_json::to_string(&recipe).expect("JSON text");
    let again = parse_history(&text, true).expect("round trip");
    assert_eq!(recipe, again);
}

#[test]
fn wrong_schema_gives_a_recipe_error() {
    let text = valid_yaml().replace("LoopStructural.GeologicalModelRecipe", "Other.Schema");
    assert_eq!(recipe_path(parse_history(&text, false)), "schema");
}

#[test]
fn version_2_gives_recipe_version_and_names_the_converter() {
    let text = valid_yaml().replace("version: 3", "version: 2");
    let error = parse_history(&text, false).expect_err("version 2 must fail");
    assert!(matches!(
        error,
        ModelError::RecipeVersion {
            found: 2,
            supported: 3
        }
    ));
    assert!(error.to_string().contains("convert_recipe"));
}

#[test]
fn version_4_gives_recipe_version() {
    let text = valid_yaml().replace("version: 3", "version: 4");
    let error = parse_history(&text, false).expect_err("version 4 must fail");
    assert!(matches!(
        error,
        ModelError::RecipeVersion {
            found: 4,
            supported: 3
        }
    ));
}

#[test]
fn unknown_key_in_a_unit_gives_a_path_with_the_event() {
    let events = EVENTS.replace(
        "    name: unit_b\n    thickness: 50.0",
        "    name: unit_b\n    thicknes: 50.0",
    );
    let text = recipe_text(HEAD, &events, FEATURES);
    let path = recipe_path(parse_history(&text, false));
    assert!(
        path.starts_with("model.history[3]"),
        "path is {path}, it must start with model.history[3]"
    );
}

#[test]
fn wrong_type_of_thickness_gives_a_path_in_the_history() {
    let events = EVENTS.replace("thickness: 100.0", "thickness: thick");
    let text = recipe_text(HEAD, &events, FEATURES);
    let path = recipe_path(parse_history(&text, false));
    assert!(
        path.contains("model.history"),
        "path is {path}, it must contain model.history"
    );
}

#[test]
fn unknown_event_kind_gives_a_recipe_error() {
    let events = EVENTS.replace("kind: intrusion", "kind: volcano");
    let text = recipe_text(HEAD, &events, FEATURES);
    recipe_path(parse_history(&text, false));
}

#[test]
fn unknown_observation_kind_gives_a_recipe_error() {
    let events = EVENTS.replace("kinds: [top, orientation]", "kinds: [top, sparkle]");
    let text = recipe_text(HEAD, &events, FEATURES);
    recipe_path(parse_history(&text, false));
}
