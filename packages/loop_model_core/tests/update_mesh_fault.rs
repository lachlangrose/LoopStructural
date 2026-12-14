//! Tests of the fault frame fields on a mesh, the build time of the report and the frame
//! query (spec 021, stage S2), and of the build of a mesh fault (stage S4).

#![cfg(feature = "recipe")]

pub mod common;

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use common::recipe_text_raw;
use loop_common_core::error::CoreError;
use loop_common_core::factory::{MethodFactory, SupportSpec};
use loop_common_core::interpolator::Interpolator;
use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::error::ModelError;
use loop_model_core::mesh::field::SupportField;
use serde_json::{Value, json};

/// The throw of each fault of this file, in model units.
const THROW: f64 = 100.0;

fn options() -> LoadOptions {
    LoadOptions {
        solved_fields: false,
        threads: 1,
    }
}

/// Make an engine with the real methods and no job source.
///
/// Each declared fault with no history event gets an event that acts on no group.
fn engine(text: &str) -> Model {
    let text = common::with_fault_events(text);
    Model::from_recipe_str(&text, true, None, Arc::new(StandardFactory), options()).expect("engine")
}

/// Make an engine and do the first update.
fn built(text: &str) -> Model {
    let mut engine = engine(text);
    engine.update().expect("first update");
    engine
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// The JSON text of a fault with a plane through (500, 500, 500). `normal` and `slip` are
/// unit vectors at right angles. The data has 9 value rows on the plane and 1 normal row.
/// The profile moves the side of the positive normal by `THROW` along the slip vector.
fn fault(name: &str, normal: [f64; 3], slip: [f64; 3]) -> String {
    fault_at(name, [500.0, 500.0, 500.0], normal, slip)
}

/// The fault of `fault` with a plane through `center`.
fn fault_at(name: &str, center: [f64; 3], normal: [f64; 3], slip: [f64; 3]) -> String {
    let across = cross(normal, slip);
    let mut rows = Vec::new();
    for s in [-300.0, 0.0, 300.0] {
        for u in [-300.0, 0.0, 300.0] {
            let p: [f64; 3] = std::array::from_fn(|k| center[k] + s * slip[k] + u * across[k]);
            rows.push(json!([p[0], p[1], p[2], 0.0, null, null, null, 0.0]));
        }
    }
    rows.push(json!([
        center[0], center[1], center[2], null, normal[0], normal[1], normal[2], 0.0
    ]));
    let entry = json!({
        "kind": "fault",
        "name": name,
        "displacement": THROW,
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
            "fault_center": center,
            "fault_dip": 90,
            "fault_dip_anisotropy": 0.0,
            "fault_trace_anisotropy": 0.0,
            "fault_normal_vector": normal,
            "fault_slip_vector": slip,
            "force_mesh_geometry": false,
            "intermediate_axis": 2000.0,
            "major_axis": 2000.0,
            "minor_axis": 1000.0,
            "interpolatortype": "FDI",
            "points": false,
            "nelements": 1000,
        },
        "data_source": {
            "kind": "inline",
            "dataframe": {
                "columns": ["X", "Y", "Z", "val", "nx", "ny", "nz", "coord"],
                "data": rows,
            },
        },
    });
    entry.to_string()
}

/// The data points of a foliation. None is on a plane of a fault of this file.
fn data_points() -> Vec<[f64; 3]> {
    let mut points = Vec::new();
    for x in [100.0, 300.0, 700.0, 900.0] {
        for y in [150.0, 350.0, 650.0, 850.0] {
            for z in [200.0, 500.0, 800.0] {
                points.push([x, y, z]);
            }
        }
    }
    points
}

/// The JSON text of a foliation with the faults `faults` and the method `method`. The value
/// of a row is `value(p)`. The normal rows point up.
fn layered(name: &str, method: &str, faults: &[&str], value: impl Fn([f64; 3]) -> f64) -> String {
    let mut rows = Vec::new();
    for p in data_points() {
        rows.push(json!([p[0], p[1], p[2], value(p), null, null, null]));
        rows.push(json!([p[0], p[1], p[2], null, 0, 0, 1]));
    }
    json!({
        "kind": "foliation",
        "name": name,
        "faults": faults,
        "settings": {"nelements": 1000, "interpolatortype": method},
        "data_source": {
            "kind": "inline",
            "dataframe": {
                "columns": ["X", "Y", "Z", "val", "nx", "ny", "nz"],
                "data": rows,
            },
        },
    })
    .to_string()
}

/// Compare 2 lists of values. NaN equals NaN.
#[track_caller]
fn assert_same(a: &[f64], b: &[f64]) {
    assert_eq!(a.len(), b.len());
    for (x, y) in a.iter().zip(b) {
        assert!(
            (x.is_nan() && y.is_nan()) || x == y,
            "left {a:?} differs from right {b:?}"
        );
    }
}

/// A model with the fault `f` and the foliation `A` that it acts on.
fn features() -> Vec<String> {
    vec![
        fault("f", [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
        layered("A", "FDI", &["f"], |p| p[2]),
    ]
}

#[test]
fn s2_build_seconds_has_each_fault_coordinate() {
    let mut engine = engine(&recipe_text_raw(&features()));
    let report = engine.update().expect("update");
    for name in ["f__0", "f__1", "f__2", "A"] {
        let found = report.build_seconds.iter().find(|(n, _)| n == name);
        let (_, seconds) =
            found.unwrap_or_else(|| panic!("no build time for {name}: {:?}", report.build_seconds));
        assert!(
            seconds.is_finite() && *seconds >= 0.0,
            "time of {name}: {seconds}"
        );
    }
}

#[test]
fn s2_frame_coordinate_0_is_the_fault_feature() {
    let engine = built(&recipe_text_raw(&features()));
    let inside = [500.0, 500.0, 500.0, 600.0, 450.0, 520.0];
    let far = [1.0e6, 1.0e6, 1.0e6];
    let mut all = inside.to_vec();
    all.extend_from_slice(&far);
    let frame = engine.evaluate_fault_frame("f", 0, &all).expect("frame 0");
    let feature = engine.evaluate_feature("f", &all).expect("feature");
    assert_same(&frame, &feature);
    for coordinate in [1, 2] {
        let values = engine
            .evaluate_fault_frame("f", coordinate, &all)
            .expect("frame");
        assert_eq!(values.len(), 3);
        assert!(
            values[..2].iter().all(|v| v.is_finite()),
            "coordinate {coordinate}: {values:?}"
        );
        assert!(values[2].is_nan(), "coordinate {coordinate}: {values:?}");
    }
}

#[test]
fn s2_frame_query_errors() {
    let pts = [500.0, 500.0, 500.0];
    let engine = built(&recipe_text_raw(&features()));
    for (fault, coordinate, expected) in [("nope", 0, "nope"), ("A", 0, "A"), ("f", 3, "f__3")] {
        match engine.evaluate_fault_frame(fault, coordinate, &pts) {
            Err(ModelError::UnknownFeature { name }) => assert_eq!(name, expected),
            other => panic!("UnknownFeature is expected, found {other:?}"),
        }
    }
    let engine = engine_before_update();
    let before = engine.evaluate_fault_displacement("f", &pts).unwrap_err();
    let frame = engine.evaluate_fault_frame("f", 0, &pts).unwrap_err();
    assert_eq!(format!("{frame:?}"), format!("{before:?}"));
}

/// A model that has not had an update.
fn engine_before_update() -> Model {
    engine(&recipe_text_raw(&features()))
}

// ---- Stage S4: the build of a mesh fault (spec 021, US1) ----

/// A factory that must not be called.
struct PanicFactory;

impl MethodFactory for PanicFactory {
    fn create(&self, method: &str, _: &SupportSpec) -> Result<Box<dyn Interpolator>, CoreError> {
        panic!("the instructions called the method factory for {method}");
    }
}

fn case_dir(case: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/model_golden/cases")
        .join(case)
}

/// The version 3 recipe of the golden case `case`. The tests run in parallel and convert one
/// at a time.
fn v3_recipe_of(case: &str) -> PathBuf {
    static CONVERT: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = CONVERT.lock().unwrap_or_else(|e| e.into_inner());
    common::v3::v3_recipe(&case_dir(case).join("recipe.yaml"))
}

/// The JSON text of the recipe of a golden case. The first fault gets the method `method`.
/// The folder is the one that holds the data files.
fn case_text(case: &str, method: &str) -> (String, PathBuf) {
    let path = v3_recipe_of(case);
    let text = std::fs::read_to_string(&path).expect("version 3 recipe");
    let mut recipe: Value = serde_yaml_ng::from_str(&text).expect("recipe text");
    let features = recipe["model"]["features"]
        .as_array_mut()
        .expect("features");
    let fault = features
        .iter_mut()
        .find(|f| f["kind"] == "fault")
        .expect("fault entry");
    fault["settings"]["interpolatortype"] = json!(method);
    let folder = path.parent().expect("recipe folder").to_path_buf();
    (recipe.to_string(), folder)
}

/// Make an engine of a golden case with the real methods and `threads` threads.
fn case_engine(case: &str, method: &str, threads: usize) -> Model {
    let (text, folder) = case_text(case, method);
    let opts = LoadOptions {
        solved_fields: false,
        threads,
    };
    Model::from_recipe_str(&text, true, Some(&folder), Arc::new(StandardFactory), opts)
        .unwrap_or_else(|e| panic!("{case} {method}: engine: {e}"))
}

/// Make an engine of a golden case and do the first update.
fn case_built(case: &str, method: &str, threads: usize) -> Model {
    let mut engine = case_engine(case, method, threads);
    engine
        .update()
        .unwrap_or_else(|e| panic!("{case} {method}: update: {e}"));
    engine
}

/// The path of the Python reference of a mesh fault.
fn reference_path(case: &str, method: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data/mesh_faults")
        .join(format!("{case}__{method}.npz"))
}

/// The values of the array `name` of an npz file, as f64.
fn npz_values(path: &Path, name: &str) -> Vec<f64> {
    let file = std::fs::File::open(path).expect("npz file");
    let mut archive = zip::ZipArchive::new(file).expect("zip");
    let mut bytes = Vec::new();
    archive
        .by_name(&format!("{name}.npy"))
        .unwrap_or_else(|e| panic!("array {name}: {e}"))
        .read_to_end(&mut bytes)
        .expect("bytes of the array");
    npyz::NpyFile::new(bytes.as_slice())
        .expect("npy")
        .into_vec::<f64>()
        .expect("f64 values")
}

/// Compare the 3 frame coordinates of a mesh fault with the Python reference (SC-002). The
/// tolerance is `1e-3 * (max - min)` of the finite reference values.
fn check_frame(case: &str, method: &str) {
    let engine = case_built(case, method, 1);
    let path = reference_path(case, method);
    let points = npz_values(&path, "points::fault");
    for c in 0..3 {
        let reference = npz_values(&path, &format!("frame::fault::{c}"));
        let found = engine
            .evaluate_fault_frame("fault", c, &points)
            .unwrap_or_else(|e| panic!("{case} {method} coordinate {c}: {e}"));
        assert_eq!(found.len(), reference.len(), "{case} {method} {c}");
        let finite = || reference.iter().filter(|v| v.is_finite());
        let low = finite().copied().fold(f64::INFINITY, f64::min);
        let high = finite().copied().fold(f64::NEG_INFINITY, f64::max);
        let tolerance = 1e-3 * (high - low);
        let mut compared = 0;
        let mut worst: f64 = 0.0;
        for (i, (f, r)) in found.iter().zip(&reference).enumerate() {
            if !r.is_finite() {
                continue;
            }
            compared += 1;
            let error = if f.is_finite() {
                (f - r).abs()
            } else {
                f64::INFINITY
            };
            worst = worst.max(error);
            assert!(
                error <= tolerance,
                "{case} {method} coordinate {c} point {i}: Rust {f}, Python {r}, \
                 tolerance {tolerance}"
            );
        }
        assert!(compared > 0, "{case} {method} {c}: no point is compared");
        eprintln!("{case} {method} {c}: {compared} points, worst error {worst}, limit {tolerance}");
    }
}

#[test]
fn s4_frame_an_fault_throw_pli_agrees_with_python() {
    check_frame("an_fault_throw", "PLI");
}

#[test]
fn s4_frame_an_fault_throw_p2_agrees_with_python() {
    check_frame("an_fault_throw", "P2");
}

#[test]
fn s4_frame_an_fault_tip_pli_agrees_with_python() {
    check_frame("an_fault_tip", "PLI");
}

#[test]
fn s4_frame_an_fault_tip_p2_agrees_with_python() {
    check_frame("an_fault_tip", "P2");
}

#[test]
fn s4_frame_ex_fault_1_pli_agrees_with_python() {
    check_frame("ex_fault_1_fault_only", "PLI");
}

#[test]
fn s4_frame_ex_fault_1_p2_agrees_with_python() {
    check_frame("ex_fault_1_fault_only", "P2");
}

#[test]
fn s4_frame_ex_basic_7_pli_agrees_with_python() {
    check_frame("ex_basic_7_fault_parameters_a", "PLI");
}

#[test]
fn s4_frame_ex_basic_7_p2_agrees_with_python() {
    check_frame("ex_basic_7_fault_parameters_a", "P2");
}

#[test]
fn s4_an_fault_throw_pli_builds_from_the_recipe_to_values_and_ids() {
    let mut engine = case_engine("an_fault_throw", "PLI", 1);
    let report = engine.update().expect("update");
    for name in ["fault", "strati"] {
        assert!(
            report.built.iter().any(|n| n == name),
            "{name} is not built: {:?}",
            report.built
        );
    }
    assert!(report.blocked.is_empty(), "{:?}", report.blocked);

    let points = npz_values(&reference_path("an_fault_throw", "PLI"), "model_points");
    let n = points.len() / 3;
    let values = engine.evaluate_feature("strati", &points).expect("values");
    assert_eq!(values.len(), n);
    let finite = values.iter().filter(|v| v.is_finite()).count();
    assert!(finite > n / 2, "{finite} of {n} values are finite");

    let ids = engine.evaluate_ids(&points).expect("ids");
    assert_eq!(ids.len(), n);
    let mut kinds = ids.clone();
    kinds.sort_unstable();
    kinds.dedup();
    assert!(kinds.len() >= 2, "the ids are all equal: {kinds:?}");

    let moved = engine
        .evaluate_fault_displacement("fault", &points)
        .expect("displacement");
    assert!(
        moved.iter().any(|d| d.abs() > 1.0),
        "the fault moves no point"
    );
}

#[test]
fn s4_build_seconds_has_each_coordinate_for_each_method() {
    for method in ["FDI", "PLI", "P2"] {
        let mut entry: Value = serde_json::from_str(&fault("f", [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]))
            .expect("fault entry");
        entry["settings"]["interpolatortype"] = json!(method);
        let mut engine = engine(&recipe_text_raw(&[entry.to_string()]));
        let report = engine
            .update()
            .unwrap_or_else(|e| panic!("{method}: update: {e}"));
        for name in ["f__0", "f__1", "f__2"] {
            let found = report.build_seconds.iter().find(|(n, _)| n == name);
            let (_, seconds) = found.unwrap_or_else(|| {
                panic!(
                    "{method}: no build time for {name}: {:?}",
                    report.build_seconds
                )
            });
            assert!(
                seconds.is_finite() && *seconds >= 0.0,
                "{method}: time of {name}: {seconds}"
            );
        }
    }
}

/// The world point of a point of the local frame of a support.
fn to_world(field: &loop_model_core::mesh::field::TetraField, p: [f64; 3]) -> [f64; 3] {
    match field.support.frame() {
        Some(f) => f.to_world(p),
        None => p,
    }
}

/// The value of the field in the element `e` at the point that has the weight `weights[node]`
/// on each corner node (the other corners have weight 0).
fn element_value(
    field: &loop_model_core::mesh::field::TetraField,
    e: usize,
    weights: &[(u32, f64)],
) -> f64 {
    let nodes = field.support.element(e);
    let bary: [f64; 4] = std::array::from_fn(|j| {
        weights
            .iter()
            .find(|(n, _)| *n == nodes[j])
            .map_or(0.0, |(_, w)| *w)
    });
    let shape = field.support.shape(bary);
    nodes
        .iter()
        .zip(shape)
        .map(|(&n, w)| w * field.values[n as usize])
        .sum()
}

/// The coordinate 0 field of the fault of a built engine, as a field on a mesh.
fn mesh_field(engine: &Model) -> loop_model_core::mesh::field::TetraField {
    match &engine.snapshot().chain.faults[0].frame[0] {
        SupportField::Tetra(f) => f.clone(),
        SupportField::Grid(_) => panic!("the frame of a mesh fault is on a grid"),
    }
}

/// Values at points on a shared face and on a shared edge (SC-016).
fn shared_values(threads: usize) -> Vec<f64> {
    let engine = case_built("an_fault_throw", "PLI", threads);
    let field = mesh_field(&engine);
    let support = &field.support;
    let centre = [500.0, 500.0, 250.0];
    let local = match support.frame() {
        Some(f) => f.to_local(centre),
        None => centre,
    };
    let start = field.search.locate(support, local).expect("centre").element;

    let mut points = Vec::new();
    let mut expected: Vec<Vec<f64>> = Vec::new();
    let mut add = |weights: Vec<(u32, f64)>, elements: Vec<usize>| {
        let mut p = [0.0; 3];
        for (n, w) in &weights {
            for (k, x) in p.iter_mut().enumerate() {
                *x += w * support.nodes()[*n as usize][k];
            }
        }
        points.extend(to_world(&field, p));
        expected.push(
            elements
                .iter()
                .map(|&e| element_value(&field, e, &weights))
                .collect(),
        );
    };

    // The faces of the element: the 3 corners that are not opposite to a neighbour.
    let corners: Vec<u32> = support.element(start)[..4].to_vec();
    let mut faces = 0;
    for k in 0..4 {
        let neighbour = support.neighbours(start)[k];
        if neighbour == u32::MAX {
            continue;
        }
        let weights = (0..4)
            .filter(|&j| j != k)
            .map(|j| (corners[j], 1.0 / 3.0))
            .collect();
        add(weights, vec![start, neighbour as usize]);
        faces += 1;
    }
    assert!(faces > 0, "the start element has no neighbour");

    // The edges of the element: all elements that hold the 2 end nodes.
    let mut edges = 0;
    for a in 0..4 {
        for b in (a + 1)..4 {
            let sharing: Vec<usize> = (0..support.n_elements())
                .filter(|&e| {
                    let nodes = &support.element(e)[..4];
                    nodes.contains(&corners[a]) && nodes.contains(&corners[b])
                })
                .collect();
            assert!(sharing.len() >= 2, "edge {a} {b} has 1 element");
            add(vec![(corners[a], 0.5), (corners[b], 0.5)], sharing);
            edges += 1;
        }
    }
    assert_eq!(edges, 6);

    let found = engine
        .evaluate_fault_frame("fault", 0, &points)
        .expect("frame values");
    let low = field.values.iter().copied().fold(f64::INFINITY, f64::min);
    let high = field
        .values
        .iter()
        .copied()
        .fold(f64::NEG_INFINITY, f64::max);
    let tolerance = 1e-9 * (high - low).max(1.0);
    for (i, (f, wanted)) in found.iter().zip(&expected).enumerate() {
        assert!(
            wanted.iter().any(|w| (f - w).abs() <= tolerance),
            "point {i}: value {f} is none of the element values {wanted:?}"
        );
    }
    found
}

#[test]
fn s4_values_on_a_shared_face_and_edge_come_from_a_sharing_element() {
    let one = shared_values(1);
    let four = shared_values(4);
    assert_same(&one, &four);
}

/// The text of a fault with no data of coordinate 1 or 2, no trace and no settings, and the
/// method `method`.
fn bare_fault(method: &str) -> String {
    json!({
        "kind": "fault",
        "name": "a",
        "displacement": THROW,
        "settings": {"interpolatortype": method},
        "data_source": {
            "kind": "inline",
            "dataframe": {
                "columns": ["X", "Y", "Z", "val", "nx", "ny", "nz", "coord"],
                "data": [
                    [500.0, 500.0, 500.0, 0.0, null, null, null, 0],
                    [500.0, 500.0, 500.0, null, 1.0, 0.0, 0.0, 0],
                ],
            },
        },
    })
    .to_string()
}

#[test]
fn s4_a_mesh_fault_with_no_coordinate_2_data_has_frame_2_zero() {
    for method in ["PLI", "P2"] {
        let engine = built(&recipe_text_raw(&[bare_fault(method)]));
        let points = [500.0, 500.0, 500.0, 300.0, 400.0, 600.0];
        let frame = engine
            .evaluate_fault_frame("a", 2, &points)
            .expect("frame 2");
        for v in frame {
            assert!(v.abs() < 1e-6, "{method}: frame 2 is {v}");
        }
    }
}

#[test]
fn s4_the_raw_data_fallback_of_a_mesh_fault_gives_a_warning() {
    for method in ["PLI", "P2"] {
        let engine = built(&recipe_text_raw(&[bare_fault(method)]));
        let instructions = engine.fault_instructions("a").expect("instructions");
        let text = "fault a: no trace length and no major axis";
        assert!(
            instructions.warnings.iter().any(|w| w.contains(text)),
            "{method}: {:?}",
            instructions.warnings
        );
    }
}

#[test]
fn s4_a_point_outside_the_mesh_has_displacement_0() {
    let engine = case_built("an_fault_throw", "PLI", 1);
    let d = engine
        .evaluate_fault_displacement("fault", &[1.0e6, 1.0e6, 1.0e6])
        .expect("displacement");
    assert_eq!(d, vec![0.0]);
}

#[test]
fn s4_the_instructions_of_a_mesh_fault_run_no_solve() {
    for method in ["PLI", "P2"] {
        let (text, folder) = case_text("an_fault_throw", method);
        let opts = LoadOptions {
            solved_fields: false,
            threads: 1,
        };
        let engine =
            Model::from_recipe_str(&text, true, Some(&folder), Arc::new(PanicFactory), opts)
                .unwrap_or_else(|e| panic!("{method}: engine: {e}"));
        let instructions = engine
            .fault_instructions("fault")
            .unwrap_or_else(|e| panic!("{method}: instructions: {e}"));
        assert_eq!(instructions.jobs.len(), 3, "{method}");
    }
}
