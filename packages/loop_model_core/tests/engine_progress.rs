//! Tests of the progress events and the cancel of `Model::update_with` (spec 028, plan D1, and
//! spec 037, plan D4).

#![cfg(feature = "recipe")]

pub mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use loop_common_core::error::CoreError;
use loop_common_core::factory::{MethodFactory, SupportSpec};
use loop_common_core::interpolator::Interpolator;
use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::error::ModelError;
use loop_model_core::{
    CellValue, DataTarget, Edit, ProgressEvent, RawColumn, RawTable, RowEdit, SettingsBlock, Stage,
    UpdateControl,
};

/// The golden case of these tests. It has 6 features.
const CASE: &str = "ex_basic_6_unconformities_and_faults";

fn options() -> LoadOptions {
    LoadOptions {
        solved_fields: false,
        threads: 1,
    }
}

/// Return the version 3 recipe of the golden case.
fn v3_recipe_of(case: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/model_golden/cases")
        .join(case);
    common::v3::v3_recipe(&dir.join("recipe.yaml"))
}

/// Make an engine from the golden recipe. The engine has no update yet.
fn engine() -> Model {
    Model::from_recipe_file(&v3_recipe_of(CASE), Arc::new(StandardFactory), options())
        .expect("engine of the golden recipe")
}

/// An edit that adds one value row to the unit `series1` of the group `strati2`. The
/// version 3 table has the columns `unit` and `kind`.
fn data_edit() -> Edit {
    let number = |v: f64| RawColumn::Number(vec![v]);
    Edit::Data {
        target: DataTarget::Model,
        rows: RowEdit::Add(RawTable {
            names: [
                "X",
                "Y",
                "Z",
                "val",
                "feature_name",
                "vx",
                "vy",
                "vz",
                "vector_type",
                "unit",
                "kind",
            ]
            .map(String::from)
            .to_vec(),
            columns: vec![
                number(500.0),
                number(500.0),
                number(120.0),
                number(0.0),
                RawColumn::Value(vec![CellValue::Null]),
                number(f64::NAN),
                number(f64::NAN),
                number(f64::NAN),
                RawColumn::Value(vec![CellValue::Null]),
                RawColumn::Value(vec![CellValue::Text("series1".to_string())]),
                RawColumn::Value(vec![CellValue::Text("value".to_string())]),
            ],
        }),
    }
}

/// Make an engine with the data edit applied and no update yet.
fn edited() -> Model {
    let mut engine = engine();
    engine.edit(data_edit()).expect("edit");
    engine
}

/// The 10 fixed points of the checks, as 30 values.
fn points() -> Vec<f64> {
    (0..10)
        .flat_map(|i| {
            let t = i as f64 / 10.0;
            [100.0 + 800.0 * t, 150.0 + 700.0 * t, 20.0 + 160.0 * t]
        })
        .collect()
}

/// The values of all the features at the fixed points, in the order of `FEATURES`.
fn values(engine: &Model) -> Vec<Vec<f64>> {
    FEATURES
        .iter()
        .map(|name| {
            engine
                .evaluate_feature(name, &points())
                .expect("evaluate the feature")
        })
        .collect()
}

const FEATURES: [&str; 6] = ["strati2", "fault", "strati", "strati3", "nconf", "strati4"];

/// Check that two value lists are equal. NaN equals NaN.
fn assert_same(a: &[Vec<f64>], b: &[Vec<f64>]) {
    assert_eq!(a.len(), b.len());
    for (a, b) in a.iter().zip(b) {
        assert_eq!(a.len(), b.len());
        for (x, y) in a.iter().zip(b) {
            assert!(
                x.to_bits() == y.to_bits() || (x.is_nan() && y.is_nan()) || x == y,
                "{x} differs from {y}"
            );
        }
    }
}

#[test]
fn progress_has_a_start_and_an_end_for_each_solve() {
    let mut engine = engine();
    let events = Mutex::new(Vec::<ProgressEvent>::new());
    let progress = |event: &ProgressEvent| events.lock().unwrap().push(event.clone());
    let report = engine
        .update_with(UpdateControl {
            progress: Some(&progress),
            cancel: None,
        })
        .expect("update");
    let events = events.into_inner().unwrap();
    let ends: Vec<&ProgressEvent> = events.iter().filter(|e| e.stage == Stage::End).collect();
    let starts: Vec<&ProgressEvent> = events.iter().filter(|e| e.stage == Stage::Start).collect();
    assert!(!events.is_empty());
    let end_names: Vec<&str> = ends.iter().map(|e| e.feature.as_str()).collect();
    assert!(
        end_names
            .iter()
            .all(|n| report.built.iter().any(|b| b == n))
    );
    assert!(ends.len() <= report.build_seconds.len());
    // The end names, with consecutive duplicates removed, follow the order of `built`.
    let mut deduped = end_names.clone();
    deduped.dedup();
    let mut built = report.built.iter();
    for name in deduped {
        assert!(
            built.any(|b| b == name),
            "{name} is out of order in report.built"
        );
    }
    assert_eq!(starts.len(), ends.len());
    for (k, (start, end)) in starts.iter().zip(&ends).enumerate() {
        assert_eq!(start.feature, end.feature);
        assert_eq!(start.index, k + 1);
        assert_eq!(end.index, k + 1);
        assert!(start.seconds.is_none());
        assert!(end.seconds.is_some_and(|s| s >= 0.0));
    }
    // Each start comes before its end, and the events of one solve are next to each other.
    for pair in events.chunks(2) {
        assert_eq!(pair[0].stage, Stage::Start);
        assert_eq!(pair[1].stage, Stage::End);
        assert_eq!(pair[0].feature, pair[1].feature);
    }
}

#[test]
fn cancel_before_the_second_solve_keeps_the_edits_and_the_snapshot() {
    let mut engine = engine();
    engine.update().expect("first update");
    assert!(FEATURES.len() >= 5);
    engine.edit(data_edit()).expect("edit");
    let stale_before = engine.stale();
    assert!(stale_before.len() >= 2, "the edit must stale 2 features");
    let values_before = values(&engine);
    let recipe_before = engine.recipe().clone();

    let flag = AtomicBool::new(false);
    let progress = |event: &ProgressEvent| {
        if event.stage == Stage::End {
            flag.store(true, Ordering::SeqCst);
        }
    };
    let result = engine.update_with(UpdateControl {
        progress: Some(&progress),
        cancel: Some(&flag),
    });
    assert!(
        matches!(result, Err(ModelError::Cancelled { .. })),
        "expected Cancelled"
    );
    assert_eq!(engine.stale(), stale_before);
    assert_same(&values(&engine), &values_before);
    assert_eq!(*engine.recipe(), recipe_before);

    // A second update succeeds and gives the values of an update with no cancel.
    engine.update().expect("second update");
    let mut reference = edited();
    reference.update().expect("reference update");
    assert_same(&values(&engine), &values(&reference));
}

#[test]
fn the_report_of_a_native_build_has_the_memory_of_the_solver() {
    let report = engine().update().expect("update");
    assert!(!report.reports.is_empty());
    assert!(report.reports.iter().all(|r| r.peak_bytes > 0));
}

#[test]
fn a_cancel_flag_set_before_the_update_stops_it() {
    let mut engine = engine();
    let stale = engine.stale();
    let flag = AtomicBool::new(true);
    let events = AtomicUsize::new(0);
    let progress = |_: &ProgressEvent| {
        events.fetch_add(1, Ordering::SeqCst);
    };
    let control = UpdateControl {
        progress: Some(&progress),
        cancel: Some(&flag),
    };
    let result = engine.update_with(control);
    assert!(matches!(result, Err(ModelError::Cancelled { .. })));
    assert_eq!(events.load(Ordering::SeqCst), 0, "no solve starts");
    assert_eq!(engine.stale(), stale);
    // The caller owns the flag: the update does not change it.
    assert!(flag.load(Ordering::SeqCst));
    flag.store(false, Ordering::SeqCst);
    let report = engine.update_with(control).expect("the update runs");
    assert!(!report.built.is_empty());
}

#[test]
fn update_and_update_with_default_give_the_same_report() {
    let mut a = engine();
    let mut b = engine();
    let report_a = a.update().expect("update");
    let report_b = b
        .update_with(UpdateControl::default())
        .expect("update_with");
    assert_eq!(report_a.built, report_b.built);
    assert_eq!(report_a.blocked, report_b.blocked);
    assert_eq!(report_a.excluded_rows, report_b.excluded_rows);
    assert_eq!(report_a.warnings, report_b.warnings);
    assert_eq!(report_a.not_built_events, report_b.not_built_events);
    let names = |r: &loop_model_core::api::UpdateReport| -> Vec<String> {
        r.build_seconds.iter().map(|(n, _)| n.clone()).collect()
    };
    assert_eq!(names(&report_a), names(&report_b));
    assert_same(&values(&a), &values(&b));
}

/// `StandardFactory` that sets the cancel flag when it makes a method, after `armed` is set.
#[derive(Default)]
struct CancelFactory {
    armed: AtomicBool,
    flag: AtomicBool,
    /// The number of methods that were made after `armed` was set.
    made: AtomicUsize,
}

impl MethodFactory for CancelFactory {
    fn create(
        &self,
        method: &str,
        support: &SupportSpec,
    ) -> Result<Box<dyn Interpolator>, CoreError> {
        if self.armed.load(Ordering::SeqCst) {
            self.made.fetch_add(1, Ordering::SeqCst);
            self.flag.store(true, Ordering::SeqCst);
        }
        StandardFactory.create(method, support)
    }
}

/// Make an engine of the golden recipe with small solves by `method`. It has one update, and
/// then an edit that makes `target` stale.
fn updated_then_edited(method: &str, target: &str, factory: Arc<CancelFactory>) -> Model {
    let mut engine = Model::from_recipe_file(&v3_recipe_of(CASE), factory, options())
        .expect("engine of the golden recipe");
    let setting = |feature: &str, key: &str, value: serde_json::Value| Edit::Setting {
        feature: feature.to_string(),
        block: SettingsBlock::Main,
        key: key.to_string(),
        value: Some(value),
    };
    for name in FEATURES {
        for (key, value) in [
            ("interpolatortype", method.into()),
            ("nelements", 500.into()),
        ] {
            engine.edit(setting(name, key, value)).expect("setting");
        }
    }
    engine.update().expect("first update");
    engine
        .edit(setting(target, "nelements", 700.into()))
        .expect("edit");
    engine
}

/// The flag is set after the checks at the start of the solve, so only the solver can see it.
/// `strati2` has one job, and a fault has 3 jobs in one solve.
#[test]
fn a_cancel_in_a_solve_stops_it_and_keeps_the_edits_and_the_snapshot() {
    for (method, target) in [
        ("FDI", "strati2"),
        ("FDI", "fault"),
        ("PLI", "strati2"),
        ("PLI", "fault"),
    ] {
        let case = format!("{method} {target}");
        let factory = Arc::new(CancelFactory::default());
        let mut engine = updated_then_edited(method, target, factory.clone());
        let stale = engine.stale();
        assert!(stale.iter().any(|n| n == target), "{case}: {stale:?}");
        let values_before = values(&engine);
        let recipe = engine.recipe().clone();

        let events = Mutex::new(Vec::<ProgressEvent>::new());
        let progress = |event: &ProgressEvent| {
            if event.feature == target && event.stage == Stage::Start {
                factory.armed.store(true, Ordering::SeqCst);
            }
            events.lock().unwrap().push(event.clone());
        };
        let error = engine
            .update_with(UpdateControl {
                progress: Some(&progress),
                cancel: Some(&factory.flag),
            })
            .expect_err("the update must stop");

        // The error has the name of the feature, not the name of a job (`fault__0`).
        assert!(
            matches!(&error, ModelError::Cancelled { before } if before == target),
            "{case}: {error:?}"
        );
        assert_eq!(
            error.to_string(),
            format!(
                "the update was cancelled before feature {target} was built; \
                 the pending edits are kept"
            )
        );
        assert_eq!(
            factory.made.load(Ordering::SeqCst),
            1,
            "{case}: no other job starts"
        );
        let events = events.into_inner().unwrap();
        let last = events.last().expect("an event");
        assert_eq!((last.feature.as_str(), last.stage), (target, Stage::Start));

        assert_eq!(engine.stale(), stale, "{case}");
        assert_same(&values(&engine), &values_before);
        assert_eq!(*engine.recipe(), recipe, "{case}");

        // The next update gives the values of a model that had no cancel.
        factory.armed.store(false, Ordering::SeqCst);
        factory.flag.store(false, Ordering::SeqCst);
        engine.update().expect("update after the cancel");
        let mut reference = updated_then_edited(method, target, Arc::default());
        reference.update().expect("reference update");
        assert_same(&values(&engine), &values(&reference));
    }
}
