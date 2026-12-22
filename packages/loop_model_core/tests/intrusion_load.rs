//! Test: the load checks and the rows of an intrusion (spec 032, FR-005, FR-009, FR-018).
//!
//! The recipes are version 3 JSON text with inline tables. The group `group_g` has the units
//! `unit_alpha` and `unit_beta`. The intrusion feature is `sill_feature_i`. The intrusion event
//! and its unit are `sill_x`. The names are long so that they cannot match a word of an error text.
//!
//! The rows of an intrusion are read from the job of its feature (`Model::instructions`). The
//! warnings are read from the report of `Model::update`.

#![cfg(feature = "recipe")]

pub mod common;

use common::TestFactory;
use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::error::ModelError;
use loop_model_core::model::build::Table;
use serde_json::{Value, json};
use std::sync::Arc;

/// The length of the diagonal of the bounding box (0 to 1000 on each axis).
fn diagonal() -> f64 {
    3.0_f64.sqrt() * 1000.0
}

/// One row of the model table: unit, kind, position and an optional normal.
type Row = (&'static str, &'static str, [f64; 3], Option<[f64; 3]>);

/// The rows of the units `unit_alpha` and `unit_beta` and of the intrusion `sill_x`.
fn default_rows() -> Vec<Row> {
    vec![
        ("unit_alpha", "inside", [100.0, 100.0, 100.0], None),
        ("unit_beta", "inside", [200.0, 100.0, 100.0], None),
        ("sill_x", "contact", [500.0, 500.0, 500.0], None),
        ("sill_x", "contact", [520.0, 500.0, 500.0], None),
    ]
}

/// The inline table of the rows. `extra` is an additional column that has the same text in each row.
fn table(rows: &[Row], extra: Option<&str>) -> Value {
    let mut columns = vec!["unit", "kind", "X", "Y", "Z", "vx", "vy", "vz"];
    if let Some(name) = extra {
        columns.push(name);
    }
    let data: Vec<Value> = rows
        .iter()
        .map(|(unit, kind, at, normal)| {
            let n = |i: usize| normal.map_or(Value::Null, |n| json!(n[i]));
            let mut row = vec![
                json!(unit),
                json!(kind),
                json!(at[0]),
                json!(at[1]),
                json!(at[2]),
                n(0),
                n(1),
                n(2),
            ];
            if extra.is_some() {
                row.push(json!("tip"));
            }
            Value::Array(row)
        })
        .collect();
    json!({"kind": "inline", "dataframe": {"columns": columns, "data": data}})
}

/// A tabular shape that is valid.
fn tabular() -> Value {
    json!({"type": "tabular", "centre": [500.0, 500.0, 500.0],
        "length": 300.0, "width": 200.0, "thickness": 40.0})
}

/// An intrusion feature that is valid. `change` can edit the object.
fn feature(change: impl FnOnce(&mut Value)) -> Value {
    let mut f = json!({"kind": "intrusion", "name": "sill_feature_i", "host": "group_g",
        "direction": [1.0, 0.0, 0.0], "shape": tabular()});
    change(&mut f);
    f
}

/// The history: the units `unit_alpha` and `unit_beta` in the group `group_g`, then the intrusion event.
fn history() -> Vec<Value> {
    vec![
        json!({"kind": "unit", "name": "unit_alpha", "thickness": 10.0, "group": {"name": "group_g"}}),
        json!({"kind": "unit", "name": "unit_beta", "thickness": 10.0}),
        json!({"kind": "intrusion", "name": "sill_x", "feature": "sill_feature_i"}),
    ]
}

/// The text of a recipe.
fn recipe(history: Vec<Value>, features: Vec<Value>, rows: &[Row], extra: Option<&str>) -> String {
    json!({
        "schema": "LoopStructural.GeologicalModelRecipe",
        "version": 3,
        "model": {
            "bounding_box": {"origin": [0, 0, 0], "maximum": [1000, 1000, 1000], "nsteps": [5, 5, 5]},
            "data_source": table(rows, extra),
            "history": history,
            "features": features,
        },
    })
    .to_string()
}

/// The text of the default recipe with one intrusion feature.
fn with_feature(f: Value) -> String {
    recipe(history(), vec![f], &default_rows(), None)
}

/// Load a model from a recipe text with the test factory.
fn load(text: &str) -> Result<Model, ModelError> {
    let opts = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    Model::from_recipe_str(text, true, None, Arc::new(TestFactory), opts)
}

/// Load a model that is able to update, with the standard factory.
fn load_standard(text: &str) -> Model {
    let opts = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    Model::from_recipe_str(text, true, None, Arc::new(StandardFactory), opts)
        .unwrap_or_else(|e| panic!("the recipe is valid, but the load gives: {e}"))
}

/// Load a recipe that must give an error. The text of the error must have each part.
#[track_caller]
fn assert_load_error(text: &str, parts: &[&str]) {
    match load(text) {
        Ok(_) => panic!("the load must fail (expected parts: {parts:?})"),
        Err(e) => {
            let message = e.to_string();
            for part in parts {
                assert!(
                    message.contains(part),
                    "'{part}' is not in the error: {message}"
                );
            }
        }
    }
}

/// Load a recipe that must be valid.
#[track_caller]
fn model(text: &str) -> Model {
    load(text).unwrap_or_else(|e| panic!("the recipe is valid, but the load gives: {e}"))
}

/// The rows of a table.
fn rows_of(t: &Table, cols: usize) -> Vec<Vec<f64>> {
    if t.values.is_empty() {
        return vec![];
    }
    assert_eq!(t.cols, cols);
    t.values.chunks(cols).map(<[f64]>::to_vec).collect()
}

#[test]
fn load_a_valid_intrusion() {
    let m = model(&with_feature(feature(|_| {})));
    assert!(
        m.instructions("sill_feature_i").is_ok(),
        "the job of the intrusion"
    );
}

#[test]
fn load_error_event_feature_is_not_declared() {
    let text = recipe(history(), vec![], &default_rows(), None);
    assert_load_error(&text, &["sill_x", "sill_feature_i"]);
}

#[test]
fn load_error_host_is_younger_than_the_event() {
    let history = vec![
        json!({"kind": "unit", "name": "unit_alpha", "thickness": 10.0, "group": {"name": "group_g"}}),
        json!({"kind": "unconformity", "name": "E1", "type": "erode"}),
        json!({"kind": "intrusion", "name": "sill_x", "feature": "sill_feature_i"}),
        json!({"kind": "unit", "name": "unit_beta", "thickness": 10.0, "group": {"name": "group_h"}}),
    ];
    let f = feature(|f| f["host"] = json!("group_h"));
    let text = recipe(history, vec![f], &default_rows(), None);
    assert_load_error(&text, &["sill_x", "group_h"]);
}

#[test]
fn load_error_host_is_unknown() {
    let text = with_feature(feature(|f| f["host"] = json!("nowhere")));
    assert_load_error(&text, &["sill_x", "nowhere"]);
}

#[test]
fn load_error_direction_is_zero() {
    let text = with_feature(feature(|f| f["direction"] = json!([0.0, 0.0, 0.0])));
    assert_load_error(&text, &["sill_feature_i", "direction"]);
}

#[test]
fn load_error_thickness_is_zero() {
    let text = with_feature(feature(|f| f["shape"]["thickness"] = json!(0.0)));
    assert_load_error(&text, &["sill_feature_i", "thickness"]);
}

#[test]
fn load_error_radius_is_negative() {
    let shape = json!({"type": "ellipsoid", "centre": [500.0, 500.0, 500.0],
        "radii": [100.0, -1.0, 100.0]});
    let text = with_feature(feature(|f| f["shape"] = shape));
    assert_load_error(&text, &["sill_feature_i", "radii"]);
}

#[test]
fn load_error_method_pli_is_not_supported() {
    let text = with_feature(feature(|f| {
        f["settings"] = json!({"interpolatortype": "PLI"});
    }));
    assert_load_error(&text, &["sill_feature_i", "PLI"]);
}

#[test]
fn load_error_anisotropy_is_negative() {
    let text = with_feature(feature(|f| f["anisotropy"] = json!([0.1, -1.0, 1.0])));
    assert_load_error(&text, &["sill_feature_i", "anisotropy"]);
}

#[test]
fn load_a_host_that_is_an_older_fault_event() {
    let history = vec![
        json!({"kind": "unit", "name": "unit_alpha", "thickness": 10.0, "group": {"name": "group_g"}}),
        json!({"kind": "unit", "name": "unit_beta", "thickness": 10.0}),
        json!({"kind": "fault", "feature": "fault_f", "acts_on": []}),
        json!({"kind": "intrusion", "name": "sill_x", "feature": "sill_feature_i"}),
    ];
    let fault = json!({"kind": "fault", "name": "fault_f", "displacement": 3.0});
    let f = feature(|f| f["host"] = json!("fault_f"));
    let text = recipe(history, vec![fault, f], &default_rows(), None);
    let _ = model(&text);
}

#[test]
fn load_error_screening_is_negative() {
    let text = with_feature(feature(|f| f["screening"] = json!(-1.0)));
    assert_load_error(&text, &["sill_feature_i", "screening"]);
}

#[test]
fn load_error_contact_row_on_a_unit_that_is_not_an_intrusion() {
    let mut rows = default_rows();
    rows.push(("unit_alpha", "contact", [300.0, 300.0, 300.0], None));
    let text = recipe(history(), vec![feature(|_| {})], &rows, None);
    assert_load_error(&text, &["contact", "unit_alpha"]);
}

#[test]
fn load_error_outside_row_on_a_unit_that_is_not_an_intrusion() {
    let mut rows = default_rows();
    rows.push(("unit_beta", "outside", [300.0, 300.0, 300.0], None));
    let text = recipe(history(), vec![feature(|_| {})], &rows, None);
    assert_load_error(&text, &["outside", "unit_beta"]);
}

#[test]
fn load_error_intrusion_has_no_contact_row() {
    let rows: Vec<Row> = default_rows()
        .into_iter()
        .filter(|r| r.1 != "contact")
        .collect();
    let text = recipe(history(), vec![feature(|_| {})], &rows, None);
    assert_load_error(&text, &["sill_x", "contact"]);
}

#[test]
fn rows_contact_gives_a_value_row_of_zero() {
    let m = model(&with_feature(feature(|_| {})));
    let job = m
        .instructions("sill_feature_i")
        .expect("the job of the intrusion");
    let value = rows_of(&job.data.value, 5);
    assert_eq!(value.len(), 2, "one value row for each contact row");
    for row in &value {
        assert_eq!(row[3], 0.0, "the value of a contact is 0");
    }
    assert_eq!(value[0][..3], [500.0, 500.0, 500.0]);
}

#[test]
fn rows_inside_gives_an_inequality_row_below_zero() {
    let mut rows = default_rows();
    rows.push(("sill_x", "inside", [510.0, 500.0, 500.0], None));
    let text = recipe(history(), vec![feature(|_| {})], &rows, None);
    let job = model(&text)
        .instructions("sill_feature_i")
        .expect("the job");
    let inequality = rows_of(&job.data.inequality, 5);
    assert_eq!(inequality.len(), 1);
    assert_eq!(inequality[0][..3], [510.0, 500.0, 500.0]);
    assert!((inequality[0][3] + diagonal()).abs() < 1e-6, "lower is -D");
    assert_eq!(inequality[0][4], 0.0, "upper is 0");
}

#[test]
fn rows_outside_gives_an_inequality_row_above_zero() {
    let mut rows = default_rows();
    rows.push(("sill_x", "outside", [900.0, 900.0, 900.0], None));
    let text = recipe(history(), vec![feature(|_| {})], &rows, None);
    let job = model(&text)
        .instructions("sill_feature_i")
        .expect("the job");
    let inequality = rows_of(&job.data.inequality, 5);
    assert_eq!(inequality.len(), 1);
    assert_eq!(inequality[0][..3], [900.0, 900.0, 900.0]);
    assert_eq!(inequality[0][3], 0.0, "lower is 0");
    assert!((inequality[0][4] - diagonal()).abs() < 1e-6, "upper is D");
}

#[test]
fn rows_orientation_gives_a_normal_row() {
    let mut rows = default_rows();
    rows.push((
        "sill_x",
        "orientation",
        [510.0, 500.0, 500.0],
        Some([0.0, 0.0, 1.0]),
    ));
    let text = recipe(history(), vec![feature(|_| {})], &rows, None);
    let job = model(&text)
        .instructions("sill_feature_i")
        .expect("the job");
    let normal = rows_of(&job.data.normal, 7);
    assert_eq!(normal.len(), 1);
    assert_eq!(normal[0][..3], [510.0, 500.0, 500.0]);
    assert_eq!(normal[0][3..6], [0.0, 0.0, 1.0]);
}

#[test]
fn rows_column_intrusion_side_gives_one_warning() {
    let text = recipe(
        history(),
        vec![feature(|_| {})],
        &default_rows(),
        Some("intrusion_side"),
    );
    let mut m = load_standard(&text);
    let report = m.update().expect("the update");
    let named: Vec<&String> = report
        .warnings
        .iter()
        .filter(|w| w.contains("intrusion_side"))
        .collect();
    assert_eq!(named.len(), 1, "warnings: {:?}", report.warnings);
}

#[test]
fn placeholder_intrusion_is_still_not_built() {
    let history = vec![
        json!({"kind": "unit", "name": "unit_alpha", "thickness": 10.0}),
        json!({"kind": "intrusion", "name": "sill_x"}),
    ];
    let rows: Vec<Row> = vec![("unit_alpha", "inside", [100.0, 100.0, 100.0], None)];
    let text = recipe(history, vec![], &rows, None);
    let mut m = load_standard(&text);
    let report = m.update().expect("the update");
    assert!(
        report.not_built_events.contains(&"sill_x".to_string()),
        "not built: {:?}",
        report.not_built_events
    );
}
