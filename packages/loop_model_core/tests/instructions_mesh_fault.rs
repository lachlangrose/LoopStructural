//! Tests of the PLI and P2 fault instructions that the `Model` makes from a recipe (spec 021).
//!
//! The reference files are in `tests/data/mesh_faults`. The Python interpolators made them
//! (`tests/native/make_mesh_fault_fixtures.py`). All points of the files are in the local frame.

#![cfg(feature = "recipe")]

pub mod common;

use loop_common_core::error::CoreError;
use loop_common_core::factory::{MethodFactory, SupportSpec};
use loop_common_core::interpolator::Interpolator;
use loop_common_core::mesh::Order;
use loop_model_core::FaultInstructions;
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::error::ModelError;
use loop_model_core::model::build::{Job, Reference, Table};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A factory that panics. The instructions must not call it.
struct PanicFactory;

impl MethodFactory for PanicFactory {
    fn create(&self, method: &str, _: &SupportSpec) -> Result<Box<dyn Interpolator>, CoreError> {
        panic!("the instructions called the method factory for {method}");
    }
}

/// Return the folder of a golden case.
fn case_folder(case: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/model_golden/cases")
        .join(case)
}

/// Return the entry of the fault `name` of a version 2 recipe.
fn fault_entry<'a>(recipe: &'a mut Value, name: &str) -> &'a mut Value {
    recipe["model"]["features"]
        .as_array_mut()
        .expect("features")
        .iter_mut()
        .find(|f| f["kind"] == "fault" && f["name"] == name)
        .unwrap_or_else(|| panic!("no fault {name}"))
}

/// Set a setting of the fault `name`.
fn set_setting(recipe: &mut Value, name: &str, key: &str, value: Value) {
    fault_entry(recipe, name)["settings"][key] = value;
}

/// Convert a version 2 recipe of the golden case `case` and load it. The data files are read
/// from the folder of the case. The factory panics, so no solve is possible.
fn load(case: &str, recipe: &Value) -> Result<Model, ModelError> {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let folder = std::env::temp_dir().join(format!(
        "loop_mesh_fault_{}_{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    let mut converted =
        common::v3::convert::convert(&recipe.to_string(), true, Some(&case_folder(case))).map_err(
            |reason| ModelError::Recipe {
                path: "conversion to version 3".to_string(),
                reason: reason.to_string(),
            },
        )?;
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

/// Return the version 2 recipe of the golden case `case` as JSON, after the version 3
/// conversion helper has made sure that the case converts.
fn recipe_of(case: &str) -> Value {
    let path = case_folder(case).join("recipe.yaml");
    // Convert once with the shared helper. This makes a failure of the source visible.
    let _ = common::v3::v3_recipe(&path);
    let text = std::fs::read_to_string(&path).expect("read the recipe");
    serde_yaml_ng::from_str(&text).expect("the recipe is YAML")
}

/// Return the instructions of the fault `fault` of the golden case `case`, with the method
/// `method` and the settings `settings` on that fault.
fn instructions_of(
    case: &str,
    fault: &str,
    method: &str,
    settings: &[(&str, Value)],
) -> Result<FaultInstructions, ModelError> {
    let mut recipe = recipe_of(case);
    set_setting(&mut recipe, fault, "interpolatortype", json!(method));
    for (key, value) in settings {
        set_setting(&mut recipe, fault, key, value.clone());
    }
    load(case, &recipe)?.fault_instructions(fault)
}

/// Return the number of a reference file. A null is NaN.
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

/// Compare numbers within `tolerance(expected)`. NaN equals NaN. The message gives only
/// the first difference, because the tables are large.
#[track_caller]
fn same_within(label: &str, actual: &[f64], expected: &[f64], tolerance: impl Fn(f64) -> f64) {
    assert_eq!(actual.len(), expected.len(), "{label}: length");
    for (i, (&a, &e)) in actual.iter().zip(expected).enumerate() {
        let equal = a == e || (a.is_nan() && e.is_nan());
        assert!(
            equal || (a - e).abs() <= tolerance(e),
            "{label}[{i}]: {a} is not {e}"
        );
    }
}

/// Compare numbers within `1e-12 * max(1, |x|)`.
#[track_caller]
fn same_numbers(label: &str, actual: &[f64], expected: &[f64]) {
    same_within(label, actual, expected, |e| 1e-12 * e.abs().max(1.0));
}

/// Return the numbers of a list of a reference file, or of a list of lists, flat.
fn flat(v: &Value) -> Vec<f64> {
    match v {
        Value::Array(items) => items.iter().flat_map(flat).collect(),
        other => vec![number(other)],
    }
}

/// Return the tolerance of the node and barycentre positions: `1e-12 *` the largest side of
/// the box of the listed nodes.
fn position_tolerance(expected: &Value) -> f64 {
    let nodes = list(&expected["support"]["nodes"]);
    let (first, last) = (flat(&nodes[0]), flat(&nodes[nodes.len() - 1]));
    let side = (0..3)
        .map(|k| (last[k] - first[k]).abs())
        .fold(0.0, f64::max);
    1e-12 * side
}

/// Compare a data table with a reference table.
#[track_caller]
fn same_table(label: &str, table: &Table, expected: &Value) {
    let values = flat(&expected["values"]);
    // An empty table can have any number of columns.
    if !values.is_empty() {
        assert_eq!(
            table.cols as u64,
            expected["cols"].as_u64().expect("cols"),
            "{label}: cols"
        );
    }
    same_numbers(label, &table.values, &values);
}

/// Compare the support of the 3 jobs with a reference file. The 3 jobs share one support.
fn same_support(jobs: &[Job; 3], expected: &Value) {
    let meshes: Vec<_> = jobs
        .iter()
        .map(|j| j.mesh.as_ref().expect("a mesh job"))
        .collect();
    assert!(Arc::ptr_eq(&meshes[0].support, &meshes[1].support));
    assert!(Arc::ptr_eq(&meshes[0].support, &meshes[2].support));
    let support = &meshes[0].support;

    let order = match expected["order"].as_u64().expect("order") {
        1 => Order::P1,
        2 => Order::P2,
        other => panic!("order {other}"),
    };
    assert_eq!(support.order(), order, "order");

    let wanted = &expected["support"];
    assert_eq!(
        support.n_nodes() as u64,
        wanted["n_nodes"].as_u64().expect("n_nodes"),
        "n_nodes"
    );
    assert_eq!(
        support.n_elements() as u64,
        wanted["n_elements"].as_u64().expect("n_elements"),
        "n_elements"
    );

    // The listed nodes are the nodes 0, n / 2 and n - 1.
    let tolerance = position_tolerance(expected);
    let n = support.n_nodes();
    let picks = [0, n / 2, n - 1];
    let actual: Vec<f64> = picks.iter().flat_map(|&i| support.nodes()[i]).collect();
    same_within("nodes", &actual, &flat(&wanted["nodes"]), |_| tolerance);

    // The barycentres of the first 10 elements fix the element order.
    let barycentres: Vec<f64> = (0..list(&expected["barycentres"]).len())
        .flat_map(|e| {
            let corners = &support.element(e)[..4];
            (0..3).map(move |k| {
                corners
                    .iter()
                    .map(|&c| support.nodes()[c as usize][k])
                    .sum::<f64>()
                    / 4.0
            })
        })
        .collect();
    same_within(
        "barycentres",
        &barycentres,
        &flat(&expected["barycentres"]),
        |_| tolerance,
    );
}

/// Return the chain index of the fault `name`: its place among the faults of the recipe.
fn chain_index(recipe: &Value, name: &str) -> usize {
    recipe["model"]["features"]
        .as_array()
        .expect("features")
        .iter()
        .filter(|f| f["kind"] == "fault")
        .position(|f| f["name"] == name)
        .unwrap_or_else(|| panic!("no fault {name}"))
}

/// Compare the data and the orthogonal entries of the 3 jobs with a reference file.
///
/// `chain` is the chain index of the fault of the jobs in the Rust model.
fn same_jobs(jobs: &[Job; 3], expected: &Value, chain: usize) {
    // The `reference.fault` of a file is the `feature_name_index` of Python. It is not the
    // chain index of the engine. The file has no list of fault names for these indices.
    // Rule: a reference in a fault job that is not a `Reference::Direction` names the fault
    // of that same job. So all such references of a file must have the same fixture index.
    // This index stands for the fault of the job. The engine index of that fault is `chain`.
    let mut fixture_index: Option<u64> = None;
    let wanted_jobs = list(&expected["jobs"]);
    assert_eq!(wanted_jobs.len(), 3);
    for (i, (job, wanted)) in jobs.iter().zip(wanted_jobs).enumerate() {
        let name = format!("job {i}");
        assert_eq!(
            wanted["coordinate"].as_u64(),
            Some(i as u64),
            "{name}: coordinate"
        );
        same_table(&format!("{name} value"), &job.data.value, &wanted["value"]);
        same_table(
            &format!("{name} gradient"),
            &job.data.gradient,
            &wanted["gradient"],
        );
        same_table(
            &format!("{name} normal"),
            &job.data.normal,
            &wanted["normal"],
        );
        same_table(
            &format!("{name} tangent"),
            &job.data.tangent,
            &wanted["tangent"],
        );

        let orthogonal = list(&wanted["orthogonal"]);
        assert_eq!(job.orthogonal.len(), orthogonal.len(), "{name}: orthogonal");
        for (o, w) in job.orthogonal.iter().zip(orthogonal) {
            match o.reference {
                Reference::FaultMember { fault, coordinate } => {
                    assert_eq!(fault, chain, "{name}: reference fault (chain index)");
                    let index = w["reference"]["fault"].as_u64();
                    assert!(index.is_some(), "{name}: reference fault of the file");
                    assert_eq!(
                        *fixture_index.get_or_insert(index.unwrap()),
                        index.unwrap(),
                        "{name}: the references of the file have different fault indices"
                    );
                    assert_eq!(
                        Some(coordinate as u64),
                        w["reference"]["coordinate"].as_u64(),
                        "{name}: reference coordinate"
                    );
                }
                other => panic!("{name}: reference {other:?}"),
            }
            let points = flat(&w["points"]);
            // The weight of the file is a number, or a list with one number for each point.
            let weights = flat(&w["weight"]);
            if points.len() < o.points.len() {
                // Python keeps only the samples with a valid reference gradient at record
                // time. So the file can have fewer points than the engine. Each point of the
                // file must be one of the points of the engine.
                eprintln!(
                    "{name}: Python has {} points, Rust has {}",
                    points.len() / 3,
                    o.points.len() / 3
                );
                for (k, p) in points.chunks(3).enumerate() {
                    let found = o.points.chunks(3).any(|q| {
                        p.iter()
                            .zip(q)
                            .all(|(a, b)| (a - b).abs() <= 1e-12 * a.abs().max(1.0))
                    });
                    assert!(found, "{name}: point {k} of the file is not a Rust point");
                }
            } else {
                same_numbers(&format!("{name} points"), &o.points, &points);
            }
            same_numbers(
                &format!("{name} weight"),
                &vec![o.weight; weights.len()],
                &weights,
            );
        }
    }
}

/// Read a reference file of `tests/data/mesh_faults`.
fn reference(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data/mesh_faults")
        .join(format!("{name}.json"));
    let text = std::fs::read_to_string(path).expect("reference file");
    serde_json::from_str(&text).expect("reference JSON")
}

/// Compare the fault `fault` of the golden case `case` with the file `<case>__<fault>__<file_method>`.
/// `method` is the method of the recipe. `settings` are more settings of the fault.
fn golden(case: &str, method: &str, file_method: &str, settings: &[(&str, Value)]) {
    let name = format!("{case}__fault__{file_method}");
    // A failed Python run leaves a `.failed.json` file. The case has no reference then.
    let failed = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data/mesh_faults")
        .join(format!("{name}.failed.json"));
    if failed.exists() {
        eprintln!("{name}: skipped, the Python run failed");
        return;
    }
    let expected = reference(&name);
    assert_eq!(expected["feature"].as_str(), Some("fault"));
    let instructions =
        instructions_of(case, "fault", method, settings).unwrap_or_else(|e| panic!("{name}: {e}"));
    same_support(&instructions.jobs, &expected);
    let chain = chain_index(&recipe_of(case), "fault");
    same_jobs(&instructions.jobs, &expected, chain);
}

/// Make one test for each golden case and method.
macro_rules! golden_meshes {
    ($($test:ident: $case:literal, $method:literal;)*) => {$(
        #[test]
        fn $test() {
            golden($case, $method, $method, &[]);
        }
    )*};
}

golden_meshes! {
    golden_an_fault_throw_pli: "an_fault_throw", "PLI";
    golden_an_fault_throw_p2: "an_fault_throw", "P2";
    golden_an_fault_tip_pli: "an_fault_tip", "PLI";
    golden_an_fault_tip_p2: "an_fault_tip", "P2";
    golden_ex_fault_1_fault_only_pli: "ex_fault_1_fault_only", "PLI";
    golden_ex_fault_1_fault_only_p2: "ex_fault_1_fault_only", "P2";
    golden_ex_basic_7_a_pli: "ex_basic_7_fault_parameters_a", "PLI";
    golden_ex_basic_7_a_p2: "ex_basic_7_fault_parameters_a", "P2";
}

/// SC-012: the sample rule `gauss4` gives 4 points for each sampled element, with the weight
/// `0.5 * w`.
#[test]
fn gauss4_gives_4_points_with_half_weight() {
    for method in ["PLI", "P2"] {
        golden(
            "an_fault_throw",
            method,
            &format!("{method}_gauss4"),
            &[("orthogonal_sample_rule", json!("gauss4"))],
        );
    }
}

/// SC-012: FDI with `orthogonal_sample_rule` gives an error that names the setting.
#[test]
fn fdi_with_a_sample_rule_gives_an_error_with_the_name() {
    for rule in ["centroid", "gauss4"] {
        let result = instructions_of(
            "an_fault_throw",
            "fault",
            "FDI",
            &[("orthogonal_sample_rule", json!(rule))],
        );
        match result {
            Err(ModelError::Instructions { feature, reason }) => {
                assert_eq!(feature, "fault");
                assert!(
                    reason.contains("orthogonal_sample_rule"),
                    "{rule}: {reason}"
                );
            }
            other => panic!("{rule}: not an instructions error: {:?}", other.err()),
        }
    }
}

/// SC-017: 2 faults with different data and `force_mesh_geometry: true` have the same nodes,
/// the same orthogonal points, weights and references.
#[test]
fn two_faults_with_one_forced_box_share_the_mesh_and_the_points() {
    let case = "ex_advanced_1_map_with_faults";
    let names = ["Fault_2997", "Fault_3496"];
    let mut recipe = recipe_of(case);
    for name in names {
        set_setting(&mut recipe, name, "interpolatortype", json!("PLI"));
        set_setting(&mut recipe, name, "force_mesh_geometry", json!(true));
    }
    let engine = load(case, &recipe).unwrap_or_else(|e| panic!("{e}"));
    let [a, b] = names.map(|name| {
        engine
            .fault_instructions(name)
            .unwrap_or_else(|e| panic!("{name}: {e}"))
    });
    assert_ne!(
        a.jobs[0].data.value.values, b.jobs[0].data.value.values,
        "the faults must have different data"
    );
    let (sa, sb) = (
        &a.jobs[0].mesh.as_ref().expect("mesh").support,
        &b.jobs[0].mesh.as_ref().expect("mesh").support,
    );
    assert_eq!(sa.n_nodes(), sb.n_nodes(), "node count");
    same_numbers(
        "nodes",
        sa.nodes().as_flattened(),
        sb.nodes().as_flattened(),
    );
    for (ja, jb) in a.jobs.iter().zip(&b.jobs) {
        assert_eq!(ja.orthogonal.len(), jb.orthogonal.len(), "entries");
        for (oa, ob) in ja.orthogonal.iter().zip(&jb.orthogonal) {
            match (oa.reference, ob.reference) {
                (
                    Reference::FaultMember { coordinate: ca, .. },
                    Reference::FaultMember { coordinate: cb, .. },
                ) => assert_eq!(ca, cb, "reference coordinate"),
                other => panic!("references {other:?}"),
            }
            same_numbers("points", &oa.points, &ob.points);
            same_numbers("weight", &[oa.weight], &[ob.weight]);
        }
    }
}

/// FR-005: `P2Fold` gives an `Instructions` error that names the fault and the method.
#[test]
fn p2fold_gives_an_error_with_the_fault_and_the_method() {
    match instructions_of("an_fault_throw", "fault", "P2Fold", &[]) {
        Err(ModelError::Instructions { feature, reason }) => {
            assert_eq!(feature, "fault");
            assert!(reason.contains("fault"), "{reason}");
            assert!(reason.contains("P2Fold"), "{reason}");
        }
        other => panic!("not an instructions error: {:?}", other.err()),
    }
}

/// FR-005: a list `[PLI, FDI, FDI]` for `interpolatortype` fails at the load, and the text
/// names the fault. The test patches the version 3 recipe, so the recipe reader gives the error.
#[test]
fn a_method_list_fails_at_the_load_with_the_fault_name() {
    let source = common::v3::v3_recipe(&case_folder("an_fault_throw").join("recipe.yaml"));
    let text = std::fs::read_to_string(&source).expect("read the version 3 recipe");
    // The first `interpolatortype` of the file is the one of the fault.
    let patched = text.replacen(
        "interpolatortype: FDI",
        "interpolatortype: [PLI, FDI, FDI]",
        1,
    );
    assert_ne!(patched, text, "the recipe has no interpolatortype");
    let path = source.with_file_name("recipe_method_list.yaml");
    std::fs::write(&path, patched).expect("write the patched recipe");
    let opts = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    let text = match Model::from_recipe_file(&path, Arc::new(PanicFactory), opts) {
        Err(error) => error.to_string(),
        Ok(_) => panic!("the load did not fail"),
    };
    assert!(
        text.contains("fault"),
        "the text does not name the fault: {text}"
    );
}
