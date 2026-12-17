//! Tests of the native folds against Python (spec 025, SC-001, SC-002, SC-003, SC-011,
//! SC-012).
//!
//! The data is in `tests/data/folds/<case>/`. For each case:
//!
//! - `recipe_supplied.yaml` is the version 3 recipe with the Python fitted profiles.
//! - `frames.fields.npz` holds the solved fold frames. Its digest is the digest of the plain
//!   recipe (the supplied recipe without `limb_profile` and `axis_profile`).
//! - `<feature>.json` holds the Python instructions and fits of each folded feature.
//!
//! A test that loads a recipe with its fold frames builds nothing: the factory panics.

#![cfg(feature = "recipe")]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use loop_common_core::error::CoreError;
use loop_common_core::factory::{MethodFactory, SupportSpec};
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::interpolator::{Interpolator, SettingValue};
use loop_common_core::mesh::{Order, TetraSupport};
use loop_common_core::transform::RigidTransform;
use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::fields_file::{
    SavedFold, SavedProfile, load_solved_fields, write_solved_fields,
};
use loop_model_core::mesh::search::Search;
use loop_model_core::model::build::{Alignment, Job, Reference, SampleRule, Table};
use loop_model_core::model::fold::{FoldAxis, RotationProfile, fold_norm_target};
use loop_model_core::{AxisSource, FoldInstructions, FoldReport, ProfileSource, recipe_digest};
use serde_json::{Value, json};

/// A factory that panics. The instructions and the loads of fields must not call it.
struct PanicFactory;

impl MethodFactory for PanicFactory {
    fn create(&self, method: &str, _: &SupportSpec) -> Result<Box<dyn Interpolator>, CoreError> {
        panic!("the fold instructions called the method factory for {method}");
    }
}

/// The folded features that a case can have. A case has a reference file for each of its
/// folded features.
const FEATURES: [&str; 2] = ["s0", "s1"];

/// The keys of the fold settings of the recipe (`FoldSettings`).
const FOLD_KEYS: [&str; 18] = [
    "av_fold_axis",
    "axis_calculate_wavelength",
    "axis_profile",
    "axis_profile_type",
    "axis_wl",
    "fold_axis",
    "fold_axis_w",
    "fold_norm",
    "fold_normalisation",
    "fold_orientation",
    "fold_regularisation",
    "fold_weights",
    "invert_fold_norm",
    "limb_calculate_wavelength",
    "limb_profile",
    "limb_profile_type",
    "limb_wl",
    "svario",
];

fn case_dir(case: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data/folds")
        .join(case)
}

/// The names of the folded features of a case.
fn features_of(case: &str) -> Vec<&'static str> {
    FEATURES
        .into_iter()
        .filter(|f| case_dir(case).join(format!("{f}.json")).exists())
        .collect()
}

fn options(solved_fields: bool) -> LoadOptions {
    LoadOptions {
        solved_fields,
        threads: 1,
    }
}

// ---- the files of a case ----

/// A temporary folder. It is removed at the end.
struct Folder(PathBuf);

impl Folder {
    /// Make an empty folder and copy `data.csv` of `case` into it.
    fn new(case: &str) -> Folder {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "golden_fold_{case}_{}_{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("temporary folder");
        std::fs::copy(case_dir(case).join("data.csv"), folder.join("data.csv")).expect("data");
        Folder(folder)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn supplied_text(case: &str) -> String {
    std::fs::read_to_string(case_dir(case).join("recipe_supplied.yaml")).expect("recipe")
}

/// The supplied recipe of a case as a value.
fn supplied_value(case: &str) -> Value {
    serde_yaml_ng::from_str(&supplied_text(case)).expect("recipe value")
}

/// The plain recipe of a case: the supplied recipe without the supplied profiles.
fn plain_value(case: &str) -> Value {
    let mut recipe = supplied_value(case);
    for feature in recipe["model"]["features"]
        .as_array_mut()
        .expect("features")
    {
        if let Some(settings) = feature.get_mut("settings").and_then(Value::as_object_mut) {
            settings.remove("limb_profile");
            settings.remove("axis_profile");
        }
    }
    recipe
}

/// The solved fold frames of a case, as the fields file of Python.
fn frame_fields(case: &str) -> loop_model_core::fields_file::SolvedFields {
    let digest = recipe_digest(&plain_value(case).to_string(), true).expect("digest");
    load_solved_fields(&case_dir(case).join("frames.fields.npz"), &digest)
        .expect("the fold frames match the plain recipe")
}

/// The fold state of each folded fold frame of a case, from its reference file. The key of an
/// entry is the name of the first field of the frame.
fn frame_folds(case: &str) -> BTreeMap<String, SavedFold> {
    let recipe = plain_value(case);
    let mut folds = BTreeMap::new();
    for feature in list(&recipe["model"]["features"]) {
        if feature["kind"] != "folded_fold_frame" {
            continue;
        }
        let name = feature["name"].as_str().expect("name");
        let reference = reference_json(case, name);
        let limb = &reference["limb"];
        let params = limb["params"].as_object().expect("params");
        let mut params: Vec<(String, f64)> =
            params.iter().map(|(k, v)| (k.clone(), number(v))).collect();
        params.sort_by(|a, b| a.0.cmp(&b.0));
        let axis = numbers(&reference["axis"]["mean_lineation"]);
        folds.insert(
            format!("{name}__0"),
            SavedFold {
                fold_axis: Some([axis[0], axis[1], axis[2]]),
                // The recipe has no `invert_fold_norm`. `norm_target` is the target that the
                // alignment resolved, not this setting.
                invert_norm: false,
                fold_axis_rotation: None,
                fold_limb_rotation: Some(SavedProfile {
                    kind: "FourierSeriesFoldRotationAngleProfile".to_string(),
                    rotation_angle: numbers(&limb["rotation_angle"]),
                    fold_frame_coordinate: numbers(&limb["fold_frame_coordinate"]),
                    params,
                    evaluation_points: Vec::new(),
                }),
            },
        );
    }
    folds
}

/// Load the supplied recipe of a case with the solved fold frames. Nothing is solved.
fn supplied_engine(case: &str) -> (Folder, Model) {
    let folder = Folder::new(case);
    let text = supplied_text(case);
    let path = folder.path("recipe_supplied.yaml");
    std::fs::write(&path, &text).expect("recipe");
    // The fields of the case have the digest of the plain recipe. Write them again with the
    // digest of the supplied recipe.
    let digest = recipe_digest(&text, false).expect("digest");
    write_solved_fields(
        &folder.path("recipe_supplied.fields.npz"),
        &digest,
        &frame_fields(case).fields,
        &frame_folds(case),
    )
    .expect("fields");
    let engine = Model::from_recipe_file(&path, Arc::new(PanicFactory), options(true))
        .unwrap_or_else(|e| panic!("{case}: {e}"));
    (folder, engine)
}

/// Load the plain recipe of a case with the solved fold frames. Nothing is solved.
fn plain_engine(case: &str) -> (Folder, Model) {
    let folder = Folder::new(case);
    let path = folder.path("recipe.json");
    std::fs::write(&path, plain_value(case).to_string()).expect("recipe");
    // The file of the case has no fold state. Write it again with the fold state of the folded
    // fold frames.
    let digest = recipe_digest(&plain_value(case).to_string(), true).expect("digest");
    write_solved_fields(
        &folder.path("recipe.fields.npz"),
        &digest,
        &frame_fields(case).fields,
        &frame_folds(case),
    )
    .expect("fields");
    let engine = Model::from_recipe_file(&path, Arc::new(PanicFactory), options(true))
        .unwrap_or_else(|e| panic!("{case}: {e}"));
    (folder, engine)
}

/// Load a recipe value with the real methods and no fields.
fn solving_engine(folder: &Folder, recipe: &Value) -> Model {
    let path = folder.path("recipe.json");
    std::fs::write(&path, recipe.to_string()).expect("recipe");
    Model::from_recipe_file(&path, Arc::new(StandardFactory), options(false))
        .unwrap_or_else(|e| panic!("{e}"))
}

// ---- reference files ----

fn reference_json(case: &str, feature: &str) -> Value {
    let path = case_dir(case).join(format!("{feature}.json"));
    let text = std::fs::read_to_string(path).expect("reference file");
    serde_json::from_str(&text).expect("reference JSON")
}

/// Return a number of a reference file. A null is NaN.
fn number(v: &Value) -> f64 {
    if v.is_null() {
        f64::NAN
    } else {
        v.as_f64().expect("number")
    }
}

fn list(v: &Value) -> &[Value] {
    v.as_array().expect("list")
}

fn numbers(v: &Value) -> Vec<f64> {
    list(v).iter().map(number).collect()
}

/// Compare numbers within `tolerance * max(1, |x|)`. NaN equals NaN. The message gives only
/// the first difference, because the tables are large.
#[track_caller]
fn same_within(label: &str, tolerance: f64, actual: &[f64], expected: &[f64]) {
    assert_eq!(actual.len(), expected.len(), "{label}: length");
    for (i, (&a, &e)) in actual.iter().zip(expected).enumerate() {
        let equal = a == e || (a.is_nan() && e.is_nan());
        assert!(
            equal || (a - e).abs() <= tolerance * e.abs().max(1.0),
            "{label}[{i}]: {a} is not {e}"
        );
    }
}

/// Compare numbers within `1e-12` relative. NaN equals NaN.
#[track_caller]
fn same_numbers(label: &str, actual: &[f64], expected: &[f64]) {
    same_within(label, 1e-12, actual, expected);
}

#[track_caller]
fn same_list(label: &str, actual: &[f64], expected: &Value) {
    same_numbers(label, actual, &numbers(expected));
}

/// Compare numbers within an absolute tolerance. NaN equals NaN.
#[track_caller]
fn same_absolute(label: &str, tolerance: f64, actual: &[f64], expected: &[f64]) {
    assert_eq!(actual.len(), expected.len(), "{label}: length");
    for (i, (&a, &e)) in actual.iter().zip(expected).enumerate() {
        let equal = a == e || (a.is_nan() && e.is_nan());
        assert!(
            equal || (a - e).abs() <= tolerance,
            "{label}[{i}]: {a} is not {e} (tolerance {tolerance})"
        );
    }
}

/// Compare row indices with a list of a reference file.
#[track_caller]
fn same_rows(label: &str, actual: &[usize], expected: &Value) {
    let expected: Vec<usize> = list(expected)
        .iter()
        .map(|v| v.as_u64().expect("row index") as usize)
        .collect();
    assert_eq!(actual, expected, "{label}: rows");
}

/// Compare an optional number with a number or a null of a reference file.
#[track_caller]
fn same_option(label: &str, actual: Option<f64>, expected: &Value) {
    match actual {
        None => assert!(expected.is_null(), "{label}: expected {expected}"),
        Some(a) => same_numbers(label, &[a], &[number(expected)]),
    }
}

// ---- SC-001: the instructions ----

/// Compare the local frame of a job. No frame is the identity frame.
fn same_frame(frame: Option<&RigidTransform>, local_origin: &Value, rotation: &Value) {
    let frame = frame.copied().unwrap_or(RigidTransform::IDENTITY);
    same_list("local_origin", &frame.to_world([0.0; 3]), local_origin);
    for (i, row) in list(rotation).iter().enumerate() {
        let unit = std::array::from_fn(|k| if k == i { 1.0 } else { 0.0 });
        // `Rᵀ e_i` is the row `i` of the rotation.
        same_list("rotation", &frame.vector_to_world(unit), row);
    }
}

/// Compare the support of a job with a reference file.
fn same_support(job: &Job, expected: &Value) {
    let three = |key: &str| -> [f64; 3] { std::array::from_fn(|k| number(&expected[key][k])) };
    let (origin, step) = (three("origin"), three("step"));
    let cells: [usize; 3] =
        std::array::from_fn(|k| expected["cells"][k].as_u64().expect("cells") as usize);
    match expected["support"].as_str().expect("support") {
        "grid" => {
            assert!(job.mesh.is_none(), "not a grid job");
            same_numbers("origin", &job.grid.origin, &origin);
            same_numbers("step", &job.grid.step_vector, &step);
            assert_eq!(job.grid.nsteps, cells.map(|c| c + 1));
        }
        "tetra_p1" => {
            let mesh = job.mesh.as_ref().expect("mesh job");
            assert_eq!(mesh.support.order(), Order::P1);
            assert_eq!(mesh.support.frame(), job.frame.as_ref());
            let Search::Cells {
                origin: search_origin,
                nsteps_cells,
                step_vector,
            } = &*mesh.extra.search
            else {
                panic!("the search is not `Search::Cells`");
            };
            same_numbers("search origin", search_origin, &origin);
            same_numbers("search step", step_vector, &step);
            assert_eq!(*nsteps_cells, cells);
            let grid = StructuredGrid3D::new(origin, cells.map(|c| c + 1), step);
            let wanted = TetraSupport::from_grid(&grid, Order::P1, job.frame).expect("mesh");
            assert_eq!(mesh.support.n_nodes(), wanted.n_nodes());
            assert_eq!(mesh.support.n_elements(), wanted.n_elements());
            same_numbers(
                "mesh nodes",
                mesh.support.nodes().as_flattened(),
                wanted.nodes().as_flattened(),
            );
        }
        "tetra_p2" => {
            let mesh = job.mesh.as_ref().expect("mesh job");
            assert_eq!(mesh.support.order(), Order::P2);
            assert_eq!(expected["buckets"], json!(true));
            let Search::Buckets {
                origin: search_origin,
                nsteps,
                step_vector,
                ..
            } = &*mesh.extra.search
            else {
                panic!("the search is not `Search::Buckets`");
            };
            same_numbers("bucket origin", search_origin, &origin);
            same_numbers("bucket step", step_vector, &step);
            // `cells` of a P2 job is the node count of its bucket grid.
            assert_eq!(*nsteps, cells, "bucket nodes");
            assert_eq!(
                mesh.support.n_nodes() as u64,
                expected["n_nodes"].as_u64().expect("n_nodes"),
                "n_nodes"
            );
            assert_eq!(
                mesh.support.n_elements() as u64,
                expected["n_elements"].as_u64().expect("n_elements"),
                "n_elements"
            );
        }
        other => panic!("unknown support {other}"),
    }
    same_frame(
        job.frame.as_ref(),
        &expected["local_origin"],
        &expected["rotation"],
    );
}

/// Compare each data table of a job with a reference file.
fn same_data(job: &Job, expected: &Value) {
    let d = &job.data;
    let tables: [(&str, &Table); 7] = [
        ("value", &d.value),
        ("gradient", &d.gradient),
        ("normal", &d.normal),
        ("tangent", &d.tangent),
        ("interface", &d.interface),
        ("inequality", &d.inequality),
        ("inequality_pairs", &d.inequality_pairs),
    ];
    let expected = expected.as_object().expect("data");
    assert_eq!(expected.len(), tables.len());
    for (name, t) in tables {
        let e = &expected[name];
        // An empty table can have any number of columns.
        if !list(&e["values"]).is_empty() {
            assert_eq!(t.cols as u64, e["cols"].as_u64().expect("cols"), "{name}");
        }
        same_list(name, &t.values, &e["values"]);
    }
}

/// Return the setting `name` of a job.
fn setting<'a>(job: &'a Job, name: &str) -> Option<&'a SettingValue> {
    job.inputs
        .settings
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, v)| v)
}

/// Compare the selections, the regulariser, the settings and the mesh weights of a job.
fn same_inputs(job: &Job, expected: &Value) {
    let i = &job.inputs;
    let selections = &expected["selections"];
    for (name, rows) in [
        ("value", &i.value),
        ("gradient", &i.gradient),
        ("normal", &i.normal),
        ("tangent", &i.tangent),
        ("value_bound", &i.value_bound),
    ] {
        same_rows(name, &rows.rows, &selections[name]["rows"]);
        same_list(name, &rows.weights, &selections[name]["weights"]);
    }
    match &i.interface {
        None => assert!(selections["interface"].is_null(), "no interface rows"),
        Some((rows, weight)) => {
            same_rows("interface", rows, &selections["interface"][0]);
            same_numbers(
                "interface weight",
                &[*weight],
                &[number(&selections["interface"][1])],
            );
        }
    }
    let (p, e) = (&i.pair_bound, &selections["pair_bound"]);
    same_rows("pair a", &p.a, &e["a"]);
    same_rows("pair b", &p.b, &e["b"]);
    same_list("pair lower", &p.lower, &e["lower"]);
    same_list("pair upper", &p.upper, &e["upper"]);
    same_list("pair weights", &p.weights, &e["weights"]);

    let regularisation =
        ["dxx", "dyy", "dzz", "dxy", "dxz", "dyz"].map(|k| number(&expected["regularisation"][k]));
    same_numbers("regularisation", &i.regularisation, &regularisation);
    let border = ["dx", "dy", "dz"].map(|k| number(&expected["border"][k]));
    same_numbers("border", &i.border, &border);
    assert!(list(&expected["directional"]).is_empty());
    assert!(i.directional.is_empty());
    same_option("ridge_factor", i.ridge_factor, &expected["ridge_factor"]);

    let settings = expected["settings"].as_object().expect("settings");
    assert_eq!(i.settings.len(), settings.len(), "{:?}", i.settings);
    for (name, e) in settings {
        match setting(job, name) {
            Some(SettingValue::Int(a)) => assert_eq!(Some(*a), e.as_i64(), "{name}"),
            Some(SettingValue::Float(a)) => same_numbers(name, &[*a], &[number(e)]),
            other => panic!("setting {name}: {other:?}"),
        }
    }

    let weights = &expected["mesh_weights"];
    match &job.mesh {
        None => assert!(weights.is_null()),
        Some(mesh) => {
            let w = &mesh.weights;
            same_numbers(
                "mesh_weights",
                &[w.cgw, w.cpw, w.npw, w.gpw, w.tpw, w.steepness],
                &["cgw", "cpw", "npw", "gpw", "tpw", "steepness"].map(|k| number(&weights[k])),
            );
            assert_eq!(
                w.quadrature_points.map(|n| n as u64),
                weights["quadrature_points"].as_u64()
            );
        }
    }
}

/// Compare a rotation profile with a profile dict of a reference file.
fn same_profile(label: &str, profile: &RotationProfile, expected: &Value) {
    match *profile {
        RotationProfile::Fourier { c0, c1, c2, w } => {
            assert_eq!(expected["type"], json!("FOURIER_SERIES"), "{label}: type");
            let wanted = ["c0", "c1", "c2", "w"].map(|k| number(&expected[k]));
            same_numbers(label, &[c0, c1, c2, w], &wanted);
        }
        RotationProfile::Trigonometric {
            origin,
            wavelength,
            min,
            max,
        } => {
            assert_eq!(expected["type"], json!("TRIGONOMETRIC"), "{label}: type");
            let wanted = ["origin", "wavelength", "min", "max"].map(|k| number(&expected[k]));
            same_numbers(label, &[origin, wavelength, min, max], &wanted);
        }
    }
}

/// Compare the fold of a mesh job and its norm target with a reference file.
fn same_fold(engine: &Model, job: &Job, expected: &Value, norm_target: &Value) {
    let fold = job
        .mesh
        .as_ref()
        .and_then(|m| m.fold.as_ref())
        .expect("the job has a fold");
    let geometry = &fold.geometry;
    let frame: Vec<Reference> = list(&expected["frame"])
        .iter()
        .map(|r| Reference::Feature(r["feature"].as_u64().expect("feature") as usize))
        .collect();
    assert_eq!(geometry.frame.to_vec(), frame, "fold frame");
    same_list("fold scale", &geometry.scale, &expected["scale"]);
    match (&geometry.axis, &expected["axis"]) {
        (FoldAxis::Constant(a), e) if e.get("constant").is_some() => {
            same_list("fold axis", a, &e["constant"]);
        }
        (FoldAxis::Rotation(p), e) if e.get("rotation").is_some() => {
            same_profile("fold axis profile", p, &e["rotation"]);
        }
        (other, e) => panic!("fold axis {other:?} is not {e}"),
    }
    same_profile("fold limb", &geometry.limb, &expected["limb"]);
    assert_eq!(
        geometry.invert_norm,
        expected["invert_norm"].as_bool().expect("invert_norm"),
        "invert_norm"
    );

    let (w, e) = (&fold.weights, &expected["weights"]);
    same_option("orientation weight", w.orientation, &e["orientation"]);
    same_option("axis weight", w.axis, &e["axis"]);
    same_option("normalisation weight", w.normalisation, &e["normalisation"]);
    same_numbers("norm weight", &[w.norm], &[number(&e["norm"])]);
    match (w.regularisation, &e["regularisation"]) {
        (None, e) => assert!(e.is_null(), "regularisation weights: expected {e}"),
        (Some(r), e) => same_list("regularisation weights", &r, e),
    }
    let alignment = match w.alignment {
        Alignment::None => "none",
        Alignment::Warn => "warn",
        Alignment::Correct => "correct",
    };
    assert_eq!(e["alignment"].as_str(), Some(alignment), "alignment");
    let rule = match w.sample_rule {
        SampleRule::Centroid => "centroid",
        SampleRule::Gauss4 => "gauss4",
    };
    assert_eq!(e["sample_rule"].as_str(), Some(rule), "sample_rule");

    // The target of the fold norm row, from the normal rows of the job.
    let normals: Vec<[f64; 6]> = job
        .data
        .normal
        .values
        .chunks(job.data.normal.cols)
        .map(|r| std::array::from_fn(|k| r[k]))
        .collect();
    let (target, _) = fold_norm_target(
        engine.snapshot(),
        geometry,
        &normals,
        w.norm,
        w.alignment,
        1,
    );
    same_numbers("norm target", &[target], &[number(norm_target)]);
}

/// Compare the axis of a fold report with the `axis` of a reference file.
fn same_axis_source(axis: &AxisSource, expected: &Value) {
    match axis {
        AxisSource::Given(a) => same_list("given axis", a, &expected["given"]),
        AxisSource::MeanLineation(a) => same_list("mean lineation", a, &expected["mean_lineation"]),
        AxisSource::Rotation(_) => assert!(expected.get("rotation").is_some(), "{expected}"),
    }
}

/// Compare the instructions of one folded feature with its reference file.
fn check_instructions(engine: &Model, case: &str, feature: &str) {
    let expected = reference_json(case, feature);
    assert_eq!(expected["feature"].as_str(), Some(feature), "{case}");
    let instructions = engine
        .fold_instructions(feature)
        .unwrap_or_else(|e| panic!("{case}: {feature}: {e}"));
    let wanted = list(&expected["jobs"]);
    assert_eq!(instructions.jobs.len(), wanted.len(), "{case}: {feature}");
    for (job, e) in instructions.jobs.iter().zip(wanted) {
        let label = format!("{case}: {}", job.name);
        assert_eq!(Some(job.name.as_str()), e["feature"].as_str(), "{label}");
        let method = if job.mesh.is_none() { "fdi" } else { "pli" };
        assert_eq!(Some(method), e["method"].as_str(), "{label}");
        same_support(job, e);
        same_data(job, &e["data"]);
        same_inputs(job, e);
        assert_eq!(
            job.orthogonal.len(),
            list(&e["orthogonal"]).len(),
            "{label}"
        );
        let has_fold = job.mesh.as_ref().is_some_and(|m| m.fold.is_some());
        assert_eq!(has_fold, !e["fold"].is_null(), "{label}: fold");
        if has_fold {
            same_fold(engine, job, &e["fold"], &expected["norm_target"]);
        }
    }
    let report = instructions.fold.as_ref().expect("the fold report");
    same_axis_source(&report.axis, &expected["axis"]);
}

fn check_case_instructions(case: &str) {
    let (_folder, engine) = supplied_engine(case);
    let features = features_of(case);
    assert!(!features.is_empty(), "{case}: no reference file");
    for feature in features {
        check_instructions(&engine, case, feature);
    }
}

#[test]
fn sc001_instructions_an_fold() {
    check_case_instructions("an_fold");
}

#[test]
fn sc001_instructions_ex_fold_1_folded_foliation() {
    check_case_instructions("ex_fold_1_folded_foliation");
}

#[test]
fn sc001_instructions_ex_fold_2_refolded_folds() {
    check_case_instructions("ex_fold_2_refolded_folds");
}

#[test]
fn sc001_instructions_ex_fold_3_p2_fold() {
    check_case_instructions("ex_fold_3_p2_fold");
}

/// A fresh update builds the features in the Python order.
fn check_solve_order(case: &str) {
    let expected = reference_json(case, "s0");
    let folder = Folder::new(case);
    let mut engine = solving_engine(&folder, &supplied_value(case));
    let report = engine.update().unwrap_or_else(|e| panic!("{case}: {e}"));
    let order: Vec<String> = list(&expected["solve_order"])
        .iter()
        .map(|n| n.as_str().expect("name").to_string())
        .collect();
    assert_eq!(report.built, order, "{case}");
}

#[test]
fn sc001_solve_order_an_fold() {
    check_solve_order("an_fold");
}

#[test]
fn sc001_solve_order_ex_fold_1_folded_foliation() {
    check_solve_order("ex_fold_1_folded_foliation");
}

#[test]
fn sc001_solve_order_ex_fold_2_refolded_folds() {
    check_solve_order("ex_fold_2_refolded_folds");
}

#[test]
#[ignore = "slow: the update solves a P2 fold"]
fn sc001_solve_order_ex_fold_3_p2_fold() {
    check_solve_order("ex_fold_3_p2_fold");
}

// ---- SC-002, SC-003: the angles and the fit ----

/// The fold report of a feature of a model with the solved fold frames.
fn fitted_report(engine: &Model, case: &str, feature: &str) -> FoldReport {
    engine
        .fold_instructions(feature)
        .unwrap_or_else(|e| panic!("{case}: {feature}: {e}"))
        .fold
        .unwrap_or_else(|| panic!("{case}: {feature}: no fold report"))
}

/// The limb angles are the Python angles within `1e-8` degrees (SC-002).
fn check_angles(case: &str) {
    let (_folder, engine) = plain_engine(case);
    for feature in features_of(case) {
        let expected = reference_json(case, feature);
        let report = fitted_report(&engine, case, feature);
        same_absolute(
            &format!("{case}: {feature}: limb angles"),
            1e-8,
            &report.limb.angles,
            &numbers(&expected["limb"]["rotation_angle"]),
        );
        if let AxisSource::Rotation(axis) = &report.axis {
            same_absolute(
                &format!("{case}: {feature}: axis angles"),
                1e-8,
                &axis.angles,
                &numbers(&expected["axis_profile"]["rotation_angle"]),
            );
        } else {
            assert!(expected["axis_profile"].is_null(), "{case}: {feature}");
        }
    }
}

#[test]
fn sc002_angles_an_fold() {
    check_angles("an_fold");
}

#[test]
fn sc002_angles_ex_fold_1_folded_foliation() {
    check_angles("ex_fold_1_folded_foliation");
}

#[test]
fn sc002_angles_ex_fold_2_refolded_folds() {
    check_angles("ex_fold_2_refolded_folds");
}

#[test]
fn sc002_angles_ex_fold_3_p2_fold() {
    check_angles("ex_fold_3_p2_fold");
}

/// The first guess of the wavelength of the limb fit: the key `limb_wl` of the recipe, or the
/// first wavelength of the S-variogram.
fn limb_guess(recipe: &Value, feature: &str, report: &FoldReport) -> f64 {
    let entry = list(&recipe["model"]["features"])
        .iter()
        .find(|f| f["name"] == json!(feature))
        .expect("feature of the recipe");
    match entry["settings"]["limb_wl"].as_f64() {
        Some(w) => w,
        None => report
            .limb
            .svariogram
            .as_ref()
            .and_then(|s| s.wavelengths.first().copied())
            .expect("a guess from the key limb_wl or the S-variogram"),
    }
}

/// The wavelength guess is the Python guess within `1e-9` relative, and the fitted profile at
/// the data points is the Python profile within 0.1 degree (SC-003).
fn check_fit(case: &str) {
    let (_folder, engine) = plain_engine(case);
    let recipe = plain_value(case);
    for feature in features_of(case) {
        let expected = reference_json(case, feature);
        let limb = &expected["limb"];
        let report = fitted_report(&engine, case, feature);
        assert!(
            matches!(report.limb.source, ProfileSource::Fitted { .. }),
            "{case}: {feature}: the limb is fitted"
        );
        let guess = limb_guess(&recipe, feature, &report);
        same_within(
            &format!("{case}: {feature}: wavelength guess"),
            1e-9,
            &[guess],
            &[number(&limb["wavelength_guess"])],
        );
        let fitted: Vec<f64> = report
            .limb
            .coordinate
            .iter()
            .map(|&s| report.limb.profile.angle(s))
            .collect();
        same_absolute(
            &format!("{case}: {feature}: fitted angle"),
            0.1,
            &fitted,
            &numbers(&limb["fitted_angle"]),
        );
    }
}

#[test]
fn sc003_fit_an_fold() {
    check_fit("an_fold");
}

#[test]
fn sc003_fit_ex_fold_1_folded_foliation() {
    check_fit("ex_fold_1_folded_foliation");
}

#[test]
fn sc003_fit_ex_fold_2_refolded_folds() {
    check_fit("ex_fold_2_refolded_folds");
}

#[test]
fn sc003_fit_ex_fold_3_p2_fold() {
    check_fit("ex_fold_3_p2_fold");
}

// ---- SC-011: no Python ----

/// The cell centres of a grid of `cells` in the model box, x slowest, and the largest side.
fn cell_centres(engine: &Model, cells: [usize; 3]) -> (Vec<f64>, f64) {
    let model = &engine.recipe().model;
    let origin = model.bounding_box.origin;
    let side: [f64; 3] = std::array::from_fn(|a| model.bounding_box.maximum[a] - origin[a]);
    let centre = |a: usize, i: usize| origin[a] + (i as f64 + 0.5) * (side[a] / cells[a] as f64);
    let mut points = Vec::with_capacity(3 * cells.iter().product::<usize>());
    for i in 0..cells[0] {
        for j in 0..cells[1] {
            for k in 0..cells[2] {
                points.extend([centre(0, i), centre(1, j), centre(2, k)]);
            }
        }
    }
    (points, side.into_iter().fold(0.0, f64::max))
}

/// The recipe of `an_fold` goes to `evaluate_feature` with the factory of the crate, with no
/// Python (SC-011). The recipe has no supplied profile, so the update fits the limb.
#[test]
fn sc011_an_fold_evaluates_from_the_recipe() {
    let folder = Folder::new("an_fold");
    let mut engine = solving_engine(&folder, &plain_value("an_fold"));
    let report = engine.update().expect("update");
    assert_eq!(report.built, ["s1", "s0"]);
    assert!(engine.stale().is_empty(), "stale: {:?}", engine.stale());
    let fold = engine.fold_report("s0").expect("fold report");
    assert!(
        matches!(fold.limb.source, ProfileSource::Fitted { .. }),
        "the limb is fitted"
    );
    let (points, _) = cell_centres(&engine, [10, 10, 5]);
    let values = engine.evaluate_feature("s0", &points).expect("values");
    assert_eq!(values.len() * 3, points.len());
    assert!(
        values.iter().all(|v| v.is_finite()),
        "a value is not finite"
    );
}

// ---- SC-012: the history fold event ----

/// The recipe of `an_fold` with `s0` a foliation and the fold keys of `s0` in a history fold
/// event after the unit of the group of `s0`.
fn event_recipe() -> Value {
    let mut recipe = supplied_value("an_fold");
    let features = recipe["model"]["features"]
        .as_array_mut()
        .expect("features");
    let s0 = features
        .iter_mut()
        .find(|f| f["name"] == json!("s0"))
        .expect("s0");
    s0["kind"] = json!("foliation");
    s0.as_object_mut().expect("entry").remove("fold_frame");
    let settings = s0["settings"].as_object_mut().expect("settings");
    let mut fold_keys = serde_json::Map::new();
    for key in FOLD_KEYS {
        if let Some(value) = settings.remove(key) {
            fold_keys.insert(key.to_string(), value);
        }
    }
    assert!(fold_keys.contains_key("limb_profile"));
    recipe["model"]["history"] = json!([
        {"kind": "unit", "name": "u0", "thickness": 100.0,
         "group": {"name": "s0", "feature": "s0", "base_value": -100.0}},
        {"kind": "unit", "name": "u1", "thickness": 100.0},
        {"kind": "unit", "name": "u2", "thickness": 100.0},
        {"kind": "fold", "name": "f1", "frame": "s1", "settings": fold_keys},
    ]);
    recipe
}

/// Compare 2 instructions of the same folded feature. The numbers are within `1e-12`.
fn same_instructions(a: &FoldInstructions, b: &FoldInstructions) {
    assert_eq!(a.jobs.len(), b.jobs.len(), "jobs");
    for (x, y) in a.jobs.iter().zip(&b.jobs) {
        assert_eq!(x.name, y.name, "name");
        let tables = |j: &Job| {
            [
                j.data.value.values.clone(),
                j.data.gradient.values.clone(),
                j.data.normal.values.clone(),
                j.data.tangent.values.clone(),
                j.data.interface.values.clone(),
                j.data.inequality.values.clone(),
                j.data.inequality_pairs.values.clone(),
            ]
        };
        for (t, (p, q)) in tables(x).iter().zip(tables(y)).enumerate() {
            same_numbers(&format!("{}: table {t}", x.name), p, &q);
        }
        assert_eq!(
            format!("{:?}", x.inputs.settings),
            format!("{:?}", y.inputs.settings),
            "settings"
        );
        assert_eq!(
            format!(
                "{:?}",
                (&x.inputs.value, &x.inputs.normal, &x.inputs.tangent)
            ),
            format!(
                "{:?}",
                (&y.inputs.value, &y.inputs.normal, &y.inputs.tangent)
            ),
            "selections"
        );
        same_numbers(
            "regularisation",
            &x.inputs.regularisation,
            &y.inputs.regularisation,
        );
        let (mx, my) = (x.mesh.as_ref(), y.mesh.as_ref());
        assert_eq!(mx.is_some(), my.is_some(), "mesh job");
        if let (Some(mx), Some(my)) = (mx, my) {
            assert_eq!(mx.support.n_nodes(), my.support.n_nodes(), "n_nodes");
            assert_eq!(
                mx.support.n_elements(),
                my.support.n_elements(),
                "n_elements"
            );
            assert_eq!(
                format!("{:?}", mx.weights),
                format!("{:?}", my.weights),
                "mesh weights"
            );
            assert_eq!(
                mx.fold.as_ref().map(|f| &f.geometry),
                my.fold.as_ref().map(|f| &f.geometry),
                "fold geometry"
            );
            assert_eq!(
                format!("{:?}", mx.fold.as_ref().map(|f| &f.weights)),
                format!("{:?}", my.fold.as_ref().map(|f| &f.weights)),
                "fold weights"
            );
        }
    }
    assert_eq!(a.fold, b.fold, "fold report");
}

/// The history fold event gives the same instructions and values as the explicit fold keys
/// of `s0` (SC-012). Both recipes have the supplied profiles.
#[test]
fn sc012_history_fold_event_equals_the_explicit_fold() {
    let explicit_folder = Folder::new("an_fold");
    let mut explicit = solving_engine(&explicit_folder, &supplied_value("an_fold"));
    let event_folder = Folder::new("an_fold");
    {
        let path = event_folder.path("data.csv");
        let text = std::fs::read_to_string(&path).unwrap();
        let mut out = String::new();
        for (i, line) in text.lines().enumerate() {
            let mut f: Vec<String> = line.split(',').map(String::from).collect();
            if i > 0 && f[4] == "s0" {
                f[4].clear();
                let (unit, kind) = if f[6].is_empty() {
                    match f[3].as_str() {
                        "-100.0" => ("u0", "base"),
                        "0.0" => ("u0", "top"),
                        _ => ("u2", "base"),
                    }
                } else {
                    ("u0", "orientation")
                };
                f[3].clear();
                if kind != "orientation" {
                    f[3] = String::new();
                }
                f[9] = unit.into();
                f[10] = kind.into();
            }
            out.push_str(&f.join(","));
            out.push('\n');
        }
        std::fs::write(&path, out).unwrap();
    }
    let mut event = solving_engine(&event_folder, &event_recipe());
    explicit.update().expect("update of the explicit model");
    event.update().expect("update of the event model");

    let wanted = explicit.fold_instructions("s0").expect("explicit");
    let found = event.fold_instructions("s0").expect("event");
    same_instructions(&found, &wanted);

    let (points, side) = cell_centres(&explicit, [10, 10, 5]);
    let a = explicit.evaluate_feature("s0", &points).expect("values");
    let b = event.evaluate_feature("s0", &points).expect("values");
    same_absolute("values of s0", 1e-8 * side, &b, &a);
}

// ---- SC-004, SC-005, SC-009: the re-solve tier, the unit ids and the faulted fold ----

pub mod common;

/// The grid of `GRID_CELLS` in `tests/model_golden/measures.py`.
const GOLDEN_CELLS: [usize; 3] = [100, 100, 50];

/// The folder of a golden case of spec 008.
fn golden_dir(case: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/model_golden/cases")
        .join(case)
}

/// Return the version 3 recipe of a golden case. The tests run in parallel and convert one
/// at a time.
fn golden_v3(case: &str) -> PathBuf {
    static CONVERT: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = CONVERT.lock().unwrap_or_else(|e| e.into_inner());
    common::v3::v3_recipe(&golden_dir(case).join("recipe.yaml"))
}

/// Make an engine from a golden recipe with the engine fit and the methods of the crate, and
/// do the first update.
fn golden(case: &str) -> Model {
    let mut engine =
        Model::from_recipe_file(&golden_v3(case), Arc::new(StandardFactory), options(false))
            .unwrap_or_else(|e| panic!("{case}: {e}"));
    engine
        .update()
        .unwrap_or_else(|e| panic!("{case}: update: {e}"));
    engine
}

/// The bytes of the array `name` of an npz file.
fn npz_bytes(path: &Path, name: &str) -> Vec<u8> {
    use std::io::Read;
    let file = std::fs::File::open(path).expect("npz file");
    let mut archive = zip::ZipArchive::new(file).expect("zip");
    let mut bytes = Vec::new();
    archive
        .by_name(&format!("{name}.npy"))
        .unwrap_or_else(|_| panic!("array {name} of the npz file"))
        .read_to_end(&mut bytes)
        .expect("bytes of the array");
    bytes
}

/// The names of the arrays of an npz file.
fn npz_names(path: &Path) -> Vec<String> {
    let file = std::fs::File::open(path).expect("npz file");
    let archive = zip::ZipArchive::new(file).expect("zip");
    archive
        .file_names()
        .filter_map(|n| n.strip_suffix(".npy").map(str::to_string))
        .collect()
}

/// The values of the array `name` of an npz file, in C order.
fn npz_values<T: npyz::Deserialize>(path: &Path, name: &str) -> Vec<T> {
    let bytes = npz_bytes(path, name);
    let npy = npyz::NpyFile::new(bytes.as_slice()).expect("npy");
    assert_eq!(npy.order(), npyz::Order::C, "order of {name}");
    npy.into_vec::<T>().expect("values")
}

/// The values of a golden feature at points. A name `<frame>__<c>` is the coordinate `c` of
/// a fold frame. Any other name is a feature.
fn golden_values(engine: &Model, name: &str, points: &[f64]) -> Vec<f64> {
    match name.split_once("__") {
        Some((frame, c)) => engine
            .evaluate_fold_frame(frame, c.parse().expect("coordinate"), points)
            .unwrap_or_else(|e| panic!("{name}: {e}")),
        None => engine
            .evaluate_feature(name, points)
            .unwrap_or_else(|e| panic!("{name}: {e}")),
    }
}

/// The norm of the gradient of a golden feature at points, from central differences with the
/// step `step`.
fn golden_gradient_norms(engine: &Model, name: &str, points: &[f64], step: f64) -> Vec<f64> {
    let mut norm = vec![0.0; points.len() / 3];
    for axis in 0..3 {
        let shifted = |sign: f64| {
            let mut p = points.to_vec();
            for q in p.as_chunks_mut::<3>().0 {
                q[axis] += sign * step;
            }
            golden_values(engine, name, &p)
        };
        let (up, down) = (shifted(1.0), shifted(-1.0));
        for (n, (u, d)) in norm.iter_mut().zip(up.iter().zip(&down)) {
            *n += ((u - d) / (2.0 * step)).powi(2);
        }
    }
    norm.into_iter().map(f64::sqrt).collect()
}

/// The unit ids of the reference of a case, with the id -1 of Python changed to the id of the
/// basement of the engine (spec 020).
fn reference_ids(engine: &Model, case: &str) -> Vec<i64> {
    let basement = engine.history().basement.as_ref().map_or(-1, |b| b.id);
    npz_values::<i32>(&golden_dir(case).join("reference.npz"), "ids")
        .into_iter()
        .map(|id| if id == -1 { basement } else { i64::from(id) })
        .collect()
}

/// The re-solve tier of spec 008 (C-002) for the cases of this file: the model ids agree in
/// 99.5 % of the cells, the surfaces are within `1e-3 *` the box size of the level sets, and
/// the NaN masks agree away from a change of the mask. The misfit is not compared: it needs
/// the data of the case. `tests/model_golden` compares it.
fn check_resolve_tier(case: &str, engine: &Model) {
    let reference = golden_dir(case).join("reference.npz");
    let (points, side) = cell_centres(engine, GOLDEN_CELLS);

    let ids = engine.evaluate_ids(&points).expect("ids");
    let wanted = reference_ids(engine, case);
    assert_eq!(ids.len(), wanted.len(), "{case}: ids");
    let same = ids.iter().zip(&wanted).filter(|(a, b)| a == b).count();
    let agreement = same as f64 / ids.len() as f64;
    assert!(agreement >= 0.995, "{case}: id agreement {agreement}");

    let mut surfaces = 0;
    for key in npz_names(&reference) {
        let Some((name, level)) = key
            .strip_prefix("surface::")
            .and_then(|k| k.split_once('@'))
        else {
            continue;
        };
        let level: f64 = level.parse().expect("level in the key");
        let vertices = npz_values::<f64>(&reference, &key);
        let value = golden_values(engine, name, &vertices);
        let norm = golden_gradient_norms(engine, name, &vertices, 1e-4 * side);
        let worst = value
            .iter()
            .zip(&norm)
            .filter(|(v, _)| v.is_finite())
            .map(|(v, n)| (v - level).abs() / n)
            .fold(0.0, f64::max);
        assert!(
            worst <= 1e-3 * side,
            "{case}: surface {key}: distance {worst} is above {}",
            1e-3 * side
        );
        surfaces += 1;
    }
    assert!(surfaces > 0, "{case}: no surface is compared");

    for key in npz_names(&reference) {
        let Some(name) = key.strip_prefix("nan::") else {
            continue;
        };
        let expected = npz_values::<bool>(&reference, &key);
        let found: Vec<bool> = golden_values(engine, name, &points)
            .iter()
            .map(|v| v.is_nan())
            .collect();
        // A cell with a 6-neighbour that has another value is a boundary cell.
        let at = |i: usize, j: usize, k: usize| (i * GOLDEN_CELLS[1] + j) * GOLDEN_CELLS[2] + k;
        let mut wrong = 0;
        for i in 0..GOLDEN_CELLS[0] {
            for j in 0..GOLDEN_CELLS[1] {
                for k in 0..GOLDEN_CELLS[2] {
                    let c = at(i, j, k);
                    let neighbours = [
                        (i > 0).then(|| at(i - 1, j, k)),
                        (i + 1 < GOLDEN_CELLS[0]).then(|| at(i + 1, j, k)),
                        (j > 0).then(|| at(i, j - 1, k)),
                        (j + 1 < GOLDEN_CELLS[1]).then(|| at(i, j + 1, k)),
                        (k > 0).then(|| at(i, j, k - 1)),
                        (k + 1 < GOLDEN_CELLS[2]).then(|| at(i, j, k + 1)),
                    ];
                    let boundary = neighbours
                        .into_iter()
                        .flatten()
                        .any(|n| expected[n] != expected[c]);
                    wrong += usize::from(!boundary && found[c] != expected[c]);
                }
            }
        }
        assert_eq!(wrong, 0, "{case}: {name}: NaN points differ");
    }
}

/// The depth where the feature `name` has `value` on the vertical line at `(x, y)`, or NaN.
/// The test scans 201 points from the bottom to the top of the box. The first sign change
/// of `f - value` gets a bisection to `1e-6` (`horizon_depth` of `tests/model_golden/analytic.py`).
fn horizon_depth(engine: &Model, name: &str, value: f64, x: f64, y: f64) -> f64 {
    let (low, high) = {
        let b = &engine.recipe().model.bounding_box;
        (b.origin[2], b.maximum[2])
    };
    let g = |zs: &[f64]| -> Vec<f64> {
        let points: Vec<f64> = zs.iter().flat_map(|&z| [x, y, z]).collect();
        golden_values(engine, name, &points)
            .into_iter()
            .map(|v| v - value)
            .collect()
    };
    let z: Vec<f64> = (0..201)
        .map(|i| low + (high - low) * i as f64 / 200.0)
        .collect();
    let f = g(&z);
    for i in 0..z.len() - 1 {
        if f[i].is_nan() || f[i + 1].is_nan() {
            continue;
        }
        if f[i] == 0.0 {
            return z[i];
        }
        if f[i] * f[i + 1] < 0.0 {
            let (mut lo, mut hi, mut flo) = (z[i], z[i + 1], f[i]);
            while hi - lo > 1e-6 {
                let mid = 0.5 * (lo + hi);
                let fm = g(&[mid])[0];
                if fm * flo <= 0.0 {
                    hi = mid;
                } else {
                    lo = mid;
                    flo = fm;
                }
            }
            return 0.5 * (lo + hi);
        }
    }
    f64::NAN
}

/// The analytic measure of the fold of `an_fold` (`_check_fold` of
/// `tests/model_golden/analytic.py`): the depth of 3 horizons of `s0` on 20 x 20 lines is
/// within 25 of the sine of the generating geometry.
fn check_analytic_fold(engine: &Model) {
    let (amplitude, wavelength) = (50.0, 500.0);
    let k = 2.0 * std::f64::consts::PI / wavelength;
    let lines: Vec<f64> = (0..20).map(|i| 100.0 + 800.0 * i as f64 / 19.0).collect();
    for z0 in [150.0, 250.0, 350.0] {
        let mut worst: f64 = 0.0;
        for &x in &lines {
            for &y in &lines {
                let truth = z0 + amplitude * (k * x).sin();
                let error = (horizon_depth(engine, "s0", z0 - 250.0, x, y) - truth).abs();
                worst = worst.max(if error.is_nan() { f64::INFINITY } else { error });
            }
        }
        assert!(worst <= 25.0, "depth {z0}: error {worst} is above 25");
    }
}

/// SC-004: `an_fold` with the engine fit passes the re-solve tier and its analytic measure.
#[test]
fn gold_resolve_an_fold() {
    let engine = golden("an_fold");
    check_resolve_tier("an_fold", &engine);
    check_analytic_fold(&engine);
}

/// SC-004: `ex_fold_1_folded_foliation` with the engine fit passes the re-solve tier.
#[test]
fn gold_resolve_ex_fold_1_folded_foliation() {
    let case = "ex_fold_1_folded_foliation";
    check_resolve_tier(case, &golden(case));
}

/// SC-004: `ex_fold_2_refolded_folds` with the engine fit passes the re-solve tier.
#[test]
fn gold_resolve_ex_fold_2_refolded_folds() {
    let case = "ex_fold_2_refolded_folds";
    check_resolve_tier(case, &golden(case));
}

/// SC-004: `ex_fold_3_p2_fold` with the engine fit passes the re-solve tier.
#[test]
#[ignore = "P2 mesh solves parked; see spec 030"]
fn gold_resolve_ex_fold_3_p2_fold() {
    let case = "ex_fold_3_p2_fold";
    check_resolve_tier(case, &golden(case));
}

// ---- SC-005: the unit ids ----

/// The ids of a case are the stored ids in at least 99.5 % of the points that are not near a
/// unit boundary. A point is near a boundary if it is nearer than `1e-3 *` the largest box
/// side to a level of a group of the history.
fn check_ids(case: &str) {
    let engine = golden(case);
    let (points, side) = cell_centres(&engine, GOLDEN_CELLS);
    let margin = 1e-3 * side;
    let ids = engine.evaluate_ids(&points).expect("ids");
    let wanted = reference_ids(&engine, case);
    assert_eq!(ids.len(), wanted.len(), "{case}: ids");

    // The distance of each point to a level of the group of each unit.
    let mut near = vec![false; ids.len()];
    let history = engine.history();
    for group in &history.groups {
        let levels: Vec<f64> = engine
            .boundary_values(&group.name)
            .expect("boundary values")
            .into_iter()
            .filter(|v| v.is_finite())
            .collect();
        let value = golden_values(&engine, &group.name, &points);
        let norm = golden_gradient_norms(&engine, &group.name, &points, 0.1 * margin);
        for (i, flag) in near.iter_mut().enumerate() {
            *flag |= levels
                .iter()
                .any(|l| (value[i] - l).abs() / norm[i] <= margin);
        }
    }
    let compared: Vec<usize> = (0..ids.len()).filter(|&i| !near[i]).collect();
    assert!(!compared.is_empty(), "{case}: no id is compared");
    let same = compared.iter().filter(|&&i| ids[i] == wanted[i]).count();
    let agreement = same as f64 / compared.len() as f64;
    assert!(
        agreement >= 0.995,
        "{case}: {same} of {} ids agree ({agreement})",
        compared.len()
    );
}

#[test]
fn gold_ids_an_fold() {
    check_ids("an_fold");
}

#[test]
fn gold_ids_ex_fold_2_refolded_folds() {
    check_ids("ex_fold_2_refolded_folds");
}

// ---- SC-009: the faulted fold ----

/// A temporary folder with the recipe and the data of the case `faulted_fold`.
fn faulted_folder() -> Folder {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "golden_fold_faulted_{}_{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    for name in ["recipe.yaml", "model_data.csv"] {
        std::fs::copy(case_dir("faulted_fold").join(name), folder.join(name)).expect(name);
    }
    Folder(folder)
}

/// Build the faulted fold with the methods of the crate. Return the engine and the build
/// order.
fn faulted_engine(folder: &Folder) -> (Model, Vec<String>) {
    let mut engine = Model::from_recipe_file(
        &folder.path("recipe.yaml"),
        Arc::new(StandardFactory),
        options(false),
    )
    .unwrap_or_else(|e| panic!("faulted_fold: {e}"));
    let report = engine
        .update()
        .unwrap_or_else(|e| panic!("faulted_fold: update: {e}"));
    (engine, report.built)
}

fn faulted_reference() -> PathBuf {
    case_dir("faulted_fold").join("reference.npz")
}

/// The fault is built before the fold frame, and the model builds.
#[test]
fn gold_faulted_builds_the_fault_before_the_fold_frame() {
    let folder = faulted_folder();
    let (engine, built) = faulted_engine(&folder);
    let position = |name: &str| {
        built
            .iter()
            .position(|n| n == name)
            .unwrap_or_else(|| panic!("{name} is not in {built:?}"))
    };
    assert!(position("fault_0") < position("fold_frame"), "{built:?}");
    assert!(
        position("fold_frame") < position("folded_unit"),
        "{built:?}"
    );
    assert!(engine.stale().is_empty(), "stale: {:?}", engine.stale());
}

/// The limb angles are the Python angles within `1e-4` degrees.
#[test]
fn gold_faulted_limb_angles_are_the_reference() {
    let folder = faulted_folder();
    let (engine, _) = faulted_engine(&folder);
    let report = engine.fold_report("folded_unit").expect("fold report");
    let wanted = npz_values::<f64>(&faulted_reference(), "rotation_angle");
    // Solve noise of a Rust-solved frame: max 2.17e-5 degrees measured; FR-008 allows 0.1 degrees.
    same_absolute(
        "faulted_fold: limb angles",
        1e-4,
        &report.limb.angles,
        &wanted,
    );
}

/// The values of `folded_unit` at the reference points are the reference values within the
/// re-solve tier: the distance to the reference level, value over gradient norm, is within
/// `1e-3 *` the largest box side.
#[test]
fn gold_faulted_values_are_the_reference() {
    let folder = faulted_folder();
    let (engine, _) = faulted_engine(&folder);
    let reference = faulted_reference();
    let points = npz_values::<f64>(&reference, "points");
    let wanted = npz_values::<f64>(&reference, "values::folded_unit");
    let found = engine
        .evaluate_feature("folded_unit", &points)
        .expect("values");
    let gradients = engine
        .evaluate_gradients("folded_unit", points.as_chunks::<3>().0)
        .expect("gradients");
    let model = &engine.recipe().model;
    let side = (0..3)
        .map(|a| model.bounding_box.maximum[a] - model.bounding_box.origin[a])
        .fold(0.0, f64::max);
    let mut compared = 0;
    for i in 0..wanted.len() {
        if wanted[i].is_nan() {
            continue;
        }
        compared += 1;
        let g = gradients[i];
        let distance =
            (found[i] - wanted[i]).abs() / (g[0] * g[0] + g[1] * g[1] + g[2] * g[2]).sqrt();
        assert!(
            distance <= 1e-3 * side,
            "value {i}: {} is not {} (distance {distance})",
            found[i],
            wanted[i]
        );
    }
    assert!(compared > 0, "no value is compared");
}

/// The unit vector of the central-difference gradient of a frame coordinate of the fault.
fn fault_frame_direction(engine: &Model, coordinate: usize, p: [f64; 3], step: f64) -> [f64; 3] {
    let mut g = [0.0; 3];
    for (axis, value) in g.iter_mut().enumerate() {
        let at = |sign: f64| {
            let mut q = p;
            q[axis] += sign * step;
            engine
                .evaluate_fault_frame("fault_0", coordinate, &q)
                .expect("frame")[0]
        };
        *value = at(1.0) - at(-1.0);
    }
    let norm = g.iter().map(|v| v * v).sum::<f64>().sqrt();
    g.map(|v| v / norm)
}

/// The fault displacement of `fault_0` at a point.
fn fault_displacement(engine: &Model, p: [f64; 3]) -> f64 {
    engine
        .evaluate_fault_displacement("fault_0", &p)
        .expect("displacement")[0]
}

/// Stated check: a point on the hanging wall and a point on the foot wall at the same distance
/// from the fault surface, with the hanging wall point moved back by the fault displacement
/// along the slip direction, have the same value of `folded_unit` within `1e-3 *` the range of
/// the reference values. The test uses 20 pairs.
#[test]
fn gold_faulted_the_fault_displacement_moves_the_unit_back() {
    let folder = faulted_folder();
    let (engine, _) = faulted_engine(&folder);
    let reference = faulted_reference();
    let wanted = npz_values::<f64>(&reference, "values::folded_unit");
    let range = wanted.iter().copied().fold(f64::MIN, f64::max)
        - wanted.iter().copied().fold(f64::MAX, f64::min);
    let model = &engine.recipe().model;
    let side = (0..3)
        .map(|a| model.bounding_box.maximum[a] - model.bounding_box.origin[a])
        .fold(0.0, f64::max);
    let step = 1e-4 * side;
    let full = engine
        .recipe()
        .model
        .features
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .find_map(|f| match f {
            loop_model_core::recipe::Feature::Fault(e) if e.name == "fault_0" => {
                Some(e.displacement.abs())
            }
            _ => None,
        });
    let full = full.expect("fault_0 in the recipe");

    // Points of the reference grid near the fault, moved onto the fault surface.
    let points = npz_values::<f64>(&reference, "points");
    let mut on_surface = Vec::new();
    for p in points.as_chunks::<3>().0 {
        let mut q = *p;
        for _ in 0..3 {
            let value = engine
                .evaluate_fault_frame("fault_0", 0, &q)
                .expect("frame")[0];
            let n = fault_frame_direction(&engine, 0, q, step);
            let norm = {
                let h = step;
                let up = engine
                    .evaluate_fault_frame(
                        "fault_0",
                        0,
                        &[q[0] + h * n[0], q[1] + h * n[1], q[2] + h * n[2]],
                    )
                    .expect("frame")[0];
                (up - value) / h
            };
            if !(value.is_finite() && norm.is_finite() && norm != 0.0) {
                break;
            }
            q = std::array::from_fn(|a| q[a] - value / norm * n[a]);
        }
        let value = engine
            .evaluate_fault_frame("fault_0", 0, &q)
            .expect("frame")[0];
        if value.is_finite() && value.abs() < 1e-3 * side {
            on_surface.push(q);
        }
    }
    assert!(
        on_surface.len() >= 20,
        "{} points on the fault",
        on_surface.len()
    );
    let stride = on_surface.len() / 20;
    let mut pairs = 0;
    for p in on_surface.iter().step_by(stride).take(20) {
        let n = fault_frame_direction(&engine, 0, *p, step);
        // The distance from the surface where the displacement is the full displacement on
        // one side and 0 on the other side.
        let reach = |sign: f64| -> Option<(f64, f64)> {
            (1..=4000).map(f64::from).find_map(|t| {
                let q: [f64; 3] = std::array::from_fn(|a| p[a] + sign * t * n[a]);
                let d = fault_displacement(&engine, q);
                (d.abs() >= 0.999 * full || d == 0.0).then_some((t, d))
            })
        };
        let (Some((t_up, d_up)), Some((t_down, d_down))) = (reach(1.0), reach(-1.0)) else {
            panic!("the displacement has no full or zero value near {p:?}");
        };
        assert!(
            (d_up == 0.0) != (d_down == 0.0),
            "one side must have no displacement: {d_up} and {d_down}"
        );
        let (sign, distance) = if d_up != 0.0 {
            (1.0, t_up.max(t_down))
        } else {
            (-1.0, t_up.max(t_down))
        };
        let hanging: [f64; 3] = std::array::from_fn(|a| p[a] + sign * distance * n[a]);
        let slip = fault_frame_direction(&engine, 1, hanging, step);
        let d = fault_displacement(&engine, hanging);
        assert!(d.abs() >= 0.999 * full, "hanging wall displacement {d}");
        // The foot wall point is at the same distance from the surface. Python restores a
        // point with `p + d * slip` (`FaultChain::apply`).
        let foot: [f64; 3] =
            std::array::from_fn(|a| hanging[a] + d * slip[a] - 2.0 * sign * distance * n[a]);
        let value = |q: &[f64; 3]| engine.evaluate_feature("folded_unit", q).expect("value")[0];
        let (a, b) = (value(&hanging), value(&foot));
        assert!(
            (a - b).abs() <= 1e-3 * range,
            "pair at {p:?}: {a} is not {b} (tolerance {})",
            1e-3 * range
        );
        pairs += 1;
    }
    assert_eq!(pairs, 20);
}
