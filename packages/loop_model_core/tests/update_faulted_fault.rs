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
    let text = common::with_fault_events(text);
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
                "columns": ["X", "Y", "Z", "val", "nx", "ny", "nz", "coord"],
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

/// The fault A: north-south, dipping 60 degrees to the east, through (500, 500, 500). The
/// data on the north side of B (y > 500) is moved by the displacement of B.
fn fault_a_entry() -> String {
    let (sin, cos) = DIP.to_radians().sin_cos();
    let mut points = Vec::new();
    for y in [200.0, 350.0, 650.0, 800.0] {
        let z = if y > 500.0 { 500.0 + THROW_B } else { 500.0 };
        // The point is on the plane of A at the height z.
        points.push([500.0 - (cos / sin) * (z - 500.0), y, z]);
    }
    planar(
        "A",
        [500.0, 500.0, 500.0],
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
/// the throw of the block of the point.
fn foliation_f() -> String {
    let (sin, _) = DIP.to_radians().sin_cos();
    let mut rows = Vec::new();
    for value in [300.0, 500.0, 700.0] {
        for x in [100.0, 300.0, 700.0, 900.0] {
            for y in [100.0, 300.0, 700.0, 900.0] {
                let mut z = value;
                if y > 500.0 {
                    z += THROW_B;
                }
                if x > 500.0 {
                    z -= THROW_A * sin;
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
                "columns": ["X", "Y", "Z", "val", "nx", "ny", "nz"],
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
    let (a, b) = change(fault_a_entry(), fault_b());
    let a = with_keys(a, json!({"faults": ["B"]}));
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
fn s3_a_faulted_fault_that_abuts_stays_blocked() {
    let text = crossing_a_keys(json!({"abuts": [{"fault": "G", "side": 1}]}), &[fault_g()]);
    assert_stays_blocked(&text, &["A"]);
}

#[test]
fn s3_a_faulted_fault_that_splays_stays_blocked() {
    let text = crossing_a_keys(json!({"splays": ["G"]}), &[fault_g()]);
    assert_stays_blocked(&text, &["A"]);
}

#[test]
fn s3_a_faulted_fault_that_has_regions_stays_blocked() {
    let text = crossing_a_keys(
        json!({"regions": [{"kind": "positive", "feature": "G"}]}),
        &[fault_g()],
    );
    assert_stays_blocked(&text, &["A"]);
}

#[test]
fn s3_a_domain_fault_stays_blocked() {
    // The fault A has the domain fault "d" and the fault B in its list.
    let text = crossing_a_keys(
        json!({"faults": ["B", "d"]}),
        &[r#"{"kind":"domain_fault","name":"d"}"#.to_string()],
    );
    assert_stays_blocked(&text, &["A", "d"]);
}

#[test]
fn s3_a_blocked_displacing_fault_blocks_the_faulted_fault() {
    // B abuts the third fault G, so B is blocked. A has B in its list, so A is blocked too.
    let text = {
        let text = crossing_with(|a, b| {
            (
                a,
                with_keys(b, json!({"abuts": [{"fault": "G", "side": 1}]})),
            )
        });
        let mut root: serde_json::Value = serde_json::from_str(&text).expect("recipe text");
        root["model"]["features"]
            .as_array_mut()
            .expect("features")
            .push(serde_json::from_str(&fault_g()).expect("entry"));
        root.to_string()
    };
    assert_stays_blocked(&text, &["A", "B"]);
}
