//! Constraint rows of a mesh job.

use crate::model::Model;
use crate::model::build::{Data, Job, MeshJob};

/// One named family of rows, before `SparseProblem::add_rows`.
#[derive(Debug, Clone)]
pub struct RowBlock {
    pub name: String,
    pub width: usize,
    pub cols: Vec<usize>,
    pub coefs: Vec<f64>,
    pub rhs: Vec<f64>,
    pub weights: Vec<f64>,
}

/// Make all rows of a mesh job (data in the local frame, restored). Return the blocks and warnings.
pub fn mesh_rows(
    _view: &Model,
    _job: &Job,
    _mesh: &MeshJob,
    _data: &Data,
    _threads: usize,
) -> (Vec<RowBlock>, Vec<String>) {
    unimplemented!()
}
