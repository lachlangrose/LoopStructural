//! Regular grids for surfaces and block models.

use loop_common_core::bbox::BoundingBox;

/// A regular grid of nodes: `nodes[k]` values on axis k, from `origin` with `step`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NodeGrid {
    /// The world point of node (0, 0, 0).
    pub origin: [f64; 3],
    /// The distance between two nodes on each axis.
    pub step: [f64; 3],
    /// The number of nodes on each axis.
    pub nodes: [usize; 3],
}

impl NodeGrid {
    /// Return the world point of node (i, j, k).
    pub fn point(&self, i: usize, j: usize, k: usize) -> [f64; 3] {
        let n = [i, j, k];
        std::array::from_fn(|a| self.origin[a] + n[a] as f64 * self.step[a])
    }

    /// Return the node index, x fastest: `i + nodes[0] * (j + nodes[1] * k)`.
    pub fn index(&self, i: usize, j: usize, k: usize) -> usize {
        i + self.nodes[0] * (j + self.nodes[1] * k)
    }

    /// Return all node points, x fastest.
    pub fn points(&self) -> Vec<[f64; 3]> {
        let mut out = Vec::with_capacity(self.nodes.iter().product());
        for k in 0..self.nodes[2] {
            for j in 0..self.nodes[1] {
                for i in 0..self.nodes[0] {
                    out.push(self.point(i, j, k));
                }
            }
        }
        out
    }

    /// Return the number of cells on each axis (the nodes minus 1).
    pub fn cell_count(&self) -> [usize; 3] {
        self.nodes.map(|n| n.saturating_sub(1))
    }
}

/// An axis of a grid is too small.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridSizeError {
    /// The axis has fewer than 2 nodes.
    Nodes { axis: usize, nodes: usize },
    /// The axis has 0 cells.
    Cells { axis: usize },
}

impl std::fmt::Display for GridSizeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GridSizeError::Nodes { axis, nodes } => write!(
                f,
                "axis {axis} has {nodes} nodes: a surface grid needs at least 2 nodes on each axis"
            ),
            GridSizeError::Cells { axis } => write!(f, "axis {axis} has 0 cells"),
        }
    }
}

impl std::error::Error for GridSizeError {}

/// Make the surface grid of Python: `nodes` nodes on each axis from `bounds.origin` to
/// `bounds.maximum`.
///
/// Parameters
/// ----------
/// bounds : the box of the model.
/// nodes : the number of nodes on each axis.
///
/// Returns
/// -------
/// The grid, or an error with the axis if one axis has fewer than 2 nodes.
pub fn surface_grid(bounds: &BoundingBox, nodes: [usize; 3]) -> Result<NodeGrid, GridSizeError> {
    for (axis, &n) in nodes.iter().enumerate() {
        if n < 2 {
            return Err(GridSizeError::Nodes { axis, nodes: n });
        }
    }
    Ok(NodeGrid {
        origin: bounds.origin,
        step: std::array::from_fn(|a| {
            (bounds.maximum[a] - bounds.origin[a]) / (nodes[a] - 1) as f64
        }),
        nodes,
    })
}

/// Make the cell centres of Python: `cells` cells on each axis that fill the box. Centre i is
/// `origin + (i + 0.5) * size`.
///
/// Parameters
/// ----------
/// bounds : the box of the model.
/// cells : the number of cells on each axis.
///
/// Returns
/// -------
/// The centres, x fastest, and the cell size. An error if one axis has 0 cells.
pub fn cell_centres(
    bounds: &BoundingBox,
    cells: [usize; 3],
) -> Result<(Vec<[f64; 3]>, [f64; 3]), GridSizeError> {
    for (axis, &n) in cells.iter().enumerate() {
        if n == 0 {
            return Err(GridSizeError::Cells { axis });
        }
    }
    let size: [f64; 3] =
        std::array::from_fn(|a| (bounds.maximum[a] - bounds.origin[a]) / cells[a] as f64);
    let mut out = Vec::with_capacity(cells.iter().product());
    for k in 0..cells[2] {
        for j in 0..cells[1] {
            for i in 0..cells[0] {
                let n = [i, j, k];
                out.push(std::array::from_fn(|a| {
                    bounds.origin[a] + (n[a] as f64 + 0.5) * size[a]
                }));
            }
        }
    }
    Ok((out, size))
}
