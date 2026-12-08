//! Batch evaluators in world coordinates. Arrays are flat.

/// Evaluator that gives one value for each point.
pub trait ScalarEvaluator: Send + Sync {
    /// `points` has 3n values. Return n values. NaN: no value at that point.
    fn values(&self, points: &[f64]) -> Vec<f64>;
}

/// Evaluator that gives one vector for each point.
pub trait VectorEvaluator: Send + Sync {
    /// `points` has 3n values. Return 3n values. NaN: no vector at that point.
    fn vectors(&self, points: &[f64]) -> Vec<f64>;
}

/// Evaluator that tells if each point is in a region.
pub trait RegionEvaluator: Send + Sync {
    /// `points` has 3n values. Return n flags.
    fn contains(&self, points: &[f64]) -> Vec<bool>;
}
