//! Tests of the golden cases with an abutting fault (spec 023, SC-002, SC-003, SC-004).
//!
//! The cases are `ex_fault_2_fault_network` and `an_abutting_fault`. The reference of each
//! case is in `tests/model_golden/cases/<case>/reference.npz`.

#![cfg(feature = "recipe")]

pub mod common;

use std::io::Read;
use std::path::Path;
use std::sync::Arc;

use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{LoadOptions, Model};

/// The grid of `GRID_CELLS` in `tests/model_golden/measures.py`.
const CELLS: [usize; 3] = [100, 100, 50];

/// The grid of `DISPLACEMENT_CELLS` in `tests/model_golden/measures.py`.
const DISP_CELLS: [usize; 3] = [20, 20, 10];

fn options() -> LoadOptions {
    LoadOptions {
        solved_fields: false,
        threads: 1,
    }
}

/// Return the version 3 recipe of the golden case `case`. The tests run in parallel and
/// convert one at a time.
fn v3_recipe_of(case: &str) -> std::path::PathBuf {
    static CONVERT: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = CONVERT.lock().unwrap_or_else(|e| e.into_inner());
    common::v3::v3_recipe(&case_dir(case).join("recipe.yaml"))
}

fn case_dir(case: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/model_golden/cases")
        .join(case)
}

/// Make an engine from a golden recipe, with no solved fields, and do the first update.
///
/// The case recipe has version 2 text. The test uses the version 3 recipe of the converter.
fn golden(case: &str) -> Model {
    let mut engine =
        Model::from_recipe_file(&v3_recipe_of(case), Arc::new(StandardFactory), options())
            .expect("engine of the golden recipe");
    engine.update().expect("update");
    engine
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

/// The names of the arrays of an npz file.
fn npz_names(path: &Path) -> Vec<String> {
    let file = std::fs::File::open(path).expect("npz file");
    let archive = zip::ZipArchive::new(file).expect("zip");
    archive
        .file_names()
        .filter_map(|n| n.strip_suffix(".npy").map(str::to_string))
        .collect()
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

/// The mask `nan::<name>` of the reference of `case`.
fn nan_mask(case: &str, name: &str) -> Vec<bool> {
    reference(case, &format!("nan::{name}"), &CELLS.map(|n| n as u64))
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

/// For each point: true if the point is within `margin` of a face of the support box of one
/// of the jobs of `fault`.
fn near_support_box(engine: &Model, fault: &str, points: &[f64], margin: f64) -> Vec<bool> {
    let instructions = engine
        .fault_instructions(fault)
        .unwrap_or_else(|e| panic!("instructions of {fault}: {e}"));
    let mut near = vec![false; points.len() / 3];
    for job in &instructions.jobs {
        let low = job.grid.origin;
        let high: [f64; 3] = std::array::from_fn(|a| {
            low[a] + (job.grid.nsteps[a] - 1) as f64 * job.grid.step_vector[a]
        });
        for (flag, p) in near.iter_mut().zip(points.as_chunks::<3>().0) {
            let q = job.frame.as_ref().map_or(*p, |t| t.to_local(*p));
            let inside = (0..3).all(|a| q[a] >= low[a] - margin && q[a] <= high[a] + margin);
            let on_face =
                (0..3).any(|a| (q[a] - low[a]).abs() <= margin || (q[a] - high[a]).abs() <= margin);
            *flag |= inside && on_face;
        }
    }
    near
}

/// The result of `check_masks`.
struct MaskCount {
    /// The number of points that the test compared.
    compared: usize,
    /// The number of points that the test left out and with `nan::<cutter>__0` true.
    left_out_in_cutter: usize,
}

/// Check that each frame coordinate of each fault in `faults` is NaN exactly where the
/// reference mask is true.
///
/// The test leaves out a point that is within `margin` of the nearest point of the reference
/// surface of `cutter` (coordinate 0), a point within `margin` of a face of the support box of
/// the fault, and a point where `nan::<cutter>__0` is true.
fn check_masks(case: &str, engine: &Model, faults: &[&str], cutter: &str) -> MaskCount {
    let (points, margin) = cell_centres(engine, CELLS);
    let n = points.len() / 3;
    let near_cutter = nearest_surface_point(case, &format!("surface::{cutter}__0@0.0"), &points);
    let cutter_nan = nan_mask(case, &format!("{cutter}__0"));
    let (mut compared, mut left_out_in_cutter) = (0, 0);
    let mut failures: Vec<String> = Vec::new();
    for fault in faults {
        let near_box = near_support_box(engine, fault, &points, margin);
        let left_out: Vec<bool> = (0..n)
            .map(|i| near_cutter[i] <= margin || near_box[i] || cutter_nan[i])
            .collect();
        left_out_in_cutter += (0..n).filter(|&i| left_out[i] && cutter_nan[i]).count();
        for c in 0..3 {
            let expected = nan_mask(case, &format!("{fault}__{c}"));
            let found = engine
                .evaluate_fault_frame(fault, c, &points)
                .unwrap_or_else(|e| panic!("{case}: frame {c} of {fault}: {e:?}"));
            assert_eq!(found.len(), n, "{case}: {fault}__{c}");
            let (mut count, mut wrong) = (0, Vec::new());
            for i in (0..n).filter(|&i| !left_out[i]) {
                count += 1;
                if found[i].is_nan() != expected[i] {
                    wrong.push((i, found[i], expected[i]));
                }
            }
            compared += count;
            if !wrong.is_empty() {
                failures.push(format!(
                    "{case}: {fault}__{c}: {} of {count} masks differ, first (index, value, \
                     reference): {:?}",
                    wrong.len(),
                    wrong[0]
                ));
            }
        }
    }
    println!("{case}: compared {compared} masks, left out in the cutter: {left_out_in_cutter}");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(compared > 0, "{case}: no point is compared");
    MaskCount {
        compared,
        left_out_in_cutter,
    }
}

/// SC-002: the masks of the frame coordinates of `ex_fault_2_fault_network` are the reference.
#[test]
fn gold_fault_network_masks_are_the_reference() {
    let case = "ex_fault_2_fault_network";
    let engine = golden(case);
    let count = check_masks(case, &engine, &["fault_1", "fault_2"], "fault_2");
    assert!(count.compared > 0);
}

/// SC-003: the surface of `fault_1` of `ex_fault_2_fault_network` is the reference surface.
#[test]
fn gold_fault_network_surface_of_fault_1() {
    let case = "ex_fault_2_fault_network";
    let engine = golden(case);
    let (_, margin) = cell_centres(&engine, CELLS);
    let bytes = npz_bytes(
        &case_dir(case).join("reference.npz"),
        "surface::fault_1__0@0.0",
    );
    let npy = npyz::NpyFile::new(bytes.as_slice()).expect("npy");
    assert_eq!(npy.shape()[1], 3);
    let vertices = npy.into_vec::<f64>().expect("f64 values");
    let cut = nan_mask(case, "fault_2__0");
    let origin = engine.recipe().model.bounding_box.origin;
    let max = engine.recipe().model.bounding_box.maximum;
    // The index of the cell of a point, in the grid of the masks (x slowest).
    let cell = |p: &[f64]| -> usize {
        let index: [usize; 3] = std::array::from_fn(|a| {
            let t = (p[a] - origin[a]) / (max[a] - origin[a]);
            ((t * CELLS[a] as f64).floor().max(0.0) as usize).min(CELLS[a] - 1)
        });
        (index[0] * CELLS[1] + index[1]) * CELLS[2] + index[2]
    };
    let points: Vec<f64> = vertices
        .as_chunks::<3>()
        .0
        .iter()
        .filter(|p| !cut[cell(&p[..])])
        .flatten()
        .copied()
        .collect();
    assert!(!points.is_empty(), "no point is compared");
    let distance = surface_distance(&engine, "fault_1", &points);
    let wrong: Vec<(usize, f64)> = distance
        .iter()
        .copied()
        .enumerate()
        .filter(|(_, d)| d.is_nan() || *d > margin)
        .collect();
    println!(
        "compared {} surface points of fault_1, margin {margin}",
        distance.len()
    );
    assert!(
        wrong.is_empty(),
        "{} of {} points are not on the surface (margin {margin}), first (index, distance): {:?}",
        wrong.len(),
        distance.len(),
        wrong[0]
    );
}

/// SC-004: the masks, the unit ids and the displacements of `an_abutting_fault` are the
/// reference.
#[test]
fn gold_abutting_fault_is_the_reference() {
    let case = "an_abutting_fault";
    let engine = golden(case);

    // The masks.
    let count = check_masks(case, &engine, &["fault_a", "fault_b"], "fault_b");
    assert_ne!(
        count.left_out_in_cutter, 0,
        "no left-out point has nan::fault_b__0 true"
    );

    // The unit ids. The ids of this case are trivial: the case has no unit other than the
    // basement. The test `s4_unit_ids_differ_across_a_for_side_1_and_agree_for_side_minus_1`
    // covers the ids. The values of `strati` are compared below.
    let (points, margin) = cell_centres(&engine, CELLS);
    let ids = engine.evaluate_ids(&points).expect("ids");
    let mut expected: Vec<i32> = reference(case, "ids", &CELLS.map(|n| n as u64));
    assert_eq!(ids.len(), expected.len());
    // Spec 020 changed the reference ids of the columns (see `update_fault.rs`,
    // `gold_uncut_advanced_1_gives_the_reference_unit_ids`): the reference id -1 is the
    // id of the basement, which is the id where no group has a value. The case has no unit
    // other than the basement, so all reference ids are -1.
    let basement = engine.history().basement.as_ref().expect("a basement").id;
    let basement = i32::try_from(basement).expect("an i32 id");
    let mut changed = 0;
    for id in expected.iter_mut().filter(|id| **id == -1) {
        *id = basement;
        changed += 1;
    }
    assert!(changed > 0, "the change has no point");
    // A boundary of a unit is a level of a group. The reference has the levels of the
    // columns. The test leaves out a point near a boundary of a unit or a fault surface.
    let history = engine.history();
    let levels: Vec<f64> = history
        .groups
        .iter()
        .flat_map(|g| engine.boundary_values(&g.name).expect("boundary values"))
        .filter(|v| v.is_finite())
        .collect();
    // Central differences with a step of 0.1 * margin give the norm of the gradient. A point
    // within the step of a fault surface has a distance below the margin, so the test leaves
    // it out and the jump of a fault does not matter.
    let step = 0.1 * margin;
    let distances = |feature: &str| -> Vec<(f64, f64)> {
        let value = engine.evaluate_feature(feature, &points).expect("values");
        let mut norm = vec![0.0; value.len()];
        for axis in 0..3 {
            let shifted = |sign: f64| {
                let mut p = points.clone();
                for q in p.as_chunks_mut::<3>().0 {
                    q[axis] += sign * step;
                }
                engine
                    .evaluate_feature(feature, &p)
                    .expect("shifted values")
            };
            let (up, down) = (shifted(1.0), shifted(-1.0));
            for i in 0..value.len() {
                let d = (up[i] - down[i]) / (2.0 * step);
                norm[i] += d * d;
            }
        }
        value
            .into_iter()
            .zip(norm)
            .map(|(v, n)| (v, n.sqrt()))
            .collect()
    };
    let strati = distances("strati");
    let fault_distance: Vec<Vec<(f64, f64)>> = ["fault_a", "fault_b"]
        .iter()
        .map(|f| distances(f))
        .collect();
    let (mut compared, mut different, mut first) = (0, 0, None);
    for i in 0..ids.len() {
        let (value, norm) = strati[i];
        // A distance that is not a number is not near a boundary.
        let near = levels.iter().any(|l| (value - l).abs() / norm <= margin)
            || fault_distance
                .iter()
                .any(|d| d[i].0.abs() / d[i].1 <= margin);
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

    // The displacements. The test leaves out the points that the mask test leaves out: a point
    // in a cell with `nan::fault_b__0` true, a point within `margin` of the surface of
    // `fault_b` and a point within `margin` of a face of a support box of the fault. A
    // left-out point with `nan::fault_b__0` true shows the difference of FR-004: there the
    // engine uses the plane with the sign of the field and Python uses the opposite sign.
    let (disp_points, margin) = cell_centres(&engine, DISP_CELLS);
    let cutter_nan = nan_mask(case, "fault_b__0");
    let near_cutter = nearest_surface_point(case, "surface::fault_b__0@0.0", &disp_points);
    let origin = engine.recipe().model.bounding_box.origin;
    let max = engine.recipe().model.bounding_box.maximum;
    // The index of the cell of a point, in the grid of the masks (x slowest).
    let cell = |p: &[f64]| -> usize {
        let index: [usize; 3] = std::array::from_fn(|a| {
            let t = (p[a] - origin[a]) / (max[a] - origin[a]);
            ((t * CELLS[a] as f64).floor().max(0.0) as usize).min(CELLS[a] - 1)
        });
        (index[0] * CELLS[1] + index[1]) * CELLS[2] + index[2]
    };
    let (mut disp_compared, mut disp_nan) = (0, 0);
    for fault in ["fault_a", "fault_b"] {
        let expected: Vec<f64> = reference(
            case,
            &format!("displacement::{fault}"),
            &[DISP_CELLS.iter().product::<usize>() as u64],
        );
        let found = engine
            .evaluate_fault_displacement(fault, &disp_points)
            .unwrap_or_else(|e| panic!("displacement of {fault}: {e:?}"));
        assert_eq!(found.len(), expected.len(), "{fault}");
        let near_box = near_support_box(&engine, fault, &disp_points, margin);
        let tolerance = 1e-3 * recipe_displacement(&engine, fault).abs();
        let mut wrong: Vec<(usize, f64, f64)> = Vec::new();
        for i in 0..expected.len() {
            let in_cutter = cutter_nan[cell(&disp_points[3 * i..3 * i + 3])];
            if in_cutter || near_cutter[i] <= margin || near_box[i] {
                disp_nan += usize::from(in_cutter);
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
    println!("compared {disp_compared} displacements, left out with nan::fault_b__0: {disp_nan}");
    assert!(disp_compared > 0, "no displacement is compared");
    assert_ne!(
        disp_nan, 0,
        "no left-out displacement point has nan::fault_b__0 true"
    );

    // The values of `strati`. A vertex of a reference surface `surface::strati@<level>` has the
    // value `level` in Python. The test leaves out a vertex in a cell with `nan::fault_b__0`
    // true (FR-004: there Python moves `strati` and the engine does not) and a vertex within
    // `margin` of the surface of `fault_a` or `fault_b`.
    let (_, margin) = cell_centres(&engine, CELLS);
    let npz = case_dir(case).join("reference.npz");
    let mut surfaces = 0;
    for key in npz_names(&npz) {
        let Some(level) = key.strip_prefix("surface::strati@") else {
            continue;
        };
        let level: f64 = level.parse().expect("level in the key");
        let bytes = npz_bytes(&npz, &key);
        let all = npyz::NpyFile::new(bytes.as_slice())
            .expect("npy")
            .into_vec::<f64>()
            .expect("f64 values");
        let vertices: Vec<f64> = all
            .as_chunks::<3>()
            .0
            .iter()
            .filter(|p| !cutter_nan[cell(&p[..])])
            .flatten()
            .copied()
            .collect();
        let mut kept = vertices.clone();
        for fault in ["fault_a", "fault_b"] {
            let distance = surface_distance(&engine, fault, &kept);
            let next: Vec<f64> = kept
                .as_chunks::<3>()
                .0
                .iter()
                .zip(&distance)
                .filter(|(_, d)| d.is_nan() || **d > margin)
                .flat_map(|(p, _)| *p)
                .collect();
            kept = next;
        }
        assert!(!kept.is_empty(), "{key}: no vertex is compared");
        let found = engine.evaluate_feature("strati", &kept).expect("values");
        let mut errors: Vec<(f64, usize)> = found
            .iter()
            .enumerate()
            .map(|(i, v)| ((v - level).abs(), i))
            .collect();
        assert!(errors.iter().all(|e| !e.0.is_nan()), "{key}: NaN value");
        errors.sort_by(|a, b| a.0.total_cmp(&b.0));
        let median = errors[errors.len() / 2].0;
        let p95 = errors[errors.len() * 95 / 100].0;
        let (worst, at) = errors[errors.len() - 1];
        println!(
            "{key}: compared {} of {} vertices, median {median}, p95 {p95}, worst {worst} at {:?}",
            kept.len() / 3,
            all.len() / 3,
            &kept[3 * at..3 * at + 3]
        );
        assert!(median < 1e-2, "{key}: median error {median}");
        assert!(
            p95 < 1.0,
            "{key}: 95th percentile of the error {p95}, worst {worst} at {:?}",
            &kept[3 * at..3 * at + 3]
        );
        surfaces += 1;
    }
    assert!(surfaces > 0, "no surface of strati is compared");
}
