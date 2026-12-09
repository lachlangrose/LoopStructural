//! The edits of a model definition: each edit kind, valid and invalid.
#![cfg(feature = "recipe")]

pub mod common;

use common::{FlatJobs, PROBE, Spec, make_engine, recipe_text};
use loop_model_core::api::{Engine, FeatureCallback};
use loop_model_core::error::ModelError;
use loop_model_core::recipe::{
    self, AbutEntry, BoundingBoxEntry, ColumnElement, ColumnUnconformityEntry,
    ColumnUnconformityType, CutEntry, DataSource, Feature, Keep, RegionEntry, RegionKind, Side,
    UnconformityType, UnitEntry,
};
use loop_model_core::{
    CellValue, ColumnEdit, DataTarget, Edit, RawColumn, RawTable, Relationship, RowEdit,
    SettingsBlock,
};
use serde_json::{Value, json};
use std::sync::Arc;

// ---------------------------------------------------------------- helpers

/// Make an engine from the features and the other keys of the `model` section.
fn engine(features: Value, extra: Value) -> Engine {
    let mut model = json!({
        "bounding_box": {"origin": [0, 0, 0], "maximum": [1000, 1000, 1000], "nsteps": [5, 5, 5]},
        "stratigraphic_column": {"elements": [], "group_mapping": {}},
        "features": features,
    });
    for (key, value) in extra.as_object().expect("an object") {
        model[key] = value.clone();
    }
    let recipe = json!({
        "schema": "LoopStructural.GeologicalModelRecipe",
        "version": 2,
        "model": model,
    });
    make_engine(&recipe.to_string(), 1)
}

/// The edit must fail and the definition must not change. Return the error.
fn rejected(engine: &mut Engine, edit: Edit) -> ModelError {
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
fn rejected_edit(engine: &mut Engine, edit: Edit) {
    let error = rejected(engine, edit);
    assert!(matches!(error, ModelError::Edit { .. }), "got {error:?}");
}

/// The edit must succeed.
fn applied(engine: &mut Engine, edit: Edit) {
    engine.edit(edit).expect("a valid edit");
}

/// Return the feature entry of `name`.
fn feature<'a>(engine: &'a Engine, name: &str) -> Option<&'a Feature> {
    engine
        .recipe()
        .model
        .features
        .iter()
        .flatten()
        .find(|f| f.name() == name)
}

/// Return the entry of `name` as a JSON value, to read its keys.
fn entry(engine: &Engine, name: &str) -> Value {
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
fn data_engine() -> Engine {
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

fn raw<'a>(engine: &'a Engine, target: &DataTarget) -> &'a RawTable {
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
fn settings_engine() -> Engine {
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
    let mut engine = Engine::from_recipe_str(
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
fn feature_remove_drops_the_entry_its_table_and_its_unconformities() {
    let mut engine = engine(
        json!([
            {"kind": "foliation", "name": "own", "data_source": inline(&[(1.0, "own")])},
            {"kind": "foliation", "name": "other"},
        ]),
        json!({"unconformities": [{"feature": "own", "type": "erosional", "value": 0.0}]}),
    );
    applied(&mut engine, remove("own"));
    assert!(feature(&engine, "own").is_none());
    assert!(feature(&engine, "other").is_some());
    assert!(engine.definition().raw_data(&self::own()).is_none());
    assert!(
        engine
            .recipe()
            .model
            .unconformities
            .iter()
            .flatten()
            .next()
            .is_none()
    );
    assert_eq!(engine.stale(), vec!["other".to_string()]);
}

#[test]
fn feature_remove_keeps_the_group_mapping() {
    let mut engine = column_engine();
    applied(&mut engine, remove("young"));
    assert!(feature(&engine, "young").is_none());
    assert_mapping(&engine, &[("Group_0", "young"), ("Group_1", "old")]);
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

fn relationship_engine() -> Engine {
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

/// One relationship of each kind.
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
        base_of("base", 0.0),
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
    for relationship in [cut("layer", "base", f64::NAN), base_of("base", f64::NAN)] {
        rejected_edit(&mut engine, Edit::AddRelationship(relationship));
    }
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

// ---------------------------------------------------------------- unconformity

/// `base` has an unconformity at 0. `upper` and `side` cut with it, `deep` cuts at 5.
fn unconformity_engine() -> Engine {
    let cut_at = |name: &str, value: f64| {
        json!({"kind": "foliation", "name": name,
               "cut_by": [{"feature": "base", "keep": "below", "value": value}]})
    };
    engine(
        json!([
            {"kind": "foliation", "name": "base"},
            cut_at("upper", 0.0),
            cut_at("side", 0.0),
            cut_at("deep", 5.0),
        ]),
        json!({"unconformities": [{"feature": "base", "type": "erosional", "value": 0.0}]}),
    )
}

fn set_unconformity(feature: &str, value: f64, new_value: f64) -> Edit {
    Edit::SetUnconformity {
        feature: feature.into(),
        value,
        new_value,
        kind: UnconformityType::Onlap,
    }
}

#[test]
fn unconformity_set_changes_the_entry_and_each_matching_cut() {
    let mut engine = unconformity_engine();
    applied(&mut engine, set_unconformity("base", 0.0, 2.0));
    let list = engine.recipe().model.unconformities.clone().expect("list");
    assert_eq!(list.len(), 1);
    assert_eq!(
        (list[0].value, list[0].kind),
        (2.0, UnconformityType::Onlap)
    );
    for (name, value) in [("upper", 2.0), ("side", 2.0), ("deep", 5.0)] {
        assert_eq!(entry(&engine, name)["cut_by"][0]["value"], value, "{name}");
    }
}

#[test]
fn unconformity_set_of_an_unknown_one_is_rejected() {
    let mut engine = unconformity_engine();
    for edit in [
        set_unconformity("nothing", 0.0, 1.0),
        set_unconformity("base", 99.0, 1.0),
    ] {
        rejected_edit(&mut engine, edit);
    }
}

#[test]
fn unconformity_set_of_a_value_that_is_not_finite_is_rejected() {
    let mut engine = unconformity_engine();
    for value in [f64::NAN, f64::INFINITY] {
        rejected_edit(&mut engine, set_unconformity("base", 0.0, value));
    }
}

// ---------------------------------------------------------------- column

fn unit_entry(uuid: &str, thickness: f64, min: f64, max: f64) -> UnitEntry {
    UnitEntry {
        colour: None,
        id: None,
        max_value: Some(max),
        min_value: Some(min),
        name: uuid.into(),
        thickness: Some(thickness),
        uuid: Some(uuid.into()),
    }
}

fn unit(uuid: &str, thickness: f64) -> ColumnElement {
    ColumnElement::Unit(unit_entry(uuid, thickness, 0.0, thickness))
}

fn marker(uuid: &str) -> ColumnElement {
    ColumnElement::Unconformity(ColumnUnconformityEntry {
        name: uuid.into(),
        unconformity_type: ColumnUnconformityType::Erode,
        uuid: Some(uuid.into()),
    })
}

/// An engine with a column. The first element is the oldest.
fn column_engine_of(elements: &[ColumnElement], mapping: Value) -> Engine {
    let features: Vec<Value> = ["a", "b", "c", "old", "young"]
        .iter()
        .map(|n| json!({"kind": "foliation", "name": n}))
        .collect();
    engine(
        Value::Array(features),
        json!({"stratigraphic_column": {"elements": elements, "group_mapping": mapping}}),
    )
}

/// Bottom to top: `u1 u2 | u3 u4`. The top group is `Group_0`.
fn column_engine() -> Engine {
    column_engine_mapped(json!({"Group_0": "young", "Group_1": "old"}))
}

/// The column of `column_engine` with a different group mapping.
fn column_engine_mapped(mapping: Value) -> Engine {
    column_engine_of(
        &[
            ColumnElement::Unit(unit_entry("u1", 10.0, 0.0, 10.0)),
            ColumnElement::Unit(unit_entry("u2", 20.0, 10.0, 30.0)),
            marker("m1"),
            ColumnElement::Unit(unit_entry("u3", 5.0, 0.0, 5.0)),
            ColumnElement::Unit(unit_entry("u4", 7.0, 5.0, 12.0)),
        ],
        mapping,
    )
}

/// Bottom to top: `u1 | u2 | u3`, with the foliations `a`, `b` and `c`.
fn three_groups() -> Engine {
    column_engine_of(
        &[
            unit("u1", 1.0),
            marker("m1"),
            unit("u2", 1.0),
            marker("m2"),
            unit("u3", 1.0),
        ],
        json!({"Group_0": "c", "Group_1": "b", "Group_2": "a"}),
    )
}

fn assert_mapping(engine: &Engine, expected: &[(&str, &str)]) {
    let found: Vec<(&str, &str)> = engine
        .recipe()
        .model
        .stratigraphic_column
        .group_mapping
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    assert_eq!(found, expected);
}

/// The `(uuid, min_value, max_value)` of each unit, oldest first.
fn ranges(engine: &Engine) -> Vec<(String, f64, f64)> {
    engine
        .recipe()
        .model
        .stratigraphic_column
        .elements
        .iter()
        .filter_map(|e| match e {
            ColumnElement::Unit(u) => Some((
                u.uuid.clone().expect("uuid"),
                u.min_value.expect("min_value"),
                u.max_value.expect("max_value"),
            )),
            ColumnElement::Unconformity(_) => None,
        })
        .collect()
}

fn assert_ranges(engine: &Engine, expected: [(f64, f64); 4]) {
    let expected: Vec<(String, f64, f64)> = ["u1", "u2", "u3", "u4"]
        .iter()
        .zip(expected)
        .map(|(n, (min, max))| (n.to_string(), min, max))
        .collect();
    assert_eq!(ranges(engine), expected);
}

fn insert(index: usize, element: ColumnElement) -> Edit {
    Edit::Column(ColumnEdit::Insert { index, element })
}

fn column_remove(uuid: &str) -> Edit {
    Edit::Column(ColumnEdit::Remove { uuid: uuid.into() })
}

fn replace(uuid: &str, element: ColumnElement) -> Edit {
    Edit::Column(ColumnEdit::Replace {
        uuid: uuid.into(),
        element,
    })
}

fn map_group(unit_uuid: &str, feature: Option<&str>) -> Edit {
    Edit::Column(ColumnEdit::MapGroup {
        unit_uuid: unit_uuid.into(),
        feature: feature.map(String::from),
    })
}

#[test]
fn column_insert_of_a_marker_splits_a_group_and_the_oldest_part_keeps_it() {
    let mut engine = column_engine();
    applied(&mut engine, insert(4, marker("m2")));
    assert_eq!(
        engine.recipe().model.stratigraphic_column.elements[4],
        marker("m2")
    );
    // `u3` is the oldest unit of the group of `young`. `u4` is a new group.
    assert_mapping(&engine, &[("Group_1", "young"), ("Group_2", "old")]);
}

#[test]
fn column_insert_of_a_new_top_group_keeps_the_foliations() {
    let mut engine = three_groups();
    applied(&mut engine, insert(5, marker("m3")));
    assert_mapping(
        &engine,
        &[("Group_0", "c"), ("Group_1", "b"), ("Group_2", "a")],
    );
    applied(&mut engine, insert(6, unit("u4", 1.0)));
    assert_mapping(
        &engine,
        &[("Group_1", "c"), ("Group_2", "b"), ("Group_3", "a")],
    );
}

#[test]
fn column_insert_that_is_not_valid_is_rejected() {
    let mut engine = column_engine();
    rejected_edit(&mut engine, insert(6, marker("m2")));
    rejected_edit(&mut engine, insert(0, unit("u0", f64::NAN)));
}

#[test]
fn column_remove_of_a_marker_joins_the_groups_and_the_older_one_wins() {
    let mut engine = column_engine();
    applied(&mut engine, column_remove("m1"));
    assert_eq!(engine.recipe().model.stratigraphic_column.elements.len(), 4);
    assert_mapping(&engine, &[("Group_0", "old")]);
}

#[test]
fn column_remove_of_a_marker_drops_the_foliation_of_the_newer_group() {
    // The older group has no foliation, so the joined group has none (plan OP2).
    let mut engine = column_engine_mapped(json!({"Group_0": "young"}));
    applied(&mut engine, column_remove("m1"));
    assert_mapping(&engine, &[]);
}

#[test]
fn column_insert_after_a_removed_foliation_keeps_the_mapping() {
    let mut engine = column_engine();
    applied(&mut engine, remove("young"));
    applied(&mut engine, insert(5, unit("u5", 1.0)));
    assert_mapping(&engine, &[("Group_0", "young"), ("Group_1", "old")]);
}

#[test]
fn column_remove_of_a_marker_keeps_the_foliation_of_each_other_group() {
    let mut engine = three_groups();
    applied(&mut engine, column_remove("m1"));
    assert_mapping(&engine, &[("Group_0", "c"), ("Group_1", "a")]);
}

#[test]
fn column_remove_of_an_unknown_uuid_is_rejected() {
    let mut engine = column_engine();
    rejected_edit(&mut engine, column_remove("nothing"));
}

#[test]
fn column_replace_of_a_thickness_computes_the_values_again() {
    let mut engine = column_engine();
    let new = ColumnElement::Unit(unit_entry("u1", 15.0, 0.0, 10.0));
    applied(&mut engine, replace("u1", new));
    assert_ranges(
        &engine,
        [(0.0, 15.0), (15.0, 35.0), (0.0, 5.0), (5.0, 12.0)],
    );
    assert_mapping(&engine, &[("Group_0", "young"), ("Group_1", "old")]);
}

#[test]
fn column_replace_permits_an_infinite_thickness() {
    let mut engine = column_engine();
    let new = ColumnElement::Unit(unit_entry("u1", f64::INFINITY, 0.0, 10.0));
    applied(&mut engine, replace("u1", new));
    assert_ranges(
        &engine,
        [
            (f64::NEG_INFINITY, 0.0),
            (0.0, 20.0),
            (0.0, 5.0),
            (5.0, 12.0),
        ],
    );
}

#[test]
fn column_replace_keeps_a_direct_change_of_the_values() {
    let mut engine = column_engine();
    let new = ColumnElement::Unit(unit_entry("u2", 20.0, 11.0, f64::INFINITY));
    applied(&mut engine, replace("u2", new));
    assert_ranges(
        &engine,
        [(0.0, 10.0), (11.0, f64::INFINITY), (0.0, 5.0), (5.0, 12.0)],
    );
}

#[test]
fn column_replace_that_is_not_valid_is_rejected() {
    let mut engine = column_engine();
    rejected_edit(&mut engine, replace("nothing", unit("nothing", 1.0)));
    rejected_edit(&mut engine, replace("u1", unit("u1", f64::NAN)));
    let nan_value = ColumnElement::Unit(unit_entry("u1", 10.0, f64::NAN, 10.0));
    rejected_edit(&mut engine, replace("u1", nan_value));
}

/// The column of `column_engine` with unit values that do not agree with the thicknesses.
fn stale_engine() -> Engine {
    column_engine_of(
        &[
            ColumnElement::Unit(unit_entry("u1", 10.0, 1.0, 2.0)),
            ColumnElement::Unit(unit_entry("u2", 20.0, 3.0, 4.0)),
            marker("m1"),
            ColumnElement::Unit(unit_entry("u3", 5.0, 5.0, 6.0)),
            ColumnElement::Unit(unit_entry("u4", 7.0, 7.0, 8.0)),
        ],
        json!({}),
    )
}

const STALE: [(f64, f64); 4] = [(1.0, 2.0), (3.0, 4.0), (5.0, 6.0), (7.0, 8.0)];
const COMPUTED: [(f64, f64); 4] = [(0.0, 10.0), (10.0, 30.0), (0.0, 5.0), (5.0, 12.0)];

#[test]
fn column_insert_of_a_unit_computes_the_values_again() {
    let mut engine = stale_engine();
    applied(&mut engine, insert(5, unit("u5", 1.0)));
    let found: Vec<(f64, f64)> = ranges(&engine).iter().map(|r| (r.1, r.2)).collect();
    assert_eq!(found[..4], COMPUTED);
    assert_eq!(found[4..], [(12.0, 13.0)]);
}

#[test]
fn column_insert_of_a_marker_keeps_the_values() {
    let mut engine = stale_engine();
    applied(&mut engine, insert(1, marker("m2")));
    assert_ranges(&engine, STALE);
}

#[test]
fn column_remove_of_an_element_keeps_the_values() {
    let mut engine = stale_engine();
    applied(&mut engine, column_remove("m1"));
    assert_ranges(&engine, STALE);
    applied(&mut engine, column_remove("u1"));
    let found: Vec<(f64, f64)> = ranges(&engine).iter().map(|r| (r.1, r.2)).collect();
    assert_eq!(found, STALE[1..]);
}

#[test]
fn column_replace_with_no_thickness_change_computes_the_values_again() {
    // A new name of a unit.
    let mut engine = stale_engine();
    let mut new = unit_entry("u1", 10.0, 1.0, 2.0);
    new.name = "renamed".into();
    applied(&mut engine, replace("u1", ColumnElement::Unit(new)));
    assert_ranges(&engine, COMPUTED);
    // A marker.
    let mut engine = stale_engine();
    applied(&mut engine, replace("m1", marker("m1")));
    assert_ranges(&engine, COMPUTED);
}

#[test]
fn column_replace_keeps_a_direct_change_with_a_thickness_change() {
    let mut engine = stale_engine();
    let new = ColumnElement::Unit(unit_entry("u1", 15.0, -1.0, 2.0));
    applied(&mut engine, replace("u1", new));
    assert_ranges(
        &engine,
        [(-1.0, 15.0), (15.0, 35.0), (0.0, 5.0), (5.0, 12.0)],
    );
}

#[test]
fn column_replace_of_only_the_values_keeps_the_other_values() {
    let mut engine = stale_engine();
    let new = ColumnElement::Unit(unit_entry("u2", 20.0, 11.0, 4.0));
    applied(&mut engine, replace("u2", new));
    assert_ranges(&engine, [STALE[0], (11.0, 4.0), STALE[2], STALE[3]]);
}

#[test]
fn column_map_group_sets_and_removes_the_foliation_of_a_group() {
    let mut engine = column_engine();
    applied(&mut engine, map_group("u1", Some("a")));
    assert_mapping(&engine, &[("Group_0", "young"), ("Group_1", "a")]);
    applied(&mut engine, map_group("u4", None));
    assert_mapping(&engine, &[("Group_1", "a")]);
}

#[test]
fn column_map_group_of_an_unknown_unit_or_name_is_rejected() {
    let mut engine = column_engine();
    rejected_edit(&mut engine, map_group("nothing", Some("a")));
    rejected_edit(&mut engine, map_group("u1", Some("nothing")));
}

/// The `(id, uuid)` of the element at `index`. A marker has no id.
fn id_and_uuid(engine: &Engine, index: usize) -> (Option<i64>, Option<&str>) {
    match &engine.recipe().model.stratigraphic_column.elements[index] {
        ColumnElement::Unit(u) => (u.id, u.uuid.as_deref()),
        ColumnElement::Unconformity(m) => (None, m.uuid.as_deref()),
    }
}

fn unit_with(uuid: Option<&str>, id: Option<i64>) -> ColumnElement {
    let mut entry = unit_entry("new", 1.0, 0.0, 1.0);
    (entry.uuid, entry.id) = (uuid.map(String::from), id);
    ColumnElement::Unit(entry)
}

fn marker_with_no_uuid() -> ColumnElement {
    ColumnElement::Unconformity(ColumnUnconformityEntry {
        name: "new".into(),
        unconformity_type: ColumnUnconformityType::Erode,
        uuid: None,
    })
}

/// Bottom to top: `u1 u2 |`, with the unit ids 7 and 3.
fn id_engine() -> Engine {
    column_engine_of(
        &[
            unit_with(Some("u1"), Some(7)),
            unit_with(Some("u2"), Some(3)),
            marker("m1"),
        ],
        json!({}),
    )
}

#[test]
fn column_insert_of_a_unit_with_no_id_uses_the_largest_id_plus_one() {
    let mut engine = id_engine();
    applied(&mut engine, insert(0, unit_with(Some("u0"), None)));
    assert_eq!(id_and_uuid(&engine, 0), (Some(8), Some("u0")));
    applied(&mut engine, insert(0, unit_with(Some("u9"), Some(2))));
    assert_eq!(id_and_uuid(&engine, 0), (Some(2), Some("u9")));
}

#[test]
fn column_insert_of_the_first_unit_follows_the_python_ids() {
    // `get_new_id` gives 0 for an empty column, and 1 for a column with only markers.
    for (elements, expected) in [(vec![], 0), (vec![marker("m1")], 1)] {
        let mut engine = column_engine_of(&elements, json!({}));
        applied(&mut engine, insert(0, unit_with(Some("u1"), None)));
        assert_eq!(id_and_uuid(&engine, 0).0, Some(expected));
    }
}

#[test]
fn column_insert_with_no_uuid_makes_a_new_uuid() {
    let mut engine = id_engine();
    applied(&mut engine, insert(0, unit_with(None, None)));
    applied(&mut engine, insert(0, marker_with_no_uuid()));
    let first = id_and_uuid(&engine, 0).1.expect("uuid");
    let second = id_and_uuid(&engine, 1).1.expect("uuid");
    assert_ne!(first, second);
    for uuid in [first, second] {
        let lengths: Vec<usize> = uuid.split('-').map(str::len).collect();
        assert_eq!(lengths, [8, 4, 4, 4, 12]);
        assert_eq!(uuid.as_bytes()[14], b'4');
    }
}

#[test]
fn column_replace_with_no_id_and_no_uuid_keeps_the_old_ones() {
    let mut engine = id_engine();
    applied(&mut engine, replace("u2", unit_with(None, None)));
    assert_eq!(id_and_uuid(&engine, 1), (Some(3), Some("u2")));
    applied(&mut engine, replace("u2", unit_with(None, Some(5))));
    assert_eq!(id_and_uuid(&engine, 1), (Some(5), Some("u2")));
    applied(&mut engine, replace("m1", marker_with_no_uuid()));
    assert_eq!(id_and_uuid(&engine, 2).1, Some("m1"));
}

#[test]
fn column_replace_of_a_marker_by_a_unit_with_no_id_makes_a_new_id() {
    let mut engine = id_engine();
    applied(&mut engine, replace("m1", unit_with(None, None)));
    assert_eq!(id_and_uuid(&engine, 2), (Some(8), Some("m1")));
}

// ---------------------------------------------------------------- fault edits

/// A fault with all optional keys, a foliation and a domain fault.
fn fault_edit_engine() -> Engine {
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
