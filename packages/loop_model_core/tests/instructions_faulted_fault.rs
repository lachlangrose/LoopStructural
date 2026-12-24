//! Tests of the faulted fault of spec 022: the instructions, the restored rows, the unit ids
//! and the displacements of the 2 reference cases against Python (SC-001, SC-002, SC-003,
//! SC-011, FR-018 to FR-020).
//!
//! The data is in `tests/data/faulted_faults/<case>/`. Python made the references from the
//! model that it reloaded from its version 2 recipe.

#![cfg(feature = "recipe")]

pub mod common;

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use loop_common_core::error::CoreError;
use loop_common_core::factory::{MethodFactory, SupportSpec};
use loop_common_core::interpolator::Interpolator;
use loop_interpolation_core::StandardFactory;
use loop_model_core::FaultInstructions;
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::model::build::{Job, Reference, Table};
use loop_model_core::model::restore_data::restore_data;
use loop_model_core::recipe::Feature;
use serde_json::Value;

/// A factory that panics. The instructions must not call it.
struct PanicFactory;

impl MethodFactory for PanicFactory {
    fn create(&self, method: &str, _: &SupportSpec) -> Result<Box<dyn Interpolator>, CoreError> {
        panic!("the instructions called the method factory for {method}");
    }
}

/// The 2 reference cases: the folder, the faulted fault, the fault that it displaces.
const CASES: [(&str, &str); 2] = [
    ("cutting_faults", "fault_1"),
    ("an_crossing_faults", "fault_a"),
];

fn case_dir(case: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data/faulted_faults")
        .join(case)
}

/// A temporary folder with a copy of the files of a case. It is removed at the end.
struct CaseFolder(PathBuf);

impl CaseFolder {
    /// Copy `recipe.v3.yaml` (with the old frame model) and `model_data.csv`. With `fields`,
    /// write `faults.fields.npz` as `recipe.v3.fields.npz`, the name that the loader looks for.
    fn new(case: &str, fields: bool) -> CaseFolder {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "faulted_fault_{case}_{}_{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("temporary folder");
        let source = case_dir(case);
        std::fs::copy(source.join("model_data.csv"), folder.join("model_data.csv")).expect("copy");
        let old = std::fs::read_to_string(source.join("recipe.v3.yaml")).expect("recipe");
        let text = common::v3::scalar_frames(&old);
        std::fs::write(folder.join("recipe.v3.yaml"), &text).expect("recipe");
        if fields {
            // The fields file must have the digest of the changed recipe.
            let digest = loop_model_core::recipe_digest(&old, false).expect("digest");
            let solved =
                loop_model_core::load_solved_fields(&source.join("faults.fields.npz"), &digest)
                    .expect("fields");
            loop_model_core::write_solved_fields(
                &folder.join("recipe.v3.fields.npz"),
                &loop_model_core::recipe_digest(&text, false).expect("digest"),
                &solved.fields,
                &Default::default(),
            )
            .expect("fields file");
        }
        CaseFolder(folder)
    }

    fn recipe(&self) -> PathBuf {
        self.0.join("recipe.v3.yaml")
    }
}

impl Drop for CaseFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Load the model of a case with the solved fields of its first faults. No solve is
/// possible, because the factory panics.
fn engine_with_fields(folder: &CaseFolder) -> Model {
    let opts = LoadOptions {
        solved_fields: true,
        threads: 1,
    };
    Model::from_recipe_file(&folder.recipe(), Arc::new(PanicFactory), opts).expect("engine")
}

/// Load the model of a case with no fields and do the first update.
fn updated_engine(folder: &CaseFolder) -> Model {
    let opts = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    let mut engine =
        Model::from_recipe_file(&folder.recipe(), Arc::new(StandardFactory), opts).expect("engine");
    engine.update().expect("update");
    engine
}

// ---- reference files ----

fn reference_json(case: &str, fault: &str) -> Value {
    let path = case_dir(case).join(format!("{fault}.json"));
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

/// Compare numbers within `tolerance * max(1, |x|)`. NaN equals NaN. The message gives
/// only the first difference, because the tables are large.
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

#[track_caller]
fn same_numbers(label: &str, actual: &[f64], expected: &[f64]) {
    same_within(label, 1e-12, actual, expected);
}

#[track_caller]
fn same_list(label: &str, actual: &[f64], expected: &Value) {
    let expected: Vec<f64> = list(expected).iter().map(number).collect();
    same_numbers(label, actual, &expected);
}

fn same_axis(label: &str, actual: Option<f64>, expected: &Value) {
    match actual {
        None => assert!(expected.is_null(), "{label}: expected {expected}"),
        Some(a) => same_numbers(label, &[a], &[number(expected)]),
    }
}

/// The names of the arrays of an npz file, without the ".npy" end.
fn npz_names(path: &Path) -> Vec<String> {
    let file = std::fs::File::open(path).expect("npz file");
    let archive = zip::ZipArchive::new(file).expect("zip");
    archive
        .file_names()
        .filter_map(|n| n.strip_suffix(".npy").map(str::to_string))
        .collect()
}

/// The values of the array `name` of an npz file, as numbers of the type `T`.
fn npz_array<T: npyz::Deserialize>(path: &Path, name: &str) -> Vec<T> {
    let file = std::fs::File::open(path).expect("npz file");
    let mut archive = zip::ZipArchive::new(file).expect("zip");
    let mut bytes = Vec::new();
    archive
        .by_name(&format!("{name}.npy"))
        .expect("array of the npz file")
        .read_to_end(&mut bytes)
        .expect("bytes of the array");
    npyz::NpyFile::new(bytes.as_slice())
        .expect("npy")
        .into_vec::<T>()
        .expect("values")
}

// ---- SC-001: the instructions ----

/// Compare the data tables and the orthogonality entries of the 3 jobs, the geometry and
/// the support with a reference file.
fn same_fault(instructions: &FaultInstructions, expected: &Value, own_index: usize) {
    let (g, e) = (&instructions.geometry, &expected["geometry"]);
    same_list("center", &g.center, &e["center"]);
    same_list("normal", &g.normal, &e["normal"]);
    same_list("slip", &g.slip, &e["slip"]);
    same_list("strike", &g.strike, &e["strike"]);
    same_axis("major_axis", g.major_axis, &e["major_axis"]);
    same_axis("minor_axis", g.minor_axis, &e["minor_axis"]);
    same_axis(
        "intermediate_axis",
        g.intermediate_axis,
        &e["intermediate_axis"],
    );

    let jobs = &instructions.jobs;
    let expected_jobs = list(&expected["jobs"]);
    assert_eq!(jobs.len(), expected_jobs.len());
    for (i, (job, e)) in jobs.iter().zip(expected_jobs).enumerate() {
        let name = format!("job {i}");
        assert_eq!(e["coordinate"].as_u64(), Some(i as u64), "{name}");
        same_support(job, &expected["support"], &name);
        let tables = [
            ("value", &job.data.value),
            ("gradient", &job.data.gradient),
            ("normal", &job.data.normal),
            ("tangent", &job.data.tangent),
            ("interface", &job.data.interface),
            ("inequality", &job.data.inequality),
            ("inequality_pairs", &job.data.inequality_pairs),
        ];
        let data = e["data"].as_object().expect("data");
        assert_eq!(data.len(), tables.len(), "{name}");
        for (table, t) in tables {
            let w = &data[table];
            // An empty table can have any number of columns.
            if !list(&w["values"]).is_empty() {
                assert_eq!(
                    t.cols as u64,
                    w["cols"].as_u64().expect("cols"),
                    "{name}: {table}"
                );
            }
            same_list(&format!("{name}: {table}"), &t.values, &w["values"]);
        }
        let wanted = list(&e["orthogonal"]);
        assert_eq!(job.orthogonal.len(), wanted.len(), "{name}: orthogonal");
        for (o, w) in job.orthogonal.iter().zip(wanted) {
            let fault = w["reference"]["fault"].as_u64().expect("fault") as usize;
            let coordinate = w["reference"]["coordinate"].as_u64().expect("coordinate") as usize;
            assert_eq!(fault, own_index, "{name}: the reference file fault");
            assert_eq!(
                o.reference,
                Reference::FaultMember { fault, coordinate },
                "{name}: reference"
            );
            let points: Vec<f64> = list(&w["points"])
                .iter()
                .flat_map(|p| list(p).iter().map(number))
                .collect();
            same_numbers(&format!("{name}: points"), &o.points, &points);
            same_numbers(
                &format!("{name}: weight and scale"),
                &[o.weight, o.scale],
                &[number(&w["weight"]), number(&w["scale"])],
            );
        }
    }
}

/// Compare the grid of a job with the support of a reference file.
fn same_support(job: &Job, support: &Value, name: &str) {
    assert!(job.mesh.is_none(), "{name}: not a grid job");
    same_list(
        &format!("{name}: origin"),
        &job.grid.origin,
        &support["origin"],
    );
    same_list(
        &format!("{name}: step"),
        &job.grid.step_vector,
        &support["step"],
    );
    let nsteps: Vec<usize> = list(&support["nsteps"])
        .iter()
        .map(|v| v.as_u64().expect("nsteps") as usize)
        .collect();
    assert_eq!(job.grid.nsteps.to_vec(), nsteps, "{name}: nsteps");
}

/// The names of the faults of the recipe in build order (the order of the fault chain).
fn chain_names(engine: &Model) -> Vec<String> {
    let recipe = engine.recipe();
    let features = recipe.model.features.as_deref().unwrap_or(&[]);
    recipe
        .build_order()
        .expect("build order")
        .into_iter()
        .filter(|name| {
            features
                .iter()
                .any(|f| matches!(f, Feature::Fault(_)) && f.name() == name)
        })
        .collect()
}

fn names_of(engine: &Model, order: &[usize]) -> Vec<String> {
    let names = chain_names(engine);
    order.iter().map(|&i| names[i].clone()).collect()
}

/// The names of a list of a reference file.
fn names_in(v: &Value) -> Vec<String> {
    list(v)
        .iter()
        .map(|n| n.as_str().expect("name").to_string())
        .collect()
}

/// Instructions of the faulted fault: geometry, support, raw rows and orthogonality entries
/// (SC-001, FR-018).
#[test]
fn sc001_instructions_equal_the_reference() {
    for (case, fault) in CASES {
        let expected = reference_json(case, fault);
        assert_eq!(expected["feature"].as_str(), Some(fault), "{case}");
        let folder = CaseFolder::new(case, true);
        let engine = engine_with_fields(&folder);
        let instructions = engine
            .fault_instructions(fault)
            .unwrap_or_else(|e| panic!("{case}: {fault}: {e}"));
        let order = names_in(&expected["order"]);
        let own_index = engine.snapshot().chain.faults.len();
        same_fault(&instructions, &expected, own_index);
        // The faults that the jobs read are the faults of the reference `order`.
        for (i, job) in instructions.jobs.iter().enumerate() {
            assert_eq!(job.order, [0], "{case}: job {i} order");
            assert_eq!(job.vector_order, [0], "{case}: job {i} vector_order");
            assert_eq!(names_of(&engine, &job.order), order, "{case}: job {i}");
        }
    }
}

/// The rows after the restore of the fault of a lower level are the Python rows (SC-001,
/// FR-019). The tolerance is `1e-9` times the largest side of the model box.
#[test]
fn sc001_restored_rows_equal_the_reference() {
    for (case, fault) in CASES {
        let expected = reference_json(case, fault);
        let folder = CaseFolder::new(case, true);
        let engine = engine_with_fields(&folder);
        let instructions = engine
            .fault_instructions(fault)
            .unwrap_or_else(|e| panic!("{case}: {fault}: {e}"));
        let model = &engine.recipe().model;
        let side = (0..3)
            .map(|a| model.bounding_box.maximum[a] - model.bounding_box.origin[a])
            .fold(0.0, f64::max);
        let restored = list(&expected["restored"]);
        assert_eq!(restored.len(), instructions.jobs.len(), "{case}");
        for (i, (job, wanted)) in instructions.jobs.iter().zip(restored).enumerate() {
            let data = restore_data(
                &engine.snapshot().chain,
                &job.frame,
                &job.order,
                &job.vector_order,
                &job.data,
                1,
            );
            let tables: [(&str, &Table); 4] = [
                ("value", &data.value),
                ("gradient", &data.gradient),
                ("normal", &data.normal),
                ("tangent", &data.tangent),
            ];
            for (table, t) in tables {
                let w = &wanted[table];
                let values: Vec<f64> = list(&w["values"]).iter().map(number).collect();
                // The tolerance is relative to the box: scale it to the form of `same_within`.
                assert_eq!(t.values.len(), values.len(), "{case}: job {i}: {table}");
                for (k, (a, e)) in t.values.iter().zip(&values).enumerate() {
                    let equal = a == e || (a.is_nan() && e.is_nan());
                    assert!(
                        equal || (a - e).abs() <= 1e-9 * side,
                        "{case}: job {i}: {table}[{k}]: {a} is not {e}"
                    );
                }
            }
        }
    }
}

// ---- SC-002, SC-011: the unit ids ----

/// The levels of all units of the history after the last update.
fn unit_levels(engine: &Model) -> Vec<f64> {
    engine
        .history()
        .groups
        .iter()
        .flat_map(|g| engine.boundary_values(&g.name).expect("boundary values"))
        .filter(|v| v.is_finite())
        .collect()
}

/// The names of the foliations and of the faults of the recipe.
fn feature_names(engine: &Model) -> (Vec<String>, Vec<String>) {
    let mut foliations = Vec::new();
    let mut faults = Vec::new();
    for f in engine.recipe().model.features.iter().flatten() {
        match f {
            Feature::Foliation(e) => foliations.push(e.name.clone()),
            Feature::Fault(e) => faults.push(e.name.clone()),
            _ => {}
        }
    }
    (foliations, faults)
}

/// The side of the model box and the margin: `1e-3` times the largest side.
fn margin_of(engine: &Model) -> f64 {
    let model = &engine.recipe().model;
    let side = (0..3)
        .map(|a| model.bounding_box.maximum[a] - model.bounding_box.origin[a])
        .fold(0.0, f64::max);
    1e-3 * side
}

/// The distance of each point to the surface of coordinate 0 of `fault`: abs(f) / norm(grad f).
/// A distance that is not a number means that the fault has no value there.
fn surface_distance(engine: &Model, fault: &str, points: &[f64]) -> Vec<f64> {
    let f = engine.evaluate_feature(fault, points).expect("fault value");
    let g = engine
        .evaluate_gradients(fault, points.as_chunks::<3>().0)
        .expect("fault gradient");
    f.iter()
        .zip(&g)
        .map(|(f, g)| f.abs() / (g[0] * g[0] + g[1] * g[1] + g[2] * g[2]).sqrt())
        .collect()
}

/// Mark the points that are within `margin` of a unit boundary, a cut or a fault surface.
fn near_boundary(engine: &Model, points: &[f64], margin: f64) -> Vec<bool> {
    let count = points.len() / 3;
    let levels = unit_levels(engine);
    assert!(!levels.is_empty());
    let (foliations, faults) = feature_names(engine);
    let step = 0.1 * margin;
    let mut near = vec![false; count];
    for (feature, is_fault) in foliations
        .iter()
        .map(|f| (f, false))
        .chain(faults.iter().map(|f| (f, true)))
    {
        let value = engine
            .evaluate_feature(feature, points)
            .unwrap_or_else(|e| panic!("values of {feature}: {e:?}"));
        let mut norm = vec![0.0; count];
        for axis in 0..3 {
            let shifted = |delta: f64| {
                let mut p = points.to_vec();
                for q in p.as_chunks_mut::<3>().0 {
                    q[axis] += delta;
                }
                engine.evaluate_feature(feature, &p)
            };
            for sign in [1.0, -1.0] {
                let far = shifted(sign * margin).expect("values");
                for i in 0..count {
                    // The NaN boundary of a cut or a region is near.
                    near[i] |= value[i].is_nan() != far[i].is_nan();
                }
            }
            let (up, down) = (
                shifted(step).expect("values"),
                shifted(-step).expect("values"),
            );
            for i in 0..count {
                let d = (up[i] - down[i]) / (2.0 * step);
                norm[i] += d * d;
            }
        }
        for i in 0..count {
            let n = norm[i].sqrt();
            // A distance that is not a number is not near a level or a fault surface.
            near[i] |= if is_fault {
                value[i].abs() / n <= margin
            } else {
                levels.iter().any(|l| (value[i] - l).abs() / n <= margin)
            };
        }
    }
    near
}

/// The ids of the model at the reference points are the Python ids (SC-002, SC-011).
/// A point within `1e-3` times the largest side of a unit boundary, a cut or a fault
/// surface is not compared.
#[test]
fn sc002_unit_ids_equal_the_reference() {
    for (case, _) in CASES {
        let folder = CaseFolder::new(case, false);
        let engine = updated_engine(&folder);
        let npz = case_dir(case).join("reference.npz");
        let points: Vec<f64> = npz_array(&npz, "model_points");
        let expected: Vec<f64> = npz_array(&npz, "ids");
        assert_eq!(expected.len() * 3, points.len(), "{case}");
        let ids = engine
            .evaluate_ids(&points)
            .unwrap_or_else(|e| panic!("{case}: ids: {e:?}"));
        assert_eq!(ids.len(), expected.len(), "{case}");
        let near = near_boundary(&engine, &points, margin_of(&engine));
        let (mut compared, mut different) = (0, Vec::new());
        for i in 0..ids.len() {
            if !near[i] {
                compared += 1;
                if ids[i] as f64 != expected[i] {
                    different.push((i, ids[i], expected[i]));
                }
            }
        }
        println!(
            "{case}: {} of {compared} ids are different",
            different.len()
        );
        assert!(compared > 0, "{case}: no point is compared");
        assert!(
            different.is_empty(),
            "{case}: {} of {compared} ids are different, first (index, found, expected): {:?}",
            different.len(),
            different[0]
        );
    }
}

// ---- SC-003: the displacements ----

/// The displacement of the fault `name` in the recipe, in model units.
fn recipe_displacement(engine: &Model, name: &str) -> f64 {
    engine
        .recipe()
        .model
        .features
        .iter()
        .flatten()
        .find_map(|f| match f {
            Feature::Fault(e) if e.name == name => Some(e.displacement),
            _ => None,
        })
        .unwrap_or_else(|| panic!("fault {name} in the recipe"))
}

/// The displacement of each fault is the Python displacement (SC-003): the tolerance is
/// `1e-3` times the displacement of the fault. A point near the fault surface is not
/// compared.
#[test]
fn sc003_displacements_equal_the_reference() {
    for (case, _) in CASES {
        let folder = CaseFolder::new(case, false);
        let engine = updated_engine(&folder);
        let npz = case_dir(case).join("reference.npz");
        let points: Vec<f64> = npz_array(&npz, "model_points");
        let margin = margin_of(&engine);
        let faults: Vec<String> = npz_names(&npz)
            .iter()
            .filter_map(|n| n.strip_prefix("displacement::").map(str::to_string))
            .collect();
        assert_eq!(faults.len(), 2, "{case}: {faults:?}");
        for fault in faults {
            let expected: Vec<f64> = npz_array(&npz, &format!("displacement::{fault}"));
            assert_eq!(expected.len() * 3, points.len(), "{case}: {fault}");
            let found = engine
                .evaluate_fault_displacement(&fault, &points)
                .unwrap_or_else(|e| panic!("{case}: displacement of {fault}: {e:?}"));
            assert_eq!(found.len(), expected.len(), "{case}: {fault}");
            let distance = surface_distance(&engine, &fault, &points);
            let tolerance = 1e-3 * recipe_displacement(&engine, &fault).abs();
            let (mut compared, mut nonzero, mut wrong) = (0, 0, Vec::new());
            for i in 0..expected.len() {
                if distance[i].is_nan() || distance[i] <= margin {
                    continue;
                }
                compared += 1;
                nonzero += usize::from(expected[i] != 0.0);
                let error = (found[i] - expected[i]).abs();
                if error.is_nan() || error > tolerance {
                    wrong.push((i, found[i], expected[i]));
                }
            }
            assert!(compared > 0, "{case}: {fault}: no point is compared");
            assert!(
                nonzero > 0,
                "{case}: {fault}: all compared references are 0"
            );
            assert!(
                wrong.is_empty(),
                "{case}: {fault}: {} of {compared} displacements differ (tolerance {tolerance}), first (index, found, expected): {:?}",
                wrong.len(),
                wrong[0]
            );
        }
    }
}
