//! Tests of the update that builds foliations from the recipe, with no `JobSource` (spec 017).

#![cfg(feature = "recipe")]

pub mod common;

use std::io::Read;
use std::path::Path;
use std::sync::Arc;

use common::recipe_text_raw;
use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{Engine, LoadOptions};
use loop_model_core::error::ModelError;
use loop_model_core::recipe::ColumnElement;
use serde_json::{Value, json};

/// The empty column of `recipe_text_raw`.
const NO_COLUMN: &str = r#""stratigraphic_column":{"elements":[],"group_mapping":{}}"#;

/// A column marker that separates two groups.
const MARKER: &str = r#"{"name":"unc","unconformity_type":"erode"}"#;

/// The JSON text of a foliation with flat layers: the value is `z - level` and the normal
/// points up. `extra` is the JSON text of more keys, each with a leading comma. With
/// `zero_normal`, the data has one more normal row with a zero vector.
fn flat(name: &str, level: f64, extra: &str, zero_normal: bool) -> String {
    let mut data = Vec::new();
    for x in [100.0, 500.0, 900.0] {
        for y in [100.0, 500.0, 900.0] {
            for z in [200.0, 500.0, 800.0] {
                data.push(format!("[{x},{y},{z},{},null,null,null]", z - level));
                data.push(format!("[{x},{y},{z},null,0,0,1]"));
            }
        }
    }
    if zero_normal {
        data.push("[500,500,500,null,0,0,0]".to_string());
    }
    format!(
        concat!(
            r#"{{"kind":"foliation","name":"{}","settings":{{"nelements":1000}},"#,
            r#""data_source":{{"kind":"inline","dataframe":{{"#,
            r#""columns":["X","Y","Z","val","nx","ny","nz"],"data":[{}]}}}}{}}}"#
        ),
        name,
        data.join(","),
        extra
    )
}

/// The smallest fault entry that the recipe reader accepts.
fn fault(name: &str) -> String {
    format!(r#"{{"kind":"fault","name":"{name}","displacement":50.0}}"#)
}

/// The JSON text of a column unit. `keys` is the JSON text of more keys, each with a comma.
fn unit(name: &str, keys: &str) -> String {
    format!(r#"{{"name":"{name}"{keys}}}"#)
}

/// The recipe text with a column. `elements` is in the order from the bottom.
fn with_column(features: &[String], elements: &[String], mapping: &str) -> String {
    let column = format!(
        r#""stratigraphic_column":{{"elements":[{}],"group_mapping":{{{mapping}}}}}"#,
        elements.join(",")
    );
    recipe_text_raw(features).replacen(NO_COLUMN, &column, 1)
}

fn options() -> LoadOptions {
    LoadOptions {
        solved_fields: false,
        threads: 1,
    }
}

/// Make an engine with the real methods and no job source.
fn engine(text: &str) -> Engine {
    Engine::from_recipe_str(text, true, None, Arc::new(StandardFactory), options()).expect("engine")
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

fn sorted(mut list: Vec<String>) -> Vec<String> {
    list.sort();
    list
}

/// Points on the vertical line through the middle of the box, as 3n values.
fn column_points(z: &[f64]) -> Vec<f64> {
    z.iter().flat_map(|&z| [450.0, 550.0, z]).collect()
}

/// Check that a flat feature has the value `z - level`.
fn assert_flat(engine: &Engine, feature: &str, level: f64) {
    let z = [150.0, 420.0, 730.0];
    let values = engine
        .evaluate_feature(feature, &column_points(&z))
        .expect("values");
    for (v, z) in values.iter().zip(z) {
        assert!((v - (z - level)).abs() < 1.0, "{feature} at z = {z}: {v}");
    }
}

#[test]
fn us1_first_update_builds_each_foliation_and_second_update_builds_nothing() {
    let features = [flat("a", 0.0, "", true), flat("b", 500.0, "", false)];
    let mut engine = engine(&recipe_text_raw(&features));

    let report = engine.update().expect("first update");
    assert_eq!(sorted(report.built), names(&["a", "b"]));
    assert_eq!(report.reports.len(), 2);
    assert!(report.reports.iter().all(|r| r.converged));
    assert!(report.blocked.is_empty());
    assert!(report.not_built_events.is_empty());
    assert_eq!(report.excluded_rows, vec![("a".to_string(), 1)]);
    assert!(engine.stale().is_empty());
    assert_flat(&engine, "a", 0.0);
    assert_flat(&engine, "b", 500.0);

    let again = engine.update().expect("second update");
    assert!(again.built.is_empty(), "built again: {:?}", again.built);
    assert!(again.reports.is_empty());
    assert_flat(&engine, "a", 0.0);
}

#[test]
fn us1_the_report_counts_each_excluded_row_of_a_feature() {
    let mut entry: Value = serde_json::from_str(&flat("a", 0.0, "", false)).expect("entry");
    let frame = &mut entry["data_source"]["dataframe"];
    let columns = frame["columns"].as_array_mut().expect("columns");
    columns.extend(["w", "l", "u", "pair_id"].map(Value::from));
    let data = frame["data"].as_array_mut().expect("data");
    for row in data.iter_mut() {
        let row = row.as_array_mut().expect("row");
        row.resize(11, Value::Null);
    }
    // The columns are X, Y, Z, val, nx, ny, nz, w, l, u, pair_id.
    data.extend([
        // A value that is not finite.
        json!([
            500, 500, 500, "inf", null, null, null, null, null, null, null
        ]),
        // A zero vector.
        json!([500, 500, 500, null, 0, 0, 0, null, null, null, null]),
        // A weight of 0.
        json!([500, 500, 500, 500, null, null, null, 0, null, null, null]),
        // No lower bound and no pair id: the row is in no family. It is not counted.
        json!([500, 500, 500, null, null, null, null, null, null, 1, null]),
    ]);
    let mut engine = engine(&recipe_text_raw(&[entry.to_string()]));

    let report = engine.update().expect("update");
    assert_eq!(report.excluded_rows, vec![("a".to_string(), 3)]);
    assert_flat(&engine, "a", 0.0);
}

#[test]
fn us1_a_fault_blocks_its_foliation_and_the_report_names_both() {
    let features = [
        fault("f"),
        flat("faulted", 0.0, r#","faults":["f"]"#, false),
        flat("clean", 0.0, "", false),
    ];
    let mut engine = engine(&recipe_text_raw(&features));

    let report = engine.update().expect("update");
    assert_eq!(report.built, names(&["clean"]));
    assert_eq!(report.blocked, names(&["faulted"]));
    assert_eq!(report.not_built_events, names(&["f"]));
    assert_flat(&engine, "clean", 0.0);
    assert!(
        engine
            .evaluate_feature("faulted", &column_points(&[500.0]))
            .is_err(),
        "a blocked foliation has no values"
    );

    match engine.evaluate_ids(&column_points(&[500.0])) {
        Err(ModelError::UnsupportedEvents { events }) => assert_eq!(events, names(&["f"])),
        other => panic!("UnsupportedEvents is expected, found {other:?}"),
    }
}

#[test]
fn us1_the_base_of_an_unconformity_is_blocked() {
    let features = [flat("base", 0.0, "", false), flat("clean", 0.0, "", false)];
    let text = recipe_text_raw(&features).replacen(
        r#""model":{"#,
        r#""model":{"unconformities":[{"feature":"base","type":"erosional","value":500.0}],"#,
        1,
    );
    let mut engine = engine(&text);

    let report = engine.update().expect("update");
    assert_eq!(report.built, names(&["clean"]));
    assert_eq!(report.blocked, names(&["base"]));
    assert_eq!(report.not_built_events, names(&["base"]));
    match engine.evaluate_ids(&column_points(&[500.0])) {
        Err(ModelError::UnsupportedEvents { events }) => assert_eq!(events, names(&["base"])),
        other => panic!("UnsupportedEvents is expected, found {other:?}"),
    }
}

#[test]
fn us1_groups_take_the_mapped_feature_and_the_younger_group_wins() {
    let features = [flat("old", 0.0, "", false), flat("young", 500.0, "", false)];
    // The old unit "lower" has no `min_value` (0). "upper" and "cover" have no `max_value`
    // (infinity). "cover" has no `min_value` (0).
    let elements = [
        unit("lower", r#","id":1,"max_value":300"#),
        unit("upper", r#","id":2,"min_value":300"#),
        MARKER.to_string(),
        unit("cover", r#","id":10"#),
    ];
    let mapping = r#""Group_0":"young","Group_1":"old""#;
    let mut engine = engine(&with_column(&features, &elements, mapping));
    engine.update().expect("update");

    let mut points = column_points(&[150.0, 420.0, 730.0]);
    assert_eq!(engine.evaluate_ids(&points).expect("ids"), vec![1, 2, 10]);

    // A point outside the support has no value and no unit.
    points = vec![5000.0, 5000.0, 5000.0];
    assert!(engine.evaluate_feature("old", &points).expect("values")[0].is_nan());
    assert_eq!(engine.evaluate_ids(&points).expect("ids"), vec![-1]);
}

#[test]
fn us1_a_group_with_no_mapping_takes_the_feature_of_its_name() {
    let features = [flat("Group_0", 0.0, "", false)];
    let elements = [unit("all", r#","id":4"#)];
    let mut engine = engine(&with_column(&features, &elements, ""));
    engine.update().expect("update");

    let points = column_points(&[420.0]);
    assert_eq!(engine.evaluate_ids(&points).expect("ids"), vec![4]);
}

#[test]
fn us1_a_group_with_no_feature_gives_no_id() {
    let features = [flat("a", 0.0, "", false)];
    let elements = [unit("all", r#","id":4"#)];
    let mut engine = engine(&with_column(&features, &elements, ""));

    // No group names "a": it is built and it gives no id.
    let report = engine.update().expect("update");
    assert_eq!(report.built, names(&["a"]));
    assert_flat(&engine, "a", 0.0);
    let points = column_points(&[150.0, 730.0]);
    assert_eq!(engine.evaluate_ids(&points).expect("ids"), vec![-1, -1]);
}

#[test]
fn us1_a_unit_with_no_id_is_an_error() {
    let features = [flat("a", 0.0, "", false)];
    let mapping = r#""Group_0":"a""#;

    let good = [unit("all", r#","id":0"#)];
    engine(&with_column(&features, &good, mapping))
        .update()
        .expect("a unit with an id");

    let bad = [unit("all", "")];
    assert!(
        engine(&with_column(&features, &bad, mapping))
            .update()
            .is_err()
    );
}

#[test]
fn us1_evaluate_gradients_gives_the_gradient_of_the_field() {
    let mut engine = engine(&recipe_text_raw(&[flat("a", 0.0, "", false)]));
    engine.update().expect("update");

    let points = [[450.0, 550.0, 420.0], [310.0, 720.0, 730.0]];
    let gradients = engine.evaluate_gradients("a", &points).expect("gradients");
    assert_eq!(gradients.len(), points.len());
    for g in gradients {
        for (found, expected) in g.iter().zip([0.0, 0.0, 1.0]) {
            assert!((found - expected).abs() < 0.01, "gradient {g:?}");
        }
    }
    assert!(matches!(
        engine.evaluate_gradients("none", &points),
        Err(ModelError::UnknownFeature { .. })
    ));
}

/// Read the array `ids` of an npz file. The array is in C order with the shape `cells`.
fn reference_ids(path: &Path, cells: [usize; 3]) -> Vec<i32> {
    let file = std::fs::File::open(path).expect("npz file");
    let mut archive = zip::ZipArchive::new(file).expect("zip");
    let mut bytes = Vec::new();
    archive
        .by_name("ids.npy")
        .expect("ids")
        .read_to_end(&mut bytes)
        .expect("bytes of ids");
    let npy = npyz::NpyFile::new(bytes.as_slice()).expect("npy");
    assert_eq!(npy.shape(), cells.map(|n| n as u64));
    assert_eq!(npy.order(), npyz::Order::C);
    npy.into_vec::<i32>().expect("int32 values")
}

/// SC-002: the unit ids of `an_flat_layers` agree with the reference of the Python engine.
#[test]
fn us1_an_flat_layers_gives_the_reference_unit_ids() {
    // The grid of `GRID_CELLS` in `tests/model_golden/measures.py`.
    const CELLS: [usize; 3] = [100, 100, 50];
    let case =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/model_golden/cases/an_flat_layers");
    let mut engine = Engine::from_recipe_file(
        &case.join("recipe.yaml"),
        Arc::new(StandardFactory),
        options(),
    )
    .expect("engine");
    let report = engine.update().expect("update");
    assert_eq!(report.built, names(&["strati"]));

    let model = &engine.recipe().model;
    let origin = model.bounding_box.origin;
    let side: [f64; 3] = std::array::from_fn(|a| model.bounding_box.maximum[a] - origin[a]);
    let margin = 1e-3 * side.into_iter().fold(0.0, f64::max);
    // The value of this model is z, so each unit boundary is a level of z.
    let boundaries: Vec<f64> = model
        .stratigraphic_column
        .elements
        .iter()
        .filter_map(|e| match e {
            ColumnElement::Unit(u) => Some([u.min_value, u.max_value]),
            ColumnElement::Unconformity(_) => None,
        })
        .flatten()
        .flatten()
        .filter(|v| v.is_finite())
        .collect();
    assert!(!boundaries.is_empty());

    // The cell centres, x slowest.
    let centre = |a: usize, i: usize| origin[a] + (i as f64 + 0.5) * (side[a] / CELLS[a] as f64);
    let mut points = Vec::with_capacity(3 * CELLS.iter().product::<usize>());
    for i in 0..CELLS[0] {
        for j in 0..CELLS[1] {
            for k in 0..CELLS[2] {
                points.extend([centre(0, i), centre(1, j), centre(2, k)]);
            }
        }
    }

    let ids = engine.evaluate_ids(&points).expect("ids");
    let expected = reference_ids(&case.join("reference.npz"), CELLS);
    assert_eq!(ids.len(), expected.len());
    let (mut compared, mut different) = (0, 0);
    for ((p, &id), &reference) in points.as_chunks::<3>().0.iter().zip(&ids).zip(&expected) {
        if boundaries.iter().all(|b| (p[2] - b).abs() > margin) {
            compared += 1;
            different += usize::from(id != i64::from(reference));
        }
    }
    assert!(compared > 0, "no point is compared");
    assert_eq!(different, 0, "{different} of {compared} ids are different");
}
