//! The edits of a model definition: each edit kind, valid and invalid.
#![cfg(feature = "recipe")]

pub mod common;

use common::{FlatJobs, PROBE, Spec, make_engine, recipe_text};
use loop_model_core::api::{FeatureCallback, Model};
use loop_model_core::error::ModelError;
use loop_model_core::recipe::{
    self, AbutEntry, BoundingBoxEntry, CutEntry, DataSource, Feature, Keep, RegionEntry,
    RegionKind, Side, UnconformityType,
};
use loop_model_core::{
    CellValue, DataTarget, Edit, RawColumn, RawTable, Relationship, RowEdit, SettingsBlock,
};
use serde_json::{Value, json};
use std::sync::Arc;

// ---------------------------------------------------------------- helpers

/// Make an engine from the features and the other keys of the `model` section.
///
/// The history has a fault event for each fault feature, unless `extra` has a `history` key.
fn engine(features: Value, extra: Value) -> Model {
    let events: Vec<Value> = features
        .as_array()
        .expect("an array")
        .iter()
        .filter(|f| f["kind"] == "fault")
        .map(|f| json!({"kind": "fault", "feature": f["name"]}))
        .collect();
    let mut model = json!({
        "bounding_box": {"origin": [0, 0, 0], "maximum": [1000, 1000, 1000], "nsteps": [5, 5, 5]},
        "history": events,
        "features": features,
        "frame_model": "scalar",
    });
    for (key, value) in extra.as_object().expect("an object") {
        model[key] = value.clone();
    }
    let recipe = json!({
        "schema": "LoopStructural.GeologicalModelRecipe",
        "version": 3,
        "model": model,
    });
    make_engine(&recipe.to_string(), 1)
}

/// The edit must fail and the definition must not change. Return the error.
fn rejected(engine: &mut Model, edit: Edit) -> ModelError {
    let before = engine.definition().clone();
    let stale = engine.stale();
    let error = engine.edit(edit).expect_err("the edit must fail");
    assert!(
        !matches!(&error, ModelError::Edit { reason } if reason == "not implemented"),
        "the edit is not implemented"
    );
    assert!(
        *engine.definition() == before,
        "a failed edit changed the definition"
    );
    assert_eq!(
        engine.stale(),
        stale,
        "a failed edit changed the stale features"
    );
    error
}

/// The edit must fail with `ModelError::Edit` and change nothing.
fn rejected_edit(engine: &mut Model, edit: Edit) {
    let error = rejected(engine, edit);
    assert!(matches!(error, ModelError::Edit { .. }), "got {error:?}");
}

/// The edit must succeed.
fn applied(engine: &mut Model, edit: Edit) {
    engine.edit(edit).expect("a valid edit");
}

/// Return the feature entry of `name`.
fn feature<'a>(engine: &'a Model, name: &str) -> Option<&'a Feature> {
    engine
        .recipe()
        .model
        .features
        .iter()
        .flatten()
        .find(|f| f.name() == name)
}

/// Return the entry of `name` as a JSON value, to read its keys.
fn entry(engine: &Model, name: &str) -> Value {
    serde_json::to_value(feature(engine, name).expect("the feature")).expect("JSON")
}

// ---------------------------------------------------------------- data

/// A table with the columns `X Y Z val feature_name`. Each row is `(x, name)`.
fn table(rows: &[(f64, &str)]) -> RawTable {
    let number = |v: f64| RawColumn::Number(vec![v; rows.len()]);
    RawTable {
        names: ["X", "Y", "Z", "val", "feature_name"]
            .map(String::from)
            .to_vec(),
        columns: vec![
            RawColumn::Number(rows.iter().map(|r| r.0).collect()),
            number(2.0),
            number(3.0),
            number(0.0),
            RawColumn::Value(rows.iter().map(|r| CellValue::Text(r.1.into())).collect()),
        ],
    }
}

fn inline(rows: &[(f64, &str)]) -> Value {
    let data: Vec<Value> = rows
        .iter()
        .map(|(x, name)| json!([x, 2.0, 3.0, 0.0, name]))
        .collect();
    json!({"kind": "inline", "dataframe": {
        "columns": ["X", "Y", "Z", "val", "feature_name"],
        "data": data,
    }})
}

/// `a` (two rows) and `b` (one row) use the model table. `own` has its own table.
fn data_engine() -> Model {
    engine(
        json!([
            {"kind": "foliation", "name": "a"},
            {"kind": "foliation", "name": "b"},
            {"kind": "foliation", "name": "own",
             "data_source": inline(&[(7.0, "own"), (8.0, "own")])},
        ]),
        json!({"data_source": inline(&[(1.0, "a"), (4.0, "a"), (5.0, "b")])}),
    )
}

fn raw<'a>(engine: &'a Model, target: &DataTarget) -> &'a RawTable {
    engine.definition().raw_data(target).expect("a table")
}

fn own() -> DataTarget {
    DataTarget::Feature("own".into())
}

fn data_set(target: DataTarget, row: usize, column: &str, value: CellValue) -> Edit {
    Edit::Data {
        target,
        rows: RowEdit::Set {
            row,
            column: column.into(),
            value,
        },
    }
}

#[test]
fn data_set_changes_one_cell_of_the_table_and_the_inline_source() {
    let mut engine = data_engine();
    applied(
        &mut engine,
        data_set(DataTarget::Model, 1, "X", CellValue::Float(40.0)),
    );
    assert_eq!(
        *raw(&engine, &DataTarget::Model),
        table(&[(1.0, "a"), (40.0, "a"), (5.0, "b")])
    );
    let Some(DataSource::Inline(source)) = &engine.recipe().model.data_source else {
        panic!("the model source is not inline");
    };
    assert_eq!(source.dataframe.data[1][0], CellValue::Float(40.0));
}

#[test]
fn data_set_permits_nan() {
    let mut engine = data_engine();
    applied(
        &mut engine,
        data_set(own(), 0, "X", CellValue::Float(f64::NAN)),
    );
    assert_eq!(
        *raw(&engine, &own()),
        table(&[(f64::NAN, "own"), (8.0, "own")])
    );
}

#[test]
fn data_edit_of_an_unknown_feature_is_rejected() {
    let mut engine = data_engine();
    let target = DataTarget::Feature("nothing".into());
    rejected_edit(&mut engine, data_set(target, 0, "X", CellValue::Float(1.0)));
}

#[test]
fn data_set_of_an_absent_row_is_rejected() {
    let mut engine = data_engine();
    rejected_edit(
        &mut engine,
        data_set(DataTarget::Model, 3, "X", CellValue::Float(1.0)),
    );
}

#[test]
fn data_add_appends_rows() {
    let mut engine = data_engine();
    applied(
        &mut engine,
        Edit::Data {
            target: own(),
            rows: RowEdit::Add(table(&[(f64::NAN, "own")])),
        },
    );
    assert_eq!(
        *raw(&engine, &own()),
        table(&[(7.0, "own"), (8.0, "own"), (f64::NAN, "own")])
    );
}

#[test]
fn data_add_of_a_text_in_a_number_column_is_rejected() {
    let mut engine = data_engine();
    let mut rows = table(&[(1.0, "own")]);
    rows.columns[0] = RawColumn::Value(vec![CellValue::Text("abc".into())]);
    rejected_edit(
        &mut engine,
        Edit::Data {
            target: own(),
            rows: RowEdit::Add(rows),
        },
    );
}

#[test]
fn feature_data_with_the_version_2_columns_is_rejected() {
    let mut engine = data_engine();
    let mut data = table(&[(1.0, "extra")]);
    for name in ["gx", "gy", "gz"] {
        data.names.push(name.to_string());
        data.columns.push(RawColumn::Number(vec![1.0]));
    }
    let entry: Feature =
        serde_json::from_value(json!({"kind": "foliation", "name": "extra"})).expect("feature");
    let error = rejected(
        &mut engine,
        Edit::AddFeature {
            entry: Box::new(entry),
            data: Some(data),
        },
    );
    match error {
        ModelError::Data { column, .. } => assert_eq!(column, "gx"),
        other => panic!("got {other:?}"),
    }
}

#[test]
fn data_remove_drops_rows() {
    let mut engine = data_engine();
    applied(
        &mut engine,
        Edit::Data {
            target: DataTarget::Model,
            rows: RowEdit::Remove(vec![0]),
        },
    );
    assert_eq!(
        *raw(&engine, &DataTarget::Model),
        table(&[(4.0, "a"), (5.0, "b")])
    );
}

#[test]
fn data_remove_of_the_last_rows_of_a_feature_is_rejected() {
    let mut engine = data_engine();
    // Row 2 is the only row of `b` in the model table.
    rejected_edit(
        &mut engine,
        Edit::Data {
            target: DataTarget::Model,
            rows: RowEdit::Remove(vec![2]),
        },
    );
    rejected_edit(
        &mut engine,
        Edit::Data {
            target: own(),
            rows: RowEdit::Remove(vec![0, 1]),
        },
    );
}

// ---------------------------------------------------------------- settings

/// A foliation with a fold and a frame block, a fold frame and a fault.
fn settings_engine() -> Model {
    engine(
        json!([
            {"kind": "fold_frame", "name": "frame"},
            {"kind": "foliation", "name": "layer", "settings": {"nelements": 100.0},
             "fold": {"fold_frame": "frame"}, "frame": {}},
            {"kind": "fault", "name": "f", "displacement": 500.0},
        ]),
        json!({}),
    )
}

fn setting(feature: &str, block: SettingsBlock, key: &str, value: Option<Value>) -> Edit {
    Edit::Setting {
        feature: feature.into(),
        block,
        key: key.into(),
        value,
    }
}

#[test]
fn setting_sets_and_removes_a_value() {
    let mut engine = settings_engine();
    let main = SettingsBlock::Main;
    applied(
        &mut engine,
        setting("layer", main.clone(), "nelements", Some(json!(2000.0))),
    );
    assert_eq!(entry(&engine, "layer")["settings"]["nelements"], 2000.0);
    applied(&mut engine, setting("layer", main, "nelements", None));
    assert!(
        entry(&engine, "layer")["settings"]
            .get("nelements")
            .is_none()
    );
}

#[test]
fn setting_of_the_fold_and_frame_blocks() {
    let mut engine = settings_engine();
    applied(
        &mut engine,
        setting("layer", SettingsBlock::Fold, "limb_wl", Some(json!(250.0))),
    );
    applied(
        &mut engine,
        setting("layer", SettingsBlock::Frame, "buffer", Some(json!(0.5))),
    );
    let layer = entry(&engine, "layer");
    assert_eq!(layer["fold"]["settings"]["limb_wl"], 250.0);
    assert_eq!(layer["frame"]["settings"]["buffer"], 0.5);
    assert_eq!(layer["settings"]["nelements"], 100.0);
}

#[test]
fn setting_accepts_a_vector_and_a_nested_value() {
    let mut engine = settings_engine();
    applied(
        &mut engine,
        setting(
            "f",
            SettingsBlock::Main,
            "fault_center",
            Some(json!([1.0, 2.0, 3.0])),
        ),
    );
    applied(
        &mut engine,
        setting(
            "f",
            SettingsBlock::Main,
            "solver_kwargs",
            Some(json!({"maxiter": 50, "atol": 1e-8})),
        ),
    );
    let Some(Feature::Fault(fault)) = feature(&engine, "f") else {
        panic!("no fault");
    };
    let settings = fault.settings.as_ref().expect("settings");
    assert_eq!(settings.fault_center, Some([1.0, 2.0, 3.0]));
    let kwargs = settings.solver_kwargs.as_ref().expect("solver_kwargs");
    assert_eq!((kwargs.maxiter, kwargs.atol), (Some(50), Some(1e-8)));
}

#[test]
fn setting_of_an_unknown_feature_key_or_block_is_rejected() {
    let mut engine = settings_engine();
    let one = || Some(json!(1.0));
    for edit in [
        setting("nothing", SettingsBlock::Main, "nelements", one()),
        setting("layer", SettingsBlock::Main, "no_such_key", one()),
        setting("layer", SettingsBlock::Fold, "nelements", one()),
        setting("f", SettingsBlock::Fold, "limb_wl", one()),
        setting(
            "layer",
            SettingsBlock::Main,
            "nelements",
            Some(json!("many")),
        ),
        setting(
            "f",
            SettingsBlock::Main,
            "solver_kwargs",
            Some(json!({"no_such_key": 1})),
        ),
    ] {
        rejected_edit(&mut engine, edit);
    }
}

#[test]
fn setting_of_a_value_that_is_not_finite_is_rejected() {
    let mut engine = settings_engine();
    // `serde_json` changes a number that is not finite into null. A null value
    // must not remove or keep the setting without an error.
    for value in [f64::NAN, f64::INFINITY] {
        rejected_edit(
            &mut engine,
            setting(
                "layer",
                SettingsBlock::Main,
                "nelements",
                Some(json!(value)),
            ),
        );
        rejected_edit(
            &mut engine,
            setting(
                "f",
                SettingsBlock::Main,
                "fault_center",
                Some(json!([value, 0.0, 0.0])),
            ),
        );
    }
}

#[test]
fn setting_edit_marks_the_features_of_the_report_stale() {
    const FEATURES: [Spec; 3] = [
        ("foliation", "base", &[]),
        ("foliation", "upper", &["base"]),
        ("foliation", "other", &[]),
    ];
    let mut engine = make_engine(&recipe_text(&FEATURES), 1);
    // The job source stays set: a different rule applies with no job source.
    let jobs = FlatJobs::new(&["base", "upper", "other"], 0.0);
    engine.set_job_source(jobs.clone());
    engine.update().expect("update");
    assert!(engine.stale().is_empty());
    let calls = jobs.calls();
    let values = engine.evaluate_feature("base", &PROBE).expect("base");
    let impact = engine
        .edit(setting(
            "base",
            SettingsBlock::Main,
            "nelements",
            Some(json!(500.0)),
        ))
        .expect("a valid edit");
    let report: Vec<String> = impact.features.into_iter().map(|(name, _)| name).collect();
    assert!(report.contains(&"base".to_string()), "report: {report:?}");
    assert!(!report.contains(&"other".to_string()));
    assert_eq!(engine.stale(), report);
    // An edit builds nothing.
    assert_eq!(jobs.calls(), calls);
    assert_eq!(
        engine.evaluate_feature("base", &PROBE).expect("base"),
        values
    );
}

/// A callback for the external features. The update does not call it.
struct Unused;

impl FeatureCallback for Unused {
    fn evaluate(&self, _feature: &str, _points: &[f64]) -> Result<Vec<f64>, String> {
        Err("not used".to_string())
    }
}

#[test]
fn setting_edit_makes_external_dependents_stale() {
    const FEATURES: [Spec; 2] = [("foliation", "base", &[]), ("foliation", "other", &[])];
    let mut engine = make_engine(&recipe_text(&FEATURES), 1);
    engine.set_job_source(FlatJobs::new(&["base", "other"], 0.0));
    engine.set_callback(Arc::new(Unused));
    engine
        .add_external_feature("py", &["base"])
        .expect("add py");
    engine
        .add_external_feature("py2", &["py"])
        .expect("add py2");
    engine.update().expect("update");
    applied(
        &mut engine,
        setting("base", SettingsBlock::Main, "nelements", Some(json!(500.0))),
    );
    assert_eq!(engine.stale(), ["base", "py", "py2"]);
}

// ---------------------------------------------------------------- bounding box

fn bbox(maximum: [f64; 3]) -> BoundingBoxEntry {
    BoundingBoxEntry {
        local_origin: None,
        local_rotation: None,
        maximum,
        nsteps: [4, 4, 4],
        origin: [0.0; 3],
    }
}

#[test]
fn bbox_replaces_the_box() {
    let mut engine = settings_engine();
    let new = bbox([2000.0, 2000.0, 500.0]);
    applied(&mut engine, Edit::BoundingBox(new.clone()));
    assert_eq!(engine.recipe().model.bounding_box, new);
}

#[test]
fn bbox_with_a_value_that_is_not_finite_is_rejected() {
    let mut engine = settings_engine();
    for bad in [f64::NAN, f64::INFINITY] {
        rejected_edit(&mut engine, Edit::BoundingBox(bbox([bad, 1.0, 1.0])));
        let mut rotated = bbox([1.0; 3]);
        rotated.local_rotation = Some([[1.0, 0.0, 0.0], [0.0, bad, 0.0], [0.0, 0.0, 1.0]]);
        rejected_edit(&mut engine, Edit::BoundingBox(rotated));
    }
}

// ---------------------------------------------------------------- features

fn foliation(extra: Value) -> Box<Feature> {
    let mut value = json!({"kind": "foliation", "name": "new"});
    for (key, v) in extra.as_object().expect("an object") {
        value[key] = v.clone();
    }
    Box::new(serde_json::from_value(value).expect("a feature"))
}

#[test]
fn feature_add_with_data_makes_an_inline_source() {
    let mut engine = data_engine();
    let data = table(&[(9.0, "new")]);
    applied(
        &mut engine,
        Edit::AddFeature {
            entry: foliation(json!({})),
            data: Some(data.clone()),
        },
    );
    assert_eq!(*raw(&engine, &DataTarget::Feature("new".into())), data);
    let Some(Feature::Foliation(new)) = feature(&engine, "new") else {
        panic!("no new foliation");
    };
    assert!(matches!(new.data_source, Some(DataSource::Inline(_))));
}

#[test]
fn feature_add_with_a_reference_source_reads_the_file() {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("edit_add_reference");
    std::fs::create_dir_all(&folder).expect("a folder");
    std::fs::write(
        folder.join("new.csv"),
        "X,Y,Z,val,feature_name\n9,2,3,0,new\n",
    )
    .expect("a CSV file");
    let text = common::recipe_text_raw(&[r#"{"kind":"foliation","name":"a"}"#.to_string()]);
    let mut engine = Model::from_recipe_str(
        &text,
        true,
        Some(&folder),
        std::sync::Arc::new(common::TestFactory),
        Default::default(),
    )
    .expect("engine");
    applied(
        &mut engine,
        Edit::AddFeature {
            entry: foliation(json!({"data_source": {"kind": "reference", "path": "new.csv"}})),
            data: None,
        },
    );
    assert_eq!(
        *raw(&engine, &DataTarget::Feature("new".into())),
        table(&[(9.0, "new")])
    );
}

#[test]
fn feature_add_with_data_and_a_data_source_is_rejected() {
    let mut engine = data_engine();
    rejected_edit(
        &mut engine,
        Edit::AddFeature {
            entry: foliation(json!({"data_source": inline(&[(1.0, "new")])})),
            data: Some(table(&[(9.0, "new")])),
        },
    );
}

#[test]
fn feature_add_with_a_name_in_use_or_an_unknown_fault_is_rejected() {
    let mut engine = data_engine();
    let mut duplicate = foliation(json!({}));
    if let Feature::Foliation(e) = duplicate.as_mut() {
        e.name = "a".into();
    }
    // The check of the load can give a recipe error.
    for entry in [duplicate, foliation(json!({"faults": ["nothing"]}))] {
        let data = Some(table(&[(9.0, "new")]));
        let error = rejected(&mut engine, Edit::AddFeature { entry, data });
        assert!(
            matches!(error, ModelError::Edit { .. } | ModelError::Recipe { .. }),
            "got {error:?}"
        );
    }
}

#[test]
fn feature_add_with_fold_and_frame_is_rejected() {
    let mut engine = relationship_engine();
    rejected_edit(
        &mut engine,
        Edit::AddFeature {
            entry: foliation(json!({"fold": {"fold_frame": "frame"}, "frame": {}})),
            data: Some(table(&[(9.0, "new")])),
        },
    );
}

fn add(entry: Box<Feature>) -> Edit {
    Edit::AddFeature { entry, data: None }
}

fn domain_fault() -> Box<Feature> {
    let value = json!({"kind": "domain_fault", "name": "new"});
    Box::new(serde_json::from_value(value).expect("a feature"))
}

#[test]
fn feature_add_with_no_data_rows_is_rejected() {
    // The model table has no row for `new`.
    let mut engine = data_engine();
    rejected_edit(&mut engine, add(foliation(json!({}))));
    rejected_edit(
        &mut engine,
        add(foliation(json!({"data_source": inline(&[])}))),
    );
    rejected_edit(
        &mut engine,
        Edit::AddFeature {
            entry: foliation(json!({})),
            data: Some(table(&[])),
        },
    );
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("edit_header_only.csv");
    std::fs::write(&path, "X,Y,Z,val,feature_name\n").expect("a CSV file");
    let source = json!({"data_source": {"kind": "reference", "path": path}});
    rejected_edit(&mut engine, add(foliation(source)));
    // There is no model table.
    let mut engine = relationship_engine();
    rejected_edit(&mut engine, add(foliation(json!({}))));
    rejected_edit(&mut engine, add(domain_fault()));
}

#[test]
fn feature_add_that_uses_the_model_table_is_accepted() {
    let source = json!({"data_source": inline(&[(1.0, "new")])});
    let mut with_rows = engine(json!([]), source);
    applied(&mut with_rows, add(foliation(json!({}))));
    // A domain fault needs no row of its own in the model table.
    applied(&mut data_engine(), add(domain_fault()));
}

fn remove(name: &str) -> Edit {
    Edit::RemoveFeature { name: name.into() }
}

#[test]
fn feature_remove_drops_the_entry_and_its_table() {
    let mut engine = engine(
        json!([
            {"kind": "foliation", "name": "own", "data_source": inline(&[(1.0, "own")])},
            {"kind": "foliation", "name": "other"},
        ]),
        json!({}),
    );
    applied(&mut engine, remove("own"));
    assert!(feature(&engine, "own").is_none());
    assert!(feature(&engine, "other").is_some());
    assert!(engine.definition().raw_data(&self::own()).is_none());
    assert_eq!(engine.stale(), vec!["other".to_string()]);
}

#[test]
fn feature_remove_of_a_used_feature_is_rejected() {
    let uses = [
        json!({"faults": ["f"]}),
        json!({"cut_by": [{"feature": "f", "keep": "below", "value": 0.0}]}),
        json!({"regions": [{"feature": "f", "kind": "positive"}]}),
    ];
    for extra in uses {
        let mut user = json!({"kind": "foliation", "name": "layer"});
        for (key, v) in extra.as_object().expect("an object") {
            user[key] = v.clone();
        }
        let mut engine = engine(
            json!([{"kind": "fault", "name": "f", "displacement": 500.0}, user]),
            json!({}),
        );
        match rejected(&mut engine, remove("f")) {
            ModelError::InUse { name, users } => {
                assert_eq!(name, "f");
                assert_eq!(users, vec!["layer".to_string()]);
            }
            other => panic!("InUse expected, got {other:?}"),
        }
    }
}

#[test]
fn feature_remove_of_an_unknown_feature_is_rejected() {
    let mut engine = data_engine();
    rejected_edit(&mut engine, remove("nothing"));
}

// ---------------------------------------------------------------- relationships

fn relationship_engine() -> Model {
    engine(
        json!([
            {"kind": "foliation", "name": "base"},
            {"kind": "foliation", "name": "layer"},
            {"kind": "fault", "name": "f", "displacement": 500.0},
            {"kind": "fault", "name": "g", "displacement": 500.0},
            {"kind": "fold_frame", "name": "frame"},
        ]),
        json!({}),
    )
}

fn acts(target: &str, fault: &str) -> Relationship {
    Relationship::FaultActs {
        target: target.into(),
        fault: fault.into(),
    }
}

fn cut(target: &str, source: &str, value: f64) -> Relationship {
    Relationship::Cut {
        target: target.into(),
        entry: CutEntry {
            feature: source.into(),
            keep: Keep::Below,
            value,
        },
    }
}

fn base_of(feature: &str, value: f64) -> Relationship {
    Relationship::UnconformityBase {
        feature: feature.into(),
        value,
        kind: UnconformityType::Erosional,
    }
}

/// One relationship of each kind that an edit can add. The history gives an unconformity base.
fn each_relationship() -> Vec<Relationship> {
    vec![
        acts("layer", "f"),
        Relationship::Abut {
            target: "g".into(),
            entry: AbutEntry {
                fault: "f".into(),
                side: Side::Positive,
            },
        },
        Relationship::Splay {
            target: "g".into(),
            host: "f".into(),
        },
        Relationship::Folds {
            target: "layer".into(),
            frame: "frame".into(),
        },
        cut("layer", "base", 0.0),
        Relationship::Region {
            target: "layer".into(),
            entry: RegionEntry {
                feature: Some("base".into()),
                kind: RegionKind::Positive,
                point: None,
                vector: None,
            },
        },
    ]
}

#[test]
fn relationship_add_records_each_kind() {
    for relationship in each_relationship() {
        let mut engine = relationship_engine();
        applied(&mut engine, Edit::AddRelationship(relationship.clone()));
        assert!(
            engine.definition().relationships().contains(&relationship),
            "{relationship:?}"
        );
    }
}

#[test]
fn relationship_remove_drops_each_kind() {
    for relationship in each_relationship() {
        let mut engine = relationship_engine();
        applied(&mut engine, Edit::AddRelationship(relationship.clone()));
        applied(&mut engine, Edit::RemoveRelationship(relationship.clone()));
        assert!(
            !engine.definition().relationships().contains(&relationship),
            "{relationship:?}"
        );
    }
}

#[test]
fn relationship_add_of_an_unknown_feature_is_rejected() {
    let mut engine = relationship_engine();
    for relationship in [acts("nothing", "f"), acts("layer", "nothing")] {
        rejected_edit(&mut engine, Edit::AddRelationship(relationship));
    }
}

#[test]
fn relationship_add_of_a_fold_to_a_foliation_with_a_frame_is_rejected() {
    let mut engine = engine(
        json!([
            {"kind": "fold_frame", "name": "frame"},
            {"kind": "foliation", "name": "layer", "frame": {}},
        ]),
        json!({}),
    );
    rejected_edit(
        &mut engine,
        Edit::AddRelationship(Relationship::Folds {
            target: "layer".into(),
            frame: "frame".into(),
        }),
    );
}

#[test]
fn relationship_add_of_a_value_that_is_not_finite_is_rejected() {
    let mut engine = relationship_engine();
    rejected_edit(
        &mut engine,
        Edit::AddRelationship(cut("layer", "base", f64::NAN)),
    );
}

#[test]
fn relationship_add_that_makes_a_cycle_is_rejected() {
    for (first, second) in [
        (acts("f", "g"), acts("g", "f")),
        (cut("layer", "base", 0.0), cut("base", "layer", 0.0)),
    ] {
        let mut engine = relationship_engine();
        applied(&mut engine, Edit::AddRelationship(first));
        // The check of the load can give a recipe error.
        let error = rejected(&mut engine, Edit::AddRelationship(second));
        assert!(
            matches!(error, ModelError::Edit { .. } | ModelError::Recipe { .. }),
            "got {error:?}"
        );
    }
}

#[test]
fn relationship_remove_of_an_unknown_feature_is_rejected() {
    let mut engine = relationship_engine();
    rejected_edit(&mut engine, Edit::RemoveRelationship(acts("nothing", "f")));
}

#[test]
fn relationship_remove_of_an_absent_relationship_is_rejected() {
    let mut engine = relationship_engine();
    for relationship in each_relationship() {
        rejected_edit(&mut engine, Edit::RemoveRelationship(relationship));
    }
}

// ---------------------------------------------------------------- history

/// The inline table of a unit with one row at `x`.
fn unit_source(x: f64) -> Value {
    json!({"kind": "inline", "dataframe": {
        "columns": ["X", "Y", "Z", "kind"],
        "data": [[x, 2.0, 3.0, "inside"]],
    }})
}

/// The group `G` has the units `u1` and `u2` and the function `G`. The fault `f` is younger.
/// The group function has a setting. Each unit has its own table.
fn group_engine() -> Model {
    let history = json!([
        {"kind": "unit", "name": "u1", "thickness": 10.0, "data_source": unit_source(1.0),
         "group": {"name": "G", "settings": {"nelements": 100.0}}},
        {"kind": "unit", "name": "u2", "thickness": 10.0, "data_source": unit_source(5.0)},
        {"kind": "fault", "feature": "f"},
    ]);
    engine(
        json!([
            {"kind": "fault", "name": "f", "displacement": 500.0},
            {"kind": "foliation", "name": "other"},
        ]),
        json!({"history": history}),
    )
}

/// The `nelements` setting that the group block of `u1` holds.
fn block_setting(engine: &Model) -> Option<Value> {
    let unit = engine
        .definition()
        .source()
        .model
        .history
        .iter()
        .find_map(|event| match event {
            loop_model_core::history::HistoryEvent::Unit(u) if u.name == "u1" => Some(u),
            _ => None,
        })
        .expect("the unit u1");
    let block = unit.group.as_ref().expect("the group block");
    let settings = serde_json::to_value(&block.settings).expect("JSON");
    settings.get("nelements").cloned()
}

#[test]
fn feature_add_of_a_fault_is_rejected() {
    let mut engine = group_engine();
    let fault: Feature = serde_json::from_value(json!(
        {"kind": "fault", "name": "new", "displacement": 1.0}
    ))
    .expect("a feature");
    rejected_edit(&mut engine, add(Box::new(fault)));
}

#[test]
fn feature_remove_of_a_group_function_gives_in_use() {
    let mut engine = group_engine();
    match rejected(&mut engine, remove("G")) {
        ModelError::InUse { name, users } => {
            assert_eq!(name, "G");
            assert_eq!(users, vec!["u1".to_string(), "u2".to_string()]);
        }
        other => panic!("InUse expected, got {other:?}"),
    }
}

#[test]
fn feature_remove_of_a_fault_drops_its_event() {
    let mut engine = group_engine();
    applied(&mut engine, remove("f"));
    assert!(feature(&engine, "f").is_none());
    assert!(feature(&engine, "G").is_some());
}

#[test]
fn relationship_add_that_the_history_gives_is_rejected() {
    let mut engine = group_engine();
    for relationship in [
        base_of("G", 0.0),
        base_of("other", 0.0),
        acts("G", "f"),
        cut("G", "other", 0.0),
    ] {
        rejected_edit(&mut engine, Edit::AddRelationship(relationship));
    }
}

#[test]
fn setting_of_a_group_function_changes_the_group_block() {
    let mut engine = group_engine();
    assert_eq!(block_setting(&engine), Some(json!(100.0)));
    applied(
        &mut engine,
        setting("G", SettingsBlock::Main, "nelements", Some(json!(2000.0))),
    );
    assert_eq!(block_setting(&engine), Some(json!(2000.0)));
    assert_eq!(entry(&engine, "G")["settings"]["nelements"], 2000.0);
    applied(
        &mut engine,
        setting("G", SettingsBlock::Main, "nelements", None),
    );
    assert_eq!(block_setting(&engine), None);
}

#[test]
fn setting_of_a_group_function_with_a_wrong_block_or_key_is_rejected() {
    let mut engine = group_engine();
    let one = || Some(json!(1.0));
    for edit in [
        setting("G", SettingsBlock::Fold, "limb_wl", one()),
        setting("G", SettingsBlock::Frame, "buffer", one()),
        setting("G", SettingsBlock::Main, "no_such_key", one()),
    ] {
        rejected_edit(&mut engine, edit);
    }
    assert_eq!(block_setting(&engine), Some(json!(100.0)));
}

#[test]
fn data_edit_of_a_unit_changes_the_table_of_the_unit() {
    let mut engine = group_engine();
    let target = DataTarget::Unit("u1".into());
    let impact = engine
        .edit(data_set(target.clone(), 0, "X", CellValue::Float(40.0)))
        .expect("a valid edit");
    assert!(matches!(
        raw(&engine, &target).columns[0],
        RawColumn::Number(ref values) if values == &[40.0]
    ));
    // The table of the other unit does not change.
    let other = DataTarget::Unit("u2".into());
    assert!(matches!(
        raw(&engine, &other).columns[0],
        RawColumn::Number(ref values) if values == &[5.0]
    ));
    let report: Vec<String> = impact.features.into_iter().map(|(name, _)| name).collect();
    assert!(report.contains(&"G".to_string()), "report: {report:?}");
}

#[test]
fn data_edit_of_an_unknown_unit_is_rejected() {
    let mut engine = group_engine();
    let target = DataTarget::Unit("nothing".into());
    rejected_edit(&mut engine, data_set(target, 0, "X", CellValue::Float(1.0)));
    let target = DataTarget::Unit("u1".into());
    rejected_edit(&mut engine, data_set(target, 3, "X", CellValue::Float(1.0)));
}

// ---------------------------------------------------------------- fault edits

/// A fault with all optional keys, a foliation and a domain fault.
fn fault_edit_engine() -> Model {
    engine(
        json!([
            {"kind": "fault", "name": "f", "displacement": 500.0, "steps": 5,
             "profile": {"type": "displacement", "scale": 1.0,
                         "gx": {"type": "ones"}, "gy": {"type": "ones"},
                         "gz": {"type": "ones"}},
             "geometry_updates": [{"fault_centre": [1.0, 2.0, 3.0]}]},
            {"kind": "foliation", "name": "layer"},
            {"kind": "domain_fault", "name": "d"},
        ]),
        json!({}),
    )
}

fn fault_profile(scale: f64) -> recipe::Profile {
    serde_json::from_value(json!({
        "type": "displacement", "scale": scale,
        "gx": {"type": "ones"}, "gy": {"type": "ones"}, "gz": {"type": "ones"},
    }))
    .expect("profile")
}

/// A profile with a scale that JSON cannot carry (for example NaN).
fn profile_with_scale(scale: f64) -> recipe::Profile {
    let mut profile = fault_profile(1.0);
    let recipe::Profile::Displacement(d) = &mut profile else {
        panic!("a displacement profile");
    };
    d.scale = scale;
    profile
}

fn fault_updates(z: f64) -> Vec<recipe::GeometryUpdate> {
    serde_json::from_value(json!([{"fault_centre": [4.0, 5.0, z]}])).expect("updates")
}

/// The 4 fault edits of a fault `fault`, each with a valid value.
fn valid_fault_edits(fault: &str) -> Vec<Edit> {
    vec![
        Edit::FaultDisplacement {
            fault: fault.into(),
            value: 12.0,
        },
        Edit::FaultProfile {
            fault: fault.into(),
            profile: Some(fault_profile(2.0)),
        },
        Edit::FaultSteps {
            fault: fault.into(),
            steps: Some(7),
        },
        Edit::GeometryUpdates {
            fault: fault.into(),
            updates: Some(fault_updates(6.0)),
        },
    ]
}

#[test]
fn fault_edit_sets_the_displacement_the_profile_the_steps_and_the_updates() {
    let mut engine = fault_edit_engine();
    for edit in valid_fault_edits("f") {
        applied(&mut engine, edit);
    }
    let f = entry(&engine, "f");
    assert_eq!(f["displacement"], json!(12.0));
    assert_eq!(f["steps"], json!(7));
    assert_eq!(f["profile"]["scale"], json!(2.0));
    assert_eq!(
        f["geometry_updates"][0]["fault_centre"],
        json!([4.0, 5.0, 6.0])
    );
}

#[test]
fn fault_edit_with_none_removes_the_profile_the_steps_and_the_updates() {
    let mut engine = fault_edit_engine();
    applied(
        &mut engine,
        Edit::FaultProfile {
            fault: "f".into(),
            profile: None,
        },
    );
    applied(
        &mut engine,
        Edit::FaultSteps {
            fault: "f".into(),
            steps: None,
        },
    );
    applied(
        &mut engine,
        Edit::GeometryUpdates {
            fault: "f".into(),
            updates: None,
        },
    );
    let f = entry(&engine, "f");
    for key in ["profile", "steps", "geometry_updates"] {
        assert!(f.get(key).is_none(), "{key} is still in {f}");
    }
    assert_eq!(f["displacement"], json!(500.0));
}

#[test]
fn fault_edit_of_an_unknown_name_or_a_name_that_is_not_a_fault_is_rejected() {
    let mut engine = fault_edit_engine();
    for name in ["nothing", "layer", "d"] {
        for edit in valid_fault_edits(name) {
            rejected_edit(&mut engine, edit);
        }
    }
    // The same edits of the fault are valid.
    for edit in valid_fault_edits("f") {
        applied(&mut engine, edit);
    }
}

#[test]
fn fault_edit_with_a_number_that_is_not_finite_is_rejected() {
    let mut engine = fault_edit_engine();
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        rejected_edit(
            &mut engine,
            Edit::FaultDisplacement {
                fault: "f".into(),
                value,
            },
        );
        rejected_edit(
            &mut engine,
            Edit::FaultProfile {
                fault: "f".into(),
                profile: Some(profile_with_scale(value)),
            },
        );
        let mut updates = fault_updates(1.0);
        updates[0].fault_centre = Some([4.0, 5.0, value]);
        rejected_edit(
            &mut engine,
            Edit::GeometryUpdates {
                fault: "f".into(),
                updates: Some(updates),
            },
        );
    }
    applied(
        &mut engine,
        Edit::FaultDisplacement {
            fault: "f".into(),
            value: -3.0,
        },
    );
    assert_eq!(entry(&engine, "f")["displacement"], json!(-3.0));
}

#[test]
fn fault_edit_with_steps_below_1_is_rejected() {
    let mut engine = fault_edit_engine();
    for steps in [0, -3] {
        rejected_edit(
            &mut engine,
            Edit::FaultSteps {
                fault: "f".into(),
                steps: Some(steps),
            },
        );
    }
    applied(
        &mut engine,
        Edit::FaultSteps {
            fault: "f".into(),
            steps: Some(1),
        },
    );
    assert_eq!(entry(&engine, "f")["steps"], json!(1));
}

#[test]
fn fault_edit_with_a_cubic_profile_of_fewer_than_3_constraints_is_rejected() {
    let mut engine = fault_edit_engine();
    let cubic = |constraints: Value| -> recipe::Profile {
        serde_json::from_value(json!({
            "type": "displacement", "scale": 1.0,
            "gx": {"type": "cubic", "constraints": constraints},
            "gy": {"type": "ones"}, "gz": {"type": "ones"},
        }))
        .expect("profile")
    };
    let few = cubic(json!([
        {"type": "value", "x": 0.0, "y": 0.0},
        {"type": "value", "x": 1.0, "y": 1.0},
    ]));
    let error = rejected(
        &mut engine,
        Edit::FaultProfile {
            fault: "f".into(),
            profile: Some(few),
        },
    );
    assert!(
        matches!(error, ModelError::Instructions { .. }),
        "got {error:?}"
    );

    // A cubic profile of 4 constraints is valid.
    let enough = cubic(json!([
        {"type": "value", "x": 0.0, "y": -1.0},
        {"type": "value", "x": 1.0, "y": 0.0},
        {"type": "gradient", "x": 0.0, "y": 0.0},
        {"type": "gradient", "x": 1.0, "y": 0.0},
    ]));
    applied(
        &mut engine,
        Edit::FaultProfile {
            fault: "f".into(),
            profile: Some(enough),
        },
    );
}
