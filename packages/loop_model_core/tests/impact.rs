//! The impact report of `Model::edit`: which features an edit affects, and how (FR-007, FR-008).
#![cfg(feature = "recipe")]

pub mod common;

use common::{FlatJobs, PROBE, Spec, TestFactory, make_engine, recipe_text, recipe_text_raw};
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::recipe::{
    AbutEntry, BoundingBoxEntry, ColumnElement, CutEntry, Feature, Keep, RegionEntry, RegionKind,
    Side, UnconformityType, UnitEntry,
};
use loop_model_core::{
    CellValue, ColumnEdit, DataTarget, Edit, Effect, RawColumn, RawTable, Relationship, RowEdit,
    SettingsBlock,
};
use serde_json::{Value, json};
use std::sync::Arc;

use Effect::{ExtentOnly, NewSolve};

const SCHEMA: &str = "LoopStructural.GeologicalModelRecipe";

/// A foliation entry with the keys of `extra`.
fn foliation(name: &str, extra: Value) -> Value {
    entry("foliation", name, extra)
}

/// A fault entry with the keys of `extra`.
fn fault(name: &str, extra: Value) -> Value {
    let mut out = entry("fault", name, extra);
    out["displacement"] = json!(500.0);
    out
}

/// A fold frame entry with the keys of `extra`.
fn fold_frame(name: &str, extra: Value) -> Value {
    entry("fold_frame", name, extra)
}

fn entry(kind: &str, name: &str, extra: Value) -> Value {
    let mut out = json!({"kind": kind, "name": name});
    let map = out.as_object_mut().expect("object");
    for (k, v) in extra.as_object().expect("extra object") {
        map.insert(k.clone(), v.clone());
    }
    out
}

/// A `cut_by` list with one cut at the value 0.
fn cut_by(source: &str) -> Value {
    json!({"cut_by": [{"feature": source, "keep": "below", "value": 0.0}]})
}

fn cut_entry(source: &str, value: f64) -> CutEntry {
    CutEntry {
        feature: source.to_string(),
        keep: Keep::Below,
        value,
    }
}

/// The model section of a recipe. The inline model table has two rows for each feature
/// of `features` that has no own data source. Row `2 * i` and `2 * i + 1` belong to
/// the feature at position `i` among them.
fn model_section(features: &[Value]) -> Value {
    let rows: Vec<Value> = features
        .iter()
        .filter(|f| f.get("data_source").is_none())
        .flat_map(|f| {
            let name = f["name"].clone();
            [
                json!([100.0, 100.0, 100.0, 0.0, 0.0, name]),
                json!([500.0, 500.0, 500.0, 1.0, 1.0, name]),
            ]
        })
        .collect();
    let entries: Vec<String> = features.iter().map(Value::to_string).collect();
    let mut recipe: Value = serde_json::from_str(&recipe_text_raw(&entries)).expect("recipe");
    let mut model = recipe["model"].take();
    if !rows.is_empty() {
        model["data_source"] = json!({"kind": "inline", "dataframe": {
            "columns": ["X", "Y", "Z", "val", "coord", "feature_name"],
            "data": rows,
        }});
    }
    model
}

fn text(model: Value) -> String {
    json!({"schema": SCHEMA, "version": 2, "model": model}).to_string()
}

fn engine(features: &[Value]) -> Model {
    make_engine(&text(model_section(features)), 1)
}

/// An edit of one value of the model table, in a row that `feature` owns.
fn data_edit(features: &[Value], feature: &str) -> Edit {
    let i = features
        .iter()
        .filter(|f| f.get("data_source").is_none())
        .position(|f| f["name"] == feature)
        .expect("feature with model rows");
    set_cell(DataTarget::Model, 2 * i, "val", CellValue::Float(7.0))
}

fn set_cell(target: DataTarget, row: usize, column: &str, value: CellValue) -> Edit {
    Edit::Data {
        target,
        rows: RowEdit::Set {
            row,
            column: column.to_string(),
            value,
        },
    }
}

/// A table of one row with the columns of a feature source.
fn one_row() -> RawTable {
    let names = ["X", "Y", "Z", "val", "coord"];
    RawTable {
        names: names.iter().map(|n| n.to_string()).collect(),
        columns: names.map(|_| RawColumn::Number(vec![200.0])).to_vec(),
    }
}

/// Apply `edit` and check that the report names exactly `expected`, in the build order
/// of the model after the edit.
fn check(engine: &mut Model, edit: Edit, expected: &[(&str, Effect)]) {
    let label = format!("{edit:?}");
    let impact = engine.edit(edit).expect("edit");
    let order = engine.definition().build_order().expect("build order");
    let mut want: Vec<(String, Effect)> = expected
        .iter()
        .map(|(n, e)| (n.to_string(), e.clone()))
        .collect();
    want.sort_by_key(|(n, _)| {
        order
            .iter()
            .position(|o| o == n)
            .unwrap_or_else(|| panic!("{n} is not in the build order"))
    });
    assert_eq!(impact.features, want, "{label}");
}

/// Check the report of a data edit of `changed` on a new engine.
fn check_data(features: &[Value], changed: &str, expected: &[(&str, Effect)]) {
    check(
        &mut engine(features),
        data_edit(features, changed),
        expected,
    );
}

// One test for each variant of `Relationship` (SC-003).

#[test]
fn impact_fault_acts_gives_the_target_a_new_solve() {
    let features = [
        foliation("layer", json!({"faults": ["f"]})),
        fault("f", json!({})),
        foliation("other", json!({})),
    ];
    check_data(&features, "f", &[("f", NewSolve), ("layer", NewSolve)]);
    check_data(&features, "layer", &[("layer", NewSolve)]);

    let link = Relationship::FaultActs {
        target: "layer".into(),
        fault: "f".into(),
    };
    let mut e = engine(&features);
    check(
        &mut e,
        Edit::RemoveRelationship(link.clone()),
        &[("layer", NewSolve)],
    );
    check(&mut e, Edit::AddRelationship(link), &[("layer", NewSolve)]);
}

#[test]
fn impact_abut_gives_the_target_a_new_solve() {
    let features = [
        fault("f", json!({"abuts": [{"fault": "h", "side": 1}]})),
        fault("h", json!({})),
        foliation("other", json!({})),
    ];
    check_data(&features, "h", &[("h", NewSolve), ("f", NewSolve)]);
    check_data(&features, "f", &[("f", NewSolve)]);

    let link = Relationship::Abut {
        target: "f".into(),
        entry: AbutEntry {
            fault: "h".into(),
            side: Side::Positive,
        },
    };
    let mut e = engine(&features);
    check(
        &mut e,
        Edit::RemoveRelationship(link.clone()),
        &[("f", NewSolve)],
    );
    check(&mut e, Edit::AddRelationship(link), &[("f", NewSolve)]);
}

#[test]
fn impact_splay_gives_the_target_a_new_solve() {
    let features = [
        fault("s", json!({"splays": ["h"]})),
        fault("h", json!({})),
        foliation("other", json!({})),
    ];
    check_data(&features, "h", &[("h", NewSolve), ("s", NewSolve)]);
    check_data(&features, "s", &[("s", NewSolve)]);

    let link = Relationship::Splay {
        target: "s".into(),
        host: "h".into(),
    };
    let mut e = engine(&features);
    check(
        &mut e,
        Edit::RemoveRelationship(link.clone()),
        &[("s", NewSolve)],
    );
    check(&mut e, Edit::AddRelationship(link), &[("s", NewSolve)]);
}

#[test]
fn impact_folds_gives_the_target_a_new_solve() {
    let features = [
        foliation("layer", json!({"fold": {"fold_frame": "frame"}})),
        fold_frame("frame", json!({})),
        foliation("other", json!({})),
    ];
    check_data(
        &features,
        "frame",
        &[("frame", NewSolve), ("layer", NewSolve)],
    );
    check_data(&features, "layer", &[("layer", NewSolve)]);

    let link = Relationship::Folds {
        target: "layer".into(),
        frame: "frame".into(),
    };
    let mut e = engine(&features);
    check(
        &mut e,
        Edit::RemoveRelationship(link.clone()),
        &[("layer", NewSolve)],
    );
    check(&mut e, Edit::AddRelationship(link), &[("layer", NewSolve)]);
}

#[test]
fn impact_cut_changes_only_the_extent_of_the_target() {
    let features = [
        foliation("base", json!({})),
        foliation("upper", cut_by("base")),
        foliation("other", json!({})),
    ];
    check_data(
        &features,
        "base",
        &[("base", NewSolve), ("upper", ExtentOnly)],
    );
    check_data(&features, "upper", &[("upper", NewSolve)]);

    let link = Relationship::Cut {
        target: "upper".into(),
        entry: cut_entry("base", 0.0),
    };
    let mut e = engine(&features);
    check(
        &mut e,
        Edit::RemoveRelationship(link.clone()),
        &[("upper", ExtentOnly)],
    );
    check(
        &mut e,
        Edit::AddRelationship(link),
        &[("upper", ExtentOnly)],
    );
}

#[test]
fn impact_region_changes_only_the_extent_of_the_target() {
    let features = [
        foliation("base", json!({})),
        foliation(
            "upper",
            json!({"regions": [{"feature": "base", "kind": "positive"}]}),
        ),
        foliation("other", json!({})),
    ];
    check_data(
        &features,
        "base",
        &[("base", NewSolve), ("upper", ExtentOnly)],
    );
    check_data(&features, "upper", &[("upper", NewSolve)]);

    let link = Relationship::Region {
        target: "upper".into(),
        entry: RegionEntry {
            feature: Some("base".into()),
            kind: RegionKind::Positive,
            point: None,
            vector: None,
        },
    };
    let mut e = engine(&features);
    check(
        &mut e,
        Edit::RemoveRelationship(link.clone()),
        &[("upper", ExtentOnly)],
    );
    check(
        &mut e,
        Edit::AddRelationship(link),
        &[("upper", ExtentOnly)],
    );
}

#[test]
fn impact_unconformity_changes_only_the_extent_of_the_base_and_the_matching_targets() {
    // `upper` cuts at the value of the unconformity. `side` cuts at a different value.
    let features = [
        foliation("base", json!({})),
        foliation("upper", cut_by("base")),
        foliation(
            "side",
            json!({"cut_by": [{"feature": "base", "keep": "below", "value": 5.0}]}),
        ),
        foliation("other", json!({})),
    ];
    let mut model = model_section(&features);
    model["unconformities"] = json!([{"feature": "base", "type": "erosional", "value": 0.0}]);
    let mut e = make_engine(&text(model), 1);
    let expected = [("base", ExtentOnly), ("upper", ExtentOnly)];

    check(
        &mut e,
        Edit::SetUnconformity {
            feature: "base".into(),
            value: 0.0,
            new_value: 2.0,
            kind: UnconformityType::Erosional,
        },
        &expected,
    );
    let link = Relationship::UnconformityBase {
        feature: "base".into(),
        value: 2.0,
        kind: UnconformityType::Erosional,
    };
    check(&mut e, Edit::RemoveRelationship(link.clone()), &expected);
    check(&mut e, Edit::AddRelationship(link), &expected);
}

// Direct effects of the other edits.

#[test]
fn impact_setting_names_the_owner_and_its_users() {
    let features = [
        foliation("layer", json!({"faults": ["f"]})),
        fault("f", json!({})),
        foliation("other", json!({})),
    ];
    let setting = |feature: &str| Edit::Setting {
        feature: feature.into(),
        block: SettingsBlock::Main,
        key: "nelements".into(),
        value: Some(json!(500.0)),
    };
    check(
        &mut engine(&features),
        setting("other"),
        &[("other", NewSolve)],
    );
    check(
        &mut engine(&features),
        setting("f"),
        &[("f", NewSolve), ("layer", NewSolve)],
    );
}

#[test]
fn impact_added_feature_needs_a_new_solve() {
    let features = [foliation("a", json!({}))];
    let added: Feature =
        serde_json::from_value(foliation("new", json!({}))).expect("feature entry");
    check(
        &mut engine(&features),
        Edit::AddFeature {
            entry: Box::new(added),
            data: Some(one_row()),
        },
        &[("new", NewSolve)],
    );
}

#[test]
fn impact_bounding_box_gives_all_features_a_new_solve() {
    let features = [
        foliation("base", json!({})),
        foliation("upper", cut_by("base")),
        foliation("other", json!({})),
    ];
    let bbox = BoundingBoxEntry {
        local_origin: None,
        local_rotation: None,
        maximum: [2000.0, 1000.0, 1000.0],
        nsteps: [5, 5, 5],
        origin: [0.0, 0.0, 0.0],
    };
    check(
        &mut engine(&features),
        Edit::BoundingBox(bbox),
        &[("base", NewSolve), ("upper", NewSolve), ("other", NewSolve)],
    );
}

#[test]
fn impact_removed_feature_names_nothing() {
    let features: [Spec; 2] = [
        ("foliation", "base", &[]),
        ("foliation", "upper", &["base"]),
    ];
    check(
        &mut make_engine(&recipe_text(&features), 1),
        Edit::RemoveFeature {
            name: "upper".into(),
        },
        &[],
    );
}

// Propagation.

#[test]
fn impact_new_solve_follows_a_chain_of_faults() {
    let features = [
        foliation("layer", json!({"faults": ["second"]})),
        fault("second", json!({"faults": ["first"]})),
        fault("first", json!({})),
    ];
    check_data(
        &features,
        "first",
        &[
            ("first", NewSolve),
            ("second", NewSolve),
            ("layer", NewSolve),
        ],
    );
}

#[test]
fn impact_extent_change_of_a_foliation_does_not_go_further() {
    let features = [
        foliation("a", json!({})),
        foliation("b", cut_by("a")),
        foliation("c", cut_by("b")),
    ];
    check_data(&features, "a", &[("a", NewSolve), ("b", ExtentOnly)]);
}

#[test]
fn impact_extent_change_of_a_fault_gives_its_users_a_new_solve() {
    let features = [
        foliation("layer", json!({"faults": ["f"]})),
        fault("f", cut_by("top")),
        foliation("top", json!({})),
    ];
    check_data(
        &features,
        "top",
        &[("top", NewSolve), ("f", ExtentOnly), ("layer", NewSolve)],
    );
    // A cut that is added to or removed from the fault has the same effect.
    let link = Relationship::Cut {
        target: "f".into(),
        entry: cut_entry("top", 0.0),
    };
    let mut e = engine(&features);
    let expected = [("f", ExtentOnly), ("layer", NewSolve)];
    check(&mut e, Edit::RemoveRelationship(link.clone()), &expected);
    check(&mut e, Edit::AddRelationship(link), &expected);
}

#[test]
fn impact_extent_change_of_a_fold_frame_gives_its_users_a_new_solve() {
    let features = [
        foliation("layer", json!({"fold": {"fold_frame": "frame"}})),
        fold_frame("frame", cut_by("top")),
        foliation("top", json!({})),
    ];
    check_data(
        &features,
        "top",
        &[
            ("top", NewSolve),
            ("frame", ExtentOnly),
            ("layer", NewSolve),
        ],
    );
}

#[test]
fn impact_extent_change_of_a_splay_host_gives_its_users_a_new_solve() {
    let features = [
        fault("s", json!({"splays": ["h"]})),
        fault("h", cut_by("top")),
        foliation("top", json!({})),
    ];
    check_data(
        &features,
        "top",
        &[("top", NewSolve), ("h", ExtentOnly), ("s", NewSolve)],
    );
}

#[test]
fn impact_new_solve_replaces_extent_only() {
    // `layer` is cut by `f` and `f` also acts on it.
    let mut layer = cut_by("f");
    layer["faults"] = json!(["f"]);
    let features = [foliation("layer", layer), fault("f", json!({}))];
    check_data(&features, "f", &[("f", NewSolve), ("layer", NewSolve)]);
}

// The scenarios of user story 3.

#[test]
fn impact_scenario_1_independent_foliations() {
    let features = [foliation("a", json!({})), foliation("b", json!({}))];
    check_data(&features, "a", &[("a", NewSolve)]);
}

#[test]
fn impact_scenario_2_fault_acts_on_a_foliation() {
    let features = [
        foliation("layer", json!({"faults": ["f"]})),
        fault("f", json!({})),
    ];
    let impact = engine(&features)
        .edit(data_edit(&features, "f"))
        .expect("edit");
    assert_eq!(
        impact.features,
        vec![("f".to_string(), NewSolve), ("layer".to_string(), NewSolve)]
    );
}

#[test]
fn impact_scenario_3_unit_thresholds_ids_and_colours_name_nothing() {
    let unit = json!({
        "name": "u", "uuid": "unit-1", "id": 1, "colour": "red",
        "thickness": 100.0, "min_value": 0.0, "max_value": 100.0,
    });
    let features = [foliation("a", json!({}))];
    let mut model = model_section(&features);
    model["stratigraphic_column"] = json!({"elements": [unit], "group_mapping": {"Group_0": "a"}});
    let mut e = make_engine(&text(model), 1);

    let base: UnitEntry = serde_json::from_value(unit).expect("unit");
    let mut thresholds = base.clone();
    thresholds.min_value = Some(10.0);
    thresholds.max_value = Some(90.0);
    let mut id = base.clone();
    id.id = Some(9);
    let mut colour = base.clone();
    colour.colour = serde_json::from_value(json!("blue")).expect("colour");
    for changed in [thresholds, id, colour] {
        check(
            &mut e,
            Edit::Column(ColumnEdit::Replace {
                uuid: "unit-1".into(),
                element: ColumnElement::Unit(changed),
            }),
            &[],
        );
    }
}

#[test]
fn impact_scenario_4_foliation_that_cuts_a_second_one() {
    let features = [
        foliation("second", cut_by("first")),
        foliation("first", json!({})),
    ];
    check_data(
        &features,
        "first",
        &[("first", NewSolve), ("second", ExtentOnly)],
    );
}

// Data owners.

#[test]
fn impact_model_table_edit_names_only_the_owners_of_changed_rows() {
    let features = [
        foliation("a", json!({})),
        foliation("b", json!({})),
        foliation("c", json!({})),
    ];
    // Rows 0 and 1 belong to `a`, 2 and 3 to `b`, 4 and 5 to `c`.
    check(
        &mut engine(&features),
        set_cell(DataTarget::Model, 3, "X", CellValue::Float(250.0)),
        &[("b", NewSolve)],
    );
    check(
        &mut engine(&features),
        Edit::Data {
            target: DataTarget::Model,
            rows: RowEdit::Remove(vec![4]),
        },
        &[("c", NewSolve)],
    );
    // A row that moves from `a` to `c` changes both.
    check(
        &mut engine(&features),
        set_cell(
            DataTarget::Model,
            0,
            "feature_name",
            CellValue::Text("c".into()),
        ),
        &[("a", NewSolve), ("c", NewSolve)],
    );
}

#[test]
fn impact_two_features_that_share_one_file_are_both_named() {
    let folder = std::env::temp_dir().join(format!("loop_impact_shared_{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("folder");
    std::fs::write(
        folder.join("shared.csv"),
        "X,Y,Z,val\n100,100,100,0\n500,500,500,1\n",
    )
    .expect("csv");
    let source = json!({"data_source": {"kind": "reference", "path": "shared.csv"}});
    let features = [
        foliation("a", source.clone()),
        foliation("b", source),
        foliation("other", json!({})),
    ];
    let opts = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    let e = Model::from_recipe_str(
        &text(model_section(&features)),
        true,
        Some(&folder),
        Arc::new(TestFactory),
        opts,
    );
    // The load reads all data, so the folder is not necessary after it.
    std::fs::remove_dir_all(&folder).expect("remove folder");
    let mut e = e.expect("engine");
    let a = DataTarget::Feature("a".into());
    check(
        &mut e,
        set_cell(a.clone(), 0, "val", CellValue::Float(3.0)),
        &[("a", NewSolve), ("b", NewSolve)],
    );
    // An edit of the shared table changes the table of both features (plan D2).
    let b = DataTarget::Feature("b".into());
    let b = e.definition().raw_data(&b).expect("the table of b");
    assert_eq!(e.definition().raw_data(&a), Some(b));
    let val = b.names.iter().position(|n| n == "val").expect("val");
    assert_eq!(b.columns[val], RawColumn::Number(vec![3.0, 1.0]));
}

#[test]
fn impact_report_runs_no_build() {
    let features = [
        foliation("base", json!({})),
        foliation("upper", cut_by("base")),
    ];
    let mut e = engine(&features);
    let jobs = FlatJobs::new(&["base", "upper"], 0.0);
    e.set_job_source(jobs.clone());
    e.update().expect("update");
    let values = e.evaluate_feature("base", &PROBE).expect("base");
    let before = e.snapshot().features.clone();
    let calls = jobs.calls();

    check(
        &mut e,
        data_edit(&features, "base"),
        &[("base", NewSolve), ("upper", ExtentOnly)],
    );
    assert_eq!(jobs.calls(), calls, "the edit asks for no job");
    assert_eq!(e.evaluate_feature("base", &PROBE).expect("base"), values);
    for (a, b) in before.iter().zip(&e.snapshot().features) {
        let (Some(a), Some(b)) = (a, b) else {
            panic!("a feature is missing");
        };
        assert!(Arc::ptr_eq(a, b), "the snapshot did not change");
    }
}
