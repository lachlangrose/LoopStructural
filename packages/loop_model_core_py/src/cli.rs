//! The command `loop-model` of the Python package.
//!
//! The command runs the command line of the crate `loop-model-cli` in the process of the
//! interpreter. It needs no second binary.

use std::ffi::OsString;
use std::sync::atomic::AtomicBool;

use pyo3::exceptions::PySystemExit;
use pyo3::prelude::*;

/// Run the command line with `sys.argv[1:]` and raise `SystemExit` with the exit code.
///
/// The run does not hold the GIL. While the build runs, the command asks Python for a
/// pending signal, so Ctrl-C cancels a build.
#[pyfunction]
pub fn _cli_main(py: Python<'_>) -> PyResult<()> {
    let argv: Vec<OsString> = py
        .import("sys")?
        .getattr("argv")?
        .extract::<Vec<OsString>>()?
        .into_iter()
        .skip(1)
        .collect();
    let cancel = AtomicBool::new(false);
    let poll = || Python::attach(|py| py.check_signals().is_err());
    let code = py.detach(|| {
        let mut out = std::io::stdout();
        let mut err = std::io::stderr();
        loop_model_cli::run(argv, &cancel, Some(&poll), &mut out, &mut err)
    });
    // A signal that no poll took must not be lost: give exit code 130 and no KeyboardInterrupt.
    let code = if py.check_signals().is_err() {
        130
    } else {
        code
    };
    Err(PyErr::new::<PySystemExit, _>(code))
}
