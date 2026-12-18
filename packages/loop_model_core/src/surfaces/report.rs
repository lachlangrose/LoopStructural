//! The requests and results of surfaces and block models.

/// Why a surface is not in the result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SkipReason {
    /// The value is outside the values of the field on the grid, or the mesh is empty.
    NoSurface,
    /// The feature has no finite value on the grid.
    NoValues,
    /// The unit boundary has no value (NaN), or the unit is the lowest unit and has no base.
    NoBoundary,
    /// The feature is blocked (its text gives the reason of the update).
    Blocked,
    /// The feature has no field.
    NotBuilt,
}

/// A surface that is not in the result, with the reason.
#[derive(Clone, Debug, PartialEq)]
pub struct Skipped {
    /// The feature name.
    pub feature: String,
    /// The unit name, for a stratigraphic surface.
    pub unit: Option<String>,
    /// The isovalue, if there is one.
    pub value: Option<f64>,
    /// Why there is no surface.
    pub reason: SkipReason,
}

/// The result of a surface request.
#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceResult {
    /// The surfaces that were made.
    pub surfaces: Vec<loop_io_core::Surface>,
    /// The surfaces that were not made.
    pub skipped: Vec<Skipped>,
    /// The names of the stale features that the request used.
    pub stale: Vec<String>,
}

/// A request for a block model.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BlockModelRequest {
    /// Cell counts. `None`: the box `nsteps` minus 1 on each axis.
    pub cells: Option<[usize; 3]>,
    /// Features whose values each cell gets.
    pub features: Vec<String>,
    /// Add the total fault displacement.
    pub displacement: bool,
}

/// The result of a block model request.
#[derive(Clone, Debug, PartialEq)]
pub struct BlockModelResult {
    /// The block model.
    pub block_model: loop_io_core::BlockModel,
    /// The features that were not made.
    pub skipped: Vec<Skipped>,
    /// The names of the stale features that the request used.
    pub stale: Vec<String>,
}
