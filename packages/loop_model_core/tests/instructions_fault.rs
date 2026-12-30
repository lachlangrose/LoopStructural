//! Tests of the fault instructions that the `Model` makes from a recipe (spec 019).

#![cfg(feature = "recipe")]

pub mod common;

use loop_common_core::error::CoreError;
use loop_common_core::factory::{MethodFactory, SupportSpec};
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::interpolator::{Interpolator, SettingValue};
use loop_common_core::mesh::{Order, TetraSupport};
use loop_common_core::transform::RigidTransform;
use loop_model_core::FaultInstructions;
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::fault::Profile1;
use loop_model_core::mesh::search::Search;
use loop_model_core::model::build::{Job, Reference};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A factory that panics. The instructions must not call it (FR-004).
struct PanicFactory;

impl MethodFactory for PanicFactory {
    fn create(&self, method: &str, _: &SupportSpec) -> Result<Box<dyn Interpolator>, CoreError> {
        panic!("the instructions called the method factory for {method}");
    }
}

/// Return the value of a setting of the job.
fn setting<'a>(job: &'a Job, name: &str) -> Option<&'a SettingValue> {
    job.inputs
        .settings
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, v)| v)
}

/// Read a reference file of `tests/data/instructions` (made by
/// `tests/native/make_instruction_fixtures.py`).
fn reference(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data/instructions")
        .join(format!("{name}.json"));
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

/// Return the items of a list of a reference file.
fn list(v: &Value) -> &[Value] {
    v.as_array().expect("list")
}

/// Compare numbers within `1e-12 * max(1, |x|)`. NaN equals NaN. The message gives only
/// the first difference, because the tables are large.
#[track_caller]
fn same_numbers(label: &str, actual: &[f64], expected: &[f64]) {
    assert_eq!(actual.len(), expected.len(), "{label}: length");
    for (i, (&a, &e)) in actual.iter().zip(expected).enumerate() {
        let equal = a == e || (a.is_nan() && e.is_nan());
        assert!(
            equal || (a - e).abs() <= 1e-12 * e.abs().max(1.0),
            "{label}[{i}]: {a} is not {e}"
        );
    }
}

/// Compare numbers with a list of a reference file.
#[track_caller]
fn same_list(label: &str, actual: &[f64], expected: &Value) {
    let expected: Vec<f64> = list(expected).iter().map(number).collect();
    same_numbers(label, actual, &expected);
}

/// Compare row indices with a list of a reference file.
#[track_caller]
fn same_rows(label: &str, actual: &[usize], expected: &Value) {
    let expected: Vec<usize> = list(expected)
        .iter()
        .map(|v| v.as_u64().expect("row index") as usize)
        .collect();
    assert_eq!(actual.len(), expected.len(), "{label}: number of rows");
    for (i, (a, e)) in actual.iter().zip(&expected).enumerate() {
        assert_eq!(a, e, "{label}[{i}]");
    }
}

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

/// Check that a mesh job has the placeholder grid of Python, the tetrahedra of the grid
/// `(origin, step, cells)`, the cell search and the faces of the mesh.
fn check_mesh(job: &Job, order: Order, origin: [f64; 3], step: [f64; 3], cells: [usize; 3]) {
    assert_eq!(job.grid.origin, [0.0; 3]);
    assert_eq!(job.grid.nsteps, [2; 3]);
    assert_eq!(job.grid.step_vector, [1.0; 3]);
    let mesh = job.mesh.as_ref().expect("mesh job");
    assert!(mesh.fold.is_none());
    assert_eq!(mesh.support.order(), order);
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
    let expected = TetraSupport::from_grid(&grid, order, job.frame).expect("expected mesh");
    assert_eq!(mesh.support.n_nodes(), expected.n_nodes());
    assert_eq!(mesh.support.n_elements(), expected.n_elements());
    for e in 0..expected.n_elements() {
        assert_eq!(mesh.support.element(e), expected.element(e), "element {e}");
    }
    same_numbers(
        "mesh nodes",
        mesh.support.nodes().as_flattened(),
        expected.nodes().as_flattened(),
    );

    let faces = mesh.extra.faces.as_ref().expect("faces");
    let own = mesh.support.faces();
    assert_eq!(faces.pairs, own.pairs);
    assert_eq!(faces.nodes, own.nodes);
    assert_eq!(faces.normals, own.normals);
    assert_eq!(mesh.check(), Ok(()));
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
            check_mesh(job, Order::P1, origin, step, cells);
            let faces = job.mesh.as_ref().and_then(|m| m.extra.faces.as_ref());
            assert!(faces.is_some_and(|f| f.quadrature.is_none()));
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
    let tables = [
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
    same_numbers(
        "ridge_factor",
        &[i.ridge_factor.expect("ridge_factor")],
        &[number(&expected["ridge_factor"])],
    );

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

/// Return the folder of the recipe of `case` and the reference file `case__fault`.
fn recipe_of(case: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/model_golden/cases")
        .join(case)
        .join("recipe.yaml")
}

/// Return the version 3 recipe of the golden case `case`. The tests run in parallel and
/// convert one at a time.
fn v3_recipe_of(case: &str) -> PathBuf {
    static CONVERT: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = CONVERT.lock().unwrap_or_else(|e| e.into_inner());
    common::v3::v3_recipe(&recipe_of(case))
}

/// Load the engine of a golden recipe. No solve is possible, because the factory panics.
fn engine_of(case: &str) -> Model {
    let opts = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    Model::from_recipe_file(&v3_recipe_of(case), Arc::new(PanicFactory), opts)
        .unwrap_or_else(|e| panic!("{case}: {e}"))
}

/// Return the instructions of the fault `fault` of the golden case `case`.
/// A fault with splays needs its main fault built. Such a fault loads the solved fields.
fn instructions_of(case: &str, fault: &str) -> FaultInstructions {
    let plain = engine_of(case);
    let features = plain.recipe().model.features.clone().unwrap_or_default();
    let has_splays = features.iter().any(|f| match f {
        Feature::Fault(e) => f.name() == fault && e.splays.iter().flatten().next().is_some(),
        _ => false,
    });
    if !has_splays {
        return plain
            .fault_instructions(fault)
            .unwrap_or_else(|e| panic!("{case}__{fault}: {e}"));
    }
    drop(plain);
    let folder = CaseFolder::new(case, fault);
    let engine = faulted_engine(&folder);
    engine
        .fault_instructions(fault)
        .unwrap_or_else(|e| panic!("{case}__{fault}: {e}"))
}

/// Compare an optional axis length. A null is `None`.
fn same_axis(label: &str, actual: Option<f64>, expected: &Value) {
    match actual {
        None => assert!(expected.is_null(), "{label}: expected {expected}"),
        Some(a) => same_numbers(label, &[a], &[number(expected)]),
    }
}

/// Compare a profile function with its reference description.
#[track_caller]
fn same_profile1(label: &str, actual: &Profile1, expected: &Value) {
    let kind = expected["kind"].as_str().expect("kind");
    match (actual, kind) {
        (Profile1::Ones, "ones")
        | (Profile1::Zeros, "zeros")
        | (Profile1::SmoothPeak, "smooth_peak") => {}
        (Profile1::Composite { positive, negative }, "composite") => {
            same_profile1(
                &format!("{label}.positive"),
                positive,
                &expected["positive"],
            );
            same_profile1(
                &format!("{label}.negative"),
                negative,
                &expected["negative"],
            );
        }
        (
            Profile1::Cubic {
                w,
                lim,
                min,
                max,
                value_points,
            },
            "cubic",
        ) => {
            same_list(&format!("{label}.w"), w, &expected["w"]);
            same_list(&format!("{label}.lim"), lim, &expected["lim"]);
            same_numbers(
                &format!("{label}.limits"),
                &[*min, *max],
                &[number(&expected["min"]), number(&expected["max"])],
            );
            let points: Vec<f64> = value_points.iter().flat_map(|p| [p.0, p.1]).collect();
            let wanted: Vec<f64> = list(&expected["value_points"])
                .iter()
                .flat_map(|p| list(p).iter().map(number))
                .collect();
            same_numbers(&format!("{label}.value_points"), &points, &wanted);
        }
        (other, _) => panic!("{label}: {other:?} is not {kind}"),
    }
}

/// Compare the geometry, the shell, the jobs and the solve order with a reference file.
/// The cuts are not compared here.
fn same_fault(instructions: &FaultInstructions, expected: &Value, only_support: bool) {
    let jobs = &instructions.jobs;
    let expected_jobs = list(&expected["jobs"]);
    assert_eq!(expected_jobs.len(), 3);
    if only_support {
        for (job, e) in jobs.iter().zip(expected_jobs) {
            same_support(job, e);
        }
        return;
    }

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

    let shell = &instructions.shell;
    same_numbers(
        "displacement",
        &[shell.displacement],
        &[number(&expected["displacement"])],
    );
    assert_eq!(
        Some(shell.steps as u64),
        expected["steps"].as_u64(),
        "steps"
    );
    let p = &expected["profile"];
    same_numbers(
        "profile scale",
        &[shell.profile.scale],
        &[number(&p["scale"])],
    );
    same_profile1("gx", &shell.profile.gx, &p["gx"]);
    same_profile1("gy", &shell.profile.gy, &p["gy"]);
    same_profile1("gz", &shell.profile.gz, &p["gz"]);

    for (i, (job, e)) in jobs.iter().zip(expected_jobs).enumerate() {
        let name = format!("job {i}");
        let method = if job.mesh.is_none() { "fdi" } else { "pli" };
        assert_eq!(Some(method), e["method"].as_str(), "{name}");
        same_support(job, e);
        same_data(job, &e["data"]);
        same_inputs(job, e);
        let wanted = list(&e["orthogonal"]);
        assert_eq!(job.orthogonal.len(), wanted.len(), "{name}: orthogonal");
        for (o, w) in job.orthogonal.iter().zip(wanted) {
            let coordinate = w["coordinate"].as_u64().expect("coordinate") as usize;
            match o.reference {
                Reference::FaultMember {
                    coordinate: actual, ..
                } => assert_eq!(actual, coordinate, "{name}: coordinate"),
                other => panic!("{name}: reference {other:?}"),
            }
            let points: Vec<f64> = list(&w["points"])
                .iter()
                .flat_map(|p| list(p).iter().map(number))
                .collect();
            same_numbers(&format!("{name} points"), &o.points, &points);
            same_numbers(
                &format!("{name} weight and scale"),
                &[o.weight, o.scale],
                &[number(&w["weight"]), number(&w["scale"])],
            );
        }
    }

    // The solve order from the references: the coordinate of each job that another job reads.
    let order: Vec<usize> = list(&expected["order"])
        .iter()
        .map(|v| v.as_u64().expect("order") as usize)
        .collect();
    assert_eq!(order, [0, 2, 1], "order of the reference file");
    let mut actual: Vec<usize> = vec![0];
    for coordinate in [2, 1] {
        let reads: Vec<usize> = jobs[coordinate]
            .orthogonal
            .iter()
            .filter_map(|o| match o.reference {
                Reference::FaultMember { coordinate, .. } => Some(coordinate),
                _ => None,
            })
            .collect();
        assert!(
            reads.iter().all(|c| actual.contains(c)),
            "coordinate {coordinate} reads {reads:?} before they are solved"
        );
        actual.push(coordinate);
    }
    assert_eq!(actual, order);
    assert!(jobs[0].orthogonal.is_empty());
}

/// Compare the fault `fault` of the golden case `case` with the Python jobs (SC-001).
fn golden(case: &str, fault: &str, only_support: bool) {
    let expected = reference(&format!("{case}__{fault}"));
    assert_eq!(expected["feature"].as_str(), Some(fault));
    // The faults of these cases have no normal rows, so the Python builder adds the
    // fallback normal row (spec 019 FR-002 difference 2).
    let wanted_fallback = matches!(
        case,
        "ex_advanced_1_map_with_faults" | "ex_fault_2_fault_network"
    );
    assert_eq!(
        expected["scaled_fallback_row"].as_bool(),
        Some(wanted_fallback),
        "{case}__{fault}: scaled_fallback_row"
    );
    let instructions = instructions_of(case, fault);
    same_fault(&instructions, &expected, only_support);
}

/// Make a test of the supports and a test of all the instructions for each golden fault.
macro_rules! golden_faults {
    ($($support:ident, $all:ident: $case:literal, $fault:literal;)*) => {$(
        #[test]
        fn $support() {
            golden($case, $fault, true);
        }

        #[test]
        fn $all() {
            golden($case, $fault, false);
        }
    )*};
}

golden_faults! {
    golden_support_an_fault_throw, golden_an_fault_throw: "an_fault_throw", "fault";
    golden_support_an_fault_tip, golden_an_fault_tip: "an_fault_tip", "fault";
    golden_support_ex_fault_1_fault_only, golden_ex_fault_1_fault_only: "ex_fault_1_fault_only", "fault";
    golden_support_ex_fault_1_faulted_intrusion, golden_ex_fault_1_faulted_intrusion: "ex_fault_1_faulted_intrusion", "fault";
    golden_support_ex_fault_3_default_displacement, golden_ex_fault_3_default_displacement: "ex_fault_3_default_displacement", "fault";
    golden_support_ex_fault_3_drag_displacement, golden_ex_fault_3_drag_displacement: "ex_fault_3_drag_displacement", "fault";
    golden_support_ex_fault_4_minor_axis_3, golden_ex_fault_4_minor_axis_3: "ex_fault_4_minor_axis_3", "fault";
    golden_support_ex_fault_4_minor_axis_6, golden_ex_fault_4_minor_axis_6: "ex_fault_4_minor_axis_6", "fault";
    golden_support_ex_fault_2_fault_1, golden_ex_fault_2_fault_1: "ex_fault_2_fault_network", "fault_1";
    golden_support_ex_fault_2_fault_2, golden_ex_fault_2_fault_2: "ex_fault_2_fault_network", "fault_2";
    golden_support_an_fault_splay_fault_a, golden_an_fault_splay_fault_a: "an_fault_splay", "fault_a";
    golden_support_an_fault_splay_fault_b, golden_an_fault_splay_fault_b: "an_fault_splay", "fault_b";
    golden_support_ex_advanced_1_fault_2997, golden_ex_advanced_1_fault_2997: "ex_advanced_1_map_with_faults", "Fault_2997";
    golden_support_ex_advanced_1_fault_3496, golden_ex_advanced_1_fault_3496: "ex_advanced_1_map_with_faults", "Fault_3496";
    golden_support_ex_advanced_1_fault_3498, golden_ex_advanced_1_fault_3498: "ex_advanced_1_map_with_faults", "Fault_3498";
    golden_support_ex_advanced_1_fault_7439, golden_ex_advanced_1_fault_7439: "ex_advanced_1_map_with_faults", "Fault_7439";
    golden_support_ex_advanced_1_fault_12647, golden_ex_advanced_1_fault_12647: "ex_advanced_1_map_with_faults", "Fault_12647";
    golden_support_ex_advanced_1_fault_12658, golden_ex_advanced_1_fault_12658: "ex_advanced_1_map_with_faults", "Fault_12658";
    golden_support_ex_basic_6_unconformities_and_faults, golden_ex_basic_6_unconformities_and_faults: "ex_basic_6_unconformities_and_faults", "fault";
    golden_support_ex_basic_7_a, golden_ex_basic_7_a: "ex_basic_7_fault_parameters_a", "fault";
    golden_support_ex_basic_7_b, golden_ex_basic_7_b: "ex_basic_7_fault_parameters_b", "fault";
    golden_support_ex_basic_7_c, golden_ex_basic_7_c: "ex_basic_7_fault_parameters_c", "fault";
    golden_support_ex_basic_7_d, golden_ex_basic_7_d: "ex_basic_7_fault_parameters_d", "fault";
}

/// The cubic profile of the drag displacement case has the 81 values of Python (SC-009).
#[test]
fn cubic_profile_values() {
    let expected = reference("ex_fault_3_drag_displacement__profile");
    let instructions = instructions_of("ex_fault_3_drag_displacement", "fault");
    let displacement = number(&expected["displacement"]);
    assert_eq!(instructions.shell.displacement, displacement);
    let (gx, values) = (list(&expected["gx"]), list(&expected["values"]));
    assert_eq!(gx.len(), 81);
    assert_eq!(values.len(), 81);
    for (i, (x, v)) in gx.iter().zip(values).enumerate() {
        let actual = instructions.shell.profile.eval(number(x), 0.0, 0.0) * displacement;
        let wanted = number(v);
        assert!(
            (actual - wanted).abs() <= 1e-8 * displacement.abs(),
            "value {i} at gx {x}: {actual} is not {wanted}"
        );
    }
}

// ---------------------------------------------------------------------------------------
// Rules: settings errors, listed differences, anisotropy, geometry updates and the
// fallback (spec 019, FR-002, FR-003, FR-005, FR-009, SC-004). Each test name starts with
// `rules_`.
// ---------------------------------------------------------------------------------------

use loop_model_core::ModelError;
use loop_model_core::model::build::Orthogonal;
use serde_json::json;

/// The columns of the inline data of the recipes that these tests make.
const COLUMNS: [&str; 9] = [
    "X",
    "Y",
    "Z",
    "val",
    "vx",
    "vy",
    "vz",
    "coord",
    "feature_name",
];

/// The message of the stub. A test must not pass because of it.
const STUB: &str = "the fault instructions are not built yet";

/// Return the recipe of the update fixture. It has a box of 10, explicit geometry items
/// (minor axis 4, centre 5 5 4) and anisotropy 0.
fn base_recipe() -> Value {
    reference("ex_fault_4_minor_axis_3__updates")["recipe"].clone()
}

/// Return the entry of the fault of a recipe.
fn fault_entry(recipe: &mut Value) -> &mut Value {
    recipe["model"]["features"]
        .as_array_mut()
        .expect("features")
        .iter_mut()
        .find(|f| f["kind"] == "fault")
        .expect("fault entry")
}

/// Set a setting of the fault.
fn set_setting(recipe: &mut Value, key: &str, value: Value) {
    fault_entry(recipe)["settings"][key] = value;
}

/// Remove settings of the fault.
fn remove_settings(recipe: &mut Value, keys: &[&str]) {
    let settings = fault_entry(recipe)["settings"]
        .as_object_mut()
        .expect("settings");
    for key in keys {
        settings.remove(*key);
    }
}

/// Set the geometry updates of the fault.
fn set_updates(recipe: &mut Value, updates: Value) {
    fault_entry(recipe)["geometry_updates"] = updates;
}

/// A data row of the fault. `val` is the value; `normal` and `coord` can be absent.
fn fault_row(p: [f64; 3], val: f64, normal: Option<[f64; 3]>, coord: Option<f64>) -> Value {
    let n = |k: usize| normal.map_or(Value::Null, |v| json!(v[k]));
    json!([
        p[0],
        p[1],
        p[2],
        val,
        n(0),
        n(1),
        n(2),
        coord.map_or(Value::Null, |c| json!(c)),
        "fault"
    ])
}

/// Replace the data of the recipe by the rows of the fault and 1 row of the foliation.
fn set_rows(recipe: &mut Value, rows: &[Value]) {
    let mut data = rows.to_vec();
    data.push(json!([8, 5, 5, 0, 0, 0, 1, null, "strati"]));
    recipe["model"]["data_source"] = json!({
        "kind": "inline",
        "dataframe": {"columns": COLUMNS, "data": data},
    });
}

/// Give the fault another name in the entries, in the foliation and in the data.
fn rename_fault(recipe: &mut Value, name: &str) {
    for feature in recipe["model"]["features"]
        .as_array_mut()
        .expect("features")
    {
        if feature["name"] == "fault" {
            feature["name"] = json!(name);
        }
        if let Some(faults) = feature["faults"].as_array_mut() {
            for f in faults.iter_mut().filter(|f| *f == "fault") {
                *f = json!(name);
            }
        }
    }
    let frame = &mut recipe["model"]["data_source"]["dataframe"];
    let column = frame["columns"]
        .as_array()
        .and_then(|c| c.iter().position(|n| n == "feature_name"))
        .expect("feature_name column");
    for row in frame["data"].as_array_mut().expect("data") {
        if row[column] == "fault" {
            row[column] = json!(name);
        }
    }
}

/// Convert a version 2 recipe (JSON) to version 3 and load it. The factory panics.
///
/// The converter writes the recipe and its model table into a new temporary folder. The load
/// reads all data, so the folder is removed after the load.
fn v3_engine(recipe: &Value) -> Result<Model, ModelError> {
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let count = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let folder = std::env::temp_dir().join(format!("loop_ifault_{}_{count}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    let mut converted =
        common::v3::convert::convert(&recipe.to_string(), true, None).map_err(|reason| {
            ModelError::Recipe {
                path: "conversion to version 3".to_string(),
                reason: reason.to_string(),
            }
        })?;
    converted.recipe.model.frame_model = Some(loop_model_core::recipe::FrameModel::Scalar);
    let path = folder.join("recipe.json");
    common::v3::convert::write(&converted, &path).expect("write the version 3 recipe");
    let opts = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    let engine = Model::from_recipe_file(&path, Arc::new(PanicFactory), opts);
    let _ = std::fs::remove_dir_all(&folder);
    engine
}

/// Return the result of the instructions of the fault `fault` of a version 2 recipe. The
/// factory panics.
fn fault_result(recipe: &Value, fault: &str) -> Result<FaultInstructions, ModelError> {
    v3_engine(recipe)?.fault_instructions(fault)
}

/// Return the instructions of the fault "fault" of a recipe.
fn built(recipe: &Value) -> FaultInstructions {
    fault_result(recipe, "fault").unwrap_or_else(|e| panic!("fault instructions: {e}"))
}

/// Check for an `Instructions` error of the fault `fault` and return its reason.
fn failure(recipe: &Value, fault: &str) -> String {
    match fault_result(recipe, fault) {
        Err(ModelError::Instructions { feature, reason }) => {
            assert_eq!(feature, fault, "{reason}");
            assert_ne!(reason, STUB, "the stub is not a reason");
            reason
        }
        Err(other) => panic!("not an instructions error: {other}"),
        Ok(_) => panic!("the instructions did not fail"),
    }
}

/// True if a warning has the text.
fn has_warning(instructions: &FaultInstructions, text: &str) -> bool {
    instructions.warnings.iter().any(|w| w.contains(text))
}

/// Return the entries of the job 0 with a constant direction.
fn directions(instructions: &FaultInstructions) -> Vec<([f64; 3], &Orthogonal)> {
    instructions.jobs[0]
        .orthogonal
        .iter()
        .filter_map(|o| match o.reference {
            Reference::Direction(d) => Some((d, o)),
            _ => None,
        })
        .collect()
}

/// The recipe of the anisotropy fixture (trace weight 1.0, dip weight 0.5).
fn anisotropy_recipe() -> Value {
    reference("an_fault_throw__anisotropy")["recipe"].clone()
}

// ---- errors that name the setting ----

#[test]
fn rules_fault_method_p2fold_gives_an_error_with_the_fault_and_the_method() {
    let mut recipe = base_recipe();
    set_setting(&mut recipe, "interpolatortype", json!("P2Fold"));
    let text = failure(&recipe, "fault");
    for part in ["fault", "P2Fold"] {
        assert!(text.contains(part), "P2Fold: {part} is not in {text}");
    }
}

/// A fault with the method PLI or P2 gives 3 mesh jobs. The P2 jobs have P2 supports.
#[test]
fn rules_fault_method_pli_and_p2_give_mesh_jobs() {
    for method in ["PLI", "P2"] {
        let mut recipe = base_recipe();
        set_setting(&mut recipe, "interpolatortype", json!(method));
        let instructions = built(&recipe);
        assert_eq!(instructions.jobs.len(), 3, "{method}: number of jobs");
        for (i, job) in instructions.jobs.iter().enumerate() {
            let mesh = job
                .mesh
                .as_ref()
                .unwrap_or_else(|| panic!("{method}: job {i}"));
            if method == "P2" {
                assert_eq!(mesh.support.order(), Order::P2, "{method}: job {i}");
            }
        }
    }
}

#[test]
fn rules_fault_position_tolerance_gives_an_error_with_the_name() {
    let mut as_setting = base_recipe();
    set_setting(&mut as_setting, "position_tolerance", json!(1.0));
    let text = failure(&as_setting, "fault");
    assert!(text.contains("position_tolerance"), "{text}");

    let mut as_model = base_recipe();
    as_model["model"]["position_tolerance"] = json!(1.0);
    let text = failure(&as_model, "fault");
    assert!(text.contains("position_tolerance"), "{text}");
}

#[test]
fn rules_fault_orthogonal_sample_rule_gives_an_error_with_the_name() {
    for rule in ["centroid", "gauss4"] {
        let mut recipe = base_recipe();
        set_setting(&mut recipe, "orthogonal_sample_rule", json!(rule));
        let text = failure(&recipe, "fault");
        assert!(text.contains("orthogonal_sample_rule"), "{rule}: {text}");
    }
}

#[test]
fn rules_fault_cubic_profile_with_fewer_than_3_constraints_gives_an_error() {
    let mut recipe = base_recipe();
    fault_entry(&mut recipe)["profile"] = json!({
        "type": "displacement",
        "gx": {
            "type": "composite",
            "negative": {
                "type": "cubic",
                "constraints": [
                    {"type": "value", "x": 0.0, "y": -1.0},
                    {"type": "gradient", "x": 0.0, "y": 0.0},
                ],
                "lim": [-1, 1],
                "max": 999999,
                "min": -1,
            },
            "positive": {"type": "ones"},
        },
        "gy": {"type": "ones"},
        "gz": {"type": "ones"},
        "scale": 0.5,
    });
    // The error can come from the load or from the instructions.
    match fault_result(&recipe, "fault") {
        Err(ModelError::Instructions { reason, .. }) => {
            assert_ne!(reason, STUB, "the stub is not a reason");
            let text = reason.to_lowercase();
            assert!(
                text.contains("constraint") || text.contains("underdetermined"),
                "{reason}"
            );
        }
        other => panic!("not an instructions error: {:?}", other.map(|_| ())),
    }
}

#[test]
fn rules_fault_instructions_do_not_call_the_method_factory() {
    // `PanicFactory` stops the test if the engine calls it.
    let instructions = built(&base_recipe());
    assert_eq!(instructions.jobs.len(), 3);
}

// ---- anisotropy ----

#[test]
fn rules_fault_anisotropy_entries_equal_the_reference() {
    let expected = reference("an_fault_throw__anisotropy");
    let instructions = built(&anisotropy_recipe());
    let entries = directions(&instructions);
    let wanted = list(&expected["anisotropy"]);
    assert_eq!(entries.len(), wanted.len(), "number of entries");
    assert_eq!(
        instructions.jobs[0].orthogonal.len(),
        entries.len(),
        "job 0 has only direction entries"
    );
    let grid = &instructions.jobs[0].grid;
    let cells: usize = grid.nsteps.iter().map(|n| n - 1).product();
    for ((direction, o), w) in entries.iter().zip(wanted) {
        let name = w["name"].as_str().expect("name");
        same_list(&format!("{name} direction"), direction, &w["direction"]);
        same_numbers(
            &format!("{name} weight and scale"),
            &[o.weight, o.scale],
            &[number(&w["weight"]), number(&w["scale"])],
        );
        // Step 1: the points are all the cell centres of the support.
        assert_eq!(w["step"].as_u64(), Some(1), "{name}: step");
        assert_eq!(o.points.len(), 3 * cells, "{name}: points");
    }
}

#[test]
fn rules_fault_anisotropy_weight_0_gives_no_entry() {
    let mut recipe = anisotropy_recipe();
    set_setting(&mut recipe, "fault_trace_anisotropy", json!(0.0));
    let instructions = built(&recipe);
    let entries = directions(&instructions);
    assert_eq!(entries.len(), 1, "only the dip entry");
    assert_eq!(entries[0].1.weight, 0.5);

    set_setting(&mut recipe, "fault_dip_anisotropy", json!(0.0));
    assert!(directions(&built(&recipe)).is_empty());
}

#[test]
fn rules_fault_anisotropy_default_is_0_also_after_a_geometry_update() {
    let mut recipe = base_recipe();
    remove_settings(
        &mut recipe,
        &["fault_trace_anisotropy", "fault_dip_anisotropy"],
    );
    assert!(directions(&built(&recipe)).is_empty(), "no update");
    set_updates(&mut recipe, json!([{"fault_minor_axis": 3.0}]));
    assert!(directions(&built(&recipe)).is_empty(), "after an update");
}

#[test]
fn rules_fault_anisotropy_of_the_recipe_stays_after_an_update() {
    let before = built(&anisotropy_recipe());
    let mut recipe = anisotropy_recipe();
    set_updates(&mut recipe, json!([{"fault_minor_axis": 500.0}]));
    let after = built(&recipe);
    let (before, after) = (directions(&before), directions(&after));
    assert_eq!(after.len(), 2);
    for ((d_before, o_before), (d_after, o_after)) in before.iter().zip(&after) {
        same_numbers("direction", d_after, d_before);
        assert_eq!(o_after.weight, o_before.weight);
    }
    assert_eq!([after[0].1.weight, after[1].1.weight], [1.0, 0.5]);
}

// ---- geometry updates ----

#[test]
fn rules_fault_geometry_updates_equal_the_reference() {
    let expected = reference("ex_fault_4_minor_axis_3__updates");
    // The explicit recipe of the reference.
    same_fault(&built(&expected["recipe"]), &expected, false);

    // The recipe with the old items and the 2 updates.
    let mut recipe = base_recipe();
    set_setting(&mut recipe, "minor_axis", json!(3.0));
    remove_settings(&mut recipe, &["fault_center"]);
    set_updates(&mut recipe, expected["updates"].clone());
    same_fault(&built(&recipe), &expected, false);
}

#[test]
fn rules_fault_two_updates_of_one_item_the_last_wins() {
    let mut recipe = base_recipe();
    set_updates(
        &mut recipe,
        json!([{"fault_minor_axis": 3.0}, {"fault_minor_axis": 4.0}]),
    );
    let last_4 = built(&recipe);
    assert_eq!(last_4.geometry.minor_axis, Some(4.0));
    set_updates(
        &mut recipe,
        json!([{"fault_minor_axis": 4.0}, {"fault_minor_axis": 3.0}]),
    );
    assert_eq!(built(&recipe).geometry.minor_axis, Some(3.0));
}

#[test]
fn rules_fault_an_update_changes_only_the_items_that_it_names() {
    let plain = built(&base_recipe());
    let mut recipe = base_recipe();
    set_updates(&mut recipe, json!([{"fault_major_axis": 12.0}]));
    let updated = built(&recipe);
    assert_eq!(updated.geometry.major_axis, Some(12.0));
    assert_eq!(updated.geometry.minor_axis, plain.geometry.minor_axis);
    same_numbers("center", &updated.geometry.center, &plain.geometry.center);
    same_numbers("normal", &updated.geometry.normal, &plain.geometry.normal);
    same_numbers("slip", &updated.geometry.slip, &plain.geometry.slip);
}

#[test]
fn rules_fault_the_support_does_not_accumulate_over_updates() {
    let mut one = base_recipe();
    set_updates(&mut one, json!([{"fault_centre": [5.0, 5.0, 4.0]}]));
    let mut two = base_recipe();
    set_updates(
        &mut two,
        json!([{"fault_centre": [2.0, 2.0, 2.0]}, {"fault_centre": [5.0, 5.0, 4.0]}]),
    );
    let (one, two) = (built(&one), built(&two));
    for (a, b) in one.jobs.iter().zip(&two.jobs) {
        same_numbers("origin", &a.grid.origin, &b.grid.origin);
        same_numbers("step", &a.grid.step_vector, &b.grid.step_vector);
        assert_eq!(a.grid.nsteps, b.grid.nsteps);
    }
}

#[test]
fn rules_fault_the_strike_vector_update_has_no_effect_and_gives_a_warning() {
    let mut plain = base_recipe();
    rename_fault(&mut plain, "ridge");
    let plain = fault_result(&plain, "ridge").expect("plain");

    let mut recipe = base_recipe();
    set_updates(
        &mut recipe,
        json!([{"fault_strike_vector": [0.0, 1.0, 0.0]}]),
    );
    rename_fault(&mut recipe, "ridge");
    let updated = fault_result(&recipe, "ridge").expect("updated");

    same_numbers("strike", &updated.geometry.strike, &plain.geometry.strike);
    same_numbers("normal", &updated.geometry.normal, &plain.geometry.normal);
    same_numbers("slip", &updated.geometry.slip, &plain.geometry.slip);
    assert!(
        updated
            .warnings
            .iter()
            .any(|w| w.contains("ridge") && w.contains("fault_strike_vector")),
        "{:?}",
        updated.warnings
    );
    assert!(plain.warnings.is_empty(), "{:?}", plain.warnings);
}

// ---- the sign of a computed normal ----

#[test]
fn rules_fault_computed_normal_has_a_positive_largest_component() {
    let cases = [
        [-0.6, 0.0, 0.8],
        [0.3, 0.4, -0.866_025_403_784_438_6],
        [0.8, 0.1, -0.5],
    ];
    for n in cases {
        let norm = n.iter().map(|c| c * c).sum::<f64>().sqrt();
        let n = n.map(|c| c / norm);
        // The plane through the centre, with 2 orthonormal vectors.
        let cross = |a: [f64; 3], b: [f64; 3]| {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        };
        let u = cross(n, [0.0, 0.0, 1.0]);
        let len = u.iter().map(|c| c * c).sum::<f64>().sqrt();
        let u = u.map(|c| c / len);
        let v = cross(n, u);
        let centre = [5.0, 5.0, 5.0];
        let mut rows = vec![];
        for a in [-3.0, 0.0, 3.0] {
            for b in [-3.0, 0.0, 3.0] {
                let p = std::array::from_fn(|k| centre[k] + a * u[k] + b * v[k]);
                rows.push(fault_row(p, 0.0, None, Some(0.0)));
            }
        }
        let mut recipe = base_recipe();
        remove_settings(
            &mut recipe,
            &["fault_center", "fault_normal_vector", "fault_slip_vector"],
        );
        set_rows(&mut recipe, &rows);
        let instructions = built(&recipe);

        let largest = (0..3)
            .max_by(|&i, &j| n[i].abs().total_cmp(&n[j].abs()))
            .expect("component");
        let sign = n[largest].signum();
        let wanted = n.map(|c| c * sign);
        let normal = &instructions.geometry.normal;
        assert!(normal[largest] > 0.0, "{n:?}: {normal:?}");
        for k in 0..3 {
            assert!((normal[k] - wanted[k]).abs() < 1e-8, "{n:?}: {normal:?}");
        }
    }
}

// ---- the fallback and the coordinates with no data ----

/// The recipe of a fault with 1 normal row, no trace and no major axis.
fn fallback_recipe() -> Value {
    let mut recipe = base_recipe();
    remove_settings(
        &mut recipe,
        &[
            "fault_center",
            "fault_normal_vector",
            "fault_slip_vector",
            "major_axis",
            "minor_axis",
            "intermediate_axis",
        ],
    );
    let h = std::f64::consts::FRAC_1_SQRT_2;
    let row = fault_row([5.0, 5.0, 5.0], 0.0, Some([h, 0.0, h]), Some(0.0));
    set_rows(&mut recipe, &[row]);
    recipe
}

/// The length of the vector of row `i` of a normal table.
fn normal_length(job: &Job, i: usize) -> f64 {
    let row = &job.data.normal.values[i * 7..i * 7 + 7];
    row[3..6].iter().map(|c| c * c).sum::<f64>().sqrt()
}

#[test]
fn rules_fault_fallback_gives_a_warning_and_the_raw_rows() {
    let mut recipe = fallback_recipe();
    // The anisotropy gives no entry in the fallback.
    set_setting(&mut recipe, "fault_trace_anisotropy", json!(1.0));
    let instructions = built(&recipe);
    assert!(
        has_warning(&instructions, "no trace length and no major axis"),
        "{:?}",
        instructions.warnings
    );
    let job = &instructions.jobs[0];
    // The row has a value and a normal. It stays in both tables, without a rescale.
    assert_eq!(job.data.value.values.len(), 5, "value table");
    assert_eq!(job.data.normal.values.len(), 7, "normal table");
    same_numbers("raw row", &job.data.normal.values[..3], &[5.0, 5.0, 5.0]);
    assert!((normal_length(job, 0) - 1.0).abs() < 1e-6, "no rescale");
    assert!(job.orthogonal.is_empty(), "no anisotropy in the fallback");
}

#[test]
fn rules_fault_fallback_coordinates_1_and_2_have_one_value_row() {
    let instructions = built(&fallback_recipe());
    for coordinate in [1, 2] {
        let job = &instructions.jobs[coordinate];
        assert_eq!(job.inputs.value.rows, [0], "coordinate {coordinate}");
        assert_eq!(job.data.value.values.len(), 5, "coordinate {coordinate}");
        assert!(job.data.normal.values.is_empty(), "coordinate {coordinate}");
        assert!(
            job.data.gradient.values.is_empty(),
            "coordinate {coordinate}"
        );
        assert!(job.orthogonal.is_empty(), "coordinate {coordinate}");
        let g = &job.grid;
        let node: [f64; 3] =
            std::array::from_fn(|k| g.origin[k] + (g.nsteps[k] / 2) as f64 * g.step_vector[k]);
        same_numbers("node", &job.data.value.values[..3], &node);
        same_numbers(
            "value and weight",
            &job.data.value.values[3..5],
            &[0.0, 1.0],
        );
    }
}

#[test]
fn rules_fault_a_named_major_axis_removes_the_fallback() {
    let mut recipe = fallback_recipe();
    set_updates(&mut recipe, json!([{"fault_major_axis": 10.0}]));
    let instructions = built(&recipe);
    assert!(
        !has_warning(&instructions, "no trace length"),
        "{:?}",
        instructions.warnings
    );
    assert_eq!(instructions.geometry.major_axis, Some(10.0));
    // The normal row is divided by 0.5 * minor axis (5): the length is 0.4, not 1.
    assert!((normal_length(&instructions.jobs[0], 0) - 0.4).abs() < 1e-6);
    // Coordinate 2 has its 3 value rows.
    assert_eq!(instructions.jobs[2].data.value.values.len(), 3 * 5);
}

#[test]
fn rules_fault_coordinate_0_with_no_data_gives_the_error_no_data() {
    let mut recipe = base_recipe();
    set_rows(&mut recipe, &[]);
    let text = failure(&recipe, "fault");
    assert!(text.contains("no data"), "{text}");
}

// ---- the inline fixtures ----

#[test]
fn rules_fault_points_with_a_pitch_equal_the_reference() {
    let expected = reference("inline_fault_points_pitch");
    same_fault(&built(&expected["recipe"]), &expected, false);
}

#[test]
fn rules_fault_force_mesh_geometry_equals_the_reference() {
    let expected = reference("inline_fault_force_mesh");
    same_fault(&built(&expected["recipe"]), &expected, false);
}

// Tests of the fault cuts and of the faulted foliations (spec 019, US1, SC-001).

use loop_model_core::Extent;
use loop_model_core::edit::{Edit, SettingsBlock};
use loop_model_core::recipe::Feature;

/// Return the cuts of a reference file as `Extent` values.
fn cuts_of(expected: &Value) -> Vec<Extent> {
    list(&expected["cuts"])
        .iter()
        .map(|cut| Extent {
            source: cut["source"].as_str().expect("source").to_string(),
            value: number(&cut["value"]),
            keep: serde_json::from_value(cut["keep"].clone()).expect("keep"),
        })
        .collect()
}

/// Compare the cuts of the fault `fault` of `case` with the Python cuts. Nothing is solved.
fn fault_cuts(case: &str, fault: &str) {
    let expected = reference(&format!("{case}__{fault}"));
    let extents = engine_of(case)
        .extents(fault)
        .unwrap_or_else(|e| panic!("{case}__{fault}: {e}"));
    assert_eq!(extents, cuts_of(&expected), "{case}__{fault}");
}

/// Make a test of the cuts for each golden fault.
macro_rules! fault_extents {
    ($($name:ident: $case:literal, $fault:literal;)*) => {$(
        #[test]
        fn $name() {
            fault_cuts($case, $fault);
        }
    )*};
}

fault_extents! {
    extents_an_fault_throw: "an_fault_throw", "fault";
    extents_an_fault_tip: "an_fault_tip", "fault";
    extents_ex_fault_1_fault_only: "ex_fault_1_fault_only", "fault";
    extents_ex_fault_1_faulted_intrusion: "ex_fault_1_faulted_intrusion", "fault";
    extents_ex_fault_3_default_displacement: "ex_fault_3_default_displacement", "fault";
    extents_ex_fault_3_drag_displacement: "ex_fault_3_drag_displacement", "fault";
    extents_ex_fault_4_minor_axis_3: "ex_fault_4_minor_axis_3", "fault";
    extents_ex_fault_4_minor_axis_6: "ex_fault_4_minor_axis_6", "fault";
    extents_ex_advanced_1_fault_2997: "ex_advanced_1_map_with_faults", "Fault_2997";
    extents_ex_advanced_1_fault_3496: "ex_advanced_1_map_with_faults", "Fault_3496";
    extents_ex_advanced_1_fault_3498: "ex_advanced_1_map_with_faults", "Fault_3498";
    extents_ex_advanced_1_fault_7439: "ex_advanced_1_map_with_faults", "Fault_7439";
    extents_ex_advanced_1_fault_12647: "ex_advanced_1_map_with_faults", "Fault_12647";
    extents_ex_advanced_1_fault_12658: "ex_advanced_1_map_with_faults", "Fault_12658";
    extents_ex_basic_6_unconformities_and_faults: "ex_basic_6_unconformities_and_faults", "fault";
    extents_ex_basic_7_a: "ex_basic_7_fault_parameters_a", "fault";
    extents_ex_basic_7_b: "ex_basic_7_fault_parameters_b", "fault";
    extents_ex_basic_7_c: "ex_basic_7_fault_parameters_c", "fault";
    extents_ex_basic_7_d: "ex_basic_7_fault_parameters_d", "fault";
}

/// A temporary folder with the recipe, the data and the solved faults of a golden case.
/// The folder is removed when the value is dropped.
struct CaseFolder(PathBuf);

impl CaseFolder {
    /// Copy the version 3 recipe of `case`, its data files and the fields file of the faults
    /// of `case`. The fields file of the faults is for the version 2 text, so the copy gets
    /// the digest of the version 3 text.
    fn new(case: &str, feature: &str) -> CaseFolder {
        // A counter makes the folder name unique for each test in this process.
        static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let count = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!(
            "loop_faulted_{case}_{feature}_{}_{count}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("temporary folder");
        let v3 = v3_recipe_of(case);
        let source = v3.parent().expect("folder of the version 3 recipe");
        for file in std::fs::read_dir(source).expect("version 3 folder") {
            let file = file.expect("entry").path();
            if file.is_file() {
                let name = file.file_name().expect("file name");
                std::fs::copy(&file, folder.join(name)).expect("copy");
            }
        }
        let v2_text = std::fs::read_to_string(recipe_of(case)).expect("version 2 recipe");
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
            &std::collections::BTreeMap::new(),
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

/// Load the engine of `case` with the solved fields of its faults.
fn faulted_engine(folder: &CaseFolder) -> Model {
    let opts = LoadOptions {
        solved_fields: true,
        threads: 1,
    };
    let path = folder.0.join("recipe.yaml");
    Model::from_recipe_file(&path, Arc::new(PanicFactory), opts).expect("engine")
}

/// Return the names of the faults in the order of the fault chain (the build order).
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

/// Return the fault names of the indices `order`.
fn names_of(engine: &Model, order: &[usize]) -> Vec<String> {
    let names = chain_names(engine);
    order.iter().map(|&i| names[i].clone()).collect()
}

/// Compare the faulted foliation `feature` of `case` with the Python job (SC-001).
/// `reference_name` is the name of the reference file. A `method` makes the foliation use
/// the method PLI with 2000 elements, as in the Python reference.
fn faulted(case: &str, feature: &str, reference_name: &str, pli: bool) {
    let expected = reference(reference_name);
    assert_eq!(expected["feature"].as_str(), Some(feature));
    let folder = CaseFolder::new(case, feature);
    let mut engine = faulted_engine(&folder);
    if pli {
        for (key, value) in [
            ("interpolatortype", json!("PLI")),
            ("nelements", json!(2000)),
        ] {
            engine
                .edit(Edit::Setting {
                    feature: feature.to_string(),
                    block: SettingsBlock::Main,
                    key: key.to_string(),
                    value: Some(value),
                })
                .unwrap_or_else(|e| panic!("{reference_name}: {e}"));
        }
    }
    let job = engine
        .instructions(feature)
        .unwrap_or_else(|e| panic!("{reference_name}: {e}"));
    assert_eq!(job.name, feature);
    let method = if job.mesh.is_none() { "fdi" } else { "pli" };
    assert_eq!(
        Some(method),
        expected["method"].as_str(),
        "{reference_name}"
    );
    same_support(&job, &expected);
    same_data(&job, &expected["data"]);
    same_inputs(&job, &expected);
    let order: Vec<String> = list(&expected["order"])
        .iter()
        .map(|v| v.as_str().expect("fault name").to_string())
        .collect();
    assert!(!order.is_empty(), "{reference_name}: order");
    assert_eq!(
        names_of(&engine, &job.order),
        order,
        "{reference_name}: order"
    );
    assert_eq!(
        names_of(&engine, &job.vector_order),
        order,
        "{reference_name}: vector_order"
    );
    let shell = job.feature.as_ref().map(|s| s.order.clone());
    if let Some(shell) = shell {
        assert_eq!(
            names_of(&engine, &shell),
            order,
            "{reference_name}: shell order"
        );
    }
    let extents = engine
        .extents(feature)
        .unwrap_or_else(|e| panic!("{reference_name}: {e}"));
    assert_eq!(extents, cuts_of(&expected), "{reference_name}: cuts");
}

/// Make a test for each faulted foliation.
macro_rules! faulted_jobs {
    ($($name:ident: $case:literal, $feature:literal;)*) => {$(
        #[test]
        fn $name() {
            faulted($case, $feature, concat!($case, "__", $feature), false);
        }
    )*};
}

faulted_jobs! {
    faulted_an_fault_throw_strati: "an_fault_throw", "strati";
    faulted_an_fault_tip_strati: "an_fault_tip", "strati";
    faulted_ex_fault_1_faulted_intrusion_strati: "ex_fault_1_faulted_intrusion", "strati";
    faulted_ex_fault_3_default_displacement_strati: "ex_fault_3_default_displacement", "strati";
    faulted_ex_fault_3_drag_displacement_strati: "ex_fault_3_drag_displacement", "strati";
    faulted_ex_fault_4_minor_axis_3_strati: "ex_fault_4_minor_axis_3", "strati";
    faulted_ex_fault_4_minor_axis_6_strati: "ex_fault_4_minor_axis_6", "strati";
    faulted_ex_advanced_1_supergroup_0: "ex_advanced_1_map_with_faults", "supergroup_0";
    faulted_cut_ex_basic_6_strati: "ex_basic_6_unconformities_and_faults", "strati";
    faulted_cut_ex_basic_6_strati3: "ex_basic_6_unconformities_and_faults", "strati3";
    faulted_cut_ex_basic_6_strati4: "ex_basic_6_unconformities_and_faults", "strati4";
    faulted_cut_ex_basic_6_nconf: "ex_basic_6_unconformities_and_faults", "nconf";
    faulted_cut_ex_basic_7_a_strati: "ex_basic_7_fault_parameters_a", "strati";
    faulted_cut_ex_basic_7_a_strati3: "ex_basic_7_fault_parameters_a", "strati3";
    faulted_cut_ex_basic_7_a_strati4: "ex_basic_7_fault_parameters_a", "strati4";
    faulted_cut_ex_basic_7_a_nconf: "ex_basic_7_fault_parameters_a", "nconf";
    faulted_cut_ex_basic_7_b_strati: "ex_basic_7_fault_parameters_b", "strati";
    faulted_cut_ex_basic_7_b_strati3: "ex_basic_7_fault_parameters_b", "strati3";
    faulted_cut_ex_basic_7_b_strati4: "ex_basic_7_fault_parameters_b", "strati4";
    faulted_cut_ex_basic_7_b_nconf: "ex_basic_7_fault_parameters_b", "nconf";
    faulted_cut_ex_basic_7_c_strati: "ex_basic_7_fault_parameters_c", "strati";
    faulted_cut_ex_basic_7_c_strati3: "ex_basic_7_fault_parameters_c", "strati3";
    faulted_cut_ex_basic_7_c_strati4: "ex_basic_7_fault_parameters_c", "strati4";
    faulted_cut_ex_basic_7_c_nconf: "ex_basic_7_fault_parameters_c", "nconf";
    faulted_cut_ex_basic_7_d_strati: "ex_basic_7_fault_parameters_d", "strati";
    faulted_cut_ex_basic_7_d_strati3: "ex_basic_7_fault_parameters_d", "strati3";
    faulted_cut_ex_basic_7_d_strati4: "ex_basic_7_fault_parameters_d", "strati4";
    faulted_cut_ex_basic_7_d_nconf: "ex_basic_7_fault_parameters_d", "nconf";
}

/// The foliation of the PLI reference gives a mesh job (SC-001).
#[test]
fn faulted_an_fault_throw_strati_pli() {
    faulted(
        "an_fault_throw",
        "strati",
        "an_fault_throw__strati_pli",
        true,
    );
}

/// A foliation with a fault that is not built gives the error "is not built" (FR-004).
#[test]
fn faulted_without_a_built_fault_gives_is_not_built() {
    let engine = engine_of("an_fault_throw");
    let error = engine.instructions("strati").expect_err("no fault field");
    assert!(error.to_string().contains("is not built"), "{error}");
}
