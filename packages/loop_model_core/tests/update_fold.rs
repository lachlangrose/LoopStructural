//! Tests of the update after each edit of a fold and of the faulted fold (spec 025, S6).
//!
//! The base model `fold()` has the geometry of `an_fold` of `tests/model_golden/analytic.py`: a
//! fold frame `s1` (FDI), a folded foliation `s0` (DFI) and a flat foliation `g` (FDI). The box
//! is 0..1000 on each axis. The fold has the amplitude 50 and the wavelength 500 along x.

#![cfg(feature = "recipe")]

pub mod common;

use std::f64::consts::TAU;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use common::{recipe_text_raw, with_fault_events};
use loop_common_core::error::CoreError;
use loop_common_core::factory::{MethodFactory, SupportSpec};
use loop_common_core::interpolator::Interpolator;
use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::error::ModelError;
use loop_model_core::recipe::{RegionEntry, RegionKind};
use loop_model_core::{
    CellValue, DataTarget, Edit, FoldReport, ProfileSource, Relationship, RowEdit, SettingsBlock,
};
use serde_json::{Map, Value, json};

/// The amplitude of the fold.
const AMP: f64 = 50.0;
/// The wavelength of the fold.
const WL: f64 = 500.0;

fn options() -> LoadOptions {
    LoadOptions {
        solved_fields: false,
        threads: 1,
    }
}

/// Make an engine with the real methods and no job source. Each fault gets a history event
/// that acts on no group.
fn engine(text: &str) -> Model {
    let text = common::v3::scalar_frames(&with_fault_events(text));
    Model::from_recipe_str(&text, true, None, Arc::new(StandardFactory), options()).expect("engine")
}

/// Make an engine and do the first update.
fn built(text: &str) -> Model {
    let mut model = engine(text);
    model.update().expect("the first update");
    assert!(model.stale().is_empty(), "stale: {:?}", model.stale());
    model
}

/// The rows of the fold frame `s1`: values of coordinate 0 on the plane z = 250, and normal
/// rows of the coordinates 0 and 1.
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

/// The rows of the folded foliation `s0`: 3 folded layers and normal rows on the middle one.
fn fold_rows() -> Vec<Value> {
    let xs: Vec<f64> = (1..10).map(|i| 100.0 * i as f64).collect();
    let ys = [100.0, 300.0, 500.0, 700.0, 900.0];
    let k = TAU / WL;
    let mut rows = Vec::new();
    for z0 in [150.0, 250.0, 350.0] {
        for &x in &xs {
            for &y in &ys {
                let z = z0 + AMP * (k * x).sin();
                rows.push(json!([x, y, z, z0 - 250.0, null, null, null]));
            }
        }
    }
    for &x in &xs {
        for &y in &ys {
            let z = 250.0 + AMP * (k * x).sin();
            let n = [-AMP * k * (k * x).cos(), 0.0, 1.0];
            let length = (n[0] * n[0] + n[2] * n[2]).sqrt();
            rows.push(json!([x, y, z, null, n[0] / length, 0.0, n[2] / length]));
        }
    }
    rows
}

/// The rows of the flat foliation `g`.
fn flat_rows() -> Vec<Value> {
    let mut rows = Vec::new();
    for x in [100.0, 500.0, 900.0] {
        for y in [100.0, 500.0, 900.0] {
            for z in [200.0, 500.0, 800.0] {
                rows.push(json!([x, y, z, z - 300.0, null, null, null]));
            }
        }
    }
    rows.push(json!([500.0, 500.0, 500.0, null, 0, 0, 1]));
    rows
}

/// A data source with the rows `rows`. `coord` adds the column of the frame coordinate.
fn source(rows: Vec<Value>, coord: bool) -> Value {
    let mut columns = vec!["X", "Y", "Z", "val", "vx", "vy", "vz"];
    if coord {
        columns.push("coord");
    }
    json!({"kind": "inline", "dataframe": {"columns": columns, "data": rows}})
}

/// Put the keys of `keys` (a JSON object) in `entry`. A key of `settings` replaces the key of
/// the entry; the other keys of the entry stay.
fn merged(mut entry: Value, keys: &Value) -> Value {
    for (key, item) in keys.as_object().expect("keys") {
        if key == "settings" {
            let map = entry["settings"].as_object_mut().expect("settings");
            for (name, value) in item.as_object().expect("settings keys") {
                map.insert(name.clone(), value.clone());
            }
        } else {
            entry[key.as_str()] = item.clone();
        }
    }
    entry
}

/// The fold frame `name` with the data of `s1`.
fn frame_entry(name: &str) -> Value {
    json!({
        "kind": "fold_frame",
        "name": name,
        "settings": {"interpolatortype": "FDI", "nelements": 2000},
        "data_source": source(frame_rows(), true),
    })
}

/// The folded foliation `s0`. The axis is given, the wavelength is given and not calculated.
fn folded_entry() -> Value {
    json!({
        "kind": "folded_foliation",
        "name": "s0",
        "fold_frame": "s1",
        "settings": {
            "interpolatortype": "DFI",
            "nelements": 4000,
            "fold_axis": [0.0, -1.0, 0.0],
            "limb_wl": WL,
            "limb_calculate_wavelength": false,
        },
        "data_source": source(fold_rows(), false),
    })
}

/// The flat foliation `g`.
fn flat_entry() -> Value {
    json!({
        "kind": "foliation",
        "name": "g",
        "settings": {"interpolatortype": "FDI", "nelements": 1000},
        "data_source": source(flat_rows(), false),
    })
}

/// A recipe text of `features`. The history has no event.
fn recipe(features: &[Value]) -> String {
    let entries: Vec<String> = features.iter().map(Value::to_string).collect();
    recipe_text_raw(&entries)
}

/// The base model: `s1`, `s0` and `g`.
fn fold() -> String {
    fold_with(&json!({}), &json!({}), &[])
}

/// The base model with more keys for `s1` and for `s0` (JSON objects, see `merged`), and more
/// features. The more features come first.
fn fold_with(s1_keys: &Value, s0_keys: &Value, before: &[Value]) -> String {
    let mut features: Vec<Value> = before.to_vec();
    features.push(merged(frame_entry("s1"), s1_keys));
    features.push(merged(folded_entry(), s0_keys));
    features.push(flat_entry());
    recipe(&features)
}

/// A fault `A`: the plane x = 500, with the displacement `displacement` along z.
fn fault_a(displacement: f64) -> Value {
    let mut rows = Vec::new();
    for y in [100.0, 300.0, 500.0, 700.0, 900.0] {
        for z in [150.0, 250.0, 350.0] {
            rows.push(json!([500.0, y, z, 0.0, null, null, null, 0.0]));
        }
    }
    rows.push(json!([500.0, 500.0, 250.0, null, 1, 0, 0, 0.0]));
    json!({
        "kind": "fault",
        "name": "A",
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
            "fault_center": [500.0, 500.0, 250.0],
            "fault_dip": 90,
            "fault_dip_anisotropy": 0.0,
            "fault_trace_anisotropy": 0.0,
            "fault_normal_vector": [1.0, 0.0, 0.0],
            "fault_slip_vector": [0.0, 0.0, 1.0],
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
                "columns": ["X", "Y", "Z", "val", "vx", "vy", "vz", "coord"],
                "data": rows,
            },
        },
    })
}

/// A Fourier profile as JSON.
fn fourier() -> Value {
    json!({"type": "FOURIER_SERIES", "c0": 0.1, "c1": 0.5, "c2": -0.25, "w": WL})
}

/// The edit of the key `key` of the settings of `s0`.
fn s0_setting(key: &str, value: Value) -> Edit {
    Edit::Setting {
        feature: "s0".to_string(),
        block: SettingsBlock::Main,
        key: key.to_string(),
        value: Some(value),
    }
}

/// The edit of one cell of the data of the feature `feature`.
fn cell(feature: &str, row: usize, column: &str, value: f64) -> Edit {
    Edit::Data {
        target: DataTarget::Feature(feature.to_string()),
        rows: RowEdit::Set {
            row,
            column: column.to_string(),
            value: CellValue::Float(value),
        },
    }
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

/// Do `edit` and `update`. Return the names that the update built.
fn rebuilt(model: &mut Model, edit: Edit) -> Vec<String> {
    model.edit(edit).expect("edit");
    let report = model.update().expect("update");
    assert!(model.stale().is_empty(), "stale: {:?}", model.stale());
    report.built
}

/// The fold report of `s0`.
fn report_of(model: &Model) -> FoldReport {
    model.fold_report("s0").expect("the fold of s0")
}

/// Points inside the box, as 3 values for each point.
const POINTS: [f64; 12] = [
    150.0, 300.0, 250.0, 400.0, 500.0, 300.0, 650.0, 700.0, 200.0, 850.0, 250.0, 400.0,
];

/// Do `edit` of `s0` and check the update: it builds `s0` only, and the limb has the source
/// of `supplied`.
#[track_caller]
fn assert_s0_edit(edit: Edit, supplied: bool) {
    let mut model = built(&fold());
    let built = rebuilt(&mut model, edit);
    assert_eq!(built, names(&["s0"]));
    let source = report_of(&model).limb.source;
    if supplied {
        assert_eq!(source, ProfileSource::Supplied);
    } else {
        assert!(matches!(source, ProfileSource::Fitted { .. }), "{source:?}");
    }
}

// ---- SC-006 ----

#[test]
fn s6_the_first_update_builds_the_frame_before_the_folded_feature() {
    let mut model = engine(&fold());
    let report = model.update().expect("update");
    let position = |name: &str| report.built.iter().position(|n| n == name);
    assert!(position("s1").is_some() && position("s0").is_some() && position("g").is_some());
    assert!(position("s1") < position("s0"), "{:?}", report.built);
    assert!(model.fold_report("s0").is_ok());
}

#[test]
fn s6_an_edit_of_the_frame_data_builds_the_frame_and_the_folded_feature() {
    let mut model = built(&fold());
    let built = rebuilt(&mut model, cell("s1", 0, "val", -390.0));
    assert_eq!(built, names(&["s1", "s0"]));
}

#[test]
fn s6_an_edit_of_a_fold_weight_builds_the_folded_feature_only() {
    let mut model = built(&fold());
    let edit = s0_setting("fold_weights", json!({"fold_orientation": 5.0}));
    assert_eq!(rebuilt(&mut model, edit), names(&["s0"]));
}

#[test]
fn s6_an_edit_of_the_data_of_a_flat_foliation_builds_it_only() {
    let mut model = built(&fold());
    let built = rebuilt(&mut model, cell("g", 0, "val", -190.0));
    assert_eq!(built, names(&["g"]));
}

// ---- SC-007: one test for each edit of FR-011 ----

#[test]
fn s6_an_edit_of_fold_axis_builds_the_folded_feature_only() {
    assert_s0_edit(s0_setting("fold_axis", json!([0.0, -1.0, 0.05])), false);
}

#[test]
fn s6_an_edit_of_av_fold_axis_builds_the_folded_feature_only() {
    assert_s0_edit(s0_setting("av_fold_axis", json!(true)), false);
}

#[test]
fn s6_an_edit_of_limb_wl_builds_the_folded_feature_only() {
    assert_s0_edit(s0_setting("limb_wl", json!(450.0)), false);
}

#[test]
fn s6_an_edit_of_limb_calculate_wavelength_builds_the_folded_feature_only() {
    assert_s0_edit(s0_setting("limb_calculate_wavelength", json!(true)), false);
}

#[test]
fn s6_an_edit_of_limb_profile_type_builds_the_folded_feature_only() {
    let edit = s0_setting("limb_profile_type", json!("TRIGONOMETRIC"));
    assert_s0_edit(edit, false);
}

#[test]
fn s6_an_edit_of_axis_wl_builds_the_folded_feature_only() {
    assert_s0_edit(s0_setting("axis_wl", json!(400.0)), false);
}

#[test]
fn s6_an_edit_of_axis_profile_type_builds_the_folded_feature_only() {
    let edit = s0_setting("axis_profile_type", json!("TRIGONOMETRIC"));
    assert_s0_edit(edit, false);
}

#[test]
fn s6_an_edit_of_each_fold_weight_builds_the_folded_feature_only() {
    for key in [
        "fold_orientation",
        "fold_axis_w",
        "fold_norm",
        "fold_normalisation",
    ] {
        let mut weights = Map::new();
        weights.insert(key.to_string(), json!(3.0));
        assert_s0_edit(s0_setting("fold_weights", Value::Object(weights)), false);
    }
}

#[test]
fn s6_an_edit_of_invert_fold_norm_builds_the_folded_feature_only() {
    assert_s0_edit(s0_setting("invert_fold_norm", json!(true)), false);
}

#[test]
fn s6_an_edit_of_limb_profile_builds_the_folded_feature_with_a_supplied_limb() {
    assert_s0_edit(s0_setting("limb_profile", fourier()), true);
}

#[test]
fn s6_an_edit_of_axis_profile_builds_the_folded_feature_only() {
    // The axis is given, so the axis profile has no effect and the limb is still fitted.
    assert_s0_edit(s0_setting("axis_profile", fourier()), false);
}

// ---- SC-008 ----

#[test]
fn s6_a_supplied_limb_profile_is_not_fitted_and_the_job_uses_it() {
    let keys = json!({"settings": {"limb_profile": fourier()}});
    let model = built(&fold_with(&json!({}), &keys, &[]));
    let limb = report_of(&model).limb;
    assert_eq!(limb.source, ProfileSource::Supplied);
    assert!(limb.svariogram.is_none());
    let want = loop_model_core::model::fold::RotationProfile::Fourier {
        c0: 0.1,
        c1: 0.5,
        c2: -0.25,
        w: WL,
    };
    assert_eq!(limb.profile, want);
    let instructions = model.fold_instructions("s0").expect("instructions");
    let fold = instructions.fold.expect("the fold of s0");
    assert_eq!(fold.limb.profile, want);
    assert_eq!(fold.limb.source, ProfileSource::Supplied);
}

// ---- US3 scenario 4 ----

/// The base model with `s0` as a foliation with a `fold` block, and a second frame `s3`.
fn two_frames() -> String {
    let mut s0 = flat_entry();
    s0["name"] = json!("s0");
    s0["settings"] = json!({"interpolatortype": "DFI", "nelements": 4000});
    s0["fold"] = json!({"fold_frame": "s1", "settings": fold_settings()});
    s0["data_source"] = source(fold_rows(), false);
    recipe(&[frame_entry("s1"), frame_entry("s3"), s0])
}

/// The fold settings of `s0` in `two_frames`.
fn fold_settings() -> Value {
    json!({
        "fold_axis": [0.0, -1.0, 0.0],
        "limb_wl": WL,
        "limb_calculate_wavelength": false,
    })
}

/// The edit of one key of the fold settings of `s0` in `two_frames`.
fn fold_key(key: &str, value: Value) -> Edit {
    Edit::Setting {
        feature: "s0".to_string(),
        block: SettingsBlock::Fold,
        key: key.to_string(),
        value: Some(value),
    }
}

#[test]
fn s6_a_change_of_the_fold_frame_solves_the_folded_feature_again() {
    let mut model = built(&two_frames());
    assert_eq!(report_of(&model).frame, "s1");
    let link = |frame: &str| Relationship::Folds {
        target: "s0".to_string(),
        frame: frame.to_string(),
    };
    model
        .edit(Edit::RemoveRelationship(link("s1")))
        .expect("remove the frame");
    model
        .edit(Edit::AddRelationship(link("s3")))
        .expect("add the frame");
    // The block of the new frame has no settings: give them again.
    for (key, value) in fold_settings().as_object().expect("settings") {
        model.edit(fold_key(key, value.clone())).expect("setting");
    }
    let report = model.update().expect("update");
    assert!(
        report.built.contains(&"s0".to_string()),
        "{:?}",
        report.built
    );
    assert_eq!(report_of(&model).frame, "s3");
    assert!(model.stale().is_empty());
}

// ---- US3 scenario 5 ----

#[test]
fn s6_a_failed_fit_gives_instructions_and_keeps_the_values_before_the_edit() {
    let mut model = built(&fold());
    let report = report_of(&model);
    let values = model.evaluate_feature("s0", &POINTS).expect("values");
    model.edit(s0_setting("limb_wl", json!(0.0))).expect("edit");
    match model.update() {
        Err(ModelError::Instructions { feature, .. }) => assert_eq!(feature, "s0"),
        other => panic!("expected Instructions for s0, got {other:?}"),
    }
    assert_eq!(report_of(&model), report);
    let after = model.evaluate_feature("s0", &POINTS).expect("values");
    assert_eq!(after, values);
}

// ---- SC-009: the faulted fold ----

#[test]
fn s6_a_fault_on_the_frame_is_built_before_the_frame_and_the_folded_feature() {
    let keys = json!({"faults": ["A"]});
    let mut model = engine(&fold_with(&keys, &json!({}), &[fault_a(30.0)]));
    let report = model.update().expect("update");
    let position = |name: &str| report.built.iter().position(|n| n == name);
    let (a, s1, s0) = (position("A"), position("s1"), position("s0"));
    assert!(
        a.is_some() && s1.is_some() && s0.is_some(),
        "{:?}",
        report.built
    );
    assert!(a < s1 && s1 < s0, "{:?}", report.built);
    assert!(model.fold_report("s0").is_ok());
}

/// A folded feature that an edit blocks has no fold report: `fold_report` gives `Blocked`, as
/// `fold_instructions` does. The fold of the build before the edit is not given again.
#[test]
fn s6_a_blocked_folded_feature_gives_blocked_and_not_the_old_fold() {
    let mut model = built(&fold());
    assert!(model.fold_report("s0").is_ok());
    // A region on the frame blocks the frame and its fold. A sign entry needs a source (spec
    // 026): the foliation `g`.
    model
        .edit(Edit::AddRelationship(Relationship::Region {
            target: "s1".to_string(),
            entry: RegionEntry {
                feature: Some("g".to_string()),
                kind: RegionKind::Positive,
                point: Some([500.0, 500.0, 250.0]),
                vector: Some([1.0, 0.0, 0.0]),
            },
        }))
        .expect("add the region");
    let report = model.update().expect("update");
    assert!(report.blocked.contains(&"s0".to_string()), "{report:?}");
    assert!(matches!(
        model.fold_instructions("s0"),
        Err(ModelError::Blocked { .. })
    ));
    assert!(matches!(
        model.fold_report("s0"),
        Err(ModelError::Blocked { .. })
    ));
}

#[test]
fn s6_a_fault_on_the_folded_feature_leaves_the_angles_of_the_raw_data() {
    let plain = built(&fold());
    let keys = json!({"faults": ["A"]});
    let faulted = built(&fold_with(&json!({}), &keys, &[fault_a(30.0)]));
    let (want, got) = (report_of(&plain), report_of(&faulted));
    assert!(!want.limb.angles.is_empty());
    assert_eq!(got.limb.angles, want.limb.angles);
    assert_eq!(got.limb.coordinate, want.limb.coordinate);
}

#[test]
fn s6_a_change_of_the_fault_displacement_builds_the_folded_feature() {
    let keys = json!({"faults": ["A"]});
    let mut model = built(&fold_with(&json!({}), &keys, &[fault_a(30.0)]));
    let edit = Edit::FaultDisplacement {
        fault: "A".to_string(),
        value: 60.0,
    };
    let built = rebuilt(&mut model, edit);
    assert!(built.contains(&"s0".to_string()), "{built:?}");
    assert!(!built.contains(&"s1".to_string()), "{built:?}");
}

// ---- SC-010: save and load of a folded model ----

/// A factory that panics. A load must not solve and must not fit.
struct PanicFactory;

impl MethodFactory for PanicFactory {
    fn create(&self, method: &str, _: &SupportSpec) -> Result<Box<dyn Interpolator>, CoreError> {
        panic!("a solve called the method factory for {method}");
    }
}

/// A new empty folder for one test.
fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("update_fold_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("folder");
    dir
}

/// Build the model of `text`, save it with its fields and return the path of the recipe.
fn saved(text: &str, dir: &Path) -> (Model, PathBuf) {
    let model = built(text);
    let path = dir.join("m.json");
    model.save_with_fields(&path).expect("save");
    (model, path)
}

/// Read the text of the `__metadata__` array of the npz file `path`.
fn metadata_of(path: &Path) -> Value {
    let mut archive = zip::ZipArchive::new(std::fs::File::open(path).expect("open")).expect("zip");
    let mut npy = Vec::new();
    archive
        .by_name("__metadata__.npy")
        .expect("metadata")
        .read_to_end(&mut npy)
        .expect("read");
    let start = 10 + usize::from(u16::from_le_bytes([npy[8], npy[9]]));
    let text: String = npy[start..]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&c| char::from_u32(u32::from_le_bytes(c)).expect("character"))
        .collect();
    serde_json::from_str(&text).expect("JSON")
}

/// Make the `__metadata__` array: a version 1 npy file with a 0-d array of UTF-32 text.
fn metadata_array(text: &str) -> Vec<u8> {
    let mut header = format!(
        "{{'descr': '<U{}', 'fortran_order': False, 'shape': (), }}",
        text.chars().count()
    );
    let length = (10 + header.len() + 1).next_multiple_of(64) - 10;
    header.extend(std::iter::repeat_n(' ', length - 1 - header.len()));
    header.push('\n');
    let mut out = b"\x93NUMPY\x01\x00".to_vec();
    out.extend((header.len() as u16).to_le_bytes());
    out.extend(header.bytes());
    out.extend(text.chars().flat_map(|c| u32::from(c).to_le_bytes()));
    out
}

/// Write the npz file `path` again with the metadata `metadata`. The other members stay.
fn rewrite_metadata(path: &Path, metadata: &Value) {
    let mut archive = zip::ZipArchive::new(std::fs::File::open(path).expect("open")).expect("zip");
    let mut members = Vec::new();
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).expect("member");
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).expect("read");
        members.push((entry.name().to_string(), bytes));
    }
    drop(archive);
    let file = std::fs::File::create(path).expect("create");
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default();
    for (name, bytes) in members {
        zip.start_file(name.as_str(), options).expect("start");
        if name == "__metadata__.npy" {
            zip.write_all(&metadata_array(&metadata.to_string()))
        } else {
            zip.write_all(&bytes)
        }
        .expect("write");
    }
    zip.finish().expect("finish");
}

#[test]
fn s7_save_and_load_give_no_solve() {
    let dir = folder("no_solve");
    let (built, path) = saved(&fold(), &dir);
    let loaded = Model::from_recipe_file(&path, Arc::new(PanicFactory), LoadOptions::default())
        .expect("load");
    assert!(loaded.stale().is_empty(), "stale: {:?}", loaded.stale());

    // The load has no S-variogram, and it reports the profile as fitted and converged.
    let mut want = report_of(&built);
    want.limb.svariogram = None;
    want.limb.source = ProfileSource::Fitted { converged: true };
    assert_eq!(report_of(&loaded), want);

    let ids = built.evaluate_ids(&POINTS).expect("ids");
    assert_eq!(loaded.evaluate_ids(&POINTS).expect("ids"), ids);
    for name in ["s1", "s0", "g"] {
        let values = built.evaluate_feature(name, &POINTS).expect("values");
        let found = loaded.evaluate_feature(name, &POINTS).expect("values");
        assert_eq!(found.len(), values.len(), "{name}");
        // The largest side of the box is 1000.
        for (i, (f, v)) in found.iter().zip(&values).enumerate() {
            assert!((f - v).abs() <= 1e-8 * 1000.0, "{name} point {i}: {f} {v}");
        }
    }
    std::fs::remove_dir_all(&dir).expect("remove");
}

#[test]
fn s7_the_folds_key_has_the_python_keys() {
    let dir = folder("python_keys");
    let (built, _) = saved(&fold(), &dir);
    let metadata = metadata_of(&dir.join("m.fields.npz"));
    let folds = metadata["folds"].as_object().expect("folds");
    assert_eq!(folds.keys().collect::<Vec<_>>(), ["s0"]);
    let fold = &folds["s0"];
    for key in [
        "fold_axis",
        "invert_norm",
        "fold_axis_rotation",
        "fold_limb_rotation",
    ] {
        assert!(fold.get(key).is_some(), "no key {key}: {fold}");
    }
    assert_eq!(fold["invert_norm"], json!(false));

    let limb = &fold["fold_limb_rotation"];
    assert_eq!(limb["type"], "FourierSeriesFoldRotationAngleProfile");
    let numbers = |key: &str| -> Vec<f64> {
        serde_json::from_value(limb[key].clone()).unwrap_or_else(|e| panic!("{key}: {e}"))
    };
    assert_eq!(
        numbers("rotation_angle").len(),
        numbers("fold_frame_coordinate").len()
    );
    assert!(!numbers("rotation_angle").is_empty());
    let params = &limb["params"];
    for key in ["c0", "c1", "c2", "w"] {
        assert!(params[key].is_number(), "no param {key}: {params}");
    }
    // The values of the parameters are the values of the fit.
    let want = report_of(&built).limb.profile;
    let loop_model_core::model::fold::RotationProfile::Fourier { c0, c1, c2, w } = want else {
        panic!("the limb is not a Fourier profile: {want:?}");
    };
    for (key, value) in [("c0", c0), ("c1", c1), ("c2", c2), ("w", w)] {
        assert_eq!(params[key].as_f64(), Some(value), "{key}");
    }

    // 300 evaluation points from the minimum to the maximum of the coordinate.
    let coordinate = numbers("fold_frame_coordinate");
    let low = coordinate.iter().copied().fold(f64::INFINITY, f64::min);
    let high = coordinate.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let points = numbers("evaluation_points");
    assert_eq!(points.len(), 300);
    assert!((points[0] - low).abs() <= 1e-9 * (1.0 + low.abs()));
    assert!((points[299] - high).abs() <= 1e-9 * (1.0 + high.abs()));
    assert!(points.windows(2).all(|w| w[1] > w[0]));

    // A fold frame saves 3 fields, a foliation one.
    let archive =
        zip::ZipArchive::new(std::fs::File::open(dir.join("m.fields.npz")).expect("open"))
            .expect("zip");
    let names: Vec<String> = archive.file_names().map(str::to_string).collect();
    for name in ["s1__0.npy", "s1__1.npy", "s1__2.npy", "s0.npy", "g.npy"] {
        assert!(names.iter().any(|n| n == name), "{name} not in {names:?}");
    }
    std::fs::remove_dir_all(&dir).expect("remove");
}

#[test]
fn s7_no_folds_key_leaves_the_folded_feature_stale() {
    let dir = folder("no_folds");
    let (_, path) = saved(&fold(), &dir);
    let fields = dir.join("m.fields.npz");
    let mut metadata = metadata_of(&fields);
    metadata["folds"] = json!({});
    rewrite_metadata(&fields, &metadata);

    // The folded feature needs a fit and a solve, so it is not loaded. The factory is real.
    let loaded = Model::from_recipe_file(&path, Arc::new(StandardFactory), LoadOptions::default())
        .expect("load");
    assert!(
        loaded.stale().contains(&"s0".to_string()),
        "{:?}",
        loaded.stale()
    );
    assert!(
        !loaded.stale().contains(&"s1".to_string()),
        "{:?}",
        loaded.stale()
    );
    assert!(
        !loaded.stale().contains(&"g".to_string()),
        "{:?}",
        loaded.stale()
    );
    std::fs::remove_dir_all(&dir).expect("remove");
}

/// The folded fold frame `s2`: the folded layers of `s0` are its coordinate 0, and the
/// coordinate 1 has the normal (0, 1, 0).
fn folded_frame_entry() -> Value {
    let mut rows: Vec<Value> = fold_rows()
        .into_iter()
        .map(|row| {
            let mut row = row.as_array().expect("row").clone();
            row.push(json!(0));
            Value::Array(row)
        })
        .collect();
    for y in [100.0, 300.0, 500.0, 700.0, 900.0] {
        rows.push(json!([500.0, y, 250.0, null, 0, 1, 0, 1]));
    }
    let mut entry = folded_entry();
    entry["kind"] = json!("folded_fold_frame");
    entry["name"] = json!("s2");
    entry["data_source"] = source(rows, true);
    entry
}

#[test]
fn s7_a_folded_fold_frame_with_no_fold_state_loads_stale() {
    let dir = folder("frame_no_folds");
    let text = recipe(&[frame_entry("s1"), folded_frame_entry()]);
    let (_, path) = saved(&text, &dir);
    let fields = dir.join("m.fields.npz");
    let mut metadata = metadata_of(&fields);
    assert!(metadata["folds"].get("s2__0").is_some(), "{metadata}");
    metadata["folds"] = json!({});
    rewrite_metadata(&fields, &metadata);

    // The folded fold frame needs a fit and a solve, so it is not loaded. The frame is.
    let mut loaded =
        Model::from_recipe_file(&path, Arc::new(StandardFactory), LoadOptions::default())
            .expect("load");
    assert!(
        loaded.stale().contains(&"s2".to_string()),
        "{:?}",
        loaded.stale()
    );
    assert!(
        !loaded.stale().contains(&"s1".to_string()),
        "{:?}",
        loaded.stale()
    );
    assert!(loaded.evaluate_feature("s2", &POINTS).is_err());

    // An update with the solving engine builds it again.
    loaded.update().expect("update");
    assert!(loaded.stale().is_empty(), "stale: {:?}", loaded.stale());
    loaded.evaluate_feature("s2", &POINTS).expect("values");
    std::fs::remove_dir_all(&dir).expect("remove");
}

/// A load of a faulted fold frame has the faults on all three coordinates of the frame (the
/// review of spec 025: coordinates 1 and 2 had no fault order after a load).
#[test]
fn s7_a_loaded_faulted_fold_frame_has_the_fault_on_all_coordinates() {
    let case = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/folds/faulted_fold");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("s7_loaded_faulted_frame");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("directory");
    let text = std::fs::read_to_string(case.join("recipe.yaml")).expect("recipe");
    std::fs::write(dir.join("recipe.yaml"), common::v3::scalar_frames(&text)).expect("write");
    std::fs::copy(case.join("model_data.csv"), dir.join("model_data.csv")).expect("copy");
    let options = |solved_fields| LoadOptions {
        solved_fields,
        threads: 1,
    };
    let mut built = Model::from_recipe_file(
        &dir.join("recipe.yaml"),
        Arc::new(StandardFactory),
        options(false),
    )
    .expect("load");
    built.update().expect("update");
    let path = dir.join("saved.yaml");
    built.save_with_fields(&path).expect("save");
    let loaded =
        Model::from_recipe_file(&path, Arc::new(StandardFactory), options(true)).expect("reload");
    assert!(loaded.stale().is_empty(), "stale: {:?}", loaded.stale());
    let mut points = Vec::new();
    for i in 0..30 {
        for k in 0..5 {
            points.extend([4000.0 + 80.0 * i as f64, 3500.0, 6000.0 + 800.0 * k as f64]);
        }
    }
    for c in 0..3 {
        let a = built
            .evaluate_fold_frame("fold_frame", c, &points)
            .expect("built");
        let b = loaded
            .evaluate_fold_frame("fold_frame", c, &points)
            .expect("loaded");
        let worst = a
            .iter()
            .zip(&b)
            .map(|(x, y)| (x - y).abs())
            .fold(0.0, f64::max);
        assert!(
            worst <= 1e-8 * 10000.0,
            "coordinate {c}: the largest difference is {worst}"
        );
    }
    std::fs::remove_dir_all(&dir).expect("remove");
}
