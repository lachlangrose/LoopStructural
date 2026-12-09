//! Tests of the fault instructions that the `Engine` makes from a recipe (spec 019).

#![cfg(feature = "recipe")]

use loop_common_core::error::CoreError;
use loop_common_core::factory::{MethodFactory, SupportSpec};
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::interpolator::{Interpolator, SettingValue};
use loop_common_core::mesh::{Order, TetraSupport};
use loop_common_core::transform::RigidTransform;
use loop_model_core::FaultInstructions;
use loop_model_core::api::{Engine, LoadOptions};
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

/// Load the engine of a golden recipe. No solve is possible, because the factory panics.
fn engine_of(case: &str) -> Engine {
    let opts = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    Engine::from_recipe_file(&recipe_of(case), Arc::new(PanicFactory), opts)
        .unwrap_or_else(|e| panic!("{case}: {e}"))
}

/// Return the instructions of the fault `fault` of the golden case `case`.
fn instructions_of(case: &str, fault: &str) -> FaultInstructions {
    engine_of(case)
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
    let wanted_fallback = case == "ex_advanced_1_map_with_faults";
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
