//! Test: read the recipe examples of spec 012 and compare the build order with Python.
//!
//! The Python script `tests/native/make_build_orders.py` writes the version 2 recipe
//! files and the file `build_orders.json`. The tests read the version 3 recipe that the
//! converter makes from each file.

#![cfg(feature = "recipe")]

pub mod common;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use common::TestFactory;
use common::v3::v3_recipe;
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::error::ModelError;
use loop_model_core::history::parse_history;
use loop_model_core::recipe::Feature;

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

/// Read the version 2 text of one example recipe file.
fn read_example(file: &str) -> String {
    std::fs::read_to_string(data_dir().join(file)).expect("the example recipe must exist")
}

/// Return the path of the version 3 recipe of one example.
///
/// The lock makes one converter run at a time, so two tests do not write the same result.
fn example_v3(file: &str) -> PathBuf {
    static LOCK: Mutex<()> = Mutex::new(());
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    v3_recipe(&data_dir().join(file))
}

/// Read the version 3 text of one example recipe file.
fn read_example_v3(file: &str) -> String {
    std::fs::read_to_string(example_v3(file)).expect("the version 3 recipe must exist")
}

#[test]
fn every_example_recipe_parses() {
    for (file, _) in build_orders() {
        let text = read_example_v3(&file);
        let json = file.ends_with(".json");
        if let Err(error) = parse_history(&text, json) {
            panic!("{file} does not parse: {error}");
        }
    }
}

/// Return the names that a feature needs to build: the faults that act on it, its fold
/// frame, and the faults that it abuts or splays from.
fn build_needs_of(feature: &Feature) -> Vec<String> {
    let value = serde_json::to_value(feature).expect("a feature is JSON");
    let strings = |key: &str| -> Vec<String> {
        value
            .get(key)
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
            .filter_map(|n| n.as_str().map(str::to_string))
            .collect()
    };
    let mut needs = strings("faults");
    needs.extend(strings("splays"));
    needs.extend(names_in(&value, "abuts", "fault"));
    let frame = value
        .get("fold_frame")
        .or_else(|| value.get("fold").and_then(|f| f.get("fold_frame")))
        .and_then(|n| n.as_str());
    needs.extend(frame.map(str::to_string));
    needs
}

/// Return the names in the list `list` of a feature value, each from the key `key`.
fn names_in(value: &serde_json::Value, list: &str, key: &str) -> Vec<String> {
    value
        .get(list)
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .filter_map(|e| e.get(key).and_then(|n| n.as_str()).map(str::to_string))
        .collect()
}

/// Return the names that the cuts and regions of a feature use. A cut by the feature
/// itself is not in the list.
fn region_needs_of(feature: &Feature) -> Vec<String> {
    let value = serde_json::to_value(feature).expect("a feature is JSON");
    let mut needs = names_in(&value, "cut_by", "feature");
    needs.extend(names_in(&value, "regions", "feature"));
    needs.retain(|n| n != feature.name());
    needs
}

/// Check that `order` is a valid build order. Each name that a feature needs to build
/// comes before the feature. A used feature can have a cut or a region: the source of
/// that cut or region also comes before the user. `file` is the name of the example,
/// for the message.
fn assert_valid_order(model: &Model, order: &[String], file: &str) {
    let features = model.recipe().model.features.as_deref().unwrap_or(&[]);
    let find = |name: &str| features.iter().find(|f| f.name() == name);
    for feature in features {
        let at = order
            .iter()
            .position(|n| n == feature.name())
            .unwrap_or_else(|| panic!("{file}: {} is not in the order", feature.name()));
        for used in build_needs_of(feature) {
            let mut before = vec![used.clone()];
            before.extend(find(&used).map(region_needs_of).unwrap_or_default());
            for need in before.into_iter().filter(|n| n != feature.name()) {
                let place = order.iter().position(|n| *n == need);
                assert!(
                    place.is_some_and(|p| p < at),
                    "{file}: {need} must build before {}",
                    feature.name()
                );
            }
        }
    }
}

#[test]
fn build_order_equals_python_or_follows_the_history() {
    let opts = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    for (file, expected) in build_orders() {
        let model =
            Model::from_recipe_file(&example_v3(&file), Arc::new(TestFactory), opts.clone())
                .unwrap_or_else(|e| panic!("load {file}: {e}"));
        let order = model.recipe().build_order().expect("build order");
        if model.source().model.history.is_empty() {
            assert_eq!(order, expected, "build order of {file}");
        } else {
            // The history gives the order of the groups, so the order can differ from Python.
            // For example, in basic_6 Python builds `strati2` first, then `fault`, then
            // `strati`, `strati3`, `nconf` and `strati4`. Rust builds `fault` first, then
            // `strati2`, `strati3`, `nconf`, `strati4` and `strati` last. `build_order` has
            // no edge for a plain `cut_by` source, so both orders are valid.
            let mut names = order.clone();
            let mut expected = expected;
            names.sort();
            expected.sort();
            assert_eq!(names, expected, "features of {file}");
            assert_valid_order(&model, &order, &file);
        }
    }
}

/// Return the text of the first example with the line `version:` changed. `text` is the
/// text of the example.
fn with_version(text: &str, version: u32) -> String {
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
    lines.join(
        "
",
    ) + "
"
}

/// Return the first example as version 3 text.
fn first_v3() -> String {
    let (file, _) = build_orders().remove(0);
    read_example_v3(&file)
}

#[test]
fn version_2_is_an_error_that_names_the_converter() {
    // The text is the version 2 text of an example, as the file has it.
    let (file, _) = build_orders().remove(0);
    let result = parse_history(&read_example(&file), false);
    match result {
        Err(error @ ModelError::RecipeVersion { .. }) => {
            assert!(matches!(
                error,
                ModelError::RecipeVersion {
                    found: 2,
                    supported: 3
                }
            ));
            assert!(
                error.to_string().contains("loop-model convert"),
                "the text does not name the converter: {error}"
            );
        }
        other => panic!("got {other:?}"),
    }
}

#[test]
fn version_1_is_an_error() {
    let result = parse_history(&with_version(&first_v3(), 1), false);
    assert!(
        matches!(
            result,
            Err(ModelError::RecipeVersion {
                found: 1,
                supported: 3
            })
        ),
        "got {result:?}"
    );
}

#[test]
fn version_4_is_an_error() {
    let result = parse_history(&with_version(&first_v3(), 4), false);
    assert!(
        matches!(
            result,
            Err(ModelError::RecipeVersion {
                found: 4,
                supported: 3
            })
        ),
        "got {result:?}"
    );
}

#[test]
fn unknown_key_names_the_key() {
    let (file, _) = build_orders().remove(0);
    let text = format!("{}\nunknown_key_xyz: 1\n", read_example_v3(&file));
    match parse_history(&text, false) {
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
    let result = parse_history(&text, false);
    assert!(
        matches!(result, Err(ModelError::Recipe { .. })),
        "got {result:?}"
    );
}
