//! The error classes of the module and the panic guard.

use std::panic::{AssertUnwindSafe, catch_unwind};

use ::loop_model_core::ModelError;
use ::loop_model_core::model::build::NativeBuildError;
use loop_common_core::error::CoreError as CommonError;
use pyo3::create_exception;
use pyo3::exceptions::{PyException, PyValueError};
use pyo3::prelude::*;

create_exception!(loop_model_core, EngineError, PyException);
create_exception!(loop_model_core, RecipeError, EngineError);
create_exception!(loop_model_core, RecipeVersionError, EngineError);
create_exception!(loop_model_core, NoCallbackError, EngineError);
create_exception!(loop_model_core, CallbackError, EngineError);
create_exception!(loop_model_core, UnknownFeatureError, EngineError);
create_exception!(loop_model_core, DataError, EngineError);
create_exception!(loop_model_core, EditError, EngineError);
create_exception!(loop_model_core, InUseError, EngineError);
create_exception!(loop_model_core, InstructionsError, EngineError);
create_exception!(loop_model_core, UnsupportedEventsError, EngineError);
create_exception!(loop_model_core, NoConvergenceError, EngineError);
create_exception!(loop_model_core, PendingEditsError, EngineError);
create_exception!(loop_model_core, BlockedError, EngineError);
create_exception!(loop_model_core, CoreError, EngineError);
create_exception!(loop_model_core, BuildError, EngineError);
create_exception!(loop_model_core, CancelledError, EngineError);
create_exception!(loop_model_core, EnginePanicError, EngineError);

/// Make the Python error of a `ModelError`. The text is the text of the error.
pub fn to_py(e: &ModelError) -> PyErr {
    let text = e.to_string();
    match e {
        ModelError::Recipe { .. } => RecipeError::new_err(text),
        ModelError::RecipeVersion { .. } => RecipeVersionError::new_err(text),
        ModelError::Cancelled { .. } => CancelledError::new_err(text),
        ModelError::NoCallback { .. } => NoCallbackError::new_err(text),
        ModelError::Callback { .. } => CallbackError::new_err(text),
        ModelError::UnknownFeature { .. } => UnknownFeatureError::new_err(text),
        ModelError::Data { .. } => DataError::new_err(text),
        ModelError::Edit { .. } => EditError::new_err(text),
        ModelError::InUse { .. } => InUseError::new_err(text),
        ModelError::Instructions { .. } => InstructionsError::new_err(text),
        ModelError::UnsupportedEvents { .. } => UnsupportedEventsError::new_err(text),
        ModelError::NoConvergence { .. } => NoConvergenceError::new_err(text),
        ModelError::PendingEdits => PendingEditsError::new_err(text),
        ModelError::Blocked { .. } => BlockedError::new_err(text),
        ModelError::Core(_) => CoreError::new_err(text),
        ModelError::Build(_) => BuildError::new_err(text),
    }
}

/// Run `f`. If it panics, give the panic text as the error.
pub fn guarded<R>(f: impl FnOnce() -> R) -> Result<R, String> {
    catch_unwind(AssertUnwindSafe(f)).map_err(|payload| {
        if let Some(s) = payload.downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = payload.downcast_ref::<String>() {
            s.clone()
        } else {
            "unknown panic".to_string()
        }
    })
}

/// Raise the error class of a `ModelError` of the variant `kind`. For tests only.
#[pyfunction]
pub fn _engine_error_for_test(kind: &str) -> PyResult<()> {
    let s = || "test".to_string();
    let e = match kind {
        "recipe" => ModelError::Recipe {
            path: s(),
            reason: s(),
        },
        "recipe_version" => ModelError::RecipeVersion {
            found: 2,
            supported: 3,
        },
        "no_callback" => ModelError::NoCallback { feature: s() },
        "callback" => ModelError::Callback {
            feature: s(),
            reason: s(),
        },
        "unknown_feature" => ModelError::UnknownFeature { name: s() },
        "data" => ModelError::Data {
            file: s(),
            line: 1,
            column: s(),
            reason: s(),
        },
        "edit" => ModelError::Edit { reason: s() },
        "in_use" => ModelError::InUse {
            name: s(),
            users: vec![s()],
        },
        "instructions" => ModelError::Instructions {
            feature: s(),
            reason: s(),
        },
        "unsupported_events" => ModelError::UnsupportedEvents { events: vec![s()] },
        "no_convergence" => ModelError::NoConvergence { feature: s() },
        "pending_edits" => ModelError::PendingEdits,
        "blocked" => ModelError::Blocked {
            features: vec![s()],
        },
        "core" => ModelError::Core(CommonError::NoConstraints),
        "build" => ModelError::Build(NativeBuildError::Cycle(vec![s()])),
        "cancelled" => ModelError::Cancelled { before: s() },
        _ => {
            return Err(PyValueError::new_err(format!(
                "unknown error kind '{kind}'"
            )));
        }
    };
    Err(to_py(&e))
}

/// Panic inside the guard and raise `EnginePanicError`. For tests only.
#[pyfunction]
pub fn _panic_for_test() -> PyResult<()> {
    match guarded(|| panic!("panic for test")) {
        Ok(()) => Ok(()),
        Err(text) => Err(EnginePanicError::new_err(text)),
    }
}

/// Add the error classes to the module.
pub fn add_to(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("EngineError", py.get_type::<EngineError>())?;
    m.add("RecipeError", py.get_type::<RecipeError>())?;
    m.add("RecipeVersionError", py.get_type::<RecipeVersionError>())?;
    m.add("NoCallbackError", py.get_type::<NoCallbackError>())?;
    m.add("CallbackError", py.get_type::<CallbackError>())?;
    m.add("UnknownFeatureError", py.get_type::<UnknownFeatureError>())?;
    m.add("DataError", py.get_type::<DataError>())?;
    m.add("EditError", py.get_type::<EditError>())?;
    m.add("InUseError", py.get_type::<InUseError>())?;
    m.add("InstructionsError", py.get_type::<InstructionsError>())?;
    m.add(
        "UnsupportedEventsError",
        py.get_type::<UnsupportedEventsError>(),
    )?;
    m.add("NoConvergenceError", py.get_type::<NoConvergenceError>())?;
    m.add("PendingEditsError", py.get_type::<PendingEditsError>())?;
    m.add("BlockedError", py.get_type::<BlockedError>())?;
    m.add("CoreError", py.get_type::<CoreError>())?;
    m.add("BuildError", py.get_type::<BuildError>())?;
    m.add("CancelledError", py.get_type::<CancelledError>())?;
    m.add("EnginePanicError", py.get_type::<EnginePanicError>())?;
    Ok(())
}
