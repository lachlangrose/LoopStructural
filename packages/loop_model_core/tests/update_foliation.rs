//! Tests of the update that builds foliations from the recipe, with no `JobSource` (spec 017).

#![cfg(feature = "recipe")]

pub mod common;

use std::io::Read;
use std::path::Path;
use std::sync::Arc;

use common::recipe_text_raw;
use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::error::ModelError;
use loop_model_core::recipe::{BoundingBoxEntry, CutEntry, Feature, Keep, RegionEntry, RegionKind};
use loop_model_core::{CellValue, DataTarget, Edit, Relationship, RowEdit, SettingsBlock};
use serde_json::{Value, json};

/// The columns of the table of the model that the group tests use.
const MODEL_COLUMNS: &str =
    r#""columns":["unit","kind","X","Y","Z","val","vx","vy","vz","thickness"]"#;

/// An erosional unconformity event.
const ERODE: &str = r#"{"kind":"unconformity","name":"unc","type":"erode"}"#;

/// The event of the fault "f".
const FAULT_EVENT: &str = r#"{"kind":"fault","feature":"f"}"#;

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
            r#""columns":["X","Y","Z","val","vx","vy","vz"],"data":[{}]}}}}{}}}"#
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
            r#""columns":["X","Y","Z","val","vx","vy","vz","coord"],"data":[{}]}}}}{}}}"#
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

/// The JSON text of a foliation that a group can use as its function: it has no data.
fn declared(name: &str) -> String {
    format!(r#"{{"kind":"foliation","name":"{name}","settings":{{"nelements":1000}}}}"#)
}

/// The JSON text of a unit event. `keys` is the JSON text of more keys, each with a comma.
fn unit(name: &str, id: i64, keys: &str) -> String {
    format!(r#"{{"kind":"unit","name":"{name}","id":{id}{keys}}}"#)
}

/// The keys of a unit that start a group with the declared function `feature`.
fn group_of(feature: &str) -> String {
    format!(r#","group":{{"feature":"{feature}"}}"#)
}

/// The rows of the table of the model for a flat group: the value is `z - level` and the
/// normal points up. All rows are rows of the unit `unit`.
fn flat_rows(unit: &str, level: f64) -> Vec<String> {
    let mut rows = Vec::new();
    for x in [100.0, 500.0, 900.0] {
        for y in [100.0, 500.0, 900.0] {
            for z in [200.0, 500.0, 800.0] {
                let value = z - level;
                rows.push(format!(
                    r#"["{unit}","value",{x},{y},{z},{value},null,null,null,null]"#
                ));
                rows.push(format!(
                    r#"["{unit}","orientation",{x},{y},{z},null,0,0,1,null]"#
                ));
            }
        }
    }
    rows
}

/// A row of the table of the model with the thickness of the unit `unit`.
fn thickness_row(unit: &str, thickness: f64) -> String {
    format!(r#"["{unit}","thickness",null,null,null,null,null,null,null,{thickness}]"#)
}

/// The recipe text with a history. `events` are the JSON texts of the events, oldest first.
/// `rows` are the JSON texts of the rows of the table of the model.
fn with_history(features: &[String], events: &[String], rows: &[String]) -> String {
    let history = format!(r#""history":[{}]"#, events.join(","));
    let mut text = recipe_text_raw(features).replacen(r#""history":[]"#, &history, 1);
    if !rows.is_empty() {
        let table = format!(
            r#""model":{{"data_source":{{"kind":"inline","dataframe":{{{MODEL_COLUMNS},"data":[{}]}}}},"#,
            rows.join(",")
        );
        text = text.replacen(r#""model":{"#, &table, 1);
    }
    text
}

/// The recipe text of the features and the event of the fault "f".
fn with_fault(features: &[String]) -> String {
    with_history(features, &[FAULT_EVENT.to_string()], &[])
}

fn options() -> LoadOptions {
    LoadOptions {
        solved_fields: false,
        threads: 1,
    }
}

/// Make an engine with the real methods and no job source.
fn engine(text: &str) -> Model {
    let text = common::v3::scalar_frames(text);
    Model::from_recipe_str(&text, true, None, Arc::new(StandardFactory), options()).expect("engine")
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
fn assert_flat(engine: &Model, feature: &str, level: f64) {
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
    // The columns are X, Y, Z, val, vx, vy, vz, w, l, u, pair_id.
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
    // A fault is blocked only if it has a link. "f" has a link to the fold frame "g", which
    // cannot be a region source. So "f" is blocked, and the foliation that lists "f" is blocked.
    let linked = fault_with("f", r#","regions":[{"kind":"positive","feature":"g"}]"#);
    let features = [
        linked,
        r#"{"kind":"fold_frame","name":"g","regions":[{"kind":"positive","feature":"clean"}]}"#
            .to_string(),
        flat("faulted", 0.0, r#","faults":["f"]"#, false),
        flat("clean", 0.0, "", false),
    ];
    let mut engine = engine(&common::with_fault_events(&with_fault(&features)));

    let report = engine.update().expect("update");
    assert_eq!(report.built, names(&["clean"]));
    assert_eq!(sorted(report.blocked), names(&["faulted", "g"]));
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
    // Spec 020: the recipe has no `unconformities` list. The group "base" starts above an
    // erode event. Its base value is 500 and its function has values at or above 500 only.
    let features = [
        declared("old"),
        declared("base"),
        flat("clean", 0.0, "", false),
    ];
    let events = [
        unit("lower", 1, &group_of("old")),
        ERODE.to_string(),
        unit(
            "cover",
            2,
            r#","group":{"feature":"base","base_value":500.0}"#,
        ),
    ];
    let mut rows = flat_rows("lower", 0.0);
    rows.extend(flat_rows("cover", 0.0));
    let mut engine = engine(&with_history(&features, &events, &rows));

    let report = engine.update().expect("update");
    assert_eq!(sorted(report.built), names(&["base", "clean", "old"]));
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
    // Spec 020: the reference was -1 for all points (no column). Now the groups give ids.
    assert_eq!(
        engine.evaluate_ids(&column_points(&z)).expect("ids"),
        vec![1, 1, 2, 2]
    );
}

#[test]
fn us1_groups_take_their_function_and_the_younger_group_wins() {
    // Spec 020: the column and its mapping are gone. The history gives the groups. The old
    // unit "lower" has the thickness 300 and "upper" has none (open above). "cover" is the
    // only unit of the younger group.
    let features = [declared("old"), declared("young")];
    let events = [
        unit("lower", 1, &group_of("old")),
        unit("upper", 2, ""),
        ERODE.to_string(),
        unit("cover", 10, &group_of("young")),
    ];
    let mut rows = flat_rows("lower", 0.0);
    rows.extend(flat_rows("cover", 500.0));
    rows.push(thickness_row("lower", 300.0));
    let mut engine = engine(&with_history(&features, &events, &rows));
    engine.update().expect("update");

    let mut points = column_points(&[150.0, 420.0, 730.0]);
    assert_eq!(engine.evaluate_ids(&points).expect("ids"), vec![1, 2, 10]);

    // A point outside the support has no value and no unit.
    points = vec![5000.0, 5000.0, 5000.0];
    assert!(engine.evaluate_feature("old", &points).expect("values")[0].is_nan());
    assert_eq!(engine.evaluate_ids(&points).expect("ids"), vec![-1]);
}

#[test]
fn us1_a_group_with_no_declared_feature_gets_a_function_of_its_name() {
    // Spec 020: the group "Group_0" names no feature, so the history makes the foliation
    // "Group_0" for it.
    let events = [unit(
        "all",
        4,
        r#","group":{"name":"Group_0","settings":{"nelements":1000}}"#,
    )];
    let mut engine = engine(&with_history(&[], &events, &flat_rows("all", 0.0)));
    let report = engine.update().expect("update");
    assert_eq!(report.built, names(&["Group_0"]));

    let points = column_points(&[420.0]);
    assert_eq!(engine.evaluate_ids(&points).expect("ids"), vec![4]);
}

#[test]
fn us1_a_group_with_no_observation_is_blocked_and_blocks_the_ids() {
    // Spec 020: the lookup of ids gives `Blocked` for a group with no function field. The
    // top unit of a group is open above and the basement is below, so a built group gives ids
    // and a blocked group gives none.
    let features = [flat("a", 0.0, "", false), declared("g")];
    let events = [unit("all", 4, &group_of("g"))];
    let mut engine = engine(&with_history(&features, &events, &[]));

    let report = engine.update().expect("update");
    assert_eq!(report.built, names(&["a"]));
    assert_eq!(report.blocked, names(&["g"]));
    assert_flat(&engine, "a", 0.0);
    let points = column_points(&[150.0, 730.0]);
    match engine.evaluate_ids(&points) {
        Err(ModelError::Blocked { features }) => assert_eq!(features, names(&["g"])),
        other => panic!("Blocked is expected, found {other:?}"),
    }
}

#[test]
fn us1_the_top_unit_is_open_above_and_the_basement_is_below() {
    // Spec 020: the old expected id -1 (no unit) is now the id of the basement below the
    // lowest unit, and the top unit has no upper limit.
    let events = [
        r#"{"kind":"basement","id":0}"#.to_string(),
        unit("lower", 1, &group_of("old")),
        unit("upper", 2, ""),
    ];
    let mut rows = flat_rows("lower", 300.0);
    rows.push(thickness_row("lower", 200.0));
    let mut engine = engine(&with_history(&[declared("old")], &events, &rows));
    engine.update().expect("update");

    // The value is z - 300. The lower unit is from 0 to 200 in value: z from 300 to 500.
    let points = column_points(&[150.0, 420.0, 730.0, 990.0]);
    assert_eq!(engine.evaluate_ids(&points).expect("ids"), vec![0, 1, 2, 2]);
}

#[test]
fn us1_two_units_with_the_same_id_are_an_error() {
    // Spec 020: a unit with no id gets an id from the history. Two equal ids are an error.
    let features = [declared("a")];
    let rows = flat_rows("one", 0.0);
    let good = [unit("one", 1, &group_of("a")), unit("two", 2, "")];
    engine(&with_history(&features, &good, &rows))
        .update()
        .expect("units with different ids");

    let bad = [unit("one", 1, &group_of("a")), unit("two", 1, "")];
    assert!(
        Model::from_recipe_str(
            &common::v3::scalar_frames(&with_history(&features, &bad, &rows)),
            true,
            None,
            Arc::new(StandardFactory),
            options()
        )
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
    let recipe = common::v3::v3_recipe(&case.join("recipe.yaml"));
    let mut engine =
        Model::from_recipe_file(&recipe, Arc::new(StandardFactory), options()).expect("engine");
    let report = engine.update().expect("update");
    assert_eq!(report.built, names(&["strati"]));

    let model = &engine.recipe().model;
    let origin = model.bounding_box.origin;
    let side: [f64; 3] = std::array::from_fn(|a| model.bounding_box.maximum[a] - origin[a]);
    let margin = 1e-3 * side.into_iter().fold(0.0, f64::max);
    // The value of this model is z, so each unit boundary is a level of z.
    let snapshot = engine.snapshot();
    let boundaries: Vec<f64> = snapshot
        .groups
        .iter()
        .flat_map(|g| g.boundaries.iter().copied())
        .filter(|v| v.is_finite())
        .collect();
    assert!(!boundaries.is_empty());
    let basement = snapshot.basement.expect("the history has a basement");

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
            // Spec 020: the reference is -1 below `unit_0`. Version 3 gives the basement id.
            let expected = if reference == -1 {
                basement
            } else {
                i64::from(reference)
            };
            different += usize::from(id != expected);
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
fn built(text: &str) -> Model {
    let mut engine = engine(text);
    engine.update().expect("first update");
    engine
}

/// Apply each edit. Each edit is valid.
fn apply(engine: &mut Model, edits: impl IntoIterator<Item = Edit>) {
    for edit in edits {
        engine.edit(edit).expect("a valid edit");
    }
}

/// The bits of the values of a feature at some points.
fn bits(engine: &Model, feature: &str) -> Vec<u64> {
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

/// One group with the function "A": the unit 1 from 0 to 300 and the unit 2 above 300. The
/// thickness of the unit 1 is the row 54 of the table of the model.
fn two_units() -> String {
    let events = [unit("lower", 1, &group_of("A")), unit("upper", 2, "")];
    let mut rows = flat_rows("lower", 0.0);
    rows.push(thickness_row("lower", 300.0));
    with_history(&[declared("A")], &events, &rows)
}

/// The row of the thickness in the table of `two_units`.
const THICKNESS_ROW: usize = 54;

/// Move the boundary of the units of `two_units` to `level`.
fn move_boundary(level: f64) -> [Edit; 1] {
    [Edit::Data {
        target: DataTarget::Model,
        rows: RowEdit::Set {
            row: THICKNESS_ROW,
            column: "thickness".to_string(),
            value: CellValue::Float(level),
        },
    }]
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
    let new = Model::from_recipe_file(&path, Arc::new(StandardFactory), options()).expect("load");
    let expected = new
        .instructions("A")
        .expect("instructions of the new engine");
    let found = engine.instructions("A").expect("instructions");
    assert_eq!(format!("{found:?}"), format!("{expected:?}"));
}

#[test]
fn us2_a_thickness_edit_builds_the_group_function_and_gives_new_ids() {
    // Spec 020: the column edit is gone. A change of a thickness row is a change of the data
    // of the group, so the function of the group is built again.
    let mut engine = built(&two_units());
    let points = column_points(&[150.0, 420.0, 730.0]);
    assert_eq!(engine.evaluate_ids(&points).expect("ids"), vec![1, 2, 2]);
    let a = bits(&engine, "A");

    apply(&mut engine, move_boundary(600.0));
    let report = engine.update().expect("update");
    assert_eq!(report.built, names(&["A"]));
    assert_eq!(engine.evaluate_ids(&points).expect("ids"), vec![1, 1, 2]);
    // The thickness is not a constraint of the solve, so the field does not change.
    assert_eq!(bits(&engine, "A"), a);
}

// Spec 020: the test `us2_unit_edit_is_fast` (SC-004 of spec 017) is removed. An edit of the
// boundary of a unit is now an edit of the history or of a thickness row, and a thickness
// row builds the function again. Task T047 adds the history edits.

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
fn us2_the_function_of_a_group_cannot_be_removed() {
    // Spec 020: a group names its function, so the removal of the function is refused. The
    // old test removed the function and expected the id -1.
    let features = [declared("A"), declared("B")];
    let events = [
        unit("old", 1, &group_of("A")),
        ERODE.to_string(),
        unit("young", 10, &group_of("B")),
    ];
    let mut rows = flat_rows("old", 0.0);
    rows.extend(flat_rows("young", 500.0));
    let mut engine = built(&with_history(&features, &events, &rows));
    let points = column_points(&[150.0, 730.0]);
    assert_eq!(engine.evaluate_ids(&points).expect("ids"), vec![1, 10]);
    let b = bits(&engine, "B");

    match engine.edit(remove("A")) {
        Err(ModelError::InUse { name, users }) => {
            assert_eq!(name, "A");
            assert_eq!(users, names(&["old"]));
        }
        other => panic!("InUse is expected, found {other:?}"),
    }
    let report = engine.update().expect("update");
    assert!(report.built.is_empty(), "built: {:?}", report.built);
    assert_eq!(engine.evaluate_ids(&points).expect("ids"), vec![1, 10]);
    assert_eq!(bits(&engine, "B"), b);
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
fn assert_no_values(engine: &Model, features: &[&str]) {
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
    let mut engine = built(&with_fault(&three_foliations_and_a_fault("")));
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
    let mut engine = engine(&with_fault(&three_foliations_and_a_fault(cut)));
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
fn us2_the_points_of_a_blocked_group_function_have_no_id() {
    // Spec 020: "A" is the function of the older group. "C" is in no group. The old test
    // expected the id -1 for the points of the blocked "A". Now the lookup of ids gives
    // `Blocked`.
    let events = [
        unit("old", 1, &group_of("A")),
        ERODE.to_string(),
        unit("young", 10, &group_of("B")),
    ];
    // "Q" has a `frame` block, so it is blocked from the start.
    let features = [
        declared("A"),
        declared("B"),
        flat("C", 250.0, "", false),
        flat("Q", 0.0, r#","frame":{}"#, false),
    ];
    let mut rows = flat_rows("old", 0.0);
    rows.extend(flat_rows("young", 500.0));
    let mut engine = built(&with_history(&features, &events, &rows));
    let points = column_points(&[150.0, 730.0]);
    assert_eq!(engine.evaluate_ids(&points).expect("ids"), vec![1, 10]);
    let (b, c) = (bits(&engine, "B"), bits(&engine, "C"));

    // Spec 026: a region entry is not a reason by itself, but a blocked source blocks the
    // holder. The region of "A" on the blocked "Q" blocks only "A". It makes no unconformity.
    let region = Relationship::Region {
        target: "A".to_string(),
        entry: RegionEntry {
            feature: Some("Q".to_string()),
            kind: RegionKind::Positive,
            point: None,
            vector: None,
        },
    };
    apply(&mut engine, [Edit::AddRelationship(region)]);
    let report = engine.update().expect("update");
    assert!(report.built.is_empty(), "built: {:?}", report.built);
    assert_eq!(sorted(report.blocked), names(&["A", "Q"]));
    assert!(report.not_built_events.is_empty());
    match engine.evaluate_ids(&points) {
        Err(ModelError::Blocked { features }) => assert_eq!(features, names(&["A"])),
        other => panic!("Blocked is expected, found {other:?}"),
    }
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
