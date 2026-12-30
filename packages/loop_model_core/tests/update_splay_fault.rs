//! Tests of the update that builds a fault with `splays`, with no `JobSource` (spec 024).
//!
//! The box is 0..1000, 0..1000, 0..500. The main fault M is the plane x = 500. The splay
//! fault S is a plane at 60 degrees to M and splays from M. The foliation F has the faults S
//! and M. The foliation G has no fault. The geometry is the geometry of `_fault_splay` of
//! `tests/model_golden/analytic.py`.

#![cfg(feature = "recipe")]

pub mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use common::recipe_text_raw;
use loop_common_core::error::CoreError;
use loop_common_core::factory::{MethodFactory, SupportSpec};
use loop_common_core::interpolator::Interpolator;
use loop_interpolation_core::StandardFactory;
use loop_model_core::HistoryEdit;
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::data::{CellValue, DataTarget};
use loop_model_core::edit::{Edit, RowEdit, SettingsBlock};
use loop_model_core::error::ModelError;
use loop_model_core::impact::Effect;
use loop_model_core::mesh::field::SupportField;
use loop_model_core::model::constraints::splay_junction;
use loop_model_core::recipe::{BaseFaultProfile, Profile};
use loop_model_core::relations::Relationship;
use serde_json::{Value, json};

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

/// The text of `entry` with more keys. `keys` is a JSON object.
fn with_keys(entry: String, keys: Value) -> String {
    let mut value: Value = serde_json::from_str(&entry).expect("entry");
    let map = value.as_object_mut().expect("object");
    for (key, item) in keys.as_object().expect("keys") {
        map.insert(key.clone(), item.clone());
    }
    value.to_string()
}

/// The centre of the main fault M (`_FAULT_CENTRE` of the Python case).
const FAULT_CENTRE: [f64; 3] = [500.0, 500.0, 250.0];

/// The values of the box rows of the case: the y values of the data of M and of F.
const XY: [f64; 5] = [100.0, 300.0, 500.0, 700.0, 900.0];

/// The JSON text of a fault with a value row at each point of `points` and a normal row at
/// each point of `normals`. The side of the positive normal moves by `displacement` along the
/// slip vector. The other side does not move. The solve settings are tight, as `_TIGHT` of the
/// Python case.
#[allow(clippy::too_many_arguments)]
fn fault_entry(
    name: &str,
    displacement: f64,
    points: &[[f64; 3]],
    normals: &[[f64; 3]],
    normal: [f64; 3],
    center: [f64; 3],
    axes: [f64; 3],
    nelements: u64,
) -> String {
    let mut rows: Vec<Value> = points
        .iter()
        .map(|p| json!([p[0], p[1], p[2], 0.0, null, null, null, 0.0]))
        .collect();
    rows.extend(
        normals
            .iter()
            .map(|p| json!([p[0], p[1], p[2], null, normal[0], normal[1], normal[2], 0.0])),
    );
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
            "fault_dip": 90,
            "fault_dip_anisotropy": 0.0,
            "fault_trace_anisotropy": 0.0,
            "fault_normal_vector": normal,
            "fault_slip_vector": [0.0, 0.0, -1.0],
            "force_mesh_geometry": false,
            "major_axis": axes[0],
            "minor_axis": axes[1],
            "intermediate_axis": axes[2],
            "interpolatortype": "FDI",
            "points": false,
            "nelements": nelements,
            "tol": 1e-10,
            "solver_kwargs": {"rtol": 1e-12},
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

/// The main fault M: the plane x = 500, displacement 50, slip (0, 0, -1).
fn fault_m() -> String {
    let mut points = Vec::new();
    for y in XY {
        for z in [100.0, 175.0, 250.0, 325.0, 400.0] {
            points.push([500.0, y, z]);
        }
    }
    let normals: Vec<[f64; 3]> = points.iter().step_by(5).copied().collect();
    fault_entry(
        "M",
        50.0,
        &points,
        &normals,
        [1.0, 0.0, 0.0],
        FAULT_CENTRE,
        [1000.0, 400.0, 1000.0],
        1000,
    )
}

/// The splay fault S: the plane at 60 degrees to M, through (500, 380, 250), displacement 20.
/// The 45 data points are at 75 to 675 along the strike and at -150 to 150 in height.
fn fault_s() -> String {
    fault_s_at(
        "S",
        [500.0, 380.0, 250.0],
        [0.5, 3.0_f64.sqrt() / 2.0, 0.0],
        [3.0_f64.sqrt() / 2.0, -0.5, 0.0],
        true,
    )
}

/// A splay-type fault `name` through `p0`, with the strike and the normal given. It has 45 data
/// points at 75 to 675 along the strike and at -150 to 150 in height. With `surface` false,
/// the points are normal rows only: the fault has no value-0 row.
fn fault_s_at(
    name: &str,
    p0: [f64; 3],
    strike: [f64; 3],
    normal: [f64; 3],
    surface: bool,
) -> String {
    let mut points = Vec::new();
    for t in (75..700).step_by(75) {
        for dz in [-150.0, -75.0, 0.0, 75.0, 150.0] {
            points.push([
                p0[0] + t as f64 * strike[0],
                p0[1] + t as f64 * strike[1],
                p0[2] + dz,
            ]);
        }
    }
    let center = [p0[0] + 400.0 * strike[0], p0[1] + 400.0 * strike[1], p0[2]];
    let values: &[[f64; 3]] = if surface { &points } else { &[] };
    fault_entry(
        name,
        20.0,
        values,
        &points,
        normal,
        center,
        [800.0, 200.0, 1000.0],
        10000,
    )
}

/// The JSON text of a foliation with the faults `faults`. `rows` are (x, y, z, value) rows.
/// One normal row (0, 0, 1) is added.
fn foliation(name: &str, faults: &[&str], rows: &[[f64; 4]]) -> String {
    let mut data: Vec<Value> = rows
        .iter()
        .map(|r| json!([r[0], r[1], r[2], r[3], null, null, null]))
        .collect();
    data.push(json!([100.0, 100.0, 250.0, null, 0, 0, 1]));
    json!({
        "kind": "foliation",
        "name": name,
        "faults": faults,
        "settings": {
            "nelements": 1000,
            "interpolatortype": "FDI",
            "tol": 1e-10,
            "solver_kwargs": {"rtol": 1e-12},
        },
        "data_source": {
            "kind": "inline",
            "dataframe": {
                "columns": ["X", "Y", "Z", "val", "vx", "vy", "vz"],
                "data": data,
            },
        },
    })
    .to_string()
}

/// The foliation F with the faults S and M. The value is z + 100 on the layers z = 150, 250
/// and 350, west of M.
fn foliation_f() -> String {
    let mut rows = Vec::new();
    for z in [150.0, 250.0, 350.0] {
        for x in [50.0, 150.0, 250.0, 350.0, 450.0] {
            for y in XY {
                rows.push([x, y, z, z + 100.0]);
            }
        }
    }
    foliation("F", &["S", "M"], &rows)
}

/// The foliation G: flat layers, no fault.
fn foliation_g() -> String {
    let mut rows = Vec::new();
    for z in [150.0, 250.0, 350.0] {
        for x in [100.0, 300.0, 500.0, 700.0, 900.0] {
            rows.push([x, 800.0, z, z]);
        }
    }
    foliation("G", &[], &rows)
}

/// The recipe text of the splay model: the faults M and S, the foliations F and G, and the
/// features `others`. `m_keys`, `s_keys` and `f_keys` are more keys of the entries of M, S
/// and F (JSON objects). S has `splays: ["M"]` before the more keys. The history has M, then S.
fn splay_with(m_keys: Value, s_keys: Value, f_keys: Value, others: &[String]) -> String {
    splay_features(fault_s(), m_keys, s_keys, f_keys, others, &["M", "S"])
}

/// As `splay_with`, with the entry `s_entry` of S and the fault events of `history` (names).
fn splay_features(
    s_entry: String,
    m_keys: Value,
    s_keys: Value,
    f_keys: Value,
    others: &[String],
    history: &[&str],
) -> String {
    let s_keys = {
        let mut keys = json!({"splays": ["M"]});
        for (key, item) in s_keys.as_object().expect("keys") {
            keys[key] = item.clone();
        }
        keys
    };
    let mut features = vec![
        with_keys(fault_m(), m_keys),
        with_keys(s_entry, s_keys),
        with_keys(foliation_f(), f_keys),
        foliation_g(),
    ];
    features.extend(others.iter().cloned());
    let mut root: Value = serde_json::from_str(&recipe_text_raw(&features)).expect("recipe text");
    root["model"]["bounding_box"]["maximum"] = json!([1000, 1000, 500]);
    root["model"]["history"] = Value::Array(
        history
            .iter()
            .map(|name| json!({"kind": "fault", "feature": name, "acts_on": []}))
            .collect(),
    );
    root.to_string()
}

/// The recipe text of the splay model with no more keys.
fn splay() -> String {
    splay_with(json!({}), json!({}), json!({}), &[])
}

/// A third fault E, the plane x = 200, with no displacement.
fn fault_e() -> String {
    let mut points = Vec::new();
    for y in XY {
        for z in [150.0, 250.0, 350.0] {
            points.push([200.0, y, z]);
        }
    }
    fault_entry(
        "E",
        0.0,
        &points,
        &points[..1],
        [1.0, 0.0, 0.0],
        [200.0, 500.0, 250.0],
        [1200.0, 200.0, 1000.0],
        1000,
    )
}

#[test]
fn s1_a_splay_blocks_no_fault() {
    let mut engine = engine(&splay());
    let report = engine.update().expect("the update");
    assert!(
        report.not_built_events.is_empty(),
        "not built: {:?}",
        report.not_built_events
    );
    assert!(report.blocked.is_empty(), "blocked: {:?}", report.blocked);
    for name in ["S", "M"] {
        engine
            .fault_instructions(name)
            .unwrap_or_else(|e| panic!("fault {name}: {e:?}"));
    }
}

#[test]
fn s1_a_blocked_main_fault_blocks_the_splay() {
    let text = splay_with(
        json!({"regions": [{"kind": "positive", "feature": "Efr"}]}),
        json!({}),
        json!({}),
        &[
            fault_e(),
            r#"{"kind":"fold_frame","name":"Efr","regions":[{"kind":"positive","feature":"E"}]}"#
                .to_string(),
        ],
    );
    let mut engine = engine(&text);
    let report = engine.update().expect("the update");
    for name in ["M", "S"] {
        assert!(
            report.not_built_events.contains(&name.to_string()),
            "{name} is not built: {:?}",
            report.not_built_events
        );
        assert!(
            matches!(
                engine.fault_instructions(name),
                Err(ModelError::Blocked { ref features }) if features.contains(&name.to_string())
            ),
            "{name} must be blocked"
        );
    }
    assert!(
        report.blocked.contains(&"F".to_string()),
        "blocked: {:?}",
        report.blocked
    );
    assert!(
        !report.blocked.contains(&"G".to_string()),
        "G has no fault: {:?}",
        report.blocked
    );
    engine
        .evaluate_feature("G", &[300.0, 800.0, 250.0])
        .expect("G is built");
}

/// The data source of a fault with one value row and one normal row. It has no trace length,
/// so the fault has no major axis.
fn one_point_data(point: [f64; 3], normal: [f64; 3]) -> Value {
    json!({
        "kind": "inline",
        "dataframe": {
            "columns": ["X", "Y", "Z", "val", "vx", "vy", "vz", "coord"],
            "data": [
                [point[0], point[1], point[2], 0.0, null, null, null, 0.0],
                [point[0], point[1], point[2], null, normal[0], normal[1], normal[2], 0.0],
            ],
        },
    })
}

#[test]
fn s2_the_splay_entry_has_the_scale_the_weight_and_the_points() {
    let mut engine = engine(&splay());
    engine.update().expect("the update");
    let instructions = engine.fault_instructions("S").expect("instructions of S");
    let equality = &instructions.jobs[0].equality;
    assert_eq!(equality.len(), 1, "one entry: {equality:?}");
    let entry = &equality[0];
    assert_eq!(entry.host_name, "M");
    // The history has M first, so M is the first fault of the chain.
    assert_eq!(entry.host, 0);
    assert_eq!(entry.scale, 1000.0 / 800.0);
    assert_eq!(entry.weight, 100.0);
    // The value-0 data points of S, in row order. The geometry adds no value-0 row.
    let expected: Vec<[f64; 3]> = {
        let value: Value = serde_json::from_str(&fault_s()).expect("entry");
        let rows = value["data_source"]["dataframe"]["data"]
            .as_array()
            .expect("rows");
        rows.iter()
            .filter(|r| r[3] == json!(0.0))
            .map(|r| [0, 1, 2].map(|i| r[i].as_f64().expect("number")))
            .collect()
    };
    assert_eq!(expected.len(), 45);
    assert_eq!(entry.surface_points.len(), 45);
    for (got, want) in entry.surface_points.iter().zip(&expected) {
        for i in 0..3 {
            assert!((got[i] - want[i]).abs() < 1e-9, "{got:?} against {want:?}");
        }
    }
    assert!(instructions.jobs[1].equality.is_empty());
    assert!(instructions.jobs[2].equality.is_empty());
    // The instructions are read from the built chain. This call needs no solve.
    engine.fault_instructions("S").expect("a second read");
}

#[test]
fn s2_no_major_axis_is_an_error() {
    let m_point = one_point_data([500.0, 500.0, 250.0], [1.0, 0.0, 0.0]);
    let s_point = one_point_data([500.0, 380.0, 250.0], [3.0_f64.sqrt() / 2.0, -0.5, 0.0]);
    let cases = [
        (
            "M",
            json!({"major_axis": null, "data_source": m_point}),
            json!({}),
        ),
        (
            "S",
            json!({}),
            json!({"major_axis": null, "data_source": s_point}),
        ),
    ];
    for (which, m_keys, s_keys) in cases {
        // The settings keys are in "settings", so the keys of the entry are merged by hand.
        let mut text: Value =
            serde_json::from_str(&splay_with(json!({}), json!({}), json!({}), &[])).expect("text");
        for feature in text["model"]["features"].as_array_mut().expect("features") {
            let keys = match feature["name"].as_str() {
                Some("M") => &m_keys,
                Some("S") => &s_keys,
                _ => continue,
            };
            for (key, item) in keys.as_object().expect("keys") {
                if key == "data_source" {
                    feature[key] = item.clone();
                } else {
                    feature["settings"][key] = item.clone();
                }
            }
        }
        let mut engine = engine(&text.to_string());
        let error = engine.update().expect_err(&format!("{which} has no axis"));
        let ModelError::Instructions { reason, feature } = &error else {
            panic!("{which}: not an Instructions error: {error:?}");
        };
        let all = format!("{feature} {reason}");
        for word in ["S", "M", "major axis"] {
            assert!(all.contains(word), "{which}: no {word:?} in {all:?}");
        }
    }
}

#[test]
fn s2_a_stale_main_fault_gives_not_built() {
    let mut engine = engine(&splay());
    engine.update().expect("the update");
    engine
        .edit(Edit::Data {
            target: DataTarget::Feature("M".to_string()),
            rows: RowEdit::Set {
                row: 0,
                column: "Y".to_string(),
                value: CellValue::Float(120.0),
            },
        })
        .expect("the edit");
    match engine.fault_instructions("S") {
        Err(ModelError::Instructions { reason, .. }) => {
            assert!(
                reason.contains("fault M is not built; call update"),
                "reason: {reason}"
            );
        }
        other => panic!("expected Instructions, got {other:?}"),
    }
}

// ---- Stage S3: the build, the region, the warning, the count and the mesh methods ----

/// The text of the warning of a splay with no region (FR-005).
const NO_REGION: &str = "Not adding splay, cannot identify splay overlap region for S and M";

/// The scale of the splay entry: the major axis of M over the major axis of S.
const SCALE: f64 = 1000.0 / 800.0;

/// The tolerance of SC-009: 1e-3 of the displacement scale 1000.
const SC009: f64 = 1e-3 * 1000.0;

/// The text of `entry` with the setting `key` in "settings" changed to `value`.
fn with_setting(entry: String, key: &str, value: Value) -> String {
    let mut root: Value = serde_json::from_str(&entry).expect("entry");
    root["settings"][key] = value;
    root.to_string()
}

/// The text of `entry` with the method `method` ("FDI", "PLI" or "P2") and `nelements`.
fn with_method(entry: String, method: &str, nelements: u64) -> String {
    let entry = with_setting(entry, "interpolatortype", json!(method));
    with_setting(entry, "nelements", json!(nelements))
}

/// The warnings of the update and of each solve of the report.
fn all_warnings(report: &loop_model_core::api::UpdateReport) -> Vec<String> {
    let mut all = report.warnings.clone();
    for solve in &report.reports {
        for warning in &solve.warnings {
            if !all.contains(warning) {
                all.push(warning.clone());
            }
        }
    }
    all
}

/// Make an engine, update it and give the report.
fn built_with_report(text: &str) -> (Model, loop_model_core::api::UpdateReport) {
    let mut engine = engine(text);
    let report = engine.update().expect("the update");
    (engine, report)
}

/// The recipe text of the splay model with the method `s_method` for S and `m_method` for M.
/// A mesh method has the number of elements that the tests need: S 1500, M 1000.
fn splay_methods(m_method: &str, s_method: &str) -> String {
    let s_entry = with_method(fault_s(), s_method, 1500);
    let text = splay_features(s_entry, json!({}), json!({}), json!({}), &[], &["M", "S"]);
    let mut root: Value = serde_json::from_str(&text).expect("text");
    for feature in root["model"]["features"].as_array_mut().expect("features") {
        if feature["name"] == "M" {
            feature["settings"]["interpolatortype"] = json!(m_method);
        }
    }
    root.to_string()
}

/// 20 points near the surface of M, 30 in x on both sides, at the 5 values of `ys` and at 4
/// heights.
fn near_m(ys: [f64; 5]) -> Vec<[f64; 3]> {
    let mut points = Vec::new();
    for (i, y) in ys.into_iter().enumerate() {
        for (j, z) in [150.0, 200.0, 250.0, 300.0].into_iter().enumerate() {
            let side = if (i + j) % 2 == 0 { -30.0 } else { 30.0 };
            points.push([500.0 + side, y, z]);
        }
    }
    points
}

fn flat(points: &[[f64; 3]]) -> Vec<f64> {
    points.iter().flatten().copied().collect()
}

/// One frame coordinate of a fault at points.
fn frame(engine: &Model, fault: &str, coordinate: usize, points: &[[f64; 3]]) -> Vec<f64> {
    engine
        .evaluate_fault_frame(fault, coordinate, &flat(points))
        .unwrap_or_else(|e| panic!("frame {coordinate} of {fault}: {e:?}"))
}

/// SC-009: S0 is 1.25 times M0 at each point, within 1e-3 of the displacement scale 1000.
#[track_caller]
fn assert_splay_holds(engine: &Model, points: &[[f64; 3]]) {
    let m0 = frame(engine, "M", 0, points);
    let s0 = frame(engine, "S", 0, points);
    for ((p, m), s) in points.iter().zip(&m0).zip(&s0) {
        let difference = (s - SCALE * m).abs();
        assert!(
            difference <= SC009,
            "at {p:?}: S0 = {s}, 1.25 * M0 = {}, difference {difference}",
            SCALE * m
        );
    }
}

/// S as the mirror of S in the plane y = 500: it is on the other side of the junction.
fn fault_s_mirror() -> String {
    fault_s_at(
        "S",
        [500.0, 620.0, 250.0],
        [0.5, -(3.0_f64.sqrt()) / 2.0, 0.0],
        [3.0_f64.sqrt() / 2.0, 0.5, 0.0],
        true,
    )
}

/// The points on the region side of the junction, near M, for the model of `text`. The test
/// checks that each point is on the region side (extent of M against the junction).
fn region_side(engine: &Model, points: &[[f64; 3]]) {
    let instructions = engine.fault_instructions("S").expect("instructions of S");
    let entry = &instructions.jobs[0].equality[0];
    let (junction, low_side) = splay_junction(engine.snapshot(), entry).expect("a junction");
    for (p, e) in points.iter().zip(frame(engine, "M", 2, points)) {
        let inside = if low_side { e < junction } else { e > junction };
        assert!(
            inside,
            "{p:?} is not in the region: extent {e}, junction {junction}, low side {low_side}"
        );
    }
}

#[test]
fn s3_the_built_list_has_m_before_s() {
    // US1 scenario 2.
    let (_, report) = built_with_report(&splay());
    let place = |name: &str| report.built.iter().position(|n| n == name);
    let (m, s) = (place("M").expect("M built"), place("S").expect("S built"));
    assert!(m < s, "built: {:?}", report.built);
}

#[test]
fn s3_s0_is_1_25_m0_on_the_region_side() {
    // US1 scenario 3, SC-009. The 20 points are at y 100 to 300, less than the junction
    // (about y = 445 on M). S0 is 1.25 times M0 there, to 1.0.
    let (engine, report) = built_with_report(&splay());
    assert!(
        report.warnings.is_empty(),
        "warnings: {:?}",
        report.warnings
    );
    let points = near_m([100.0, 150.0, 200.0, 250.0, 300.0]);
    assert_eq!(points.len(), 20);
    region_side(&engine, &points);
    assert_splay_holds(&engine, &points);
}

#[test]
fn s3_the_other_side_of_the_junction_gives_low_side_false() {
    // SC-006. The splay points are the mirror of the points of `splay()` in the plane y = 500.
    // The region is then at y above the junction (about y = 555), so `low_side` is false.
    let text = splay_features(
        fault_s_mirror(),
        json!({}),
        json!({}),
        json!({}),
        &[],
        &["M", "S"],
    );
    let (engine, report) = built_with_report(&text);
    assert!(
        report.warnings.is_empty(),
        "warnings: {:?}",
        report.warnings
    );
    let instructions = engine.fault_instructions("S").expect("instructions of S");
    let entry = &instructions.jobs[0].equality[0];
    let (_, low_side) = splay_junction(engine.snapshot(), entry).expect("a junction");
    assert!(!low_side, "the region is above the junction");
    let points = near_m([700.0, 750.0, 800.0, 850.0, 900.0]);
    region_side(&engine, &points);
    assert_splay_holds(&engine, &points);
}

#[test]
fn s3_a_splay_with_no_value_0_point_gives_one_warning() {
    // US1 scenario 4. S has normal rows only, so the region cannot be found.
    let s_entry = fault_s_at(
        "S",
        [500.0, 380.0, 250.0],
        [0.5, 3.0_f64.sqrt() / 2.0, 0.0],
        [3.0_f64.sqrt() / 2.0, -0.5, 0.0],
        false,
    );
    let text = splay_features(s_entry, json!({}), json!({}), json!({}), &[], &["M", "S"]);
    let (_, report) = built_with_report(&text);
    assert_eq!(all_warnings(&report), vec![NO_REGION.to_string()]);
}

/// The text of the splay model where M abuts a third fault B, the plane y = 200. M keeps the
/// side y above 200, so M0 is NaN at y below 200 while the extent of M stays a number there.
/// The history has B, M, then S. (A cut by a foliation gives NaN for all 3 members of M, so
/// the region test is false there and nothing is dropped.)
fn abut_splay() -> String {
    let mut points = Vec::new();
    for x in XY {
        for z in [150.0, 250.0, 350.0] {
            points.push([x, 200.0, z]);
        }
    }
    let b_entry = fault_entry(
        "B",
        10.0,
        &points,
        &points[..1],
        [0.0, 1.0, 0.0],
        [500.0, 200.0, 250.0],
        [1200.0, 200.0, 1000.0],
        1000,
    );
    splay_features(
        fault_s(),
        json!({"abuts": [{"fault": "B", "side": 1}]}),
        json!({}),
        json!({}),
        &[b_entry],
        &["B", "M", "S"],
    )
}

#[test]
fn s3_the_count_of_region_nodes_with_no_m_value_is_dropped() {
    // US1 scenario 5, FR-006. M0 is NaN at y below 200. The solve of S__0 drops the region nodes
    // where M0 is NaN, and its report has their count.
    let (engine, report) = built_with_report(&abut_splay());
    // `build_seconds` and `reports` have the same order: one entry for each solved job.
    let place = report
        .build_seconds
        .iter()
        .position(|(name, _)| name == "S__0")
        .expect("the job S__0");
    let solve = &report.reports[place];
    // The expected count: the nodes of the grid of S0 in the region where M0 is NaN.
    let instructions = engine.fault_instructions("S").expect("instructions of S");
    let entry = &instructions.jobs[0].equality[0];
    let (junction, low_side) = splay_junction(engine.snapshot(), entry).expect("a junction");
    let field = &engine.snapshot().chain.faults[2].frame[0];
    let SupportField::Grid(grid) = field else {
        panic!("S0 of an FDI fault is a grid field");
    };
    let mut points = Vec::new();
    for flat in 0..grid.grid.n_nodes() {
        let (i, j, k) = grid.grid.node_ijk(flat);
        let local = [
            grid.grid.origin[0] + i as f64 * grid.grid.step_vector[0],
            grid.grid.origin[1] + j as f64 * grid.grid.step_vector[1],
            grid.grid.origin[2] + k as f64 * grid.grid.step_vector[2],
        ];
        points.push(grid.frame.as_ref().map_or(local, |f| f.to_world(local)));
    }
    let extent = frame(&engine, "M", 2, &points);
    let host = frame(&engine, "M", 0, &points);
    let expected = extent
        .iter()
        .zip(&host)
        .filter(|(e, m)| {
            m.is_nan()
                && if low_side {
                    **e < junction
                } else {
                    **e > junction
                }
        })
        .count();
    assert!(expected > 0, "the abut must give NaN nodes in the region");
    let dropped: Vec<_> = solve
        .dropped
        .iter()
        .filter(|d| d.constraint == loop_common_core::report::DroppedKind::Equality)
        .collect();
    assert_eq!(dropped.len(), 1, "dropped: {:?}", solve.dropped);
    assert!(dropped[0].count > 0);
    assert_eq!(dropped[0].count, expected);
}

/// The horizon 250 of F at (x, y): the depth where F is 250. Copied from the test of spec 023.
fn horizon_depth(engine: &Model, value: f64, x: f64, y: f64) -> f64 {
    let at = |zs: &[f64]| -> Vec<f64> {
        let flat: Vec<f64> = zs.iter().flat_map(|&z| [x, y, z]).collect();
        engine.evaluate_feature("F", &flat).expect("F")
    };
    let zs: Vec<f64> = (0..=200).map(|i| 2.5 * i as f64).collect();
    let f: Vec<f64> = at(&zs).iter().map(|v| v - value).collect();
    for i in 0..200 {
        if f[i].is_nan() || f[i + 1].is_nan() {
            continue;
        }
        if f[i] == 0.0 {
            return zs[i];
        }
        if f[i] * f[i + 1] < 0.0 {
            let (mut lo, mut hi, mut flo) = (zs[i], zs[i + 1], f[i]);
            while hi - lo > 1e-6 {
                let mid = 0.5 * (lo + hi);
                let fm = at(&[mid])[0] - value;
                if fm * flo <= 0.0 {
                    hi = mid;
                } else {
                    lo = mid;
                    flo = fm;
                }
            }
            return 0.5 * (lo + hi);
        }
    }
    f64::NAN
}

/// The horizon 250 of F is at the stated depth at 4 places, within 5. F is z + 100 west of M,
/// so the horizon 250 is at z = 150 where no fault moves. The positive side of a fault shows
/// the horizon higher by the displacement (the restore adds the slip vector (0, 0, -1) to
/// the point): by 50 for M and by 20 for S. S crosses y = 700 at x = 685. The depths are
/// 150, 150 + 50, 150 + 50 + 20 and 150.
fn assert_horizons(engine: &Model) {
    for (label, x, y, expected) in [
        ("west of M and S", 300.0, 700.0, 150.0),
        ("east of M, west of S", 600.0, 700.0, 200.0),
        ("east of M and S", 850.0, 700.0, 220.0),
        ("south, west of M", 300.0, 100.0, 150.0),
    ] {
        let depth = horizon_depth(engine, 250.0, x, y);
        assert!(
            (depth - expected).abs() <= 5.0,
            "{label}: the depth of 250 at ({x}, {y}) is {depth}, expected {expected}"
        );
    }
}

/// US2: the restore order of F is S, M; the displacement of all faults is the sum.
fn check_foliation(method: &str, nelements: u64) {
    let f_keys = json!({"settings": {
        "nelements": nelements,
        "interpolatortype": method,
        "tol": 1e-10,
        "solver_kwargs": {"rtol": 1e-12},
    }});
    let (engine, report) = built_with_report(&splay_with(json!({}), json!({}), f_keys, &[]));
    assert!(
        report.warnings.is_empty(),
        "warnings: {:?}",
        report.warnings
    );
    let chain = &engine.snapshot().chain;
    let order = &engine
        .snapshot()
        .features
        .iter()
        .flatten()
        .find(|f| f.name == "F")
        .expect("F")
        .order;
    // The chain has M (0) and S (1): the restore order of F is S, then M.
    assert_eq!(chain.faults.len(), 2);
    assert_eq!(order, &vec![1, 0]);
    let points = [
        [300.0, 700.0, 250.0],
        [600.0, 700.0, 250.0],
        [850.0, 700.0, 250.0],
        [300.0, 100.0, 250.0],
    ];
    let all = engine.evaluate_displacement(&flat(&points)).expect("sum");
    let s = engine
        .evaluate_fault_displacement("S", &flat(&points))
        .expect("S");
    let m = engine
        .evaluate_fault_displacement("M", &flat(&points))
        .expect("M");
    for i in 0..4 {
        assert!(
            (all[i] - (s[i] + m[i])).abs() < 1e-9,
            "point {i}: {} against {} + {}",
            all[i],
            s[i],
            m[i]
        );
    }
    assert_horizons(&engine);
}

#[test]
fn s3_foliation_fdi_has_the_restore_order_and_the_horizons() {
    check_foliation("FDI", 1000);
}

#[test]
fn s3_foliation_pli_has_the_restore_order_and_the_horizons() {
    check_foliation("PLI", 1000);
}

#[test]
#[ignore = "P2 mesh fault solves parked; see the P2 speed spec"]
fn s3_foliation_p2_has_the_restore_order_and_the_horizons() {
    check_foliation("P2", 1000);
}

/// US4: a splay with the methods `s_method` for S and `m_method` for M. No warning, and SC-009.
fn check_methods(m_method: &str, s_method: &str) {
    let (engine, report) = built_with_report(&splay_methods(m_method, s_method));
    assert!(
        report.warnings.is_empty(),
        "warnings: {:?}",
        report.warnings
    );
    assert_splay_holds(&engine, &near_m([100.0, 150.0, 200.0, 250.0, 300.0]));
}

#[test]
fn s3_s_pli_and_m_fdi_hold_the_splay() {
    check_methods("FDI", "PLI");
}

#[test]
#[ignore = "P2 mesh fault solves parked; see the P2 speed spec"]
fn s3_s_p2_and_m_pli_hold_the_splay() {
    check_methods("PLI", "P2");
}

#[test]
#[ignore = "P2 mesh fault solves parked; see the P2 speed spec"]
fn s3_s_fdi_and_m_p2_hold_the_splay() {
    check_methods("P2", "FDI");
}

#[test]
fn s3_a_splay_from_2_main_faults_has_2_entries() {
    // The history has M, E, then S. S splays from M and from E.
    let text = splay_features(
        fault_s(),
        json!({}),
        json!({"splays": ["M", "E"]}),
        json!({}),
        &[fault_e()],
        &["M", "E", "S"],
    );
    let (engine, _) = built_with_report(&text);
    let instructions = engine.fault_instructions("S").expect("instructions of S");
    let entries = &instructions.jobs[0].equality;
    let names: Vec<&str> = entries.iter().map(|e| e.host_name.as_str()).collect();
    assert_eq!(names, ["M", "E"]);
    assert_eq!(entries[0].host, 0);
    assert_eq!(entries[1].host, 1);
}

#[test]
fn s3_a_splay_that_abuts_its_main_fault_keeps_the_mask_and_the_splay() {
    // S abuts M on the positive side (x above 500) and splays from M. S0 is NaN west of M.
    // The points near M on the kept side hold SC-009.
    let text = splay_with(
        json!({}),
        json!({"abuts": [{"fault": "M", "side": 1}]}),
        json!({}),
        &[],
    );
    let (engine, _) = built_with_report(&text);
    let other = frame(&engine, "S", 0, &[[300.0, 500.0, 250.0]]);
    assert!(other[0].is_nan(), "S0 west of M: {other:?}");
    let kept: Vec<[f64; 3]> = near_m([100.0, 150.0, 200.0, 250.0, 300.0])
        .into_iter()
        .map(|p| [530.0, p[1], p[2]])
        .collect();
    assert_splay_holds(&engine, &kept);
}

#[test]
fn s3_a_splay_of_a_splay_is_built_after_its_main_fault() {
    // T splays from S, and S splays from M. The build order is M, S, T.
    let t_entry = fault_s_at(
        "T",
        [500.0, 620.0, 250.0],
        [0.5, -(3.0_f64.sqrt()) / 2.0, 0.0],
        [3.0_f64.sqrt() / 2.0, 0.5, 0.0],
        true,
    );
    let t_entry = with_keys(t_entry, json!({"splays": ["S"]}));
    let text = splay_features(
        fault_s(),
        json!({}),
        json!({}),
        json!({}),
        &[t_entry],
        &["M", "S", "T"],
    );
    let (_, report) = built_with_report(&text);
    let place = |name: &str| report.built.iter().position(|n| n == name).expect(name);
    assert!(place("M") < place("S"), "built: {:?}", report.built);
    assert!(place("S") < place("T"), "built: {:?}", report.built);
}

#[test]
fn s3_a_displaced_splay_keeps_its_surface_points_as_given() {
    // OP1: a third fault C displaces S. The surface points are the value-0 rows of S, not
    // restored. C is the plane y = 200 with displacement 30.
    let mut points = Vec::new();
    for x in XY {
        for z in [150.0, 250.0, 350.0] {
            points.push([x, 200.0, z]);
        }
    }
    let c_entry = fault_entry(
        "C",
        30.0,
        &points,
        &points[..1],
        [0.0, 1.0, 0.0],
        [500.0, 200.0, 250.0],
        [1200.0, 200.0, 1000.0],
        1000,
    );
    let text = splay_features(
        fault_s(),
        json!({}),
        json!({"faults": ["C"]}),
        json!({}),
        &[c_entry],
        &["M", "S", "C"],
    );
    let (engine, _) = built_with_report(&text);
    let instructions = engine.fault_instructions("S").expect("instructions of S");
    let entry = &instructions.jobs[0].equality[0];
    let given: Vec<[f64; 3]> = {
        let value: Value = serde_json::from_str(&fault_s()).expect("entry");
        value["data_source"]["dataframe"]["data"]
            .as_array()
            .expect("rows")
            .iter()
            .filter(|r| r[3] == json!(0.0))
            .map(|r| [0, 1, 2].map(|i| r[i].as_f64().expect("number")))
            .collect()
    };
    assert_eq!(entry.surface_points.len(), given.len());
    for (got, want) in entry.surface_points.iter().zip(&given) {
        for i in 0..3 {
            assert!((got[i] - want[i]).abs() < 1e-9, "{got:?} against {want:?}");
        }
    }
}

#[test]
fn s3_a_failed_solve_of_s_names_s_and_undoes_the_edits() {
    // A solver setting that stops S after 1 iteration. The error names S__0 and the model
    // goes back to the last good state.
    let mut engine = engine(&splay());
    engine.update().expect("the update");
    let probes = near_m([100.0, 150.0, 200.0, 250.0, 300.0]);
    let bits = |engine: &Model| -> Vec<u64> {
        let mut all = frame(engine, "M", 0, &probes);
        all.extend(frame(engine, "S", 0, &probes));
        all.extend(
            engine
                .evaluate_feature("F", &flat(&probes))
                .expect("F values"),
        );
        all.iter().map(|v| v.to_bits()).collect()
    };
    let before = bits(&engine);
    let definition = engine.definition().clone();
    engine
        .edit(Edit::Data {
            target: DataTarget::Feature("M".to_string()),
            rows: RowEdit::Set {
                row: 0,
                column: "Y".to_string(),
                value: CellValue::Float(120.0),
            },
        })
        .expect("the data edit");
    engine
        .edit(Edit::Setting {
            feature: "S".to_string(),
            block: loop_model_core::SettingsBlock::Main,
            key: "solver_kwargs".to_string(),
            value: Some(json!({"maxiter": 1})),
        })
        .expect("the setting edit");
    match engine.update() {
        Err(ModelError::NoConvergence { feature }) => assert_eq!(feature, "S__0"),
        other => panic!("NoConvergence is expected, found {:?}", other.map(|_| ())),
    }
    assert!(
        *engine.definition() == definition,
        "the edits are not undone"
    );
    assert!(engine.stale().is_empty(), "stale: {:?}", engine.stale());
    assert_eq!(bits(&engine), before);
}

// ---- Stage S4: the edits of a model with a splay and the solved features (FR-009, SC-005) ----

/// The effects of the edits on the names, in build order, and the names that the update built.
type Edited = (Vec<(String, Effect)>, Vec<String>);

/// Update a fresh splay model, make the edits, and give the impact and the built names.
fn edited(edits: Vec<Edit>) -> Edited {
    let mut engine = engine(&splay());
    engine.update().expect("the first update");
    let mut features = Vec::new();
    for edit in edits {
        features = engine.edit(edit).expect("the edit").features;
    }
    let report = engine.update().expect("the update");
    (features, report.built)
}

/// Check that the impact has exactly the features `expected`, in this order, and that the
/// update built exactly the features `built`. G is in no impact.
fn check_edited(result: Edited, expected: &[(&str, Effect)], built: &[&str]) {
    let (features, built_names) = result;
    let expected: Vec<(String, Effect)> = expected
        .iter()
        .map(|(name, effect)| (name.to_string(), effect.clone()))
        .collect();
    assert_eq!(features, expected);
    assert!(features.iter().all(|(name, _)| name != "G"));
    let built: Vec<String> = built.iter().map(|name| name.to_string()).collect();
    assert_eq!(built_names, built);
}

/// The edit of the value of the first row of the table of `feature`.
fn row_edit(feature: &str, column: &str, value: f64) -> Edit {
    Edit::Data {
        target: DataTarget::Feature(feature.to_string()),
        rows: RowEdit::Set {
            row: 0,
            column: column.to_string(),
            value: CellValue::Float(value),
        },
    }
}

/// The impact of an edit of M that changes the solve of M: M, S and F need a new solve.
fn all_new_solve() -> [(&'static str, Effect); 3] {
    [
        ("M", Effect::NewSolve),
        ("S", Effect::NewSolve),
        ("F", Effect::NewSolve),
    ]
}

#[test]
fn s4_data_of_m_solves_m_s_and_f() {
    check_edited(
        edited(vec![row_edit("M", "Y", 120.0)]),
        &all_new_solve(),
        &["M", "S", "F"],
    );
}

#[test]
fn s4_a_setting_of_m_solves_m_s_and_f() {
    let edit = Edit::Setting {
        feature: "M".to_string(),
        block: SettingsBlock::Main,
        key: "tol".to_string(),
        value: Some(json!(1e-9)),
    };
    check_edited(edited(vec![edit]), &all_new_solve(), &["M", "S", "F"]);
}

#[test]
fn s4_a_geometry_update_of_m_solves_m_s_and_f() {
    let updates = json!([{"fault_centre": [500.0, 500.0, 260.0]}]);
    let edit = Edit::GeometryUpdates {
        fault: "M".to_string(),
        updates: Some(serde_json::from_value(updates).expect("updates")),
    };
    check_edited(edited(vec![edit]), &all_new_solve(), &["M", "S", "F"]);
}

#[test]
fn s4_a_cut_of_m_changes_only_the_extent_of_m() {
    // The history has the unit b1, an erode contact, the faults M and S, and the unit c1.
    // The contact is older than both faults, so it does not cut them. The edit moves the
    // contact between M and S: the contact cuts M, and only the extent of M changes.
    let text = splay_with(json!({}), json!({}), json!({}), &[]);
    let mut root: Value = serde_json::from_str(&text).expect("recipe text");
    let mut rows = Vec::new();
    for unit in ["b1", "c1"] {
        for (x, y, z) in [
            (100.0, 100.0, 100.0),
            (500.0, 500.0, 300.0),
            (900.0, 900.0, 450.0),
        ] {
            rows.push(json!([unit, "value", x, y, z, z, null, null, null]));
            rows.push(json!([unit, "orientation", x, y, z, null, 0, 0, 1]));
        }
    }
    root["model"]["data_source"] = json!({"kind": "inline", "dataframe": {
        "columns": ["unit", "kind", "X", "Y", "Z", "val", "vx", "vy", "vz"],
        "data": rows,
    }});
    let history = root["model"]["history"].as_array_mut().expect("history");
    history.insert(
        0,
        json!({"kind": "unconformity", "name": "contact", "type": "erode"}),
    );
    history.insert(
        0,
        json!({"kind": "unit", "name": "b1", "id": 1, "thickness": 300.0,
        "group": {"name": "base", "settings": {"nelements": 1000}, "mode": "values",
                  "base_value": 0.0}}),
    );
    history.push(
        json!({"kind": "unit", "name": "c1", "id": 2, "thickness": 100.0,
        "group": {"name": "cover", "settings": {"nelements": 1000}, "mode": "values",
                  "base_value": 500.0}}),
    );
    let mut engine = engine(&root.to_string());
    let first = engine.update().expect("the first update");
    assert!(first.blocked.is_empty(), "blocked: {:?}", first.blocked);
    assert!(
        first.not_built_events.is_empty(),
        "not built: {:?}",
        first.not_built_events
    );
    for name in ["M", "S"] {
        assert!(
            first.built.iter().any(|n| n == name),
            "built: {:?}",
            first.built
        );
    }
    let impact = engine
        .edit(Edit::History(HistoryEdit::Move {
            name: "contact".to_string(),
            index: 2,
        }))
        .expect("the edit");
    let report = engine.update().expect("the update");
    check_edited(
        (impact.features, report.built),
        &[
            ("M", Effect::ExtentOnly),
            ("S", Effect::NewSolve),
            ("F", Effect::NewSolve),
        ],
        &["S", "F"],
    );
}

/// The impact of an edit of the displacement, the profile or the steps of M.
fn displacement_impact() -> [(&'static str, Effect); 2] {
    [("M", Effect::ExtentOnly), ("F", Effect::NewSolve)]
}

#[test]
fn s4_the_displacement_of_m_does_not_solve_s() {
    let edit = Edit::FaultDisplacement {
        fault: "M".to_string(),
        value: 30.0,
    };
    check_edited(edited(vec![edit]), &displacement_impact(), &["F"]);
}

#[test]
fn s4_the_profile_of_m_does_not_solve_s() {
    let edit = Edit::FaultProfile {
        fault: "M".to_string(),
        profile: Some(Profile::BaseFault(BaseFaultProfile {})),
    };
    check_edited(edited(vec![edit]), &displacement_impact(), &["F"]);
}

#[test]
fn s4_the_steps_of_m_do_not_solve_s() {
    let edit = Edit::FaultSteps {
        fault: "M".to_string(),
        steps: Some(7),
    };
    check_edited(edited(vec![edit]), &displacement_impact(), &["F"]);
}

#[test]
fn s4_data_of_s_solves_s_and_f_only() {
    check_edited(
        edited(vec![row_edit("S", "Z", 105.0)]),
        &[("S", Effect::NewSolve), ("F", Effect::NewSolve)],
        &["S", "F"],
    );
}

#[test]
fn s4_a_setting_of_s_solves_s_and_f_only() {
    let edit = Edit::Setting {
        feature: "S".to_string(),
        block: SettingsBlock::Main,
        key: "tol".to_string(),
        value: Some(json!(1e-9)),
    };
    check_edited(
        edited(vec![edit]),
        &[("S", Effect::NewSolve), ("F", Effect::NewSolve)],
        &["S", "F"],
    );
}

#[test]
fn s4_a_removed_and_added_splay_relationship_solves_s_and_f() {
    let relationship = Relationship::Splay {
        target: "S".to_string(),
        host: "M".to_string(),
    };
    let expected = [("S", Effect::NewSolve), ("F", Effect::NewSolve)];
    check_edited(
        edited(vec![Edit::RemoveRelationship(relationship.clone())]),
        &expected,
        &["S", "F"],
    );
    // The remove edit and then the add edit: the model is as it was, and S and F solve.
    let mut engine = engine(&splay());
    engine.update().expect("the first update");
    engine
        .edit(Edit::RemoveRelationship(relationship.clone()))
        .expect("the remove edit");
    let impact = engine
        .edit(Edit::AddRelationship(relationship))
        .expect("the add edit");
    let expected: Vec<(String, Effect)> = expected
        .iter()
        .map(|(name, effect)| (name.to_string(), effect.clone()))
        .collect();
    assert_eq!(impact.features, expected);
    assert_eq!(engine.update().expect("the update").built, ["S", "F"]);
}

// ---- S5: save and load of a model with a splay (FR-011, SC-007, OP5) ----
// These tests need the load of a fault with splays (T015): the first one fails until then.

/// A factory that must not be called.
struct PanicFactory;

impl MethodFactory for PanicFactory {
    fn create(&self, _: &str, _: &SupportSpec) -> Result<Box<dyn Interpolator>, CoreError> {
        panic!("a load of solved fields calls no method factory");
    }
}

/// The folder of one test. The test removes it.
fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("update_splay_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("folder");
    dir
}

/// Load `path` with the fields file and a factory that must not be called.
fn load_fields(path: &Path) -> Model {
    let opts = LoadOptions {
        solved_fields: true,
        threads: 1,
    };
    Model::from_recipe_file(path, Arc::new(PanicFactory), opts).expect("load")
}

/// Check that two lists of values are equal within `tol`. A NaN must be at the same places.
#[track_caller]
fn assert_same_values(what: &str, a: &[f64], b: &[f64], tol: f64) {
    assert_eq!(a.len(), b.len(), "{what}: length");
    for (i, (x, y)) in a.iter().zip(b).enumerate() {
        let same = (x.is_nan() && y.is_nan()) || (x - y).abs() <= tol;
        assert!(same, "{what} at value {i}: {x} and {y}");
    }
}

#[test]
fn s5_a_saved_model_with_a_splay_loads_with_no_solve_and_the_same_values() {
    let mut engine = engine(&splay());
    engine.update().expect("first update");
    let dir = temp_dir("s5_splay");
    let path = dir.join("model.json");
    engine.save_with_fields(&path).expect("save with fields");

    let loaded = load_fields(&path);
    assert!(loaded.stale().is_empty(), "stale: {:?}", loaded.stale());

    let mut points = near_m([100.0, 300.0, 500.0, 700.0, 900.0]);
    points.extend_from_slice(&[[100.0, 500.0, 150.0], [900.0, 500.0, 350.0]]);
    // A point outside the box has NaN values.
    points.push([-500.0, 500.0, 100.0]);
    let flat_points = flat(&points);
    let tol = 1e-8 * 1000.0;

    assert_eq!(
        loaded.evaluate_ids(&flat_points).unwrap(),
        engine.evaluate_ids(&flat_points).unwrap(),
        "unit ids"
    );
    for name in ["F", "G"] {
        let a = engine.evaluate_feature(name, &flat_points).unwrap();
        let b = loaded.evaluate_feature(name, &flat_points).unwrap();
        assert_same_values(name, &a, &b, tol);
    }
    for fault in ["M", "S"] {
        for coordinate in 0..3 {
            let a = frame(&engine, fault, coordinate, &points);
            let b = frame(&loaded, fault, coordinate, &points);
            assert_same_values(&format!("{fault} frame {coordinate}"), &a, &b, tol);
        }
    }
    let a = engine.evaluate_displacement(&flat_points).unwrap();
    let b = loaded.evaluate_displacement(&flat_points).unwrap();
    assert!(a.iter().any(|v| v.abs() > 1.0), "the faults move the model");
    assert_same_values("displacement", &a, &b, tol);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Remove the fields of `fault` from the fields file next to `path`.
fn remove_fields_of(path: &Path, fault: &str) {
    let text = std::fs::read_to_string(path).expect("recipe text");
    let digest = loop_model_core::recipe_digest(&text, true).expect("digest");
    let fields_path = path.with_file_name("model.fields.npz");
    let mut fields = loop_model_core::load_solved_fields(&fields_path, &digest)
        .expect("fields file")
        .fields;
    let count = fields.len();
    let prefix = format!("{fault}__");
    fields.retain(|f| !f.name.starts_with(&prefix));
    assert_eq!(fields.len(), count - 3, "the file has no {prefix}0..2");
    loop_model_core::write_solved_fields(&fields_path, &digest, &fields, &Default::default())
        .expect("write fields");
}

#[test]
fn s5_a_fields_file_without_the_main_fault_leaves_s_and_f_stale() {
    let mut engine = engine(&splay());
    engine.update().expect("first update");
    let dir = temp_dir("s5_missing");
    let path = dir.join("model.json");
    engine.save_with_fields(&path).expect("save with fields");
    remove_fields_of(&path, "M");

    let loaded = load_fields(&path);
    let stale = loaded.stale();
    for name in ["S", "F"] {
        assert!(
            stale.iter().any(|n| n == name),
            "{name} is stale: {stale:?}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}
