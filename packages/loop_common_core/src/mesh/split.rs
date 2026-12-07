//! Mesh made by splitting the cells of a structured grid.

use super::p2::{self, EdgeNumbering};
use super::{MeshError, Order, Orientation, TetraSupport};
use crate::grid::StructuredGrid3D;
use crate::transform::RigidTransform;

const DX: [usize; 8] = [0, 1, 0, 1, 0, 1, 0, 1];
const DY: [usize; 8] = [0, 0, 1, 1, 0, 0, 1, 1];
const DZ: [usize; 8] = [0, 0, 0, 0, 1, 1, 1, 1];

/// Corner masks of the five tetrahedra of an even cell.
const MASK_EVEN: [[usize; 4]; 5] = [
    [7, 1, 2, 4],
    [6, 2, 4, 7],
    [5, 1, 4, 7],
    [0, 1, 2, 4],
    [3, 1, 2, 7],
];
/// Corner masks of the five tetrahedra of an odd cell.
const MASK_ODD: [[usize; 4]; 5] = [
    [0, 6, 5, 3],
    [7, 3, 5, 6],
    [4, 0, 5, 6],
    [2, 0, 3, 6],
    [1, 0, 3, 5],
];

fn bad(reason: &str) -> MeshError {
    MeshError::BadGrid {
        reason: reason.to_string(),
    }
}

/// Return the nodes and the elements of the split grid.
///
/// `grid.nsteps` counts nodes. Each count must be 2 or more and each step
/// must be finite and larger than 0.
pub(super) fn split_grid(
    grid: &StructuredGrid3D,
    order: Order,
) -> Result<(Vec<[f64; 3]>, Vec<u32>), MeshError> {
    let [nx, ny, nz] = grid.nsteps;
    if grid.nsteps.iter().any(|&n| n < 2) {
        return Err(bad("each axis needs at least 2 nodes"));
    }
    if grid
        .step_vector
        .iter()
        .chain(grid.origin.iter())
        .any(|v| !v.is_finite())
        || grid.step_vector.iter().any(|&s| s <= 0.0)
    {
        return Err(bad("origin must be finite and each step must be above 0"));
    }
    let node_count = nx
        .checked_mul(ny)
        .and_then(|v| v.checked_mul(nz))
        .filter(|&n| n <= u32::MAX as usize)
        .ok_or_else(|| bad("the grid has too many nodes"))?;

    let mut nodes = Vec::with_capacity(node_count);
    for k in 0..nz {
        for j in 0..ny {
            for i in 0..nx {
                nodes.push([
                    grid.origin[0] + grid.step_vector[0] * i as f64,
                    grid.origin[1] + grid.step_vector[1] * j as f64,
                    grid.origin[2] + grid.step_vector[2] * k as f64,
                ]);
            }
        }
    }

    let mut elements = Vec::with_capacity(5 * 4 * (nx - 1) * (ny - 1) * (nz - 1));
    for k in 0..nz - 1 {
        for j in 0..ny - 1 {
            for i in 0..nx - 1 {
                let mut corner = [0u32; 8];
                for (c, slot) in corner.iter_mut().enumerate() {
                    *slot = ((i + DX[c]) + nx * ((j + DY[c]) + ny * (k + DZ[c]))) as u32;
                }
                let masks = if (i + j + k) % 2 == 0 {
                    &MASK_EVEN
                } else {
                    &MASK_ODD
                };
                for mask in masks {
                    elements.extend(mask.iter().map(|&m| corner[m]));
                }
            }
        }
    }

    match order {
        Order::P1 => Ok((nodes, elements)),
        Order::P2 => Ok(p2::add_edge_nodes(
            &nodes,
            &elements,
            EdgeNumbering::FirstUse,
        )),
    }
}

impl TetraSupport {
    /// Make the mesh of a split grid. `grid.nsteps` counts nodes.
    ///
    /// Each cell gives 5 tetrahedra. Return `MeshError::BadGrid` when the
    /// grid is not valid.
    pub fn from_grid(
        grid: &StructuredGrid3D,
        order: Order,
        frame: Option<RigidTransform>,
    ) -> Result<TetraSupport, MeshError> {
        let (nodes, elements) = split_grid(grid, order)?;
        TetraSupport::new(order, nodes, elements, None, Orientation::Any, frame)
    }
}
