//! The edits from JSON and the JSON of the update report and of the impact (spec 028, plan D4, D5).
#![cfg(feature = "recipe")]

use std::path::Path;
use std::sync::Arc;

use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::edit_json::edit_from_json;
use loop_model_core::history::{FaultEvent, HistoryEvent, UnitEvent};
use loop_model_core::recipe::{
    self, AbutEntry, BoundingBoxEntry, CutEntry, Feature, GeometryUpdate, Keep, RegionEntry,
    RegionKind, Side, UnconformityType,
};
use loop_model_core::report_json::{impact, update_report};
use loop_model_core::{
    CellValue, DataTarget, Edit, Effect, HistoryEdit, Impact, RawColumn, RawTable, Relationship,
    RowEdit, SettingsBlock,
};
use serde_json::{Value, json};

#[path = "common/v3.rs"]
mod v3;

/// The edit from JSON with no rows.
fn make(kind: &str, args: Value) -> Result<Edit, String> {
    edit_from_json(kind, &args, None).map_err(|e| e.to_string())
}

/// The edit from JSON. The call must succeed.
fn made(kind: &str, args: Value) -> Edit {
    make(kind, args).unwrap_or_else(|e| panic!("{kind}: {e}"))
}

/// A table with one column of numbers.
fn table() -> RawTable {
    RawTable {
        names: vec!["x".to_string()],
        columns: vec![RawColumn::Number(vec![1.0, 2.0])],
    }
}

/// A feature entry from its recipe form.
fn feature(value: Value) -> Feature {
    serde_json::from_value(value).expect("a feature")
}

/// The error text must name the kind and the key.
fn names(result: Result<Edit, String>, kind: &str, key: &str) {
    let text = result.expect_err("the call must fail");
    assert!(text.contains(kind), "no kind {kind} in: {text}");
    assert!(text.contains(key), "no key {key} in: {text}");
}

fn unit(name: &str) -> HistoryEvent {
    HistoryEvent::Unit(UnitEvent {
        name: name.to_string(),
        id: None,
        colour: None,
        thickness: None,
        data_source: None,
        group: None,
    })
}

// ---------------------------------------------------------------- the 12 kinds

#[test]
fn data_add_to_the_model_table() {
    let edit = edit_from_json("data", &json!({"add": true}), Some(table())).expect("data");
    assert_eq!(
        edit,
        Edit::Data {
            target: DataTarget::Model,
            rows: RowEdit::Add(table())
        }
    );
}

#[test]
fn data_add_to_a_feature_and_a_unit() {
    let edit = edit_from_json("data", &json!({"feature": "f", "add": true}), Some(table()));
    assert_eq!(
        edit.expect("data"),
        Edit::Data {
            target: DataTarget::Feature("f".to_string()),
            rows: RowEdit::Add(table())
        }
    );
    let edit = edit_from_json("data", &json!({"unit": "u", "add": true}), Some(table()));
    assert_eq!(
        edit.expect("data"),
        Edit::Data {
            target: DataTarget::Unit("u".to_string()),
            rows: RowEdit::Add(table())
        }
    );
}

#[test]
fn data_remove_and_set() {
    assert_eq!(
        made("data", json!({"feature": "f", "remove": [0, 2]})),
        Edit::Data {
            target: DataTarget::Feature("f".to_string()),
            rows: RowEdit::Remove(vec![0, 2])
        }
    );
    assert_eq!(
        made(
            "data",
            json!({"set": {"row": 1, "column": "x", "value": 2.5}})
        ),
        Edit::Data {
            target: DataTarget::Model,
            rows: RowEdit::Set {
                row: 1,
                column: "x".to_string(),
                value: CellValue::Float(2.5)
            }
        }
    );
}

#[test]
fn setting_with_a_block_and_a_removal() {
    assert_eq!(
        made("setting", json!({"feature": "f", "key": "k", "value": 3})),
        Edit::Setting {
            feature: "f".to_string(),
            block: SettingsBlock::Main,
            key: "k".to_string(),
            value: Some(json!(3))
        }
    );
    assert_eq!(
        made(
            "setting",
            json!({"feature": "f", "key": "k", "value": null, "block": "fold"})
        ),
        Edit::Setting {
            feature: "f".to_string(),
            block: SettingsBlock::Fold,
            key: "k".to_string(),
            value: None
        }
    );
    let edit = made(
        "setting",
        json!({"feature": "f", "key": "k", "value": 1, "block": "frame"}),
    );
    assert!(matches!(
        edit,
        Edit::Setting {
            block: SettingsBlock::Frame,
            ..
        }
    ));
}

#[test]
fn bounding_box() {
    let edit = made(
        "bounding_box",
        json!({"origin": [0, 0, 0], "maximum": [10, 20, 30], "nsteps": [4, 5, 6]}),
    );
    assert_eq!(
        edit,
        Edit::BoundingBox(BoundingBoxEntry {
            local_origin: None,
            local_rotation: None,
            maximum: [10.0, 20.0, 30.0],
            nsteps: [4, 5, 6],
            origin: [0.0; 3],
        })
    );
    let edit = made(
        "bounding_box",
        json!({"origin": [0, 0, 0], "maximum": [1, 1, 1], "nsteps": [2, 2, 2],
               "local_origin": [1, 2, 3], "local_rotation": [[1, 0, 0], [0, 1, 0], [0, 0, 1]]}),
    );
    let Edit::BoundingBox(entry) = edit else {
        panic!("not a bounding box");
    };
    assert_eq!(entry.local_origin, Some([1.0, 2.0, 3.0]));
    assert_eq!(
        entry.local_rotation,
        Some([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]])
    );
}

#[test]
fn add_feature_with_and_without_data() {
    let entry = json!({"kind": "foliation", "name": "f"});
    let edit = edit_from_json("add_feature", &json!({"entry": entry}), None);
    assert_eq!(
        edit.expect("add_feature"),
        Edit::AddFeature {
            entry: Box::new(feature(entry.clone())),
            data: None
        }
    );
    let edit = edit_from_json("add_feature", &json!({"entry": entry}), Some(table()));
    assert_eq!(
        edit.expect("add_feature"),
        Edit::AddFeature {
            entry: Box::new(feature(entry)),
            data: Some(table())
        }
    );
}

#[test]
fn remove_feature() {
    assert_eq!(
        made("remove_feature", json!({"name": "f"})),
        Edit::RemoveFeature {
            name: "f".to_string()
        }
    );
}

/// Each relationship in its JSON form and in Rust.
fn relationships() -> Vec<(Value, Relationship)> {
    vec![
        (
            json!({"kind": "fault_acts", "target": "t", "fault": "f"}),
            Relationship::FaultActs {
                target: "t".into(),
                fault: "f".into(),
            },
        ),
        (
            json!({"kind": "abut", "target": "t", "entry": {"fault": "f", "side": "positive"}}),
            Relationship::Abut {
                target: "t".into(),
                entry: AbutEntry {
                    fault: "f".into(),
                    side: Side::Positive,
                },
            },
        ),
        (
            json!({"kind": "splay", "target": "t", "host": "h"}),
            Relationship::Splay {
                target: "t".into(),
                host: "h".into(),
            },
        ),
        (
            json!({"kind": "folds", "target": "t", "frame": "fr"}),
            Relationship::Folds {
                target: "t".into(),
                frame: "fr".into(),
            },
        ),
        (
            json!({"kind": "cut", "target": "t",
                   "entry": {"feature": "c", "keep": "below", "value": 1.5}}),
            Relationship::Cut {
                target: "t".into(),
                entry: CutEntry {
                    feature: "c".into(),
                    keep: Keep::Below,
                    value: 1.5,
                },
            },
        ),
        (
            json!({"kind": "region", "target": "t",
                   "entry": {"feature": "g", "kind": "positive"}}),
            Relationship::Region {
                target: "t".into(),
                entry: RegionEntry {
                    feature: Some("g".into()),
                    kind: RegionKind::Positive,
                    point: None,
                    vector: None,
                },
            },
        ),
        (
            json!({"kind": "unconformity_base", "feature": "u", "value": 2.0, "type": "onlap"}),
            Relationship::UnconformityBase {
                feature: "u".into(),
                value: 2.0,
                kind: UnconformityType::Onlap,
            },
        ),
    ]
}

#[test]
fn add_relationship_of_each_kind() {
    for (json, relationship) in relationships() {
        let edit = made("add_relationship", json!({"relationship": json}));
        assert_eq!(edit, Edit::AddRelationship(relationship), "{json}");
    }
}

#[test]
fn remove_relationship_of_each_kind() {
    for (json, relationship) in relationships() {
        let edit = made("remove_relationship", json!({"relationship": json}));
        assert_eq!(edit, Edit::RemoveRelationship(relationship), "{json}");
    }
}

#[test]
fn fault_displacement() {
    assert_eq!(
        made("fault_displacement", json!({"fault": "f", "value": 12.5})),
        Edit::FaultDisplacement {
            fault: "f".into(),
            value: 12.5
        }
    );
}

#[test]
fn fault_profile_set_and_removed() {
    let edit = made(
        "fault_profile",
        json!({"fault": "f", "profile": {"type": "BaseFault"}}),
    );
    assert_eq!(
        edit,
        Edit::FaultProfile {
            fault: "f".into(),
            profile: Some(recipe::Profile::BaseFault(recipe::BaseFaultProfile {}))
        }
    );
    assert_eq!(
        made("fault_profile", json!({"fault": "f", "profile": null})),
        Edit::FaultProfile {
            fault: "f".into(),
            profile: None
        }
    );
}

#[test]
fn fault_steps_set_and_removed() {
    assert_eq!(
        made("fault_steps", json!({"fault": "f", "steps": 7})),
        Edit::FaultSteps {
            fault: "f".into(),
            steps: Some(7)
        }
    );
    assert_eq!(
        made("fault_steps", json!({"fault": "f", "steps": null})),
        Edit::FaultSteps {
            fault: "f".into(),
            steps: None
        }
    );
}

#[test]
fn geometry_updates_set_and_removed() {
    let edit = made(
        "geometry_updates",
        json!({"fault": "f", "updates": [{"fault_major_axis": 5.0, "fault_centre": [1, 2, 3]}]}),
    );
    let update = GeometryUpdate {
        fault_centre: Some([1.0, 2.0, 3.0]),
        fault_intermediate_axis: None,
        fault_major_axis: Some(5.0),
        fault_minor_axis: None,
        fault_normal_vector: None,
        fault_slip_vector: None,
        fault_strike_vector: None,
    };
    assert_eq!(
        edit,
        Edit::GeometryUpdates {
            fault: "f".into(),
            updates: Some(vec![update])
        }
    );
    assert_eq!(
        made("geometry_updates", json!({"fault": "f", "updates": null})),
        Edit::GeometryUpdates {
            fault: "f".into(),
            updates: None
        }
    );
}

// ---------------------------------------------------------------- the 5 history ops

#[test]
fn history_insert() {
    let edit = made(
        "history",
        json!({"op": "insert", "index": 1, "event": {"kind": "unit", "name": "u"}}),
    );
    assert_eq!(
        edit,
        Edit::History(HistoryEdit::Insert {
            index: 1,
            event: unit("u"),
            feature: None,
            data: None
        })
    );
}

#[test]
fn history_insert_with_a_feature_and_rows() {
    let fault = json!({"kind": "fault", "name": "f", "displacement": 3.0});
    let args = json!({"op": "insert", "index": 0,
                      "event": {"kind": "fault", "feature": "f"}, "feature": fault});
    let edit = edit_from_json("history", &args, Some(table())).expect("history");
    assert_eq!(
        edit,
        Edit::History(HistoryEdit::Insert {
            index: 0,
            event: HistoryEvent::Fault(FaultEvent {
                feature: "f".into(),
                acts_on: None
            }),
            feature: Some(Box::new(feature(fault))),
            data: Some(table())
        })
    );
}

#[test]
fn history_remove_move_replace_rename() {
    assert_eq!(
        made("history", json!({"op": "remove", "name": "u"})),
        Edit::History(HistoryEdit::Remove { name: "u".into() })
    );
    assert_eq!(
        made("history", json!({"op": "move", "name": "u", "index": 2})),
        Edit::History(HistoryEdit::Move {
            name: "u".into(),
            index: 2
        })
    );
    assert_eq!(
        made(
            "history",
            json!({"op": "replace", "name": "u", "event": {"kind": "unit", "name": "u"}})
        ),
        Edit::History(HistoryEdit::Replace {
            name: "u".into(),
            event: unit("u")
        })
    );
    assert_eq!(
        made(
            "history",
            json!({"op": "rename_unit", "name": "u", "new_name": "v"})
        ),
        Edit::History(HistoryEdit::RenameUnit {
            name: "u".into(),
            new_name: "v".into()
        })
    );
}

// ---------------------------------------------------------------- errors

#[test]
fn unknown_kind_names_the_kind() {
    let text = make("no_such_kind", json!({})).expect_err("must fail");
    assert!(text.contains("no_such_kind"), "{text}");
}

#[test]
fn unknown_key_names_the_kind_and_the_key() {
    names(
        make("remove_feature", json!({"name": "f", "extra": 1})),
        "remove_feature",
        "extra",
    );
    names(
        make(
            "history",
            json!({"op": "remove", "name": "u", "bogus": true}),
        ),
        "history",
        "bogus",
    );
}

#[test]
fn missing_key_names_the_kind_and_the_key() {
    names(
        make("fault_displacement", json!({"fault": "f"})),
        "fault_displacement",
        "value",
    );
    names(
        make("setting", json!({"feature": "f", "value": 1})),
        "setting",
        "key",
    );
    names(
        make("history", json!({"op": "move", "name": "u"})),
        "history",
        "index",
    );
}

#[test]
fn wrong_type_names_the_kind_and_the_key() {
    names(
        make("fault_displacement", json!({"fault": "f", "value": "big"})),
        "fault_displacement",
        "value",
    );
    names(
        make("fault_steps", json!({"fault": "f", "steps": "many"})),
        "fault_steps",
        "steps",
    );
    names(
        make("remove_feature", json!({"name": 5})),
        "remove_feature",
        "name",
    );
}

// ---------------------------------------------------------------- the reports

/// Load the golden case `an_fault_throw` (version 3) and make the first update.
fn updated() -> (Model, loop_model_core::UpdateReport) {
    let v2 = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/model_golden/cases/an_fault_throw/recipe.yaml");
    let recipe = v3::v3_recipe(&v2);
    let opts = LoadOptions {
        solved_fields: false,
        ..LoadOptions::default()
    };
    let mut model = Model::from_recipe_file(
        &recipe,
        Arc::new(loop_interpolation_core::StandardFactory),
        opts,
    )
    .expect("load");
    let report = model.update().expect("update");
    (model, report)
}

#[test]
fn update_report_has_all_keys() {
    let (_model, report) = updated();
    let json = update_report(&report);
    let object = json.as_object().expect("an object");
    for key in [
        "built",
        "reports",
        "build_seconds",
        "not_built_events",
        "blocked",
        "excluded_rows",
        "warnings",
        "groups",
    ] {
        assert!(object.contains_key(key), "no key {key}");
    }
    assert_eq!(json["built"], json!(report.built));
    assert!(!report.built.is_empty());
    assert_eq!(
        json["reports"].as_array().expect("an array").len(),
        report.reports.len()
    );
    serde_json::to_string(&json).expect("the JSON has a text form");
}

#[test]
fn impact_of_a_displacement_edit_is_in_impact_order() {
    let (mut model, _report) = updated();
    let result = model
        .edit(Edit::FaultDisplacement {
            fault: "fault".into(),
            value: 80.0,
        })
        .expect("edit");
    let json = impact(&result);
    let expected: Vec<Value> = result
        .features
        .iter()
        .map(|(name, effect)| {
            json!([
                name,
                match effect {
                    Effect::NewSolve => "new_solve",
                    Effect::ExtentOnly => "extent_only",
                }
            ])
        })
        .collect();
    assert!(!expected.is_empty());
    assert_eq!(json, json!({"features": expected}));
    let by_hand = Impact {
        features: vec![
            ("a".into(), Effect::NewSolve),
            ("b".into(), Effect::ExtentOnly),
        ],
    };
    assert_eq!(
        impact(&by_hand),
        json!({"features": [["a", "new_solve"], ["b", "extent_only"]]})
    );
}

/// A `data` value in the JSON of `add_feature` or a history `insert` is not read: the table
/// comes from `rows`. The edit is an error that names the key and `rows`, not a silent loss.
#[test]
fn a_data_value_in_add_feature_or_insert_is_an_error_that_says_to_use_rows() {
    let table = json!({"columns": ["X"], "data": [[1.0]]});
    let cases = [
        edit_from_json(
            "add_feature",
            &json!({"entry": {"kind": "foliation", "name": "f"}, "data": table}),
            None,
        ),
        edit_from_json(
            "history",
            &json!({"op": "insert", "index": 0, "event": {"kind": "fault", "feature": "f"}, "data": table}),
            None,
        ),
    ];
    for result in cases {
        let error = result
            .expect_err("a data value must be an error")
            .to_string();
        assert!(
            error.contains("'data'") && error.contains("rows"),
            "the error must name 'data' and rows: {error}"
        );
    }
}
