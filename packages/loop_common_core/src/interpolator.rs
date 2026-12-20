//! The interface that all interpolation methods implement.

use crate::error::CoreError;
use crate::observation::{Observation, ObservationKind};
use crate::report::SolveReport;
use crate::support_constraint::{SupportConstraint, SupportConstraintKind};

/// Value of a setting.
#[derive(Debug, Clone, PartialEq)]
pub enum SettingValue {
    /// A float.
    Float(f64),
    /// An integer.
    Int(i64),
    /// A flag.
    Bool(bool),
    /// A text.
    Text(String),
}

/// Names of the settings that a method can support.
pub mod setting {
    /// Tolerance of the solver.
    pub const TOL: &str = "tol";
    /// Maximum number of iterations.
    pub const MAX_ITER: &str = "max_iter";
    /// Precision: Text, "f64" or "f32".
    pub const PRECISION: &str = "precision";
    /// Ridge factor.
    pub const RIDGE_FACTOR: &str = "ridge_factor";
    /// Weight of the main regulariser: Float.
    pub const REGULARISATION: &str = "regularisation";
    /// Constant norm: Bool.
    pub const CONSTANT_NORM: &str = "constant_norm";
    /// Number of iterations for the constant norm: Int.
    pub const CONSTANT_NORM_ITERATIONS: &str = "constant_norm_iterations";
    /// Relative tolerance of the solver: Float.
    pub const RTOL: &str = "rtol";
    /// Absolute tolerance of the solver: Float.
    pub const ATOL: &str = "atol";
}

/// What a method can do.
#[derive(Debug, Clone, PartialEq)]
pub struct Capabilities {
    /// Name of the method.
    pub method: &'static str,
    /// Observation kinds that the method accepts.
    pub observations: Vec<ObservationKind>,
    /// Support constraint kinds that the method accepts.
    pub support_constraints: Vec<SupportConstraintKind>,
    /// Names of the settings that the method accepts.
    pub settings: Vec<&'static str>,
}

/// An interpolation method.
pub trait Interpolator: Send {
    /// Return what the method can do.
    fn capabilities(&self) -> &Capabilities;
    /// Add an observation. Error `UnsupportedConstraint` for a kind that is not in `capabilities()`. No row is dropped.
    fn add_observation(&mut self, o: Observation) -> Result<(), CoreError>;
    /// Add a support constraint. Error `UnsupportedConstraint` for a kind that is not in `capabilities()`.
    fn add_support_constraint(&mut self, c: SupportConstraint) -> Result<(), CoreError>;
    /// Set a setting. Error `UnsupportedSetting` for a name that is not in `capabilities().settings`.
    fn set_setting(&mut self, name: &str, value: SettingValue) -> Result<(), CoreError>;
    /// Set the start value, one value for each degree of freedom (warm start).
    fn set_start(&mut self, x0: &[f64]) -> Result<(), CoreError>;
    /// Solve. The method keeps its solution. A second call solves again from the last solution.
    fn solve(&mut self) -> Result<SolveReport, CoreError>;
    /// Return the solution, one value for each degree of freedom. Empty before `solve`.
    fn values(&self) -> &[f64];
    /// Return the value at world points (3n values in, n values out). NaN outside.
    fn evaluate(&self, points: &[f64]) -> Result<Vec<f64>, CoreError>;
    /// Return the gradient at world points (3n values in, 3n values out). NaN outside.
    fn evaluate_gradient(&self, points: &[f64]) -> Result<Vec<f64>, CoreError>;
}
