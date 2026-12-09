//! Batch evaluators in world coordinates. Arrays are flat.

use crate::error::CoreError;

/// Evaluator that gives one value for each point.
pub trait ScalarEvaluator: Send + Sync {
    /// `points` has 3n values. Return n values. NaN: no value at that point.
    fn values(&self, points: &[f64]) -> Vec<f64>;

    /// Evaluate a batch, allowing an external evaluator to report failure.
    fn try_values(&self, points: &[f64]) -> Result<Vec<f64>, CoreError> {
        Ok(self.values(points))
    }
}

/// Evaluator that gives one vector for each point.
pub trait VectorEvaluator: Send + Sync {
    /// `points` has 3n values. Return 3n values. NaN: no vector at that point.
    fn vectors(&self, points: &[f64]) -> Vec<f64>;

    /// Evaluate a batch, allowing an external evaluator to report failure.
    fn try_vectors(&self, points: &[f64]) -> Result<Vec<f64>, CoreError> {
        Ok(self.vectors(points))
    }
}

/// Evaluator that tells if each point is in a region.
pub trait RegionEvaluator: Send + Sync {
    /// `points` has 3n values. Return n flags.
    fn contains(&self, points: &[f64]) -> Vec<bool>;

    /// Evaluate a batch, allowing an external evaluator to report failure.
    fn try_contains(&self, points: &[f64]) -> Result<Vec<bool>, CoreError> {
        Ok(self.contains(points))
    }
}
