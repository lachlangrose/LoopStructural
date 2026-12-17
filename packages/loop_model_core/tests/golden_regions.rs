//! Tests of the region case of spec 026 against Python (SC-001, SC-002, SC-003, SC-008).
//!
//! The case is `an_regions`. The reference is in
//! `tests/model_golden/cases/an_regions/reference.npz`. The features are `source` (no region
//! entry), `free` (an `everywhere` entry), `upper` (a `positive` entry of `source` with a point
//! and a vector), `top` (a `positive` entry of `source` with no point and no vector) and the
//! fault `fault` (a `negative` entry of `source`).
//!
//! FR-007 difference 2: outside the support of a region source the engine uses the sign of the
//! source value, extended outside its support. Python uses a plane. The tests compare only the
//! points where `source` has a value. FR-007 difference 1: for `top` the engine point comes
//! from FR-009 and the Python point is the first query point below 0. The tests compare the
//! values of `top` only where the source has a value. No test calls Python.

#![cfg(feature = "recipe")]

pub mod common;

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{LoadOptions, Model};

/// The golden case with the region entries.
const CASE: &str = "an_regions";

/// The region source.
const SOURCE: &str = "source";

/// The grid of `GRID_CELLS` in `tests/model_golden/measures.py`.
const CELLS: [usize; 3] = [100, 100, 50];

fn options() -> LoadOptions {
    LoadOptions {
        solved_fields: false,
        threads: 1,
    }
}

/// Return the version 3 recipe of the version 2 recipe at `v2_path`. The tests run in
/// parallel and convert one at a time.
fn v3_recipe_at(v2_path: &Path) -> PathBuf {
    static CONVERT: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = CONVERT.lock().unwrap_or_else(|e| e.into_inner());
    common::v3::v3_recipe(v2_path)
}

fn case_dir(case: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/model_golden/cases")
        .join(case)
}

/// A new engine of the version 2 recipe at `v2_path`, with no solved fields and no update.
fn fresh_at(v2_path: &Path) -> Model {
    Model::from_recipe_file(&v3_recipe_at(v2_path), Arc::new(StandardFactory), options())
        .unwrap_or_else(|e| panic!("engine of {}: {e}", v2_path.display()))
}

/// Make an engine from a version 2 recipe and do the first update.
fn golden_at(v2_path: &Path) -> Model {
    let mut engine = fresh_at(v2_path);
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

/// The names of the arrays of an npz file.
fn npz_names(path: &Path) -> Vec<String> {
    let file = std::fs::File::open(path).expect("npz file");
    let archive = zip::ZipArchive::new(file).expect("zip");
    archive
        .file_names()
        .filter_map(|n| n.strip_suffix(".npy").map(str::to_string))
        .collect()
}

/// The array `name` of the npz file `npz` as a flat list of `T`. The array must have the
/// shape `shape` in C order.
fn array_of<T: npyz::Deserialize>(npz: &Path, name: &str, shape: &[u64]) -> Vec<T> {
    let bytes = npz_bytes(npz, name);
    let npy = npyz::NpyFile::new(bytes.as_slice()).expect("npy");
    assert_eq!(npy.shape(), shape, "shape of {name}");
    assert_eq!(npy.order(), npyz::Order::C, "order of {name}");
    npy.into_vec::<T>().expect("values")
}

/// The array `name` of the npz file `npz` as a list of `f64`, with any shape.
fn floats_of(npz: &Path, name: &str) -> Vec<f64> {
    let bytes = npz_bytes(npz, name);
    npyz::NpyFile::new(bytes.as_slice())
        .expect("npy")
        .into_vec::<f64>()
        .expect("f64 values")
}

/// The cell centres of the model box, x slowest, and the margin: 1e-3 times the largest
/// side of the box.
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
    (points, margin_of(engine))
}

/// 1e-3 times the largest side of the model box.
fn margin_of(engine: &Model) -> f64 {
    let model = &engine.recipe().model;
    let side = (0..3).map(|a| model.bounding_box.maximum[a] - model.bounding_box.origin[a]);
    1e-3 * side.fold(0.0, f64::max)
}

/// The distance of each point to the nearest level surface of `feature`:
/// `min |f - level| / |grad f|`. A point where the feature has no value gets infinity,
/// because it is not near a surface of this feature.
fn level_distance(engine: &Model, feature: &str, levels: &[f64], points: &[f64]) -> Vec<f64> {
    let f = engine
        .evaluate_feature(feature, points)
        .unwrap_or_else(|e| panic!("values of {feature}: {e}"));
    let g = engine
        .evaluate_gradients(feature, points.as_chunks::<3>().0)
        .unwrap_or_else(|e| panic!("gradients of {feature}: {e}"));
    f.iter()
        .zip(&g)
        .map(|(f, g)| {
            let norm = (g[0] * g[0] + g[1] * g[1] + g[2] * g[2]).sqrt();
            levels
                .iter()
                .map(|l| (f - l).abs() / norm)
                .filter(|d| !d.is_nan())
                .fold(f64::INFINITY, f64::min)
        })
        .collect()
}

/// For each point: true if the point is within `margin` of a unit boundary (a boundary value
/// of a group), or a level of a feature in `extra`.
/// `extra` has the pairs (feature, levels).
fn near_boundary(
    engine: &Model,
    extra: &[(&str, Vec<f64>)],
    points: &[f64],
    margin: f64,
) -> Vec<bool> {
    let mut near = vec![false; points.len() / 3];
    let mut mark = |feature: &str, levels: &[f64]| {
        for (flag, d) in near
            .iter_mut()
            .zip(level_distance(engine, feature, levels, points))
        {
            *flag |= d <= margin;
        }
    };
    for group in &engine.history().groups {
        let levels: Vec<f64> = engine
            .boundary_values(&group.name)
            .expect("boundary values")
            .into_iter()
            .filter(|v| v.is_finite())
            .collect();
        mark(&group.name, &levels);
    }
    for (feature, levels) in extra {
        mark(feature, levels);
    }
    near
}

/// Compare the unit ids at `points` with the reference ids `expected` (-1 is the basement).
/// A point near a boundary, a crop or a fault is left out. Return the number of ids that the
/// test compared.
fn check_ids(engine: &Model, points: &[f64], expected: &[i64], near: &[bool]) -> usize {
    let ids = engine.evaluate_ids(points).expect("ids");
    assert_eq!(ids.len(), expected.len(), "number of ids");
    let basement = engine.history().basement.as_ref().map(|b| b.id);
    let (mut compared, mut different, mut first) = (0, 0, None);
    for i in 0..ids.len() {
        if near[i] {
            continue;
        }
        let want = match (expected[i], basement) {
            (-1, Some(b)) => b,
            (e, _) => e,
        };
        compared += 1;
        if ids[i] != want {
            different += 1;
            first.get_or_insert((i, ids[i], want));
        }
    }
    println!(
        "compared {compared} of {} ids, left out {}, {different} differ",
        ids.len(),
        near.iter().filter(|n| **n).count()
    );
    assert!(compared > 0, "no id is compared");
    assert_eq!(
        different, 0,
        "{different} of {compared} ids differ, first (index, id, reference): {first:?}"
    );
    compared
}

/// The names of the features and the names of their reference features in Python. The fault
/// has 3 reference features: `fault__0` (the fault surface) and 2 more.
const FEATURES: [&str; 5] = [SOURCE, "free", "upper", "top", "fault"];

/// SC-002: the unit ids of `an_regions` at the cell centres are the reference ids. A point
/// within 1e-3 times the largest box side of a unit boundary, of the zero surface of `source`
/// or of the fault surface is left out. A point where `source` has no value is left out. The
/// path is the Rust process only (SC-008).
#[test]
fn region_ids_are_the_reference() {
    let engine = golden_at(&case_dir(CASE).join("recipe.yaml"));
    let (points, margin) = cell_centres(&engine, CELLS);
    let expected: Vec<i32> = array_of(
        &case_dir(CASE).join("reference.npz"),
        "ids",
        &CELLS.map(|n| n as u64),
    );
    let expected: Vec<i64> = expected.into_iter().map(i64::from).collect();
    let mut near = near_boundary(
        &engine,
        &[(SOURCE, vec![0.0]), ("fault", vec![0.0])],
        &points,
        margin,
    );
    let source = engine.evaluate_feature(SOURCE, &points).expect("values");
    for (flag, v) in near.iter_mut().zip(&source) {
        *flag |= v.is_nan();
    }
    check_ids(&engine, &points, &expected, &near);
}

/// SC-003: the NaN points and the values of the features of `an_regions` are the reference.
/// The NaN flags are compared at the cell centres. A point where `source` has no value, or
/// within the margin of the zero surface of `source` (the side of a region changes there) or
/// of the fault surface, is left out. A vertex of a reference surface
/// `surface::<name>@<level>` has the value `level`, within 1e-3 times the largest box side.
#[test]
fn region_values_and_nan_points_are_the_reference() {
    let engine = golden_at(&case_dir(CASE).join("recipe.yaml"));
    let npz = case_dir(CASE).join("reference.npz");
    let (points, margin) = cell_centres(&engine, CELLS);
    let left_out = |points: &[f64]| -> Vec<bool> {
        let source = engine.evaluate_feature(SOURCE, points).expect("values");
        let zero = level_distance(&engine, SOURCE, &[0.0], points);
        let fault = level_distance(&engine, "fault", &[0.0], points);
        (0..source.len())
            .map(|i| source[i].is_nan() || zero[i] <= margin || fault[i] <= margin)
            .collect()
    };
    let skip = left_out(&points);

    for feature in FEATURES {
        // Python names the surface of the fault `fault__0`.
        let reference = if feature == "fault" {
            "fault__0"
        } else {
            feature
        };
        let mask: Vec<bool> =
            array_of(&npz, &format!("nan::{reference}"), &CELLS.map(|n| n as u64));
        let found = engine.evaluate_feature(feature, &points).expect("values");
        let (mut compared, mut wrong, mut first) = (0, 0, None);
        for i in 0..found.len() {
            if skip[i] {
                continue;
            }
            compared += 1;
            if found[i].is_nan() != mask[i] {
                wrong += 1;
                first.get_or_insert(i);
            }
        }
        println!("{feature}: compared {compared} NaN flags, {wrong} differ");
        assert!(compared > 0, "{feature}: no point is compared");
        assert_eq!(
            wrong, 0,
            "{feature}: {wrong} NaN flags differ, first index {first:?}"
        );
    }

    let mut surfaces = 0;
    for key in npz_names(&npz) {
        let Some(rest) = key.strip_prefix("surface::") else {
            continue;
        };
        let (reference, level) = rest.split_once('@').expect("a level in the key");
        let level: f64 = level.parse().expect("level in the key");
        let feature = match reference {
            "fault__0" => "fault",
            // The other surfaces of the fault are not features of the engine.
            r if r.starts_with("fault__") => continue,
            r => r,
        };
        let all = floats_of(&npz, &key);
        let skip = left_out(&all);
        let kept: Vec<f64> = all
            .as_chunks::<3>()
            .0
            .iter()
            .zip(&skip)
            .filter(|(_, s)| !**s)
            .flat_map(|(p, _)| *p)
            .collect();
        // The vertices of the zero surface of `source` and of the fault surface are on the
        // surface that the exclusion uses: the test keeps all vertices of these features.
        let kept = if feature == SOURCE || feature == "fault" {
            all.clone()
        } else {
            kept
        };
        assert!(!kept.is_empty(), "{key}: no vertex is compared");
        let found = engine.evaluate_feature(feature, &kept).expect("values");
        let errors: Vec<f64> = found.iter().map(|v| (v - level).abs()).collect();
        let worst = errors.iter().copied().fold(0.0_f64, f64::max);
        println!(
            "{key}: compared {} of {} vertices, worst {worst}, margin {margin}",
            kept.len() / 3,
            all.len() / 3
        );
        assert!(errors.iter().all(|e| !e.is_nan()), "{key}: NaN value");
        assert!(
            worst <= margin,
            "{key}: worst error {worst}, margin {margin}"
        );
        surfaces += 1;
    }
    assert!(surfaces > 0, "no surface is compared");
}
