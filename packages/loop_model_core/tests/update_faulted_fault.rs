//! Tests of the update that builds a fault with a `faults` list (a faulted fault), with no
//! `JobSource` (spec 022, stage S3).

#![cfg(feature = "recipe")]
// The tasks that follow use the helpers of this file.
#![allow(dead_code)]

pub mod common;

use std::sync::Arc;

use common::recipe_text_raw;
use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::error::ModelError;
use loop_model_core::fault::Side;
use loop_model_core::mesh::field::FieldEval;
use serde_json::json;

/// The dip of the fault A, in degrees.
const DIP: f64 = 60.0;
/// The displacement of the fault B, in model units.
const THROW_B: f64 = 30.0;
/// The displacement of the fault A, in model units.
const THROW_A: f64 = 50.0;

fn options() -> LoadOptions {
    LoadOptions {
        solved_fields: false,
        threads: 1,
    }
}

/// Make an engine with the real methods and no job source.
///
/// Each declared fault with no history event gets an event that acts on no group.
fn engine(text: &str) -> Model {
    let text = common::v3::scalar_frames(&common::with_fault_events(text));
    Model::from_recipe_str(&text, true, None, Arc::new(StandardFactory), options()).expect("engine")
}

/// Make an engine and do the first update.
fn built(text: &str) -> Model {
    let mut engine = engine(text);
    engine.update().expect("first update");
    engine
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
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

/// The JSON text of a planar fault through `center` with the data `points` (value 0 rows)
/// and one normal row at `center`. `dip` is in degrees.
fn planar(
    name: &str,
    center: [f64; 3],
    normal: [f64; 3],
    slip: [f64; 3],
    dip: f64,
    displacement: f64,
    points: &[[f64; 3]],
) -> String {
    let mut rows: Vec<_> = points
        .iter()
        .map(|p| json!([p[0], p[1], p[2], 0.0, null, null, null, 0.0]))
        .collect();
    rows.push(json!([
        center[0], center[1], center[2], null, normal[0], normal[1], normal[2], 0.0
    ]));
    json!({
        "kind": "fault",
        "name": name,
        "displacement": displacement,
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
            "fault_dip": dip,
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

/// The fault B: vertical, east-west, through (500, 500, 500). It is the younger fault.
fn fault_b() -> String {
    let points: Vec<[f64; 3]> = [200.0, 500.0, 800.0]
        .iter()
        .map(|&x| [x, 500.0, 500.0])
        .collect();
    planar(
        "B",
        [500.0, 500.0, 500.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
        90.0,
        THROW_B,
        &points,
    )
}

/// The fault A: north-south, dipping 60 degrees to the east. Its plane goes through
/// (500, 400, 500) and (500, 500, 500). The centre of A is south of B and not on B: no row of A
/// is within 5 units of the plane of B (y = 500).
/// The restore moves the positive side of a fault by +displacement along its slip. B moves
/// its north side (y > 500) to z + THROW_B. For this reason a north row of A is at
/// z = 500 - THROW_B in the data and at z = 500 after the restore through B.
fn fault_a_entry() -> String {
    let (sin, cos) = DIP.to_radians().sin_cos();
    let mut points = Vec::new();
    for y in [200.0, 350.0, 650.0, 800.0] {
        let z = if y > 500.0 { 500.0 - THROW_B } else { 500.0 };
        // The point is on the plane of A at the height z.
        points.push([500.0 - (cos / sin) * (z - 500.0), y, z]);
    }
    planar(
        "A",
        [500.0, 400.0, 500.0],
        [sin, 0.0, cos],
        [cos, 0.0, -sin],
        DIP,
        THROW_A,
        &points,
    )
}

/// A third fault. The tests use it as the end of a link.
fn fault_g() -> String {
    planar(
        "G",
        [500.0, 500.0, 500.0],
        [1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        90.0,
        THROW_B,
        &[[500.0, 200.0, 500.0], [500.0, 500.0, 200.0]],
    )
}

/// The foliation F with the faults A and B. Its layers are flat. Each z value is moved by
/// the throw of the block of the point. The restore moves the positive side of a fault by
/// +displacement, so the data of the positive side are at the opposite z: the north side of
/// B (y > 500) is at z - THROW_B, and the east side of A (x > 500) is at z + THROW_A sin(DIP).
fn foliation_f() -> String {
    let (sin, _) = DIP.to_radians().sin_cos();
    let mut rows = Vec::new();
    for value in [300.0, 500.0, 700.0] {
        for x in [100.0, 300.0, 700.0, 900.0] {
            for y in [100.0, 300.0, 700.0, 900.0] {
                let mut z = value;
                if y > 500.0 {
                    z -= THROW_B;
                }
                if x > 500.0 {
                    z += THROW_A * sin;
                }
                rows.push(json!([x, y, z, value, null, null, null]));
            }
        }
    }
    rows.push(json!([500.0, 100.0, 500.0, null, 0, 0, 1]));
    json!({
        "kind": "foliation",
        "name": "F",
        "faults": ["A", "B"],
        "settings": {"nelements": 1000, "interpolatortype": "FDI"},
        "data_source": {
            "kind": "inline",
            "dataframe": {
                "columns": ["X", "Y", "Z", "val", "vx", "vy", "vz"],
                "data": rows,
            },
        },
    })
    .to_string()
}

/// The recipe text of the crossing faults. `change` gets the entry of A and the entry of B
/// (as JSON text) and gives the entry of A and the entry of B to use. The history has A, then B
/// in one level. F has the faults in its own list.
fn crossing_with(change: impl FnOnce(String, String) -> (String, String)) -> String {
    // The list of A is set before `change`, so the caller can replace or clear it.
    let (a, b) = change(
        with_keys(fault_a_entry(), json!({"faults": ["B"]})),
        fault_b(),
    );
    let mut root: serde_json::Value =
        serde_json::from_str(&recipe_text_raw(&[b, a, foliation_f()])).expect("recipe text");
    root["model"]["history"] = json!([
        {"kind": "fault", "feature": "A", "acts_on": []},
        {"kind": "fault", "feature": "B", "acts_on": []},
    ]);
    root.to_string()
}

/// The recipe text of the crossing faults.
fn crossing() -> String {
    crossing_with(|a, b| (a, b))
}

/// The recipe text of the crossing faults with more keys on the fault A, and the faults of
/// `others` as more features.
fn crossing_a_keys(keys: serde_json::Value, others: &[String]) -> String {
    let text = crossing_with(|a, b| (with_keys(a, keys), b));
    let mut root: serde_json::Value = serde_json::from_str(&text).expect("recipe text");
    let features = root["model"]["features"].as_array_mut().expect("features");
    for other in others {
        features.push(serde_json::from_str(other).expect("entry"));
    }
    root.to_string()
}

/// The chain index of the fault `name` after the update `report`: the place of the fault
/// among the built faults.
fn chain_index(report: &loop_model_core::api::UpdateReport, name: &str) -> usize {
    let faults = ["A", "B", "G"];
    report
        .built
        .iter()
        .filter(|n| faults.contains(&n.as_str()))
        .position(|n| n == name)
        .expect("the fault is built")
}

/// The result of `fault_instructions` must be `Blocked` and name `fault`.
#[track_caller]
fn assert_fault_blocked(engine: &Model, fault: &str) {
    match engine.fault_instructions(fault) {
        Err(ModelError::Blocked { features }) => assert!(
            features.contains(&fault.to_string()),
            "the fault {fault} is not in {features:?}"
        ),
        other => panic!(
            "Blocked is expected for the fault {fault}, found {:?}",
            other.map(|_| ())
        ),
    }
}

/// The update of `text` passes. The faults `blocked` are blocked and in `not_built_events`.
#[track_caller]
fn assert_stays_blocked(text: &str, blocked: &[&str]) {
    let mut engine = engine(text);
    let report = engine.update().expect("the update builds the rest");
    for name in blocked {
        assert_fault_blocked(&engine, name);
        assert!(
            report.not_built_events.contains(&name.to_string()),
            "{name} is not in not_built_events {:?}",
            report.not_built_events
        );
    }
}

// ---- the instructions of a faulted fault ----

#[test]
fn s3_instructions_before_the_update_name_the_displacing_fault() {
    let engine = engine(&crossing());
    match engine.fault_instructions("A") {
        Err(ModelError::Instructions { reason, .. }) => {
            assert!(reason.contains("fault B is not built"), "{reason}")
        }
        other => panic!(
            "an Instructions error is expected, found {:?}",
            other.map(|_| ())
        ),
    }
}

#[test]
fn s3_instructions_after_the_update_have_the_chain_order() {
    let mut engine = engine(&crossing());
    let report = engine.update().expect("update");
    let i = chain_index(&report, "B");
    let instructions = engine.fault_instructions("A").expect("instructions of A");
    assert_eq!(instructions.jobs.len(), 3);
    for job in &instructions.jobs {
        assert_eq!(job.order, vec![i], "order of {}", job.name);
        assert_eq!(job.vector_order, vec![i], "vector order of {}", job.name);
    }
    assert_eq!(instructions.shell.cutters, vec![i]);

    // FR-003: the list of faults does not change the geometry.
    let without_faults = built(&{
        let mut root: serde_json::Value = serde_json::from_str(&crossing()).expect("recipe");
        for feature in root["model"]["features"].as_array_mut().expect("features") {
            if feature["name"] == "A" {
                feature.as_object_mut().expect("object").remove("faults");
            }
        }
        root.to_string()
    });
    let without = without_faults
        .fault_instructions("A")
        .expect("instructions of A");
    assert_eq!(instructions.geometry, without.geometry);
}

// ---- the cases that stay blocked (SC-012) ----

#[test]
fn s3_a_faulted_fault_with_a_region_stays_blocked() {
    let text = crossing_a_keys(
        json!({"regions": [{"kind": "positive", "feature": "Gfr"}]}),
        &[
            fault_g(),
            r#"{"kind":"fold_frame","name":"Gfr","regions":[{"kind":"positive","feature":"G"}]}"#
                .to_string(),
        ],
    );
    assert_stays_blocked(&text, &["A"]);
}

#[test]
fn s3_a_faulted_fault_that_has_regions_stays_blocked() {
    let text = crossing_a_keys(
        json!({"regions": [{"kind": "positive", "feature": "Gfr"}]}),
        &[
            fault_g(),
            r#"{"kind":"fold_frame","name":"Gfr","regions":[{"kind":"positive","feature":"G"}]}"#
                .to_string(),
        ],
    );
    assert_stays_blocked(&text, &["A"]);
}

#[test]
fn s3_a_fold_frame_with_a_region_stays_blocked() {
    // "d" is a feature of its own. A keeps its list ["B"] and is not blocked.
    let frame = r#"{"kind":"fold_frame","name":"d","regions":[{"kind":"positive","feature":"B"}]}"#;
    let text = crossing_a_keys(json!({}), &[frame.to_string()]);
    let mut engine = engine(&text);
    let report = engine.update().expect("update");
    assert!(
        report.blocked.contains(&"d".to_string()),
        "{:?}",
        report.blocked
    );
    assert!(
        report.built.contains(&"A".to_string()),
        "{:?}",
        report.built
    );
    assert!(!report.not_built_events.contains(&"A".to_string()));
    engine.fault_instructions("A").expect("A is not blocked");
}

#[test]
fn s3_a_blocked_displacing_fault_blocks_the_faulted_fault() {
    // B has a region of the fold frame Gfr, so B is blocked. A has B in its list, so A is blocked too.
    let text = {
        let text = crossing_with(|a, b| {
            (
                a,
                with_keys(
                    b,
                    json!({"regions": [{"kind": "positive", "feature": "Gfr"}]}),
                ),
            )
        });
        let mut root: serde_json::Value = serde_json::from_str(&text).expect("recipe text");
        root["model"]["features"]
            .as_array_mut()
            .expect("features")
            .extend([
                serde_json::from_str(&fault_g()).expect("entry"),
                serde_json::json!({"kind": "fold_frame", "name": "Gfr", "regions": [{"kind": "positive", "feature": "G"}]}),
            ]);
        root.to_string()
    };
    assert_stays_blocked(&text, &["A", "B"]);
}

// ---- the build of faulted faults (spec 022, stage S4) ----

/// The text of `entry` with more keys in its `settings`. `keys` is a JSON object.
fn with_settings(entry: String, keys: serde_json::Value) -> String {
    let mut value: serde_json::Value = serde_json::from_str(&entry).expect("entry");
    let settings = value["settings"].as_object_mut().expect("settings");
    for (key, item) in keys.as_object().expect("keys") {
        settings.insert(key.clone(), item.clone());
    }
    value.to_string()
}

/// The chain index of the fault `name`. `faults` has the names of all faults of the model.
fn fault_index(report: &loop_model_core::api::UpdateReport, name: &str, faults: &[&str]) -> usize {
    report
        .built
        .iter()
        .filter(|n| faults.contains(&n.as_str()))
        .position(|n| n == name)
        .expect("the fault is built")
}

/// The text of `text` with the key `faults` of the feature `name` set to `list`.
fn set_faults(text: &str, name: &str, list: &[&str]) -> String {
    let mut root: serde_json::Value = serde_json::from_str(text).expect("recipe text");
    for feature in root["model"]["features"].as_array_mut().expect("features") {
        if feature["name"] == name {
            feature["faults"] = json!(list);
        }
    }
    root.to_string()
}

/// The text of `text` with the key `faults` of the feature `name` removed.
fn remove_faults(text: &str, name: &str) -> String {
    let mut root: serde_json::Value = serde_json::from_str(text).expect("recipe text");
    for feature in root["model"]["features"].as_array_mut().expect("features") {
        if feature["name"] == name {
            feature.as_object_mut().expect("object").remove("faults");
        }
    }
    root.to_string()
}

/// The text of `text` with the fault entries `faults` as more features. Each fault gets a
/// history event after the events that exist.
fn add_faults(text: &str, faults: &[String]) -> String {
    let mut root: serde_json::Value = serde_json::from_str(text).expect("recipe text");
    for entry in faults {
        let entry: serde_json::Value = serde_json::from_str(entry).expect("entry");
        let name = entry["name"].clone();
        root["model"]["features"]
            .as_array_mut()
            .expect("features")
            .push(entry);
        root["model"]["history"]
            .as_array_mut()
            .expect("history")
            .push(json!({"kind": "fault", "feature": name, "acts_on": []}));
    }
    root.to_string()
}

/// A vertical fault with the normal [0, 1, 0] through (500, `y`, 500). Its data are on the
/// plane. A displacement along z does not move the plane, so the other faults of the same
/// kind do not change its data.
fn parallel_fault(name: &str, y: f64, displacement: f64) -> String {
    planar(
        name,
        [500.0, y, 500.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
        90.0,
        displacement,
        &[[200.0, y, 500.0], [800.0, y, 500.0]],
    )
}

/// A foliation with flat layers and the faults `faults`. It has no data on a fault side.
fn flat_foliation(name: &str, faults: &[&str]) -> String {
    let mut rows = Vec::new();
    for value in [300.0, 500.0, 700.0] {
        for x in [100.0, 500.0, 900.0] {
            for y in [100.0, 500.0, 900.0] {
                rows.push(json!([x, y, value, value, null, null, null]));
            }
        }
    }
    rows.push(json!([500.0, 100.0, 500.0, null, 0, 0, 1]));
    json!({
        "kind": "foliation",
        "name": name,
        "faults": faults,
        "settings": {"nelements": 1000, "interpolatortype": "FDI"},
        "data_source": {
            "kind": "inline",
            "dataframe": {
                "columns": ["X", "Y", "Z", "val", "vx", "vy", "vz"],
                "data": rows,
            },
        },
    })
    .to_string()
}

/// The chain C, B, A of one level: A has the list [B], B has the list [C]. The history is
/// A, B, C.
fn chain_text() -> String {
    let c = planar(
        "C",
        [300.0, 500.0, 500.0],
        [1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        90.0,
        THROW_B,
        &[[300.0, 200.0, 500.0], [300.0, 500.0, 200.0]],
    );
    let text = add_faults(&crossing(), &[c]);
    set_faults(&text, "B", &["C"])
}

/// Two worlds points are equal. Two NaN are equal.
#[track_caller]
fn assert_same(a: f64, b: f64, what: &str) {
    assert!(
        (a.is_nan() && b.is_nan()) || (a - b).abs() <= 1e-9 * (1.0 + a.abs().max(b.abs())),
        "{what}: {a} and {b}"
    );
}

/// Some points inside the support of the fault A.
const PROBES: [[f64; 3]; 4] = [
    [550.0, 600.0, 450.0],
    [450.0, 300.0, 520.0],
    [600.0, 700.0, 560.0],
    [400.0, 400.0, 480.0],
];

#[test]
fn s4_a_faulted_fault_is_built_after_its_displacing_fault() {
    let mut engine = engine(&crossing());
    let report = engine.update().expect("update");
    let pos = |name: &str| report.built.iter().position(|n| n == name).expect(name);
    assert!(pos("B") < pos("A"), "built: {:?}", report.built);
    assert!(
        report.not_built_events.is_empty(),
        "{:?}",
        report.not_built_events
    );
    assert!(report.blocked.is_empty(), "{:?}", report.blocked);
    let chain = &engine.snapshot().chain;
    assert_eq!(chain.faults.len(), 2);
    assert!(
        chain.faults[fault_index(&report, "B", &["A", "B"])]
            .cutters
            .is_empty()
    );
}

#[test]
fn s4_the_slot_feature_of_a_fault_is_restored_through_its_cutters() {
    let mut engine = engine(&crossing());
    let report = engine.update().expect("update");
    let (i_a, i_b) = (
        fault_index(&report, "A", &["A", "B"]),
        fault_index(&report, "B", &["A", "B"]),
    );
    let chain = &engine.snapshot().chain;
    assert_eq!(chain.faults[i_a].cutters, vec![i_b]);
    let free = vec![Side::Free; chain.faults.len()];
    let none = vec![false; chain.faults.len()];
    for p in PROBES {
        let flat = engine.evaluate_feature("A", &p).expect("feature A");
        let restored = chain.restore(&[i_b], p, false, &free, &none);
        let expected = chain.faults[i_a].frame[0].value(restored);
        assert_same(flat[0], expected, &format!("feature A at {p:?}"));
        assert!(flat[0].is_finite(), "feature A at {p:?}");
    }
}

#[test]
fn s4_the_displacement_of_a_faulted_fault_is_a_part_of_the_sum() {
    let mut engine = engine(&crossing());
    let report = engine.update().expect("update");
    let (i_a, i_b) = (
        fault_index(&report, "A", &["A", "B"]),
        fault_index(&report, "B", &["A", "B"]),
    );
    let chain = &engine.snapshot().chain;
    for p in PROBES {
        let a = engine.evaluate_fault_displacement("A", &p).expect("A");
        let b = engine.evaluate_fault_displacement("B", &p).expect("B");
        assert_same(a[0], chain.displacement(i_a, &[p])[0], "displacement of A");
        assert_same(b[0], chain.displacement(i_b, &[p])[0], "displacement of B");
        let sum = engine.evaluate_displacement(&p).expect("sum");
        assert_same(sum[0], a[0] + b[0], &format!("sum at {p:?}"));
        // FR-024: the frame of A has a value inside the support.
        let frame = engine.evaluate_fault_frame("A", 1, &p).expect("frame");
        assert!(frame[0].is_finite(), "frame 1 of A at {p:?}: {}", frame[0]);
    }
}

#[test]
fn s4_a_chain_of_one_level_has_the_closure_as_cutters() {
    let mut engine = engine(&chain_text());
    let report = engine.update().expect("update");
    let all = ["A", "B", "C"];
    let pos = |name: &str| report.built.iter().position(|n| n == name).expect(name);
    assert!(
        pos("C") < pos("B") && pos("B") < pos("A"),
        "{:?}",
        report.built
    );
    let (i_a, i_b, i_c) = (
        fault_index(&report, "A", &all),
        fault_index(&report, "B", &all),
        fault_index(&report, "C", &all),
    );
    let chain = &engine.snapshot().chain;
    assert_eq!(chain.faults[i_a].cutters, vec![i_c, i_b]);
    assert_eq!(chain.faults[i_b].cutters, vec![i_c]);
}

/// Build the recipe with the fault A and the faults `others`. The history has the events in
/// the order of `names`: each fault has one event, and all events are on one level.
fn one_level_model(a_list: &[&str], c_list: Option<&[&str]>, others: &[&str]) -> Model {
    let mut entries = vec![with_keys(fault_a_entry(), json!({"faults": a_list}))];
    for name in others {
        let entry = match *name {
            "B1" => parallel_fault("B1", 500.0, THROW_B),
            "B2" => parallel_fault("B2", 300.0, 20.0),
            "C" => with_keys(
                parallel_fault("C", 700.0, 10.0),
                json!({"faults": c_list.expect("list of C")}),
            ),
            other => panic!("unknown fault {other}"),
        };
        entries.push(entry);
    }
    let mut root: serde_json::Value =
        serde_json::from_str(&recipe_text_raw(&entries)).expect("recipe text");
    let mut history = vec![json!({"kind": "fault", "feature": "A", "acts_on": []})];
    for name in others {
        history.push(json!({"kind": "fault", "feature": name, "acts_on": []}));
    }
    root["model"]["history"] = json!(history);
    engine(&root.to_string())
}

#[test]
fn s4_two_named_faults_of_one_level_keep_the_list_order() {
    // The list of A names B1 and B2. Python keeps the order of the list: B1, B2.
    let mut engine = one_level_model(&["B1", "B2"], None, &["B1", "B2"]);
    let report = engine.update().expect("update");
    let all = ["A", "B1", "B2"];
    let (i_a, i_1, i_2) = (
        fault_index(&report, "A", &all),
        fault_index(&report, "B1", &all),
        fault_index(&report, "B2", &all),
    );
    assert_eq!(engine.snapshot().chain.faults[i_a].cutters, vec![i_1, i_2]);
}

#[test]
fn s4_two_added_faults_of_one_level_keep_the_order_found() {
    // A has the list [C]. C has the list [B1, B2]. B1 and B2 are the faults that the closure
    // adds. Python gives the order of the restore of A:
    // cutters_first(with_cutters([C])) = [B1, B2, C].
    let mut engine = one_level_model(&["C"], Some(&["B1", "B2"]), &["C", "B1", "B2"]);
    let report = engine.update().expect("update");
    let all = ["A", "B1", "B2", "C"];
    let (i_a, i_1, i_2, i_c) = (
        fault_index(&report, "A", &all),
        fault_index(&report, "B1", &all),
        fault_index(&report, "B2", &all),
        fault_index(&report, "C", &all),
    );
    assert_eq!(
        engine.snapshot().chain.faults[i_a].cutters,
        vec![i_1, i_2, i_c]
    );
}

#[test]
fn s4_a_displacing_fault_with_displacement_0_is_not_a_cutter() {
    let zero = crossing_with(|a, b| (a, with_keys(b, json!({"displacement": 0.0}))));
    let mut with_list = engine(&zero);
    let report = with_list.update().expect("update");
    let i_a = fault_index(&report, "A", &["A", "B"]);
    assert!(with_list.snapshot().chain.faults[i_a].cutters.is_empty());

    // FR-003: with no list, the frame of A is the same.
    let without = built(&remove_faults(&zero, "A"));
    let mut values = Vec::new();
    for p in PROBES {
        for coordinate in 0..3 {
            let a = with_list
                .evaluate_fault_frame("A", coordinate, &p)
                .expect("a");
            let b = without
                .evaluate_fault_frame("A", coordinate, &p)
                .expect("b");
            values.push((a[0], b[0]));
        }
    }
    let (low, high) = values
        .iter()
        .fold((f64::MAX, f64::MIN), |(l, h), &(a, _)| (l.min(a), h.max(a)));
    let range = (high - low).max(1.0);
    for (a, b) in values {
        assert!((a - b).abs() <= 1e-9 * range, "{a} and {b}");
    }
}

#[test]
fn s4_a_fault_with_all_data_outside_the_zone_of_its_displacing_fault_builds() {
    // All data of A, and its centre, are south of B: B moves no data of A.
    let (sin, cos) = DIP.to_radians().sin_cos();
    let points: Vec<[f64; 3]> = [100.0, 200.0, 300.0, 400.0]
        .iter()
        .map(|&y| [500.0, y, 500.0])
        .collect();
    let a = with_keys(
        planar(
            "A",
            [500.0, 400.0, 500.0],
            [sin, 0.0, cos],
            [cos, 0.0, -sin],
            DIP,
            THROW_A,
            &points,
        ),
        json!({"faults": ["B"]}),
    );
    let mut root: serde_json::Value =
        serde_json::from_str(&recipe_text_raw(&[fault_b(), a])).expect("recipe");
    root["model"]["history"] = json!([
        {"kind": "fault", "feature": "A", "acts_on": []},
        {"kind": "fault", "feature": "B", "acts_on": []},
    ]);
    let mut engine = engine(&root.to_string());
    let report = engine.update().expect("update");
    assert!(
        report.built.contains(&"A".to_string()),
        "{:?}",
        report.built
    );
    assert!(report.not_built_events.is_empty());
}

#[test]
fn s4_an_erode_after_a_faulted_fault_cuts_it() {
    let mut root: serde_json::Value = serde_json::from_str(&crossing()).expect("recipe");
    let mut rows = Vec::new();
    for x in [100.0, 300.0, 700.0, 900.0] {
        for y in [150.0, 350.0, 650.0, 850.0] {
            for z in [200.0, 500.0, 800.0] {
                rows.push(json!(["s1", "value", x, y, z, z, null, null, null]));
                rows.push(json!(["s1", "orientation", x, y, z, null, 0, 0, 1]));
            }
        }
    }
    let history = root["model"]["history"].as_array_mut().expect("history");
    history.push(json!({"kind": "unconformity", "name": "e", "type": "erode"}));
    history.push(
        json!({"kind": "unit", "name": "s1", "id": 1, "thickness": 1000.0, "group": {
        "name": "S", "mode": "values", "base_value": 650.0,
        "settings": {"nelements": 1000, "interpolatortype": "FDI"}}}),
    );
    root["model"]["data_source"] = json!({"kind": "inline", "dataframe": {
        "columns": ["unit", "kind", "X", "Y", "Z", "val", "vx", "vy", "vz"],
        "data": rows,
    }});
    let mut engine = engine(&root.to_string());
    let report = engine.update().expect("update");
    assert!(
        report.built.contains(&"A".to_string()),
        "{:?}",
        report.built
    );
    let extents = engine.extents("A").expect("extents of A");
    assert!(!extents.is_empty());
}

/// The warnings of the report about a fault that restores a foliation too.
fn list_warnings(report: &loop_model_core::api::UpdateReport) -> Vec<String> {
    report
        .warnings
        .iter()
        .filter(|w| w.contains("the fault B") && w.contains("does not name it"))
        .cloned()
        .collect()
}

#[test]
fn s4_a_list_that_does_not_name_a_displacing_fault_gives_a_warning() {
    let text = set_faults(&crossing(), "F", &["A"]);
    let mut engine = engine(&text);
    let report = engine.update().expect("update");
    let found = list_warnings(&report);
    assert_eq!(found.len(), 1, "{:?}", report.warnings);
    assert!(found[0].contains("feature F"), "{}", found[0]);
}

#[test]
fn s4_the_instructions_of_a_foliation_use_the_closure() {
    // F names only A. B displaces A, so the build restores F through B and A (FR-005, FR-022).
    let text = set_faults(&crossing(), "F", &["A"]);
    let mut engine = engine(&text);
    let report = engine.update().expect("update");
    let (i_a, i_b) = (
        fault_index(&report, "A", &["A", "B"]),
        fault_index(&report, "B", &["A", "B"]),
    );
    let job = engine.instructions("F").expect("instructions of F");
    assert_eq!(job.order, vec![i_b, i_a], "the job order of F");
}

#[test]
fn s4_a_list_that_names_the_whole_chain_gives_no_warning() {
    let text = set_faults(&chain_text(), "F", &["C", "B", "A"]);
    let mut engine = engine(&text);
    let report = engine.update().expect("update");
    assert_eq!(list_warnings(&report).len(), 0, "{:?}", report.warnings);
    assert!(
        !report
            .warnings
            .iter()
            .any(|w| w.contains("does not name it")),
        "{:?}",
        report.warnings
    );
}

#[test]
fn s4_a_chain_of_65_faults_builds() {
    let count = 65;
    let all: Vec<String> = (0..count).map(|k| format!("f{k}")).collect();
    let mut features = Vec::new();
    for k in 0..count {
        // The fault k + 1 displaces the fault k.
        let entry = parallel_fault(&all[k], 100.0 + 12.0 * k as f64, 1.0);
        let mut entry = with_settings(entry, json!({"nelements": 500}));
        if k + 1 < count {
            entry = with_keys(entry, json!({"faults": [all[k + 1]]}));
        }
        features.push(entry);
    }
    features.push(flat_foliation("Fol", &["f0"]));
    let mut root: serde_json::Value =
        serde_json::from_str(&recipe_text_raw(&features)).expect("recipe");
    root["model"]["history"] = json!(
        all.iter()
            .map(|n| json!({"kind": "fault", "feature": n, "acts_on": []}))
            .collect::<Vec<_>>()
    );
    let mut engine = engine(&root.to_string());
    let report = engine.update().expect("update");
    let refs: Vec<&str> = all.iter().map(|s| s.as_str()).collect();
    let i0 = fault_index(&report, "f0", &refs);
    assert_eq!(engine.snapshot().chain.faults[i0].cutters.len(), 64);
}

/// The 8 points: 2 in each block of the 2 faults, 100 m from both faults.
fn crossing_points() -> Vec<[f64; 3]> {
    let (sin, cos) = DIP.to_radians().sin_cos();
    let mut points = Vec::new();
    for side_b in [-1.0, 1.0] {
        for side_a in [-1.0, 1.0] {
            for height in [0.0, 100.0] {
                // The signed distance to A is (x - 500) sin + (z - 500) cos.
                let z = 500.0 + height;
                let x = 500.0 + (side_a * 100.0 - height * cos) / sin;
                points.push([x, 500.0 + side_b * 100.0, z]);
            }
        }
    }
    assert_eq!(points.len(), 8);
    points
}

/// The crossing faults with `method` on A and on B. The result is the engine after the update.
fn crossing_of_method(method: &str) -> Model {
    let mut root: serde_json::Value = serde_json::from_str(&crossing()).expect("recipe");
    for feature in root["model"]["features"].as_array_mut().expect("features") {
        if feature["kind"] == "fault" {
            feature["settings"]["interpolatortype"] = json!(method);
        }
    }
    let mut engine = engine(&root.to_string());
    engine.update().expect("update");
    engine
}

#[test]
fn s4_crossing_faults_of_fdi_and_p2_give_the_foliation_of_the_grid_method() {
    let points = crossing_points();
    let flat: Vec<f64> = points.iter().flatten().copied().collect();
    let reference = built(&crossing())
        .evaluate_feature("F", &flat)
        .expect("FDI result");
    // The jump of F across A at equal z is the throw of A, in the sense of the data.
    let jump_expected = THROW_A * DIP.to_radians().sin();
    // The pairs of points (west, east) of A: same z, same side of B.
    let pairs = [(0, 2), (1, 3), (4, 6), (5, 7)];
    for method in ["FDI", "P2"] {
        let engine = crossing_of_method(method);
        let found = engine.evaluate_feature("F", &flat).expect("F");
        let mut worst = 0.0_f64;
        for (i, (a, b)) in found.iter().zip(&reference).enumerate() {
            worst = worst.max((a - b).abs());
            assert!(
                (a - b).abs() <= 1e-2 * 80.0,
                "{method}: point {:?}: {a} and the FDI value {b}",
                points[i]
            );
        }
        // The probes of the jump: the west and the east point, at the same z.
        let mut probes = Vec::new();
        for (w, e) in pairs {
            let (pw, pe) = (points[w], points[e]);
            let z = pw[2];
            probes.extend_from_slice(&[pw[0], pw[1], z, pe[0], pe[1], z]);
        }
        let values = engine.evaluate_feature("F", &probes).expect("F");
        for (k, pair) in values.chunks(2).enumerate() {
            let jump = (pair[1] - pair[0]).abs();
            println!("{method}: pair {k}: jump {jump:.3}, max difference {worst:.3}");
            assert!(
                (jump - jump_expected).abs() <= 0.5,
                "{method}: pair {k}: the jump of F across A is {jump} and the throw is {jump_expected}"
            );
        }
    }
}

/// The PLI combination of the crossing faults. It fails with NoConvergence on A__2 because of
/// the orthogonal row weight of PLI (spec 029-pli-orthogonal-weight). This is the same cause as
/// the spec 021 T018 [!] tests. The test must pass when spec 029 is done.
#[test]
fn s4_crossing_faults_of_pli_give_the_foliation_of_the_grid_method() {
    let points = crossing_points();
    let flat: Vec<f64> = points.iter().flatten().copied().collect();
    let reference = built(&crossing())
        .evaluate_feature("F", &flat)
        .expect("FDI result");
    let engine = crossing_of_method("PLI");
    let found = engine.evaluate_feature("F", &flat).expect("F");
    for (i, (a, b)) in found.iter().zip(&reference).enumerate() {
        assert!(
            (a - b).abs() <= 1e-2 * 80.0,
            "PLI: point {:?}: {a} and the FDI value {b}",
            points[i]
        );
    }
}

// ---- the edits of a chain, the impact report and a failed solve (spec 022, stage S5) ----

/// Some points for the checks of the values.
fn s5_points() -> Vec<f64> {
    PROBES.iter().flatten().copied().collect()
}

/// The three coordinates of the frame of the fault `name` at the probes.
fn s5_frame(engine: &Model, name: &str) -> Vec<Vec<f64>> {
    (0..3)
        .map(|c| {
            engine
                .evaluate_fault_frame(name, c, &s5_points())
                .expect("frame")
        })
        .collect()
}

/// The impact of `edit` must name `impact` in this order. The update must build `built` in
/// this order and leave no stale feature.
#[track_caller]
fn s5_check(
    engine: &mut Model,
    edit: loop_model_core::Edit,
    impact: &[(&str, loop_model_core::Effect)],
    built: &[&str],
) {
    let report = engine.edit(edit).expect("edit");
    let got: Vec<(&str, loop_model_core::Effect)> = report
        .features
        .iter()
        .map(|(n, e)| (n.as_str(), e.clone()))
        .collect();
    assert_eq!(got, impact.to_vec(), "impact");
    let update = engine.update().expect("update");
    let faults_and_foliation: Vec<&str> = update
        .built
        .iter()
        .map(|n| n.as_str())
        .filter(|n| ["A", "B", "C", "F"].contains(n))
        .collect();
    assert_eq!(faults_and_foliation, built, "built: {:?}", update.built);
    assert!(engine.stale().is_empty(), "stale: {:?}", engine.stale());
}

fn s5_data_of(feature: &str) -> loop_model_core::Edit {
    loop_model_core::Edit::Data {
        target: loop_model_core::DataTarget::Feature(feature.to_string()),
        rows: loop_model_core::RowEdit::Set {
            row: 0,
            column: "X".to_string(),
            value: loop_model_core::CellValue::Float(210.0),
        },
    }
}

#[test]
fn s5_an_edit_of_the_data_of_the_displacing_fault_builds_the_whole_chain() {
    use loop_model_core::Effect::NewSolve;
    let mut engine = built(&crossing());
    s5_check(
        &mut engine,
        s5_data_of("B"),
        &[("B", NewSolve), ("A", NewSolve), ("F", NewSolve)],
        &["B", "A", "F"],
    );
}

#[test]
fn s5_a_setting_edit_of_the_displacing_fault_builds_the_whole_chain() {
    use loop_model_core::Effect::NewSolve;
    let mut engine = built(&crossing());
    let edit = loop_model_core::Edit::Setting {
        feature: "B".to_string(),
        block: loop_model_core::SettingsBlock::Main,
        key: "regularisation".to_string(),
        value: Some(json!(2.0)),
    };
    s5_check(
        &mut engine,
        edit,
        &[("B", NewSolve), ("A", NewSolve), ("F", NewSolve)],
        &["B", "A", "F"],
    );
}

#[test]
fn s5_a_geometry_updates_edit_of_the_displacing_fault_builds_the_whole_chain() {
    use loop_model_core::Effect::NewSolve;
    let mut engine = built(&crossing());
    let updates = json!([{"fault_centre": [500.0, 500.0, 560.0], "fault_major_axis": 1500.0}]);
    let edit = loop_model_core::Edit::GeometryUpdates {
        fault: "B".to_string(),
        updates: Some(serde_json::from_value(updates).expect("updates")),
    };
    s5_check(
        &mut engine,
        edit,
        &[("B", NewSolve), ("A", NewSolve), ("F", NewSolve)],
        &["B", "A", "F"],
    );
}

/// The edit of the displacement, the profile or the steps of B: only the users of B build.
#[track_caller]
fn s5_check_displacement_only(edit: loop_model_core::Edit) {
    use loop_model_core::Effect::{ExtentOnly, NewSolve};
    let mut engine = built(&crossing());
    let frame = s5_frame(&engine, "B");
    s5_check(
        &mut engine,
        edit,
        &[("B", ExtentOnly), ("A", NewSolve), ("F", NewSolve)],
        &["A", "F"],
    );
    let after = s5_frame(&engine, "B");
    for (c, (x, y)) in frame.iter().zip(&after).enumerate() {
        for (a, b) in x.iter().zip(y) {
            assert_same(*a, *b, &format!("the frame of B, coordinate {c}"));
        }
    }
}

#[test]
fn s5_a_displacement_edit_of_the_displacing_fault_builds_its_users() {
    s5_check_displacement_only(loop_model_core::Edit::FaultDisplacement {
        fault: "B".to_string(),
        value: 20.0,
    });
}

#[test]
fn s5_a_profile_edit_of_the_displacing_fault_builds_its_users() {
    let profile = serde_json::from_value(json!({
        "type": "displacement",
        "scale": 0.5,
        "gx": {"type": "composite", "negative": {"type": "zeros"}, "positive": {"type": "ones"}},
        "gy": {"type": "ones"},
        "gz": {"type": "ones"},
    }))
    .expect("profile");
    s5_check_displacement_only(loop_model_core::Edit::FaultProfile {
        fault: "B".to_string(),
        profile: Some(profile),
    });
}

#[test]
fn s5_a_steps_edit_of_the_displacing_fault_builds_its_users() {
    s5_check_displacement_only(loop_model_core::Edit::FaultSteps {
        fault: "B".to_string(),
        steps: Some(3),
    });
}

#[test]
fn s5_an_edit_of_the_data_of_the_faulted_fault_does_not_build_the_displacing_fault() {
    use loop_model_core::Effect::NewSolve;
    let mut engine = built(&crossing());
    s5_check(
        &mut engine,
        s5_data_of("A"),
        &[("A", NewSolve), ("F", NewSolve)],
        &["A", "F"],
    );
}

#[test]
fn s5_the_relationship_of_a_faulted_fault_adds_and_removes_its_build() {
    use loop_model_core::Effect::NewSolve;
    let relationship = loop_model_core::Relationship::FaultActs {
        target: "A".to_string(),
        fault: "B".to_string(),
    };
    // The recipe has no list for A: add the relationship.
    let mut engine = built(&remove_faults(&crossing(), "A"));
    s5_check(
        &mut engine,
        loop_model_core::Edit::AddRelationship(relationship.clone()),
        &[("A", NewSolve), ("F", NewSolve)],
        &["A", "F"],
    );
    // The recipe has the list: remove the relationship.
    s5_check(
        &mut engine,
        loop_model_core::Edit::RemoveRelationship(relationship),
        &[("A", NewSolve), ("F", NewSolve)],
        &["A", "F"],
    );
}

#[test]
fn s5_an_edit_of_the_data_of_the_first_fault_of_a_chain_builds_the_chain() {
    use loop_model_core::Effect::NewSolve;
    let mut engine = built(&chain_text());
    s5_check(
        &mut engine,
        s5_data_of("C"),
        &[
            ("C", NewSolve),
            ("B", NewSolve),
            ("A", NewSolve),
            ("F", NewSolve),
        ],
        &["C", "B", "A", "F"],
    );
}

#[test]
fn s5_a_failed_solve_of_a_faulted_fault_restores_the_model() {
    let mut engine = built(&crossing());
    let recipe = engine.recipe().clone();
    let points = s5_points();
    let feature = engine.evaluate_feature("F", &points).expect("values");
    let ids = engine.evaluate_ids(&points).expect("ids");
    let shift = engine.evaluate_displacement(&points).expect("shift");

    for (key, value) in [
        ("solver_kwargs", json!({"maxiter": 1})),
        ("tol", json!(1e-14)),
    ] {
        engine
            .edit(loop_model_core::Edit::Setting {
                feature: "A".to_string(),
                block: loop_model_core::SettingsBlock::Main,
                key: key.to_string(),
                value: Some(value),
            })
            .expect("edit");
    }
    let error = match engine.update() {
        Err(error) => error.to_string(),
        Ok(report) => panic!("the update must fail, built: {:?}", report.built),
    };
    assert!(error.contains("A__"), "error: {error}");

    assert!(*engine.recipe() == recipe, "the definition is restored");
    assert_eq!(
        engine.evaluate_feature("F", &points).expect("values"),
        feature
    );
    assert_eq!(engine.evaluate_ids(&points).expect("ids"), ids);
    assert_eq!(engine.evaluate_displacement(&points).expect("shift"), shift);
}

// ---- save and load of a model with a faulted fault (spec 022, stage S6) ----
// These tests need the load of a fault with a `faults` list (T016): they fail until then.

/// A factory that must not be called.
struct S6Panics;

impl loop_common_core::factory::MethodFactory for S6Panics {
    fn create(
        &self,
        method: &str,
        _: &loop_common_core::factory::SupportSpec,
    ) -> Result<
        Box<dyn loop_common_core::interpolator::Interpolator>,
        loop_common_core::error::CoreError,
    > {
        panic!("a load of solved fields calls no method factory, found {method}");
    }
}

/// The folder of one test. The test removes it.
fn s6_dir(tag: &str) -> std::path::PathBuf {
    let dir =
        std::env::temp_dir().join(format!("update_faulted_fault_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("folder");
    dir
}

/// Load `path` with the fields file and a factory that must not be called.
fn s6_load(path: &std::path::Path) -> Model {
    let opts = LoadOptions {
        solved_fields: true,
        threads: 1,
    };
    Model::from_recipe_file(path, Arc::new(S6Panics), opts).expect("load")
}

/// The largest side of the model box.
fn s6_side(engine: &Model) -> f64 {
    let model = &engine.recipe().model;
    (0..3)
        .map(|a| model.bounding_box.maximum[a] - model.bounding_box.origin[a])
        .fold(0.0, f64::max)
}

/// Change the fields file of the saved model `path`. `change` gets the solved fields.
fn s6_change_fields(
    path: &std::path::Path,
    change: impl FnOnce(&mut Vec<loop_model_core::SolvedField>),
) {
    let text = std::fs::read_to_string(path).expect("recipe text");
    let digest = loop_model_core::recipe_digest(&text, true).expect("digest");
    let fields_path = path.with_file_name("model.fields.npz");
    let mut fields = loop_model_core::load_solved_fields(&fields_path, &digest)
        .expect("fields file")
        .fields;
    change(&mut fields);
    loop_model_core::write_solved_fields(
        &fields_path,
        &digest,
        &fields,
        &std::collections::BTreeMap::new(),
    )
    .expect("write fields");
}

/// Two lists of values are equal within `tol`. A NaN must be at the same places.
#[track_caller]
fn s6_assert_values(what: &str, a: &[f64], b: &[f64], tol: f64) {
    assert_eq!(a.len(), b.len(), "{what}: length");
    for (i, (x, y)) in a.iter().zip(b).enumerate() {
        let same = (x.is_nan() && y.is_nan()) || (x - y).abs() <= tol;
        assert!(same, "{what} at value {i}: {x} and {y}");
    }
}

#[test]
fn s6_a_saved_model_with_a_faulted_fault_loads_with_no_solve_and_the_same_values() {
    let mut engine = engine(&crossing());
    engine.update().expect("update");
    let dir = s6_dir("same");
    let path = dir.join("model.json");
    engine.save_with_fields(&path).expect("save with fields");

    // The factory of the load panics: a solve fails the test.
    let loaded = s6_load(&path);
    assert!(loaded.stale().is_empty(), "stale: {:?}", loaded.stale());
    let tol = 1e-8 * s6_side(&engine);
    let points = s5_points();

    assert_eq!(
        loaded.evaluate_ids(&points).unwrap(),
        engine.evaluate_ids(&points).unwrap(),
        "unit ids"
    );
    for name in ["F", "A", "B"] {
        let a = engine.evaluate_feature(name, &points).unwrap();
        let b = loaded.evaluate_feature(name, &points).unwrap();
        s6_assert_values(name, &a, &b, tol);
    }
    let a = engine.evaluate_displacement(&points).unwrap();
    let b = loaded.evaluate_displacement(&points).unwrap();
    assert!(a.iter().any(|v| v.abs() > 1.0), "the faults move the model");
    s6_assert_values("displacement", &a, &b, tol);

    // The chain of the load has the cutters of A. The test finds A and B in the loaded
    // chain by their displacement, because the chain has no names.
    let chain = &loaded.snapshot().chain;
    assert_eq!(chain.faults.len(), 2);
    let find = |displacement: f64| {
        let found: Vec<usize> = (0..chain.faults.len())
            .filter(|&i| (chain.faults[i].displacement - displacement).abs() < 1e-9)
            .collect();
        assert_eq!(found.len(), 1, "one fault with displacement {displacement}");
        found[0]
    };
    let (i_a, i_b) = (find(THROW_A), find(THROW_B));
    assert_eq!(chain.faults[i_a].cutters, vec![i_b]);
    assert!(chain.faults[i_b].cutters.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn s6_a_fields_file_without_the_fields_of_the_displacing_fault_leaves_the_users_stale() {
    // G has no `faults` list and no link to B: a load without B must not make G stale.
    let engine = built(&crossing_a_keys(json!({}), &[fault_g()]));
    let dir = s6_dir("no_b");
    let path = dir.join("model.json");
    engine.save_with_fields(&path).expect("save with fields");

    // The full fields file: no feature is stale.
    let full = s6_load(&path);
    assert!(
        full.stale().is_empty(),
        "stale after the full load: {:?}",
        full.stale()
    );

    // The fields file without B: B and its users are stale, but G is not.
    s6_change_fields(&path, |fields| {
        let count = fields.len();
        fields.retain(|f| !f.name.starts_with("B__"));
        assert_eq!(fields.len(), count - 3, "the file has no B__0..2");
    });
    let loaded = s6_load(&path);
    let stale = loaded.stale();
    for name in ["B", "A", "F"] {
        assert!(
            stale.contains(&name.to_string()),
            "{name} is stale: {stale:?}"
        );
    }
    assert!(
        !stale.contains(&"G".to_string()),
        "G does not depend on B: {stale:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
