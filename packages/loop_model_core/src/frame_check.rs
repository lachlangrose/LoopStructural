//! The check of the streamlines and the data of a distance coordinate (spec 035).

use loop_common_core::grid::StructuredGrid3D;

/// The result of the upwind pass at one node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeFlag {
    /// The streamline of the node reaches the start surface.
    Connected,
    /// The streamline of the node does not reach the start surface.
    Unconnected,
    /// The streamline is closed or crosses the start surface two times.
    Closed,
    /// The node has no direction.
    Undefined,
}

/// The check of one value datum.
#[derive(Debug, Clone, PartialEq)]
pub struct DatumCheck {
    /// The row in the value table of the coordinate.
    pub row: usize,
    /// The point of the datum.
    pub point: [f64; 3],
    /// The value of the datum.
    pub value: f64,
    /// Path length to the start surface times the rate. `None`: the path does not reach it.
    pub path_value: Option<f64>,
    /// The difference of `value` and `path_value`.
    pub difference: Option<f64>,
    /// The row of the datum nearest to the streamline of this datum.
    pub partner: Option<usize>,
}

/// The check of one distance coordinate.
#[derive(Debug, Clone, PartialEq)]
pub struct FrameCheck {
    /// The name of the frame.
    pub frame: String,
    /// The coordinate: 1 or 2.
    pub coordinate: usize,
    /// The number of nodes.
    pub nodes: usize,
    /// The number of unconnected nodes.
    pub unconnected: usize,
    /// The number of closed nodes.
    pub closed: usize,
    /// The number of undefined nodes.
    pub undefined: usize,
    /// The offset that the build removed from the value rows.
    pub data_offset: f64,
    /// Largest absolute difference first. Data with no path are last.
    pub data: Vec<DatumCheck>,
    /// One flag for each node of `Distance::grid`, x fastest.
    pub flags: Vec<NodeFlag>,
}

/// Flag each node of `grid` by its streamline of `t` to the plane of `point` and `normal`.
pub fn flag_nodes(
    grid: &StructuredGrid3D,
    t: &(dyn Fn([f64; 3]) -> [f64; 3] + Sync),
    point: [f64; 3],
    normal: [f64; 3],
) -> Vec<NodeFlag> {
    let _ = (grid, t, point, normal);
    unimplemented!("spec 035")
}

/// Trace each datum of `values` along `t` to the plane of `point` and `normal`.
pub fn trace_data(
    grid: &StructuredGrid3D,
    t: &(dyn Fn([f64; 3]) -> [f64; 3] + Sync),
    point: [f64; 3],
    normal: [f64; 3],
    values: &[[f64; 4]],
    rate: f64,
) -> Vec<DatumCheck> {
    let _ = (grid, t, point, normal, values, rate);
    unimplemented!("spec 035")
}
