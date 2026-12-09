//! The callback of an `Model` for an external feature that Python defines (FR-007, C-008).
#![cfg(feature = "recipe")]

mod common;

use common::{FlatJobs, PROBE, Spec, make_engine, recipe_text};
use loop_model_core::api::{FeatureCallback, Model};
use loop_model_core::error::ModelError;
use std::sync::Arc;

/// The recipe has only foliations. The external feature `py` is not in it.
const FEATURES: [Spec; 2] = [("foliation", "base", &[]), ("foliation", "other", &[])];

/// The names that the job source knows. It has no entry for `py`.
const BUILT: [&str; 2] = ["base", "other"];

/// A callback that returns x + y + z.
struct Sum;

impl FeatureCallback for Sum {
    fn evaluate(&self, feature: &str, points: &[f64]) -> Result<Vec<f64>, String> {
        assert_eq!(feature, "py");
        Ok(points.chunks(3).map(|p| p[0] + p[1] + p[2]).collect())
    }
}

/// A callback that always fails.
struct Broken;

impl FeatureCallback for Broken {
    fn evaluate(&self, _feature: &str, _points: &[f64]) -> Result<Vec<f64>, String> {
        Err("boom".to_string())
    }
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

/// An engine with the job source, and `py` that depends on `base`.
fn engine_with_py() -> (Model, Arc<FlatJobs>) {
    let mut engine = make_engine(&recipe_text(&FEATURES), 1);
    let jobs = FlatJobs::new(&BUILT, 0.0);
    engine.set_job_source(jobs.clone());
    engine
        .add_external_feature("py", &["base"])
        .expect("add py");
    (engine, jobs)
}

#[test]
fn the_external_feature_is_stale_after_its_dependencies() {
    let (engine, _) = engine_with_py();
    let stale = engine.stale();
    let pos = |n: &str| stale.iter().position(|s| s == n).expect("stale name");
    assert_eq!(stale.len(), 3);
    assert!(pos("base") < pos("py"));
}

#[test]
fn an_external_feature_with_no_dependency_is_stale() {
    let mut engine = make_engine(&recipe_text(&FEATURES), 1);
    engine.add_external_feature("py", &[]).expect("add py");
    assert!(engine.stale().contains(&"py".to_string()));
}

#[test]
fn a_duplicate_name_or_an_unknown_dependency_is_an_error() {
    let mut engine = make_engine(&recipe_text(&FEATURES), 1);
    assert!(matches!(
        engine.add_external_feature("base", &[]),
        Err(ModelError::Recipe { .. })
    ));
    match engine.add_external_feature("py", &["nothing"]) {
        Err(ModelError::UnknownFeature { name }) => assert_eq!(name, "nothing"),
        other => panic!("UnknownFeature expected, got {other:?}"),
    }
    engine.add_external_feature("py", &[]).expect("add py");
    assert!(matches!(
        engine.add_external_feature("py", &[]),
        Err(ModelError::Recipe { .. })
    ));
}

#[test]
fn no_callback_gives_no_callback() {
    let (mut engine, jobs) = engine_with_py();
    match engine.update() {
        Err(ModelError::NoCallback { feature }) => assert_eq!(feature, "py"),
        other => panic!("NoCallback expected, got {other:?}"),
    }
    assert!(!jobs.calls().contains(&"py".to_string()));
    match engine.evaluate_feature("py", &PROBE) {
        Err(ModelError::NoCallback { feature }) => assert_eq!(feature, "py"),
        other => panic!("NoCallback expected, got {other:?}"),
    }
}

#[test]
fn no_callback_keeps_the_old_snapshot() {
    let mut engine = make_engine(&recipe_text(&FEATURES), 1);
    engine.set_job_source(FlatJobs::new(&BUILT, 0.0));
    engine.update().expect("first update");
    let before: Vec<_> = engine.snapshot().features.clone();
    let values = engine.evaluate_feature("base", &PROBE).expect("base");

    engine
        .add_external_feature("py", &["base"])
        .expect("add py");
    engine.mark_changed("base").expect("mark base");
    assert!(matches!(
        engine.update(),
        Err(ModelError::NoCallback { .. })
    ));
    for (a, b) in before.iter().zip(&engine.snapshot().features) {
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
fn a_callback_that_fails_gives_a_callback_error() {
    let (mut engine, _) = engine_with_py();
    engine.set_callback(Arc::new(Broken));
    engine.update().expect("update");
    let base = engine.evaluate_feature("base", &PROBE).expect("base");
    match engine.evaluate_feature("py", &PROBE) {
        Err(ModelError::Callback { feature, reason }) => {
            assert_eq!(feature, "py");
            assert!(reason.contains("boom"), "reason: {reason}");
        }
        other => panic!("Callback expected, got {other:?}"),
    }
    assert_eq!(engine.evaluate_feature("base", &PROBE).expect("base"), base);
}

#[test]
fn a_working_callback_gives_its_values_and_the_job_source_is_not_asked_for_it() {
    let (mut engine, jobs) = engine_with_py();
    engine.set_callback(Arc::new(Sum));
    let report = engine.update().expect("update");
    assert!(!report.built.contains(&"py".to_string()));
    let mut calls = jobs.calls();
    calls.sort();
    assert_eq!(calls, names(&["base", "other"]));
    assert!(engine.stale().is_empty());
    assert_eq!(
        engine.evaluate_feature("py", &PROBE).expect("py"),
        vec![1200.0, 1400.0, 1860.0]
    );
    let base = engine.evaluate_feature("base", &PROBE).expect("base");
    assert!(base.iter().all(|v| v.is_finite()));
}

#[test]
fn mark_changed_makes_the_external_feature_stale() {
    let (mut engine, _) = engine_with_py();
    engine.set_callback(Arc::new(Sum));
    engine.update().expect("update");
    engine.mark_changed("base").expect("mark base");
    assert_eq!(engine.stale(), names(&["base", "py"]));
}

/// A callback that returns one value too few.
struct Short;

impl FeatureCallback for Short {
    fn evaluate(&self, _feature: &str, points: &[f64]) -> Result<Vec<f64>, String> {
        Ok(vec![0.0; points.len() / 3 - 1])
    }
}

#[test]
fn a_callback_with_the_wrong_length_gives_a_callback_error() {
    let (mut engine, _) = engine_with_py();
    engine.set_callback(Arc::new(Short));
    engine.update().expect("update");
    match engine.evaluate_feature("py", &PROBE) {
        Err(ModelError::Callback { feature, reason }) => {
            assert_eq!(feature, "py");
            assert_eq!(reason, "the callback returned 2 values for 3 points");
        }
        other => panic!("Callback expected, got {other:?}"),
    }
}

#[test]
fn a_bad_points_length_is_an_error_before_the_callback() {
    let (mut engine, _) = engine_with_py();
    // Broken fails if the engine calls it, so a Recipe error shows that it did not.
    engine.set_callback(Arc::new(Broken));
    engine.update().expect("update");
    match engine.evaluate_feature("py", &PROBE[..4]) {
        Err(ModelError::Recipe { path, .. }) => assert_eq!(path, "py"),
        other => panic!("Recipe expected, got {other:?}"),
    }
}

#[test]
fn a_stale_built_feature_gives_the_last_good_values() {
    let (mut engine, _) = engine_with_py();
    engine.set_callback(Arc::new(Sum));
    engine.update().expect("update");
    let before = engine.evaluate_feature("base", &PROBE).expect("base");
    engine.mark_changed("base").expect("mark base");
    assert!(engine.stale().contains(&"base".to_string()));
    assert_eq!(
        engine.evaluate_feature("base", &PROBE).expect("base"),
        before
    );
}
