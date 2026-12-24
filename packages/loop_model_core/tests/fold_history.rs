//! Test: supplied fold profiles and the positional folds of the history (spec 025, S3).
//!
//! The model is version 3 JSON text. A fold event with a frame folds the function of each
//! older group (FR-018). Only the public API is used.
//!
//! - Case (1): supplied profiles load, round-trip with `save` and are checked.
//! - Case (2): a recipe with no new key loads and builds as before (FR-022).
//! - Cases (3) to (8): the positional fold of the group functions (FR-018, OP10).
//! - Case (9): the impact of a `Replace` of a fold event.

#![cfg(feature = "recipe")]

pub mod common;

use common::TestFactory;
use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::edit::HistoryEdit;
use loop_model_core::error::ModelError;
use loop_model_core::history::HistoryEvent;
use loop_model_core::recipe::{Feature, FoldBlock, SuppliedProfile, TrigonometricParams};
use loop_model_core::{Edit, Effect};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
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

/// A unit event that starts the group `group`. A declared feature `s0` is the function.
fn group_unit(unit: &str, group: &str, declared: bool) -> Value {
    let mut block = json!({"name": group});
    if declared {
        block["feature"] = json!(group);
    }
    json!({"kind": "unit", "name": unit, "thickness": 10.0, "group": block})
}

/// A fold event with a frame and fold settings.
fn fold_event(name: &str, frame: &str, settings: Value) -> Value {
    json!({"kind": "fold", "name": name, "frame": frame, "settings": settings})
}

/// A fold frame feature.
fn fold_frame(name: &str) -> Value {
    json!({"kind": "fold_frame", "name": name})
}

/// A folded foliation feature with a frame and settings.
fn folded_foliation(name: &str, frame: &str, settings: Value) -> Value {
    json!({"kind": "folded_foliation", "name": name, "fold_frame": frame, "settings": settings})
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

/// The options of each load.
fn options() -> LoadOptions {
    LoadOptions {
        solved_fields: false,
        threads: 1,
    }
}

/// Load a model from a recipe text with the test factory. `json` is false for YAML text.
fn load_text(text: &str, json: bool) -> Result<Model, ModelError> {
    Model::from_recipe_str(text, json, None, Arc::new(TestFactory), options())
}

/// Load a model that must be valid.
fn model(history: Vec<Value>, features: Vec<Value>, units: &[&str]) -> Model {
    load_text(&recipe(history, features, units), true).expect("the recipe is valid")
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

/// The feature `name` of the source recipe (before the resolve).
fn declared<'a>(model: &'a Model, name: &str) -> &'a Feature {
    model
        .source()
        .model
        .features
        .iter()
        .flatten()
        .find(|f| f.name() == name)
        .unwrap_or_else(|| panic!("the source has the feature {name}"))
}

/// The fold block of a foliation of the resolved recipe.
fn fold_block<'a>(model: &'a Model, name: &str) -> &'a FoldBlock {
    match resolved(model, name) {
        Feature::Foliation(e) => e
            .fold
            .as_ref()
            .unwrap_or_else(|| panic!("{name} has no fold block")),
        other => panic!("{} is not a foliation", other.name()),
    }
}

/// The error of a load that must fail with a `Recipe` error: its path and reason.
#[track_caller]
fn recipe_error(result: Result<Model, ModelError>) -> (String, String) {
    match result {
        Err(ModelError::Recipe { path, reason }) => (path, reason),
        Err(other) => panic!("expected a Recipe error, got {other:?}"),
        Ok(_) => panic!("the load must fail"),
    }
}

/// A recipe with a folded foliation `s0` that has the settings `settings`.
fn profile_recipe(settings: Value) -> String {
    let features = vec![fold_frame("s1"), folded_foliation("s0", "s1", settings)];
    recipe(vec![group_unit("u0", "s0", true)], features, &["u0"])
}

/// A Fourier profile as JSON.
fn fourier(w: f64) -> Value {
    json!({"type": "FOURIER_SERIES", "c0": 0.1, "c1": 0.5, "c2": -0.25, "w": w})
}

/// A trigonometric profile as JSON.
fn trigonometric() -> Value {
    json!({"type": "TRIGONOMETRIC", "origin": 0.5, "wavelength": 3.0,
        "inflectionpointangle_min": -0.5, "inflectionpointangle_max": 0.75})
}

/// The folder of one test.
fn folder(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("fold_history")
        .join(name);
    if dir.exists() {
        fs::remove_dir_all(&dir).expect("remove old folder");
    }
    fs::create_dir_all(&dir).expect("folder");
    dir
}

/// The limb profile and the axis profile of the folded foliation `s0`.
fn profiles(model: &Model) -> (Option<SuppliedProfile>, Option<SuppliedProfile>) {
    match resolved(model, "s0") {
        Feature::FoldedFoliation(e) => {
            let s = e.settings.as_ref().expect("settings of s0");
            (s.limb_profile.clone(), s.axis_profile.clone())
        }
        other => panic!("{} is not a folded foliation", other.name()),
    }
}

#[test]
fn profiles_load_and_round_trip() {
    let settings = json!({"limb_profile": fourier(4.0), "axis_profile": trigonometric()});
    let loaded = load_text(&profile_recipe(settings), true).expect("the recipe is valid");
    let (limb, axis) = profiles(&loaded);
    assert!(matches!(limb, Some(SuppliedProfile::FourierSeries(p)) if p.w == 4.0 && p.c1 == 0.5));
    assert_eq!(
        axis,
        Some(SuppliedProfile::Trigonometric(TrigonometricParams {
            origin: 0.5,
            wavelength: 3.0,
            inflectionpointangle_min: -0.5,
            inflectionpointangle_max: 0.75,
        }))
    );
    let path = folder("round_trip").join("recipe.yaml");
    loaded.save(&path).expect("save");
    let again = Model::from_recipe_file(&path, Arc::new(TestFactory), options()).expect("load");
    assert!(again.definition() == loaded.definition());
    assert_eq!(profiles(&again), profiles(&loaded));
}

#[test]
fn profiles_with_w_zero_are_refused() {
    let settings = json!({"limb_profile": fourier(0.0)});
    let (path, reason) = recipe_error(load_text(&profile_recipe(settings), true));
    assert_eq!(path, "s0.settings.limb_profile", "reason: {reason}");
}

#[test]
fn profiles_with_a_zero_wavelength_are_refused() {
    let mut profile = trigonometric();
    profile["wavelength"] = json!(0.0);
    let settings = json!({"limb_profile": profile});
    let (path, reason) = recipe_error(load_text(&profile_recipe(settings), true));
    assert_eq!(path, "s0.settings.limb_profile", "reason: {reason}");
}

#[test]
fn profiles_with_a_nan_are_refused() {
    // JSON has no NaN. YAML flow text does: the placeholder becomes `.nan`.
    let settings = json!({"limb_profile": fourier(-987654.5)});
    let text = profile_recipe(settings).replace("-987654.5", ".nan");
    let (path, reason) = recipe_error(load_text(&text, false));
    assert_eq!(path, "s0.settings.limb_profile", "reason: {reason}");
}

#[test]
fn profiles_with_an_unknown_key_are_refused() {
    let mut profile = fourier(4.0);
    profile["c3"] = json!(1.0);
    let settings = json!({"limb_profile": profile});
    let (path, reason) = recipe_error(load_text(&profile_recipe(settings), true));
    // The parser refuses the key before the load check runs: the path is the feature entry.
    assert!(path.starts_with("model.features["), "path {path}");
    assert!(reason.contains("c3"), "reason: {reason}");
}

#[test]
fn recipe_with_no_new_key_loads_and_builds() {
    let placeholder = json!({"kind": "fold", "name": "f1"});
    let history = vec![
        json!({"kind": "unit", "name": "a", "thickness": 10.0, "group": {"name": "g"}}),
        placeholder,
    ];
    let text = recipe(history, vec![], &["a"]);
    let mut loaded =
        Model::from_recipe_str(&text, true, None, Arc::new(StandardFactory), options())
            .expect("the recipe is valid");
    let report = loaded.update().expect("update");
    assert!(report.blocked.is_empty(), "blocked: {:?}", report.blocked);
    // The fold event has no frame: no feature gets a fold.
    match resolved(&loaded, "g") {
        Feature::Foliation(e) => assert!(e.fold.is_none()),
        other => panic!("{} is not a foliation", other.name()),
    }
}

#[test]
fn fold_event_folds_the_older_foliation() {
    let history = vec![
        group_unit("u0", "s0", false),
        fold_event("f1", "s1", json!({"limb_wl": 500.0})),
    ];
    let loaded = model(history, vec![fold_frame("s1")], &["u0"]);
    let block = fold_block(&loaded, "s0");
    assert_eq!(block.fold_frame, "s1");
    let settings = block.settings.as_ref().expect("fold settings");
    assert_eq!(settings.limb_wl, Some(500.0));
    // The source is not changed: the resolved recipe is never saved.
    match loaded.source().model.features.as_deref().unwrap_or(&[]) {
        [Feature::FoldFrame(_)] => {}
        other => panic!("the source features changed: {other:?}"),
    }
}

#[test]
fn own_fold_frame_wins_and_settings_merge() {
    let history = vec![
        group_unit("u0", "s0", true),
        fold_event("f1", "s1", json!({"limb_wl": 500.0, "svario": true})),
    ];
    let features = vec![
        fold_frame("s1"),
        fold_frame("s2"),
        folded_foliation("s0", "s2", json!({"limb_wl": 100.0})),
    ];
    let loaded = model(history, features, &["u0"]);
    match resolved(&loaded, "s0") {
        Feature::FoldedFoliation(e) => {
            assert_eq!(e.fold_frame, "s2");
            let s = e.settings.as_ref().expect("settings");
            assert_eq!(s.limb_wl, Some(100.0));
            assert_eq!(s.svario, Some(true));
        }
        other => panic!("{} is not a folded foliation", other.name()),
    }
}

/// The history of 2 fold events younger than the group `s0`.
fn two_events() -> Vec<Value> {
    vec![
        group_unit("u0", "s0", false),
        fold_event("f1", "s1", json!({})),
        fold_event("f2", "s2", json!({})),
    ]
}

#[test]
fn two_fold_events_need_an_own_frame() {
    let features = vec![fold_frame("s1"), fold_frame("s2")];
    let text = recipe(two_events(), features, &["u0"]);
    let (path, reason) = recipe_error(load_text(&text, true));
    assert!(path.starts_with("model.history["), "path {path}");
    for part in ["s0", "f1", "f2"] {
        assert!(reason.contains(part), "'{part}' is not in: {reason}");
    }
}

#[test]
fn two_fold_events_with_an_own_frame_are_no_error() {
    let mut history = two_events();
    history[0] = group_unit("u0", "s0", true);
    let features = vec![
        fold_frame("s1"),
        fold_frame("s2"),
        folded_foliation("s0", "s2", json!({})),
    ];
    let loaded = model(history, features, &["u0"]);
    match resolved(&loaded, "s0") {
        Feature::FoldedFoliation(e) => assert_eq!(e.fold_frame, "s2"),
        other => panic!("{} is not a folded foliation", other.name()),
    }
}

#[test]
fn faults_and_fold_frames_are_not_folded() {
    let history = vec![
        group_unit("u0", "s0", false),
        json!({"kind": "fault", "feature": "ft"}),
        fold_event("f1", "s1", json!({"limb_wl": 500.0})),
    ];
    let features = vec![
        fold_frame("s1"),
        fold_frame("s3"),
        json!({"kind": "fault", "name": "ft", "displacement": 1.0}),
    ];
    let loaded = model(history, features, &["u0"]);
    // The event acts on the group function.
    assert_eq!(fold_block(&loaded, "s0").fold_frame, "s1");
    // It does not act on the fault, nor on a fold frame.
    for name in ["ft", "s1", "s3"] {
        assert!(resolved(&loaded, name) == declared(&loaded, name), "{name}");
    }
}

#[test]
fn event_frame_must_be_a_fold_frame() {
    let history = vec![
        group_unit("u0", "s0", false),
        json!({"kind": "fault", "feature": "ft"}),
        fold_event("f1", "ft", json!({})),
    ];
    let features = vec![json!({"kind": "fault", "name": "ft", "displacement": 1.0})];
    let (path, reason) = recipe_error(load_text(&recipe(history, features, &["u0"]), true));
    assert_eq!(path, "model.history[2].frame", "reason: {reason}");
    assert!(reason.contains("ft"), "reason: {reason}");
}

#[test]
fn event_with_no_frame_changes_no_feature() {
    let with = vec![
        group_unit("u0", "s0", false),
        json!({"kind": "fold", "name": "f1", "settings": {"limb_wl": 500.0}}),
    ];
    let without = vec![group_unit("u0", "s0", false)];
    let a = model(with, vec![fold_frame("s1")], &["u0"]);
    let b = model(without, vec![fold_frame("s1")], &["u0"]);
    assert!(resolved(&a, "s0") == resolved(&b, "s0"));
    assert!(resolved(&a, "s1") == resolved(&b, "s1"));
}

#[test]
fn replace_of_a_fold_event_gives_a_new_solve_of_the_function_only() {
    let history = vec![
        group_unit("u0", "s0", false),
        fold_event("f1", "s1", json!({"limb_wl": 500.0})),
    ];
    let mut loaded = model(history, vec![fold_frame("s1")], &["u0"]);
    let found = loaded
        .source()
        .model
        .history
        .iter()
        .find(|e| matches!(e, HistoryEvent::Fold(f) if f.name == "f1"))
        .cloned()
        .expect("the fold event");
    let mut value = serde_json::to_value(found).expect("event value");
    value["settings"]["limb_wl"] = json!(800.0);
    let event: HistoryEvent = serde_json::from_value(value).expect("a history event");
    let impact = loaded
        .edit(Edit::History(HistoryEdit::Replace {
            name: "f1".to_string(),
            event,
        }))
        .expect("edit");
    assert_eq!(
        impact.features,
        vec![("s0".to_string(), Effect::NewSolve)],
        "impact: {impact:?}"
    );
}

#[test]
fn folded_foliation_with_no_type_is_a_mesh_function_of_its_group() {
    // A folded foliation with no `interpolatortype` builds on a mesh (DFI), so its group
    // ignores `inside` rows. A plain foliation with no type is on a grid and keeps them.
    let units = ["u0"];
    let folded = model(
        vec![group_unit("u0", "s0", true)],
        vec![fold_frame("s1"), folded_foliation("s0", "s1", json!({}))],
        &units,
    );
    let plain = model(
        vec![group_unit("u0", "s0", true)],
        vec![json!({"kind": "foliation", "name": "s0"})],
        &units,
    );
    let blocked = |m: &Model| m.history().groups[0].blocked.clone();
    assert_eq!(blocked(&plain), None);
    let reason = blocked(&folded).expect("the group of a mesh function has no observation");
    assert!(reason.contains("no observation"), "reason: {reason}");
}
