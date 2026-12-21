//! Test: the domain fault event in the history (spec 026, story 1).
//!
//! The model is version 3 JSON text. A domain fault event `D` has a positive list and a
//! negative list of older events. The tests check the load errors (FR-019 to FR-021), the
//! derived paths and crops (FR-005, FR-015), the lists `faults` and `cut_by` that the history
//! derives, the unconformities, and the fold events (spec 025 FR-018, amended). Only the
//! public API is used.

#![cfg(feature = "recipe")]

pub mod common;

use common::TestFactory;
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::error::ModelError;
use loop_model_core::recipe::{CutEntry, Feature, Keep};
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

/// A unit event that starts the group `group`. The function of the group is a feature of
/// the same name, declared when `declared` is true.
fn group_unit(unit: &str, group: &str, declared: bool) -> Value {
    let mut block = json!({"name": group});
    if declared {
        block["feature"] = json!(group);
    }
    json!({"kind": "unit", "name": unit, "thickness": 10.0, "group": block})
}

/// A fault event.
fn fault(feature: &str) -> Value {
    json!({"kind": "fault", "feature": feature})
}

/// A fault event that acts on the named groups only.
fn fault_acts_on(feature: &str, groups: &[&str]) -> Value {
    json!({"kind": "fault", "feature": feature, "acts_on": groups})
}

/// An unconformity event.
fn unconformity(name: &str, kind: &str) -> Value {
    json!({"kind": "unconformity", "name": name, "type": kind})
}

/// A fold event with a frame.
fn fold_event(name: &str, frame: &str) -> Value {
    json!({"kind": "fold", "name": name, "frame": frame, "settings": {}})
}

/// A domain fault event.
fn domain(feature: &str, positive: &[&str], negative: &[&str]) -> Value {
    json!({"kind": "domain_fault", "feature": feature, "positive": positive, "negative": negative})
}

/// A fault feature.
fn fault_feature(name: &str) -> Value {
    json!({"kind": "fault", "name": name, "displacement": 1.0})
}

/// A domain fault feature.
fn domain_feature(name: &str) -> Value {
    json!({"kind": "domain_fault", "name": name})
}

/// A fold frame feature.
fn fold_frame(name: &str) -> Value {
    json!({"kind": "fold_frame", "name": name})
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

/// The path and the reason of a load error that must be a `Recipe` error.
fn recipe_error(result: Result<Model, ModelError>) -> (String, String) {
    match result {
        Err(ModelError::Recipe { path, reason }) => (path, reason),
        Err(other) => panic!("expected a Recipe error, got {other:?}"),
        Ok(_) => panic!("the load must fail"),
    }
}

/// Check that the load fails with a `Recipe` error whose reason has all `parts`.
#[track_caller]
fn assert_load_error(history: Vec<Value>, features: Vec<Value>, units: &[&str], parts: &[&str]) {
    let (path, reason) = recipe_error(load(&recipe(history, features, units)));
    assert!(path.starts_with("model.history["), "path {path}");
    for part in parts {
        assert!(reason.contains(part), "'{part}' is not in: {reason}");
    }
}

/// The feature `name` of the resolved recipe.
fn resolved<'a>(model: &'a Model, name: &str) -> &'a Feature {
    model
        .definition()
        .recipe()
        .model
        .features
        .iter()
        .flatten()
        .find(|f| f.name() == name)
        .unwrap_or_else(|| panic!("the resolved recipe has the feature {name}"))
}

/// The `cut_by` list of a feature of the resolved recipe.
fn cuts_of(model: &Model, name: &str) -> Vec<CutEntry> {
    match resolved(model, name) {
        Feature::Foliation(e) => e.cut_by.clone().unwrap_or_default(),
        Feature::Fault(e) => e.cut_by.clone().unwrap_or_default(),
        Feature::DomainFault(e) => e.cut_by.clone().unwrap_or_default(),
        other => panic!("{} has no cut_by", other.name()),
    }
}

/// The `faults` list of a feature of the resolved recipe, in restore order.
fn faults_of(model: &Model, name: &str) -> Vec<String> {
    match resolved(model, name) {
        Feature::Foliation(e) => e.faults.clone().unwrap_or_default(),
        Feature::DomainFault(e) => e.faults.clone().unwrap_or_default(),
        other => panic!("{} has no faults", other.name()),
    }
}

/// A crop at the value 0.
fn crop(feature: &str, keep: Keep) -> CutEntry {
    CutEntry {
        feature: feature.into(),
        keep,
        value: 0.0,
    }
}

/// The history of two groups g1 (unit a) and g2 (unit b) and the domain fault event D with
/// g1 in the positive list and g2 in the negative list.
fn two_groups() -> Vec<Value> {
    vec![
        group_unit("a", "g1", false),
        group_unit("b", "g2", false),
        domain("D", &["a"], &["b"]),
    ]
}

#[test]
fn s1_no_event_loads_as_before() {
    let history = vec![
        group_unit("a", "g1", false),
        unconformity("E1", "erode"),
        group_unit("b", "g2", false),
    ];
    let loaded = model(history, vec![domain_feature("D")], &["a", "b"]);
    // The erode cuts g1 by g2. No feature has a crop of D.
    for name in ["g1", "g2", "D"] {
        let cuts = cuts_of(&loaded, name);
        assert!(cuts.iter().all(|c| c.feature != "D"), "{name}: {cuts:?}");
    }
    assert!(cuts_of(&loaded, "D").is_empty());
}

#[test]
fn s1_event_with_both_lists_loads() {
    let loaded = model(two_groups(), vec![domain_feature("D")], &["a", "b"]);
    resolved(&loaded, "g1");
    resolved(&loaded, "g2");
}

#[test]
fn s1_older_event_in_no_list_is_an_error() {
    let history = vec![
        group_unit("a", "g1", false),
        group_unit("b", "g2", false),
        domain("D", &["a"], &[]),
    ];
    assert_load_error(
        history,
        vec![domain_feature("D")],
        &["a", "b"],
        &["b", "D", "is in no list"],
    );
}

#[test]
fn s1_older_event_in_both_lists_is_an_error() {
    let history = vec![
        group_unit("a", "g1", false),
        group_unit("b", "g2", false),
        domain("D", &["a", "b"], &["b"]),
    ];
    assert_load_error(
        history,
        vec![domain_feature("D")],
        &["a", "b"],
        &["b", "D", "is in both lists"],
    );
}

#[test]
fn s1_item_that_is_not_older_is_an_error() {
    let history = vec![
        group_unit("a", "g1", false),
        group_unit("b", "g2", false),
        domain("D", &["a"], &["b", "c"]),
        group_unit("c", "g3", false),
    ];
    assert_load_error(
        history,
        vec![domain_feature("D")],
        &["a", "b", "c"],
        &["c", "D", "is not an older event"],
    );
}

#[test]
fn s1_list_that_is_not_consecutive_is_an_error() {
    let history = vec![
        group_unit("a", "g1", false),
        group_unit("b", "g2", false),
        group_unit("c", "g3", false),
        domain("D", &["a", "c"], &["b"]),
    ];
    assert_load_error(
        history,
        vec![domain_feature("D")],
        &["a", "b", "c"],
        &["positive", "is not consecutive", "D"],
    );
}

#[test]
fn s1_fold_event_younger_than_the_event_is_an_error() {
    let mut history = two_groups();
    history.push(fold_event("f1", "s1"));
    let features = vec![domain_feature("D"), fold_frame("s1")];
    assert_load_error(
        history,
        features,
        &["a", "b"],
        &["f1", "D", "is younger than the domain fault event"],
    );
}

#[test]
fn s1_stated_relation_between_faults_of_the_two_lists_is_an_error() {
    let history = vec![
        group_unit("a", "g1", false),
        fault("F1"),
        group_unit("b", "g2", false),
        fault("F2"),
        domain("D", &["a", "F1"], &["b", "F2"]),
    ];
    let mut f2 = fault_feature("F2");
    f2["faults"] = json!(["F1"]);
    let features = vec![domain_feature("D"), fault_feature("F1"), f2];
    assert_load_error(
        history,
        features,
        &["a", "b"],
        &["F1", "F2", "D", "on the two sides of the domain fault"],
    );
}

#[test]
fn s1_acts_on_item_on_the_other_side_is_an_error() {
    let history = vec![
        group_unit("b", "g2", false),
        group_unit("a", "g1", false),
        fault_acts_on("F1", &["g2"]),
        domain("D", &["a", "F1"], &["b"]),
    ];
    let features = vec![domain_feature("D"), fault_feature("F1")];
    assert_load_error(
        history,
        features,
        &["a", "b"],
        &["g2", "F1", "D", "is on the other side of the domain fault"],
    );
}

#[test]
fn s1_group_function_gets_the_crop_of_its_side() {
    let loaded = model(two_groups(), vec![domain_feature("D")], &["a", "b"]);
    assert_eq!(cuts_of(&loaded, "g1"), [crop("D", Keep::Above)]);
    assert_eq!(cuts_of(&loaded, "g2"), [crop("D", Keep::Below)]);
}

#[test]
fn s1_lists_name_groups_and_units() {
    let history = vec![
        group_unit("a", "g1", false),
        group_unit("b", "g2", false),
        domain("D", &["g1"], &["g2"]),
    ];
    let loaded = model(history, vec![domain_feature("D")], &["a", "b"]);
    assert_eq!(cuts_of(&loaded, "g1"), [crop("D", Keep::Above)]);
    assert_eq!(cuts_of(&loaded, "g2"), [crop("D", Keep::Below)]);
}

#[test]
fn s1_older_fault_acts_only_on_its_side() {
    let history = vec![
        group_unit("b", "g2", false),
        group_unit("a", "g1", false),
        fault("F1"),
        domain("D", &["a", "F1"], &["b"]),
    ];
    let features = vec![domain_feature("D"), fault_feature("F1")];
    let loaded = model(history, features, &["a", "b"]);
    assert_eq!(faults_of(&loaded, "g1"), ["F1"]);
    assert!(faults_of(&loaded, "g2").is_empty());
    assert!(cuts_of(&loaded, "F1").contains(&crop("D", Keep::Above)));
}

#[test]
fn s1_younger_fault_acts_on_both_sides_and_on_the_domain_fault() {
    let mut history = two_groups();
    history.push(fault("F3"));
    let features = vec![domain_feature("D"), fault_feature("F3")];
    let loaded = model(history, features, &["a", "b"]);
    assert_eq!(faults_of(&loaded, "g1"), ["F3"]);
    assert_eq!(faults_of(&loaded, "g2"), ["F3"]);
    assert_eq!(faults_of(&loaded, "D"), ["F3"]);
}

#[test]
fn s1_younger_erode_truncates_the_domain_fault() {
    let mut history = two_groups();
    history.push(unconformity("E1", "erode"));
    history.push(group_unit("c", "g3", false));
    let loaded = model(history, vec![domain_feature("D")], &["a", "b", "c"]);
    let cut = CutEntry {
        feature: "g3".into(),
        keep: Keep::Below,
        value: 0.0,
    };
    assert_eq!(cuts_of(&loaded, "D"), [cut]);
}

#[test]
fn s1_end_of_a_list_ends_a_group() {
    // The unit b has no group block. Without the event it would join the group of a.
    let history = vec![
        group_unit("a", "g1", false),
        json!({"kind": "unit", "name": "b", "thickness": 10.0}),
        domain("D", &["a"], &["b"]),
    ];
    let loaded = model(history, vec![domain_feature("D")], &["a", "b"]);
    assert_eq!(cuts_of(&loaded, "g1"), [crop("D", Keep::Above)]);
    assert_eq!(cuts_of(&loaded, "b"), [crop("D", Keep::Below)]);
    let unconformities = loaded
        .definition()
        .relationships()
        .into_iter()
        .filter(|r| matches!(r, loop_model_core::Relationship::UnconformityBase { .. }))
        .count();
    assert_eq!(unconformities, 0);
}

#[test]
fn s1_explicit_domain_crop_replaces_the_derived_crop() {
    let mut g1 = json!({"kind": "foliation", "name": "g1"});
    g1["cut_by"] = json!([{"feature": "D", "value": 0.5, "keep": "above"}]);
    let history = vec![
        group_unit("a", "g1", true),
        group_unit("b", "g2", false),
        domain("D", &["a"], &["b"]),
    ];
    let loaded = model(history, vec![domain_feature("D"), g1], &["a", "b"]);
    let expected = CutEntry {
        feature: "D".into(),
        keep: Keep::Above,
        value: 0.5,
    };
    assert_eq!(cuts_of(&loaded, "g1"), [expected]);
    assert_eq!(cuts_of(&loaded, "g2"), [crop("D", Keep::Below)]);
}

#[test]
fn s1_other_explicit_cut_by_is_still_an_error() {
    let mut g1 = json!({"kind": "foliation", "name": "g1"});
    g1["cut_by"] = json!([{"feature": "g2", "value": 0.0, "keep": "below"}]);
    let history = vec![
        group_unit("a", "g1", true),
        group_unit("b", "g2", false),
        domain("D", &["a"], &["b"]),
    ];
    let text = recipe(history, vec![domain_feature("D"), g1], &["a", "b"]);
    let (_, reason) = recipe_error(load(&text));
    assert!(reason.contains("g1"), "'g1' is not in: {reason}");
}

#[test]
fn s1_nested_event_gives_both_crops_outer_first() {
    let history = vec![
        group_unit("c", "g3", false),
        group_unit("a", "g1", false),
        group_unit("b", "g2", false),
        domain("D2", &["a"], &["b"]),
        domain("D", &["D2"], &["c"]),
    ];
    let features = vec![domain_feature("D"), domain_feature("D2")];
    let loaded = model(history, features, &["a", "b", "c"]);
    assert_eq!(
        cuts_of(&loaded, "g1"),
        [crop("D", Keep::Above), crop("D2", Keep::Above)]
    );
    assert_eq!(
        cuts_of(&loaded, "g2"),
        [crop("D", Keep::Above), crop("D2", Keep::Below)]
    );
    assert_eq!(cuts_of(&loaded, "g3"), [crop("D", Keep::Below)]);
    // The inner domain fault is in the positive list of the outer one: it gets the crop.
    assert_eq!(cuts_of(&loaded, "D2"), [crop("D", Keep::Above)]);
}

/// The frame of the fold block of a group function, or none.
fn fold_frame_of(model: &Model, name: &str) -> Option<String> {
    match resolved(model, name) {
        Feature::Foliation(e) => e.fold.as_ref().map(|f| f.fold_frame.clone()),
        Feature::FoldedFoliation(e) => Some(e.fold_frame.clone()),
        other => panic!("{} is not a group function", other.name()),
    }
}

#[test]
fn s1_fold_event_folds_only_its_side() {
    let history = vec![
        group_unit("b", "g2", false),
        group_unit("a", "g1", false),
        fold_event("f1", "s1"),
        domain("D", &["a", "f1"], &["b"]),
    ];
    let features = vec![domain_feature("D"), fold_frame("s1")];
    let loaded = model(history, features, &["a", "b"]);
    assert_eq!(fold_frame_of(&loaded, "g1").as_deref(), Some("s1"));
    assert_eq!(fold_frame_of(&loaded, "g2"), None);
}

#[test]
fn s1_fold_in_the_other_list_does_not_count() {
    // The group g2 is older than f1 and f2, but only f2 is on its side: no error.
    let history = vec![
        group_unit("n", "g2", false),
        fold_event("f2", "s2"),
        group_unit("p", "g1", false),
        fold_event("f1", "s1"),
        domain("D", &["p", "f1"], &["n", "f2"]),
    ];
    let features = vec![domain_feature("D"), fold_frame("s1"), fold_frame("s2")];
    let loaded = model(history, features, &["n", "p"]);
    assert_eq!(fold_frame_of(&loaded, "g1").as_deref(), Some("s1"));
    assert_eq!(fold_frame_of(&loaded, "g2").as_deref(), Some("s2"));
}

#[test]
fn s1_unit_after_the_event_with_no_unconformity_is_an_error() {
    // The unit c is younger than the event D, which ends the lists. The units b and c would
    // be in two groups with no contact between them.
    for c in [
        json!({"kind": "unit", "name": "c", "thickness": 10.0}),
        group_unit("c", "g3", false),
    ] {
        let history = vec![
            group_unit("a", "g1", false),
            group_unit("b", "g2", false),
            domain("D", &["a"], &["b"]),
            c,
        ];
        assert_load_error(
            history,
            vec![domain_feature("D")],
            &["a", "b", "c"],
            &["D", "'b'", "'c'", "unconformity"],
        );
    }
}

#[test]
fn s1_group_with_a_default_name_is_found_by_that_name() {
    // The group block has no `name`: the group takes the name of its first unit. A list that
    // names the group has all units of the group.
    let history = vec![
        json!({"kind": "unit", "name": "a", "thickness": 10.0, "group": {"feature": "g1"}}),
        json!({"kind": "unit", "name": "a2", "thickness": 10.0}),
        group_unit("b", "g2", false),
        domain("D", &["a"], &["b"]),
    ];
    let g1 = json!({"kind": "foliation", "name": "g1"});
    let loaded = model(history, vec![domain_feature("D"), g1], &["a", "a2", "b"]);
    assert_eq!(cuts_of(&loaded, "g1"), [crop("D", Keep::Above)]);
    assert_eq!(cuts_of(&loaded, "g2"), [crop("D", Keep::Below)]);
}
