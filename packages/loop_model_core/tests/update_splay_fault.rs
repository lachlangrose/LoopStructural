//! Tests of the update that builds a fault with `splays`, with no `JobSource` (spec 024).
//!
//! The box is 0..1000, 0..1000, 0..500. The main fault M is the plane x = 500. The splay
//! fault S is a plane at 60 degrees to M and splays from M. The foliation F has the faults S
//! and M. The foliation G has no fault. The geometry is the geometry of `_fault_splay` of
//! `tests/model_golden/analytic.py`.

#![cfg(feature = "recipe")]

pub mod common;

use std::sync::Arc;

use common::recipe_text_raw;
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
                "columns": ["X", "Y", "Z", "val", "nx", "ny", "nz", "coord"],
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
    let p0 = [500.0, 380.0, 250.0];
    let strike = [0.5, 3.0_f64.sqrt() / 2.0, 0.0];
    let normal = [3.0_f64.sqrt() / 2.0, -0.5, 0.0];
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
    fault_entry(
        "S",
        20.0,
        &points,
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
                "columns": ["X", "Y", "Z", "val", "nx", "ny", "nz"],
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
    let s_keys = {
        let mut keys = json!({"splays": ["M"]});
        for (key, item) in s_keys.as_object().expect("keys") {
            keys[key] = item.clone();
        }
        keys
    };
    let mut features = vec![
        with_keys(fault_m(), m_keys),
        with_keys(fault_s(), s_keys),
        with_keys(foliation_f(), f_keys),
        foliation_g(),
    ];
    features.extend(others.iter().cloned());
    let mut root: Value = serde_json::from_str(&recipe_text_raw(&features)).expect("recipe text");
    root["model"]["bounding_box"]["maximum"] = json!([1000, 1000, 500]);
    root["model"]["history"] = json!([
        {"kind": "fault", "feature": "M", "acts_on": []},
        {"kind": "fault", "feature": "S", "acts_on": []},
    ]);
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
        json!({"regions": [{"kind": "positive", "feature": "E"}]}),
        json!({}),
        json!({}),
        &[fault_e()],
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
