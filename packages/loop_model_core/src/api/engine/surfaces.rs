//! Surface and block model requests on `Model`.

use super::Model;
use crate::error::ModelError;
use crate::surfaces::{BlockModelRequest, BlockModelResult, Isovalues, SurfaceResult};

/// The error of a request that is not built yet.
fn not_built() -> ModelError {
    ModelError::Recipe {
        path: "surfaces".into(),
        reason: "not built".into(),
    }
}

impl Model {
    /// Make the isosurfaces of one feature (a foliation, coordinate 0 of a fault by the fault
    /// name, or an external feature).
    ///
    /// Parameters
    /// ----------
    /// feature : the feature name.
    /// values : the isovalues.
    /// nodes : the node counts of the surface grid. `None`: the box `nsteps`.
    pub fn isosurfaces(
        &self,
        _feature: &str,
        _values: &Isovalues,
        _nodes: Option<[usize; 3]>,
    ) -> Result<SurfaceResult, ModelError> {
        Err(not_built())
    }

    /// Make the stratigraphic surfaces.
    ///
    /// Parameters
    /// ----------
    /// units : only these units. `None`: all units.
    /// tops : make the top of each unit, else the base.
    /// nodes : the node counts of the surface grid. `None`: the box `nsteps`.
    pub fn stratigraphic_surfaces(
        &self,
        _units: Option<&[String]>,
        _tops: bool,
        _nodes: Option<[usize; 3]>,
    ) -> Result<SurfaceResult, ModelError> {
        Err(not_built())
    }

    /// Make the fault surfaces.
    ///
    /// Parameters
    /// ----------
    /// faults : only these faults. `None`: all faults of the model.
    /// nodes : the node counts of the surface grid. `None`: the box `nsteps`.
    pub fn fault_surfaces(
        &self,
        _faults: Option<&[String]>,
        _nodes: Option<[usize; 3]>,
    ) -> Result<SurfaceResult, ModelError> {
        Err(not_built())
    }

    /// Make a block model.
    ///
    /// Parameters
    /// ----------
    /// request : the cells, the features and the displacement to add.
    pub fn block_model(
        &self,
        _request: &BlockModelRequest,
    ) -> Result<BlockModelResult, ModelError> {
        Err(not_built())
    }

    /// Set the number of threads of the evaluations.
    pub fn set_threads(&mut self, threads: usize) {
        self.threads = threads;
    }
}
