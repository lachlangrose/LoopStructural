//! Factory that makes interpolation methods. The model crate does not know a method.

use std::sync::Arc;

use crate::error::CoreError;
use crate::grid::StructuredGrid3D;
use crate::interpolator::Interpolator;
use crate::mesh::{MeshOverrides, TetraSupport};
use crate::transform::RigidTransform;

/// Support that a method uses.
#[derive(Debug, Clone)]
pub enum SupportSpec {
    /// A structured grid, with an optional frame.
    Grid {
        /// The grid.
        grid: StructuredGrid3D,
        /// Transform between world and local coordinates.
        frame: Option<RigidTransform>,
    },
    /// A tetrahedral mesh.
    Tetra(Arc<TetraSupport>),
    /// A tetrahedral mesh with data of the caller.
    TetraWith {
        /// The mesh.
        mesh: Arc<TetraSupport>,
        /// The element search and face data of the caller.
        overrides: MeshOverrides,
    },
}

/// Factory of interpolation methods.
pub trait MethodFactory: Send + Sync {
    /// Make a method. `method` is the name of the method ("fdi", "pli", "p2").
    /// Error `UnsupportedSetting` (setting "method") when the factory has no such method or the support does not fit.
    fn create(
        &self,
        method: &str,
        support: &SupportSpec,
    ) -> Result<Box<dyn Interpolator>, CoreError>;
}
