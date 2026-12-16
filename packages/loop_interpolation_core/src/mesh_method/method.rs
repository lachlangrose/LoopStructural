//! The mesh interpolator.

use std::sync::Arc;

use loop_common_core::error::CoreError;
use loop_common_core::interpolator::{Capabilities, Interpolator, SettingValue, setting};
use loop_common_core::mesh::{MeshOverrides, Order, TetraSupport};
use loop_common_core::observation::{Observation, ObservationKind};
use loop_common_core::report::{DroppedCount, SolveReport};
use loop_common_core::support_constraint::{SupportConstraint, SupportConstraintKind};

use super::rows::{Assembly, BoundBlock, MeshSettings, RowBlock, SampleRule};
use super::view::MeshView;
use super::{bounds, evaluate, points, regularise, support};
use crate::sparse::SparseProblem;

/// Name of the setting for the weight of the steepness rows (P2).
pub const STEEPNESS_WEIGHT: &str = "steepness_weight";
/// Name of the setting for the sample rule, `centroid` or `gauss4` (P2).
pub const SAMPLE_RULE: &str = "sample_rule";
/// Name of the setting for the stop rule of Python (`true` or `false`, off by default).
///
/// When it is on, CG stops on the Jacobi-scaled residual: `||S r|| <= max(rtol * ||S rhs||,
/// atol)` with `S = diag^(-1/2)`. The model builder sets it on for the fault jobs on a mesh
/// only. The method accepts it, but `capabilities().settings` does not list it.
pub const SCALED_STOP: &str = "scaled_stop";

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
            ..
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

/// Add the counts of the entries with the same name. Keep the order of the first entries.
fn merge_dropped(entries: Vec<DroppedCount>) -> Vec<DroppedCount> {
    let mut merged: Vec<DroppedCount> = Vec::new();
    for d in entries {
        match merged.iter_mut().find(|x| x.constraint == d.constraint) {
            Some(x) => x.count += d.count,
            None => merged.push(d),
        }
    }
    merged
}

/// Return the root of `i` in the union-find forest `parent`, and make the path shorter.
fn root(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

/// Return one warning for each part of the mesh that has no data row on any of its nodes.
///
/// A part is a set of elements that shared faces connect. The parts have the numbers
/// 0, 1, ... in the order of their first element. `data` and `bounds` are the data rows.
/// The blocks of the directional regularisation in `data` are not data.
fn part_warnings(v: &MeshView, data: &[RowBlock], bounds: &[BoundBlock]) -> Vec<String> {
    let mut has_data = vec![false; v.n_nodes()];
    let cols = data
        .iter()
        .filter(|b| !b.name.starts_with(support::DIRECTIONAL_BLOCK))
        .map(|b| &b.cols);
    for &c in cols.chain(bounds.iter().map(|b| &b.cols)).flatten() {
        has_data[c] = true;
    }
    let mut parent: Vec<usize> = (0..v.n_elements()).collect();
    for &[a, b] in &v.faces().pairs {
        let (a, b) = (root(&mut parent, a as usize), root(&mut parent, b as usize));
        // The root of a part is its first element.
        parent[a.max(b)] = a.min(b);
    }
    let mut part_has_data = vec![false; v.n_elements()];
    for e in 0..v.n_elements() {
        if v.element(e).iter().any(|&n| has_data[n as usize]) {
            part_has_data[root(&mut parent, e)] = true;
        }
    }
    (0..v.n_elements())
        .filter(|&e| root(&mut parent, e) == e)
        .enumerate()
        .filter(|&(_, e)| !part_has_data[e])
        .map(|(k, e)| format!("mesh part {k} (first element {e}) has no constraint"))
        .collect()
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
    /// The value of the setting `SCALED_STOP`.
    scaled_stop: bool,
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
            setting::RTOL,
            setting::ATOL,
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
            scaled_stop: false,
        })
    }

    /// Use the element search and the face data of the caller in place of those of the
    /// mesh. All rows and all evaluations use them.
    ///
    /// Error `InvalidInput` for `support` if the data does not fit the mesh.
    pub fn with_overrides(mut self, overrides: MeshOverrides) -> Result<MeshMethod, CoreError> {
        self.mesh
            .set_overrides(overrides)
            .map_err(|reason| invalid("support", &reason))?;
        Ok(self)
    }

    /// Second derivative at points: 3n values in, 6n values out, in the order
    /// `[xx, xy, xz, yy, yz, zz]`. The points and the results are in the local frame of the
    /// support. A point outside the mesh gives NaN.
    ///
    /// Error `InvalidInput` before `solve` or for a bad length of `points`.
    /// Error `UnsupportedSetting` for a P1 method.
    pub fn evaluate_d2(&self, points: &[f64]) -> Result<Vec<f64>, CoreError> {
        self.check_solved()?;
        if self.mesh.order() != Order::P2 {
            return Err(CoreError::UnsupportedSetting {
                setting: "evaluate_d2".into(),
                method: self.caps.method.into(),
            });
        }
        count_points("points", points)?;
        Ok(evaluate::second_derivatives(
            &self.mesh,
            &self.solution,
            points,
        ))
    }

    /// Return the name and the row weights of each block of rows, in the order of the
    /// assembly. For tests that compare the rows with Python (spec 029 SC-005).
    #[doc(hidden)]
    pub fn row_weights(&self) -> Result<Vec<(String, Vec<f64>)>, CoreError> {
        let asm = self.assemble()?;
        Ok(asm
            .blocks
            .into_iter()
            .map(|b| (b.name, b.weights))
            .collect())
    }

    /// Make all rows: regularisation, observations, support constraints. Add the part
    /// warnings.
    fn assemble(&self) -> Result<Assembly, CoreError> {
        let mut asm = Assembly {
            blocks: regularise::regularisation_rows(&self.mesh, &self.cfg),
            ..Assembly::default()
        };
        let n_regularisation = asm.blocks.len();
        for o in &self.observations {
            match o.kind() {
                ObservationKind::ValueBound | ObservationKind::PairBound => {
                    bounds::bound_rows(&self.mesh, o, &mut asm);
                }
                _ => points::observation_rows(&self.mesh, o, &mut asm),
            }
        }
        for c in &self.supports {
            support::support_rows(&self.mesh, &self.cfg, c, &mut asm)?;
        }
        let data = &asm.blocks[n_regularisation..];
        let parts = part_warnings(&self.mesh, data, &asm.bounds);
        asm.warnings.extend(parts);
        Ok(asm)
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
        if name == SCALED_STOP {
            let SettingValue::Bool(on) = value else {
                return Err(invalid(name, "wrong type or value"));
            };
            self.scaled_stop = on;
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
            (setting::RTOL, SettingValue::Float(v)) if non_negative(v) => {
                cfg.solver.rtol = Some(v);
            }
            (setting::ATOL, SettingValue::Float(v)) if non_negative(v) => {
                cfg.solver.atol = Some(v);
            }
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

    /// Solve the least-squares problem of the rows, with the bounds if there are some.
    ///
    /// The start is the vector of `set_start`, or the last solution. A solve that does not
    /// converge is not an error: the method keeps the last iterate and gives a warning.
    fn solve(&mut self) -> Result<SolveReport, CoreError> {
        let asm = self.assemble()?;
        if asm.blocks.is_empty() && asm.bounds.is_empty() && self.cfg.regularisation <= 0.0 {
            return Err(CoreError::NoConstraints);
        }
        let mut problem = SparseProblem::new(self.mesh.n_nodes())?;
        for b in &asm.blocks {
            problem.add_rows(&b.name, b.width, &b.cols, &b.coefs, &b.rhs, &b.weights)?;
        }
        for b in &asm.bounds {
            problem.add_bounds(&b.name, b.width, &b.cols, &b.coefs, &b.lower, &b.upper)?;
        }
        if let Some(factor) = self.cfg.ridge_factor {
            problem.set_ridge_factor(factor)?;
        }
        if let Some(x0) = &self.start {
            problem.set_start(x0)?;
        } else if !self.solution.is_empty() {
            problem.set_start(&self.solution)?;
        }
        problem.set_scaled_stop(self.scaled_stop);
        let bounded = problem.n_bounds() > 0;
        let (solution, mut report) = if self.mesh.order() == Order::P1 {
            problem.solve_assembled(&self.cfg.solver)?
        } else {
            problem.solve_bounded(&self.cfg.solver)?
        };
        // `solve_bounded` makes its own warning.
        if !report.converged && !bounded {
            report.warnings.push(format!(
                "cg did not converge: iterations={}, residual={:e}",
                report.iterations, report.residual
            ));
        }
        report.warnings.splice(0..0, asm.warnings);
        report.dropped = merge_dropped(asm.dropped);
        self.start = None;
        self.solution = solution;
        Ok(report)
    }

    fn values(&self) -> &[f64] {
        &self.solution
    }

    fn evaluate(&self, points: &[f64]) -> Result<Vec<f64>, CoreError> {
        self.check_solved()?;
        count_points("points", points)?;
        Ok(evaluate::values(&self.mesh, &self.solution, points))
    }

    fn evaluate_gradient(&self, points: &[f64]) -> Result<Vec<f64>, CoreError> {
        self.check_solved()?;
        count_points("points", points)?;
        Ok(evaluate::gradients(&self.mesh, &self.solution, points))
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
