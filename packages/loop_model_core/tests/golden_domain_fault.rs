//! Tests of the domain fault cases of spec 026 against Python (SC-001, SC-002, SC-003, SC-008).
//!
//! The cases are `an_domain_fault` and `onlap_domain`. The reference of `an_domain_fault` is
//! in `tests/model_golden/cases/an_domain_fault/reference.npz`. The reference of its
//! instructions is in `tests/data/instructions/an_domain_fault.json`. The recipe and the
//! reference of `onlap_domain` are in `tests/data/onlap_domain/`.
//!
//! SC-008: each case goes from the recipe to the unit ids in the Rust process only. The path
//! has the converter, the engine with `StandardFactory`, `update` and `evaluate_ids`. No test
//! calls Python or a Python object. Python made only the reference files.

#![cfg(feature = "recipe")]

pub mod common;

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{LoadOptions, Model};
use serde_json::Value;

/// The golden case with a domain fault.
const CASE: &str = "an_domain_fault";

/// The domain fault of `an_domain_fault`.
const DOMAIN_FAULT: &str = "dfault";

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

/// The folder of the recipe and the reference of `onlap_domain`.
fn onlap_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/onlap_domain")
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

fn list(v: &Value) -> Vec<f64> {
    v.as_array().expect("list").iter().map(number).collect()
}

fn rows(v: &Value) -> Vec<usize> {
    v.as_array()
        .expect("list")
        .iter()
        .map(|r| r.as_u64().expect("row index") as usize)
        .collect()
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
/// of a group), a crop (the level 0 of a domain fault in `extra`) or a fault in `extra`.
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

/// The reference file of the instructions of `an_domain_fault`.
fn instructions_reference() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data/instructions")
        .join(format!("{CASE}.json"));
    let text = std::fs::read_to_string(path).expect("reference file");
    serde_json::from_str(&text).expect("reference JSON")
}

/// SC-001: the instructions of the domain fault are the Python instructions. The engine
/// makes them from the recipe with no solve.
#[test]
fn domain_fault_instructions_are_the_reference() {
    let engine = fresh_at(&case_dir(CASE).join("recipe.yaml"));
    let job = engine
        .instructions(DOMAIN_FAULT)
        .unwrap_or_else(|e| panic!("instructions of {DOMAIN_FAULT}: {e}"));
    let expected = instructions_reference();
    let tol = 1e-9;
    assert_eq!(job.name, expected["feature"].as_str().expect("feature"));
    assert!(job.mesh.is_none(), "not a grid job");

    println!(
        "engine grid: origin {:?}, step {:?}, nsteps {:?}; reference: origin {}, step {}, cells {}",
        job.grid.origin,
        job.grid.step_vector,
        job.grid.nsteps,
        expected["origin"],
        expected["step"],
        expected["cells"]
    );
    let three = |key: &str| -> [f64; 3] { std::array::from_fn(|k| number(&expected[key][k])) };
    same_within("origin", tol, &job.grid.origin, &three("origin"));
    same_within("step", tol, &job.grid.step_vector, &three("step"));
    let cells: [usize; 3] =
        std::array::from_fn(|k| expected["cells"][k].as_u64().expect("cells") as usize);
    assert_eq!(job.grid.nsteps, cells.map(|c| c + 1), "cells");
    let frame = job
        .frame
        .unwrap_or(loop_common_core::transform::RigidTransform::IDENTITY);
    same_within(
        "local_origin",
        tol,
        &frame.to_world([0.0; 3]),
        &list(&expected["local_origin"]),
    );
    for (i, row) in expected["rotation"]
        .as_array()
        .expect("rows")
        .iter()
        .enumerate()
    {
        let unit = std::array::from_fn(|k| if k == i { 1.0 } else { 0.0 });
        same_within("rotation", tol, &frame.vector_to_world(unit), &list(row));
    }

    let d = &job.data;
    let tables = [
        ("value", &d.value),
        ("gradient", &d.gradient),
        ("normal", &d.normal),
        ("tangent", &d.tangent),
        ("interface", &d.interface),
        ("inequality", &d.inequality),
        ("inequality_pairs", &d.inequality_pairs),
    ];
    for (name, t) in tables {
        let e = &expected["data"][name];
        // An empty table can have any number of columns.
        if !e["values"].as_array().expect("values").is_empty() {
            assert_eq!(t.cols as u64, e["cols"].as_u64().expect("cols"), "{name}");
        }
        same_within(name, tol, &t.values, &list(&e["values"]));
    }

    let i = &job.inputs;
    let selections = &expected["selections"];
    for (name, selected) in [
        ("value", &i.value),
        ("gradient", &i.gradient),
        ("normal", &i.normal),
        ("tangent", &i.tangent),
        ("value_bound", &i.value_bound),
    ] {
        assert_eq!(
            selected.rows,
            rows(&selections[name]["rows"]),
            "{name}: rows"
        );
        same_within(
            name,
            tol,
            &selected.weights,
            &list(&selections[name]["weights"]),
        );
    }
    assert!(
        i.interface.is_none() && selections["interface"].is_null(),
        "no interface rows"
    );
    let (p, e) = (&i.pair_bound, &selections["pair_bound"]);
    assert_eq!(p.a, rows(&e["a"]), "pair a");
    assert_eq!(p.b, rows(&e["b"]), "pair b");
    same_within("pair lower", tol, &p.lower, &list(&e["lower"]));
    same_within("pair upper", tol, &p.upper, &list(&e["upper"]));
    same_within("pair weights", tol, &p.weights, &list(&e["weights"]));

    let regularisation =
        ["dxx", "dyy", "dzz", "dxy", "dxz", "dyz"].map(|k| number(&expected["regularisation"][k]));
    same_within("regularisation", tol, &i.regularisation, &regularisation);
    let border = ["dx", "dy", "dz"].map(|k| number(&expected["border"][k]));
    same_within("border", tol, &i.border, &border);
    same_within(
        "ridge_factor",
        tol,
        &[i.ridge_factor.expect("ridge_factor")],
        &[number(&expected["ridge_factor"])],
    );
    assert!(i.directional.is_empty() && expected["directional"].as_array().unwrap().is_empty());
    assert!(job.mesh.is_none() && expected["mesh_weights"].is_null());

    let settings = expected["settings"].as_object().expect("settings");
    assert_eq!(i.settings.len(), settings.len(), "{:?}", i.settings);
    for (name, e) in settings {
        let found = i.settings.iter().find(|(n, _)| n == name).map(|(_, v)| v);
        match found {
            Some(loop_common_core::interpolator::SettingValue::Int(a)) => {
                assert_eq!(Some(*a), e.as_i64(), "{name}")
            }
            Some(loop_common_core::interpolator::SettingValue::Float(a)) => {
                same_within(name, tol, &[*a], &[number(e)])
            }
            other => panic!("setting {name}: {other:?}"),
        }
    }
}

/// The levels of `feature` in the reference `levels::<feature>` of `an_domain_fault`.
fn case_levels(feature: &str) -> Vec<f64> {
    let npz = case_dir(CASE).join("reference.npz");
    let name = format!("levels::{feature}");
    let bytes = npz_bytes(&npz, &name);
    npyz::NpyFile::new(bytes.as_slice())
        .expect("npy")
        .into_vec::<f64>()
        .expect("levels")
}

/// SC-002: the unit ids of `an_domain_fault` at the cell centres are the reference ids. A point
/// within 1e-3 times the largest box side of a unit boundary, of the crop (`dfault` = 0) or
/// of a level of `dfault` is left out. The path is the Rust process only (SC-008).
#[test]
fn domain_fault_ids_are_the_reference() {
    let engine = golden_at(&case_dir(CASE).join("recipe.yaml"));
    let (points, margin) = cell_centres(&engine, CELLS);
    let expected: Vec<i32> = array_of(
        &case_dir(CASE).join("reference.npz"),
        "ids",
        &CELLS.map(|n| n as u64),
    );
    let expected: Vec<i64> = expected.into_iter().map(i64::from).collect();
    let near = near_boundary(
        &engine,
        &[(DOMAIN_FAULT, case_levels(DOMAIN_FAULT))],
        &points,
        margin,
    );
    check_ids(&engine, &points, &expected, &near);
}

/// SC-003: the NaN points and the values of the features of `an_domain_fault` are the
/// reference. The NaN mask is compared at the cell centres. A point within the margin of the
/// crop is left out. A vertex of a reference surface `surface::<feature>@<level>` has the value
/// `level`, within 1e-3 times the largest box side.
#[test]
fn domain_fault_values_and_nan_points_are_the_reference() {
    let engine = golden_at(&case_dir(CASE).join("recipe.yaml"));
    let npz = case_dir(CASE).join("reference.npz");
    let (points, margin) = cell_centres(&engine, CELLS);
    let crop = level_distance(&engine, DOMAIN_FAULT, &[0.0], &points);

    for feature in ["older", DOMAIN_FAULT, "younger"] {
        let mask: Vec<bool> = array_of(&npz, &format!("nan::{feature}"), &CELLS.map(|n| n as u64));
        let found = engine.evaluate_feature(feature, &points).expect("values");
        let (mut compared, mut wrong, mut first) = (0, 0, None);
        for i in 0..found.len() {
            if crop[i] <= margin {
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
        let (feature, level) = rest.split_once('@').expect("a level in the key");
        let level: f64 = level.parse().expect("level in the key");
        let all = floats_of(&npz, &key);
        // The vertices of the crop surface itself are on the crop: keep them.
        let near_crop = if feature == DOMAIN_FAULT {
            vec![f64::INFINITY; all.len() / 3]
        } else {
            level_distance(&engine, DOMAIN_FAULT, &[0.0], &all)
        };
        let kept: Vec<f64> = all
            .as_chunks::<3>()
            .0
            .iter()
            .zip(&near_crop)
            .filter(|(_, d)| **d > margin)
            .flat_map(|(p, _)| *p)
            .collect();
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

/// SC-001, SC-002, SC-003: `onlap_domain` (spec 003). The recipe converts, the engine builds
/// it and the unit ids and the values at the 166 points are the reference. A point within the
/// margin of a unit boundary, of the domain surface or of `fault_0` is left out.
#[test]
#[ignore = "spec 020 converter defect: an onlap entry on the younger group (rules R3 and R5, keep_groups) drops the units of that group; see specs/026-native-domain-faults-regions/verification.md"]
fn onlap_domain_ids_and_values_are_the_reference() {
    let dir = onlap_dir();
    let engine = golden_at(&dir.join("recipe.yaml"));
    let npz = dir.join("reference.npz");
    let points = floats_of(&npz, "points");
    let n = points.len() / 3;
    assert_eq!(n, 166, "number of points");
    let margin = margin_of(&engine);
    let ids: Vec<i64> = array_of(&npz, "model_ids", &[n as u64]);
    let near = near_boundary(
        &engine,
        &[("domain_surface", vec![0.0]), ("fault_0", vec![0.0])],
        &points,
        margin,
    );
    check_ids(&engine, &points, &ids, &near);

    let crop = level_distance(&engine, "domain_surface", &[0.0], &points);
    let mut features = 0;
    for key in npz_names(&npz) {
        let Some(feature) = key
            .strip_prefix("feature::")
            .and_then(|k| k.strip_suffix("::value"))
        else {
            continue;
        };
        let expected = floats_of(&npz, &key);
        let found = engine
            .evaluate_feature(feature, &points)
            .unwrap_or_else(|e| panic!("values of {feature}: {e}"));
        let (mut compared, mut worst, mut wrong_nan) = (0, 0.0_f64, 0);
        for i in 0..n {
            if near[i] || crop[i] <= margin {
                continue;
            }
            compared += 1;
            if found[i].is_nan() != expected[i].is_nan() {
                wrong_nan += 1;
            } else if !found[i].is_nan() {
                worst = worst.max((found[i] - expected[i]).abs());
            }
        }
        println!(
            "{feature}: compared {compared} of {n} points, {wrong_nan} NaN flags differ, \
             worst value error {worst}, margin {margin}"
        );
        assert_eq!(wrong_nan, 0, "{feature}: NaN flags differ");
        assert!(worst <= margin, "{feature}: worst error {worst}");
        features += 1;
    }
    assert!(features > 0, "no feature is compared");
}
