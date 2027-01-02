//! Constraints that a method applies on its own support locations.

use std::sync::Arc;

use crate::evaluate::{RegionEvaluator, ScalarEvaluator, VectorEvaluator};

/// Constraint that the method evaluates at its own locations.
#[derive(Clone)]
pub enum SupportConstraint {
    /// Field = reference * scale, at the locations of the method that are in the region.
    FixedValues {
        /// Reference field.
        reference: Arc<dyn ScalarEvaluator>,
        /// Factor for the reference.
        scale: f64,
        /// Region where the constraint applies.
        region: Arc<dyn RegionEvaluator>,
        /// Weight of the constraint.
        weight: f64,
    },
    /// The gradient is orthogonal to the vector.
    GradientOrthogonal {
        /// Vectors, for example a fold axis.
        vectors: Arc<dyn VectorEvaluator>,
        /// Weight of the constraint.
        weight: f64,
    },
    /// The derivative of the field along the vector direction equals the vector length:
    /// `(t/|t|) · ∇f = |t|`. One row at each sample point.
    GradientNorm {
        /// Vectors, for example a dip isogon.
        vectors: Arc<dyn VectorEvaluator>,
        /// Weight of the constraint.
        weight: f64,
    },
    /// The regulariser is projected onto these directions.
    DirectionalRegularisation {
        /// Directions of the projection.
        directions: Arc<dyn VectorEvaluator>,
        /// Weight of the constraint.
        weight: f64,
    },
}

/// Kind of a support constraint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SupportConstraintKind {
    /// Fixed values.
    FixedValues,
    /// Gradient orthogonal to a vector.
    GradientOrthogonal,
    /// The derivative of the field along the vector direction equals the vector length:
    /// `(t/|t|) · ∇f = |t|`. One row at each sample point.
    GradientNorm,
    /// Directional regularisation.
    DirectionalRegularisation,
}

impl SupportConstraintKind {
    /// Return the snake case name of the kind.
    pub fn as_str(self) -> &'static str {
        match self {
            SupportConstraintKind::FixedValues => "fixed_values",
            SupportConstraintKind::GradientOrthogonal => "gradient_orthogonal",
            SupportConstraintKind::GradientNorm => "gradient_norm",
            SupportConstraintKind::DirectionalRegularisation => "directional_regularisation",
        }
    }
}

impl SupportConstraint {
    /// Return the kind of the support constraint.
    pub fn kind(&self) -> SupportConstraintKind {
        match self {
            SupportConstraint::FixedValues { .. } => SupportConstraintKind::FixedValues,
            SupportConstraint::GradientOrthogonal { .. } => {
                SupportConstraintKind::GradientOrthogonal
            }
            SupportConstraint::GradientNorm { .. } => SupportConstraintKind::GradientNorm,
            SupportConstraint::DirectionalRegularisation { .. } => {
                SupportConstraintKind::DirectionalRegularisation
            }
        }
    }
}
