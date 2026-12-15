//! Tests of the update that builds a fault with `abuts`, with no `JobSource` (spec 023,
//! stage S3).
//!
//! The box is 0..1000, 0..1000, 0..500. The fault B is the plane x = 500 and has no
//! displacement. The fault A is the plane y = 600 for x from 550 to 950. A abuts B.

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

/// The JSON text of a fault with value rows at `points` and 1 normal row at `center`.
/// The profile is uniform: the whole fault moves by `displacement` along the slip vector.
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
            "gx": {"type": "ones"},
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

/// The fault B: the plane x = 500, displacement 0.
fn fault_b() -> String {
    let mut points = Vec::new();
    for y in [100.0, 300.0, 500.0, 700.0, 900.0] {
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
        0.0,
    )
}

/// The fault A: the plane y = 600, displacement 60 along (0, 0, -1).
fn fault_a() -> String {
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
        60.0,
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

/// The foliation F with the fault A and flat layers at the heights 150, 250 and 350.
fn foliation_f() -> String {
    let mut rows = Vec::new();
    let mut add = |x: f64, y: f64| {
        for z in [150.0, 250.0, 350.0] {
            rows.push(json!([x, y, z, z, null, null, null]));
        }
    };
    for x in [100.0, 300.0] {
        for y in [100.0, 300.0, 500.0, 700.0, 900.0] {
            add(x, y);
        }
    }
    for x in [700.0, 900.0] {
        for y in [100.0, 300.0] {
            add(x, y);
        }
    }
    rows.push(json!([100.0, 100.0, 250.0, null, 0, 0, 1]));
    json!({
        "kind": "foliation",
        "name": "F",
        "faults": ["A"],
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
