//! Tests of the edits, the update report, and the save and load of a model with a domain fault
//! event and region entries, with no `JobSource` (spec 026, stages S5; FR-011, FR-012; SC-004,
//! SC-007).
//!
//! The box is 0..1000 on each axis. The domain fault `D` is the plane x = 500. Its positive
//! side has x > 500. The history has the group `GN` (function `N`) in the negative list, and the
//! group `GP` (function `P`) in the positive list. The foliation `F` has a `positive` region
//! on `D` with no point and no vector. The history has an event of the fault `X` that acts on
//! `GP`. `X` is younger than the event of `D`, so `D` does not crop `X`. `X` has a `negative`
//! region on the free foliation `S`, which has nothing to do with `D`. The model of scenario 4
//! has `X` in the positive list of `D`: `D` crops `X`.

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
use loop_model_core::data::{CellValue, DataTarget};
use loop_model_core::edit::{Edit, RowEdit};
use loop_model_core::impact::Effect;
use loop_model_core::recipe::{CutEntry, Keep, RegionEntry, RegionKind};
use loop_model_core::relations::Relationship;
use serde_json::{Value, json};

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

/// The settings of a scalar feature.
fn settings() -> Value {
    json!({
        "nelements": 1000,
        "interpolatortype": "FDI",
        "tol": 1e-10,
        "solver_kwargs": {"rtol": 1e-12},
    })
}

/// The coordinates of the data points of a plane on the two other axes.
const PLANE: [f64; 3] = [150.0, 500.0, 850.0];

/// A row of the model table for the feature `name`. `value` is a value row. `normal` is a
/// normal row.
fn feature_row(name: &str, p: [f64; 3], value: Option<f64>, normal: Option<[f64; 3]>) -> Value {
    let n = normal.map(|n| n.map(Value::from));
    let n = n.unwrap_or([Value::Null, Value::Null, Value::Null]);
    json!([null, null, name, p[0], p[1], p[2], value, n[0], n[1], n[2]])
}

/// The rows of the plane x = 500 of `D`: 9 value rows (value 0) and 9 normal rows (1, 0, 0).
/// The first row is a value row.
fn d_rows() -> Vec<Value> {
    let mut rows = Vec::new();
    for y in PLANE {
        for z in PLANE {
            rows.push(feature_row("D", [500.0, y, z], Some(0.0), None));
            rows.push(feature_row("D", [500.0, y, z], None, Some([1.0, 0.0, 0.0])));
        }
    }
    rows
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

/// A unit event with the id `id` and a group block. The function of the group is the declared
/// feature `feature`, so the block has no settings.
fn unit_event(name: &str, id: i64, thickness: f64, group: &str, feature: &str, base: f64) -> Value {
    json!({
        "kind": "unit",
        "name": name,
        "id": id,
        "thickness": thickness,
        "group": {
            "name": group,
            "feature": feature,
            "mode": "values",
            "base_value": base,
        },
    })
}

/// The entry of a scalar feature that the group uses as its function. It has no data: the rows
/// of its units are in the model table.
fn group_function(name: &str) -> String {
    json!({"kind": "foliation", "name": name, "settings": settings()}).to_string()
}

/// The entry of the foliation `F`: the value is z, in the whole box. It has a `positive`
/// region on `D` with no point and no vector.
fn foliation_f() -> String {
    let mut rows = Vec::new();
    for x in [100.0, 300.0, 700.0, 900.0] {
        for y in [150.0, 350.0, 650.0, 850.0] {
            for z in [200.0, 500.0, 800.0] {
                rows.push(json!([x, y, z, z, null, null, null]));
                rows.push(json!([x, y, z, null, 0, 0, 1]));
            }
        }
    }
    json!({
        "kind": "foliation",
        "name": "F",
        "regions": [{"kind": "positive", "feature": "D"}],
        "settings": settings(),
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

/// The entry of the free foliation `S`: the value is y - 500. It has no relation to `D`.
fn foliation_s() -> String {
    let mut rows = Vec::new();
    for x in [100.0, 300.0, 700.0, 900.0] {
        for y in [150.0, 350.0, 650.0, 850.0] {
            for z in [200.0, 500.0, 800.0] {
                rows.push(json!([x, y, z, y - 500.0, null, null, null]));
                rows.push(json!([x, y, z, null, 0, 1, 0]));
            }
        }
    }
    json!({
        "kind": "foliation",
        "name": "S",
        "settings": settings(),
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

/// The entry of the fault `X`: the plane y = 500 with the normal (0, 1, 0). The positive side
/// moves by 50 along the slip vector (0, 0, -1). It has a `negative` region on `S`.
fn fault_x() -> String {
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
        "name": "X",
        "displacement": 50.0,
        "steps": 10,
        "regions": [{"kind": "negative", "feature": "S"}],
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

/// The recipe text of the model of story 3. With `x_in_list`, the event of `X` is older than the
/// event of `D` and `X` is in the positive list of `D`. Else the event of `X` is younger.
fn story(x_in_list: bool) -> String {
    let features = vec![
        json!({"kind": "domain_fault", "name": "D", "settings": settings()}).to_string(),
        group_function("N"),
        group_function("P"),
        foliation_f(),
        foliation_s(),
        fault_x(),
    ];
    let mut history = vec![
        unit_event("n", 1, 300.0, "GN", "N", 100.0),
        unit_event("p", 2, 150.0, "GP", "P", 150.0),
    ];
    let mut positive = vec!["GP"];
    let x_event = json!({"kind": "fault", "feature": "X", "acts_on": ["GP"]});
    if x_in_list {
        history.push(x_event.clone());
        positive.push("X");
    }
    history.push(json!({
        "kind": "domain_fault",
        "feature": "D",
        "positive": positive,
        "negative": ["GN"],
    }));
    if !x_in_list {
        history.push(x_event);
    }
    let mut root: Value = serde_json::from_str(&recipe_text_raw(&features)).expect("recipe text");
    root["model"]["history"] = Value::Array(history);
    let mut rows = d_rows();
    rows.extend(unit_rows("n", false, [200.0, 300.0]));
    rows.extend(unit_rows("p", true, [200.0, 250.0]));
    root["model"]["data_source"] = json!({
        "kind": "inline",
        "dataframe": {"columns": COLUMNS, "data": rows},
    });
    root.to_string()
}

/// The value of one feature at one point.
fn value(engine: &Model, name: &str, p: [f64; 3]) -> f64 {
    engine.evaluate_feature(name, &p).expect("a value")[0]
}

/// The effects of the last edit, in build order, and the names that the update built.
type Edited = (Vec<(String, Effect)>, Vec<String>);

/// Update a fresh model, make the edits, and give the impact of the last edit and the built
/// names of the second update.
fn edited(engine: &mut Model, edits: Vec<Edit>) -> Edited {
    engine.update().expect("the first update");
    let mut features = Vec::new();
    for edit in edits {
        features = engine.edit(edit).expect("the edit").features;
    }
    let report = engine.update().expect("the update");
    (features, report.built)
}

/// The effect of `name` in `features`.
fn effect_of(features: &[(String, Effect)], name: &str) -> Option<Effect> {
    features
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, effect)| effect.clone())
}

/// Check that `features` has exactly the names and effects `expected`, in any order.
#[track_caller]
fn assert_effects(features: &[(String, Effect)], expected: &[(&str, Effect)]) {
    assert_eq!(features.len(), expected.len(), "effects: {features:?}");
    for (name, effect) in expected {
        assert_eq!(
            effect_of(features, name).as_ref(),
            Some(effect),
            "effect of {name}: {features:?}"
        );
    }
}

/// A sign region entry on `D`, with no point and no vector.
fn sign(kind: RegionKind) -> RegionEntry {
    RegionEntry {
        feature: Some("D".to_string()),
        kind,
        point: None,
        vector: None,
    }
}

/// The edit that adds or removes the region entry `entry` of `target`.
fn region(target: &str, entry: RegionEntry) -> Relationship {
    Relationship::Region {
        target: target.to_string(),
        entry,
    }
}

// ---- SC-004: the edits and the update report (FR-011) ----

#[test]
fn s3_a_data_edit_of_the_domain_fault_solves_only_the_domain_fault() {
    // Scenario 1, in the one model of SC-004. Row 0 of the model table is a value row of D.
    let mut engine = engine(&story(false));
    let edit = Edit::Data {
        target: DataTarget::Model,
        rows: RowEdit::Set {
            row: 0,
            column: "val".to_string(),
            value: CellValue::Float(5.0),
        },
    };
    let (features, built) = edited(&mut engine, vec![edit]);
    assert_effects(
        &features,
        &[
            ("D", Effect::NewSolve),
            ("N", Effect::ExtentOnly),
            ("P", Effect::ExtentOnly),
            ("F", Effect::ExtentOnly),
        ],
    );
    assert_eq!(built, ["D"]);
    // The cropped features still have values on their side.
    assert!(value(&engine, "F", [700.0, 500.0, 250.0]).is_finite());
    assert!(value(&engine, "P", [700.0, 500.0, 200.0]).is_finite());
    assert!(value(&engine, "N", [300.0, 500.0, 250.0]).is_finite());
}

#[test]
fn s3_a_setting_of_the_domain_fault_solves_only_the_domain_fault() {
    // Scenario 1, with a setting.
    let mut engine = engine(&story(false));
    let edit = Edit::Setting {
        feature: "D".to_string(),
        block: loop_model_core::edit::SettingsBlock::Main,
        key: "tol".to_string(),
        value: Some(json!(1e-9)),
    };
    let (features, built) = edited(&mut engine, vec![edit]);
    assert_eq!(effect_of(&features, "D"), Some(Effect::NewSolve));
    assert!(
        features
            .iter()
            .all(|(name, effect)| name == "D" || *effect == Effect::ExtentOnly),
        "effects: {features:?}"
    );
    assert_eq!(built, ["D"]);
}

#[test]
fn s3_a_crop_edit_of_a_foliation_starts_no_solve() {
    // Scenario 2. F gets a crop at the value 100 of D: the points of F with x below 600 have
    // no value. The removal of the crop gives the values back.
    let crop = CutEntry {
        feature: "D".to_string(),
        keep: Keep::Above,
        value: 100.0,
    };
    let relationship = Relationship::Cut {
        target: "F".to_string(),
        entry: crop,
    };
    let mut engine = engine(&story(false));
    engine.update().expect("the first update");
    assert!(value(&engine, "F", [550.0, 500.0, 250.0]).is_finite());

    let impact = engine
        .edit(Edit::AddRelationship(relationship.clone()))
        .expect("the add edit");
    assert_effects(&impact.features, &[("F", Effect::ExtentOnly)]);
    let report = engine.update().expect("the update");
    assert!(report.built.is_empty(), "built: {:?}", report.built);
    assert!(value(&engine, "F", [550.0, 500.0, 250.0]).is_nan());
    assert!(value(&engine, "F", [700.0, 500.0, 250.0]).is_finite());

    let impact = engine
        .edit(Edit::RemoveRelationship(relationship))
        .expect("the remove edit");
    assert_effects(&impact.features, &[("F", Effect::ExtentOnly)]);
    let report = engine.update().expect("the update");
    assert!(report.built.is_empty(), "built: {:?}", report.built);
    assert!(value(&engine, "F", [550.0, 500.0, 250.0]).is_finite());
}

#[test]
fn s3_a_region_edit_of_a_foliation_starts_no_solve() {
    // Scenario 2. F changes from the positive side of D to the negative side.
    let mut engine = engine(&story(false));
    engine.update().expect("the first update");
    assert!(value(&engine, "F", [700.0, 500.0, 250.0]).is_finite());
    assert!(value(&engine, "F", [300.0, 500.0, 250.0]).is_nan());

    let remove = Edit::RemoveRelationship(region("F", sign(RegionKind::Positive)));
    engine.edit(remove).expect("the remove edit");
    let add = Edit::AddRelationship(region("F", sign(RegionKind::Negative)));
    let impact = engine.edit(add).expect("the add edit");
    assert_effects(&impact.features, &[("F", Effect::ExtentOnly)]);
    let report = engine.update().expect("the update");
    assert!(report.built.is_empty(), "built: {:?}", report.built);
    assert!(value(&engine, "F", [700.0, 500.0, 250.0]).is_nan());
    assert!(value(&engine, "F", [300.0, 500.0, 250.0]).is_finite());
}

#[test]
fn s3_a_region_edit_of_a_fault_solves_the_features_that_it_acts_on() {
    // Scenario 3. X acts on GP, so on its function P. X has a new extent and no new solve.
    let mut engine = engine(&story(false));
    // The region of X is a negative region on S with no point and no vector.
    let entry = RegionEntry {
        feature: Some("S".to_string()),
        kind: RegionKind::Negative,
        point: None,
        vector: None,
    };
    let remove = Edit::RemoveRelationship(region("X", entry));
    let framed = RegionEntry {
        feature: Some("S".to_string()),
        kind: RegionKind::Negative,
        point: Some([500.0, 500.0, 500.0]),
        vector: Some([1.0, 0.0, 0.0]),
    };
    let add = Edit::AddRelationship(region("X", framed));
    let (features, built) = edited(&mut engine, vec![remove, add]);
    assert_effects(
        &features,
        &[("X", Effect::ExtentOnly), ("P", Effect::NewSolve)],
    );
    assert_eq!(built, ["P"]);
}

#[test]
fn s3_a_new_solve_of_the_domain_fault_that_crops_a_fault_solves_what_the_fault_acts_on() {
    // Scenario 4. The event of D crops X, because X is in its positive list.
    let mut engine = engine(&story(true));
    let edit = Edit::Data {
        target: DataTarget::Model,
        rows: RowEdit::Set {
            row: 0,
            column: "val".to_string(),
            value: CellValue::Float(5.0),
        },
    };
    let (features, built) = edited(&mut engine, vec![edit]);
    assert_eq!(effect_of(&features, "D"), Some(Effect::NewSolve));
    assert_eq!(effect_of(&features, "X"), Some(Effect::ExtentOnly));
    assert_eq!(effect_of(&features, "P"), Some(Effect::NewSolve));
    assert_eq!(built.len(), 2, "built: {built:?}");
    assert!(built.contains(&"D".to_string()), "built: {built:?}");
    assert!(built.contains(&"P".to_string()), "built: {built:?}");
}

// ---- SC-007: save and load (FR-012) ----

/// A factory that must not be called.
struct PanicFactory;

impl MethodFactory for PanicFactory {
    fn create(&self, _: &str, _: &SupportSpec) -> Result<Box<dyn Interpolator>, CoreError> {
        panic!("a load of solved fields calls no method factory");
    }
}

/// The folder of one test. The test removes it.
fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("update_domain_{tag}_{}", std::process::id()));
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
    Model::from_recipe_file(path, Arc::new(PanicFactory), opts).expect("load")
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

/// The points of the checks, flat. None is on a unit boundary or on the plane x = 500.
fn check_points() -> Vec<f64> {
    let mut points = Vec::new();
    for x in [40.0, 180.0, 320.0, 460.0, 560.0, 700.0, 840.0, 960.0] {
        for y in [100.0, 400.0, 700.0] {
            for z in [50.0, 220.0, 350.0, 500.0, 650.0, 800.0, 950.0] {
                points.extend_from_slice(&[x, y, z]);
            }
        }
    }
    points
}

/// The text of the `__metadata__` entry of a fields file: a 0-d array of UTF-32 text.
fn metadata_text(fields_path: &Path) -> String {
    use std::io::Read;
    let file = std::fs::File::open(fields_path).expect("fields file");
    let mut archive = zip::ZipArchive::new(file).expect("zip");
    let mut bytes = Vec::new();
    archive
        .by_name("__metadata__.npy")
        .expect("metadata entry")
        .read_to_end(&mut bytes)
        .expect("metadata bytes");
    // A version 1 header: 10 bytes, with the header length in bytes 8 and 9.
    let start = 10 + usize::from(u16::from_le_bytes([bytes[8], bytes[9]]));
    bytes[start..]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| char::from_u32(u32::from_le_bytes(*c)).expect("a char"))
        .collect()
}

/// The frames of the region entries in the fields file next to `path`, as
/// (feature, index, point, vector). The file has them in the metadata key `regions`.
fn saved_frames(path: &Path) -> Vec<(String, usize, [f64; 3], [f64; 3])> {
    let text = metadata_text(&path.with_file_name("model.fields.npz"));
    let metadata: Value = serde_json::from_str(&text).expect("metadata JSON");
    let triple = |v: &Value| -> [f64; 3] {
        std::array::from_fn(|i| v[i].as_f64().expect("a finite number"))
    };
    let mut frames = Vec::new();
    let Some(regions) = metadata.get("regions").and_then(Value::as_object) else {
        return frames;
    };
    for (feature, entries) in regions {
        for (index, frame) in entries.as_object().expect("entries") {
            let index = index.parse().expect("an index");
            frames.push((
                feature.clone(),
                index,
                triple(&frame["point"]),
                triple(&frame["vector"]),
            ));
        }
    }
    frames
}

/// Check that the loaded model gives the same values and ids as `engine` and has no stale
/// feature.
#[track_caller]
fn assert_same_model(engine: &Model, loaded: &Model) {
    assert!(loaded.stale().is_empty(), "stale: {:?}", loaded.stale());
    let points = check_points();
    let tol = 1e-8 * 1000.0;
    assert_eq!(
        loaded.evaluate_ids(&points).unwrap(),
        engine.evaluate_ids(&points).unwrap(),
        "unit ids"
    );
    for name in ["D", "N", "P", "F"] {
        let a = engine.evaluate_feature(name, &points).unwrap();
        let b = loaded.evaluate_feature(name, &points).unwrap();
        assert_same_values(name, &a, &b, tol);
    }
    let a = engine.evaluate_displacement(&points).unwrap();
    let b = loaded.evaluate_displacement(&points).unwrap();
    assert_same_values("displacement", &a, &b, tol);
}

#[test]
fn s5_a_saved_model_loads_with_no_solve_and_the_same_values() {
    let mut engine = engine(&story(false));
    engine.update().expect("first update");
    let dir = temp_dir("s5_same");
    let path = dir.join("model.json");
    engine.save_with_fields(&path).expect("save with fields");

    let mut loaded = load_fields(&path);
    assert_same_model(&engine, &loaded);
    // F has points with no value on the negative side of D.
    let points = check_points();
    let f = loaded.evaluate_feature("F", &points).unwrap();
    assert!(f.iter().any(|v| v.is_nan()), "F has points with no value");
    assert!(f.iter().any(|v| v.is_finite()), "F has values");
    // The update has nothing to solve.
    let report = loaded.update().expect("the update of the loaded model");
    assert!(report.built.is_empty(), "built: {:?}", report.built);

    // The frames of the sign entries are in the file. F has no point and no vector in its
    // entry, so the file holds the frame that the engine set.
    let frames = saved_frames(&path);
    let f_frame = frames
        .iter()
        .find(|(feature, index, _, _)| feature == "F" && *index == 0)
        .unwrap_or_else(|| panic!("a frame of F[0]: {frames:?}"));
    assert!(f_frame.2.iter().all(|v| v.is_finite()), "point {f_frame:?}");
    assert!(
        (f_frame.3[0].abs() - 1.0).abs() < 1e-3 && f_frame.3[1].abs() < 1e-3,
        "vector {f_frame:?}"
    );
    assert!(frames.iter().any(|(feature, _, _, _)| feature == "X"));

    // The loaded model saves the same frames.
    let second = dir.join("second").join("model.json");
    std::fs::create_dir_all(second.parent().unwrap()).expect("folder");
    loaded.save_with_fields(&second).expect("second save");
    let again = saved_frames(&second);
    assert_eq!(again.len(), frames.len(), "frames: {again:?}");
    for (a, b) in frames.iter().zip(&again) {
        assert_eq!((&a.0, a.1), (&b.0, b.1));
        assert_same_values("point", &a.2, &b.2, 1e-9);
        assert_same_values("vector", &a.3, &b.3, 1e-9);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn s5_a_fields_file_with_no_regions_key_sets_the_frame_from_the_loaded_fields() {
    let mut engine = engine(&story(false));
    engine.update().expect("first update");
    let dir = temp_dir("s5_no_regions");
    let path = dir.join("model.json");
    engine.save_with_fields(&path).expect("save with fields");
    let frames = saved_frames(&path);

    // Write the fields again with `write_solved_fields`: it writes no `regions` key.
    let text = std::fs::read_to_string(&path).expect("recipe text");
    let digest = loop_model_core::recipe_digest(&text, true).expect("digest");
    let fields_path = path.with_file_name("model.fields.npz");
    let fields = loop_model_core::load_solved_fields(&fields_path, &digest).expect("fields file");
    loop_model_core::write_solved_fields(
        &fields_path,
        &digest,
        &fields.fields,
        &Default::default(),
    )
    .expect("write fields");
    assert!(
        saved_frames(&path).is_empty(),
        "the file has no regions key"
    );

    let mut loaded = load_fields(&path);
    assert_same_model(&engine, &loaded);
    let report = loaded.update().expect("the update of the loaded model");
    assert!(report.built.is_empty(), "built: {:?}", report.built);

    // The frame comes from the loaded fields: a new save has the same frames.
    let second = dir.join("second").join("model.json");
    std::fs::create_dir_all(second.parent().unwrap()).expect("folder");
    loaded.save_with_fields(&second).expect("second save");
    let again = saved_frames(&second);
    assert_eq!(again.len(), frames.len(), "frames: {again:?}");
    for (a, b) in frames.iter().zip(&again) {
        assert_eq!((&a.0, a.1), (&b.0, b.1));
        assert_same_values("point", &a.2, &b.2, 1e-6);
        assert_same_values("vector", &a.3, &b.3, 1e-6);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn s5_a_holder_whose_region_source_is_not_loaded_stays_stale() {
    let mut engine = engine(&story(false));
    engine.update().expect("first update");
    let dir = temp_dir("s5_source_not_loaded");
    let path = dir.join("model.json");
    engine.save_with_fields(&path).expect("save with fields");

    // Write the fields again with no field of D and no `regions` key. F has a region on D with
    // no point and no vector, so F has no frame and its source is not loaded.
    let text = std::fs::read_to_string(&path).expect("recipe text");
    let digest = loop_model_core::recipe_digest(&text, true).expect("digest");
    let fields_path = path.with_file_name("model.fields.npz");
    let fields = loop_model_core::load_solved_fields(&fields_path, &digest).expect("fields file");
    let kept: Vec<_> = fields
        .fields
        .iter()
        .filter(|f| f.name != "D")
        .cloned()
        .collect();
    assert!(kept.len() < fields.fields.len(), "D has a field");
    loop_model_core::write_solved_fields(&fields_path, &digest, &kept, &fields.folds)
        .expect("write fields");

    let loaded = load_fields(&path);
    let stale = loaded.stale();
    assert!(stale.iter().any(|n| n == "F"), "F is stale: {stale:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
