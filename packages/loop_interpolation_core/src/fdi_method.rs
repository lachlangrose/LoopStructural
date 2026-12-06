//! Finite-difference interpolation method (FDI) behind the common `Interpolator` trait.

use loop_common_core::error::CoreError;
use loop_common_core::factory::{MethodFactory, SupportSpec};
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::interpolator::{Capabilities, Interpolator, SettingValue, setting};
use loop_common_core::observation::{Observation, ObservationKind};
use loop_common_core::report::SolveReport;
use loop_common_core::support_constraint::{SupportConstraint, SupportConstraintKind};
use loop_common_core::transform::RigidTransform;

use crate::field::Field;
use crate::interpolator::RegularisationWeights;
use crate::problem::Problem;
use crate::settings::{Precision, Settings};

/// Name of the method.
const METHOD: &str = "fdi";

/// Finite-difference interpolation method on a structured grid.
pub struct FdiMethod {
    /// The structured grid of the support.
    grid: StructuredGrid3D,
    /// Transform between world and local coordinates. Only the support constraints use it.
    #[allow(dead_code)]
    frame: Option<RigidTransform>,
    /// What the method can do.
    caps: Capabilities,
    /// The observations. A second solve builds the problem again from them.
    observations: Vec<Observation>,
    /// Settings of the solver.
    settings: Settings,
    /// Ridge factor. `None`: the default of the problem.
    ridge_factor: Option<f64>,
    /// Weight of the main regulariser. `None`: the default of the problem.
    regularisation: Option<f64>,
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
                SupportConstraintKind::DirectionalRegularisation,
            ],
            settings: vec![
                setting::TOL,
                setting::MAX_ITER,
                setting::PRECISION,
                setting::RIDGE_FACTOR,
                setting::REGULARISATION,
            ],
        };
        Ok(Self {
            grid,
            frame,
            caps,
            observations: Vec::new(),
            settings: Settings::default(),
            ridge_factor: None,
            regularisation: None,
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
                kind: format!("{kind:?}"),
                method: METHOD.to_string(),
            });
        }
        self.observations.push(o);
        Ok(())
    }

    fn add_support_constraint(&mut self, c: SupportConstraint) -> Result<(), CoreError> {
        if let SupportConstraint::GradientNorm { .. } = c {
            return Err(CoreError::UnsupportedConstraint {
                kind: "gradient_norm".to_string(),
                method: METHOD.to_string(),
            });
        }
        // The support constraints that the method accepts are task T019.
        todo!()
    }

    fn set_setting(&mut self, name: &str, value: SettingValue) -> Result<(), CoreError> {
        match (name, value) {
            (setting::TOL, SettingValue::Float(v)) => self.settings.tol = v,
            (setting::MAX_ITER, SettingValue::Int(v)) if v >= 0 => {
                self.settings.max_iter = v as usize;
            }
            (setting::PRECISION, SettingValue::Text(t)) => {
                self.settings.precision = match t.as_str() {
                    "f64" => Precision::F64,
                    "f32" => Precision::F32,
                    _ => return Err(Self::bad_setting(name, "must be \"f64\" or \"f32\"")),
                };
            }
            (setting::RIDGE_FACTOR, SettingValue::Float(v)) => self.ridge_factor = Some(v),
            (setting::REGULARISATION, SettingValue::Float(v)) => self.regularisation = Some(v),
            (setting::TOL | setting::MAX_ITER | setting::PRECISION, _)
            | (setting::RIDGE_FACTOR | setting::REGULARISATION, _) => {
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
        let g = &self.grid;
        let mut p = Problem::new(g.origin, g.nsteps, g.step_vector)?;
        if let Some(r) = self.ridge_factor {
            p.set_ridge_factor(r)?;
        }
        if let Some(w) = self.regularisation {
            p.set_regularisation(RegularisationWeights {
                dxx: w,
                dyy: w,
                dzz: w,
                dxy: w,
                dxz: w,
                dyz: w,
            });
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
        // A second solve starts from the last solution unless the caller sets a start.
        match (&self.start, self.values.is_empty()) {
            (Some(x0), _) => p.set_start(x0)?,
            (None, false) => p.set_start(&self.values)?,
            (None, true) => {}
        }
        let (field, report) = p.solve(self.settings.clone())?;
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
