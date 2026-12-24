//! Tests of the update that builds a domain fault, with no `JobSource` (spec 026).
//!
//! The box is 0..1000 on each axis. A domain fault is a scalar field. Its model table rows
//! are the rows with the name of the domain fault in the column `feature_name`. It displaces
//! no point. A `cut_by` entry with a domain fault as source crops a feature to one side.
//! The domain fault `D` of the history tests is the plane x = 500. Its positive side has
//! x > 500.

#![cfg(feature = "recipe")]

pub mod common;

use std::sync::Arc;

use common::{recipe_text_raw, with_fault_events};
use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::error::ModelError;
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
    let text = common::v3::scalar_frames(&with_fault_events(text));
    Model::from_recipe_str(&text, true, None, Arc::new(StandardFactory), options()).expect("engine")
}

/// The columns of the model table of the tests.
const COLUMNS: [&str; 10] = [
    "unit",
    "kind",
    "feature_name",
    "X",
    "Y",
    "Z",
    "val",
    "vx",
    "vy",
    "vz",
];

/// The recipe text of `features` with the `history` events and the model table `rows`.
fn recipe(features: &[String], history: Vec<Value>, rows: Vec<Value>) -> String {
    let mut root: Value = serde_json::from_str(&recipe_text_raw(features)).expect("recipe text");
    root["model"]["history"] = Value::Array(history);
    root["model"]["data_source"] = json!({
        "kind": "inline",
        "dataframe": {"columns": COLUMNS, "data": rows},
    });
    root.to_string()
}

/// A model table row of the feature `name`. `value` is a value row. `normal` is a normal row.
fn feature_row(name: &str, p: [f64; 3], value: Option<f64>, normal: Option<[f64; 3]>) -> Value {
    let n = normal.map(|n| n.map(Value::from));
    let n = n.unwrap_or([Value::Null, Value::Null, Value::Null]);
    json!([null, null, name, p[0], p[1], p[2], value, n[0], n[1], n[2]])
}

/// The coordinates of the data points of a plane on the two other axes.
const PLANE: [f64; 3] = [150.0, 500.0, 850.0];

/// The rows of a vertical plane x = `x`: 9 value rows (value 0) and 9 normal rows (1, 0, 0).
fn plane_rows(name: &str, x: f64) -> Vec<Value> {
    let mut rows = Vec::new();
    for y in PLANE {
        for z in PLANE {
            rows.push(feature_row(name, [x, y, z], Some(0.0), None));
            rows.push(feature_row(name, [x, y, z], None, Some([1.0, 0.0, 0.0])));
        }
    }
    rows
}

/// The rows of a field with the value x + 1000 and the normal (1, 0, 0). Each value is at least 1000.
fn ramp_rows(name: &str) -> Vec<Value> {
    let mut rows = Vec::new();
    for x in [100.0, 300.0, 500.0, 700.0, 900.0] {
        for y in [200.0, 500.0, 800.0] {
            for z in [200.0, 500.0, 800.0] {
                rows.push(feature_row(name, [x, y, z], Some(x + 1000.0), None));
                rows.push(feature_row(name, [x, y, z], None, Some([1.0, 0.0, 0.0])));
            }
        }
    }
    rows
}

/// The rows of a flat foliation: the value is z. One normal row (0, 0, 1) is added.
fn flat_rows(name: &str) -> Vec<Value> {
    let mut rows = Vec::new();
    for z in [200.0, 500.0, 800.0] {
        for (x, y) in [
            (100.0, 100.0),
            (900.0, 900.0),
            (100.0, 900.0),
            (900.0, 100.0),
            (500.0, 500.0),
        ] {
            rows.push(feature_row(name, [x, y, z], Some(z), None));
        }
    }
    rows.push(feature_row(
        name,
        [500.0, 500.0, 500.0],
        None,
        Some([0.0, 0.0, 1.0]),
    ));
    rows
}

/// The settings of a domain fault or of a foliation with the method `method`.
fn settings(method: &str) -> Value {
    match method {
        "PLI" => json!({"interpolatortype": "PLI", "nelements": 3000}),
        "P2" => json!({"interpolatortype": "P2", "nelements": 1500}),
        _ => json!({
            "nelements": 1000,
            "interpolatortype": "FDI",
            "tol": 1e-10,
            "solver_kwargs": {"rtol": 1e-12},
        }),
    }
}

/// The text of the entry of a domain fault with more keys. `keys` is a JSON object.
fn domain_fault(name: &str, method: &str, keys: Value) -> String {
    let mut entry = json!({
        "kind": "domain_fault",
        "name": name,
        "settings": settings(method),
    });
    for (key, item) in keys.as_object().expect("keys") {
        entry[key] = item.clone();
    }
    entry.to_string()
}

/// The text of the entry of a foliation with the `cut_by` entries `cuts` and the `faults`.
fn foliation(name: &str, cuts: Value, faults: &[&str]) -> String {
    json!({
        "kind": "foliation",
        "name": name,
        "faults": faults,
        "cut_by": cuts,
        "settings": settings("FDI"),
    })
    .to_string()
}

/// A crop: keep the side of `feature` that is above or below 0.
fn crop(feature: &str, keep: &str) -> Value {
    json!({"feature": feature, "keep": keep, "value": 0.0})
}

/// The text of the entry of a fault: the plane y = 500 with the normal (0, 1, 0).
/// The positive side moves by 50 along the slip vector (0, 0, -1).
fn fault_y500(name: &str) -> String {
    let mut rows: Vec<Value> = Vec::new();
    let mut normals: Vec<Value> = Vec::new();
    for x in [100.0, 300.0, 500.0, 700.0, 900.0] {
        for z in [200.0, 350.0, 500.0, 650.0, 800.0] {
            rows.push(json!([x, 500.0, z, 0.0, null, null, null, 0.0]));
        }
        normals.push(json!([x, 500.0, 500.0, null, 0.0, 1.0, 0.0, 0.0]));
    }
    rows.extend(normals);
    json!({
        "kind": "fault",
        "name": name,
        "displacement": 50.0,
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
            "fault_center": [500.0, 500.0, 500.0],
            "fault_dip": 90,
            "fault_dip_anisotropy": 0.0,
            "fault_trace_anisotropy": 0.0,
            "fault_normal_vector": [0.0, 1.0, 0.0],
            "fault_slip_vector": [0.0, 0.0, -1.0],
            "force_mesh_geometry": false,
            "major_axis": 1000.0,
            "minor_axis": 400.0,
            "intermediate_axis": 1000.0,
            "interpolatortype": "FDI",
            "points": false,
            "nelements": 1000,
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

/// The position of `name` in the list of the built features.
fn position(built: &[String], name: &str) -> usize {
    built
        .iter()
        .position(|n| n == name)
        .unwrap_or_else(|| panic!("{name} is not built: {built:?}"))
}

/// The value of one feature at one point.
fn value(engine: &Model, name: &str, p: [f64; 3]) -> f64 {
    engine.evaluate_feature(name, &p).expect("a value")[0]
}

// ---- the free domain fault (spec 020 OP5) ----

/// A free domain fault `D` with the plane x = 500, and two flat foliations. `F1` keeps the
/// positive side of `D`. `F2` keeps the negative side. The history has no event.
fn free_model(d_rows: Vec<Value>, method: &str) -> String {
    let features = [
        domain_fault("D", method, json!({})),
        foliation("F1", json!([crop("D", "above")]), &[]),
        foliation("F2", json!([crop("D", "below")]), &[]),
    ];
    let mut rows = d_rows;
    rows.extend(flat_rows("F1"));
    rows.extend(flat_rows("F2"));
    recipe(&features, vec![], rows)
}

#[test]
fn s2_a_free_domain_fault_with_crops_builds_before_the_cropped_features() {
    let mut engine = engine(&free_model(plane_rows("D", 500.0), "FDI"));
    let report = engine.update().expect("the update");
    assert!(report.blocked.is_empty(), "blocked: {:?}", report.blocked);
    assert!(
        report.not_built_events.is_empty(),
        "not built: {:?}",
        report.not_built_events
    );
    let d = position(&report.built, "D");
    assert!(d < position(&report.built, "F1"), "{:?}", report.built);
    assert!(d < position(&report.built, "F2"), "{:?}", report.built);
    // The sign of the domain fault: it is at least 0 for x > 500.
    assert!(value(&engine, "D", [800.0, 500.0, 500.0]) > 0.0);
    assert!(value(&engine, "D", [200.0, 500.0, 500.0]) < 0.0);
}

#[test]
fn s2_a_cropped_foliation_has_no_value_on_the_other_side() {
    let mut engine = engine(&free_model(plane_rows("D", 500.0), "FDI"));
    engine.update().expect("the update");
    for (y, z) in [(300.0, 300.0), (500.0, 500.0), (700.0, 650.0)] {
        let east = [800.0, y, z];
        let west = [200.0, y, z];
        assert!(value(&engine, "F1", west).is_nan(), "F1 at {west:?}");
        assert!(
            (value(&engine, "F1", east) - z).abs() < 1e-3,
            "F1 at {east:?}"
        );
        assert!(value(&engine, "F2", east).is_nan(), "F2 at {east:?}");
        assert!(
            (value(&engine, "F2", west) - z).abs() < 1e-3,
            "F2 at {west:?}"
        );
    }
}

#[test]
fn s2_the_domain_fault_displaces_no_point() {
    let mut engine = engine(&free_model(plane_rows("D", 500.0), "FDI"));
    let report = engine.update().expect("the update");
    assert!(
        report.built.contains(&"D".to_string()),
        "{:?}",
        report.built
    );
    let points = [
        800.0, 500.0, 500.0, 200.0, 500.0, 500.0, 500.0, 500.0, 500.0,
    ];
    match engine.evaluate_fault_displacement("D", &points) {
        // A domain fault is not a fault.
        Err(ModelError::UnknownFeature { name }) => assert_eq!(name, "D"),
        Ok(displacement) => assert!(
            displacement.iter().all(|&d| d == 0.0),
            "displacement: {displacement:?}"
        ),
        Err(other) => panic!("unexpected error: {other:?}"),
    }
}

#[test]
fn s2_the_instructions_of_a_domain_fault_are_ok() {
    let mut engine = engine(&free_model(plane_rows("D", 500.0), "FDI"));
    engine.update().expect("the update");
    let job = engine.instructions("D").expect("instructions of D");
    assert_eq!(job.name, "D");
}

#[test]
fn s2_the_faults_and_the_cut_by_of_a_domain_fault_act_as_for_a_foliation() {
    // `D` and the foliation `E` have the same data, the same fault `M` and the same cut.
    // `G` is the flat foliation of the cut: it is kept where its value is above 300.
    // A cut is applied after all the solves, so the build order of `G` is not checked.
    let cut = json!([{"feature": "G", "keep": "above", "value": 300.0}]);
    let keys = json!({"faults": ["M"], "cut_by": cut});
    let features = [
        fault_y500("M"),
        domain_fault("D", "FDI", keys),
        foliation("E", cut.clone(), &["M"]),
        foliation("G", json!([]), &[]),
    ];
    let mut rows = plane_rows("D", 500.0);
    rows.extend(plane_rows("E", 500.0));
    rows.extend(flat_rows("G"));
    let mut engine = engine(&recipe(&features, vec![], rows));
    let report = engine.update().expect("the update");
    assert!(report.blocked.is_empty(), "blocked: {:?}", report.blocked);
    let d = position(&report.built, "D");
    assert!(position(&report.built, "M") < d, "{:?}", report.built);
    let mut points = Vec::new();
    for x in [100.0, 400.0, 700.0] {
        for y in [200.0, 450.0, 550.0, 800.0] {
            for z in [150.0, 250.0, 450.0, 700.0, 900.0] {
                points.extend([x, y, z]);
            }
        }
    }
    let from_d = engine.evaluate_feature("D", &points).expect("D");
    let from_e = engine.evaluate_feature("E", &points).expect("E");
    assert_eq!(from_d.len(), from_e.len());
    for (i, (a, b)) in from_d.iter().zip(&from_e).enumerate() {
        let p = &points[3 * i..3 * i + 3];
        assert_eq!(a.is_nan(), b.is_nan(), "NaN of D and E at {p:?}");
        if !a.is_nan() {
            assert!((a - b).abs() < 1e-6, "D {a} and E {b} at {p:?}");
        }
    }
    assert!(from_d.iter().any(|v| v.is_nan()), "the cut removes points");
    assert!(from_d.iter().any(|v| !v.is_nan()), "the cut keeps points");
}

#[test]
fn s2_a_domain_fault_with_no_data_rows_gives_an_error_that_names_it() {
    let features = [
        domain_fault("cleft", "FDI", json!({})),
        foliation("F1", json!([crop("cleft", "above")]), &[]),
    ];
    let mut engine = engine(&recipe(&features, vec![], flat_rows("F1")));
    let error = engine.update().expect_err("the domain fault has no data");
    let text = format!("{error:?} {error}");
    assert!(text.contains("cleft"), "the error must name it: {text}");
}

#[test]
fn s2_a_free_domain_fault_with_a_zero_surface_outside_the_box_still_builds() {
    // The crossing check of FR-016 is for the domain fault event only.
    let mut engine = engine(&free_model(ramp_rows("D"), "FDI"));
    engine.update().expect("the update");
    assert!(value(&engine, "D", [500.0, 500.0, 500.0]) > 0.0);
}

// ---- the domain fault event ----

/// The box ids of the units. The negative column has the units 1 and 2. The positive column
/// has the units 3 and 4, and the units 5 and 6 if it has two groups.
const N1: i64 = 1;
const N2: i64 = 2;
const P1: i64 = 3;
const P2: i64 = 4;
const P3: i64 = 5;
const P4: i64 = 6;

/// A unit event with the id `id`. `group` is the block of a new group.
fn unit_event(name: &str, id: i64, thickness: Option<f64>, group: Option<(&str, f64)>) -> Value {
    let mut event = json!({"kind": "unit", "name": name, "id": id});
    if let Some(t) = thickness {
        event["thickness"] = json!(t);
    }
    if let Some((group, base)) = group {
        event["group"] = json!({
            "name": group,
            "mode": "values",
            "base_value": base,
            "settings": {"nelements": 1000, "interpolatortype": "FDI"},
        });
    }
    event
}

/// The rows of the unit `name` on the side `east` (x > 500) or on the west side. The value is
/// z, at the heights `zs`. The normal is (0, 0, 1).
fn unit_rows(name: &str, east: bool, zs: [f64; 2]) -> Vec<Value> {
    let xs = if east {
        [550.0, 700.0, 900.0]
    } else {
        [100.0, 300.0, 450.0]
    };
    let mut rows = Vec::new();
    for x in xs {
        for y in PLANE {
            for z in zs {
                rows.push(json!([name, "value", null, x, y, z, z, null, null, null]));
                rows.push(json!([
                    name,
                    "orientation",
                    null,
                    x,
                    y,
                    z,
                    null,
                    0.0,
                    0.0,
                    1.0
                ]));
            }
        }
    }
    rows
}

/// The model of a domain fault event `D`. The negative list has the group `GN` with the units
/// 1 (from z = 100 to 400) and 2 (above). The positive list has the group `GP1` with the
/// units 3 (from z = 150 to 300) and 4 (above). With `two` it has also the unconformity `uc`
/// and the group `GP2` with the units 5 (from z = 600 to 800) and 6 (above). `positive_more`
/// are more features of the positive list: each is a fault. `d_rows` are the rows of `D`.
fn event_model(d_rows: Vec<Value>, method: &str, two: bool, positive_more: &[&str]) -> String {
    let mut history = vec![
        unit_event("n1", N1, Some(300.0), Some(("GN", 100.0))),
        unit_event("n2", N2, None, None),
        unit_event("p1", P1, Some(150.0), Some(("GP1", 150.0))),
        unit_event("p2", P2, None, None),
    ];
    let mut positive = vec!["GP1".to_string()];
    if two {
        history.push(json!({"kind": "unconformity", "name": "uc", "type": "erode"}));
        history.push(unit_event("p3", P3, Some(200.0), Some(("GP2", 600.0))));
        history.push(unit_event("p4", P4, None, None));
        positive.push("uc".to_string());
        positive.push("GP2".to_string());
    }
    let mut features = vec![domain_fault("D", method, json!({}))];
    for fault in positive_more {
        history.push(json!({"kind": "fault", "feature": fault, "acts_on": []}));
        positive.push(fault.to_string());
        features.push(fault_y500(fault));
    }
    history.push(json!({
        "kind": "domain_fault",
        "feature": "D",
        "positive": positive,
        "negative": ["GN"],
    }));
    let mut rows = d_rows;
    rows.extend(unit_rows("n1", false, [200.0, 300.0]));
    rows.extend(unit_rows("n2", false, [500.0, 700.0]));
    rows.extend(unit_rows("p1", true, [200.0, 250.0]));
    rows.extend(unit_rows("p2", true, [350.0, 500.0]));
    if two {
        rows.extend(unit_rows("p3", true, [650.0, 750.0]));
        rows.extend(unit_rows("p4", true, [850.0, 950.0]));
    }
    recipe(&features, history, rows)
}

/// The unit that the plane x = 500 and the layer heights give at (x, z).
fn expected_id(x: f64, z: f64, two: bool, basement: i64) -> i64 {
    if x < 500.0 {
        match z {
            z if z < 100.0 => basement,
            z if z < 400.0 => N1,
            _ => N2,
        }
    } else {
        match z {
            z if z < 150.0 => basement,
            z if z < 300.0 => P1,
            z if !two || z < 600.0 => P2,
            z if z < 800.0 => P3,
            _ => P4,
        }
    }
}

/// True if the point is closer than 1 (1e-3 of the box side) to x = 500 or to a boundary.
fn near_boundary(x: f64, z: f64, two: bool) -> bool {
    let mut heights = vec![100.0, 400.0, 150.0, 300.0];
    if two {
        heights.extend([600.0, 800.0]);
    }
    (x - 500.0).abs() < 1.0 || heights.iter().any(|h| (z - h).abs() < 1.0)
}

/// The id of the basement of the engine.
fn basement_id(engine: &Model) -> i64 {
    engine.history().basement.as_ref().expect("a basement").id
}

/// The regular grid of `n` points on each axis of the box 0..1000, as 3n^3 values.
fn grid(n: usize) -> Vec<f64> {
    let step = 1000.0 / (n - 1) as f64;
    let mut points = Vec::new();
    for i in 0..n {
        for j in 0..n {
            for k in 0..n {
                points.extend([i as f64 * step, j as f64 * step, k as f64 * step]);
            }
        }
    }
    points
}

/// Check the unit ids of the regular 20 x 20 x 20 grid against the rule of the plane and the
/// layer heights, and the ids of points on the zero surface (FR-022).
fn check_unit_ids(engine: &Model, two: bool) {
    let basement = basement_id(engine);
    let allowed: Vec<i64> = if two {
        vec![basement, N1, N2, P1, P2, P3, P4]
    } else {
        vec![basement, N1, N2, P1, P2]
    };
    let points = grid(20);
    let ids = engine.evaluate_ids(&points).expect("the unit ids");
    assert_eq!(ids.len(), points.len() / 3);
    let mut checked = 0;
    let mut seen = Vec::new();
    for (i, id) in ids.iter().enumerate() {
        assert!(
            allowed.contains(id),
            "id {id} at {:?}",
            &points[3 * i..3 * i + 3]
        );
        let (x, z) = (points[3 * i], points[3 * i + 2]);
        if near_boundary(x, z, two) {
            continue;
        }
        checked += 1;
        let want = expected_id(x, z, two, basement);
        assert_eq!(*id, want, "unit at {:?}", &points[3 * i..3 * i + 3]);
        if !seen.contains(id) {
            seen.push(*id);
        }
    }
    assert!(checked > 7000, "only {checked} points are checked");
    for id in &allowed {
        assert!(seen.contains(id), "no checked point has the id {id}");
    }
    // A point on the zero surface of D has the unit of the positive side (FR-022).
    for (y, z) in [(150.0, 220.0), (500.0, 450.0), (850.0, 700.0)] {
        let v = value(engine, "D", [500.0, y, z]);
        let id = engine.evaluate_ids(&[500.0, y, z]).expect("an id")[0];
        let side = if v >= 0.0 { 510.0 } else { 490.0 };
        assert_eq!(
            id,
            expected_id(side, z, two, basement),
            "D = {v} at (500, {y}, {z})"
        );
    }
}

#[test]
fn sc009_the_unit_ids_follow_the_side_of_the_domain_fault() {
    let mut engine = engine(&event_model(plane_rows("D", 500.0), "FDI", true, &[]));
    let report = engine.update().expect("the update");
    assert!(report.blocked.is_empty(), "blocked: {:?}", report.blocked);
    assert!(
        report.not_built_events.is_empty(),
        "not built: {:?}",
        report.not_built_events
    );
    check_unit_ids(&engine, true);
}

#[test]
fn sc010_an_older_fault_of_the_positive_list_has_no_displacement_on_the_negative_side() {
    let mut engine = engine(&event_model(plane_rows("D", 500.0), "FDI", false, &["M"]));
    let report = engine.update().expect("the update");
    assert!(report.blocked.is_empty(), "blocked: {:?}", report.blocked);
    let points = grid(20);
    let mut kept = Vec::new();
    let mut east = Vec::new();
    for p in points.chunks(3) {
        if (p[0] - 500.0).abs() > 1.0 {
            kept.extend_from_slice(p);
        }
        if p[0] > 500.0 {
            east.extend_from_slice(p);
        }
    }
    let displacement = engine
        .evaluate_fault_displacement("M", &kept)
        .expect("the displacement");
    assert_eq!(displacement.len(), kept.len() / 3);
    for (p, d) in kept.chunks(3).zip(&displacement) {
        if p[0] < 500.0 {
            assert_eq!(*d, 0.0, "the displacement at {p:?}");
        }
    }
    // The fault M displaces on the positive side, so the zero above is the crop.
    let on_east = engine
        .evaluate_fault_displacement("M", &east)
        .expect("the displacement");
    assert!(
        on_east.iter().any(|d| d.abs() > 1.0),
        "M displaces no point on the positive side"
    );
}

#[test]
fn s2_a_zero_surface_outside_the_box_gives_the_crossing_error() {
    // All values are at least 1 and the gradient is along x: D has no zero surface in the box.
    let mut engine = engine(&event_model(ramp_rows("D"), "FDI", true, &[]));
    let error = engine
        .update()
        .expect_err("the zero surface is outside the box");
    match &error {
        ModelError::Instructions { feature, .. } => assert_eq!(feature, "D", "{error}"),
        other => panic!("an Instructions error is expected, found {other:?}"),
    }
}

#[test]
fn sc011_a_pli_domain_fault_gives_the_unit_ids_of_each_side() {
    let mut engine = engine(&event_model(plane_rows("D", 500.0), "PLI", false, &[]));
    let report = engine.update().expect("the update");
    assert!(report.blocked.is_empty(), "blocked: {:?}", report.blocked);
    check_unit_ids(&engine, false);
}

#[test]
fn sc011_a_p2_domain_fault_gives_the_unit_ids_of_each_side() {
    let mut engine = engine(&event_model(plane_rows("D", 500.0), "P2", false, &[]));
    let report = engine.update().expect("the update");
    assert!(report.blocked.is_empty(), "blocked: {:?}", report.blocked);
    check_unit_ids(&engine, false);
}

/// The grid of a domain fault has no domain growth, so the setting would do nothing.
#[test]
fn a_domain_buffer_on_a_domain_fault_is_an_error() {
    let mut settings = settings("FDI");
    settings["domain_buffer"] = json!(0);
    let features = [domain_fault("D", "FDI", json!({"settings": settings}))];
    let mut engine = engine(&recipe(&features, vec![], plane_rows("D", 500.0)));
    let error = engine.update().expect_err("not supported");
    let text = format!("{error:?}");
    assert!(text.contains("domain_buffer is not supported"), "{text}");
}
