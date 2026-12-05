//! Sparse row problem for the solver.
//!
//! A `SparseProblem` holds weighted rows of a sparse matrix over `dof`
//! unknowns. The bodies of the methods are stubs.

use crate::error::CoreError;
use crate::report::SolveReport;
use crate::settings::Settings;

/// Sparse least-squares problem in compressed row form.
#[derive(Debug, Clone)]
pub struct SparseProblem {
    #[allow(dead_code)]
    dof: usize,
    #[allow(dead_code)]
    row_ptr: Vec<usize>,
    #[allow(dead_code)]
    cols: Vec<u32>,
    #[allow(dead_code)]
    coefs: Vec<f64>,
    #[allow(dead_code)]
    rhs: Vec<f64>,
    #[allow(dead_code)]
    weights: Vec<f64>,
    #[allow(dead_code)]
    ridge_factor: f64,
    #[allow(dead_code)]
    start: Option<Vec<f64>>,
    warnings: Vec<String>,
}

fn not_implemented() -> CoreError {
    CoreError::Unsupported {
        setting: "not implemented".into(),
    }
}

impl SparseProblem {
    /// Make an empty problem with `dof` unknowns. The default ridge factor is 1e-8.
    pub fn new(dof: usize) -> Result<SparseProblem, CoreError> {
        Ok(SparseProblem {
            dof,
            row_ptr: vec![0],
            cols: Vec::new(),
            coefs: Vec::new(),
            rhs: Vec::new(),
            weights: Vec::new(),
            ridge_factor: 1e-8,
            start: None,
            warnings: Vec::new(),
        })
    }

    /// Add rows of `width` entries each. Return the number of rows added.
    pub fn add_rows(
        &mut self,
        _name: &str,
        _width: usize,
        _cols: &[usize],
        _coefs: &[f64],
        _rhs: &[f64],
        _weights: &[f64],
    ) -> Result<usize, CoreError> {
        Err(not_implemented())
    }

    /// Set the ridge factor.
    pub fn set_ridge_factor(&mut self, _factor: f64) -> Result<(), CoreError> {
        Err(not_implemented())
    }

    /// Set the start vector of the solve.
    pub fn set_start(&mut self, _start: &[f64]) -> Result<(), CoreError> {
        Err(not_implemented())
    }

    /// Return the number of rows.
    pub fn n_rows(&self) -> usize {
        0
    }

    /// Return the warnings that `add_rows` made.
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    /// Solve the problem. Return the solution and the report.
    pub fn solve(self, _s: &Settings) -> Result<(Vec<f64>, SolveReport), CoreError> {
        Err(not_implemented())
    }
}
