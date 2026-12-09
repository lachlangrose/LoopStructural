//! Reports of the observations that a group of a geological history uses.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::data::{DataTarget, PreparedData, RawTable};
use crate::error::ModelError;
use crate::history::{GroupMode, History, HistoryRecipe};

/// The value of an open bound of a boundary.
pub const OPEN_BOUND: f64 = 1.0e300;

/// The class of the method that builds a group.
// A stub until T017 and T018 use it.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MethodClass {
    /// The method works on a grid.
    Grid,
    /// The method works on a mesh.
    Mesh,
}

/// The report of the observations of one group.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupReport {
    /// The name of the group.
    pub group: String,
    /// The name of the function of the group.
    pub function: String,
    /// The mode of the group.
    pub mode: GroupMode,
    /// True when the mode was forced and not chosen from the data.
    pub forced: bool,
    /// The boundaries between the units of the group.
    pub boundaries: Vec<BoundaryReport>,
    /// The thicknesses of the units of the group.
    pub thicknesses: Vec<ThicknessReport>,
    /// The observations that the group does not use.
    pub excluded: Vec<ExcludedObservation>,
    /// The number of value rows that the group uses.
    pub value_rows: usize,
    /// The reason why the group cannot be built, if it cannot.
    pub blocked: Option<String>,
}

/// The report of one boundary between two units.
#[derive(Debug, Clone, PartialEq)]
pub struct BoundaryReport {
    /// The name of the unit below the boundary, if there is one.
    pub below: Option<String>,
    /// The name of the unit above the boundary, if there is one.
    pub above: Option<String>,
    /// The value of the field at the boundary.
    pub value: f64,
    /// The number of contacts on the boundary.
    pub contacts: usize,
    /// The spread of the field values of the contacts.
    pub spread: f64,
}

/// The report of the thickness of one unit.
#[derive(Debug, Clone, PartialEq)]
pub struct ThicknessReport {
    /// The name of the unit.
    pub unit: String,
    /// The number of thickness observations of the unit.
    pub count: usize,
    /// The median of the thickness observations.
    pub median: f64,
    /// The spread of the thickness observations.
    pub spread: f64,
    /// True when the build uses the thickness.
    pub used: bool,
}

/// An observation that a group does not use.
#[derive(Debug, Clone, PartialEq)]
pub struct ExcludedObservation {
    /// The table that holds the observation.
    pub table: DataTarget,
    /// The row of the observation in the table.
    pub row: usize,
    /// The name of the unit of the observation, if there is one.
    pub unit: Option<String>,
    /// The reason why the observation is not used.
    pub reason: String,
}

/// Make the rows of a group and the report of the group.
// A stub until T017 and T018 use it.
#[allow(dead_code)]
pub(crate) fn group_rows(
    _source: &HistoryRecipe,
    _history: &History,
    _tables: &BTreeMap<DataTarget, Arc<RawTable>>,
    _group: &str,
    _method: MethodClass,
) -> Result<(PreparedData, GroupReport), ModelError> {
    Err(not_implemented())
}

/// Make the reports of the boundaries of a group from a field.
// A stub until T017 and T018 use it.
#[allow(dead_code)]
pub(crate) fn boundary_reports(
    _source: &HistoryRecipe,
    _history: &History,
    _tables: &BTreeMap<DataTarget, Arc<RawTable>>,
    _group: &str,
    _field: &dyn Fn(&[[f64; 3]]) -> Vec<f64>,
) -> Result<Vec<BoundaryReport>, ModelError> {
    Err(not_implemented())
}

/// The error of a stub that has no body yet.
// A stub until T017 and T018 use it.
#[allow(dead_code)]
fn not_implemented() -> ModelError {
    ModelError::Recipe {
        path: String::new(),
        reason: "not implemented".into(),
    }
}
