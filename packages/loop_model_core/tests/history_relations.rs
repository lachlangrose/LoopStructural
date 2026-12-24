//! Test: the relations of the history through the public API (SC-004, story 2).
//!
//! The model is version 3 JSON text with the history G0 (a, b), erode E1, G1 (c, d), faults
//! F1 and F2, onlap O1, G2 (e) and fault F3. Only the public API is used.

#![cfg(feature = "recipe")]

pub mod common;

use common::TestFactory;
use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::error::ModelError;
use loop_model_core::recipe::{CutEntry, Feature, Keep, UnconformityType};
use loop_model_core::{EventKind, Relationship};
use serde_json::{Value, json};
use std::sync::Arc;

/// An inline model table with one `inside` row for each unit.
fn model_table(units: &[&str]) -> Value {
    let data: Vec<Value> = units
        .iter()
        .enumerate()
        .map(|(i, u)| {
            json!([
                u,
                "inside",
                100.0 + 10.0 * i as f64,
                100.0,
                100.0,
                null,
                null,
                null,
                null
            ])
        })
        .collect();
    json!({"kind": "inline", "dataframe": {
        "columns": ["unit", "kind", "X", "Y", "Z", "vx", "vy", "vz", "thickness"],
        "data": data}})
}

/// A unit event.
fn unit(name: &str) -> Value {
    json!({"kind": "unit", "name": name, "thickness": 10.0})
}

/// An unconformity event.
fn unconformity(name: &str, kind: &str) -> Value {
    json!({"kind": "unconformity", "name": name, "type": kind})
}

/// A fault event.
fn fault(feature: &str) -> Value {
    json!({"kind": "fault", "feature": feature})
}

/// A fault event that acts on the named groups only.
fn fault_acts_on(feature: &str, groups: &[&str]) -> Value {
    json!({"kind": "fault", "feature": feature, "acts_on": groups})
}

/// A fault feature.
fn fault_feature(name: &str) -> Value {
    json!({"kind": "fault", "name": name, "displacement": 1.0})
}

/// The text of a recipe. `units` are the names of the units for the model table.
fn recipe(history: Vec<Value>, features: Vec<Value>, units: &[&str]) -> String {
    json!({
        "schema": "LoopStructural.GeologicalModelRecipe",
        "version": 3,
        "model": {
            "bounding_box": {"origin": [0, 0, 0], "maximum": [1000, 1000, 1000], "nsteps": [5, 5, 5]},
            "data_source": model_table(units),
            "history": history,
            "features": features,
            "frame_model": "scalar",
        },
    })
    .to_string()
}

/// Load a model from a recipe text with the test factory.
fn load(text: &str) -> Result<Model, ModelError> {
    let opts = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    Model::from_recipe_str(text, true, None, Arc::new(TestFactory), opts)
}

/// Load a model that must be valid.
fn model(history: Vec<Value>, features: Vec<Value>, units: &[&str]) -> Model {
    load(&recipe(history, features, units)).expect("the recipe is valid")
}

/// The test model: G0 (a, b), erode E1, G1 (c, d), faults F1 and F2, onlap O1, G2 (e), fault F3.
fn test_model() -> Model {
    let history = vec![
        unit("a"),
        unit("b"),
        unconformity("E1", "erode"),
        unit("c"),
        unit("d"),
        fault("F1"),
        fault("F2"),
        unconformity("O1", "onlap"),
        unit("e"),
        fault("F3"),
    ];
    let features = vec![
        fault_feature("F1"),
        fault_feature("F2"),
        fault_feature("F3"),
    ];
    model(history, features, &["a", "b", "c", "d", "e"])
}

/// A fault acts on a target.
fn acts(target: &str, fault: &str) -> Relationship {
    Relationship::FaultActs {
        target: target.into(),
        fault: fault.into(),
    }
}

/// A cut of a target.
fn cut(target: &str, feature: &str, keep: Keep, value: f64) -> Relationship {
    Relationship::Cut {
        target: target.into(),
        entry: CutEntry {
            feature: feature.into(),
            keep,
            value,
        },
    }
}

/// An unconformity base.
fn base(feature: &str, value: f64, kind: UnconformityType) -> Relationship {
    Relationship::UnconformityBase {
        feature: feature.into(),
        value,
        kind,
    }
}

/// Compare two lists as sets. The lists must also have the same length.
#[track_caller]
fn assert_same(actual: &[Relationship], expected: &[Relationship]) {
    let missing: Vec<_> = expected.iter().filter(|e| !actual.contains(e)).collect();
    let extra: Vec<_> = actual.iter().filter(|a| !expected.contains(a)).collect();
    assert!(
        missing.is_empty() && extra.is_empty() && actual.len() == expected.len(),
        "missing {missing:?}, extra {extra:?}, {} found, {} expected",
        actual.len(),
        expected.len()
    );
}

/// The `faults` list of a feature of the resolved recipe, in restore order.
fn faults_of(model: &Model, name: &str) -> Vec<String> {
    let feature = model
        .recipe()
        .model
        .features
        .iter()
        .flatten()
        .find(|f| f.name() == name)
        .unwrap_or_else(|| panic!("the recipe has the feature {name}"));
    match feature {
        Feature::Foliation(e) => e.faults.clone().unwrap_or_default(),
        other => panic!("{} is not a group function", other.name()),
    }
}

/// Whether the resolved recipe has a feature of this name and kind of fault.
fn is_fault(model: &Model, name: &str) -> bool {
    let features = model.recipe().model.features.iter().flatten();
    features
        .into_iter()
        .any(|f| f.name() == name && matches!(f, Feature::Fault(_)))
}

#[test]
fn relations_of_the_test_model() {
    let model = test_model();
    let expected = [
        // Each fault acts on each group with all units before it. The latest fault is first.
        acts("a", "F3"),
        acts("a", "F2"),
        acts("a", "F1"),
        acts("c", "F3"),
        acts("c", "F2"),
        acts("c", "F1"),
        acts("e", "F3"),
        // E1 cuts G0. O1 cuts G0 again (it is not directly below) and G2 from above.
        cut("a", "c", Keep::Below, 0.0),
        cut("a", "c", Keep::Below, 20.0),
        cut("e", "c", Keep::Above, 20.0),
        base("c", 0.0, UnconformityType::Erosional),
        base("c", 20.0, UnconformityType::Onlap),
    ];
    assert_same(&model.definition().relationships(), &expected);
    // The restore order: the larger position first.
    assert_eq!(faults_of(&model, "a"), ["F3", "F2", "F1"]);
    assert_eq!(faults_of(&model, "c"), ["F3", "F2", "F1"]);
    assert_eq!(faults_of(&model, "e"), ["F3"]);
}

#[test]
fn relations_no_relation_between_faults_of_one_level() {
    let model = test_model();
    for relation in model.definition().relationships() {
        match relation {
            Relationship::Abut { target, .. } | Relationship::Splay { target, .. } => {
                panic!("the fault {target} has an abut or a splay")
            }
            Relationship::FaultActs { target, .. } | Relationship::Cut { target, .. } => {
                assert!(
                    !["F1", "F2", "F3"].contains(&target.as_str()),
                    "the fault {target} is a target"
                );
            }
            _ => {}
        }
    }
    assert!(is_fault(&model, "F1") && is_fault(&model, "F2"));
}

#[test]
fn relations_acts_on_wins() {
    let history = vec![
        unit("a"),
        unit("b"),
        unconformity("E1", "erode"),
        unit("c"),
        fault_acts_on("F3", &["c"]),
    ];
    let model = model(history, vec![fault_feature("F3")], &["a", "b", "c"]);
    let expected = [
        acts("c", "F3"),
        cut("a", "c", Keep::Below, 0.0),
        base("c", 0.0, UnconformityType::Erosional),
    ];
    assert_same(&model.definition().relationships(), &expected);
    assert!(faults_of(&model, "a").is_empty());
    assert_eq!(faults_of(&model, "c"), ["F3"]);
}

#[test]
fn relations_truncates_wins() {
    let erode = json!({"kind": "unconformity", "name": "E1", "type": "erode", "truncates": ["F9"]});
    let history = vec![unit("a"), fault("F0"), fault("F9"), erode, unit("c")];
    let features = vec![fault_feature("F0"), fault_feature("F9")];
    let model = model(history, features, &["a", "c"]);
    let expected = [
        cut("F9", "c", Keep::Below, 0.0),
        acts("a", "F9"),
        acts("a", "F0"),
        cut("a", "c", Keep::Below, 0.0),
        base("c", 0.0, UnconformityType::Erosional),
    ];
    assert_same(&model.definition().relationships(), &expected);
    assert_eq!(faults_of(&model, "a"), ["F9", "F0"]);
}

#[test]
fn relations_erode_truncates_the_earlier_faults_and_onlap_none() {
    let history = vec![
        unit("a"),
        fault("F0"),
        unconformity("E1", "erode"),
        unit("c"),
    ];
    let erode = model(history, vec![fault_feature("F0")], &["a", "c"]);
    let relations = erode.definition().relationships();
    assert!(relations.contains(&cut("F0", "c", Keep::Below, 0.0)));
    let history = vec![
        unit("a"),
        fault("F0"),
        unconformity("O1", "onlap"),
        unit("c"),
    ];
    let onlap = model(history, vec![fault_feature("F0")], &["a", "c"]);
    let relations = onlap.definition().relationships();
    let cuts_fault = relations
        .iter()
        .any(|r| matches!(r, Relationship::Cut { target, .. } if target == "F0"));
    assert!(!cuts_fault, "an onlap does not truncate a fault");
}

#[test]
fn relations_fault_inside_a_group_is_a_load_error() {
    let history = vec![
        json!({"kind": "unit", "name": "a", "thickness": 10.0, "group": {"name": "g"}}),
        fault("F1"),
        unit("b"),
    ];
    let text = recipe(history, vec![fault_feature("F1")], &["a", "b"]);
    match load(&text) {
        Err(ModelError::Recipe { path, reason }) => {
            assert_eq!(path, "model.history[1]");
            for part in ["F1", "'a'", "'b'", "add an unconformity", "move the event"] {
                assert!(reason.contains(part), "'{part}' is not in: {reason}");
            }
        }
        Err(other) => panic!("expected a Recipe error, got {other:?}"),
        Ok(_) => panic!("the load must fail"),
    }
}

/// The rows of a table of the group `p` in interfaces mode.
fn interface_rows() -> Value {
    let net = |z: f64| -> Vec<[f64; 3]> {
        let mut out = Vec::new();
        for x in [100.0, 500.0, 900.0] {
            for y in [100.0, 500.0, 900.0] {
                out.push([x, y, z]);
            }
        }
        out
    };
    let mut data: Vec<Value> = Vec::new();
    for (kind, z) in [("base", 300.0), ("top", 500.0)] {
        for p in net(z) {
            data.push(json!(["p", kind, p[0], p[1], p[2], null, null, null, null]));
        }
    }
    for z in [200.0, 500.0, 800.0] {
        for p in net(z) {
            data.push(json!([
                "p",
                "orientation",
                p[0],
                p[1],
                p[2],
                0.0,
                0.0,
                1.0,
                null
            ]));
        }
    }
    json!({"kind": "inline", "dataframe": {
        "columns": ["unit", "kind", "X", "Y", "Z", "vx", "vy", "vz", "thickness"],
        "data": data}})
}

/// A model with a fold and an intrusion placeholder, and the real methods.
fn placeholder_model(placeholders: Vec<Value>) -> Model {
    let mut history = vec![
        json!({"kind": "unit", "name": "p", "group": {"name": "m", "settings": {"nelements": 1000}}}),
        json!({"kind": "unit", "name": "q"}),
    ];
    history.extend(placeholders);
    let text = json!({
        "schema": "LoopStructural.GeologicalModelRecipe",
        "version": 3,
        "model": {
            "bounding_box": {"origin": [0, 0, 0], "maximum": [1000, 1000, 1000], "nsteps": [5, 5, 5]},
            "data_source": interface_rows(),
            "history": history,
        },
    })
    .to_string();
    let opts = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    Model::from_recipe_str(&text, true, None, Arc::new(StandardFactory), opts).expect("model")
}

#[test]
fn relations_placeholders_are_events_and_not_built() {
    let placeholders = vec![
        json!({"kind": "fold", "name": "fold_1"}),
        json!({"kind": "intrusion", "name": "intrusion_1"}),
    ];
    let mut with = placeholder_model(placeholders);
    let mut without = placeholder_model(vec![]);
    let events = with.definition().events();
    let kind_of = |name: &str| {
        events
            .iter()
            .find(|e| e.name == name)
            .map(|e| e.kind.clone())
    };
    assert_eq!(kind_of("fold_1"), Some(EventKind::Fold));
    assert_eq!(kind_of("intrusion_1"), Some(EventKind::Intrusion));
    let report = with.update().expect("update");
    // A fold with no frame is a supported placeholder: it is no event that is not built.
    assert!(!report.not_built_events.contains(&"fold_1".to_string()));
    assert!(report.not_built_events.contains(&"intrusion_1".to_string()));
    without.update().expect("update");
    let points = [
        500.0, 500.0, 100.0, 500.0, 500.0, 400.0, 500.0, 500.0, 900.0,
    ];
    let ids = with
        .evaluate_ids(&points)
        .expect("the placeholders do not fail the lookup");
    assert_eq!(ids.len(), 3);
    assert_eq!(ids, without.evaluate_ids(&points).expect("ids"));
}
