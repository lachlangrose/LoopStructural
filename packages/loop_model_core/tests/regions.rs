//! Tests of the `regions` entries of a foliation, a domain fault and a fault, with no
//! `JobSource` (spec 026, stage S4).
//!
//! The box is 0..1000 on each axis. The sources are planes: the value of a source is
//! `p[axis] - level`, so the positive side is the side of the larger coordinate. A holder is
//! a foliation with the value `z` and a `regions` entry. A point that the region does not
//! contain gives NaN for the holder.

#![cfg(feature = "recipe")]

pub mod common;

use std::sync::Arc;

use common::recipe_text_raw;
use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::error::ModelError;
use serde_json::{Value, json};

/// The throw of the faults of this file, in model units.
const THROW: f64 = 100.0;

/// The columns of the table of the model.
const MODEL_COLUMNS: [&str; 11] = [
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
    "thickness",
];

/// The x values of the data rows of a source. The value 510 is the one that is nearest to the
/// level 500: its row has the smallest absolute value.
const XS: [f64; 5] = [100.0, 300.0, 510.0, 700.0, 900.0];

/// The y values and the z values of the data rows of a source.
const YS: [f64; 3] = [100.0, 500.0, 900.0];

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
    engine.update().expect("the first update");
    engine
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

/// The recipe text of `features`. `table` are the rows of the table of the model, if any.
fn recipe(features: &[String], table: &[Value]) -> String {
    let mut root: Value = serde_json::from_str(&recipe_text_raw(features)).expect("recipe text");
    root["model"]["frame_model"] = json!("scalar");
    if !table.is_empty() {
        root["model"]["data_source"] = json!({
            "kind": "inline",
            "dataframe": {"columns": MODEL_COLUMNS, "data": table},
        });
    }
    root.to_string()
}

/// The data points of a source plane.
fn plane_points() -> Vec<[f64; 3]> {
    let mut points = Vec::new();
    for x in XS {
        for y in YS {
            for z in YS {
                points.push([x, y, z]);
            }
        }
    }
    points
}

/// The unit vector of axis `axis`.
fn unit(axis: usize) -> [f64; 3] {
    std::array::from_fn(|i| if i == axis { 1.0 } else { 0.0 })
}

/// A foliation with the value `p[axis] - level` and the normal of the axis. `keys` are more
/// keys of the entry (a JSON object).
fn plane_foliation(name: &str, axis: usize, level: f64, keys: Value) -> String {
    let n = unit(axis);
    let mut rows = Vec::new();
    for p in plane_points() {
        rows.push(json!([p[0], p[1], p[2], p[axis] - level, null, null, null]));
        rows.push(json!([p[0], p[1], p[2], null, n[0], n[1], n[2]]));
    }
    let entry = json!({
        "kind": "foliation",
        "name": name,
        "settings": {"nelements": 1000, "interpolatortype": "FDI"},
        "data_source": {
            "kind": "inline",
            "dataframe": {
                "columns": ["X", "Y", "Z", "val", "vx", "vy", "vz"],
                "data": rows,
            },
        },
    });
    with_keys(entry.to_string(), keys)
}

/// A domain fault with the value `x - 500`. It has no data source: its rows are rows of the
/// table of the model. Return the entry and its rows.
fn domain_source(name: &str) -> (String, Vec<Value>) {
    let mut rows = Vec::new();
    for p in plane_points() {
        rows.push(json!([
            null,
            "value",
            name,
            p[0],
            p[1],
            p[2],
            p[0] - 500.0,
            null,
            null,
            null,
            null
        ]));
        rows.push(json!([
            null,
            "orientation",
            name,
            p[0],
            p[1],
            p[2],
            null,
            1,
            0,
            0,
            null
        ]));
    }
    let entry = json!({
        "kind": "domain_fault",
        "name": name,
        "settings": {"nelements": 1000, "interpolatortype": "FDI"},
    });
    (entry.to_string(), rows)
}

/// The data points of a holder. None is on a plane of a source of this file.
fn holder_points() -> Vec<[f64; 3]> {
    let mut points = Vec::new();
    for x in [100.0, 300.0, 700.0, 900.0] {
        for y in [150.0, 350.0, 650.0, 850.0] {
            for z in [200.0, 500.0, 800.0] {
                points.push([x, y, z]);
            }
        }
    }
    points
}

/// A foliation with the value `z`, the faults `faults` and the normal rows up.
fn layered(name: &str, faults: &[&str]) -> String {
    let mut rows = Vec::new();
    for p in holder_points() {
        rows.push(json!([p[0], p[1], p[2], p[2], null, null, null]));
        rows.push(json!([p[0], p[1], p[2], null, 0, 0, 1]));
    }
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

/// A holder: the foliation `layered` with the entries `regions`.
fn holder(name: &str, regions: Value) -> String {
    with_keys(layered(name, &[]), json!({"regions": regions}))
}

/// A sign region entry. With `framed`, it has the point (500, 500, 250) and the vector
/// (1, 0, 0).
fn sign(kind: &str, source: &str, framed: bool) -> Value {
    let mut entry = json!({"kind": kind, "feature": source});
    if framed {
        entry["point"] = json!([500.0, 500.0, 250.0]);
        entry["vector"] = json!([1.0, 0.0, 0.0]);
    }
    entry
}

/// The bit patterns of `values`. NaN compares equal to NaN.
fn bits(values: &[f64]) -> Vec<u64> {
    values.iter().map(|v| v.to_bits()).collect()
}

/// The values of `feature` at `points`.
fn values(engine: &Model, feature: &str, points: &[[f64; 3]]) -> Vec<f64> {
    let flat: Vec<f64> = points.iter().flatten().copied().collect();
    engine.evaluate_feature(feature, &flat).expect("values")
}

/// True if the holder `feature` has a value at `p`.
fn has_value(engine: &Model, feature: &str, p: [f64; 3]) -> bool {
    values(engine, feature, &[p])[0].is_finite()
}

// ---------------------------------------------------------------- sources

/// A fault with a plane through `center`. `normal` and `slip` are unit vectors at right
/// angles. The data has 9 value rows on the plane and 1 normal row. The profile moves the
/// side of the positive normal by `displacement` along the slip vector. `keys` are more keys of
/// the entry.
fn fault_at(
    name: &str,
    center: [f64; 3],
    normal: [f64; 3],
    slip: [f64; 3],
    displacement: f64,
    keys: Value,
) -> String {
    let across = [
        normal[1] * slip[2] - normal[2] * slip[1],
        normal[2] * slip[0] - normal[0] * slip[2],
        normal[0] * slip[1] - normal[1] * slip[0],
    ];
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
    let entry = json!({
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
    });
    with_keys(entry.to_string(), keys)
}

// ---------------------------------------------------------------- SC-005

#[test]
fn s4_everywhere_gives_the_values_of_no_entry() {
    let features = [
        layered("PLAIN", &[]),
        holder("EVERY", json!([{"kind": "everywhere"}])),
    ];
    let engine = built(&recipe(&features, &[]));
    let points: Vec<[f64; 3]> = [100.0, 400.0, 500.0, 650.0, 900.0]
        .iter()
        .map(|&x| [x, 300.0, 250.0])
        .collect();
    let plain = values(&engine, "PLAIN", &points);
    assert!(plain.iter().all(|v| v.is_finite()), "plain: {plain:?}");
    assert_eq!(
        bits(&values(&engine, "EVERY", &points)),
        bits(&plain),
        "an everywhere entry makes no region"
    );
}

/// The check of SC-005 for one source. `features` and `table` build the source `source`, a
/// plane at x = 500 with the positive side at larger x. Two holders have a `positive` and a
/// `negative` entry. `framed` gives each entry a point and a vector.
#[track_caller]
fn assert_sides(features: &[String], table: &[Value], source: &str, framed: bool) {
    let mut all = features.to_vec();
    all.push(holder(
        "POS",
        json!([{"kind": "everywhere"}, sign("positive", source, framed)]),
    ));
    all.push(holder("NEG", json!([sign("negative", source, framed)])));
    let mut engine = engine(&recipe(&all, table));
    let report = engine.update().expect("the update");
    assert!(report.blocked.is_empty(), "blocked: {:?}", report.blocked);
    for x in [200.0, 400.0, 600.0, 800.0] {
        let p = [x, 300.0, 250.0];
        assert_eq!(has_value(&engine, "POS", p), x > 500.0, "POS at {p:?}");
        assert_eq!(has_value(&engine, "NEG", p), x < 500.0, "NEG at {p:?}");
    }
    // A point on the plane has the value 0 (up to the solve). The value 0 is outside for the
    // two signs, so no point is in both regions. The exact value 0 is a unit test of
    // `Region::FeatureSign`.
    for z in [100.0, 250.0, 400.0] {
        let p = [500.0, 300.0, z];
        assert!(
            !(has_value(&engine, "POS", p) && has_value(&engine, "NEG", p)),
            "a point on the plane is in both regions: {p:?}"
        );
    }
}

#[test]
fn s4_a_foliation_source_gives_the_positive_and_negative_side() {
    let features = [plane_foliation("SRC", 0, 500.0, json!({}))];
    assert_sides(&features, &[], "SRC", true);
}

#[test]
fn s4_a_domain_fault_source_gives_the_positive_and_negative_side() {
    let (entry, rows) = domain_source("DOM");
    assert_sides(&[entry], &rows, "DOM", true);
}

#[test]
fn s4_a_fault_source_gives_the_positive_and_negative_side() {
    // The sign of a fault is coordinate 0: the positive side is the side of the normal.
    let features = [fault_at(
        "SRCF",
        [500.0, 500.0, 500.0],
        [1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        0.0,
        json!({}),
    )];
    assert_sides(&features, &[], "SRCF", true);
}

#[test]
fn s4_a_region_with_no_point_and_no_vector_has_the_same_sides() {
    let features = [plane_foliation("SRC", 0, 500.0, json!({}))];
    assert_sides(&features, &[], "SRC", false);
    let (entry, rows) = domain_source("DOM");
    assert_sides(&[entry], &rows, "DOM", false);
}

// ---------------------------------------------------------------- crop and default frame

/// The source SRC, a plane at x = 500 that the crop C removes for y > 600: C has the value
/// y - 600 and the cut keeps the values at or below 0.
fn cropped_source() -> Vec<String> {
    vec![
        plane_foliation("C", 1, 600.0, json!({})),
        plane_foliation(
            "SRC",
            0,
            500.0,
            json!({"cut_by": [{"feature": "C", "keep": "below", "value": 0.0}]}),
        ),
    ]
}

#[test]
fn s4_where_a_crop_removes_the_source_value_the_distance_gives_the_side() {
    let mut features = cropped_source();
    features.push(holder("POS", json!([sign("positive", "SRC", true)])));
    features.push(holder("NEG", json!([sign("negative", "SRC", true)])));
    let engine = built(&recipe(&features, &[]));
    // The source itself has no value where the crop removes it.
    assert!(has_value(&engine, "SRC", [700.0, 300.0, 250.0]));
    assert!(!has_value(&engine, "SRC", [700.0, 800.0, 250.0]));
    // Where the crop keeps the source, the sign of its value gives the side. Where the crop
    // removes it, the side comes from d = (point - x) . vector, with the point (500, 500, 250)
    // and the vector (1, 0, 0). The positive region has d > 0.
    let cases = [
        ([700.0, 300.0, 250.0], true, false),
        ([300.0, 300.0, 250.0], false, true),
        ([700.0, 800.0, 250.0], false, true),
        ([300.0, 800.0, 250.0], true, false),
    ];
    for (p, positive, negative) in cases {
        assert_eq!(has_value(&engine, "POS", p), positive, "POS at {p:?}");
        assert_eq!(has_value(&engine, "NEG", p), negative, "NEG at {p:?}");
    }
}

#[test]
fn s4_the_default_point_is_the_row_with_the_smallest_value_and_the_default_vector_its_gradient() {
    let mut features = cropped_source();
    features.push(holder("POS", json!([sign("positive", "SRC", false)])));
    features.push(holder("NEG", json!([sign("negative", "SRC", false)])));
    let engine = built(&recipe(&features, &[]));
    // The row with the smallest |value| is a row at x = 510. The horizontal gradient there is
    // (1, 0, 0). Where the crop removes the source (y > 600), d = (510 - x): the positive region
    // is at x < 510.
    for (x, positive) in [(505.0, true), (515.0, false), (300.0, true), (700.0, false)] {
        let p = [x, 800.0, 250.0];
        assert_eq!(has_value(&engine, "POS", p), positive, "POS at {p:?}");
        assert_eq!(has_value(&engine, "NEG", p), !positive, "NEG at {p:?}");
    }
}

#[test]
fn s4_the_same_points_in_reverse_order_give_the_same_values() {
    let mut features = cropped_source();
    features.push(holder("POS", json!([sign("positive", "SRC", false)])));
    let engine = built(&recipe(&features, &[]));
    let points: Vec<[f64; 3]> = vec![
        [505.0, 800.0, 250.0],
        [515.0, 800.0, 250.0],
        [300.0, 300.0, 250.0],
        [700.0, 300.0, 250.0],
        [400.0, 950.0, 300.0],
        [650.0, 750.0, 100.0],
    ];
    let forward = values(&engine, "POS", &points);
    let reversed: Vec<[f64; 3]> = points.iter().rev().copied().collect();
    let mut backward = values(&engine, "POS", &reversed);
    backward.reverse();
    assert_eq!(bits(&forward), bits(&backward));
    assert!(forward.iter().any(|v| v.is_finite()), "{forward:?}");
    assert!(forward.iter().any(|v| v.is_nan()), "{forward:?}");
}

#[test]
fn s4_a_gradient_of_length_0_is_an_error_that_names_the_feature_and_the_entry() {
    // The value of the source is z - 500: its gradient has no horizontal part.
    let features = [
        plane_foliation("FLAT", 2, 500.0, json!({})),
        holder(
            "HOLD",
            json!([{"kind": "everywhere"}, {"kind": "positive", "feature": "FLAT"}]),
        ),
    ];
    let mut engine = engine(&recipe(&features, &[]));
    match engine.update() {
        Err(ModelError::Instructions { feature, reason }) => {
            let text = format!("{feature} {reason}");
            assert!(text.contains("HOLD"), "the feature is not named: {text}");
            assert!(text.contains('1'), "the entry index is not named: {text}");
        }
        other => panic!(
            "an Instructions error is expected, found {:?}",
            other.map(|_| ())
        ),
    }
}

// ---------------------------------------------------------------- FR-010

/// The model of FR-010: a fault `a` (the plane x = 500, slip along z) and a foliation `A`
/// that it moves. `a_regions` are the `regions` of `a`. The source R is the plane x = 650.
fn faulted(a_regions: Option<Value>) -> Model {
    let keys = match a_regions {
        Some(regions) => json!({"regions": regions}),
        None => json!({}),
    };
    let features = [
        plane_foliation("R", 0, 650.0, json!({})),
        fault_at(
            "a",
            [500.0, 500.0, 500.0],
            [1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            THROW,
            keys,
        ),
        layered("A", &["a"]),
    ];
    built(&recipe(&features, &[]))
}

#[test]
fn s4_a_fault_with_a_negative_region_displaces_0_outside_it() {
    let region = json!([{
        "kind": "negative",
        "feature": "R",
        "point": [650.0, 500.0, 500.0],
        "vector": [1.0, 0.0, 0.0],
    }]);
    let free = faulted(None);
    let limited = faulted(Some(region));
    let inside = [600.0, 500.0, 500.0];
    let outside = [700.0, 500.0, 500.0];
    let shift = |engine: &Model, p: [f64; 3]| -> f64 {
        engine.evaluate_fault_displacement("a", &p).expect("shift")[0]
    };
    assert!(shift(&free, outside).abs() > 1.0, "the free fault moves it");
    assert!(shift(&limited, inside).abs() > 1.0, "inside the region");
    assert_eq!(shift(&limited, outside), 0.0, "outside the region");
    // The data of A at x = 700 and x = 900 is outside the region, so the restore does not move
    // it. The field of A changes there.
    let probe = [outside, [900.0, 500.0, 500.0]];
    let before = values(&free, "A", &probe);
    let after = values(&limited, "A", &probe);
    for (a, b) in before.iter().zip(&after) {
        assert!(
            (a - b).abs() > 1e-3,
            "A did not change: {before:?}, {after:?}"
        );
    }
}

// ---------------------------------------------------------------- FR-008, blocked cases

/// The rows of the fold frame: values of coordinate 0 on the plane z = 250, and normal rows of
/// the coordinates 0 and 1.
fn frame_rows() -> Vec<Value> {
    let xs: Vec<f64> = (1..10).map(|i| 100.0 * i as f64).collect();
    let ys = [100.0, 300.0, 500.0, 700.0, 900.0];
    let mut rows = Vec::new();
    let mut points = Vec::new();
    for &x in &xs {
        for &y in &ys {
            points.push([x, y, 250.0]);
            rows.push(json!([x, y, 250.0, x - 500.0, null, null, null, 0]));
        }
    }
    for p in points.iter().step_by(9) {
        rows.push(json!([p[0], p[1], p[2], null, 1, 0, 0, 0]));
        rows.push(json!([p[0], p[1], p[2], null, 0, 1, 0, 1]));
    }
    rows
}

/// A fold frame `name`. `keys` are more keys of the entry.
fn frame_entry(name: &str, keys: Value) -> String {
    let entry = json!({
        "kind": "fold_frame",
        "name": name,
        "settings": {"interpolatortype": "FDI", "nelements": 2000},
        "data_source": {
            "kind": "inline",
            "dataframe": {
                "columns": ["X", "Y", "Z", "val", "vx", "vy", "vz", "coord"],
                "data": frame_rows(),
            },
        },
    });
    with_keys(entry.to_string(), keys)
}

#[test]
fn s4_a_fold_frame_as_a_source_blocks_the_holder_and_the_report_names_it() {
    let features = [
        frame_entry("FF", json!({})),
        holder(
            "HOLD",
            json!([{"kind": "everywhere"}, {"kind": "positive", "feature": "FF"}]),
        ),
        layered("OTHER", &[]),
    ];
    let mut engine = engine(&recipe(&features, &[]));
    let report = engine.update().expect("the update");
    assert!(
        report.blocked.contains(&"HOLD".to_string()),
        "blocked: {:?}",
        report.blocked
    );
    assert!(
        !report.blocked.contains(&"OTHER".to_string()),
        "blocked: {:?}",
        report.blocked
    );
    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.contains("HOLD") && w.contains("region") && w.contains('1')),
        "no text with the holder and the entry index: {:?}",
        report.warnings
    );
    assert!(matches!(
        engine.instructions("HOLD"),
        Err(ModelError::Blocked { ref features }) if features.contains(&"HOLD".to_string())
    ));
    engine
        .evaluate_feature("OTHER", &[300.0, 300.0, 250.0])
        .expect("OTHER is built");
}

#[test]
fn s4_a_region_on_a_fold_kind_stays_blocked() {
    let features = [
        plane_foliation("SRC", 0, 500.0, json!({})),
        frame_entry("FF", json!({"regions": [sign("positive", "SRC", true)]})),
    ];
    let mut engine = engine(&recipe(&features, &[]));
    engine.update().expect("the update");
    assert!(matches!(
        engine.fold_instructions("FF"),
        Err(ModelError::Blocked { ref features }) if features.contains(&"FF".to_string())
    ));
}

/// M has a region and S splays from M. The update builds neither, so their geometry is not
/// used.
#[test]
fn s4_a_region_on_a_splay_main_fault_stays_blocked() {
    let m = fault_at(
        "M",
        [500.0, 500.0, 250.0],
        [1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        50.0,
        json!({"regions": [sign("positive", "SRC", true)]}),
    );
    let s = fault_at(
        "S",
        [500.0, 380.0, 250.0],
        [3.0_f64.sqrt() / 2.0, -0.5, 0.0],
        [0.0, 0.0, 1.0],
        20.0,
        json!({"splays": ["M"]}),
    );
    let features = [m, s, plane_foliation("SRC", 0, 500.0, json!({}))];
    let mut root: Value = serde_json::from_str(&recipe(&features, &[])).expect("recipe text");
    root["model"]["history"] = json!([
        {"kind": "fault", "feature": "M", "acts_on": []},
        {"kind": "fault", "feature": "S", "acts_on": []},
    ]);
    let mut engine = engine(&root.to_string());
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
}

/// A domain fault with the value `(x - 500) + 2 (z - 500)`. Its rows are rows of the table of
/// the model: value rows on the plane (value 0) and normal rows with the unit normal of
/// (1, 0, 2). Return the entry and its rows.
fn tilted_domain_source(name: &str) -> (String, Vec<Value>) {
    let length = 5.0_f64.sqrt();
    let mut rows = Vec::new();
    for x in XS {
        for y in YS {
            let z = 500.0 - (x - 500.0) / 2.0;
            rows.push(json!([
                null, "value", name, x, y, z, 0.0, null, null, null, null
            ]));
            rows.push(json!([
                null,
                "orientation",
                name,
                x,
                y,
                z,
                null,
                1.0 / length,
                0,
                2.0 / length,
                null
            ]));
        }
    }
    let entry = json!({
        "kind": "domain_fault",
        "name": name,
        "settings": {"nelements": 1000, "interpolatortype": "FDI"},
    });
    (entry.to_string(), rows)
}

/// FR-007 difference 2 and OP5 (`SupportField::value_extended`). The support of a domain fault
/// has no domain growth: its nodes start at -200 on each axis. The support of the holder `H`
/// has a domain growth to -300. Outside the support of the source, the engine clamps the point
/// into the support and takes the side from the sign of the clamped value. Python takes the
/// side from the sign of d = (P - point) . vector, and d can have the other sign.
#[test]
fn s4_outside_the_support_the_side_is_the_sign_of_the_clamped_source_value() {
    let (source, rows) = tilted_domain_source("D");
    let region = json!([{
        "kind": "positive",
        "feature": "D",
        "point": [500.0, 500.0, 500.0],
        "vector": [1.0, 0.0, 0.0],
    }]);
    // "N" has the negative entry with the same point and vector. It is the control: H and N
    // have the same data and support, so a point where N has a value is inside that support.
    let negative = json!([{
        "kind": "negative",
        "feature": "D",
        "point": [500.0, 500.0, 500.0],
        "vector": [1.0, 0.0, 0.0],
    }]);
    let features = [source, holder("H", region), holder("N", negative)];
    let engine = built(&recipe(&features, &rows));
    // P is outside the support of D (z = -250 is below -200) and inside the support of H.
    // d = (P - point) . vector = 50 > 0, so Python gives the positive side. The clamped point
    // is (550, 500, -200), with the value 50 - 1400 < 0: the negative side.
    let p = [550.0, 500.0, -250.0];
    // Q is outside the support of D (z = 1250 is above 1200). d = 50 > 0 and the clamped value
    // 50 + 1400 > 0: the positive side, so Python and the engine agree.
    let q = [550.0, 500.0, 1250.0];
    // The source has no value outside its support: the value of D at P is NaN.
    assert!(!has_value(&engine, "D", p), "D has no value at P");
    assert!(
        !has_value(&engine, "H", p),
        "H must have no value at P: the clamped value of D is negative"
    );
    assert!(
        has_value(&engine, "H", q),
        "H must have a value at Q: the clamped value of D is positive"
    );
    // The control: the negative side holds P and not Q.
    assert!(has_value(&engine, "N", p), "N must have a value at P");
    assert!(!has_value(&engine, "N", q), "N must have no value at Q");
}

#[test]
fn s4_a_sign_entry_with_no_feature_is_a_load_error_that_names_the_entry() {
    for kind in ["positive", "negative"] {
        let features = [
            plane_foliation("FLAT", 2, 500.0, json!({})),
            holder("HOLD", json!([{"kind": "everywhere"}, {"kind": kind}])),
        ];
        let text = common::with_fault_events(&recipe(&features, &[]));
        let result =
            Model::from_recipe_str(&text, true, None, Arc::new(StandardFactory), options());
        match result {
            Err(ModelError::Recipe { path, .. }) => {
                assert!(path.contains("HOLD"), "the holder is not named: {path}");
                assert!(
                    path.contains("regions[1]"),
                    "the entry is not named: {path}"
                );
            }
            other => panic!("a Recipe error is expected, found {:?}", other.map(|_| ())),
        }
    }
}
