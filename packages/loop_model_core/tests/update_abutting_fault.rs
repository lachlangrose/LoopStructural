//! Tests of the update that builds a fault with `abuts`, with no `JobSource` (spec 023,
//! stage S3).
//!
//! The box is 0..1000, 0..1000, 0..500. The fault B is the plane x = 500 and has no
//! displacement. The fault A is the plane y = 600 for x from 550 to 950. A abuts B.

#![cfg(feature = "recipe")]

pub mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use common::recipe_text_raw;
use loop_common_core::error::CoreError;
use loop_common_core::factory::{MethodFactory, SupportSpec};
use loop_common_core::interpolator::Interpolator;
use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::error::ModelError;
use loop_model_core::recipe::{AbutEntry, Side};
use loop_model_core::{CellValue, DataTarget, Edit, Effect, Relationship, RowEdit};
use serde_json::{Value, json};

use Effect::{ExtentOnly, NewSolve};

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

/// The text of `entry` with more keys. `keys` is a JSON object.
fn with_keys(entry: String, keys: Value) -> String {
    let mut value: Value = serde_json::from_str(&entry).expect("entry");
    let map = value.as_object_mut().expect("object");
    for (key, item) in keys.as_object().expect("keys") {
        map.insert(key.clone(), item.clone());
    }
    value.to_string()
}

/// The JSON text of a fault with value rows at `points` and 1 normal row at `center`.
/// The side of the positive normal moves by `displacement` along the slip vector. The other
/// side does not move (the profile of Python `Composite(Ones(), Zeros())`).
fn plane_fault(
    name: &str,
    points: &[[f64; 3]],
    center: [f64; 3],
    normal: [f64; 3],
    slip: [f64; 3],
    displacement: f64,
) -> String {
    let mut rows: Vec<Value> = points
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
            "fault_dip": 90,
            "fault_dip_anisotropy": 0.0,
            "fault_trace_anisotropy": 0.0,
            "fault_normal_vector": normal,
            "fault_slip_vector": slip,
            "force_mesh_geometry": false,
            "intermediate_axis": 1000.0,
            "major_axis": 1200.0,
            "minor_axis": 200.0,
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

/// The y values of the data rows of the faults B and D.
const ROWS_Y: [f64; 5] = [100.0, 300.0, 500.0, 700.0, 900.0];

/// The fault B: the plane x = 500, displacement 0.
fn fault_b() -> String {
    fault_b_with(0.0, &ROWS_Y)
}

/// The fault B: the plane x = 500, with the displacement `displacement` and data rows at the
/// y values `ys`.
fn fault_b_with(displacement: f64, ys: &[f64]) -> String {
    let mut points = Vec::new();
    for &y in ys {
        for z in [150.0, 250.0, 350.0] {
            points.push([500.0, y, z]);
        }
    }
    plane_fault(
        "B",
        &points,
        [500.0, 500.0, 250.0],
        [1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        displacement,
    )
}

/// The fault A: the plane y = 600, displacement 60 along (0, 0, -1).
fn fault_a() -> String {
    fault_a_with(60.0)
}

/// The fault A: the plane y = 600, displacement `displacement` along (0, 0, -1).
fn fault_a_with(displacement: f64) -> String {
    let mut points = Vec::new();
    for x in [550.0, 650.0, 750.0, 850.0, 950.0] {
        for z in [150.0, 250.0, 350.0] {
            points.push([x, 600.0, z]);
        }
    }
    plane_fault(
        "A",
        &points,
        [750.0, 600.0, 250.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, -1.0],
        displacement,
    )
}

/// A third fault E, the plane x = 200, with no displacement.
fn fault_e() -> String {
    let mut points = Vec::new();
    for y in [100.0, 300.0, 500.0, 700.0, 900.0] {
        for z in [150.0, 250.0, 350.0] {
            points.push([200.0, y, z]);
        }
    }
    plane_fault(
        "E",
        &points,
        [200.0, 500.0, 250.0],
        [1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        0.0,
    )
}

/// The data rows of F as (x, y, z, value). The layers are flat at the heights 150, 250 and
/// 350. The rows of the east block lie on the footwall side of A (y < 600) only.
fn foliation_rows() -> Vec<[f64; 4]> {
    let mut rows = Vec::new();
    let mut add = |x: f64, y: f64| {
        for z in [150.0, 250.0, 350.0] {
            rows.push([x, y, z, z]);
        }
    };
    for x in [100.0, 300.0] {
        for y in ROWS_Y {
            add(x, y);
        }
    }
    for x in [700.0, 900.0] {
        for y in [100.0, 300.0] {
            add(x, y);
        }
    }
    rows
}

/// The foliation F with the fault A and flat layers at the heights 150, 250 and 350.
fn foliation_f() -> String {
    foliation_with(&["A"])
}

/// The foliation F with the faults `faults` and flat layers at the heights 150, 250 and 350.
fn foliation_with(faults: &[&str]) -> String {
    let mut rows: Vec<Value> = foliation_rows()
        .iter()
        .map(|r| json!([r[0], r[1], r[2], r[3], null, null, null]))
        .collect();
    rows.push(json!([100.0, 100.0, 250.0, null, 0, 0, 1]));
    json!({
        "kind": "foliation",
        "name": "F",
        "faults": faults,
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

/// The recipe text of the faults A and B and the foliation F. `a_keys` and `b_keys` are more
/// keys of the entries of A and B (JSON objects). `others` are more features. The history has
/// B, then A, in one level.
fn recipe_with(a_keys: Value, b_keys: Value, others: &[String]) -> String {
    let mut features = vec![
        with_keys(fault_b(), b_keys),
        with_keys(fault_a(), a_keys),
        foliation_f(),
    ];
    features.extend(others.iter().cloned());
    let mut root: Value = serde_json::from_str(&recipe_text_raw(&features)).expect("recipe text");
    root["model"]["bounding_box"]["maximum"] = json!([1000, 1000, 500]);
    root["model"]["history"] = json!([
        {"kind": "fault", "feature": "B", "acts_on": []},
        {"kind": "fault", "feature": "A", "acts_on": []},
    ]);
    root.to_string()
}

/// The recipe text of A that abuts B on the side `side`.
fn abut(side: i64) -> String {
    recipe_with(
        json!({"abuts": [{"fault": "B", "side": side}]}),
        json!({}),
        &[],
    )
}

/// The recipe text of A and B with no link.
fn no_abut() -> String {
    recipe_with(json!({}), json!({}), &[])
}

#[test]
fn s3_an_abut_blocks_no_fault() {
    for side in [1, -1] {
        let mut engine = engine(&abut(side));
        let report = engine.update().expect("the update");
        assert!(
            report.not_built_events.is_empty(),
            "not built: {:?}",
            report.not_built_events
        );
        assert!(report.blocked.is_empty(), "blocked: {:?}", report.blocked);
        for name in ["A", "B"] {
            engine
                .fault_instructions(name)
                .unwrap_or_else(|e| panic!("side {side}, fault {name}: {e:?}"));
        }
    }
}

#[test]
fn s3_instructions_do_not_change_with_an_abut() {
    let with = engine(&abut(1));
    let without = engine(&no_abut());
    let a = with.fault_instructions("A").expect("A with an abut");
    let b = without.fault_instructions("A").expect("A with no abut");
    assert_eq!(a.geometry, b.geometry);
    assert_eq!(format!("{:?}", a.shell), format!("{:?}", b.shell));
    assert_eq!(format!("{:?}", a.jobs), format!("{:?}", b.jobs));
    assert_eq!(a.warnings, b.warnings);
    for regions in &a.shell.regions {
        assert!(regions.is_empty(), "A has a region: {regions:?}");
    }
}

#[test]
fn s3_an_abut_on_a_blocked_fault_blocks_the_abutting_fault() {
    let text = recipe_with(
        json!({"abuts": [{"fault": "B", "side": 1}]}),
        json!({"splays": ["E"]}),
        &[fault_e()],
    );
    let mut engine = engine(&text);
    let report = engine.update().expect("the update");
    for name in ["A", "B"] {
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
    let want = "fault A is blocked: it abuts the fault B, which is blocked";
    assert!(
        report.warnings.iter().any(|w| w.contains(want)),
        "warnings: {:?}",
        report.warnings
    );
}

#[test]
fn s3_a_splay_stays_blocked() {
    let text = recipe_with(json!({"splays": ["B"]}), json!({}), &[]);
    let mut engine = engine(&text);
    let report = engine.update().expect("the update");
    assert!(
        report.not_built_events.contains(&"A".to_string()),
        "not built: {:?}",
        report.not_built_events
    );
    assert!(matches!(
        engine.fault_instructions("A"),
        Err(ModelError::Blocked { .. })
    ));
}

#[test]
fn s3_a_domain_fault_stays_blocked() {
    let domain = r#"{"kind":"domain_fault","name":"d"}"#.to_string();
    let text = recipe_with(json!({}), json!({}), &[domain]);
    let mut engine = engine(&text);
    let report = engine.update().expect("the update");
    assert!(
        report.not_built_events.contains(&"d".to_string()),
        "not built: {:?}",
        report.not_built_events
    );
    assert!(matches!(
        engine.fault_instructions("d"),
        Err(ModelError::Blocked { .. })
    ));
}

#[test]
fn s3_an_abut_with_no_side_is_a_load_error() {
    let text = recipe_with(json!({"abuts": [{"fault": "B"}]}), json!({}), &[]);
    let text = common::with_fault_events(&text);
    let result = Model::from_recipe_str(&text, true, None, Arc::new(StandardFactory), options());
    match result {
        Err(ModelError::Recipe { reason, .. }) => {
            assert!(reason.contains("'A'") && reason.contains("'B'"), "{reason}")
        }
        other => panic!("a Recipe error is expected, found {:?}", other.map(|_| ())),
    }
}

// ---- Stage S4: the masks, the queries and the warning (spec 023, US1) ----

/// A fault on the plane y = 200: the rows are at x 100, 300, 700 and 900, and the centre is
/// at x = 300, so that no row is on the surface of B (x = 500). The slip is (0, 0, 1).
fn fault_y200(name: &str, displacement: f64) -> String {
    let mut points = Vec::new();
    for x in [100.0, 300.0, 700.0, 900.0] {
        for z in [150.0, 250.0, 350.0] {
            points.push([x, 200.0, z]);
        }
    }
    plane_fault(
        name,
        &points,
        [300.0, 200.0, 250.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
        displacement,
    )
}

/// The fault D: the plane x = 800, displacement 0.
fn fault_d_x800() -> String {
    let mut points = Vec::new();
    for y in ROWS_Y {
        for z in [150.0, 250.0, 350.0] {
            points.push([800.0, y, z]);
        }
    }
    plane_fault(
        "D",
        &points,
        [800.0, 500.0, 250.0],
        [1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        0.0,
    )
}

/// The entry `entry` with the setting `key` set to `value`.
fn with_setting(entry: String, key: &str, value: Value) -> String {
    let mut root: Value = serde_json::from_str(&entry).expect("entry");
    root["settings"][key] = value;
    root.to_string()
}

/// The entry of a fault with the axes `major` and `minor`.
fn with_axes(entry: String, major: f64, minor: f64) -> String {
    with_setting(
        with_setting(entry, "major_axis", json!(major)),
        "minor_axis",
        json!(minor),
    )
}

/// The entry of A that abuts the faults of `abuts` (name and side).
fn a_abutting(abuts: &[(&str, i64)]) -> String {
    let list: Vec<Value> = abuts
        .iter()
        .map(|(fault, side)| json!({"fault": fault, "side": side}))
        .collect();
    with_keys(fault_a(), json!({ "abuts": list }))
}

/// The recipe text of the faults `faults` and the foliation `foliation`. `order` has the
/// names of the faults in the history, oldest first.
fn recipe_of(faults: Vec<String>, order: &[&str], foliation: String) -> String {
    let mut features = faults;
    features.push(foliation);
    let mut root: Value = serde_json::from_str(&recipe_text_raw(&features)).expect("recipe text");
    root["model"]["bounding_box"]["maximum"] = json!([1000, 1000, 500]);
    let history: Vec<Value> = order
        .iter()
        .map(|name| json!({"kind": "fault", "feature": name, "acts_on": []}))
        .collect();
    root["model"]["history"] = json!(history);
    root.to_string()
}

/// The recipe text of A that abuts B on the side `side`, with the displacement 40 of B and
/// the faults A and B on F.
fn abut_b40(side: i64) -> String {
    recipe_of(
        vec![fault_b_with(40.0, &ROWS_Y), a_abutting(&[("B", side)])],
        &["B", "A"],
        foliation_with(&["A", "B"]),
    )
}

/// The recipe text of abut(side) with the units of F in the history, to ask for unit ids. The
/// units of F are "lower" (id 1, from 0 to 200) and "upper" (id 2).
fn abut_ids(side: i64) -> String {
    let mut rows = Vec::new();
    for r in foliation_rows() {
        let unit = if r[2] < 200.0 { "lower" } else { "upper" };
        rows.push(json!([
            unit, "value", r[0], r[1], r[2], r[3], null, null, null
        ]));
    }
    rows.push(json!([
        "upper",
        "orientation",
        100.0,
        100.0,
        250.0,
        null,
        0,
        0,
        1
    ]));
    let text = recipe_of(
        vec![fault_b(), a_abutting(&[("B", side)])],
        &["B", "A"],
        foliation_f(),
    );
    let mut root: Value = serde_json::from_str(&text).expect("recipe text");
    let features = root["model"]["features"].as_array_mut().expect("features");
    features.pop();
    let mut history = vec![
        json!({"kind": "unit", "name": "lower", "id": 1, "thickness": 200.0, "group": {
            "name": "F", "mode": "values", "base_value": 0.0,
            "settings": {"nelements": 1000, "interpolatortype": "FDI"}}}),
        json!({"kind": "unit", "name": "upper", "id": 2}),
    ];
    // The fault events have no `acts_on`, so each acts on the group F, which is older.
    for event in root["model"]["history"].as_array().expect("history") {
        history.push(json!({"kind": "fault", "feature": event["feature"]}));
    }
    root["model"]["history"] = json!(history);
    root["model"]["data_source"] = json!({"kind": "inline", "dataframe": {
        "columns": ["unit", "kind", "X", "Y", "Z", "val", "nx", "ny", "nz"],
        "data": rows,
    }});
    root.to_string()
}

/// Make an engine and do the first update.
fn built(text: &str) -> Model {
    let mut engine = engine(text);
    engine.update().expect("first update");
    engine
}

/// Make an engine, do the first update and return the report too.
fn built_with_report(text: &str) -> (Model, loop_model_core::api::UpdateReport) {
    let mut engine = engine(text);
    let report = engine.update().expect("first update");
    (engine, report)
}

/// The place of the fault `name` among the built faults of `report`.
fn chain_index(report: &loop_model_core::api::UpdateReport, name: &str) -> usize {
    report
        .built
        .iter()
        .filter(|n| ["A", "B", "C", "D"].contains(&n.as_str()))
        .position(|n| n == name)
        .expect("the fault is built")
}

/// The depth where the feature F has the value `value` at (x, y), or NaN. F is evaluated at 201
/// heights from 0 to 500. The first sign change gets a bisection to 1e-6 (as `horizon_depth`
/// of `tests/model_golden/analytic.py`).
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

/// Check the depth of the horizon 250 of F at (x, y) with `expected` and `tolerance`.
#[track_caller]
fn assert_depth(engine: &Model, label: &str, x: f64, y: f64, expected: f64, tolerance: f64) {
    let depth = horizon_depth(engine, 250.0, x, y);
    assert!(
        (depth - expected).abs() <= tolerance,
        "{label}: depth of 250 at ({x}, {y}) is {depth}, expected {expected} +- {tolerance}"
    );
}

/// The value of the frame coordinate `coordinate` of the fault `name` at the point `p`.
fn frame_at(engine: &Model, name: &str, coordinate: usize, p: [f64; 3]) -> f64 {
    engine
        .evaluate_fault_frame(name, coordinate, &p)
        .unwrap_or_else(|e| panic!("frame {coordinate} of {name}: {e:?}"))[0]
}

/// The displacement of the fault `name` at the point `p`.
fn displacement_at(engine: &Model, name: &str, p: [f64; 3]) -> f64 {
    engine
        .evaluate_fault_displacement(name, &p)
        .unwrap_or_else(|e| panic!("displacement of {name}: {e:?}"))[0]
}

/// The point on the side of B that A keeps and the point on the other side, for the side
/// `side` of the abut. The 2 points have y = 800 and z = 250.
fn kept_and_other(side: i64) -> ([f64; 3], [f64; 3]) {
    let (east, west) = ([700.0, 800.0, 250.0], [300.0, 800.0, 250.0]);
    if side == 1 {
        (east, west)
    } else {
        (west, east)
    }
}

/// Points on a grid over the box, to find the range of a frame coordinate.
fn range_points() -> Vec<f64> {
    let mut points = Vec::new();
    for x in [100.0, 300.0, 500.0, 700.0, 900.0] {
        for y in ROWS_Y {
            for z in [150.0, 350.0] {
                points.extend_from_slice(&[x, y, z]);
            }
        }
    }
    points
}

#[test]
fn s4_the_mask_of_the_abut_keeps_the_chosen_side_of_b() {
    let reference = built(&no_abut());
    let probes = range_points();
    for side in [1, -1] {
        let (engine, report) = built_with_report(&abut(side));
        let (kept, other) = kept_and_other(side);
        let label = format!("side {side}");
        // B is built before A.
        assert!(
            chain_index(&report, "B") < chain_index(&report, "A"),
            "{label}: built: {:?}",
            report.built
        );
        assert!(frame_at(&engine, "A", 0, kept).is_finite(), "{label}: kept");
        assert!(frame_at(&engine, "A", 0, other).is_nan(), "{label}: other");
        let feature = engine.evaluate_feature("A", &other).expect("feature A");
        assert!(feature[0].is_nan(), "{label}: feature A on the other side");
        let feature = engine.evaluate_feature("A", &kept).expect("feature A");
        assert!(
            feature[0].is_finite(),
            "{label}: feature A on the kept side"
        );
        // The displacement of A: 0 on the other side, 60 within 5 % on the kept side.
        assert_eq!(displacement_at(&engine, "A", other), 0.0, "{label}");
        let shown = displacement_at(&engine, "A", kept).abs();
        assert!((shown - 60.0).abs() <= 3.0, "{label}: displacement {shown}");
        // The sum of the displacements of all faults. B has the displacement 0.
        for p in [kept, other] {
            let total = engine.evaluate_displacement(&p).expect("sum")[0];
            let sum = displacement_at(&engine, "A", p) + displacement_at(&engine, "B", p);
            assert!((total - sum).abs() <= 1e-9, "{label}: {total} and {sum}");
        }
        // The coordinates 1 and 2 have a value on the other side and agree with no abut.
        for coordinate in [1, 2] {
            let all = reference
                .evaluate_fault_frame("A", coordinate, &probes)
                .expect("reference frame");
            let finite = || all.iter().filter(|v| v.is_finite());
            let low = finite().copied().fold(f64::INFINITY, f64::min);
            let high = finite().copied().fold(f64::NEG_INFINITY, f64::max);
            for p in [kept, other] {
                let found = frame_at(&engine, "A", coordinate, p);
                let want = frame_at(&reference, "A", coordinate, p);
                assert!(found.is_finite(), "{label}: coordinate {coordinate}");
                assert!(
                    (found - want).abs() <= 1e-9 * (high - low),
                    "{label}: coordinate {coordinate}: {found} and no-abut {want}"
                );
            }
        }
    }
}

#[test]
fn s4_the_displacement_sum_includes_a_displacement_of_b() {
    for side in [1, -1] {
        let engine = built(&abut_b40(side));
        let (kept, other) = kept_and_other(side);
        for p in [kept, other, [700.0, 400.0, 250.0], [300.0, 400.0, 250.0]] {
            let total = engine.evaluate_displacement(&p).expect("sum")[0];
            let sum = displacement_at(&engine, "A", p) + displacement_at(&engine, "B", p);
            assert!(
                (total - sum).abs() <= 1e-9,
                "side {side}, {p:?}: {total} and {sum}"
            );
        }
        assert_eq!(displacement_at(&engine, "A", other), 0.0, "side {side}");
        let shown = displacement_at(&engine, "A", kept).abs();
        assert!(
            (shown - 60.0).abs() <= 3.0,
            "side {side}: displacement {shown}"
        );
        let on_b = displacement_at(&engine, "B", [700.0, 400.0, 250.0]).abs();
        assert!(
            (on_b - 40.0).abs() <= 2.0,
            "side {side}: B displaces {on_b}"
        );
    }
}

#[test]
fn s4_side_1_gives_the_horizon_of_python_on_the_4_blocks() {
    let engine = built(&abut(1));
    // East of B and north of A: the hanging wall of A moves the horizon up by 60.
    // Python: 310.0
    assert_depth(&engine, "abut(1)", 700.0, 800.0, 310.0, 3.0);
    // Python: 250.0
    assert_depth(&engine, "abut(1)", 300.0, 800.0, 250.0, 3.0);
    // Python: 250.0
    assert_depth(&engine, "abut(1)", 700.0, 400.0, 250.0, 3.0);
    // Python: 250.0
    assert_depth(&engine, "abut(1)", 300.0, 400.0, 250.0, 3.0);
}

#[test]
fn s4_side_minus_1_gives_the_horizon_of_python_on_the_4_blocks() {
    // A has no data west of B, so its surface there is a continuation, and F has no data
    // east of B and north of A. The values are from Python, not from a model of the geometry.
    let engine = built(&abut(-1));
    // Python: 211.43
    assert_depth(&engine, "abut(-1)", 700.0, 800.0, 211.43, 3.0);
    // Python: 247.37
    assert_depth(&engine, "abut(-1)", 300.0, 800.0, 247.37, 3.0);
    // Python: 245.25
    assert_depth(&engine, "abut(-1)", 700.0, 400.0, 245.25, 3.0);
    // Python: 252.92
    assert_depth(&engine, "abut(-1)", 300.0, 400.0, 252.92, 3.0);
}

#[test]
fn s4_a_displacement_of_b_gives_the_horizon_of_python_on_the_4_blocks() {
    let engine = built(&abut_b40(1));
    // Python: 287.8
    assert_depth(&engine, "abut_b40(1)", 700.0, 800.0, 287.8, 3.0);
    // Python: 250.16
    assert_depth(&engine, "abut_b40(1)", 300.0, 800.0, 250.16, 3.0);
    // Python: 243.6
    assert_depth(&engine, "abut_b40(1)", 700.0, 400.0, 243.6, 3.0);
    // Python: 251.23
    assert_depth(&engine, "abut_b40(1)", 300.0, 400.0, 251.23, 3.0);
    let engine = built(&abut_b40(-1));
    // Python: 189.25
    assert_depth(&engine, "abut_b40(-1)", 700.0, 800.0, 189.25, 3.0);
    // Python: 247.72
    assert_depth(&engine, "abut_b40(-1)", 300.0, 800.0, 247.72, 3.0);
    // Python: 238.66
    assert_depth(&engine, "abut_b40(-1)", 700.0, 400.0, 238.66, 3.0);
    // Python: 254.14
    assert_depth(&engine, "abut_b40(-1)", 300.0, 400.0, 254.14, 3.0);
}

#[test]
fn s4_unit_ids_differ_across_a_for_side_1_and_agree_for_side_minus_1() {
    // F has the value z. The boundary of the units is 200. At z = 220 the unit is "upper"
    // where F is not moved, and "lower" where A moves F down by 60 (side 1, east, north).
    let points = [700.0, 800.0, 220.0, 300.0, 800.0, 220.0];
    let engine = built(&abut_ids(1));
    let ids = engine.evaluate_ids(&points).expect("ids of side 1");
    assert_ne!(ids[0], ids[1], "side 1: ids {ids:?}");
    // Side -1: both points are in "upper" (Python depths 211.43 and 247.37 at the value 250).
    let engine = built(&abut_ids(-1));
    let ids = engine.evaluate_ids(&points).expect("ids of side -1");
    assert_eq!(ids[0], ids[1], "side -1: ids {ids:?}");
}

/// The corners of the box of the support of the fault `name`, as the minimum and the maximum
/// x in the world frame. The grid of the job of the coordinate 0 is in the local frame of the job.
fn support_x(engine: &Model, name: &str) -> (f64, f64) {
    let job = &engine.fault_instructions(name).expect("instructions").jobs[0];
    let grid = &job.grid;
    let high: [f64; 3] =
        std::array::from_fn(|k| grid.origin[k] + (grid.nsteps[k] - 1) as f64 * grid.step_vector[k]);
    let mut low_x = f64::INFINITY;
    let mut high_x = f64::NEG_INFINITY;
    for i in 0..8 {
        let corner: [f64; 3] = std::array::from_fn(|k| {
            if i >> k & 1 == 0 {
                grid.origin[k]
            } else {
                high[k]
            }
        });
        let world = job.frame.as_ref().map_or(corner, |f| f.to_world(corner));
        low_x = low_x.min(world[0]);
        high_x = high_x.max(world[0]);
    }
    (low_x, high_x)
}

#[test]
fn s4_a_point_outside_the_support_of_b_takes_the_side_of_the_plane() {
    // B has its data rows at y 400 and 500 and the axes 300 and 100, so its support does not
    // reach p. A has a support that holds p and the mirror point.
    let b = with_axes(fault_b_with(0.0, &[400.0, 500.0]), 300.0, 100.0);
    for side in [1, -1] {
        let text = recipe_of(
            vec![b.clone(), a_abutting(&[("B", side)])],
            &["B", "A"],
            foliation_f(),
        );
        let engine = built(&text);
        let (_, max_x) = support_x(&engine, "B");
        let east = [max_x + 0.25 * (1000.0 - max_x), 610.0, 250.0];
        let west = [1000.0 - east[0], 610.0, 250.0];
        assert!(
            east[0] > max_x && west[0] < 1000.0 - max_x,
            "side {side}: {max_x}"
        );
        for p in [east, west] {
            assert!(
                frame_at(&engine, "B", 0, p).is_nan(),
                "side {side}: {p:?} must be outside the support of B"
            );
            for coordinate in [1, 2] {
                assert!(
                    frame_at(&engine, "A", coordinate, p).is_finite(),
                    "side {side}: {p:?} must be inside the support of A"
                );
            }
        }
        let (kept, other) = if side == 1 {
            (east, west)
        } else {
            (west, east)
        };
        assert!(
            frame_at(&engine, "A", 0, kept).is_finite(),
            "side {side}: kept"
        );
        assert!(
            frame_at(&engine, "A", 0, other).is_nan(),
            "side {side}: other"
        );
    }
}

#[test]
fn s4_one_warning_names_a_side_that_has_no_data_of_the_fault() {
    // All data of A is on the positive side of B (x > 500): side -1 keeps no data of A.
    let (_, report) = built_with_report(&abut(-1));
    assert_eq!(report.warnings.len(), 1, "warnings: {:?}", report.warnings);
    let text = &report.warnings[0];
    for part in ["A", "B", "side -1", "other side"] {
        assert!(text.contains(part), "no {part:?} in the warning {text:?}");
    }
    let (_, report) = built_with_report(&abut(1));
    assert!(
        report.warnings.is_empty(),
        "warnings: {:?}",
        report.warnings
    );
}

#[test]
fn s4_a_displaced_abutted_fault_blocks_no_fault() {
    // (a) C displaces B, A abuts B. B is older than C in the history.
    let text = recipe_of(
        vec![
            with_keys(fault_b(), json!({"faults": ["C"]})),
            a_abutting(&[("B", 1)]),
            fault_y200("C", 30.0),
        ],
        &["B", "A", "C"],
        foliation_with(&["A", "B", "C"]),
    );
    let (engine, report) = built_with_report(&text);
    assert!(report.blocked.is_empty(), "blocked: {:?}", report.blocked);
    assert!(report.not_built_events.is_empty());
    let (kept, other) = kept_and_other(1);
    assert!(frame_at(&engine, "A", 0, kept).is_finite());
    assert!(frame_at(&engine, "A", 0, other).is_nan());
    // Python: 327.42, 249.96, 257.01, 252.04, 335.38, 250.4, 250.75
    for (x, y, expected) in [
        (700.0, 800.0, 327.42),
        (300.0, 800.0, 249.96),
        (700.0, 400.0, 257.01),
        (300.0, 400.0, 252.04),
        (900.0, 800.0, 335.38),
        (700.0, 100.0, 250.4),
        (300.0, 100.0, 250.75),
    ] {
        assert_depth(&engine, "B displaced by C", x, y, expected, 3.0);
    }
}

/// The fault C: the plane y = 200 with the slip (`slip_x`, 0, 0) and the displacement 30. The
/// rows are at x 100, 300, 700 and 900, and the centre is at x = 300.
fn fault_c_slip_x(slip_x: f64) -> String {
    let mut points = Vec::new();
    for x in [100.0, 300.0, 700.0, 900.0] {
        for z in [150.0, 250.0, 350.0] {
            points.push([x, 200.0, z]);
        }
    }
    plane_fault(
        "C",
        &points,
        [300.0, 200.0, 250.0],
        [0.0, 1.0, 0.0],
        [slip_x, 0.0, 0.0],
        30.0,
    )
}

#[test]
fn s4_a_displaced_abutted_fault_is_read_through_its_displacing_fault() {
    // (a) C displaces B and moves it across a point. B has data rows only at y 50, 100 and 150,
    // on the negative side of C, so B is the plane x = 500 there. At y = 800 B is read at the
    // point restored through C: the surface of B is at x = 470 for the slip (1, 0, 0) and at
    // x = 530 for the slip (-1, 0, 0). A abuts B on side 1 and keeps the positive side of B.
    // Python: for the slip (1, 0, 0), A has a value at (485, 800, 250) and no value at
    // (455, 800, 250); for the slip (-1, 0, 0), A has a value at (545, 800, 250) and no value
    // at (515, 800, 250).
    for (slip_x, finite, nan) in [
        (1.0, [485.0, 800.0, 250.0], [455.0, 800.0, 250.0]),
        (-1.0, [545.0, 800.0, 250.0], [515.0, 800.0, 250.0]),
    ] {
        let b = with_keys(
            fault_b_with(0.0, &[50.0, 100.0, 150.0]),
            json!({"faults": ["C"]}),
        );
        let text = recipe_of(
            vec![b, a_abutting(&[("B", 1)]), fault_c_slip_x(slip_x)],
            &["B", "A", "C"],
            foliation_with(&["A", "B", "C"]),
        );
        let (engine, report) = built_with_report(&text);
        let label = format!("slip {slip_x}");
        assert!(
            report.blocked.is_empty(),
            "{label}: blocked: {:?}",
            report.blocked
        );
        assert!(report.not_built_events.is_empty());
        assert!(
            frame_at(&engine, "A", 0, finite).is_finite(),
            "{label}: {finite:?} is on the kept side of the moved B"
        );
        assert!(
            frame_at(&engine, "A", 0, nan).is_nan(),
            "{label}: {nan:?} is on the other side of the moved B"
        );
        // B read with all faults restored (no move by C) is the plane x = 500. It has the other
        // sign at the point that C moves across B, and the same sign at the other point.
        let snapshot = engine.snapshot();
        let index = chain_index(&report, "B");
        let free = [loop_model_core::fault::Side::Free; 3];
        let sign = |p: [f64; 3], restored: bool| {
            let moved = [restored; 3];
            snapshot.chain.frame_value(index, 0, p, &free, &moved)
        };
        for (p, kept, crossed) in [(finite, true, slip_x > 0.0), (nan, false, slip_x < 0.0)] {
            let through_c = sign(p, false);
            let without_c = sign(p, true);
            assert_eq!(
                through_c > 0.0,
                kept,
                "{label}: {p:?}: B through C {through_c}"
            );
            assert_eq!(
                without_c > 0.0,
                kept != crossed,
                "{label}: {p:?}: B without C {without_c}"
            );
        }
    }
}

#[test]
fn s4_an_abut_on_2_faults_keeps_the_part_between_them() {
    // (b) A abuts B (side 1) and D (side -1, the plane x = 800): A has a value from x = 500 to 800.
    let text = recipe_of(
        vec![
            fault_b(),
            fault_d_x800(),
            a_abutting(&[("B", 1), ("D", -1)]),
        ],
        &["B", "D", "A"],
        foliation_with(&["A", "B", "D"]),
    );
    let (engine, report) = built_with_report(&text);
    assert!(report.blocked.is_empty(), "blocked: {:?}", report.blocked);
    assert!(report.not_built_events.is_empty());
    for (x, kept) in [(700.0, true), (300.0, false), (900.0, false)] {
        let value = frame_at(&engine, "A", 0, [x, 800.0, 250.0]);
        assert_eq!(value.is_finite(), kept, "x {x}: frame 0 of A is {value}");
    }
    // Python: 310.0 at (700, 800), 250.0 at (300, 800), (700, 400), (300, 400), (900, 800),
    // (700, 100) and (300, 100)
    assert_depth(&engine, "A abuts B and D", 700.0, 800.0, 310.0, 3.0);
    for (x, y) in [
        (300.0, 800.0),
        (700.0, 400.0),
        (300.0, 400.0),
        (900.0, 800.0),
        (700.0, 100.0),
        (300.0, 100.0),
    ] {
        assert_depth(&engine, "A abuts B and D", x, y, 250.0, 3.0);
    }
}

#[test]
fn s4_an_abut_chain_uses_the_plane_where_the_abutted_fault_has_no_value() {
    // (c) B abuts D (the plane y = 200, side 1) and A abuts B (side 1). At (700, 100, 250) B has
    // no value, so A takes the side of the plane of B.
    let text = recipe_of(
        vec![
            fault_y200("D", 0.0),
            with_keys(fault_b(), json!({"abuts": [{"fault": "D", "side": 1}]})),
            a_abutting(&[("B", 1)]),
        ],
        &["D", "B", "A"],
        foliation_with(&["A", "B", "D"]),
    );
    let (engine, report) = built_with_report(&text);
    assert!(report.blocked.is_empty(), "blocked: {:?}", report.blocked);
    assert!(report.not_built_events.is_empty());
    assert!(frame_at(&engine, "B", 0, [500.0, 400.0, 250.0]).is_finite());
    assert!(frame_at(&engine, "B", 0, [500.0, 100.0, 250.0]).is_nan());
    for (p, kept) in [
        ([700.0, 800.0, 250.0], true),
        ([700.0, 100.0, 250.0], true),
        ([300.0, 800.0, 250.0], false),
        ([300.0, 100.0, 250.0], false),
    ] {
        let value = frame_at(&engine, "A", 0, p);
        assert_eq!(value.is_finite(), kept, "{p:?}: frame 0 of A is {value}");
    }
    // Python: 310.0 at (700, 800) and (900, 800), 250.0 at (300, 800), (700, 400), (300, 400),
    // (700, 100) and (300, 100)
    for (x, y, expected) in [
        (700.0, 800.0, 310.0),
        (900.0, 800.0, 310.0),
        (300.0, 800.0, 250.0),
        (700.0, 400.0, 250.0),
        (300.0, 400.0, 250.0),
        (700.0, 100.0, 250.0),
        (300.0, 100.0, 250.0),
    ] {
        assert_depth(&engine, "B abuts D", x, y, expected, 3.0);
    }
}

#[test]
fn s4_a_displaced_abutting_fault_keeps_its_mask_and_its_displacement() {
    // SC-012: C displaces A, and A abuts B.
    let text = recipe_of(
        vec![
            fault_b(),
            with_keys(a_abutting(&[("B", 1)]), json!({"faults": ["C"]})),
            fault_y200("C", 30.0),
        ],
        &["B", "A", "C"],
        foliation_with(&["A", "B", "C"]),
    );
    let (engine, report) = built_with_report(&text);
    assert!(report.blocked.is_empty(), "blocked: {:?}", report.blocked);
    assert!(report.not_built_events.is_empty());
    let (kept, other) = kept_and_other(1);
    assert!(frame_at(&engine, "A", 0, kept).is_finite());
    assert!(frame_at(&engine, "A", 0, other).is_nan());
    let index = chain_index(&report, "A");
    let points = [kept, other, [700.0, 400.0, 250.0], [900.0, 800.0, 150.0]];
    let flat: Vec<f64> = points.iter().flatten().copied().collect();
    let found = engine.evaluate_fault_displacement("A", &flat).expect("A");
    let chain = engine.snapshot().chain.displacement(index, &points);
    assert_eq!(found, chain);
    assert_eq!(found[1], 0.0, "no displacement on the other side");
    // Python: 327.42, 249.96, 257.01, 252.04, 335.38, 250.4, 250.75
    for (x, y, expected) in [
        (700.0, 800.0, 327.42),
        (300.0, 800.0, 249.96),
        (700.0, 400.0, 257.01),
        (300.0, 400.0, 252.04),
        (900.0, 800.0, 335.38),
        (700.0, 100.0, 250.4),
        (300.0, 100.0, 250.75),
    ] {
        assert_depth(&engine, "A displaced by C", x, y, expected, 3.0);
    }
}

/// The recipe text of abut(1) with the method `a_method` for A, `b_method` for B and
/// `f_method` for F.
fn abut_methods(a_method: &str, b_method: &str, f_method: &str) -> String {
    recipe_of(
        vec![
            with_setting(fault_b(), "interpolatortype", json!(b_method)),
            with_setting(a_abutting(&[("B", 1)]), "interpolatortype", json!(a_method)),
        ],
        &["B", "A"],
        with_setting(
            foliation_with(&["A", "B"]),
            "interpolatortype",
            json!(f_method),
        ),
    )
}

/// Check abut(1) with the methods `a`, `b` and `f`. Python: 310.0 for the horizon at (700, 800)
/// with FDI. SC-007.
fn check_methods(a: &str, b: &str, f: &str) {
    let engine = built(&abut_methods(a, b, f));
    let label = format!("A {a}, B {b}, F {f}");
    let (kept, other) = kept_and_other(1);
    assert!(frame_at(&engine, "A", 0, kept).is_finite(), "{label}: kept");
    assert!(frame_at(&engine, "A", 0, other).is_nan(), "{label}: other");
    assert_depth(&engine, &label, 700.0, 800.0, 310.0, 5.0);
}

#[test]
fn s4_the_abut_works_with_a_pli_fault_a() {
    check_methods("PLI", "FDI", "FDI");
}

#[test]
fn s4_the_abut_works_with_a_p2_fault_b() {
    check_methods("FDI", "P2", "FDI");
}

#[test]
fn s4_the_abut_works_with_a_pli_foliation() {
    check_methods("FDI", "FDI", "PLI");
}

#[test]
fn s4_the_abut_works_with_a_p2_foliation() {
    check_methods("FDI", "FDI", "P2");
}

#[test]
fn s4_an_abutting_fault_with_no_displacement_applies_its_mask_and_moves_nothing() {
    let text = recipe_of(
        vec![
            fault_b(),
            with_keys(
                fault_a_with(0.0),
                json!({"abuts": [{"fault": "B", "side": 1}]}),
            ),
        ],
        &["B", "A"],
        foliation_with(&["A", "B"]),
    );
    let engine = built(&text);
    let (kept, other) = kept_and_other(1);
    assert!(frame_at(&engine, "A", 0, kept).is_finite());
    assert!(frame_at(&engine, "A", 0, other).is_nan());
    // Python: 250.0 at each point, because the displacement is 0.
    for (x, y) in [
        (700.0, 800.0),
        (300.0, 800.0),
        (700.0, 400.0),
        (300.0, 400.0),
    ] {
        assert_depth(&engine, "A with displacement 0", x, y, 250.0, 3.0);
    }
}

// ---- Stage S5: the edits of an abut and the impact report (spec 023, US3) ----

/// `entry` (a foliation) with the name `name`.
fn renamed(entry: String, name: &str) -> String {
    let mut root: Value = serde_json::from_str(&entry).expect("entry");
    root["name"] = json!(name);
    root.to_string()
}

/// The recipe text of A that abuts B on the side `side`, with the displacement 40 of B, the
/// foliation F with the fault A and the foliation G with the fault B. If `c_moves_b` is true,
/// the fault C (displacement 30) displaces B.
fn abut_f_g(side: i64, c_moves_b: bool) -> String {
    let mut faults = Vec::new();
    let mut order = Vec::new();
    let mut b = fault_b_with(40.0, &ROWS_Y);
    if c_moves_b {
        b = with_keys(b, json!({"faults": ["C"]}));
        faults.push(fault_y200("C", 30.0));
        order.push("C");
    }
    faults.push(b);
    faults.push(a_abutting(&[("B", side)]));
    order.extend(["B", "A"]);
    let text = recipe_of(faults, &order, foliation_with(&["A"]));
    let mut root: Value = serde_json::from_str(&text).expect("recipe text");
    let g: Value = serde_json::from_str(&renamed(foliation_with(&["B"]), "G")).expect("G");
    root["model"]["features"]
        .as_array_mut()
        .expect("features")
        .push(g);
    root.to_string()
}

/// The abut of A on B with the side `side`.
fn abut_link(side: Side) -> Relationship {
    Relationship::Abut {
        target: "A".to_string(),
        entry: AbutEntry {
            fault: "B".to_string(),
            side,
        },
    }
}

/// An edit that changes the `val` of the first data row of the fault `fault`.
fn move_row(fault: &str) -> Edit {
    Edit::Data {
        target: DataTarget::Feature(fault.to_string()),
        rows: RowEdit::Set {
            row: 0,
            column: "val".to_string(),
            value: CellValue::Float(0.1),
        },
    }
}

/// The impact `expected` as the impact of an edit has it.
fn impact_of(expected: &[(&str, Effect)]) -> Vec<(String, Effect)> {
    expected
        .iter()
        .map(|(name, effect)| (name.to_string(), effect.clone()))
        .collect()
}

/// Apply `edit` to `engine`, check the impact and the built features of the next update.
fn check_edit(
    engine: &mut Model,
    edit: Edit,
    label: &str,
    expected: &[(&str, Effect)],
    built: &[&str],
) {
    let impact = engine
        .edit(edit)
        .unwrap_or_else(|e| panic!("{label}: {e:?}"));
    assert_eq!(impact.features, impact_of(expected), "{label}: impact");
    let report = engine.update().expect("update");
    assert_eq!(report.built, built, "{label}: built");
}

/// The frame values at 10 points: the coordinates 1 and 2 of A and the 3 coordinates of B.
/// The coordinate 0 of A has the mask of the abut, so it is not in the list.
fn frame_values(engine: &Model) -> Vec<f64> {
    let points = [
        [100.0, 100.0, 150.0],
        [300.0, 300.0, 250.0],
        [300.0, 800.0, 250.0],
        [450.0, 500.0, 350.0],
        [550.0, 700.0, 150.0],
        [700.0, 400.0, 250.0],
        [700.0, 800.0, 250.0],
        [800.0, 650.0, 350.0],
        [900.0, 300.0, 150.0],
        [900.0, 900.0, 350.0],
    ];
    let mut values = Vec::new();
    for p in points {
        for coordinate in [1, 2] {
            values.push(frame_at(engine, "A", coordinate, p));
        }
        for coordinate in [0, 1, 2] {
            values.push(frame_at(engine, "B", coordinate, p));
        }
    }
    values
}

/// The 2 lists of values are equal, with NaN equal to NaN.
fn assert_same(label: &str, found: &[f64], want: &[f64]) {
    assert_eq!(found.len(), want.len(), "{label}");
    for (i, (f, w)) in found.iter().zip(want).enumerate() {
        assert!(
            (f.is_nan() && w.is_nan()) || f == w,
            "{label}: value {i}: {f} and {w}"
        );
    }
}

#[test]
fn s5_a_new_side_replaces_the_side_and_gives_an_extent_only_effect() {
    let mut engine = built(&abut_f_g(1, false));
    let before = frame_values(&engine);
    check_edit(
        &mut engine,
        Edit::AddRelationship(abut_link(Side::Negative)),
        "side change",
        &[("A", ExtentOnly), ("F", NewSolve)],
        &["F"],
    );
    let (kept, other) = kept_and_other(-1);
    assert!(frame_at(&engine, "A", 0, kept).is_finite(), "kept side");
    assert!(frame_at(&engine, "A", 0, other).is_nan(), "other side");
    assert_same("frame values", &frame_values(&engine), &before);
    // The side is replaced, not added: the same add gives an error.
    let error = engine
        .edit(Edit::AddRelationship(abut_link(Side::Negative)))
        .expect_err("the same side");
    assert!(
        format!("{error:?}").contains("the model already has this relationship"),
        "{error:?}"
    );
}

#[test]
fn s5_the_removal_and_the_add_of_an_abut_give_an_extent_only_effect() {
    let mut engine = built(&abut_f_g(1, false));
    let before = frame_values(&engine);
    let expected = [("A", ExtentOnly), ("F", NewSolve)];
    check_edit(
        &mut engine,
        Edit::RemoveRelationship(abut_link(Side::Positive)),
        "remove",
        &expected,
        &["F"],
    );
    let (_, other) = kept_and_other(1);
    assert!(frame_at(&engine, "A", 0, other).is_finite(), "no mask");
    check_edit(
        &mut engine,
        Edit::AddRelationship(abut_link(Side::Positive)),
        "add again",
        &expected,
        &["F"],
    );
    assert!(frame_at(&engine, "A", 0, other).is_nan(), "mask again");
    assert_same("frame values", &frame_values(&engine), &before);
}

#[test]
fn s5_the_data_of_b_gives_a_new_solve_of_b_and_its_users() {
    let mut engine = built(&abut_f_g(1, false));
    check_edit(
        &mut engine,
        move_row("B"),
        "data of B",
        &[
            ("B", NewSolve),
            ("A", ExtentOnly),
            ("F", NewSolve),
            ("G", NewSolve),
        ],
        &["B", "F", "G"],
    );
    // The mask of A uses the new B.
    let (kept, other) = kept_and_other(1);
    assert!(frame_at(&engine, "A", 0, kept).is_finite(), "kept side");
    assert!(frame_at(&engine, "A", 0, other).is_nan(), "other side");
}

#[test]
fn s5_the_data_of_a_gives_a_new_solve_of_a_and_f_only() {
    let mut engine = built(&abut_f_g(1, false));
    check_edit(
        &mut engine,
        move_row("A"),
        "data of A",
        &[("A", NewSolve), ("F", NewSolve)],
        &["A", "F"],
    );
}

#[test]
fn s5_the_displacement_of_a_fault_gives_an_extent_only_effect_on_a() {
    let mut engine = built(&abut_f_g(1, false));
    check_edit(
        &mut engine,
        Edit::FaultDisplacement {
            fault: "A".to_string(),
            value: 30.0,
        },
        "displacement of A",
        &[("A", ExtentOnly), ("F", NewSolve)],
        &["F"],
    );
    let mut engine = built(&abut_f_g(1, false));
    check_edit(
        &mut engine,
        Edit::FaultDisplacement {
            fault: "B".to_string(),
            value: 20.0,
        },
        "displacement of B",
        &[
            ("B", ExtentOnly),
            ("A", ExtentOnly),
            ("F", NewSolve),
            ("G", NewSolve),
        ],
        &["F", "G"],
    );
}

#[test]
fn s5_the_data_of_a_fault_that_displaces_b_reaches_a_and_the_users() {
    let mut engine = built(&abut_f_g(1, true));
    check_edit(
        &mut engine,
        move_row("C"),
        "data of C",
        &[
            ("C", NewSolve),
            ("B", NewSolve),
            ("A", ExtentOnly),
            ("F", NewSolve),
            ("G", NewSolve),
        ],
        &["C", "B", "F", "G"],
    );
}

// ---- S6: save and load of a model with an abut (FR-012, SC-008) ----
// These tests need the load of a fault with abuts (T015): they fail until then.

/// A factory that must not be called.
struct Panics;

impl MethodFactory for Panics {
    fn create(&self, _: &str, _: &SupportSpec) -> Result<Box<dyn Interpolator>, CoreError> {
        panic!("a load of solved fields calls no method factory");
    }
}

/// The folder of one test. The test removes it.
fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("update_abut_{tag}_{}", std::process::id()));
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
    Model::from_recipe_file(path, Arc::new(Panics), opts).expect("load")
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
fn s6_a_saved_model_with_an_abut_loads_with_no_solve_and_the_same_values() {
    let engine = built(&abut_b40(1));
    let dir = temp_dir("s6_abut");
    let path = dir.join("model.json");
    engine.save_with_fields(&path).expect("save with fields");

    let loaded = load_fields(&path);
    assert!(loaded.stale().is_empty(), "stale: {:?}", loaded.stale());

    let (kept, other) = kept_and_other(1);
    let mut points = range_points();
    points.extend_from_slice(&kept);
    points.extend_from_slice(&other);
    // A point outside the box has NaN values.
    points.extend_from_slice(&[-500.0, 500.0, 100.0]);
    let tol = 1e-8 * 1000.0;

    assert_eq!(
        loaded.evaluate_ids(&points).unwrap(),
        engine.evaluate_ids(&points).unwrap(),
        "unit ids"
    );
    for name in ["F", "A", "B"] {
        let a = engine.evaluate_feature(name, &points).unwrap();
        let b = loaded.evaluate_feature(name, &points).unwrap();
        assert_same_values(name, &a, &b, tol);
    }
    let a = engine.evaluate_displacement(&points).unwrap();
    let b = loaded.evaluate_displacement(&points).unwrap();
    assert!(a.iter().any(|v| v.abs() > 1.0), "the faults move the model");
    assert_same_values("displacement", &a, &b, tol);

    // The mask of A at the 2 points of the s4_ tests.
    for p in [kept, other] {
        let want = frame_at(&engine, "A", 0, p);
        let found = frame_at(&loaded, "A", 0, p);
        assert_eq!(want.is_nan(), found.is_nan(), "mask of A at {p:?}");
    }
    assert!(frame_at(&loaded, "A", 0, kept).is_finite(), "kept side");
    assert!(frame_at(&loaded, "A", 0, other).is_nan(), "other side");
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
    loop_model_core::write_solved_fields(
        &fields_path,
        &digest,
        &fields,
        &std::collections::BTreeMap::new(),
    )
    .expect("write fields");
}

#[test]
fn s6_a_fields_file_without_the_abutted_fault_leaves_a_and_f_stale() {
    let engine = built(&abut_b40(1));
    let dir = temp_dir("s6_missing");
    let path = dir.join("model.json");
    engine.save_with_fields(&path).expect("save with fields");
    remove_fields_of(&path, "B");

    let loaded = load_fields(&path);
    let stale = loaded.stale();
    for name in ["A", "F"] {
        assert!(
            stale.iter().any(|n| n == name),
            "{name} is stale: {stale:?}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}
