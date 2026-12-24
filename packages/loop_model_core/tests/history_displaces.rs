//! Tests of the level rule and the cycle rule for the `faults` lists of fault entries, and of
//! the edits that break them (spec 022, SC-008, SC-010, SC-015, FR-009, FR-013).

#![cfg(feature = "recipe")]

pub mod common;

use std::sync::Arc;

use common::recipe_text_raw;
use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::error::ModelError;
use loop_model_core::{CellValue, DataTarget, Edit, Relationship, RowEdit};
use serde_json::json;

/// The throw of each fault of this file, in model units.
const THROW: f64 = 100.0;

fn options() -> LoadOptions {
    LoadOptions {
        solved_fields: false,
        threads: 1,
    }
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// The JSON text of a fault with a plane through (500, 500, 500). `normal` and `slip` are
/// unit vectors at right angles. The data has 9 value rows on the plane and 1 normal row.
fn fault(name: &str, normal: [f64; 3], slip: [f64; 3]) -> String {
    let center = [500.0, 500.0, 500.0];
    let across = cross(normal, slip);
    let mut rows = Vec::new();
    for s in [-300.0, 0.0, 300.0] {
        for u in [-300.0, 0.0, 300.0] {
            let p: [f64; 3] = std::array::from_fn(|k| center[k] + s * slip[k] + u * across[k]);
            rows.push(json!([p[0], p[1], p[2], 0.0, null, null, null, 0.0]));
        }
    }
    rows.push(json!([
        center[0], center[1], center[2], null, normal[0], normal[1], normal[2], 0.0
    ]));
    json!({
        "kind": "fault",
        "name": name,
        "displacement": THROW,
        "steps": 10,
        "profile": {
            "type": "displacement",
            "scale": 1.0,
            "gx": {
                "type": "composite",
                "negative": {"type": "zeros"},
                "positive": {"type": "ones"},
            },
            "gy": {"type": "ones"},
            "gz": {"type": "ones"},
        },
        "settings": {
            "fault_buffer": 0.2,
            "fault_center": center,
            "fault_dip": 90,
            "fault_dip_anisotropy": 0.0,
            "fault_trace_anisotropy": 0.0,
            "fault_normal_vector": normal,
            "fault_slip_vector": slip,
            "force_mesh_geometry": false,
            "intermediate_axis": 2000.0,
            "major_axis": 2000.0,
            "minor_axis": 1000.0,
            "interpolatortype": "FDI",
            "points": false,
            "nelements": 1000,
        },
        "data_source": {
            "kind": "inline",
            "dataframe": {
                "columns": ["X", "Y", "Z", "val", "vx", "vy", "vz", "coord"],
                "data": rows,
            },
        },
    })
    .to_string()
}

/// The fault "fault_a" on the plane x = 500.
fn fault_a() -> String {
    fault("fault_a", [1.0, 0.0, 0.0], [0.0, 0.0, 1.0])
}

/// The fault "fault_b" on the plane y = 500.
fn fault_b() -> String {
    fault("fault_b", [0.0, 1.0, 0.0], [0.0, 0.0, 1.0])
}

/// The fault "fault_c" on the plane z = 500.
fn fault_c() -> String {
    fault("fault_c", [0.0, 0.0, 1.0], [1.0, 0.0, 0.0])
}

/// The text of `entry` with more keys. `keys` is a JSON object.
fn with_keys(entry: String, keys: serde_json::Value) -> String {
    let mut value: serde_json::Value = serde_json::from_str(&entry).expect("entry");
    let map = value.as_object_mut().expect("object");
    for (key, item) in keys.as_object().expect("keys") {
        map.insert(key.clone(), item.clone());
    }
    value.to_string()
}

/// The fault `entry` with the list `faults`: the faults of the list displace it.
fn with_list(entry: String, faults: &[&str]) -> String {
    with_keys(entry, json!({"faults": faults}))
}

/// The rows of the model table: the units "lower" (from 0 to 300) and "upper" of the group
/// "G". The value is `z` and the normal points up.
fn unit_rows() -> Vec<serde_json::Value> {
    let mut rows = Vec::new();
    for x in [100.0, 300.0, 700.0, 900.0] {
        for y in [150.0, 350.0, 650.0, 850.0] {
            for z in [200.0, 500.0, 800.0] {
                let unit = if z < 300.0 { "lower" } else { "upper" };
                rows.push(json!([unit, "value", x, y, z, z, null, null, null]));
                rows.push(json!([unit, "orientation", x, y, z, null, 0, 0, 1]));
            }
        }
    }
    rows
}

/// The recipe text of `features` with the history `events` and the table of the units.
fn with_history(features: &[String], events: serde_json::Value) -> String {
    let mut root: serde_json::Value =
        serde_json::from_str(&recipe_text_raw(features)).expect("recipe text");
    root["model"]["frame_model"] = json!("scalar");
    root["model"]["history"] = events;
    root["model"]["data_source"] = json!({"kind": "inline", "dataframe": {
        "columns": ["unit", "kind", "X", "Y", "Z", "val", "vx", "vy", "vz"],
        "data": unit_rows(),
    }});
    root.to_string()
}

/// The unit events of the tests: the unit "lower" of the group "G", and the unit "upper".
/// The unit "upper" has a group block only after an unconformity: it is then in the group "H".
/// Without an unconformity, it is in the group "G".
fn lower() -> serde_json::Value {
    json!({"kind": "unit", "name": "lower", "id": 1, "thickness": 300.0, "group": {
        "name": "G", "mode": "values", "base_value": 0.0,
        "settings": {"nelements": 1000, "interpolatortype": "FDI"}}})
}

fn upper_in_new_group() -> serde_json::Value {
    json!({"kind": "unit", "name": "upper", "id": 2, "group": {
        "name": "H", "mode": "values", "base_value": 300.0,
        "settings": {"nelements": 1000, "interpolatortype": "FDI"}}})
}

fn upper_in_same_group() -> serde_json::Value {
    json!({"kind": "unit", "name": "upper", "id": 2})
}

/// A fault event that acts on no group: the test checks the relations of the faults only.
fn fault_event(name: &str) -> serde_json::Value {
    json!({"kind": "fault", "feature": name, "acts_on": []})
}

fn unconformity_event() -> serde_json::Value {
    json!({"kind": "unconformity", "name": "e", "type": "erode"})
}

/// The history `[lower, first, unconformity, upper, second]`: the 2 faults are in 2 levels,
/// and `first` is the older. The unconformity ends the level of `first`.
fn two_levels(first: &str, second: &str) -> serde_json::Value {
    json!([
        lower(),
        fault_event(first),
        unconformity_event(),
        upper_in_new_group(),
        fault_event(second),
    ])
}

/// The history `[units, first, second]`: the 2 faults are in 1 level.
fn one_level(first: &str, second: &str) -> serde_json::Value {
    json!([
        lower(),
        upper_in_same_group(),
        fault_event(first),
        fault_event(second),
    ])
}

fn load(text: &str) -> Result<Model, ModelError> {
    Model::from_recipe_str(text, true, None, Arc::new(StandardFactory), options())
}

/// The load must give a `Recipe` error. Return its path and reason.
#[track_caller]
fn load_error(text: &str) -> (String, String) {
    match load(text) {
        Err(ModelError::Recipe { path, reason }) => (path, reason),
        other => panic!("a Recipe error is expected, found {:?}", other.map(|_| ())),
    }
}

// ---- SC-010: the level rule ----

#[test]
fn sc010_older_fault_displacing_a_younger_fault_is_an_error() {
    // `fault_b` has the list ["fault_a"], so `fault_a` displaces `fault_b`. `fault_a` is in
    // level 0 and `fault_b` is in a later level.
    let features = [fault_a(), with_list(fault_b(), &["fault_a"])];
    let text = with_history(&features, two_levels("fault_a", "fault_b"));
    let (_, reason) = load_error(&text);
    assert!(reason.contains("'fault_a'"), "{reason}");
    assert!(reason.contains("'fault_b'"), "{reason}");
    assert!(reason.contains("later level"), "{reason}");
}

#[test]
fn sc010_two_faults_of_one_level_are_accepted() {
    // Each direction of the list.
    let a_has_b = [with_list(fault_a(), &["fault_b"]), fault_b()];
    let b_has_a = [fault_a(), with_list(fault_b(), &["fault_a"])];
    for features in [a_has_b, b_has_a] {
        let text = with_history(&features, one_level("fault_a", "fault_b"));
        if let Err(error) = load(&text) {
            panic!("two faults of one level are accepted: {error:?}");
        }
    }
}

// ---- SC-008: the cycle rule ----

#[test]
fn sc008_cycle_of_three_names_the_three_faults() {
    let features = [
        with_list(fault_a(), &["fault_b"]),
        with_list(fault_b(), &["fault_c"]),
        with_list(fault_c(), &["fault_a"]),
    ];
    let events = json!([
        lower(),
        upper_in_same_group(),
        fault_event("fault_a"),
        fault_event("fault_b"),
        fault_event("fault_c"),
    ]);
    let (_, reason) = load_error(&with_history(&features, events));
    for name in ["fault_a", "fault_b", "fault_c"] {
        assert!(reason.contains(name), "{name} is not in: {reason}");
    }
}

#[test]
fn sc008_a_fault_with_its_own_name_in_its_list_is_an_error() {
    let features = [with_list(fault_a(), &["fault_a"]), fault_b()];
    let text = with_history(&features, one_level("fault_a", "fault_b"));
    load_error(&text);
}

// ---- SC-015: the refused edits ----

/// A built model of 3 faults of one level, with no relation. It has 1 pending data edit.
fn model_with_pending_edit() -> Model {
    let features = [fault_a(), fault_b(), fault_c()];
    let events = json!([
        lower(),
        upper_in_same_group(),
        fault_event("fault_a"),
        fault_event("fault_b"),
        fault_event("fault_c"),
    ]);
    let mut engine = load(&with_history(&features, events)).expect("engine");
    engine.update().expect("first update");
    engine
        .edit(Edit::Data {
            target: DataTarget::Feature("fault_a".to_string()),
            rows: RowEdit::Set {
                row: 0,
                column: "Z".to_string(),
                value: CellValue::Float(210.0),
            },
        })
        .expect("data edit");
    engine
}

/// The text of the saved recipe of `engine`.
fn saved_text(engine: &Model, tag: &str) -> String {
    let dir = std::env::temp_dir().join(format!("history_displaces_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("folder");
    let path = dir.join("model.json");
    engine.save(&path).expect("save of the definition");
    let text = std::fs::read_to_string(&path).expect("saved text");
    let _ = std::fs::remove_dir_all(&dir);
    text
}

/// The edit `edits` must give a `Recipe` error and change neither the stale list nor the
/// saved text.
#[track_caller]
fn assert_refused(engine: &mut Model, edit: Edit, tag: &str) {
    let stale = engine.stale();
    assert!(!stale.is_empty(), "the pending edit makes a feature stale");
    let source = saved_text(engine, tag);

    match engine.edit(edit) {
        Err(ModelError::Recipe { .. }) => {}
        other => panic!("a Recipe error is expected, found {:?}", other.map(|_| ())),
    }
    assert_eq!(engine.stale(), stale, "the stale list changed");
    assert_eq!(saved_text(engine, tag), source, "the source changed");
}

fn fault_acts(target: &str, fault: &str) -> Edit {
    Edit::AddRelationship(Relationship::FaultActs {
        target: target.to_string(),
        fault: fault.to_string(),
    })
}

#[test]
fn sc015_edit_that_breaks_the_level_rule_fails() {
    // 2 levels: `fault_a` is older than `fault_b`. The list of `fault_b` with `fault_a` is
    // refused.
    let features = [fault_a(), fault_b()];
    let text = with_history(&features, two_levels("fault_a", "fault_b"));
    let mut engine = load(&text).expect("engine");
    engine.update().expect("first update");
    engine
        .edit(Edit::Data {
            target: DataTarget::Feature("fault_b".to_string()),
            rows: RowEdit::Set {
                row: 0,
                column: "Z".to_string(),
                value: CellValue::Float(210.0),
            },
        })
        .expect("data edit");
    assert_refused(&mut engine, fault_acts("fault_b", "fault_a"), "level");
}

#[test]
fn sc015_edit_that_makes_a_cycle_fails() {
    // `fault_a` has `fault_b`, and `fault_b` has `fault_c`: the edit gives `fault_c` the
    // fault `fault_a`.
    let mut engine = model_with_pending_edit();
    engine
        .edit(fault_acts("fault_a", "fault_b"))
        .expect("first relation");
    engine
        .edit(fault_acts("fault_b", "fault_c"))
        .expect("second relation");
    assert_refused(&mut engine, fault_acts("fault_c", "fault_a"), "cycle");
}
