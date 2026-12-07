//! The update of an `Engine`: the stale set, the job source and the last good snapshot.
#![cfg(feature = "recipe")]

mod common;

use common::{FlatJobs, PROBE, Spec, TestFactory, make_engine, recipe_text};
use loop_model_core::api::{Engine, JobSource, LoadOptions};
use loop_model_core::error::ModelError;
use loop_model_core::model::Model;
use loop_model_core::model::build::Job;
use loop_model_core::recipe;
use std::sync::Arc;

/// `upper` is cut by `base`. `other` has no relation to them.
const FEATURES: [Spec; 3] = [
    ("foliation", "base", &[]),
    ("foliation", "upper", &["base"]),
    ("foliation", "other", &[]),
];

const NAMES: [&str; 3] = ["base", "upper", "other"];

/// A job source that always fails.
struct Failing;

impl JobSource for Failing {
    fn job(&self, feature: &str, _model: &Model) -> Result<Job, ModelError> {
        Err(ModelError::Recipe {
            path: feature.to_string(),
            reason: "no job".to_string(),
        })
    }
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[test]
fn the_test_recipe_is_valid_and_has_the_expected_build_order() {
    let parsed = recipe::parse(&recipe_text(&FEATURES), true).expect("parse");
    assert_eq!(parsed.build_order().expect("order"), names(&NAMES));
}

#[test]
fn an_empty_engine_has_every_feature_stale() {
    let engine = make_engine(&recipe_text(&FEATURES));
    assert_eq!(engine.stale(), names(&NAMES));
}

#[test]
fn update_calls_the_job_source_once_for_each_stale_feature() {
    let mut engine = make_engine(&recipe_text(&FEATURES));
    let jobs = FlatJobs::new(&NAMES, 0.0);
    engine.set_job_source(jobs.clone());
    let report = engine.update().expect("first update");
    assert_eq!(report.built, names(&NAMES));
    let mut calls = jobs.calls();
    calls.sort();
    assert_eq!(calls, names(&["base", "other", "upper"]));
    assert!(engine.stale().is_empty());
    assert!(engine.model().features.iter().all(Option::is_some));
}

#[test]
fn mark_changed_makes_the_feature_and_its_descendants_stale_only() {
    let mut engine = make_engine(&recipe_text(&FEATURES));
    let jobs = FlatJobs::new(&NAMES, 0.0);
    engine.set_job_source(jobs.clone());
    engine.update().expect("first update");

    engine.mark_changed("base").expect("mark base");
    assert_eq!(engine.stale(), names(&["base", "upper"]));
    let before: Vec<_> = engine.model().features.clone();
    let other_before = engine.evaluate_feature("other", &PROBE).expect("other");
    assert!(other_before.iter().all(|v| v.is_finite()));

    let report = engine.update().expect("second update");
    assert_eq!(report.built, names(&["base", "upper"]));
    let mut calls = jobs.calls();
    calls.sort();
    assert_eq!(
        calls,
        names(&["base", "base", "other", "upper", "upper"]),
        "the unchanged feature gets no second job"
    );
    assert!(engine.stale().is_empty());
    let after = &engine.model().features;
    let same = |i: usize| match (&before[i], &after[i]) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        _ => false,
    };
    assert!(!same(0), "base is built again");
    assert!(!same(1), "upper is built again");
    assert!(same(2), "other keeps its Arc");
    assert_eq!(
        engine.evaluate_feature("other", &PROBE).expect("other"),
        other_before
    );

    engine.mark_changed("upper").expect("mark upper");
    assert_eq!(engine.stale(), names(&["upper"]), "no ancestor is stale");
}

#[test]
fn mark_changed_of_an_unknown_feature_is_an_error() {
    let mut engine = make_engine(&recipe_text(&FEATURES));
    match engine.mark_changed("nothing") {
        Err(ModelError::UnknownFeature { name }) => assert_eq!(name, "nothing"),
        other => panic!("UnknownFeature expected, got {other:?}"),
    }
}

#[test]
fn a_stale_feature_with_no_job_source_is_an_error() {
    let mut engine = make_engine(&recipe_text(&FEATURES));
    match engine.update() {
        Err(ModelError::NoJobSource { feature }) => assert_eq!(feature, "base"),
        other => panic!("NoJobSource expected, got {other:?}"),
    }
    assert!(engine.model().features.iter().all(Option::is_none));
    assert_eq!(engine.stale(), names(&NAMES));
}

#[test]
fn a_failed_update_keeps_the_last_good_snapshot() {
    let mut engine = make_engine(&recipe_text(&FEATURES));
    engine.set_job_source(FlatJobs::new(&NAMES, 0.0));
    engine.update().expect("first update");
    let before: Vec<_> = engine.model().features.clone();
    let values = engine.evaluate_feature("base", &PROBE).expect("base");

    engine.set_job_source(Arc::new(Failing));
    engine.mark_changed("base").expect("mark base");
    assert!(engine.update().is_err());
    assert_eq!(engine.stale(), names(&["base", "upper"]));
    for (a, b) in before.iter().zip(&engine.model().features) {
        let (Some(a), Some(b)) = (a, b) else {
            panic!("a feature is missing");
        };
        assert!(Arc::ptr_eq(a, b), "the snapshot did not change");
    }
    assert_eq!(
        engine.evaluate_feature("base", &PROBE).expect("base"),
        values
    );
}

#[test]
fn the_example_recipe_loads_its_solved_fields_and_has_no_stale_feature() {
    let path = std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/native/data/example.recipe.yaml"
    ));
    let mut engine = Engine::from_recipe_file(path, Arc::new(TestFactory), LoadOptions::default())
        .expect("example engine");
    assert!(engine.stale().is_empty());
    engine.mark_changed("fault").expect("mark fault");
    assert_eq!(engine.stale(), names(&["fault"]));
    match engine.update() {
        Err(ModelError::NoJobSource { feature }) => assert_eq!(feature, "fault"),
        other => panic!("NoJobSource expected, got {other:?}"),
    }
    assert_eq!(engine.stale(), names(&["fault"]));
}
