//! Test: read the recipe examples of spec 012 and compare the build order with Python.
//!
//! The Python script `tests/native/make_build_orders.py` writes the recipe
//! files and the file `build_orders.json`.

#![cfg(feature = "recipe")]

use std::path::PathBuf;

use loop_model_core::error::ModelError;
use loop_model_core::recipe;

const SCHEMA_LINE: &str = "schema: LoopStructural.GeologicalModelRecipe";

/// Return the folder of the shared test data.
fn data_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/native/data")
}

/// Return the build orders that Python wrote: file name and feature names.
fn build_orders() -> Vec<(String, Vec<String>)> {
    let text = std::fs::read_to_string(data_dir().join("build_orders.json"))
        .expect("build_orders.json must exist");
    let value: serde_json::Value = serde_json::from_str(&text).expect("valid JSON");
    let map = value.as_object().expect("a JSON object");
    assert!(!map.is_empty(), "build_orders.json has no entry");
    map.iter()
        .map(|(file, names)| {
            let names = names
                .as_array()
                .expect("a list of names")
                .iter()
                .map(|n| n.as_str().expect("a name").to_string())
                .collect();
            (file.clone(), names)
        })
        .collect()
}

/// Read one example recipe file.
fn read_example(file: &str) -> String {
    std::fs::read_to_string(data_dir().join(file)).expect("the example recipe must exist")
}

#[test]
fn every_example_recipe_parses() {
    for (file, _) in build_orders() {
        let text = read_example(&file);
        let json = file.ends_with(".json");
        if let Err(error) = recipe::parse(&text, json) {
            panic!("{file} does not parse: {error}");
        }
    }
}

#[test]
fn build_order_equals_python() {
    for (file, expected) in build_orders() {
        let text = read_example(&file);
        let parsed = recipe::parse(&text, file.ends_with(".json")).expect("parse");
        let order = parsed.build_order().expect("build order");
        assert_eq!(order, expected, "build order of {file}");
    }
}

/// Return the text of an example recipe with the line `version:` changed.
fn with_version(version: u32) -> String {
    let (file, _) = build_orders().remove(0);
    let text = read_example(&file);
    let mut found = false;
    let lines: Vec<String> = text
        .lines()
        .map(|line| {
            if line.starts_with("version:") {
                found = true;
                format!("version: {version}")
            } else {
                line.to_string()
            }
        })
        .collect();
    assert!(found, "the example has no top level version line");
    lines.join("\n") + "\n"
}

#[test]
fn version_3_is_an_error() {
    let result = recipe::parse(&with_version(3), false);
    assert!(
        matches!(
            result,
            Err(ModelError::RecipeVersion {
                found: 3,
                supported: 2
            })
        ),
        "got {result:?}"
    );
}

#[test]
fn version_1_is_an_error() {
    let result = recipe::parse(&with_version(1), false);
    assert!(
        matches!(
            result,
            Err(ModelError::RecipeVersion {
                found: 1,
                supported: 2
            })
        ),
        "got {result:?}"
    );
}

#[test]
fn unknown_key_names_the_key() {
    let (file, _) = build_orders().remove(0);
    let text = format!("{}\nunknown_key_xyz: 1\n", read_example(&file));
    match recipe::parse(&text, false) {
        Err(ModelError::Recipe { path, reason }) => {
            assert!(
                path.contains("unknown_key_xyz") || reason.contains("unknown_key_xyz"),
                "the error does not name the key: {path}: {reason}"
            );
        }
        other => panic!("expected ModelError::Recipe, got {other:?}"),
    }
}

#[test]
fn invalid_yaml_is_an_error() {
    let text = format!("{SCHEMA_LINE}\nversion: [2\n  : : {{\n");
    let result = recipe::parse(&text, false);
    assert!(
        matches!(result, Err(ModelError::Recipe { .. })),
        "got {result:?}"
    );
}
