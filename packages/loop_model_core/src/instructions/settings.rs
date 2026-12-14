//! The check of the settings that a fault and a foliation share.

use super::rows::DataWeights;
use crate::error::ModelError;
use crate::recipe::{BoundingBoxEntry, InterpolatorType, SolverKwargs};
use loop_common_core::interpolator::SettingValue;
use loop_common_core::mesh::Order;

/// The settings of a feature, as the recipe gives them.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub(crate) struct SharedSettings<'a> {
    pub method: InterpolatorType,
    pub cgw: Option<f64>,
    pub cpw: Option<f64>,
    pub npw: Option<f64>,
    pub gpw: Option<f64>,
    pub tpw: Option<f64>,
    pub ipw: Option<f64>,
    pub regularisation: &'a [f64],
    pub tol: Option<f64>,
    pub nelements: Option<f64>,
    pub buffer: Option<f64>,
    pub solver: Option<&'a str>,
    pub solver_kwargs: Option<&'a SolverKwargs>,
    pub position_tolerance: bool,
    pub model_position_tolerance: bool,
}

/// The settings after the check, with the defaults applied.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CheckedSettings {
    pub order: Option<Order>,
    pub weights: DataWeights,
    pub cgw: Option<f64>,
    pub regularisation: Vec<f64>,
    pub nelements: f64,
    pub buffer: f64,
}

/// Return the order of the mesh of a method. `None` is the finite difference grid. The
/// error is the name of a method that is not supported.
pub(crate) fn mesh_order(method: InterpolatorType) -> Result<Option<Order>, &'static str> {
    match method {
        InterpolatorType::FDI => Ok(None),
        InterpolatorType::PLI | InterpolatorType::P1 => Ok(Some(Order::P1)),
        InterpolatorType::P2 => Ok(Some(Order::P2)),
        InterpolatorType::P2Fold => Err("P2Fold"),
        InterpolatorType::DFI => Err("DFI"),
        InterpolatorType::FdiCn => Err("FDI_CN"),
        InterpolatorType::P1Cn => Err("P1_CN"),
    }
}

/// Check the settings that a fault and a foliation share. Return the settings with the
/// defaults applied, or the error of the first setting that is not valid.
#[allow(dead_code)]
pub(crate) fn check_shared(
    feature: &str,
    s: &SharedSettings,
) -> Result<CheckedSettings, ModelError> {
    let _ = (feature, s);
    todo!()
}

/// Return the solver settings of a job: the names and values for the interpolator.
#[allow(dead_code)]
pub(crate) fn solve_settings(
    kwargs: Option<&SolverKwargs>,
    tol: Option<f64>,
    bbox: &BoundingBoxEntry,
    order: Option<Order>,
    nodes: usize,
) -> Vec<(String, SettingValue)> {
    let _ = (kwargs, tol, bbox, order, nodes);
    todo!()
}
