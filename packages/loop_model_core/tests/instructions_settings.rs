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
const FAULT_COLUMNS: [&str; 8] = ["X", "Y", "Z", "val", "nx", "ny", "nz", "coord"];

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
fn fdi_no_settings_give_the_same_settings() {
    same_check("no settings", json!({}), false);
}
