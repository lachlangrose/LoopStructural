//! Tests that an FDI fault and an FDI foliation get the same check of each shared setting
//! (spec 021).

#![cfg(feature = "recipe")]

pub mod common;

use common::recipe_text_raw;
use loop_common_core::error::CoreError;
use loop_common_core::factory::{MethodFactory, SupportSpec};
use loop_common_core::interpolator::{Interpolator, SettingValue};
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::error::ModelError;
use serde_json::{Value, json};
use std::sync::Arc;

/// A factory that panics. The instructions must not call it.
struct PanicFactory;

impl MethodFactory for PanicFactory {
    fn create(&self, method: &str, _: &SupportSpec) -> Result<Box<dyn Interpolator>, CoreError> {
        panic!("the instructions called the method factory for {method}");
    }
}

/// A number that JSON cannot write. `recipe_yaml` changes it to the YAML text.
const NAN: &str = "@nan";
/// Positive infinity, as `NAN`.
const INF: &str = "@inf";

/// The columns of the inline data of the foliation.
const FOLIATION_COLUMNS: [&str; 4] = ["X", "Y", "Z", "val"];

/// The columns of the inline data of the fault.
const FAULT_COLUMNS: [&str; 8] = ["X", "Y", "Z", "val", "vx", "vy", "vz", "coord"];

/// Make the JSON value of a recipe with the foliation "a" and the fault "f". Both have the
/// same `settings`. The model has `position_tolerance` only if `model_tolerance` is true.
fn recipe(settings: &Value, model_tolerance: bool) -> Value {
    let foliation = json!({
        "kind": "foliation",
        "name": "a",
        "settings": settings,
        "data_source": {"kind": "inline", "dataframe": {
            "columns": FOLIATION_COLUMNS,
            "data": [[100.0, 200.0, 300.0, 0.0], [100.0, 200.0, 400.0, 10.0]],
        }},
    });
    let fault = json!({
        "kind": "fault",
        "name": "f",
        "displacement": 100.0,
        "settings": settings,
        "data_source": {"kind": "inline", "dataframe": {
            "columns": FAULT_COLUMNS,
            "data": [
                [500.0, 400.0, 500.0, 0.0, null, null, null, 0.0],
                [500.0, 600.0, 500.0, 0.0, null, null, null, 0.0],
                [500.0, 500.0, 500.0, null, 1.0, 0.0, 0.0, 0.0],
            ],
        }},
    });
    let text = recipe_text_raw(&[foliation.to_string(), fault.to_string()]);
    let mut root: Value = serde_json::from_str(&text).expect("recipe JSON");
    root["model"]["history"] = json!([{"kind": "fault", "feature": "f", "acts_on": []}]);
    root["model"]["frame_model"] = json!("scalar");
    if model_tolerance {
        root["model"]["position_tolerance"] = json!(1.0);
    }
    root
}

/// Make the YAML text of a recipe. YAML is a superset of JSON, so the JSON text is the
/// YAML text, with `.nan` and `.inf` for the two marker strings.
fn recipe_yaml(root: &Value) -> String {
    root.to_string()
        .replace(&format!("\"{NAN}\""), ".nan")
        .replace(&format!("\"{INF}\""), ".inf")
}

/// Make an engine from a recipe. The factory panics.
fn engine(root: &Value) -> Model {
    let opts = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    Model::from_recipe_str(
        &recipe_yaml(root),
        false,
        None,
        Arc::new(PanicFactory),
        opts,
    )
    .expect("engine")
}

/// The result of one check: the reason of the error, or the settings of the jobs.
#[derive(Debug, PartialEq)]
enum Outcome {
    Failed(String),
    Built(Vec<Vec<(String, SettingValue)>>),
}

/// Return the reason of an `Instructions` error of the feature `name`.
fn reason_of(error: ModelError, name: &str) -> String {
    match error {
        ModelError::Instructions { feature, reason } => {
            assert_eq!(feature, name, "{reason}");
            reason
        }
        other => panic!("not an instructions error: {other}"),
    }
}

/// Return the settings of a job. The default `max_iter` depends on the grid, and the grids
/// of the foliation and the fault differ. So it stays only when the row gives it.
fn job_settings(
    settings: &[(String, SettingValue)],
    keep_max_iter: bool,
) -> Vec<(String, SettingValue)> {
    settings
        .iter()
        .map(|(name, value)| match value {
            _ if name == "max_iter" && !keep_max_iter => (name.clone(), SettingValue::Int(0)),
            _ => (name.clone(), value.clone()),
        })
        .collect()
}

/// Return the result of the foliation "a".
fn foliation_outcome(root: &Value, keep_max_iter: bool) -> Outcome {
    match engine(root).instructions("a") {
        Err(error) => Outcome::Failed(reason_of(error, "a")),
        Ok(job) => Outcome::Built(vec![job_settings(&job.inputs.settings, keep_max_iter)]),
    }
}

/// Return the result of the fault "f": the settings of each of its 3 jobs.
fn fault_outcome(root: &Value, keep_max_iter: bool) -> Outcome {
    match engine(root).fault_instructions("f") {
        Err(error) => Outcome::Failed(reason_of(error, "f")),
        Ok(built) => Outcome::Built(
            built
                .jobs
                .iter()
                .map(|job| job_settings(&job.inputs.settings, keep_max_iter))
                .collect(),
        ),
    }
}

/// Check that the fault and the foliation get the same result for the settings. If both
/// are built, each job of the fault has the settings of the foliation. If both fail, the
/// reasons are equal. Return the result of the foliation.
#[track_caller]
fn same_check(label: &str, settings: Value, model_tolerance: bool) -> Outcome {
    let root = recipe(&settings, model_tolerance);
    let keep_max_iter = settings["solver_kwargs"]["maxiter"].is_number();
    let foliation = foliation_outcome(&root, keep_max_iter);
    let fault = fault_outcome(&root, keep_max_iter);
    match (&foliation, fault) {
        (Outcome::Failed(a), Outcome::Failed(b)) => assert_eq!(a, &b, "{label}"),
        (Outcome::Built(a), Outcome::Built(jobs)) => {
            assert_eq!(jobs.len(), 3, "{label}: jobs");
            for (i, job) in jobs.iter().enumerate() {
                assert_eq!(&a[0], job, "{label}: job {i}");
            }
        }
        (a, b) => panic!("{label}: the foliation gives {a:?}, the fault gives {b:?}"),
    }
    foliation
}

/// Check that a row fails for both features with a reason that has the text.
#[track_caller]
fn same_failure(label: &str, settings: Value, model_tolerance: bool, text: &str) {
    match same_check(label, settings, model_tolerance) {
        Outcome::Failed(reason) => assert!(reason.contains(text), "{label}: {reason}"),
        Outcome::Built(_) => panic!("{label}: the instructions did not fail"),
    }
}

#[test]
fn fdi_nelements_that_is_not_valid_gives_the_same_error() {
    for (label, value) in [("0", json!(0.0)), ("-5", json!(-5.0)), ("nan", json!(NAN))] {
        same_failure(
            &format!("nelements {label}"),
            json!({"nelements": value}),
            false,
            "the setting nelements =",
        );
    }
}

#[test]
fn fdi_buffer_that_is_not_valid_gives_the_same_error() {
    for (label, value) in [("-0.1", json!(-0.1)), ("inf", json!(INF))] {
        same_failure(
            &format!("buffer {label}"),
            json!({"buffer": value}),
            false,
            "the setting buffer =",
        );
    }
}

/// `domain_buffer` belongs to a foliation. A fault has its own box, so it does not have the key.
#[test]
fn a_domain_buffer_that_is_not_valid_gives_an_error() {
    for value in [json!(-0.1), json!(INF)] {
        let mut root = recipe(&json!({}), false);
        root["model"]["features"][0]["settings"]["domain_buffer"] = value;
        let error = engine(&root).instructions("a").expect_err("not valid");
        let reason = reason_of(error, "a");
        assert!(reason.contains("the setting domain_buffer ="), "{reason}");
    }
}

#[test]
fn fdi_weights_that_are_nan_give_the_same_error() {
    for name in ["cpw", "npw", "gpw", "tpw", "ipw", "tol"] {
        same_failure(
            &format!("{name} nan"),
            json!({ name: NAN }),
            false,
            &format!("the setting {name} = "),
        );
    }
}

#[test]
fn fdi_regularisation_that_is_nan_gives_the_same_error() {
    same_failure(
        "regularisation nan",
        json!({"regularisation": NAN}),
        false,
        "the setting regularisation =",
    );
}

#[test]
fn fdi_regularisation_vector_with_nan_gives_the_same_error() {
    // Only a fault has a list as `regularisation`: the foliation has the scalar of the
    // same recipe text, so the check is the fault with the foliation of the scalar NaN.
    let root = recipe(&json!({}), false);
    let mut fault_root = root.clone();
    fault_root["model"]["features"][1]["settings"] = json!({"regularisation": [1.0, NAN, 1.0]});
    fault_root["model"]["features"][0]["settings"] = json!({"regularisation": NAN});
    let Outcome::Failed(foliation) = foliation_outcome(&fault_root, false) else {
        panic!("the foliation did not fail");
    };
    let Outcome::Failed(fault) = fault_outcome(&fault_root, false) else {
        panic!("the fault did not fail");
    };
    assert_eq!(foliation, fault);
}

#[test]
fn fdi_solver_lu_gives_the_same_error() {
    same_failure(
        "solver lu",
        json!({"solver": "lu"}),
        false,
        "the setting solver = lu is not valid",
    );
}

#[test]
fn fdi_position_tolerance_gives_the_same_error() {
    same_failure(
        "position_tolerance",
        json!({"position_tolerance": 1.0}),
        false,
        "the setting position_tolerance is not supported",
    );
    same_failure(
        "position_tolerance of the model",
        json!({}),
        true,
        "position_tolerance",
    );
}

#[test]
fn fdi_solver_kwargs_give_the_same_settings() {
    let kwargs = json!({"solver_kwargs": {"maxiter": 7, "rtol": 1e-5, "atol": 1e-6}});
    let Outcome::Built(jobs) = same_check("solver_kwargs", kwargs, false) else {
        panic!("the instructions failed");
    };
    let names: Vec<&str> = jobs[0].iter().map(|(n, _)| n.as_str()).collect();
    assert!(
        names.contains(&"rtol") && names.contains(&"atol"),
        "{names:?}"
    );
}

#[test]
fn the_preconditioner_goes_to_grid_jobs_only() {
    let kwargs = json!({"solver_kwargs": {"preconditioner": "multigrid"}});
    let Outcome::Built(jobs) = same_check("preconditioner", kwargs.clone(), false) else {
        panic!("the instructions failed");
    };
    let expected = (
        "preconditioner".to_string(),
        SettingValue::Text("multigrid".to_string()),
    );
    assert!(jobs.iter().all(|job| job.contains(&expected)), "{jobs:?}");
    mesh_failure(
        "preconditioner",
        &kwargs,
        false,
        "the setting preconditioner is not supported",
    );
}

#[test]
fn fdi_no_settings_give_the_same_settings() {
    same_check("no settings", json!({}), false);
}

/// The mesh methods. A fault and a foliation of each method must get the same checks.
const MESH_METHODS: [&str; 2] = ["PLI", "P2"];

/// Return the settings with the key `interpolatortype` set to `method`.
fn with_method(mut settings: Value, method: &str) -> Value {
    settings["interpolatortype"] = json!(method);
    settings
}

/// Check one row of settings for each mesh method. The label has the method.
#[track_caller]
fn mesh_failure(label: &str, settings: &Value, model_tolerance: bool, text: &str) {
    for method in MESH_METHODS {
        same_failure(
            &format!("{method} {label}"),
            with_method(settings.clone(), method),
            model_tolerance,
            text,
        );
    }
}

#[test]
fn mesh_nelements_that_is_not_valid_gives_the_same_error() {
    for (label, value) in [("0", json!(0.0)), ("-5", json!(-5.0)), ("nan", json!(NAN))] {
        mesh_failure(
            &format!("nelements {label}"),
            &json!({"nelements": value}),
            false,
            "the setting nelements =",
        );
    }
}

#[test]
fn mesh_buffer_that_is_not_valid_gives_the_same_error() {
    for (label, value) in [("-0.1", json!(-0.1)), ("inf", json!(INF))] {
        mesh_failure(
            &format!("buffer {label}"),
            &json!({"buffer": value}),
            false,
            "the setting buffer =",
        );
    }
}

#[test]
fn mesh_weights_that_are_nan_give_the_same_error() {
    // `ipw` has its own test: a mesh method does not support it.
    for name in ["cpw", "npw", "gpw", "tpw", "tol"] {
        mesh_failure(
            &format!("{name} nan"),
            &json!({ name: NAN }),
            false,
            &format!("the setting {name} = "),
        );
    }
}

#[test]
fn mesh_ipw_gives_the_same_error() {
    mesh_failure(
        "ipw 1",
        &json!({"ipw": 1.0}),
        false,
        "the setting ipw is not supported",
    );
}

#[test]
fn mesh_regularisation_that_is_not_valid_gives_the_same_error() {
    // A mesh with no `cgw` uses `regularisation` as the weight of the smoothing: it must
    // not be negative.
    mesh_failure(
        "regularisation -1",
        &json!({"regularisation": -1.0}),
        false,
        "the setting regularisation = -1 is not valid",
    );
    mesh_failure(
        "regularisation nan",
        &json!({"regularisation": NAN}),
        false,
        "the setting regularisation =",
    );
}

#[test]
fn mesh_regularisation_vector_with_nan_gives_the_same_error() {
    // Only a fault has a list as `regularisation`: see the FDI test of the same name.
    for method in MESH_METHODS {
        let mut root = recipe(&json!({}), false);
        root["model"]["features"][1]["settings"] =
            json!({"interpolatortype": method, "regularisation": [1.0, NAN, 1.0]});
        root["model"]["features"][0]["settings"] =
            json!({"interpolatortype": method, "regularisation": NAN});
        let Outcome::Failed(foliation) = foliation_outcome(&root, false) else {
            panic!("{method}: the foliation did not fail");
        };
        let Outcome::Failed(fault) = fault_outcome(&root, false) else {
            panic!("{method}: the fault did not fail");
        };
        assert_eq!(foliation, fault, "{method}");
    }
}

#[test]
fn mesh_solver_lu_gives_the_same_error() {
    mesh_failure(
        "solver lu",
        &json!({"solver": "lu"}),
        false,
        "the setting solver = lu is not valid",
    );
}

#[test]
fn mesh_position_tolerance_gives_the_same_error() {
    mesh_failure(
        "position_tolerance",
        &json!({"position_tolerance": 1.0}),
        false,
        "the setting position_tolerance is not supported",
    );
    mesh_failure(
        "position_tolerance of the model",
        &json!({}),
        true,
        "position_tolerance",
    );
}

#[test]
fn mesh_solver_kwargs_give_the_same_settings() {
    for method in MESH_METHODS {
        let kwargs = with_method(
            json!({"solver_kwargs": {"maxiter": 7, "rtol": 1e-5, "atol": 1e-6}}),
            method,
        );
        let Outcome::Built(jobs) = same_check(&format!("{method} solver_kwargs"), kwargs, false)
        else {
            panic!("{method}: the instructions failed");
        };
        let names: Vec<&str> = jobs[0].iter().map(|(n, _)| n.as_str()).collect();
        assert!(
            names.contains(&"rtol") && names.contains(&"atol"),
            "{method}: {names:?}"
        );
    }
}

#[test]
fn mesh_no_settings_give_the_same_settings() {
    // The default `max_iter` depends on the grid of the job, so it is not compared (see
    // `job_settings`). A PLI job has no `max_iter`. A P2 job has 10 times its node count.
    for method in MESH_METHODS {
        let Outcome::Built(jobs) = same_check(
            &format!("{method} no settings"),
            with_method(json!({}), method),
            false,
        ) else {
            panic!("{method}: the instructions failed");
        };
        let has_max_iter = jobs[0].iter().any(|(n, _)| n == "max_iter");
        assert_eq!(has_max_iter, method == "P2", "{method}: max_iter");
    }
    let root = recipe(&with_method(json!({}), "P2"), false);
    let built = engine(&root).fault_instructions("f").expect("fault jobs");
    for job in &built.jobs {
        let nodes = job.mesh.as_ref().expect("mesh job").support.n_nodes();
        let max_iter = job.inputs.settings.iter().find(|(n, _)| n == "max_iter");
        assert_eq!(
            max_iter.map(|(_, v)| v),
            Some(&SettingValue::Int(10 * nodes as i64))
        );
    }
}

#[test]
fn mesh_fault_with_cgw_fails_at_the_recipe_load() {
    // `cgw` is not a key of the settings of a fault.
    for method in MESH_METHODS {
        let mut root = recipe(&json!({}), false);
        root["model"]["features"][1]["settings"] = json!({"interpolatortype": method, "cgw": 0.1});
        let result = Model::from_recipe_str(
            &recipe_yaml(&root),
            false,
            None,
            Arc::new(PanicFactory),
            LoadOptions {
                solved_fields: false,
                threads: 1,
            },
        );
        let reason = match result {
            Ok(_) => panic!("{method}: the recipe loaded"),
            Err(error) => error.to_string(),
        };
        assert!(reason.contains("cgw"), "{method}: {reason}");
    }
}
