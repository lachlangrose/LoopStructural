//! The geometry, the data rows and the jobs of a fault.

use crate::definition::Definition;
use crate::error::ModelError;
use crate::model::build::{FaultShell, Job};

/// The geometry of a fault: the center, the directions and the axis lengths.
#[derive(Debug, Clone, PartialEq)]
pub struct FaultGeometry {
    /// The center of the fault.
    pub center: [f64; 3],
    /// The unit normal of the fault surface.
    pub normal: [f64; 3],
    /// The unit slip direction.
    pub slip: [f64; 3],
    /// The unit strike direction.
    pub strike: [f64; 3],
    /// The major axis length. `None` only for the raw data fallback.
    pub major_axis: Option<f64>,
    /// The minor axis length.
    pub minor_axis: Option<f64>,
    /// The intermediate axis length.
    pub intermediate_axis: Option<f64>,
}

/// The instructions of a fault. They solve nothing.
#[derive(Debug, Clone)]
pub struct FaultInstructions {
    /// The geometry that the engine uses.
    pub geometry: FaultGeometry,
    /// The index, the empty cutters and regions, the profile, the displacement and the steps.
    pub shell: FaultShell,
    /// The jobs of the coordinates 0, 1 and 2.
    pub jobs: [Job; 3],
    /// The messages about settings that have no effect.
    pub warnings: Vec<String>,
}

/// Return the instructions of a fault and the number of excluded data rows.
///
/// This stub always gives `Instructions`.
pub(crate) fn fault_instructions(
    _def: &Definition,
    fault: &str,
    _index: usize,
) -> Result<(FaultInstructions, usize), ModelError> {
    Err(ModelError::Instructions {
        feature: fault.to_string(),
        reason: "the fault instructions are not built yet".to_string(),
    })
}
