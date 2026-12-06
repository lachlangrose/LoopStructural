//! Finite-difference interpolation method (FDI) behind the common `Interpolator` trait.

use loop_common_core::error::CoreError;
use loop_common_core::factory::{MethodFactory, SupportSpec};
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::interpolator::{Capabilities, Interpolator, SettingValue};
use loop_common_core::observation::Observation;
use loop_common_core::report::SolveReport;
use loop_common_core::support_constraint::SupportConstraint;
use loop_common_core::transform::RigidTransform;

/// Finite-difference interpolation method on a structured grid.
pub struct FdiMethod {
    /// The structured grid of the support.
    grid: StructuredGrid3D,
    /// Transform between world and local coordinates.
    frame: Option<RigidTransform>,
    /// What the method can do.
    caps: Capabilities,
}

impl FdiMethod {
    /// Make a method on a grid. The optional frame maps world to local coordinates.
    pub fn new(grid: StructuredGrid3D, frame: Option<RigidTransform>) -> Result<Self, CoreError> {
        let _ = (grid, frame);
        todo!()
    }
}

impl Interpolator for FdiMethod {
    fn capabilities(&self) -> &Capabilities {
        let _ = (&self.grid, &self.frame, &self.caps);
        todo!()
    }

    fn add_observation(&mut self, o: Observation) -> Result<(), CoreError> {
        let _ = o;
        todo!()
    }

    fn add_support_constraint(&mut self, c: SupportConstraint) -> Result<(), CoreError> {
        let _ = c;
        todo!()
    }

    fn set_setting(&mut self, name: &str, value: SettingValue) -> Result<(), CoreError> {
        let _ = (name, value);
        todo!()
    }

    fn set_start(&mut self, x0: &[f64]) -> Result<(), CoreError> {
        let _ = x0;
        todo!()
    }

    fn solve(&mut self) -> Result<SolveReport, CoreError> {
        todo!()
    }

    fn values(&self) -> &[f64] {
        todo!()
    }

    fn evaluate(&self, points: &[f64]) -> Result<Vec<f64>, CoreError> {
        let _ = points;
        todo!()
    }

    fn evaluate_gradient(&self, points: &[f64]) -> Result<Vec<f64>, CoreError> {
        let _ = points;
        todo!()
    }
}

/// Factory that makes the finite-difference method.
pub struct Factory;

impl MethodFactory for Factory {
    fn create(
        &self,
        method: &str,
        support: &SupportSpec,
    ) -> Result<Box<dyn Interpolator>, CoreError> {
        let _ = (method, support);
        todo!()
    }
}
