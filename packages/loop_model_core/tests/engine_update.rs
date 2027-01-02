//! The update of an `Model`: the stale set, the job source and the last good snapshot.
#![cfg(feature = "recipe")]

mod common;

use common::{FlatJobs, PROBE, Spec, make_engine, recipe_text, recipe_text_raw};
use loop_model_core::api::{FeatureCallback, JobSource, LoadOptions, Model};
use loop_model_core::error::ModelError;
use loop_model_core::model::ModelSnapshot;
use loop_model_core::model::build::Job;
use loop_model_core::{Edit, SettingsBlock};
use std::sync::Arc;

/// A callback that gives 0 at each point.
struct Zero;

impl FeatureCallback for Zero {
    fn evaluate(&self, _feature: &str, points: &[f64]) -> Result<Vec<f64>, String> {
        Ok(vec![0.0; points.len() / 3])
    }
}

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
    fn job(&self, feature: &str, _model: &ModelSnapshot) -> Result<Job, ModelError> {
        Err(ModelError::Recipe {
            path: feature.to_string(),
            reason: "no job".to_string(),
        })
    }
}

/// A job source that gives the jobs of `inner` and fails for one feature.
struct FailsFor {
    inner: Arc<FlatJobs>,
    feature: &'static str,
}

impl JobSource for FailsFor {
    fn job(&self, feature: &str, model: &ModelSnapshot) -> Result<Job, ModelError> {
        if feature == self.feature {
            return Err(ModelError::Recipe {
                path: feature.to_string(),
                reason: "no job".to_string(),
            });
        }
        self.inner.job(feature, model)
    }
}

/// `b` is cut by `a`, `c` is cut by `b`. `z` has no relation to them.
const CHAIN: [Spec; 4] = [
    ("foliation", "a", &[]),
    ("foliation", "b", &["a"]),
    ("foliation", "c", &["b"]),
    ("foliation", "z", &[]),
];

const CHAIN_NAMES: [&str; 4] = ["a", "b", "c", "z"];

/// A foliation entry with a region on the positive side of the feature `region`.
fn foliation_with_region(name: &str, region: &str) -> String {
    format!(
        r#"{{"kind":"foliation","name":"{name}","regions":[{{"feature":"{region}","kind":"positive"}}]}}"#
    )
}

/// A foliation entry that lists the fault `fault` in its `faults` key.
fn foliation_with_fault(name: &str, fault: &str) -> String {
    format!(r#"{{"kind":"foliation","name":"{name}","faults":["{fault}"]}}"#)
}

/// The smallest fault entry that the recipe reader accepts.
fn fault_entry(name: &str) -> String {
    format!(r#"{{"kind":"fault","name":"{name}","displacement":500.0}}"#)
}

fn recipe_entry(name: &str) -> String {
    format!(r#"{{"kind":"foliation","name":"{name}"}}"#)
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[test]
fn the_test_recipe_is_valid_and_has_the_expected_build_order() {
    let order = make_engine(&recipe_text(&FEATURES), 1);
    assert_eq!(
        order.definition().build_order().expect("order"),
        names(&NAMES)
    );
}

#[test]
fn an_empty_engine_has_every_feature_stale() {
    let engine = make_engine(&recipe_text(&FEATURES), 1);
    assert_eq!(engine.stale(), names(&NAMES));
}

#[test]
fn update_calls_the_job_source_once_for_each_stale_feature() {
    let mut engine = make_engine(&recipe_text(&FEATURES), 1);
    let jobs = FlatJobs::new(&NAMES, 0.0);
    engine.set_job_source(jobs.clone());
    let report = engine.update().expect("first update");
    assert_eq!(report.built, names(&NAMES));
    let mut calls = jobs.calls();
    calls.sort();
    assert_eq!(calls, names(&["base", "other", "upper"]));
    assert!(engine.stale().is_empty());
    assert!(engine.snapshot().features.iter().all(Option::is_some));
}

#[test]
fn the_update_report_has_the_values_of_the_solve_report() {
    let mut engine = make_engine(&recipe_text(&FEATURES), 1);
    engine.set_job_source(FlatJobs::new(&NAMES, 0.0));
    let report = engine.update().expect("update");
    assert_eq!(report.reports.len(), NAMES.len());
    for solve in &report.reports {
        assert_eq!(solve.max_violation, common::TEST_MAX_VIOLATION);
        assert_eq!(solve.peak_bytes, common::TEST_PEAK_BYTES);
    }
}

#[test]
fn mark_changed_makes_the_feature_and_its_descendants_stale_only() {
    let mut engine = make_engine(&recipe_text(&FEATURES), 1);
    let jobs = FlatJobs::new(&NAMES, 0.0);
    engine.set_job_source(jobs.clone());
    engine.update().expect("first update");

    engine.mark_changed("base").expect("mark base");
    assert_eq!(engine.stale(), names(&["base", "upper"]));
    let before: Vec<_> = engine.snapshot().features.clone();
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
    let after = &engine.snapshot().features;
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

/// Build the engine of `text`, mark `changed`, and check that exactly `stale` is stale in build
/// order. Then update and check that only the features of `stale` are built again and that the
/// other features keep their Arc.
fn check_update_of_stale_set(text: &str, all: &[&str], changed: &str, stale: &[&str]) {
    let mut engine = make_engine(text, 1);
    let jobs = FlatJobs::new(all, 0.0);
    engine.set_job_source(jobs.clone());
    engine.update().expect("first update");
    let before: Vec<_> = engine.snapshot().features.clone();

    engine.mark_changed(changed).expect("mark");
    assert_eq!(engine.stale(), names(stale));
    let report = engine.update().expect("second update");
    assert_eq!(report.built, names(stale));
    assert!(engine.stale().is_empty());
    for (i, name) in all.iter().enumerate() {
        let (Some(a), Some(b)) = (&before[i], &engine.snapshot().features[i]) else {
            panic!("feature {name} is missing");
        };
        assert_eq!(
            Arc::ptr_eq(a, b),
            !stale.contains(name),
            "Arc of {name}: built again only if it is stale"
        );
    }
}

#[test]
fn the_stale_set_follows_a_chain_of_depth_3() {
    let text = recipe_text(&CHAIN);
    let order = make_engine(&text, 1);
    assert_eq!(
        order.definition().build_order().expect("order"),
        names(&CHAIN_NAMES)
    );
    check_update_of_stale_set(&text, &CHAIN_NAMES, "a", &["a", "b", "c"]);
    check_update_of_stale_set(&text, &CHAIN_NAMES, "b", &["b", "c"]);
    check_update_of_stale_set(&text, &CHAIN_NAMES, "c", &["c"]);
}

#[test]
fn the_stale_set_follows_a_region_edge() {
    // A region edge does not change the build order, so `base` is first in the list.
    let text = recipe_text_raw(&[
        recipe_entry("base"),
        foliation_with_region("upper", "base"),
        recipe_entry("other"),
    ]);
    let order = make_engine(&text, 1);
    assert_eq!(
        order.definition().build_order().expect("order"),
        names(&["base", "upper", "other"])
    );
    check_update_of_stale_set(
        &text,
        &["base", "upper", "other"],
        "base",
        &["base", "upper"],
    );
    check_update_of_stale_set(&text, &["base", "upper", "other"], "upper", &["upper"]);
}

#[test]
fn the_stale_set_follows_a_faults_edge() {
    // A job for a fault needs three `FaultMember` jobs, which the flat job source cannot give.
    // So no engine of this recipe can build the fault, and only the names can be checked on an
    // engine where every feature is stale. The fault is after the foliation in the list.
    let text = recipe_text_raw(&[
        foliation_with_fault("layer", "f"),
        fault_entry("f"),
        recipe_entry("other"),
    ])
    .replace(
        r#""history":[]"#,
        r#""history":[{"kind":"fault","feature":"f"}]"#,
    );
    let text = common::v3::scalar_frames(&text);
    let order = make_engine(&text, 1);
    assert_eq!(
        order.definition().build_order().expect("order"),
        names(&["f", "layer", "other"]),
        "the fault is built before the foliation that lists it"
    );
    let mut engine = make_engine(&text, 1);
    assert_eq!(engine.stale(), names(&["f", "layer", "other"]));
    engine.mark_changed("f").expect("mark f");
    assert_eq!(engine.stale(), names(&["f", "layer", "other"]));
}

#[test]
fn mark_changed_of_an_unknown_feature_is_an_error() {
    let mut engine = make_engine(&recipe_text(&FEATURES), 1);
    match engine.mark_changed("nothing") {
        Err(ModelError::UnknownFeature { name }) => assert_eq!(name, "nothing"),
        other => panic!("UnknownFeature expected, got {other:?}"),
    }
}

#[test]
fn a_stale_feature_with_no_job_source_is_an_error() {
    let mut engine = make_engine(&recipe_text(&FEATURES), 1);
    // No foliation is blocked. The engine makes the job of `base` first, which has no data.
    match engine.update() {
        Err(ModelError::Instructions { feature, reason }) => {
            assert_eq!(feature, "base");
            assert!(reason.contains("no data"), "{reason}");
        }
        other => panic!("Instructions expected, got {other:?}"),
    }
    assert!(engine.snapshot().features.iter().all(Option::is_none));
    assert_eq!(engine.stale(), names(&NAMES));
}

#[test]
fn a_failed_update_keeps_the_last_good_snapshot() {
    let mut engine = make_engine(&recipe_text(&FEATURES), 1);
    engine.set_job_source(FlatJobs::new(&NAMES, 0.0));
    engine.update().expect("first update");
    let before: Vec<_> = engine.snapshot().features.clone();
    let values = engine.evaluate_feature("base", &PROBE).expect("base");

    engine.set_job_source(Arc::new(Failing));
    engine.mark_changed("base").expect("mark base");
    assert!(engine.update().is_err());
    assert_eq!(engine.stale(), names(&["base", "upper"]));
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
fn a_failure_after_a_good_job_keeps_the_last_good_snapshot() {
    let mut engine = make_engine(&recipe_text(&FEATURES), 1);
    engine.set_job_source(FlatJobs::new(&NAMES, 0.0));
    engine.update().expect("first update");
    let before: Vec<_> = engine.snapshot().features.clone();
    let values = engine.evaluate_feature("base", &PROBE).expect("base");

    // The job of `base` is good and different from the old one. The job of `upper` fails.
    let inner = FlatJobs::new(&NAMES, 300.0);
    engine.set_job_source(Arc::new(FailsFor {
        inner: inner.clone(),
        feature: "upper",
    }));
    engine.mark_changed("base").expect("mark base");
    assert!(engine.update().is_err());
    assert_eq!(inner.calls(), names(&["base"]), "the good job was used");
    assert_eq!(engine.stale(), names(&["base", "upper"]));
    for (a, b) in before.iter().zip(&engine.snapshot().features) {
        let (Some(a), Some(b)) = (a, b) else {
            panic!("a feature is missing");
        };
        assert!(Arc::ptr_eq(a, b), "no feature of the snapshot changed");
    }
    assert_eq!(
        engine.evaluate_feature("base", &PROBE).expect("base"),
        values,
        "the new base is not visible"
    );
}

#[test]
fn the_example_recipe_loads_its_solved_fields_and_has_no_stale_feature() {
    let v2_path = std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/native/data/example.recipe.yaml"
    ));
    let path = common::v3::v3_recipe(v2_path);
    // The fields file of the example is for the version 2 text. Write a copy for the version 3 text.
    let v2_text = std::fs::read_to_string(v2_path).expect("read the version 2 recipe");
    let v3_text = std::fs::read_to_string(&path).expect("read the version 3 recipe");
    let v2_digest = loop_model_core::recipe_digest(&v2_text, false).expect("version 2 digest");
    let v3_digest = loop_model_core::recipe_digest(&v3_text, false).expect("version 3 digest");
    let fields = loop_model_core::load_solved_fields(
        &v2_path.with_file_name("example.recipe.fields.npz"),
        &v2_digest,
    )
    .expect("fields");
    loop_model_core::write_solved_fields(
        &path.with_file_name("recipe.fields.npz"),
        &v3_digest,
        &fields.fields,
        &std::collections::BTreeMap::new(),
    )
    .expect("write fields");
    // The fault job has a frame, which `TestFactory` does not accept.
    let factory = Arc::new(loop_interpolation_core::StandardFactory);
    let mut engine =
        Model::from_recipe_file(&path, factory, LoadOptions::default()).expect("example engine");
    assert!(engine.stale().is_empty());
    // The example recipe has one feature, `fault`, so it has no descendant.
    engine.mark_changed("fault").expect("mark fault");
    assert_eq!(engine.stale(), names(&["fault"]));
    // The engine builds a fault that has no link (spec 019). The recipe has data for it.
    let report = engine.update().expect("update");
    assert_eq!(report.built, names(&["fault"]));
    assert!(
        report.not_built_events.is_empty(),
        "events: {:?}",
        report.not_built_events
    );
    assert!(engine.stale().is_empty(), "stale: {:?}", engine.stale());
}

/// A foliation with three value rows.
fn with_data(name: &str) -> String {
    format!(
        r#"{{"kind":"foliation","name":"{name}","data_source":{{"kind":"inline","dataframe":{{"columns":["X","Y","Z","val"],"data":[[100,100,200,200],[900,100,500,500],[500,900,800,800]]}}}}}}"#
    )
}

/// An engine with the standard methods and no job source.
fn data_engine(text: &str, json: bool) -> Model {
    let options = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    let factory = Arc::new(loop_interpolation_core::StandardFactory);
    Model::from_recipe_str(text, json, None, factory, options).expect("engine")
}

fn two_with_data() -> Model {
    data_engine(&recipe_text_raw(&[with_data("a"), with_data("b")]), true)
}

/// Set the solver of a feature. `lu` is not valid.
fn solver(feature: &str, value: &str) -> Edit {
    Edit::Setting {
        feature: feature.to_string(),
        block: SettingsBlock::Main,
        key: "solver".to_string(),
        value: Some(value.into()),
    }
}

fn remove(name: &str) -> Edit {
    Edit::RemoveFeature {
        name: name.to_string(),
    }
}

#[test]
fn a_mark_after_an_edit_stays_after_a_failed_update() {
    let mut engine = two_with_data();
    engine.update().expect("first update");
    engine.edit(solver("a", "cg")).expect("edit a");
    engine.edit(solver("b", "lu")).expect("edit b");
    engine.mark_changed("a").expect("mark a");

    assert!(engine.update().is_err());
    assert_eq!(engine.stale(), names(&["a"]));
    assert_eq!(engine.revision("a"), Some(1));
}

#[test]
fn a_stale_mark_before_an_edit_stays_after_a_failed_update() {
    // At load, each feature is stale. "a" is removed and "b" is edited.
    let mut engine = two_with_data();
    engine.edit(remove("a")).expect("remove a");
    engine.edit(solver("b", "lu")).expect("edit b");

    assert!(engine.update().is_err());
    assert_eq!(engine.stale(), names(&["a", "b"]));
}

#[test]
fn a_mark_reaches_the_dependents_of_the_restored_graph() {
    let mut engine = make_engine(&recipe_text(&FEATURES), 1);
    engine.set_job_source(FlatJobs::new(&NAMES, 0.0));
    engine.update().expect("first update");
    // In the pending graph, `upper` does not depend on `base`.
    engine.edit(remove("upper")).expect("remove upper");
    engine.mark_changed("base").expect("mark base");
    // With no callback, an external feature makes the update fail.
    engine
        .add_external_feature("outside", &[])
        .expect("external");

    assert!(engine.update().is_err());
    assert_eq!(engine.stale(), names(&["base", "upper", "outside"]));
}

#[test]
fn an_external_feature_stays_after_a_failed_update() {
    let mut engine = two_with_data();
    engine.set_callback(Arc::new(Zero));
    engine.update().expect("first update");
    let entry = serde_json::from_str(&with_data("new")).expect("entry");
    let add = Edit::AddFeature {
        entry: Box::new(entry),
        data: None,
    };
    engine.edit(add).expect("add");
    engine
        .add_external_feature("outside", &["a", "new"])
        .expect("external");
    engine.edit(solver("b", "lu")).expect("edit b");

    assert!(engine.update().is_err());
    assert_eq!(engine.stale(), names(&["outside"]));
    assert_eq!(engine.revision("outside"), Some(0));
    engine.mark_changed("a").expect("mark a");
    engine.edit(remove("b")).expect("remove b");
    assert!(
        engine.add_external_feature("b", &[]).is_err(),
        "an undo can give back the feature b"
    );
    assert_eq!(engine.update().expect("update").built, names(&["a"]));
    assert!(engine.evaluate_feature("outside", &PROBE).is_ok());
}

#[test]
fn a_nan_value_in_the_recipe_is_not_a_pending_edit() {
    // YAML, because JSON has no NaN.
    let text = recipe_text_raw(&[with_data("a"), with_data("b")]).replace(
        r#""name":"b","#,
        r#""name":"b","cut_by":[{"feature":"a","keep":"below","value":.nan}],"#,
    );
    let mut engine = data_engine(&text, false);
    assert!(engine.definition() != &engine.definition().clone());
    engine.update().expect("update");
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("nan_pending.yaml");
    let pending = |e: &Model| matches!(e.save_with_fields(&path), Err(ModelError::PendingEdits));
    assert!(!pending(&engine));
    engine.edit(solver("a", "cg")).expect("edit");
    assert!(pending(&engine));
}
