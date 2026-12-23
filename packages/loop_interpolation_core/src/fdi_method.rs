//! Finite-difference interpolation method (FDI) behind the common `Interpolator` trait.

use loop_common_core::error::CoreError;
use loop_common_core::factory::{MethodFactory, SupportSpec};
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::interpolator::{Capabilities, Interpolator, SettingValue, setting};
use loop_common_core::observation::{Observation, ObservationKind};
use loop_common_core::report::{DroppedCount, SolveReport};
use loop_common_core::support_constraint::{SupportConstraint, SupportConstraintKind};
use loop_common_core::support_rules::{drop_report, finite_locations};
use loop_common_core::transform::RigidTransform;

use crate::field::Field;
use crate::interpolator::{BorderRegularisationWeights, RegularisationWeights};
use crate::problem::Problem;
use crate::settings::{Precision, Settings};

/// Name of the method.
const METHOD: &str = "fdi";

/// Names of the settings for the six weights of the regulariser: dxx, dyy, dzz, dxy, dxz, dyz.
const REGULARISATION_NAMES: [&str; 6] = [
    "regularisation_dxx",
    "regularisation_dyy",
    "regularisation_dzz",
    "regularisation_dxy",
    "regularisation_dxz",
    "regularisation_dyz",
];

/// Names of the settings for the three weights of the border regulariser: dx, dy, dz.
const BORDER_NAMES: [&str; 3] = ["border_dx", "border_dy", "border_dz"];

/// Names of the settings that go straight into the solver `Settings`.
/// `budget_bytes` is an integer or `false`. `inner_max_iter` is an integer.
/// The others are floats.
const SOLVER_NAMES: [&str; 6] = [
    "budget_bytes",
    "rho",
    "inner_max_iter",
    "inner_tol",
    "admm_abs_tol",
    "admm_rel_tol",
];

/// Name of the setting for the number of grids of a coarse-to-fine solve. The
/// support grid counts, so 1 is a plain solve.
const MULTIGRID_LEVELS: &str = "multigrid_levels";

/// Smallest number of cells on an axis after `coarsen`.
const MIN_COARSE_CELLS: usize = 4;

/// Return a grid of the same extent with half of the cells on each axis, or
/// `None` if no axis can lose cells.
fn coarsen(g: &StructuredGrid3D) -> Option<StructuredGrid3D> {
    let mut coarse = *g;
    for a in 0..3 {
        let cells = g.nsteps[a].saturating_sub(1);
        let half = cells.div_ceil(2);
        if half >= MIN_COARSE_CELLS {
            coarse.nsteps[a] = half + 1;
            coarse.step_vector[a] = g.step_vector[a] * cells as f64 / half as f64;
        }
    }
    (coarse.nsteps != g.nsteps).then_some(coarse)
}

/// Return the values of `field` at the nodes of `fine`, a grid of the same extent.
fn prolong(mut field: Field, fine: &StructuredGrid3D) -> Vec<f64> {
    // With the origin at zero, a large origin cannot round a border node out of the grid.
    field.grid.origin = [0.0; 3];
    (0..fine.n_nodes())
        .map(|flat| {
            let (i, j, k) = fine.node_ijk(flat);
            field.value(std::array::from_fn(|a| {
                [i, j, k][a] as f64 * fine.step_vector[a]
            }))
        })
        .collect()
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

/// Return the snake case name of a support constraint kind.
fn support_kind_name(kind: SupportConstraintKind) -> &'static str {
    match kind {
        SupportConstraintKind::FixedValues => "fixed_values",
        SupportConstraintKind::GradientOrthogonal => "gradient_orthogonal",
        SupportConstraintKind::GradientNorm => "gradient_norm",
        SupportConstraintKind::DirectionalRegularisation => "directional_regularisation",
    }
}

/// Finite-difference interpolation method on a structured grid.
pub struct FdiMethod {
    /// The structured grid of the support.
    grid: StructuredGrid3D,
    /// Transform between world and local coordinates. Only the support constraints use it.
    frame: Option<RigidTransform>,
    /// What the method can do.
    caps: Capabilities,
    /// The observations. A second solve builds the problem again from them.
    observations: Vec<Observation>,
    /// The support constraints. A second solve builds the rows again from them.
    support_constraints: Vec<SupportConstraint>,
    /// Settings of the solver.
    settings: Settings,
    /// Ridge factor. `None`: the default of the problem.
    ridge_factor: Option<f64>,
    /// Weights of the main regulariser. `None`: the default of the problem.
    regularisation: Option<RegularisationWeights>,
    /// Weights of the border regulariser. `None`: the default of the problem.
    border: Option<BorderRegularisationWeights>,
    /// Number of grids of a coarse-to-fine solve. 1: only the support grid.
    multigrid_levels: usize,
    /// Start vector. `None`: start from the last solution, or from zero.
    start: Option<Vec<f64>>,
    /// The solved field. `None` before the first solve.
    field: Option<Field>,
    /// The solved node values as `f64`. Empty before the first solve.
    values: Vec<f64>,
}

impl FdiMethod {
    /// Make a method on a grid. The optional frame maps world to local coordinates.
    pub fn new(grid: StructuredGrid3D, frame: Option<RigidTransform>) -> Result<Self, CoreError> {
        let caps = Capabilities {
            method: METHOD,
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
            settings: vec![
                setting::TOL,
                setting::RTOL,
                setting::ATOL,
                setting::MAX_ITER,
                setting::PRECISION,
                setting::RIDGE_FACTOR,
                setting::REGULARISATION,
                REGULARISATION_NAMES[0],
                REGULARISATION_NAMES[1],
                REGULARISATION_NAMES[2],
                REGULARISATION_NAMES[3],
                REGULARISATION_NAMES[4],
                REGULARISATION_NAMES[5],
                BORDER_NAMES[0],
                BORDER_NAMES[1],
                BORDER_NAMES[2],
                SOLVER_NAMES[0],
                SOLVER_NAMES[1],
                SOLVER_NAMES[2],
                SOLVER_NAMES[3],
                SOLVER_NAMES[4],
                SOLVER_NAMES[5],
                MULTIGRID_LEVELS,
            ],
        };
        Ok(Self {
            grid,
            frame,
            caps,
            observations: Vec::new(),
            support_constraints: Vec::new(),
            settings: Settings::default(),
            ridge_factor: None,
            regularisation: None,
            border: None,
            multigrid_levels: 1,
            start: None,
            field: None,
            values: Vec::new(),
        })
    }

    /// Return the error for a setting that has a wrong type or value.
    fn bad_setting(name: &str, reason: &str) -> CoreError {
        CoreError::InvalidInput {
            constraint: name.to_string(),
            reason: reason.to_string(),
        }
    }

    /// Return the local and the world coordinates of all nodes of `g`, x index fastest.
    fn node_points(&self, g: &StructuredGrid3D) -> (Vec<f64>, Vec<f64>) {
        let n = g.n_nodes();
        let mut local = Vec::with_capacity(3 * n);
        let mut world = Vec::with_capacity(3 * n);
        for flat in 0..n {
            let (i, j, k) = g.node_ijk(flat);
            let l: [f64; 3] =
                std::array::from_fn(|a| g.origin[a] + [i, j, k][a] as f64 * g.step_vector[a]);
            let w = self.frame.map_or(l, |f| f.to_world(l));
            local.extend_from_slice(&l);
            world.extend_from_slice(&w);
        }
        (local, world)
    }

    /// Return the local and the world coordinates of all cell centres of `g`, x index fastest.
    fn cell_centre_points(&self, g: &StructuredGrid3D) -> (Vec<f64>, Vec<f64>) {
        let n: [usize; 3] = std::array::from_fn(|a| g.nsteps[a].saturating_sub(1));
        let mut local = Vec::with_capacity(3 * n[0] * n[1] * n[2]);
        let mut world = Vec::with_capacity(3 * n[0] * n[1] * n[2]);
        for k in 0..n[2] {
            for j in 0..n[1] {
                for i in 0..n[0] {
                    let l: [f64; 3] = std::array::from_fn(|a| {
                        g.origin[a] + ([i, j, k][a] as f64 + 0.5) * g.step_vector[a]
                    });
                    let w = self.frame.map_or(l, |f| f.to_world(l));
                    local.extend_from_slice(&l);
                    world.extend_from_slice(&w);
                }
            }
        }
        (local, world)
    }

    /// Add the rows of one support constraint at the nodes of `g`, or at the cell
    /// centres for `GradientNorm`.
    /// Return the name of the constraint kind and the count of dropped points.
    fn add_support_rows(
        &self,
        p: &mut Problem,
        g: &StructuredGrid3D,
        c: &SupportConstraint,
    ) -> Result<(&'static str, usize), CoreError> {
        let (local, world) = if matches!(c, SupportConstraint::GradientNorm { .. }) {
            self.cell_centre_points(g)
        } else {
            self.node_points(g)
        };
        match c {
            SupportConstraint::FixedValues {
                reference,
                scale,
                region,
                weight,
            } => {
                // A node outside the region has no row and is not counted.
                let inside: Vec<usize> = region
                    .try_contains(&world)?
                    .iter()
                    .enumerate()
                    .filter(|&(_, &b)| b)
                    .map(|(i, _)| i)
                    .collect();
                let w: Vec<f64> = inside
                    .iter()
                    .flat_map(|&i| world[3 * i..3 * i + 3].to_vec())
                    .collect();
                let values = reference.try_values(&w)?;
                let (kept, dropped) = finite_locations(&values);
                let mut points = Vec::with_capacity(3 * kept.len());
                let mut v = Vec::with_capacity(kept.len());
                for &q in &kept {
                    let i = inside[q];
                    points.extend_from_slice(&local[3 * i..3 * i + 3]);
                    v.push(values[q] * scale);
                }
                if !kept.is_empty() {
                    p.add_value(&points, &v, &vec![*weight; kept.len()])?;
                }
                Ok(("fixed_values", dropped))
            }
            SupportConstraint::GradientOrthogonal { vectors, weight } => {
                let grads = vectors.try_vectors(&world)?;
                // A vector that is not finite or has no length gives NaN: it is dropped.
                let norms: Vec<f64> = grads
                    .chunks(3)
                    .map(|g| {
                        let n = g.iter().map(|x| x * x).sum::<f64>().sqrt();
                        if n == 0.0 { f64::NAN } else { n }
                    })
                    .collect();
                let (kept, dropped) = finite_locations(&norms);
                let mut points = Vec::with_capacity(3 * kept.len());
                let mut v = Vec::with_capacity(3 * kept.len());
                for &i in &kept {
                    points.extend_from_slice(&local[3 * i..3 * i + 3]);
                    let u: [f64; 3] = std::array::from_fn(|a| grads[3 * i + a] / norms[i]);
                    let u = self.frame.map_or(u, |f| f.vector_to_local(u));
                    v.extend_from_slice(&u);
                }
                if !kept.is_empty() {
                    p.add_tangent(&points, &v, &vec![*weight; kept.len()])?;
                }
                Ok(("gradient_orthogonal", dropped))
            }
            SupportConstraint::DirectionalRegularisation { directions, weight } => {
                let mut d = directions.try_vectors(&world)?;
                // The evaluator gives world vectors. The problem needs local vectors.
                if let Some(f) = self.frame {
                    for v in d.chunks_mut(3) {
                        if v.iter().all(|x| x.is_finite()) {
                            let l = f.vector_to_local([v[0], v[1], v[2]]);
                            v.copy_from_slice(&l);
                        }
                    }
                }
                // A node without a finite direction gets a zero direction: no row there.
                let finite: Vec<f64> = d
                    .chunks(3)
                    .map(|v| {
                        if v.iter().all(|x| x.is_finite()) {
                            0.0
                        } else {
                            f64::NAN
                        }
                    })
                    .collect();
                let (_, dropped) = finite_locations(&finite);
                for (v, f) in d.chunks_mut(3).zip(&finite) {
                    if f.is_nan() {
                        v.fill(0.0);
                    }
                }
                p.add_directional_regularisation(&d, *weight)?;
                Ok(("directional_regularisation", dropped))
            }
            SupportConstraint::GradientNorm { vectors, weight } => {
                let t = vectors.try_vectors(&world)?;
                // A vector that is not finite or has no length gives NaN: it is dropped.
                let norms: Vec<f64> = t
                    .chunks(3)
                    .map(|g| {
                        let n = g.iter().map(|x| x * x).sum::<f64>().sqrt();
                        if n.is_finite() && n != 0.0 {
                            n
                        } else {
                            f64::NAN
                        }
                    })
                    .collect();
                let (kept, dropped) = finite_locations(&norms);
                let mut points = Vec::with_capacity(3 * kept.len());
                let mut v = Vec::with_capacity(3 * kept.len());
                for &i in &kept {
                    points.extend_from_slice(&local[3 * i..3 * i + 3]);
                    // A rigid transform keeps the length, so the rate does not change.
                    let u: [f64; 3] = std::array::from_fn(|a| t[3 * i + a]);
                    let u = self.frame.map_or(u, |f| f.vector_to_local(u));
                    v.extend_from_slice(&u);
                }
                if !kept.is_empty() {
                    p.add_gradient_rate(&points, &v, &vec![*weight; kept.len()])?;
                }
                Ok(("gradient_norm", dropped))
            }
        }
    }

    /// Make the problem with all observations and support constraints on the grid `g`.
    /// Also return the counts of the dropped locations.
    fn problem_on(&self, g: &StructuredGrid3D) -> Result<(Problem, Vec<DroppedCount>), CoreError> {
        let mut p = Problem::new(g.origin, g.nsteps, g.step_vector)?;
        if let Some(r) = self.ridge_factor {
            p.set_ridge_factor(r)?;
        }
        if let Some(w) = self.regularisation {
            p.set_regularisation(w);
        }
        if let Some(w) = self.border {
            p.set_border_regularisation(w);
        }
        for o in &self.observations {
            match o {
                Observation::Value {
                    points,
                    values,
                    weights,
                } => p.add_value(points, values, weights)?,
                Observation::Gradient {
                    points,
                    vectors,
                    weights,
                } => p.add_gradient(points, vectors, weights)?,
                Observation::Normal {
                    points,
                    vectors,
                    weights,
                } => p.add_normal(points, vectors, weights)?,
                Observation::Tangent {
                    points,
                    vectors,
                    weights,
                    ..
                } => p.add_tangent(points, vectors, weights)?,
                Observation::Interface {
                    points,
                    ids,
                    weight,
                } => p.add_interface(points, ids, *weight)?,
                Observation::ValueBound {
                    points,
                    lower,
                    upper,
                    weights,
                } => p.add_value_bound(points, lower, upper, weights)?,
                Observation::PairBound {
                    points_a,
                    points_b,
                    lower,
                    upper,
                    weights,
                } => p.add_pair_bound(points_a, points_b, lower, upper, weights)?,
            }
        }
        let mut dropped: Vec<DroppedCount> = Vec::new();
        for c in &self.support_constraints {
            let (name, count) = self.add_support_rows(&mut p, g, c)?;
            if let Some(d) = drop_report(name, count) {
                match dropped.iter_mut().find(|x| x.constraint == d.constraint) {
                    Some(x) => x.count += d.count,
                    None => dropped.push(d),
                }
            }
        }
        Ok((p, dropped))
    }

    /// Solve on the coarser grids, the coarsest first. Each field, with the
    /// multipliers of the bounds, is the start of the next finer grid. Return the
    /// start for the support grid, or `None` if there is none.
    ///
    /// A coarse field is only a start value. So an error there (for example, bounds
    /// that a coarse grid cannot satisfy) gives a warning and does not stop the solve.
    fn coarse_start(&self, warnings: &mut Vec<String>) -> Option<(Vec<f64>, Vec<f64>)> {
        let mut grids = vec![self.grid];
        while grids.len() < self.multigrid_levels {
            let Some(g) = coarsen(&grids[grids.len() - 1]) else {
                break;
            };
            grids.push(g);
        }
        let mut start: Option<(Vec<f64>, Vec<f64>)> = None;
        for pair in grids.windows(2).rev() {
            let (fine, coarse) = (&pair[0], &pair[1]);
            let solved = self.problem_on(coarse).and_then(|(mut p, _)| {
                if let Some((x0, multipliers)) = start.take() {
                    p.set_start(&x0)?;
                    p.multipliers = multipliers;
                }
                p.solve_with_multipliers(self.settings.clone())
            });
            start = match solved {
                Ok((field, _, multipliers)) => Some((prolong(field, fine), multipliers)),
                Err(e) => {
                    let n = coarse.nsteps;
                    warnings.push(format!("multigrid: the solve on {n:?} nodes failed: {e}"));
                    None
                }
            }
            .filter(|(x, m)| x.iter().chain(m).all(|v| v.is_finite()));
        }
        start
    }

    /// Return the solved field, or an error before the first solve.
    fn field(&self) -> Result<&Field, CoreError> {
        self.field.as_ref().ok_or_else(|| CoreError::InvalidInput {
            constraint: "evaluate".to_string(),
            reason: "solve has not run".to_string(),
        })
    }
}

impl Interpolator for FdiMethod {
    fn capabilities(&self) -> &Capabilities {
        &self.caps
    }

    fn add_observation(&mut self, o: Observation) -> Result<(), CoreError> {
        let kind = o.kind();
        if !self.caps.observations.contains(&kind) {
            return Err(CoreError::UnsupportedConstraint {
                kind: observation_kind_name(kind).to_string(),
                method: METHOD.to_string(),
            });
        }
        self.observations.push(o);
        Ok(())
    }

    fn add_support_constraint(&mut self, c: SupportConstraint) -> Result<(), CoreError> {
        let kind = match c {
            SupportConstraint::FixedValues { .. } => SupportConstraintKind::FixedValues,
            SupportConstraint::GradientOrthogonal { .. } => {
                SupportConstraintKind::GradientOrthogonal
            }
            SupportConstraint::GradientNorm { .. } => SupportConstraintKind::GradientNorm,
            SupportConstraint::DirectionalRegularisation { .. } => {
                SupportConstraintKind::DirectionalRegularisation
            }
        };
        if !self.caps.support_constraints.contains(&kind) {
            return Err(CoreError::UnsupportedConstraint {
                kind: support_kind_name(kind).to_string(),
                method: METHOD.to_string(),
            });
        }
        self.support_constraints.push(c);
        Ok(())
    }

    fn set_setting(&mut self, name: &str, value: SettingValue) -> Result<(), CoreError> {
        match (name, value) {
            (setting::TOL, SettingValue::Float(v)) => self.settings.tol = v,
            (setting::RTOL, SettingValue::Float(v)) if v.is_finite() && v >= 0.0 => {
                self.settings.rtol = Some(v);
            }
            (setting::ATOL, SettingValue::Float(v)) if v.is_finite() && v >= 0.0 => {
                self.settings.atol = Some(v);
            }
            (setting::MAX_ITER, SettingValue::Int(v)) if v >= 0 => {
                self.settings.max_iter = v as usize;
            }
            (MULTIGRID_LEVELS, SettingValue::Int(v)) if v >= 1 => {
                self.multigrid_levels = v as usize;
            }
            (setting::PRECISION, SettingValue::Text(t)) => {
                self.settings.precision = match t.as_str() {
                    "f64" => Precision::F64,
                    "f32" => Precision::F32,
                    _ => return Err(Self::bad_setting(name, "must be \"f64\" or \"f32\"")),
                };
            }
            (setting::RIDGE_FACTOR, SettingValue::Float(v)) => self.ridge_factor = Some(v),
            (setting::REGULARISATION, SettingValue::Float(v)) => {
                self.regularisation = Some(RegularisationWeights {
                    dxx: v,
                    dyy: v,
                    dzz: v,
                    dxy: v,
                    dxz: v,
                    dyz: v,
                });
            }
            (n, SettingValue::Float(v)) if REGULARISATION_NAMES.contains(&n) => {
                let w = self.regularisation.get_or_insert_with(Default::default);
                match n {
                    "regularisation_dxx" => w.dxx = v,
                    "regularisation_dyy" => w.dyy = v,
                    "regularisation_dzz" => w.dzz = v,
                    "regularisation_dxy" => w.dxy = v,
                    "regularisation_dxz" => w.dxz = v,
                    _ => w.dyz = v,
                }
            }
            (n, SettingValue::Float(v)) if BORDER_NAMES.contains(&n) => {
                let w = self.border.get_or_insert_with(Default::default);
                match n {
                    "border_dx" => w.dx = v,
                    "border_dy" => w.dy = v,
                    _ => w.dz = v,
                }
            }
            // A budget of `false` means no budget. SettingValue has no None.
            ("budget_bytes", SettingValue::Int(v)) if v >= 0 => {
                self.settings.budget_bytes = Some(v as u64);
            }
            ("budget_bytes", SettingValue::Bool(false)) => self.settings.budget_bytes = None,
            ("rho", SettingValue::Float(v)) => self.settings.rho = v,
            ("inner_max_iter", SettingValue::Int(v)) if v >= 0 => {
                self.settings.inner_max_iter = v as usize;
            }
            ("inner_tol", SettingValue::Float(v)) => self.settings.inner_tol = v,
            ("admm_abs_tol", SettingValue::Float(v)) => self.settings.admm_abs_tol = v,
            ("admm_rel_tol", SettingValue::Float(v)) => self.settings.admm_rel_tol = v,
            (n, _)
                if matches!(
                    n,
                    setting::TOL
                        | setting::RTOL
                        | setting::ATOL
                        | setting::MAX_ITER
                        | setting::PRECISION
                        | setting::RIDGE_FACTOR
                        | setting::REGULARISATION
                        | MULTIGRID_LEVELS
                ) || SOLVER_NAMES.contains(&n)
                    || REGULARISATION_NAMES.contains(&n)
                    || BORDER_NAMES.contains(&n) =>
            {
                return Err(Self::bad_setting(name, "wrong type or value"));
            }
            _ => {
                return Err(CoreError::UnsupportedSetting {
                    setting: name.to_string(),
                    method: METHOD.to_string(),
                });
            }
        }
        Ok(())
    }

    fn set_start(&mut self, x0: &[f64]) -> Result<(), CoreError> {
        // Problem::set_start checks the length and the values at solve time.
        self.start = Some(x0.to_vec());
        Ok(())
    }

    fn solve(&mut self) -> Result<SolveReport, CoreError> {
        let (mut p, dropped) = self.problem_on(&self.grid)?;
        let mut warnings = Vec::new();
        // A second solve starts from the last solution unless the caller sets a start.
        match (&self.start, self.values.is_empty()) {
            (Some(x0), _) => p.set_start(x0)?,
            (None, false) => p.set_start(&self.values)?,
            (None, true) => {
                if let Some((x0, multipliers)) = self.coarse_start(&mut warnings) {
                    p.set_start(&x0)?;
                    p.multipliers = multipliers;
                }
            }
        }
        let (field, mut report) = p.solve(self.settings.clone())?;
        report.dropped.extend(dropped);
        report.warnings.extend(warnings);
        self.values = field.values_f64();
        self.field = Some(field);
        self.start = None;
        Ok(report)
    }

    fn values(&self) -> &[f64] {
        &self.values
    }

    fn evaluate(&self, points: &[f64]) -> Result<Vec<f64>, CoreError> {
        self.field()?.evaluate(points)
    }

    fn evaluate_gradient(&self, points: &[f64]) -> Result<Vec<f64>, CoreError> {
        self.field()?.evaluate_gradient(points)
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
        match (method, support) {
            (METHOD, SupportSpec::Grid { grid, frame }) => {
                Ok(Box::new(FdiMethod::new(*grid, *frame)?))
            }
            _ => Err(CoreError::UnsupportedSetting {
                setting: "method".to_string(),
                method: method.to_string(),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use loop_common_core::evaluate::{RegionEvaluator, ScalarEvaluator, VectorEvaluator};
    use std::sync::Arc;

    /// Scalar evaluator from a function of one point.
    struct Scalar(fn([f64; 3]) -> f64);

    impl ScalarEvaluator for Scalar {
        fn values(&self, points: &[f64]) -> Vec<f64> {
            points
                .chunks(3)
                .map(|p| (self.0)([p[0], p[1], p[2]]))
                .collect()
        }
    }

    /// Vector evaluator from a function of one point.
    struct Vector(fn([f64; 3]) -> [f64; 3]);

    impl VectorEvaluator for Vector {
        fn vectors(&self, points: &[f64]) -> Vec<f64> {
            points
                .chunks(3)
                .flat_map(|p| (self.0)([p[0], p[1], p[2]]))
                .collect()
        }
    }

    /// Region of the points with x at most 2.
    struct LowX;

    impl RegionEvaluator for LowX {
        fn contains(&self, points: &[f64]) -> Vec<bool> {
            points.chunks(3).map(|p| p[0] <= 2.0).collect()
        }
    }

    /// Region of all points.
    struct All;

    impl RegionEvaluator for All {
        fn contains(&self, points: &[f64]) -> Vec<bool> {
            vec![true; points.len() / 3]
        }
    }

    /// Return true if the point is the node (k, k, k).
    fn on_node(p: [f64; 3], k: f64) -> bool {
        p.iter().all(|c| (c - k).abs() < 1e-9)
    }

    /// Return a method on a 5 x 5 x 5 grid with one value observation.
    fn method(frame: Option<RigidTransform>) -> FdiMethod {
        let grid = StructuredGrid3D::new([0.0; 3], [5, 5, 5], [1.0; 3]);
        let mut m = FdiMethod::new(grid, frame).unwrap();
        m.add_observation(Observation::Value {
            points: vec![2.5, 2.5, 2.5],
            values: vec![2.5],
            weights: vec![1.0],
        })
        .unwrap();
        m
    }

    /// Reference field z with NaN at the nodes (1, 1, 1) and (3, 3, 3).
    fn z_with_nan(p: [f64; 3]) -> f64 {
        if on_node(p, 1.0) || on_node(p, 3.0) {
            f64::NAN
        } else {
            p[2]
        }
    }

    #[test]
    fn fixed_values_counts_only_nodes_in_region_and_fixes_values() {
        let mut m = method(None);
        m.add_support_constraint(SupportConstraint::FixedValues {
            reference: Arc::new(Scalar(z_with_nan)),
            scale: 2.0,
            region: Arc::new(LowX),
            weight: 1000.0,
        })
        .unwrap();
        let report = m.solve().unwrap();
        // The NaN node (3, 3, 3) is outside the region: only (1, 1, 1) is counted.
        assert_eq!(
            report.dropped,
            vec![DroppedCount {
                constraint: "fixed_values".to_string(),
                count: 1,
            }]
        );
        let v = m.evaluate(&[2.0, 2.0, 2.0]).unwrap()[0];
        assert!((v - 4.0).abs() < 1e-2, "value at fixed node: {v}");
    }

    #[test]
    fn gradient_orthogonal_counts_zero_and_nan_vectors() {
        fn vec_field(p: [f64; 3]) -> [f64; 3] {
            if on_node(p, 1.0) {
                [0.0; 3]
            } else if on_node(p, 2.0) {
                [f64::NAN; 3]
            } else {
                [0.0, 0.0, 1.0]
            }
        }
        let mut m = method(None);
        m.add_support_constraint(SupportConstraint::GradientOrthogonal {
            vectors: Arc::new(Vector(vec_field)),
            weight: 1.0,
        })
        .unwrap();
        let report = m.solve().unwrap();
        assert_eq!(
            report.dropped,
            vec![DroppedCount {
                constraint: "gradient_orthogonal".to_string(),
                count: 2,
            }]
        );
    }

    #[test]
    fn directional_regularisation_counts_nan_direction() {
        fn dir(p: [f64; 3]) -> [f64; 3] {
            if on_node(p, 2.0) {
                [f64::NAN; 3]
            } else {
                [1.0, 0.0, 0.0]
            }
        }
        let mut m = method(None);
        m.add_support_constraint(SupportConstraint::DirectionalRegularisation {
            directions: Arc::new(Vector(dir)),
            weight: 1.0,
        })
        .unwrap();
        let report = m.solve().unwrap();
        assert_eq!(
            report.dropped,
            vec![DroppedCount {
                constraint: "directional_regularisation".to_string(),
                count: 1,
            }]
        );
    }

    /// Solve with a constant direction and four value observations that vary in x and y.
    fn solve_directional(frame: Option<RigidTransform>, direction: [f64; 3]) -> Vec<f64> {
        let grid = StructuredGrid3D::new([0.0; 3], [5, 5, 5], [1.0; 3]);
        let mut m = FdiMethod::new(grid, frame).unwrap();
        m.add_observation(Observation::Value {
            points: vec![0.5, 0.5, 2.0, 3.5, 0.5, 2.0, 0.5, 3.5, 2.0, 3.5, 3.5, 2.0],
            values: vec![0.0, 3.0, 1.0, 5.0],
            weights: vec![1.0; 4],
        })
        .unwrap();
        // Evaluator that gives the same direction at all points.
        struct Const([f64; 3]);
        impl VectorEvaluator for Const {
            fn vectors(&self, points: &[f64]) -> Vec<f64> {
                (0..points.len() / 3).flat_map(|_| self.0).collect()
            }
        }
        m.add_support_constraint(SupportConstraint::DirectionalRegularisation {
            directions: Arc::new(Const(direction)),
            weight: 10.0,
        })
        .unwrap();
        m.solve().unwrap();
        m.values().to_vec()
    }

    #[test]
    fn directional_regularisation_directions_are_world_vectors() {
        // Rotation of 90 degrees about z.
        let rot = [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
        let frame = RigidTransform::new([0.0; 3], rot).unwrap();
        let world_dir = [1.0, 0.0, 0.0];
        let local_dir = frame.vector_to_local(world_dir);
        let with_frame = solve_directional(Some(frame), world_dir);
        let without_frame = solve_directional(None, local_dir);
        let plain = solve_directional(None, world_dir);
        assert_eq!(with_frame.len(), without_frame.len());
        let diff = |a: &[f64], b: &[f64]| {
            a.iter()
                .zip(b)
                .map(|(x, y)| (x - y).abs())
                .fold(0.0, f64::max)
        };
        assert!(diff(&with_frame, &without_frame) < 1e-6);
        // The test is able to see the frame: a wrong frame rule gives another result.
        assert!(diff(&without_frame, &plain) > 1e-3);
    }

    #[test]
    fn same_kind_dropped_counts_add_into_one_entry() {
        let mut m = method(None);
        for _ in 0..2 {
            m.add_support_constraint(SupportConstraint::FixedValues {
                reference: Arc::new(Scalar(z_with_nan)),
                scale: 1.0,
                region: Arc::new(All),
                weight: 1.0,
            })
            .unwrap();
        }
        let report = m.solve().unwrap();
        // Each constraint drops 2 nodes: one entry with count 4.
        assert_eq!(
            report.dropped,
            vec![DroppedCount {
                constraint: "fixed_values".to_string(),
                count: 4,
            }]
        );
    }

    /// Points of three value observations that depend on the regulariser.
    const POINTS: [f64; 9] = [0.5, 0.5, 0.5, 3.5, 1.5, 2.5, 1.5, 3.5, 3.5];
    /// Values of the three value observations.
    const VALUES: [f64; 3] = [0.0, 4.0, -2.0];

    /// Solve with `FdiMethod` and the given settings. Return the node values.
    fn solve_with_settings(settings: &[(&str, f64)]) -> Vec<f64> {
        let grid = StructuredGrid3D::new([0.0; 3], [5, 5, 5], [1.0; 3]);
        let mut m = FdiMethod::new(grid, None).unwrap();
        m.add_observation(Observation::Value {
            points: POINTS.to_vec(),
            values: VALUES.to_vec(),
            weights: vec![1.0; 3],
        })
        .unwrap();
        for (name, v) in settings {
            m.set_setting(name, SettingValue::Float(*v)).unwrap();
        }
        m.solve().unwrap();
        m.values().to_vec()
    }

    /// Solve with `Problem` and the given weights. Return the node values.
    fn solve_with_problem(
        regularisation: RegularisationWeights,
        border: BorderRegularisationWeights,
    ) -> Vec<f64> {
        let mut p = Problem::new([0.0; 3], [5, 5, 5], [1.0; 3]).unwrap();
        p.set_regularisation(regularisation);
        p.set_border_regularisation(border);
        p.add_value(&POINTS, &VALUES, &[1.0; 3]).unwrap();
        p.solve(Settings::default()).unwrap().0.values_f64()
    }

    /// Return the weights dxx, dyy, dzz, dxy, dxz, dyz.
    fn weights(w: [f64; 6]) -> RegularisationWeights {
        RegularisationWeights {
            dxx: w[0],
            dyy: w[1],
            dzz: w[2],
            dxy: w[3],
            dxz: w[4],
            dyz: w[5],
        }
    }

    #[test]
    fn solver_settings_are_accepted_and_stored() {
        let mut m = method(None);
        m.set_setting("budget_bytes", SettingValue::Int(123))
            .unwrap();
        m.set_setting("rho", SettingValue::Float(2.0)).unwrap();
        m.set_setting("inner_max_iter", SettingValue::Int(7))
            .unwrap();
        m.set_setting("inner_tol", SettingValue::Float(1e-3))
            .unwrap();
        m.set_setting("admm_abs_tol", SettingValue::Float(1e-2))
            .unwrap();
        m.set_setting("admm_rel_tol", SettingValue::Float(1e-1))
            .unwrap();
        let s = &m.settings;
        assert_eq!(s.budget_bytes, Some(123));
        assert_eq!(s.rho, 2.0);
        assert_eq!(s.inner_max_iter, 7);
        assert_eq!(s.inner_tol, 1e-3);
        assert_eq!(s.admm_abs_tol, 1e-2);
        assert_eq!(s.admm_rel_tol, 1e-1);
        m.set_setting("budget_bytes", SettingValue::Bool(false))
            .unwrap();
        assert_eq!(m.settings.budget_bytes, None);
        for name in SOLVER_NAMES {
            assert!(m.capabilities().settings.contains(&name), "{name}");
        }
    }

    #[test]
    fn solver_settings_with_a_wrong_type_give_invalid_input() {
        let mut m = method(None);
        let bad = [
            ("budget_bytes", SettingValue::Int(-1)),
            ("budget_bytes", SettingValue::Bool(true)),
            ("budget_bytes", SettingValue::Float(1.0)),
            ("rho", SettingValue::Text("x".to_string())),
            ("inner_max_iter", SettingValue::Int(-1)),
            ("inner_max_iter", SettingValue::Float(1.0)),
            ("inner_tol", SettingValue::Int(1)),
            ("admm_abs_tol", SettingValue::Bool(true)),
            ("admm_rel_tol", SettingValue::Text("x".to_string())),
        ];
        for (name, v) in bad {
            let e = m.set_setting(name, v).unwrap_err();
            assert!(matches!(e, CoreError::InvalidInput { .. }), "{name}: {e:?}");
        }
    }

    #[test]
    fn small_budget_reaches_the_solver() {
        let mut m = method(None);
        m.set_setting("budget_bytes", SettingValue::Int(1)).unwrap();
        let e = m.solve().unwrap_err();
        assert!(matches!(e, CoreError::OverBudget { .. }), "{e:?}");
    }

    #[test]
    fn capabilities_list_the_regulariser_settings() {
        let m = method(None);
        for name in REGULARISATION_NAMES.iter().chain(&BORDER_NAMES) {
            assert!(m.capabilities().settings.contains(name), "{name}");
        }
    }

    #[test]
    fn unset_weights_equal_the_default_weights_of_the_problem() {
        let a = solve_with_settings(&[]);
        let b = solve_with_problem(Default::default(), Default::default());
        assert_eq!(a, b);
    }

    #[test]
    fn single_regularisation_setting_sets_all_six_weights() {
        let a = solve_with_settings(&[("regularisation", 3.0)]);
        let b = solve_with_problem(weights([3.0; 6]), Default::default());
        assert_eq!(a, b);
        let c = solve_with_problem(Default::default(), Default::default());
        assert_ne!(a, c);
    }

    #[test]
    fn each_regularisation_weight_reaches_the_problem() {
        for (k, name) in REGULARISATION_NAMES.iter().enumerate() {
            let mut w = [1.0; 6];
            w[k] = 7.0;
            let a = solve_with_settings(&[(name, 7.0)]);
            let b = solve_with_problem(weights(w), Default::default());
            assert_eq!(a, b, "{name}");
        }
    }

    #[test]
    fn single_setting_then_one_weight_overrides_that_weight() {
        let a = solve_with_settings(&[("regularisation", 2.0), ("regularisation_dxy", 9.0)]);
        let b = solve_with_problem(weights([2.0, 2.0, 2.0, 9.0, 2.0, 2.0]), Default::default());
        assert_eq!(a, b);
    }

    #[test]
    fn each_border_weight_reaches_the_problem() {
        for (k, name) in BORDER_NAMES.iter().enumerate() {
            let mut w = [1.0; 3];
            w[k] = 0.0;
            let a = solve_with_settings(&[(name, 0.0)]);
            let border = BorderRegularisationWeights {
                dx: w[0],
                dy: w[1],
                dz: w[2],
            };
            let b = solve_with_problem(Default::default(), border);
            assert_eq!(a, b, "{name}");
        }
    }

    #[test]
    fn regulariser_setting_with_a_wrong_type_is_an_error() {
        let mut m = method(None);
        for name in ["regularisation_dyz", "border_dz"] {
            assert!(matches!(
                m.set_setting(name, SettingValue::Int(1)),
                Err(CoreError::InvalidInput { .. })
            ));
        }
    }
}
