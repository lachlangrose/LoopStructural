//! The mesh interpolator.

use std::sync::Arc;

use loop_common_core::error::CoreError;
use loop_common_core::interpolator::{Capabilities, Interpolator, SettingValue, setting};
use loop_common_core::mesh::{Order, TetraSupport};
use loop_common_core::observation::{Observation, ObservationKind};
use loop_common_core::report::SolveReport;
use loop_common_core::support_constraint::{SupportConstraint, SupportConstraintKind};

use super::rows::MeshSettings;
use super::view::MeshView;

/// Name of the setting for the weight of the steepness rows (P2).
pub const STEEPNESS_WEIGHT: &str = "steepness_weight";
/// Name of the setting for the sample rule, `centroid` or `gauss4` (P2).
pub const SAMPLE_RULE: &str = "sample_rule";

/// Interpolator on a tetrahedral mesh.
pub struct MeshMethod {
    mesh: MeshView,
    caps: Capabilities,
    cfg: MeshSettings,
    observations: Vec<Observation>,
    supports: Vec<SupportConstraint>,
    start: Option<Vec<f64>>,
    solution: Vec<f64>,
}

/// Piecewise linear interpolator (P1 mesh).
pub type PliMethod = MeshMethod;

/// Quadratic interpolator (P2 mesh).
pub type P2Method = MeshMethod;

impl MeshMethod {
    /// Make a PLI method. Error `InvalidInput` for `mesh` if the mesh order is not P1.
    pub fn new_pli(mesh: Arc<TetraSupport>) -> Result<MeshMethod, CoreError> {
        Self::new(mesh, Order::P1)
    }

    /// Make a P2 method. Error `InvalidInput` for `mesh` if the mesh order is not P2.
    pub fn new_p2(mesh: Arc<TetraSupport>) -> Result<MeshMethod, CoreError> {
        Self::new(mesh, Order::P2)
    }

    fn new(mesh: Arc<TetraSupport>, order: Order) -> Result<MeshMethod, CoreError> {
        let method = match order {
            Order::P1 => "pli",
            Order::P2 => "p2",
        };
        if mesh.order() != order {
            return Err(CoreError::InvalidInput {
                constraint: "mesh".into(),
                reason: format!("the method {method} needs a mesh of order {order:?}"),
            });
        }
        let mut settings = vec![
            setting::TOL,
            setting::MAX_ITER,
            setting::RIDGE_FACTOR,
            setting::REGULARISATION,
        ];
        if order == Order::P2 {
            settings.extend([STEEPNESS_WEIGHT, SAMPLE_RULE]);
        }
        let caps = Capabilities {
            method,
            observations: vec![
                ObservationKind::Value,
                ObservationKind::Gradient,
                ObservationKind::Normal,
                ObservationKind::Tangent,
                ObservationKind::Interface,
                ObservationKind::ValueBound,
                ObservationKind::PairBound,
            ],
            support_constraints: vec![
                SupportConstraintKind::FixedValues,
                SupportConstraintKind::GradientOrthogonal,
                SupportConstraintKind::GradientNorm,
                SupportConstraintKind::DirectionalRegularisation,
            ],
            settings,
        };
        Ok(MeshMethod {
            mesh: MeshView::new(mesh),
            caps,
            cfg: MeshSettings::default(),
            observations: Vec::new(),
            supports: Vec::new(),
            start: None,
            solution: Vec::new(),
        })
    }

    /// Second derivative at points: 3n values in, 6n values out.
    pub fn evaluate_d2(&self, _points: &[f64]) -> Result<Vec<f64>, CoreError> {
        todo!()
    }
}

impl Interpolator for MeshMethod {
    fn capabilities(&self) -> &Capabilities {
        &self.caps
    }

    fn add_observation(&mut self, _o: Observation) -> Result<(), CoreError> {
        todo!()
    }

    fn add_support_constraint(&mut self, _c: SupportConstraint) -> Result<(), CoreError> {
        todo!()
    }

    fn set_setting(&mut self, _name: &str, _value: SettingValue) -> Result<(), CoreError> {
        todo!()
    }

    fn set_start(&mut self, _x0: &[f64]) -> Result<(), CoreError> {
        todo!()
    }

    fn solve(&mut self) -> Result<SolveReport, CoreError> {
        // Read each field, so that the stub gives no `dead_code` warning.
        let _ = (&self.mesh, &self.cfg, &self.observations, &self.supports);
        let _ = (&self.start, &self.solution);
        todo!()
    }

    fn values(&self) -> &[f64] {
        todo!()
    }

    fn evaluate(&self, _points: &[f64]) -> Result<Vec<f64>, CoreError> {
        todo!()
    }

    fn evaluate_gradient(&self, _points: &[f64]) -> Result<Vec<f64>, CoreError> {
        todo!()
    }
}
