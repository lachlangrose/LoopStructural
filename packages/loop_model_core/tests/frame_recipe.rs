//! Test: the recipe keys `frame_model` and `start_surface` and their load checks (spec 035).

#![cfg(feature = "recipe")]

pub mod common;

use std::sync::Arc;

use common::TestFactory;
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::error::ModelError;
use loop_model_core::history::{HistoryRecipe, parse_history};
use loop_model_core::recipe::{Feature, FrameModel, StartSurfaceEntry};

/// A version 3 recipe with the text `model` in the `model` section and the features `features`.
fn text(model: &str, features: &str) -> String {
    // A declared fault must have a fault event.
    let event = if features.contains("kind: fault\n") {
        "  - kind: fault\n    feature: f\n"
    } else {
        ""
    };
    format!(
        "\
schema: LoopStructural.GeologicalModelRecipe
version: 3
model:
  bounding_box:
    origin: [0.0, 0.0, 0.0]
    maximum: [1000.0, 1000.0, 1000.0]
    nsteps: [5, 5, 5]
{model}  history:
  - kind: basement
{event}  features:
{features}"
    )
}

/// One fold frame with the settings `settings`.
fn frame(settings: &str) -> String {
    format!("  - kind: fold_frame\n    name: s1\n    settings: {settings}\n")
}

fn load(text: &str) -> Result<Model, ModelError> {
    let options = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    Model::from_recipe_str(text, false, None, Arc::new(TestFactory), options)
}

#[test]
fn keys_round_trip() {
    let surface = "{point: [1, 2, 3], normal: [0, 1, 0]}";
    let features = frame(&format!("{{start_surface: {surface}}}"))
        + &format!(
            "  - kind: folded_fold_frame\n    name: s2\n    fold_frame: s1\n    \
             settings: {{start_surface: {surface}}}\n"
        );
    let input = text("  frame_model: scalar\n", &features);
    let source = parse_history(&input, false).expect("parse");
    assert_eq!(source.model.frame_model, Some(FrameModel::Scalar));
    let json = serde_json::to_string(&source).expect("JSON text");
    assert_eq!(parse_history(&json, true).expect("round trip"), source);

    let model = load(&input).expect("load");
    let section = &model.recipe().model;
    assert_eq!(section.frame_model, Some(FrameModel::Scalar));
    let entry = Some(StartSurfaceEntry {
        point: [1.0, 2.0, 3.0],
        normal: [0.0, 1.0, 0.0],
    });
    let found: Vec<_> = section
        .features
        .iter()
        .flatten()
        .map(|f| match f {
            Feature::FoldFrame(e) => e.settings.as_ref().and_then(|s| s.start_surface.clone()),
            Feature::FoldedFoldFrame(e) => {
                e.settings.as_ref().and_then(|s| s.start_surface.clone())
            }
            other => panic!("unexpected feature {}", other.name()),
        })
        .collect();
    assert_eq!(found, [entry.clone(), entry]);

    // Absent keys are not written, and the default model is the new one.
    let plain: HistoryRecipe = parse_history(&text("", &frame("{}")), false).expect("parse");
    let json = serde_json::to_string(&plain).expect("JSON text");
    assert!(!json.contains("frame_model") && !json.contains("start_surface"));
    assert_eq!(FrameModel::default(), FrameModel::DirectionDistance);
}

#[test]
fn invalid_vectors_fail_at_load() {
    let fault = |rest: &str| format!("  - kind: fault\n    name: f\n    displacement: 1.0\n{rest}");
    let surface = |point: &str, normal: &str| {
        frame(&format!(
            "{{start_surface: {{point: {point}, normal: {normal}}}}}"
        ))
    };
    let folded = |settings: &str| {
        frame("{}")
            + &format!(
                "  - kind: folded_fold_frame\n    name: s2\n    fold_frame: s1\n    \
                 settings: {settings}\n"
            )
    };
    let foliation = |settings: &str| {
        frame("{}")
            + &format!(
                "  - kind: folded_foliation\n    name: s0\n    fold_frame: s1\n    \
                 settings: {settings}\n"
            )
    };
    let cases = [
        (surface("[.nan, 0, 0]", "[0, 1, 0]"), "s1", "start_surface"),
        (surface("[0, 0, 0]", "[0, .inf, 0]"), "s1", "start_surface"),
        (surface("[0, 0, 0]", "[0, 0, 0]"), "s1", "start_surface"),
        (
            fault("    settings: {fault_slip_vector: [0, 0, 0]}\n"),
            "f",
            "fault_slip_vector",
        ),
        (
            fault("    geometry_updates: [{fault_slip_vector: [.nan, 0, 1]}]\n"),
            "f",
            "fault_slip_vector",
        ),
        (
            fault("    settings: {fault_pitch: .inf}\n"),
            "f",
            "fault_pitch",
        ),
        (folded("{fold_axis: [0, 0, 0]}"), "s2", "fold_axis"),
        (foliation("{fold_axis: [.nan, 0, 0]}"), "s0", "fold_axis"),
    ];
    for (features, name, key) in cases {
        match load(&text("", &features)) {
            Err(ModelError::Recipe { path, reason }) => {
                assert_eq!(path, format!("features[{name}].settings.{key}"), "{reason}");
            }
            Err(other) => panic!("{features}: unexpected error {other}"),
            Ok(_) => panic!("{features}: the load passed"),
        }
        // The old model does not do these checks.
        if let Err(error @ ModelError::Recipe { .. }) =
            load(&text("  frame_model: scalar\n", &features))
        {
            assert!(!error.to_string().contains(".settings."), "{error}");
        }
    }
}
