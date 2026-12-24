//! Test: the recipe keys `frame_model` and `start_surface`, their load checks, and the fields
//! file of the frames (spec 035).

#![cfg(feature = "recipe")]

pub mod common;
#[path = "common/frames.rs"]
mod frames;

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use common::TestFactory;
use frames::{Case, Options};
use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{LoadOptions, Model, UpdateReport};
use loop_model_core::error::ModelError;
use loop_model_core::history::{HistoryRecipe, parse_history};
use loop_model_core::recipe::{Feature, FrameModel, StartSurfaceEntry};
use loop_model_core::{load_solved_fields, recipe_digest, write_solved_fields};
use serde_json::{Value, json};

/// A version 3 recipe with the text `model` in the `model` section and the features `features`.
fn text(model: &str, features: &str) -> String {
    // A declared fault must have a fault event.
    let event = if features.contains("kind: fault\n") {
        "  - kind: fault\n    feature: f\n"
    } else {
        ""
    };
    format!(
        "\
schema: LoopStructural.GeologicalModelRecipe
version: 3
model:
  bounding_box:
    origin: [0.0, 0.0, 0.0]
    maximum: [1000.0, 1000.0, 1000.0]
    nsteps: [5, 5, 5]
{model}  history:
  - kind: basement
{event}  features:
{features}"
    )
}

/// One fold frame with the settings `settings`.
fn frame(settings: &str) -> String {
    format!("  - kind: fold_frame\n    name: s1\n    settings: {settings}\n")
}

fn load(text: &str) -> Result<Model, ModelError> {
    let options = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    Model::from_recipe_str(text, false, None, Arc::new(TestFactory), options)
}

#[test]
fn keys_round_trip() {
    let surface = "{point: [1, 2, 3], normal: [0, 1, 0]}";
    let features = frame(&format!("{{start_surface: {surface}}}"))
        + &format!(
            "  - kind: folded_fold_frame\n    name: s2\n    fold_frame: s1\n    \
             settings: {{start_surface: {surface}}}\n"
        );
    let input = text("  frame_model: scalar\n", &features);
    let source = parse_history(&input, false).expect("parse");
    assert_eq!(source.model.frame_model, Some(FrameModel::Scalar));
    let json = serde_json::to_string(&source).expect("JSON text");
    assert_eq!(parse_history(&json, true).expect("round trip"), source);

    let model = load(&input).expect("load");
    let section = &model.recipe().model;
    assert_eq!(section.frame_model, Some(FrameModel::Scalar));
    let entry = Some(StartSurfaceEntry {
        point: [1.0, 2.0, 3.0],
        normal: [0.0, 1.0, 0.0],
    });
    let found: Vec<_> = section
        .features
        .iter()
        .flatten()
        .map(|f| match f {
            Feature::FoldFrame(e) => e.settings.as_ref().and_then(|s| s.start_surface.clone()),
            Feature::FoldedFoldFrame(e) => {
                e.settings.as_ref().and_then(|s| s.start_surface.clone())
            }
            other => panic!("unexpected feature {}", other.name()),
        })
        .collect();
    assert_eq!(found, [entry.clone(), entry]);

    // Absent keys are not written, and the default model is the new one.
    let plain: HistoryRecipe = parse_history(&text("", &frame("{}")), false).expect("parse");
    let json = serde_json::to_string(&plain).expect("JSON text");
    assert!(!json.contains("frame_model") && !json.contains("start_surface"));
    assert_eq!(FrameModel::default(), FrameModel::DirectionDistance);
}

#[test]
fn invalid_vectors_fail_at_load() {
    let fault = |rest: &str| format!("  - kind: fault\n    name: f\n    displacement: 1.0\n{rest}");
    let surface = |point: &str, normal: &str| {
        frame(&format!(
            "{{start_surface: {{point: {point}, normal: {normal}}}}}"
        ))
    };
    let folded = |settings: &str| {
        frame("{}")
            + &format!(
                "  - kind: folded_fold_frame\n    name: s2\n    fold_frame: s1\n    \
                 settings: {settings}\n"
            )
    };
    let foliation = |settings: &str| {
        frame("{}")
            + &format!(
                "  - kind: folded_foliation\n    name: s0\n    fold_frame: s1\n    \
                 settings: {settings}\n"
            )
    };
    let cases = [
        (surface("[.nan, 0, 0]", "[0, 1, 0]"), "s1", "start_surface"),
        (surface("[0, 0, 0]", "[0, .inf, 0]"), "s1", "start_surface"),
        (surface("[0, 0, 0]", "[0, 0, 0]"), "s1", "start_surface"),
        (
            fault("    settings: {fault_slip_vector: [0, 0, 0]}\n"),
            "f",
            "fault_slip_vector",
        ),
        (
            fault("    geometry_updates: [{fault_slip_vector: [.nan, 0, 1]}]\n"),
            "f",
            "fault_slip_vector",
        ),
        (
            fault("    settings: {fault_pitch: .inf}\n"),
            "f",
            "fault_pitch",
        ),
        (folded("{fold_axis: [0, 0, 0]}"), "s2", "fold_axis"),
        (foliation("{fold_axis: [.nan, 0, 0]}"), "s0", "fold_axis"),
    ];
    for (features, name, key) in cases {
        match load(&text("", &features)) {
            Err(ModelError::Recipe { path, reason }) => {
                assert_eq!(path, format!("features[{name}].settings.{key}"), "{reason}");
            }
            Err(other) => panic!("{features}: unexpected error {other}"),
            Ok(_) => panic!("{features}: the load passed"),
        }
        // The old model does not do these checks.
        if let Err(error @ ModelError::Recipe { .. }) =
            load(&text("  frame_model: scalar\n", &features))
        {
            assert!(!error.to_string().contains(".settings."), "{error}");
        }
    }
}

/// The fault case and the fold frame case of these tests.
const FRAMES: [Case; 2] = [Case::PlanarFault, Case::SimilarFold];

/// The recipe of `case` with a small support.
fn recipe(case: Case) -> Value {
    let options = Options {
        nelements: 500.0,
        ..Options::default()
    };
    serde_json::from_str(&case.recipe(&options)).expect("recipe")
}

/// `root` with the old model.
fn scalar(mut root: Value) -> Value {
    root["model"]["frame_model"] = json!("scalar");
    root
}

/// The recipe of `case` with one feature that depends on the frame: a foliation that the
/// fault moves, or a folded foliation of the fold frame.
fn with_dependent(case: Case) -> Value {
    let mut root = recipe(case);
    let points = case.points(60, 7);
    let rows: Vec<Value> = points
        .iter()
        .map(|&p| {
            let (val, n) = if case.is_fault() {
                (p[2], [0.0, 0.0, 1.0])
            } else {
                (case.f0(p), case.grad_f0(p))
            };
            json!([p[0], p[1], p[2], val, n[0], n[1], n[2]])
        })
        .collect();
    let mut settings = json!({"interpolatortype": "FDI", "nelements": 500});
    let mut feature = json!({"name": "s0", "kind": "foliation"});
    if case.is_fault() {
        feature["faults"] = json!([case.name()]);
    } else {
        feature["kind"] = json!("folded_foliation");
        feature["fold_frame"] = json!(case.name());
        settings["fold_axis"] = json!([0, 1, 0]);
        settings["limb_wl"] = json!(7.0);
        settings["limb_calculate_wavelength"] = json!(false);
    }
    feature["settings"] = settings;
    feature["data_source"] = json!({"kind": "inline", "dataframe": {
        "columns": ["X", "Y", "Z", "val", "vx", "vy", "vz"],
        "data": rows,
    }});
    let features = root["model"]["features"].as_array_mut();
    features.expect("features").push(feature);
    root
}

/// Load `root` with the standard interpolators and do the update.
fn updated(root: &Value) -> (Model, UpdateReport) {
    let options = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    let text = root.to_string();
    let factory = Arc::new(StandardFactory);
    let mut model =
        Model::from_recipe_str(&text, true, None, factory, options).expect("load the recipe");
    let report = model.update().expect("update");
    (model, report)
}

/// Load a recipe file and its fields file.
fn load_file(path: &Path) -> Result<Model, ModelError> {
    Model::from_recipe_file(path, Arc::new(StandardFactory), LoadOptions::default())
}

/// Make an empty folder for one test.
fn folder(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("frame_recipe")
        .join(name);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).expect("remove old folder");
    }
    std::fs::create_dir_all(&dir).expect("folder");
    dir
}

/// The digest of the recipe file at `path`.
fn digest(path: &Path) -> String {
    let text = std::fs::read_to_string(path).expect("recipe file");
    recipe_digest(&text, true).expect("digest")
}

/// The metadata of a fields file, and the other bytes of its `__metadata__` entry: the npy
/// header of a 0-d array of UTF-32 text.
fn metadata(path: &Path) -> (Vec<u8>, Value) {
    let file = std::fs::File::open(path).expect("open");
    let mut archive = zip::ZipArchive::new(file).expect("zip");
    let mut npy = Vec::new();
    let mut entry = archive.by_name("__metadata__.npy").expect("metadata");
    entry.read_to_end(&mut npy).expect("read");
    let data = npy.split_off(10 + usize::from(u16::from_le_bytes([npy[8], npy[9]])));
    let text: String = data
        .chunks(4)
        .map(|c| char::from_u32(u32::from_le_bytes(c.try_into().expect("4 bytes"))))
        .map(|c| c.expect("character"))
        .collect();
    (npy, serde_json::from_str(&text).expect("JSON"))
}

/// Write the fields file `path` again with the metadata `value`. The arrays do not change.
fn set_metadata(path: &Path, value: &Value) {
    let text: Vec<char> = value.to_string().chars().collect();
    let header = format!(
        "{{'descr': '<U{}', 'fortran_order': False, 'shape': (), }}\n",
        text.len()
    );
    let mut npy = b"\x93NUMPY\x01\x00".to_vec();
    npy.extend((header.len() as u16).to_le_bytes());
    npy.extend(header.bytes());
    npy.extend(text.iter().flat_map(|&c| u32::from(c).to_le_bytes()));

    let bytes = std::fs::read(path).expect("read");
    let mut old = zip::ZipArchive::new(std::io::Cursor::new(bytes)).expect("zip");
    let mut new = zip::ZipWriter::new(std::fs::File::create(path).expect("create"));
    for i in 0..old.len() {
        let entry = old.by_index_raw(i).expect("entry");
        if entry.name() != "__metadata__.npy" {
            new.raw_copy_file(entry).expect("copy");
        }
    }
    let options = zip::write::SimpleFileOptions::default();
    new.start_file("__metadata__.npy", options).expect("start");
    new.write_all(&npy).expect("write");
    new.finish().expect("finish");
}

#[test]
fn old_recipe_uses_the_new_model() {
    for case in FRAMES {
        let (_, report) = updated(&recipe(case));
        let found = report.frames.iter().any(|f| f.frame == case.name());
        assert!(found, "{case:?}: no frame check");
        let (_, report) = updated(&scalar(recipe(case)));
        assert!(report.frames.is_empty(), "{case:?}: the old model");
    }
}

#[test]
fn fields_of_the_old_model_are_stale() {
    for case in FRAMES {
        let dir = folder(&format!("stale_{}", case.name()));
        let old = dir.join("old.json");
        let root = with_dependent(case);
        let (model, _) = updated(&scalar(root.clone()));
        model.save_with_fields(&old).expect("save");
        let fields = load_solved_fields(&dir.join("old.fields.npz"), &digest(&old)).expect("read");

        // The same recipe with the new model, and the fields of the old model with no
        // `frames` and no `regions` key.
        let new = dir.join("new.json");
        std::fs::write(&new, root.to_string()).expect("recipe");
        let path = dir.join("new.fields.npz");
        write_solved_fields(&path, &digest(&new), &fields.fields, &fields.folds).expect("write");
        assert!(metadata(&path).1.get("frames").is_none());

        let mut loaded = load_file(&new).expect("no error");
        let stale = loaded.stale();
        for name in [case.name(), "s0"] {
            assert!(
                stale.iter().any(|n| n == name),
                "{case:?}: {name}: {stale:?}"
            );
        }
        let built = loaded.update().expect("update").built;
        for name in [case.name(), "s0"] {
            assert!(
                built.iter().any(|n| n == name),
                "{case:?}: {name}: {built:?}"
            );
        }
        assert!(loaded.stale().is_empty());
    }
}

/// The values of the coordinates 0, 1 and 2 and the directions of the coordinates 1 and 2 of
/// the frame of `case`, as one list.
fn frame_results(model: &Model, case: Case) -> Vec<f64> {
    let points: Vec<f64> = case.points(50, 3).into_iter().flatten().collect();
    let name = case.name();
    let mut out = Vec::new();
    for k in 0..3 {
        let values = if case.is_fault() {
            model.evaluate_fault_frame(name, k, &points)
        } else {
            model.evaluate_fold_frame(name, k, &points)
        };
        out.extend(values.expect("values"));
    }
    for k in 1..3 {
        let directions = model.evaluate_frame_direction(name, k, &points);
        out.extend(directions.expect("directions").into_iter().flatten());
    }
    out
}

#[test]
fn saved_new_model_loads_with_equal_frames() {
    for case in FRAMES {
        let dir = folder(&format!("round_{}", case.name()));
        let path = dir.join("m.json");
        let (built, _) = updated(&recipe(case));
        built.save_with_fields(&path).expect("save");
        let value = metadata(&dir.join("m.fields.npz")).1;
        let frames = &value["frames"];
        assert!(frames.get(case.name()).is_some(), "{case:?}: {frames}");
        // An engine from before spec 035 reads only version 1.
        assert_eq!(value["version"], 2, "{case:?}");

        let loaded = load_file(&path).expect("load");
        assert_eq!(loaded.stale(), Vec::<String>::new(), "{case:?}");
        let (a, b) = (frame_results(&built, case), frame_results(&loaded, case));
        assert!(a.iter().any(|v| v.is_finite()));
        for (i, (a, b)) in a.iter().zip(&b).enumerate() {
            let equal = (a - b).abs() <= 1e-10 || (a.is_nan() && b.is_nan());
            assert!(equal, "{case:?}: result {i}: {a} and {b}");
        }

        // The bytes have the headings too.
        let text = built.recipe_json().expect("recipe text");
        let bytes = built.fields_bytes().expect("bytes");
        let options = LoadOptions::default();
        let factory = Arc::new(StandardFactory);
        let from_bytes = Model::from_recipe_and_fields(&text, &bytes, factory, options);
        let from_bytes = from_bytes.expect("load the bytes");
        assert!(from_bytes.stale().is_empty(), "{case:?}");
        // The debug text also compares NaN with NaN.
        let results = frame_results(&from_bytes, case);
        assert_eq!(format!("{results:?}"), format!("{b:?}"), "{case:?}");
    }
}

#[test]
fn file_of_the_old_model_has_no_frames_key() {
    for case in FRAMES {
        let dir = folder(&format!("old_key_{}", case.name()));
        let (model, _) = updated(&scalar(recipe(case)));
        model.save_with_fields(&dir.join("m.json")).expect("save");
        let value = metadata(&dir.join("m.fields.npz")).1;
        assert!(value.get("frames").is_none(), "{case:?}");
        assert_eq!(value["version"], 1, "{case:?}");
    }
}

#[test]
fn heading_that_is_not_finite_is_an_error() {
    let case = Case::PlanarFault;
    let dir = folder("heading");
    let path = dir.join("m.json");
    let (built, _) = updated(&recipe(case));
    built.save_with_fields(&path).expect("save");
    let fields = dir.join("m.fields.npz");
    let (_, mut value) = metadata(&fields);
    // JSON text has no NaN. `serde_json` writes a number that is not finite as `null`.
    value["frames"][case.name()] = json!({"axis": [f64::NAN, 0.0, -1.0], "pitch": 0.0});
    set_metadata(&fields, &value);
    match load_file(&path) {
        Err(ModelError::Recipe { path, reason }) => {
            assert_eq!(path, fields.display().to_string(), "{reason}");
        }
        Err(other) => panic!("unexpected error {other}"),
        Ok(_) => panic!("the load passed"),
    }
}
