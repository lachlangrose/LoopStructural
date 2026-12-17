//! The marching cubes kernel.

use super::grid::NodeGrid;

/// One triangulated isosurface, before it becomes an IO `Surface`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    /// The vertices, in world coordinates.
    pub vertices: Vec<[f64; 3]>,
    /// One normal for each vertex.
    pub normals: Vec<[f64; 3]>,
    /// The vertex indices of each triangle.
    pub triangles: Vec<[u32; 3]>,
}

/// The choice of the isovalues of a request.
#[derive(Clone, Debug, PartialEq)]
pub enum Isovalues {
    /// One value: the mean of the smallest and the largest finite value.
    Mean,
    /// `n` values from min + 5 % of the range to max - 5 % (n = 1 gives min + 5 %).
    Count(usize),
    /// These values.
    Values(Vec<f64>),
}

/// Make the isosurface of `values` (one value for each node of `grid`, x fastest) at `iso`.
///
/// A cell with a NaN corner gives no triangle (the mask of Python). A cell for which
/// `skip(cell)` is true gives no triangle: the clip makes the triangles of these cells. The
/// stub gives an empty mesh.
pub fn isosurface(
    _grid: &NodeGrid,
    _values: &[f64],
    _iso: f64,
    _skip: &dyn Fn(usize) -> bool,
) -> Mesh {
    Mesh::default()
}

/// Choose the isovalues as Python does.
///
/// Parameters
/// ----------
/// values : the node values; NaN values are not used.
/// choice : how to choose the values.
///
/// Returns
/// -------
/// The isovalues. The stub gives no value.
pub fn choose_values(_values: &[f64], _choice: &Isovalues) -> Vec<f64> {
    Vec::new()
}
