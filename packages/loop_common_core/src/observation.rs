//! Typed observations on points.

/// Data on points. Arrays are flat: 3n values for n points.
#[derive(Debug, Clone, PartialEq)]
pub enum Observation {
    /// A value at each point.
    Value {
        /// Points, 3n values.
        points: Vec<f64>,
        /// One value for each point.
        values: Vec<f64>,
        /// One weight for each point.
        weights: Vec<f64>,
    },
    /// A gradient direction at each point (direction only).
    Gradient {
        /// Points, 3n values.
        points: Vec<f64>,
        /// Vectors, 3n values.
        vectors: Vec<f64>,
        /// One weight for each point.
        weights: Vec<f64>,
    },
    /// A normal vector at each point (with the norm).
    Normal {
        /// Points, 3n values.
        points: Vec<f64>,
        /// Vectors, 3n values.
        vectors: Vec<f64>,
        /// One weight for each point.
        weights: Vec<f64>,
    },
    /// A tangent vector at each point.
    Tangent {
        /// Points, 3n values.
        points: Vec<f64>,
        /// Vectors, 3n values.
        vectors: Vec<f64>,
        /// One weight for each point.
        weights: Vec<f64>,
        /// True for the orthogonal rows of a frame: a mesh method multiplies the weight
        /// by the volume factor of the element of the point (spec 029). False for
        /// tangent data. The FDI method ignores it.
        element_weighted: bool,
    },
    /// Points on an interface.
    Interface {
        /// Points, 3n values.
        points: Vec<f64>,
        /// Interface identifier of each point.
        ids: Vec<f64>,
        /// One weight for all points.
        weight: f64,
    },
    /// A lower and an upper bound on the value at each point.
    ValueBound {
        /// Points, 3n values.
        points: Vec<f64>,
        /// Lower bound for each point.
        lower: Vec<f64>,
        /// Upper bound for each point.
        upper: Vec<f64>,
        /// One weight for each point.
        weights: Vec<f64>,
    },
    /// A bound on the difference of the values at two points.
    PairBound {
        /// First points, 3n values.
        points_a: Vec<f64>,
        /// Second points, 3n values.
        points_b: Vec<f64>,
        /// Lower bound for each pair.
        lower: Vec<f64>,
        /// Upper bound for each pair.
        upper: Vec<f64>,
        /// One weight for each pair.
        weights: Vec<f64>,
    },
}

/// Kind of an observation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ObservationKind {
    /// Value.
    Value,
    /// Gradient direction.
    Gradient,
    /// Normal vector.
    Normal,
    /// Tangent vector.
    Tangent,
    /// Interface.
    Interface,
    /// Value bound.
    ValueBound,
    /// Pair bound.
    PairBound,
}

impl ObservationKind {
    /// Return the snake case name of the kind.
    pub fn as_str(self) -> &'static str {
        match self {
            ObservationKind::Value => "value",
            ObservationKind::Gradient => "gradient",
            ObservationKind::Normal => "normal",
            ObservationKind::Tangent => "tangent",
            ObservationKind::Interface => "interface",
            ObservationKind::ValueBound => "value_bound",
            ObservationKind::PairBound => "pair_bound",
        }
    }
}

impl Observation {
    /// Return the kind of the observation.
    pub fn kind(&self) -> ObservationKind {
        match self {
            Observation::Value { .. } => ObservationKind::Value,
            Observation::Gradient { .. } => ObservationKind::Gradient,
            Observation::Normal { .. } => ObservationKind::Normal,
            Observation::Tangent { .. } => ObservationKind::Tangent,
            Observation::Interface { .. } => ObservationKind::Interface,
            Observation::ValueBound { .. } => ObservationKind::ValueBound,
            Observation::PairBound { .. } => ObservationKind::PairBound,
        }
    }

    /// Return the number of points (or pairs) in the observation.
    pub fn len(&self) -> usize {
        match self {
            Observation::Value { points, .. }
            | Observation::Gradient { points, .. }
            | Observation::Normal { points, .. }
            | Observation::Tangent { points, .. }
            | Observation::Interface { points, .. }
            | Observation::ValueBound { points, .. } => points.len() / 3,
            Observation::PairBound { points_a, .. } => points_a.len() / 3,
        }
    }

    /// Return true when the observation has no points.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
