//! Tests of the update that builds foliations from the recipe, with no `JobSource` (spec 017).

#![cfg(feature = "recipe")]

pub mod common;

use std::io::Read;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use common::recipe_text_raw;
use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{Engine, LoadOptions};
use loop_model_core::error::ModelError;
use loop_model_core::recipe::{
    BoundingBoxEntry, ColumnElement, CutEntry, Feature, Keep, RegionEntry, RegionKind, UnitEntry,
};
use loop_model_core::{
    CellValue, ColumnEdit, DataTarget, Edit, Relationship, RowEdit, SettingsBlock,
};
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

/// A fault entry with data: 9 points on the plane x = 500, a normal row and a slip row.
/// `extra` is more JSON keys, with a comma at the start.
fn fault_with(name: &str, extra: &str) -> String {
    let mut rows = Vec::new();
    for y in [100.0, 500.0, 900.0] {
        for z in [200.0, 500.0, 800.0] {
            rows.push(format!("[500,{y},{z},0,null,null,null,0]"));
        }
    }
    rows.push("[500,500,500,null,1,0,0,0]".to_string());
    rows.push("[500,500,500,null,0,0,1,1]".to_string());
    format!(
        concat!(
            r#"{{"kind":"fault","name":"{}","displacement":50.0,"#,
            r#""data_source":{{"kind":"inline","dataframe":{{"#,
            r#""columns":["X","Y","Z","val","nx","ny","nz","coord"],"data":[{}]}}}}{}}}"#
        ),
        name,
        rows.join(","),
        extra
    )
}

/// A fault entry with data and no link.
fn fault(name: &str) -> String {
    fault_with(name, "")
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
    // A fault is blocked only if it has a link (spec 019). "f" has a link to "g". So "f" and
    // "g" are blocked, and the foliation that lists "f" is blocked.
    let linked = fault_with("f", r#","faults":["g"]"#);
    let features = [
        linked,
        fault("g"),
        flat("faulted", 0.0, r#","faults":["f"]"#, false),
        flat("clean", 0.0, "", false),
    ];
    let mut engine = engine(&recipe_text_raw(&features));

    let report = engine.update().expect("update");
    assert_eq!(report.built, names(&["clean"]));
    assert_eq!(report.blocked, names(&["faulted"]));
    assert_eq!(sorted(report.not_built_events), names(&["f", "g"]));
    assert_flat(&engine, "clean", 0.0);
    assert!(
        engine
            .evaluate_feature("faulted", &column_points(&[500.0]))
            .is_err(),
        "a blocked foliation has no values"
    );

    match engine.evaluate_ids(&column_points(&[500.0])) {
        Err(ModelError::UnsupportedEvents { events }) => {
            assert_eq!(sorted(events), names(&["f", "g"]));
        }
        other => panic!("UnsupportedEvents is expected, found {other:?}"),
    }
}

#[test]
fn us1_the_base_of_an_unconformity_is_built_with_values_on_its_side_only() {
    let features = [flat("base", 0.0, "", false), flat("clean", 0.0, "", false)];
    let text = recipe_text_raw(&features).replacen(
        r#""model":{"#,
        r#""model":{"unconformities":[{"feature":"base","type":"erosional","value":500.0}],"#,
        1,
    );
    let mut engine = engine(&text);

    let report = engine.update().expect("update");
    assert_eq!(sorted(report.built), names(&["base", "clean"]));
    assert!(report.blocked.is_empty(), "blocked: {:?}", report.blocked);
    assert!(report.not_built_events.is_empty());
    // The value of `base` is z. An erosional base keeps the points at or above 500.
    let z = [150.0, 420.0, 580.0, 730.0];
    let values = engine
        .evaluate_feature("base", &column_points(&z))
        .expect("values");
    for (v, z) in values.iter().zip(z) {
        if z < 500.0 {
            assert!(v.is_nan(), "base at z = {z}: {v}");
        } else {
            assert!((v - z).abs() < 1.0, "base at z = {z}: {v}");
        }
    }
    assert_flat(&engine, "clean", 0.0);
    // The recipe has no column, so no point has a unit.
    assert_eq!(
        engine.evaluate_ids(&column_points(&z)).expect("ids"),
        vec![-1; z.len()]
    );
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

// ---------------------------------------------------------------- user story 2

/// The foliations "A" (level 0) and "B" (level 500), with no column.
fn two_foliations() -> String {
    recipe_text_raw(&[flat("A", 0.0, "", false), flat("B", 500.0, "", false)])
}

/// Make an engine and run its first update.
fn built(text: &str) -> Engine {
    let mut engine = engine(text);
    engine.update().expect("first update");
    engine
}

/// Apply each edit. Each edit is valid.
fn apply(engine: &mut Engine, edits: impl IntoIterator<Item = Edit>) {
    for edit in edits {
        engine.edit(edit).expect("a valid edit");
    }
}

/// The bits of the values of a feature at some points.
fn bits(engine: &Engine, feature: &str) -> Vec<u64> {
    engine
        .evaluate_feature(feature, &column_points(&[150.0, 420.0, 730.0]))
        .expect("values")
        .into_iter()
        .map(f64::to_bits)
        .collect()
}

fn set_cell(feature: &str, row: usize, column: &str, value: CellValue) -> Edit {
    Edit::Data {
        target: DataTarget::Feature(feature.to_string()),
        rows: RowEdit::Set {
            row,
            column: column.to_string(),
            value,
        },
    }
}

fn setting(feature: &str, key: &str, value: Value) -> Edit {
    Edit::Setting {
        feature: feature.to_string(),
        block: SettingsBlock::Main,
        key: key.to_string(),
        value: Some(value),
    }
}

/// Add a flat foliation with inline data.
fn add_flat(name: &str, level: f64) -> Edit {
    let entry: Feature = serde_json::from_str(&flat(name, level, "", false)).expect("entry");
    Edit::AddFeature {
        entry: Box::new(entry),
        data: None,
    }
}

fn remove(name: &str) -> Edit {
    Edit::RemoveFeature {
        name: name.to_string(),
    }
}

/// The cut of "A" by the fault "f". It blocks "A".
fn cut_of_a() -> Relationship {
    Relationship::Cut {
        target: "A".to_string(),
        entry: CutEntry {
            feature: "f".to_string(),
            keep: Keep::Below,
            value: 0.0,
        },
    }
}

/// One group of the feature "A": the unit 1 from 0 to 300 and the unit 2 above 300.
fn two_units() -> String {
    let elements = [
        unit("lower", r#","uuid":"u1","id":1,"max_value":300"#),
        unit("upper", r#","uuid":"u2","id":2,"min_value":300"#),
    ];
    let features = [flat("A", 0.0, "", false)];
    with_column(&features, &elements, r#""Group_0":"A""#)
}

/// Move the boundary of the units of `two_units` to `level`.
fn move_boundary(level: f64) -> [Edit; 2] {
    let replace = |name: &str, uuid: &str, id: i64, min: Option<f64>, max: Option<f64>| {
        Edit::Column(ColumnEdit::Replace {
            uuid: uuid.to_string(),
            element: ColumnElement::Unit(UnitEntry {
                colour: None,
                id: Some(id),
                max_value: max,
                min_value: min,
                name: name.to_string(),
                thickness: None,
                uuid: Some(uuid.to_string()),
            }),
        })
    };
    [
        replace("lower", "u1", 1, None, Some(level)),
        replace("upper", "u2", 2, Some(level), None),
    ]
}

#[test]
fn us2_a_data_edit_builds_only_the_edited_foliation() {
    let mut engine = built(&two_foliations());
    let (a, b) = (bits(&engine, "A"), bits(&engine, "B"));

    // Row 0 is a value row. Its value was z - 0 = 200.
    apply(
        &mut engine,
        [set_cell("A", 0, "val", CellValue::Float(350.0))],
    );
    let report = engine.update().expect("update");
    assert_eq!(report.built, names(&["A"]));
    assert_eq!(report.reports.len(), 1);
    assert!(engine.stale().is_empty());
    assert_ne!(bits(&engine, "A"), a, "the data edit changes A");
    assert_eq!(bits(&engine, "B"), b);

    // A new engine of the saved recipe makes the same instructions.
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("us2_data_edit_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("folder");
    let path = dir.join("model.yaml");
    engine.save(&path).expect("save");
    let new = Engine::from_recipe_file(&path, Arc::new(StandardFactory), options()).expect("load");
    let expected = new
        .instructions("A")
        .expect("instructions of the new engine");
    let found = engine.instructions("A").expect("instructions");
    assert_eq!(format!("{found:?}"), format!("{expected:?}"));
}

#[test]
fn us2_a_unit_value_edit_builds_nothing_and_gives_new_ids() {
    let mut engine = built(&two_units());
    let points = column_points(&[150.0, 420.0, 730.0]);
    assert_eq!(engine.evaluate_ids(&points).expect("ids"), vec![1, 2, 2]);
    let a = bits(&engine, "A");

    apply(&mut engine, move_boundary(600.0));
    let report = engine.update().expect("update");
    assert!(report.built.is_empty(), "built: {:?}", report.built);
    assert!(report.reports.is_empty(), "a column edit solves nothing");
    assert_eq!(engine.evaluate_ids(&points).expect("ids"), vec![1, 1, 2]);
    assert_eq!(bits(&engine, "A"), a);
}

/// SC-004. Run with `--release -- --ignored`. The reference computer is an Apple M2 Pro.
#[test]
#[ignore = "a time limit that depends on the computer"]
fn us2_unit_edit_is_fast() {
    let mut engine = built(&two_units());
    apply(&mut engine, move_boundary(600.0));

    let start = Instant::now();
    let report = engine.update().expect("update");
    let time = start.elapsed();
    println!("update after a unit value edit: {time:?}");
    assert!(report.built.is_empty());
    assert!(time.as_secs_f64() < 0.010, "{time:?}");
}

#[test]
fn us2_an_added_foliation_is_the_only_build() {
    let mut engine = built(&two_foliations());
    let (a, b) = (bits(&engine, "A"), bits(&engine, "B"));

    apply(&mut engine, [add_flat("C", 250.0)]);
    let report = engine.update().expect("update");
    assert_eq!(report.built, names(&["C"]));
    assert_flat(&engine, "C", 250.0);
    assert_eq!(bits(&engine, "A"), a);
    assert_eq!(bits(&engine, "B"), b);
}

#[test]
fn us2_the_points_of_a_removed_foliation_of_a_group_have_no_id() {
    // "A" is the older group. The unit of "B" starts at z = 500.
    let features = [flat("A", 0.0, "", false), flat("B", 500.0, "", false)];
    let elements = [
        unit("old", r#","id":1"#),
        MARKER.to_string(),
        unit("young", r#","id":10"#),
    ];
    let mapping = r#""Group_0":"B","Group_1":"A""#;
    let mut engine = built(&with_column(&features, &elements, mapping));
    let points = column_points(&[150.0, 730.0]);
    assert_eq!(engine.evaluate_ids(&points).expect("ids"), vec![1, 10]);
    let b = bits(&engine, "B");

    apply(&mut engine, [remove("A")]);
    let report = engine.update().expect("update");
    assert!(report.built.is_empty(), "built: {:?}", report.built);
    assert_eq!(engine.evaluate_ids(&points).expect("ids"), vec![-1, 10]);
    assert_eq!(bits(&engine, "B"), b);
    assert!(
        engine
            .evaluate_feature("A", &column_points(&[500.0]))
            .is_err()
    );
}

#[test]
fn us2_a_removed_foliation_that_is_added_again_is_built_again() {
    // With an update between the two edits, and with none.
    for update_between in [true, false] {
        let mut engine = built(&two_foliations());
        let b = bits(&engine, "B");

        apply(&mut engine, [remove("A")]);
        if update_between {
            let report = engine.update().expect("update after the removal");
            assert!(report.built.is_empty(), "built: {:?}", report.built);
        }
        apply(&mut engine, [add_flat("A", 250.0)]);
        let report = engine.update().expect("update");
        assert_eq!(report.built, names(&["A"]));
        assert_flat(&engine, "A", 250.0);
        assert_eq!(bits(&engine, "B"), b);
    }
}

#[test]
fn us2_a_box_edit_builds_each_foliation() {
    let mut engine = built(&two_foliations());

    let entry = BoundingBoxEntry {
        maximum: [1000.0, 1000.0, 1200.0],
        ..engine.recipe().model.bounding_box.clone()
    };
    apply(&mut engine, [Edit::BoundingBox(entry)]);
    let report = engine.update().expect("update");
    assert_eq!(sorted(report.built), names(&["A", "B"]));
    assert_flat(&engine, "A", 0.0);
    assert_flat(&engine, "B", 500.0);
}

/// Check that each foliation has no values.
fn assert_no_values(engine: &Engine, features: &[&str]) {
    for feature in features {
        assert!(
            engine
                .evaluate_feature(feature, &column_points(&[500.0]))
                .is_err(),
            "{feature} is blocked: it has no values"
        );
    }
}

/// The foliations "A" (level 0), "B" (level 500) and "C" (level 250). `extra` is for "A".
fn three_foliations(extra: &str) -> [String; 3] {
    [
        flat("A", 0.0, extra, false),
        flat("B", 500.0, "", false),
        flat("C", 250.0, "", false),
    ]
}

/// The foliations of `three_foliations` and the fault "f".
fn three_foliations_and_a_fault(extra: &str) -> Vec<String> {
    let mut features = three_foliations(extra).to_vec();
    features.push(fault("f"));
    features
}

#[test]
fn us2_a_blocked_foliation_has_no_values_and_the_removal_of_its_cut_builds_it() {
    // "B" and "C" have no relationship.
    let mut engine = built(&recipe_text_raw(&three_foliations_and_a_fault("")));
    let (a, b, c) = (bits(&engine, "A"), bits(&engine, "B"), bits(&engine, "C"));

    // "A" was built before. It is now blocked: it has a cut by a fault. This is not a
    // failure.
    apply(&mut engine, [Edit::AddRelationship(cut_of_a())]);
    let edited = engine.definition().clone();
    for _ in 0..2 {
        let report = engine.update().expect("a blocked foliation is no failure");
        assert!(report.built.is_empty(), "built: {:?}", report.built);
        assert_eq!(report.blocked, names(&["A"]));
        assert_no_values(&engine, &["A"]);
        assert_eq!(bits(&engine, "B"), b);
        assert_eq!(bits(&engine, "C"), c);
        assert!(*engine.definition() == edited, "the edit stays");
    }

    apply(&mut engine, [Edit::RemoveRelationship(cut_of_a())]);
    let report = engine.update().expect("update");
    assert_eq!(report.built, names(&["A"]));
    assert!(report.blocked.is_empty());
    assert_eq!(bits(&engine, "A"), a);
    assert_eq!(bits(&engine, "B"), b);
    assert_eq!(bits(&engine, "C"), c);
}

#[test]
fn us2_the_removal_of_the_last_cut_of_a_new_engine_builds_the_foliation() {
    let cut = r#","cut_by":[{"feature":"f","keep":"below","value":0.0}]"#;
    let mut engine = engine(&recipe_text_raw(&three_foliations_and_a_fault(cut)));
    let report = engine.update().expect("first update");
    // The fault "f" has no link, so the engine builds it.
    assert_eq!(sorted(report.built), names(&["B", "C", "f"]));
    assert_eq!(report.blocked, names(&["A"]));
    assert_no_values(&engine, &["A"]);
    let (b, c) = (bits(&engine, "B"), bits(&engine, "C"));

    apply(&mut engine, [Edit::RemoveRelationship(cut_of_a())]);
    let report = engine.update().expect("update");
    assert_eq!(report.built, names(&["A"]));
    assert_flat(&engine, "A", 0.0);
    assert_flat(&engine, "B", 500.0);
    assert_eq!(bits(&engine, "B"), b);
    assert_eq!(bits(&engine, "C"), c);
}

#[test]
fn us2_the_points_of_a_blocked_foliation_of_a_group_have_no_id() {
    // "A" is the older group. The unit of "B" starts at z = 500. "C" is in no group.
    let elements = [
        unit("old", r#","id":1"#),
        MARKER.to_string(),
        unit("young", r#","id":10"#),
    ];
    let mapping = r#""Group_0":"B","Group_1":"A""#;
    let mut engine = built(&with_column(&three_foliations(""), &elements, mapping));
    let points = column_points(&[150.0, 730.0]);
    assert_eq!(engine.evaluate_ids(&points).expect("ids"), vec![1, 10]);
    let (b, c) = (bits(&engine, "B"), bits(&engine, "C"));

    // A region blocks only its target. It makes no unconformity.
    let region = Relationship::Region {
        target: "A".to_string(),
        entry: RegionEntry {
            feature: Some("C".to_string()),
            kind: RegionKind::Positive,
            point: None,
            vector: None,
        },
    };
    apply(&mut engine, [Edit::AddRelationship(region)]);
    let report = engine.update().expect("update");
    assert!(report.built.is_empty(), "built: {:?}", report.built);
    assert_eq!(report.blocked, names(&["A"]));
    assert!(report.not_built_events.is_empty());
    assert_eq!(engine.evaluate_ids(&points).expect("ids"), vec![-1, 10]);
    assert_no_values(&engine, &["A"]);
    assert_eq!(bits(&engine, "B"), b);
    assert_eq!(bits(&engine, "C"), c);
}

/// Make three built foliations. Then apply good edits and the edits `bad` of "B". The
/// update must fail and undo all of them. Return its error.
fn failed_update(bad: Vec<Edit>) -> ModelError {
    let features = [
        flat("A", 0.0, "", false),
        flat("B", 500.0, "", false),
        flat("C", 250.0, "", false),
    ];
    let mut engine = engine(&recipe_text_raw(&features));
    // The revision of "C" is 1. The undo must give it back.
    engine.mark_changed("C").expect("mark C");
    engine.update().expect("first update");
    let definition = engine.definition().clone();
    let values = ["A", "B", "C"].map(|name| bits(&engine, name));

    // "A" is before "B" and "D" is after "B" in the build order.
    apply(
        &mut engine,
        [
            set_cell("A", 0, "val", CellValue::Float(350.0)),
            remove("C"),
            add_flat("D", 100.0),
        ],
    );
    apply(&mut engine, bad);
    let error = engine.update().expect_err("the update must fail");

    assert!(
        *engine.definition() == definition,
        "the edits are not undone: {error}"
    );
    assert!(engine.stale().is_empty(), "stale: {:?}", engine.stale());
    assert_eq!(engine.revision("C"), Some(1));
    assert_eq!(engine.revision("D"), None);
    assert_eq!(["A", "B", "C"].map(|name| bits(&engine, name)), values);
    assert!(matches!(
        engine.evaluate_feature("D", &column_points(&[500.0])),
        Err(ModelError::UnknownFeature { .. })
    ));

    // No edit is pending.
    let report = engine.update().expect("update after the failure");
    assert!(report.built.is_empty(), "built: {:?}", report.built);
    assert_eq!(["A", "B", "C"].map(|name| bits(&engine, name)), values);
    error
}

#[test]
fn us2_a_bad_setting_undoes_all_pending_edits() {
    match failed_update(vec![setting("B", "solver", json!("lu"))]) {
        ModelError::Instructions { feature, reason } => {
            assert_eq!(feature, "B");
            assert!(reason.contains("solver"), "{reason}");
        }
        other => panic!("Instructions is expected, found {other:?}"),
    }
}

#[test]
fn us2_a_foliation_with_no_data_undoes_all_pending_edits() {
    // Keep only the first row, a value row, and remove its value.
    let bad = vec![
        Edit::Data {
            target: DataTarget::Feature("B".to_string()),
            rows: RowEdit::Remove((1..54).collect()),
        },
        set_cell("B", 0, "val", CellValue::Null),
    ];
    match failed_update(bad) {
        ModelError::Instructions { feature, reason } => {
            assert_eq!(feature, "B");
            assert!(reason.contains("no data"), "{reason}");
        }
        other => panic!("Instructions is expected, found {other:?}"),
    }
}

#[test]
fn us2_a_solve_that_does_not_converge_undoes_all_pending_edits() {
    match failed_update(vec![setting("B", "solver_kwargs", json!({"maxiter": 1}))]) {
        ModelError::NoConvergence { feature } => assert_eq!(feature, "B"),
        other => panic!("NoConvergence is expected, found {other:?}"),
    }
}

#[test]
fn us2_a_mark_stays_after_a_failed_update() {
    let mut engine = built(&two_foliations());
    engine.mark_changed("A").expect("mark A");
    apply(&mut engine, [setting("B", "solver", json!("lu"))]);

    assert!(engine.update().is_err());
    assert_eq!(engine.stale(), names(&["A"]));
    let report = engine.update().expect("update");
    assert_eq!(report.built, names(&["A"]));
}
