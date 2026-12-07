//! The mesh interpolator.

use std::sync::Arc;

use loop_common_core::error::CoreError;
use loop_common_core::interpolator::{Capabilities, Interpolator, SettingValue, setting};
use loop_common_core::mesh::{Order, TetraSupport};
use loop_common_core::observation::{Observation, ObservationKind};
use loop_common_core::report::SolveReport;
use loop_common_core::support_constraint::{SupportConstraint, SupportConstraintKind};

use super::rows::{MeshSettings, SampleRule};
use super::view::MeshView;

/// Name of the setting for the weight of the steepness rows (P2).
pub const STEEPNESS_WEIGHT: &str = "steepness_weight";
/// Name of the setting for the sample rule, `centroid` or `gauss4` (P2).
pub const SAMPLE_RULE: &str = "sample_rule";

/// Error `UnsupportedConstraint` if the method does not list the constraint `kind`.
fn check_kind(caps: &Capabilities, kind: &str, listed: bool) -> Result<(), CoreError> {
    if listed {
        Ok(())
    } else {
        Err(CoreError::UnsupportedConstraint {
            kind: kind.into(),
            method: caps.method.into(),
        })
    }
}

/// Make the error `InvalidInput`.
fn invalid(constraint: &str, reason: &str) -> CoreError {
    CoreError::InvalidInput {
        constraint: constraint.into(),
        reason: reason.into(),
    }
}

/// Check that a points array holds 3 values for each point. Return the point count.
fn count_points(kind: &str, points: &[f64]) -> Result<usize, CoreError> {
    if !points.len().is_multiple_of(3) {
        return Err(invalid(kind, "points length is not a multiple of 3"));
    }
    Ok(points.len() / 3)
}

/// Check that the array `name` has `n` values.
fn check_len(kind: &str, name: &str, array: &[f64], n: usize) -> Result<(), CoreError> {
    if array.len() != n {
        let reason = format!("{name} has {} values; {n} are needed", array.len());
        return Err(invalid(kind, &reason));
    }
    Ok(())
}

/// Check that all weights are finite and more than 0.
fn check_weights(kind: &str, weights: &[f64]) -> Result<(), CoreError> {
    if weights.iter().all(|w| w.is_finite() && *w > 0.0) {
        Ok(())
    } else {
        Err(invalid(kind, "weight must be finite and more than 0"))
    }
}

/// Check that no bound is NaN and that `lower <= upper`. A bound can be infinite.
fn check_bounds(kind: &str, lower: &[f64], upper: &[f64]) -> Result<(), CoreError> {
    // A comparison with NaN is false.
    if lower.iter().zip(upper).all(|(l, u)| l <= u) {
        Ok(())
    } else {
        Err(invalid(kind, "a bound is NaN or lower is more than upper"))
    }
}

/// Return the snake case name of an observation kind.
fn observation_kind_name(kind: ObservationKind) -> &'static str {
    match kind {
        ObservationKind::Value => "value",
        ObservationKind::Gradient => "gradient",
        ObservationKind::Normal => "normal",
        ObservationKind::Tangent => "tangent",
        ObservationKind::Interface => "interface",
        ObservationKind::ValueBound => "value_bound",
        ObservationKind::PairBound => "pair_bound",
    }
}

/// Check the array lengths, the weights and the bounds of an observation.
fn check_observation(o: &Observation) -> Result<(), CoreError> {
    let kind = observation_kind_name(o.kind());
    match o {
        Observation::Value {
            points,
            values,
            weights,
        } => {
            let n = count_points(kind, points)?;
            check_len(kind, "values", values, n)?;
            check_len(kind, "weights", weights, n)?;
            check_weights(kind, weights)
        }
        Observation::Gradient {
            points,
            vectors,
            weights,
        }
        | Observation::Normal {
            points,
            vectors,
            weights,
        }
        | Observation::Tangent {
            points,
            vectors,
            weights,
        } => {
            let n = count_points(kind, points)?;
            check_len(kind, "vectors", vectors, 3 * n)?;
            check_len(kind, "weights", weights, n)?;
            check_weights(kind, weights)
        }
        Observation::Interface {
            points,
            ids,
            weight,
        } => {
            let n = count_points(kind, points)?;
            check_len(kind, "ids", ids, n)?;
            check_weights(kind, &[*weight])
        }
        Observation::ValueBound {
            points,
            lower,
            upper,
            weights,
        } => {
            let n = count_points(kind, points)?;
            check_len(kind, "lower", lower, n)?;
            check_len(kind, "upper", upper, n)?;
            check_len(kind, "weights", weights, n)?;
            check_bounds(kind, lower, upper)?;
            check_weights(kind, weights)
        }
        Observation::PairBound {
            points_a,
            points_b,
            lower,
            upper,
            weights,
        } => {
            let n = count_points(kind, points_a)?;
            check_len(kind, "points_b", points_b, 3 * n)?;
            check_len(kind, "lower", lower, n)?;
            check_len(kind, "upper", upper, n)?;
            check_len(kind, "weights", weights, n)?;
            check_bounds(kind, lower, upper)?;
            check_weights(kind, weights)
        }
    }
}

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
        self.check_solved()?;
        todo!()
    }

    /// Error `InvalidInput` for `solution` before `solve`.
    fn check_solved(&self) -> Result<(), CoreError> {
        if self.solution.is_empty() {
            return Err(invalid("solution", "solve has not run"));
        }
        Ok(())
    }
}

impl Interpolator for MeshMethod {
    fn capabilities(&self) -> &Capabilities {
        &self.caps
    }

    fn add_observation(&mut self, o: Observation) -> Result<(), CoreError> {
        let kind = o.kind();
        check_kind(
            &self.caps,
            observation_kind_name(kind),
            self.caps.observations.contains(&kind),
        )?;
        check_observation(&o)?;
        self.observations.push(o);
        Ok(())
    }

    fn add_support_constraint(&mut self, c: SupportConstraint) -> Result<(), CoreError> {
        use SupportConstraintKind as Kind;
        let (kind, name, weight) = match &c {
            SupportConstraint::FixedValues { weight, .. } => {
                (Kind::FixedValues, "fixed_values", *weight)
            }
            SupportConstraint::GradientOrthogonal { weight, .. } => {
                (Kind::GradientOrthogonal, "gradient_orthogonal", *weight)
            }
            SupportConstraint::GradientNorm { weight, .. } => {
                (Kind::GradientNorm, "gradient_norm", *weight)
            }
            SupportConstraint::DirectionalRegularisation { weight, .. } => (
                Kind::DirectionalRegularisation,
                "directional_regularisation",
                *weight,
            ),
        };
        check_kind(
            &self.caps,
            name,
            self.caps.support_constraints.contains(&kind),
        )?;
        check_weights(name, &[weight])?;
        self.supports.push(c);
        Ok(())
    }

    fn set_setting(&mut self, name: &str, value: SettingValue) -> Result<(), CoreError> {
        // The mesh methods have no constant norm. It is permitted to set it off.
        if name == setting::CONSTANT_NORM && value == SettingValue::Bool(false) {
            return Ok(());
        }
        if !self.caps.settings.contains(&name) {
            return Err(CoreError::UnsupportedSetting {
                setting: name.into(),
                method: self.caps.method.into(),
            });
        }
        let non_negative = |v: f64| v.is_finite() && v >= 0.0;
        let cfg = &mut self.cfg;
        match (name, value) {
            (setting::TOL, SettingValue::Float(v)) => cfg.solver.tol = v,
            (setting::MAX_ITER, SettingValue::Int(v)) if v > 0 => {
                cfg.solver.max_iter = v as usize;
            }
            (setting::RIDGE_FACTOR, SettingValue::Float(v)) if non_negative(v) => {
                cfg.ridge_factor = Some(v);
            }
            (setting::REGULARISATION, SettingValue::Float(v)) if non_negative(v) => {
                cfg.regularisation = v;
            }
            (STEEPNESS_WEIGHT, SettingValue::Float(v)) if non_negative(v) => {
                cfg.steepness_weight = v;
            }
            (SAMPLE_RULE, SettingValue::Text(t)) if t == "centroid" => {
                cfg.sample_rule = SampleRule::Centroid;
            }
            (SAMPLE_RULE, SettingValue::Text(t)) if t == "gauss4" => {
                cfg.sample_rule = SampleRule::Gauss4;
            }
            _ => return Err(invalid(name, "wrong type or value")),
        }
        Ok(())
    }

    fn set_start(&mut self, x0: &[f64]) -> Result<(), CoreError> {
        check_len("start", "x0", x0, self.mesh.n_nodes())?;
        if !x0.iter().all(|v| v.is_finite()) {
            return Err(invalid("start", "value is not finite"));
        }
        self.start = Some(x0.to_vec());
        Ok(())
    }

    fn solve(&mut self) -> Result<SolveReport, CoreError> {
        // Read each field, so that the stub gives no `dead_code` warning.
        let _ = (&self.mesh, &self.cfg, &self.observations, &self.supports);
        let _ = &self.start;
        todo!()
    }

    fn values(&self) -> &[f64] {
        &self.solution
    }

    fn evaluate(&self, _points: &[f64]) -> Result<Vec<f64>, CoreError> {
        self.check_solved()?;
        todo!()
    }

    fn evaluate_gradient(&self, _points: &[f64]) -> Result<Vec<f64>, CoreError> {
        self.check_solved()?;
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_kind_rejects_a_kind_that_is_not_listed() {
        let caps = Capabilities {
            method: "pli",
            observations: vec![ObservationKind::Value],
            support_constraints: Vec::new(),
            settings: Vec::new(),
        };
        let check = |kind| {
            let listed = caps.observations.contains(&kind);
            check_kind(&caps, observation_kind_name(kind), listed)
        };
        assert_eq!(check(ObservationKind::Value), Ok(()));
        assert_eq!(
            check(ObservationKind::Tangent),
            Err(CoreError::UnsupportedConstraint {
                kind: "tangent".into(),
                method: "pli".into(),
            })
        );
    }
}
