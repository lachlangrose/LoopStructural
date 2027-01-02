//! The interface that all interpolation methods implement.

use crate::error::CoreError;
use crate::observation::{Observation, ObservationKind};
use crate::report::SolveReport;
use crate::support_constraint::{SupportConstraint, SupportConstraintKind};
use std::sync::atomic::{AtomicBool, Ordering};

/// Return `Cancelled` if the flag is set. `None` never cancels.
pub fn check_cancel(cancel: Option<&AtomicBool>) -> Result<(), CoreError> {
    // The flag protects no other data, so `Relaxed` is sufficient.
    match cancel {
        Some(flag) if flag.load(Ordering::Relaxed) => Err(CoreError::Cancelled),
        _ => Ok(()),
    }
}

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
    /// As `solve`, but stop with `Cancelled` soon after the flag is set. The method keeps its
    /// last solution then. The default reads the flag only before the solve.
    fn solve_cancellable(&mut self, cancel: Option<&AtomicBool>) -> Result<SolveReport, CoreError> {
        check_cancel(cancel)?;
        self.solve()
    }
    /// Return the solution, one value for each degree of freedom. Empty before `solve`.
    fn values(&self) -> &[f64];
    /// Return the value at world points (3n values in, n values out). NaN outside.
    fn evaluate(&self, points: &[f64]) -> Result<Vec<f64>, CoreError>;
    /// Return the gradient at world points (3n values in, 3n values out). NaN outside.
    fn evaluate_gradient(&self, points: &[f64]) -> Result<Vec<f64>, CoreError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A method that has no `solve_cancellable` of its own. It counts its solves.
    struct Plain {
        capabilities: Capabilities,
        solves: usize,
    }

    impl Interpolator for Plain {
        fn capabilities(&self) -> &Capabilities {
            &self.capabilities
        }
        fn add_observation(&mut self, _: Observation) -> Result<(), CoreError> {
            Ok(())
        }
        fn add_support_constraint(&mut self, _: SupportConstraint) -> Result<(), CoreError> {
            Ok(())
        }
        fn set_setting(&mut self, _: &str, _: SettingValue) -> Result<(), CoreError> {
            Ok(())
        }
        fn set_start(&mut self, _: &[f64]) -> Result<(), CoreError> {
            Ok(())
        }
        fn solve(&mut self) -> Result<SolveReport, CoreError> {
            self.solves += 1;
            Err(CoreError::NoConstraints)
        }
        fn values(&self) -> &[f64] {
            &[]
        }
        fn evaluate(&self, _: &[f64]) -> Result<Vec<f64>, CoreError> {
            Ok(Vec::new())
        }
        fn evaluate_gradient(&self, _: &[f64]) -> Result<Vec<f64>, CoreError> {
            Ok(Vec::new())
        }
    }

    #[test]
    fn the_default_method_reads_the_flag_first() {
        let mut method = Plain {
            capabilities: Capabilities {
                method: "plain",
                observations: Vec::new(),
                support_constraints: Vec::new(),
                settings: Vec::new(),
            },
            solves: 0,
        };
        let flag = AtomicBool::new(true);
        let result = method.solve_cancellable(Some(&flag));
        assert_eq!(result.err(), Some(CoreError::Cancelled));
        assert_eq!(method.solves, 0, "no solve starts");

        // With no cancel, the result is the result of `solve`.
        flag.store(false, Ordering::Relaxed);
        for cancel in [Some(&flag), None] {
            let result = method.solve_cancellable(cancel);
            assert_eq!(result.err(), Some(CoreError::NoConstraints));
        }
        assert_eq!(method.solves, 2);
    }
}
