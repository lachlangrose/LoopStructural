//! Tests of the splay fault of spec 024 against Python (SC-001 to SC-004, SC-008, SC-009).
//!
//! The case is `an_fault_splay`: `fault_b` splays from `fault_a`. The reference of the
//! case is in `tests/model_golden/cases/an_fault_splay/reference.npz`. The reference of the
//! splay entry is in `tests/data/instructions/an_fault_splay__fault_b.json`. No test needs
//! Python.

#![cfg(feature = "recipe")]

pub mod common;

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use loop_common_core::error::CoreError;
use loop_common_core::factory::{MethodFactory, SupportSpec};
use loop_common_core::interpolator::Interpolator;
use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::model::build::{Equality, Job};
use loop_model_core::model::constraints::splay_junction;
use serde_json::Value;

const CASE: &str = "an_fault_splay";

/// The grid of `GRID_CELLS` in `tests/model_golden/measures.py`.
const CELLS: [usize; 3] = [100, 100, 50];

/// The grid of `DISPLACEMENT_CELLS` in `tests/model_golden/measures.py`.
const DISP_CELLS: [usize; 3] = [20, 20, 10];

/// A factory that panics. The instructions must not call it.
struct PanicFactory;

impl MethodFactory for PanicFactory {
    fn create(&self, method: &str, _: &SupportSpec) -> Result<Box<dyn Interpolator>, CoreError> {
        panic!("the instructions called the method factory for {method}");
    }
}

fn options() -> LoadOptions {
    LoadOptions {
        solved_fields: false,
        threads: 1,
    }
}

/// Return the version 3 recipe of the golden case `case`. The tests run in parallel and
/// convert one at a time.
fn v3_recipe_of(case: &str) -> PathBuf {
    static CONVERT: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = CONVERT.lock().unwrap_or_else(|e| e.into_inner());
    common::v3::v3_recipe(&case_dir(case).join("recipe.yaml"))
}

fn case_dir(case: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/model_golden/cases")
        .join(case)
}

/// A new engine of the golden recipe, with no solved fields and no update.
fn fresh(case: &str) -> Model {
    Model::from_recipe_file(&v3_recipe_of(case), Arc::new(StandardFactory), options())
        .expect("engine of the golden recipe")
}

/// Make an engine from a golden recipe, with no solved fields, and do the first update.
fn golden(case: &str) -> Model {
    let mut engine = fresh(case);
    engine.update().expect("update");
    engine
}

/// A temporary folder with the version 3 recipe of a case, its data and the fields file of
/// its faults. It is removed at the end.
struct CaseFolder(PathBuf);

impl CaseFolder {
    /// Copy the version 3 recipe of `case` and its data files. The fields file of the faults
    /// is for the version 2 text, so the copy gets the digest of the version 3 text.
    fn new(case: &str) -> CaseFolder {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("golden_splay_{case}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("temporary folder");
        let v3 = v3_recipe_of(case);
        let source = v3.parent().expect("folder of the version 3 recipe");
        for file in std::fs::read_dir(source).expect("version 3 folder") {
            let file = file.expect("entry").path();
            if file.is_file() {
                std::fs::copy(&file, folder.join(file.file_name().expect("name"))).expect("copy");
            }
        }
        let v2_text =
            std::fs::read_to_string(case_dir(case).join("recipe.yaml")).expect("version 2 recipe");
        let v3_text = std::fs::read_to_string(&v3).expect("version 3 recipe");
        let v2_digest = loop_model_core::recipe_digest(&v2_text, false).expect("v2 digest");
        let v3_digest = loop_model_core::recipe_digest(&v3_text, false).expect("v3 digest");
        let fields = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/data/instructions")
            .join(format!("{case}__faults.fields.npz"));
        let fields = loop_model_core::load_solved_fields(&fields, &v2_digest).expect("fields");
        loop_model_core::write_solved_fields(
            &folder.join("recipe.fields.npz"),
            &v3_digest,
            &fields.fields,
            &Default::default(),
        )
        .expect("fields file");
        CaseFolder(folder)
    }
}

impl Drop for CaseFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Load the engine of a case with the solved fields of its faults. No solve is possible,
/// because the factory panics.
fn engine_with_fields(folder: &CaseFolder) -> Model {
    let opts = LoadOptions {
        solved_fields: true,
        threads: 1,
    };
    Model::from_recipe_file(&folder.0.join("recipe.yaml"), Arc::new(PanicFactory), opts)
        .expect("engine")
}

/// The reference file of the splay entry of `fault`.
fn reference_json(case: &str, fault: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data/instructions")
        .join(format!("{case}__{fault}.json"));
    let text = std::fs::read_to_string(path).expect("reference file");
    serde_json::from_str(&text).expect("reference JSON")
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

fn number(v: &Value) -> f64 {
    if v.is_null() {
        f64::NAN
    } else {
        v.as_f64().expect("number")
    }
}

/// The bytes of the array `name` of an npz file.
fn npz_bytes(path: &Path, name: &str) -> Vec<u8> {
    let file = std::fs::File::open(path).expect("npz file");
    let mut archive = zip::ZipArchive::new(file).expect("zip");
    let mut bytes = Vec::new();
    archive
        .by_name(&format!("{name}.npy"))
        .expect("array of the npz file")
        .read_to_end(&mut bytes)
        .expect("bytes of the array");
    bytes
}

/// The cell centres of the model box, x slowest.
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
    (points, 1e-3 * side.into_iter().fold(0.0, f64::max))
}

/// The displacement of the fault `name` in the recipe of the engine, in model units.
fn recipe_displacement(engine: &Model, name: &str) -> f64 {
    let features = engine.recipe().model.features.as_deref().unwrap_or(&[]);
    features
        .iter()
        .find_map(|f| match f {
            loop_model_core::recipe::Feature::Fault(e) if e.name == name => Some(e.displacement),
            _ => None,
        })
        .unwrap_or_else(|| panic!("fault {name} in the recipe"))
}

/// The array `name` of the reference of `case` as a flat list of `T`. The array must have
/// the shape `shape` in C order.
fn reference<T: npyz::Deserialize>(case: &str, name: &str, shape: &[u64]) -> Vec<T> {
    let bytes = npz_bytes(&case_dir(case).join("reference.npz"), name);
    let npy = npyz::NpyFile::new(bytes.as_slice()).expect("npy");
    assert_eq!(npy.shape(), shape, "{case}: shape of {name}");
    assert_eq!(npy.order(), npyz::Order::C, "{case}: order of {name}");
    npy.into_vec::<T>().expect("values")
}

/// The distance of each point to the nearest point of the reference surface `surface`.
fn nearest_surface_point(case: &str, surface: &str, points: &[f64]) -> Vec<f64> {
    let vertices: Vec<f64> = {
        let bytes = npz_bytes(&case_dir(case).join("reference.npz"), surface);
        let npy = npyz::NpyFile::new(bytes.as_slice()).expect("npy");
        assert_eq!(npy.shape()[1], 3, "{surface}: 3 values for each point");
        npy.into_vec::<f64>().expect("f64 values")
    };
    assert!(!vertices.is_empty(), "{surface}: no point");
    points
        .as_chunks::<3>()
        .0
        .iter()
        .map(|p| {
            vertices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|v| (0..3).map(|a| (p[a] - v[a]).powi(2)).sum::<f64>())
                .fold(f64::INFINITY, f64::min)
                .sqrt()
        })
        .collect()
}

/// The world positions of the nodes of the grid of `job`, in the order of the node index
/// (x fastest).
fn grid_nodes(job: &Job) -> Vec<[f64; 3]> {
    let g = &job.grid;
    let mut nodes = Vec::with_capacity(g.n_nodes());
    for k in 0..g.nsteps[2] {
        for j in 0..g.nsteps[1] {
            for i in 0..g.nsteps[0] {
                let q: [f64; 3] =
                    std::array::from_fn(|a| g.origin[a] + [i, j, k][a] as f64 * g.step_vector[a]);
                nodes.push(job.frame.as_ref().map_or(q, |t| t.to_world(q)));
            }
        }
    }
    nodes
}

/// The indices of the nodes in the splay region: the nodes on the region side of the
/// extension coordinate of the host.
fn region_nodes(
    engine: &Model,
    job: &Job,
    entry: &Equality,
    junction: f64,
    low_side: bool,
) -> (Vec<usize>, Vec<f64>) {
    let nodes = grid_nodes(job);
    let flat: Vec<f64> = nodes.iter().flatten().copied().collect();
    let ext = engine
        .evaluate_fault_frame(&entry.host_name, 2, &flat)
        .expect("extension of the host");
    let kept = (0..nodes.len())
        .filter(|&i| {
            if low_side {
                ext[i] < junction
            } else {
                ext[i] > junction
            }
        })
        .collect();
    (kept, flat)
}

/// The splay entry of the first job of `fault_b` and the junction of the entry.
fn splay_entry(engine: &Model) -> (Job, Equality, f64, bool) {
    let instructions = engine
        .fault_instructions("fault_b")
        .unwrap_or_else(|e| panic!("instructions of fault_b: {e}"));
    let job = instructions.jobs[0].clone();
    let entry = job.equality.first().expect("a splay entry").clone();
    let (junction, low_side) =
        splay_junction(engine.snapshot(), &entry).expect("a junction of the splay");
    (job, entry, junction, low_side)
}

/// SC-001: the splay entry, the junction, the region and the values are the Python values.
#[test]
fn splay_entry_is_the_reference() {
    let folder = CaseFolder::new(CASE);
    let engine = engine_with_fields(&folder);
    let expected = reference_json(CASE, "fault_b");
    let expected = &expected["splay"].as_array().expect("splay list")[0];

    let (job, entry, junction, low_side) = splay_entry(&engine);
    assert_eq!(job.equality.len(), 1, "one splay entry");
    assert_eq!(Some(entry.host_name.as_str()), expected["host"].as_str());
    same_within("scale", 1e-9, &[entry.scale], &[number(&expected["scale"])]);
    same_within(
        "weight",
        1e-9,
        &[entry.weight],
        &[number(&expected["weight"])],
    );
    let points: Vec<f64> = entry.surface_points.iter().flatten().copied().collect();
    let want: Vec<f64> = expected["surface_points"]
        .as_array()
        .expect("points")
        .iter()
        .flat_map(|p| p.as_array().expect("point").iter().map(number))
        .collect();
    same_within("surface_points", 1e-9, &points, &want);
    same_within(
        "junction",
        1e-9,
        &[junction],
        &[number(&expected["junction"])],
    );
    assert_eq!(
        low_side,
        expected["low_side"].as_bool().expect("low_side"),
        "low_side"
    );

    let (kept, flat) = region_nodes(&engine, &job, &entry, junction, low_side);
    let want: Vec<usize> = expected["region_nodes"]
        .as_array()
        .expect("region nodes")
        .iter()
        .map(|v| v.as_u64().expect("index") as usize)
        .collect();
    assert_eq!(kept.len(), want.len(), "number of region nodes");
    assert_eq!(kept, want, "region nodes");

    let at: Vec<f64> = kept
        .iter()
        .flat_map(|&i| flat[3 * i..3 * i + 3].to_vec())
        .collect();
    let values: Vec<f64> = engine
        .evaluate_fault_frame(&entry.host_name, 0, &at)
        .expect("host values")
        .into_iter()
        .map(|v| v * entry.scale)
        .collect();
    let want: Vec<f64> = expected["values"]
        .as_array()
        .expect("values")
        .iter()
        .map(number)
        .collect();
    let finite = want.iter().filter(|v| v.is_finite());
    let range = finite.clone().fold(f64::NEG_INFINITY, |a, &b| a.max(b))
        - finite.fold(f64::INFINITY, |a, &b| a.min(b));
    // The tolerance is relative to the range of the values: scale the check.
    let tolerance = 1e-9 * range.max(1.0);
    assert_eq!(values.len(), want.len(), "values: length");
    for (i, (&a, &e)) in values.iter().zip(&want).enumerate() {
        assert!(
            (a.is_nan() && e.is_nan()) || (a - e).abs() <= tolerance,
            "values[{i}]: {a} is not {e} (tolerance {tolerance})"
        );
    }
}

/// SC-001: an update builds the host `fault_a` before the splay fault `fault_b`.
#[test]
fn update_builds_the_host_first() {
    let mut engine = fresh(CASE);
    let report = engine.update().expect("update");
    let position = |name: &str| {
        report
            .built
            .iter()
            .position(|n| n == name)
            .unwrap_or_else(|| panic!("{name} is not built: {:?}", report.built))
    };
    assert!(
        position("fault_a") < position("fault_b"),
        "{:?}",
        report.built
    );
}

/// SC-002: the trace of `fault_b` at z = 250 is the analytic line (`_check_splay` of
/// `tests/model_golden/analytic.py`).
#[test]
fn splay_trace_is_the_analytic_line() {
    let engine = golden(CASE);
    for y in [700.0_f64, 800.0] {
        let g = |x: f64| {
            engine
                .evaluate_fault_frame("fault_b", 0, &[x, y, 250.0])
                .expect("values")[0]
        };
        let xs: Vec<f64> = (0..=200).map(|i| 500.0 + 2.5 * i as f64).collect();
        let f: Vec<f64> = xs.iter().map(|&x| g(x)).collect();
        let mut found = f64::NAN;
        for i in 0..xs.len() - 1 {
            if f[i] * f[i + 1] <= 0.0 {
                let (mut lo, mut hi, mut flo) = (xs[i], xs[i + 1], f[i]);
                while hi - lo > 1e-6 {
                    let mid = 0.5 * (lo + hi);
                    let fm = g(mid);
                    if fm * flo <= 0.0 {
                        hi = mid;
                    } else {
                        lo = mid;
                        flo = fm;
                    }
                }
                found = 0.5 * (lo + hi);
                break;
            }
        }
        let truth = 500.0 + (y - 380.0) * 0.5 / (3.0_f64.sqrt() / 2.0);
        assert!(
            (found - truth).abs() <= 1.0,
            "y = {y}: trace at x = {found}, analytic {truth}"
        );
    }
}

/// SC-003 and SC-004: the unit ids and the displacements are the reference.
#[test]
fn splay_ids_and_displacements_are_the_reference() {
    let engine = golden(CASE);
    let (points, margin) = cell_centres(&engine, CELLS);

    // The unit ids. A point near a boundary of a unit or a fault surface is left out.
    let ids = engine.evaluate_ids(&points).expect("ids");
    let mut expected: Vec<i32> = reference(CASE, "ids", &CELLS.map(|n| n as u64));
    assert_eq!(ids.len(), expected.len());
    let basement = engine.history().basement.as_ref().expect("a basement").id;
    let basement = i32::try_from(basement).expect("an i32 id");
    for id in expected.iter_mut().filter(|id| **id == -1) {
        *id = basement;
    }
    let levels: Vec<f64> = engine
        .history()
        .groups
        .iter()
        .flat_map(|g| engine.boundary_values(&g.name).expect("boundary values"))
        .filter(|v| v.is_finite())
        .collect();
    let step = 0.1 * margin;
    let value = engine.evaluate_feature("strati", &points).expect("values");
    let mut norm = vec![0.0; value.len()];
    for axis in 0..3 {
        let shifted = |sign: f64| {
            let mut p = points.clone();
            for q in p.as_chunks_mut::<3>().0 {
                q[axis] += sign * step;
            }
            engine
                .evaluate_feature("strati", &p)
                .expect("shifted values")
        };
        let (up, down) = (shifted(1.0), shifted(-1.0));
        for i in 0..value.len() {
            let d = (up[i] - down[i]) / (2.0 * step);
            norm[i] += d * d;
        }
    }
    let near_a = nearest_surface_point(CASE, "surface::fault_a__0@0.0", &points);
    let near_b = nearest_surface_point(CASE, "surface::fault_b__0@0.0", &points);
    let (mut compared, mut different, mut first) = (0, 0, None);
    for i in 0..ids.len() {
        let distance = |l: f64| (value[i] - l).abs() / norm[i].sqrt();
        let near = levels.iter().any(|&l| distance(l) <= margin)
            || near_a[i] <= margin
            || near_b[i] <= margin;
        if !near {
            compared += 1;
            if ids[i] != i64::from(expected[i]) {
                different += 1;
                first.get_or_insert((i, ids[i], expected[i]));
            }
        }
    }
    assert!(compared > 0, "no id is compared");
    assert_eq!(
        different, 0,
        "{different} of {compared} ids differ, first (index, id, reference): {first:?}"
    );

    // The displacements.
    let (disp_points, margin) = cell_centres(&engine, DISP_CELLS);
    let near_a = nearest_surface_point(CASE, "surface::fault_a__0@0.0", &disp_points);
    let near_b = nearest_surface_point(CASE, "surface::fault_b__0@0.0", &disp_points);
    let mut disp_compared = 0;
    for fault in ["fault_a", "fault_b"] {
        let expected: Vec<f64> = reference(
            CASE,
            &format!("displacement::{fault}"),
            &[DISP_CELLS.iter().product::<usize>() as u64],
        );
        let found = engine
            .evaluate_fault_displacement(fault, &disp_points)
            .unwrap_or_else(|e| panic!("displacement of {fault}: {e:?}"));
        assert_eq!(found.len(), expected.len(), "{fault}");
        let tolerance = 1e-3 * recipe_displacement(&engine, fault).abs();
        let mut wrong: Vec<(usize, f64, f64)> = Vec::new();
        for i in 0..expected.len() {
            if near_a[i] <= margin || near_b[i] <= margin {
                continue;
            }
            disp_compared += 1;
            let error = (found[i] - expected[i]).abs();
            if error.is_nan() || error > tolerance {
                wrong.push((i, found[i], expected[i]));
            }
        }
        assert!(
            wrong.is_empty(),
            "{fault}: {} displacements differ (tolerance {tolerance}), first (index, \
             value, reference): {:?}",
            wrong.len(),
            wrong[0]
        );
    }
    assert!(disp_compared > 0, "no displacement is compared");
}

/// SC-009: in the splay region the value of the splay fault is the value of the host times
/// the scale, within 1.0.
#[test]
fn splay_values_follow_the_host_in_the_region() {
    let engine = golden(CASE);
    let (job, entry, junction, low_side) = splay_entry(&engine);
    let (kept, flat) = region_nodes(&engine, &job, &entry, junction, low_side);
    assert!(!kept.is_empty(), "the region has no node");
    let at: Vec<f64> = kept
        .iter()
        .flat_map(|&i| flat[3 * i..3 * i + 3].to_vec())
        .collect();
    let splay = engine
        .evaluate_fault_frame("fault_b", 0, &at)
        .expect("splay values");
    let host = engine
        .evaluate_fault_frame(&entry.host_name, 0, &at)
        .expect("host values");
    let (mut compared, mut worst) = (0, (0.0_f64, 0));
    for i in 0..kept.len() {
        if splay[i].is_nan() || host[i].is_nan() {
            continue;
        }
        compared += 1;
        let d = (splay[i] - entry.scale * host[i]).abs();
        if d > worst.0 {
            worst = (d, kept[i]);
        }
    }
    assert!(compared > 0, "no node is compared");
    assert!(
        worst.0 <= 1.0,
        "the largest |S0 - {} * M0| is {} at node {}",
        entry.scale,
        worst.0,
        worst.1
    );
}
