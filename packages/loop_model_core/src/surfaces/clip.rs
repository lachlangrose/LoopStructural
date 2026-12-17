//! The exact end of a surface at a cut or a fault.

use super::grid::NodeGrid;
use super::kernel::Mesh;
use super::table::CaseTable;
use crate::fault::Side;

/// A function that gives the margin of region r at a point with forced sides.
pub type MarginFn<'a> = dyn Fn(usize, [f64; 3], &[Side]) -> f64 + Sync + 'a;

/// The field of one surface request, as the clip sees it.
pub struct ClipSource<'a> {
    /// The faults that split the surface (`Feature::order`, or the `cutters` of a fault).
    pub faults: Vec<usize>,
    /// Coordinate 0 of each fault of `faults` at each grid node (free sides), x fastest.
    pub fault_values: Vec<Vec<f64>>,
    /// The number of regions (cuts) of the feature.
    pub regions: usize,
    /// The uncut value at a point with forced sides.
    pub uncut: &'a (dyn Fn([f64; 3], &[Side]) -> f64 + Sync),
    /// The margin of region r at a point with forced sides.
    pub margin: &'a MarginFn<'a>,
    /// The number of faults of the chain (the length of a side vector).
    pub chain_len: usize,
    /// The side epsilon of the chain.
    pub epsilon: f64,
}

/// A cell that a fault or a cut crosses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrossedCell {
    /// The cell index, x fastest.
    pub cell: usize,
    /// The faults of the source that cross the cell.
    pub faults: Vec<usize>,
    /// The regions that cross the cell.
    pub regions: Vec<usize>,
}

/// Find the cells that a fault or a cut crosses, in index order, with the faults and regions
/// of each. The stub gives no cell.
pub fn crossed_cells(_grid: &NodeGrid, _values: &[f64], _src: &ClipSource) -> Vec<CrossedCell> {
    Vec::new()
}

/// Add the clipped triangles of the crossed cells to `mesh`, in cell order, then block order.
/// The stub adds nothing.
#[allow(dead_code)]
pub(crate) fn clip_cells(
    _grid: &NodeGrid,
    _cells: &[CrossedCell],
    _iso: f64,
    _src: &ClipSource,
    _table: &CaseTable,
    _mesh: &mut Mesh,
    _threads: usize,
) {
}
