//! The check of the settings that a fault and a foliation share.

use super::rows::DataWeights;
use super::support::DOMAIN_BUFFER;
use crate::error::ModelError;
use crate::recipe::{BoundingBoxEntry, InterpolatorType, Preconditioner, SolverKwargs};
use loop_common_core::interpolator::SettingValue;
use loop_common_core::mesh::Order;

/// The settings of a feature, as the recipe gives them.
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
    pub domain_buffer: Option<f64>,
    pub solver: Option<&'a str>,
    pub solver_kwargs: Option<&'a SolverKwargs>,
    pub position_tolerance: bool,
    pub model_position_tolerance: bool,
    /// Accept solver "lu" (fold frames and folded features, spec 025 FR-013).
    pub allow_lu: bool,
}

/// The settings after the check, with the defaults applied.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CheckedSettings {
    pub order: Option<Order>,
    pub weights: DataWeights,
    pub cgw: Option<f64>,
    pub regularisation: Vec<f64>,
    pub nelements: f64,
    pub buffer: f64,
    pub domain_buffer: f64,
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
pub(crate) fn check_shared(
    feature: &str,
    s: &SharedSettings,
) -> Result<CheckedSettings, ModelError> {
    let error = |reason: String| ModelError::Instructions {
        feature: feature.to_string(),
        reason,
    };
    let order = mesh_order(s.method)
        .map_err(|name| error(format!("the method {name} is not supported")))?;
    let unsupported = [
        (order.is_none() && s.cgw.is_some(), "cgw"),
        (order.is_some() && s.ipw.is_some(), "ipw"),
        (
            order.is_some() && s.solver_kwargs.is_some_and(|k| k.preconditioner.is_some()),
            "preconditioner",
        ),
        (s.position_tolerance, "position_tolerance"),
        (
            s.model_position_tolerance,
            "position_tolerance of the model",
        ),
    ];
    if let Some((_, name)) = unsupported.iter().find(|(given, _)| *given) {
        return Err(error(format!("the setting {name} is not supported")));
    }
    if let Some(solver) = s.solver
        && solver != "cg"
        && solver != "native"
        && !(solver == "lu" && s.allow_lu)
    {
        return Err(error(format!("the setting solver = {solver} is not valid")));
    }
    // A weight that is not valid would remove data or become 0 with no message.
    let mesh_without_cgw = order.is_some() && s.cgw.is_none();
    let weights = [
        ("cpw", s.cpw, false),
        ("npw", s.npw, false),
        ("gpw", s.gpw, false),
        ("tpw", s.tpw, false),
        ("ipw", s.ipw, false),
        ("cgw", s.cgw, true),
    ];
    let regularisation = s
        .regularisation
        .iter()
        .map(|v| ("regularisation", Some(*v), mesh_without_cgw));
    let checked = weights
        .into_iter()
        .chain(regularisation)
        .chain([("tol", s.tol, false)]);
    for (name, value, not_negative) in checked {
        if let Some(v) = value
            && (!v.is_finite() || (not_negative && v < 0.0))
        {
            return Err(error(format!("the setting {name} = {v} is not valid")));
        }
    }
    let nelements = s.nelements.unwrap_or(10_000.0);
    if !(nelements.is_finite() && nelements > 0.0) {
        let reason = format!("the setting nelements = {nelements} is not valid");
        return Err(error(reason));
    }
    let buffer = s.buffer.unwrap_or(0.2);
    let domain_buffer = s.domain_buffer.unwrap_or(DOMAIN_BUFFER);
    for (name, v) in [("buffer", buffer), ("domain_buffer", domain_buffer)] {
        if !(v.is_finite() && v >= 0.0) {
            return Err(error(format!("the setting {name} = {v} is not valid")));
        }
    }
    let [cpw, npw, gpw, tpw, ipw] = [s.cpw, s.npw, s.gpw, s.tpw, s.ipw].map(|w| w.unwrap_or(1.0));
    let regularisation = if s.regularisation.is_empty() {
        vec![1.0]
    } else {
        s.regularisation.to_vec()
    };
    Ok(CheckedSettings {
        order,
        weights: DataWeights {
            cpw,
            npw,
            gpw,
            tpw,
            ipw,
        },
        cgw: s.cgw,
        regularisation,
        nelements,
        buffer,
        domain_buffer,
    })
}

/// Return the solver settings of a job: the names and values for the interpolator.
///
/// `nodes` is the number of nodes of the support. The default `max_iter` is 10 times
/// `nodes` for a grid and for a P2 mesh. A P1 mesh has no default `max_iter`, as in Python.
pub(crate) fn solve_settings(
    kwargs: Option<&SolverKwargs>,
    tol: Option<f64>,
    bbox: &BoundingBoxEntry,
    order: Option<Order>,
    nodes: usize,
) -> Vec<(String, SettingValue)> {
    let default_max_iter = match order {
        Some(Order::P1) => None,
        _ => Some(10 * nodes as i64),
    };
    let max_iter = kwargs.and_then(|k| k.maxiter).or(default_max_iter);
    // The default tolerance is relative to the largest side of the model box.
    let side = (0..3).fold(0.0, |s: f64, k| s.max(bbox.maximum[k] - bbox.origin[k]));
    let tol = SettingValue::Float(tol.unwrap_or(1e-10 * side));
    max_iter
        .map(|n| ("max_iter".to_string(), SettingValue::Int(n)))
        .into_iter()
        .chain([("tol".to_string(), tol)])
        .chain(
            kwargs
                .and_then(|k| k.rtol)
                .map(|v| ("rtol".to_string(), SettingValue::Float(v))),
        )
        .chain(
            kwargs
                .and_then(|k| k.atol)
                .map(|v| ("atol".to_string(), SettingValue::Float(v))),
        )
        .chain(kwargs.and_then(|k| k.preconditioner).map(|p| {
            let name = match p {
                Preconditioner::Jacobi => "jacobi",
                Preconditioner::Multigrid => "multigrid",
            };
            let value = SettingValue::Text(name.to_string());
            ("preconditioner".to_string(), value)
        }))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The settings of a feature that has the solver `lu`.
    fn lu_settings(allow_lu: bool) -> SharedSettings<'static> {
        SharedSettings {
            method: InterpolatorType::FDI,
            cgw: None,
            cpw: None,
            npw: None,
            gpw: None,
            tpw: None,
            ipw: None,
            regularisation: &[],
            tol: None,
            nelements: None,
            buffer: None,
            domain_buffer: None,
            solver: Some("lu"),
            solver_kwargs: None,
            position_tolerance: false,
            model_position_tolerance: false,
            allow_lu,
        }
    }

    /// The solver `lu` is valid with `allow_lu` and gives the present error without it.
    #[test]
    fn lu_needs_allow_lu() {
        assert!(check_shared("f", &lu_settings(true)).is_ok());
        let error = check_shared("f", &lu_settings(false)).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("the setting solver = lu is not valid")
        );
    }
}
