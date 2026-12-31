//! Python bindings (PyO3).
//!
//! `Interpolator` wraps the shared interpolation interface.

mod interpolator;

use pyo3::exceptions::{PyMemoryError, PyNotImplementedError, PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};

use ::loop_interpolation_core::{BoundKind, CoreError, SolveReport};

/// Make a Python error from a core error. The text of the error stays.
fn map_err(e: CoreError) -> PyErr {
    let text = e.to_string();
    match e {
        CoreError::InvalidInput { .. }
        | CoreError::GridTooSmall { .. }
        | CoreError::GridTooLarge { .. }
        | CoreError::NoConstraints
        | CoreError::PointOutsideGrid { .. } => PyValueError::new_err(text),
        CoreError::OutOfMemory { .. } | CoreError::OverBudget { .. } => {
            PyMemoryError::new_err(text)
        }
        CoreError::Infeasible { worst } => {
            let rows: Vec<String> = worst
                .iter()
                .map(|w| {
                    let kind = match w.kind {
                        BoundKind::Value => "value",
                        BoundKind::Pair => "pair",
                    };
                    format!("{kind}[{}] violation {:e}", w.index, w.violation)
                })
                .collect();
            PyRuntimeError::new_err(format!("{text}: {}", rows.join("; ")))
        }
        CoreError::SolveRunning | CoreError::Cancelled => PyRuntimeError::new_err(text),
        CoreError::Unsupported { .. }
        | CoreError::UnsupportedConstraint { .. }
        | CoreError::UnsupportedSetting { .. } => PyNotImplementedError::new_err(text),
    }
}

/// Make a Python dict from a solve report.
fn report_dict<'py>(py: Python<'py>, r: &SolveReport) -> PyResult<Bound<'py, PyDict>> {
    let d = PyDict::new(py);
    d.set_item("converged", r.converged)?;
    d.set_item("iterations", r.iterations)?;
    d.set_item("residual", r.residual)?;
    d.set_item("max_violation", r.max_violation)?;
    d.set_item("peak_bytes", r.peak_bytes)?;
    d.set_item("warnings", PyList::new(py, &r.warnings)?)?;
    Ok(d)
}

#[pymodule]
fn loop_interpolation_core(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<interpolator::PyInterpolator>()?;
    Ok(())
}
