//! Tests of the fault frame fields on a mesh, the build time of the report and the frame
//! query (spec 021, stage S2).

#![cfg(feature = "recipe")]

pub mod common;

use std::sync::Arc;

use common::recipe_text_raw;
use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::error::ModelError;
use serde_json::json;

/// The throw of each fault of this file, in model units.
const THROW: f64 = 100.0;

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

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// The JSON text of a fault with a plane through (500, 500, 500). `normal` and `slip` are
/// unit vectors at right angles. The data has 9 value rows on the plane and 1 normal row.
/// The profile moves the side of the positive normal by `THROW` along the slip vector.
fn fault(name: &str, normal: [f64; 3], slip: [f64; 3]) -> String {
    fault_at(name, [500.0, 500.0, 500.0], normal, slip)
}

/// The fault of `fault` with a plane through `center`.
fn fault_at(name: &str, center: [f64; 3], normal: [f64; 3], slip: [f64; 3]) -> String {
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
    let entry = json!({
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
                "columns": ["X", "Y", "Z", "val", "nx", "ny", "nz", "coord"],
                "data": rows,
            },
        },
    });
    entry.to_string()
}

/// The data points of a foliation. None is on a plane of a fault of this file.
fn data_points() -> Vec<[f64; 3]> {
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

/// The JSON text of a foliation with the faults `faults` and the method `method`. The value

/// of a row is `value(p)`. The normal rows point up.
fn layered(name: &str, method: &str, faults: &[&str], value: impl Fn([f64; 3]) -> f64) -> String {
    let mut rows = Vec::new();
    for p in data_points() {
        rows.push(json!([p[0], p[1], p[2], value(p), null, null, null]));
        rows.push(json!([p[0], p[1], p[2], null, 0, 0, 1]));
    }
    json!({
        "kind": "foliation",
        "name": name,
        "faults": faults,
        "settings": {"nelements": 1000, "interpolatortype": method},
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

/// Compare 2 lists of values. NaN equals NaN.
#[track_caller]
fn assert_same(a: &[f64], b: &[f64]) {
    assert_eq!(a.len(), b.len());
    for (x, y) in a.iter().zip(b) {
        assert!(
            (x.is_nan() && y.is_nan()) || x == y,
            "left {a:?} differs from right {b:?}"
        );
    }
}

/// A model with the fault `f` and the foliation `A` that it acts on.
fn features() -> Vec<String> {
    vec![
        fault("f", [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
        layered("A", "FDI", &["f"], |p| p[2]),
    ]
}

#[test]
fn s2_build_seconds_has_each_fault_coordinate() {
    let mut engine = engine(&recipe_text_raw(&features()));
    let report = engine.update().expect("update");
    for name in ["f__0", "f__1", "f__2", "A"] {
        let found = report.build_seconds.iter().find(|(n, _)| n == name);
        let (_, seconds) =
            found.unwrap_or_else(|| panic!("no build time for {name}: {:?}", report.build_seconds));
        assert!(
            seconds.is_finite() && *seconds >= 0.0,
            "time of {name}: {seconds}"
        );
    }
}

#[test]
fn s2_frame_coordinate_0_is_the_fault_feature() {
    let engine = built(&recipe_text_raw(&features()));
    let inside = [500.0, 500.0, 500.0, 600.0, 450.0, 520.0];
    let far = [1.0e6, 1.0e6, 1.0e6];
    let mut all = inside.to_vec();
    all.extend_from_slice(&far);
    let frame = engine.evaluate_fault_frame("f", 0, &all).expect("frame 0");
    let feature = engine.evaluate_feature("f", &all).expect("feature");
    assert_same(&frame, &feature);
    for coordinate in [1, 2] {
        let values = engine
            .evaluate_fault_frame("f", coordinate, &all)
            .expect("frame");
        assert_eq!(values.len(), 3);
        assert!(
            values[..2].iter().all(|v| v.is_finite()),
            "coordinate {coordinate}: {values:?}"
        );
        assert!(values[2].is_nan(), "coordinate {coordinate}: {values:?}");
    }
}

#[test]
fn s2_frame_query_errors() {
    let pts = [500.0, 500.0, 500.0];
    let engine = built(&recipe_text_raw(&features()));
    for (fault, coordinate, expected) in [("nope", 0, "nope"), ("A", 0, "A"), ("f", 3, "f__3")] {
        match engine.evaluate_fault_frame(fault, coordinate, &pts) {
            Err(ModelError::UnknownFeature { name }) => assert_eq!(name, expected),
            other => panic!("UnknownFeature is expected, found {other:?}"),
        }
    }
    let engine = engine_before_update();
    let before = engine.evaluate_fault_displacement("f", &pts).unwrap_err();
    let frame = engine.evaluate_fault_frame("f", 0, &pts).unwrap_err();
    assert_eq!(format!("{frame:?}"), format!("{before:?}"));
}

/// A model that has not had an update.
fn engine_before_update() -> Model {
    engine(&recipe_text_raw(&features()))
}
