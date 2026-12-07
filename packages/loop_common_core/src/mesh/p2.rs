//! P2 nodes: edge nodes of a P1 mesh.

/// The numbering of the new edge nodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeNumbering {
    /// An edge gets its index when it is first used, element by element.
    FirstUse,
    /// The edges are sorted by their node pair; the rank gives the index.
    Sorted,
}

/// Add one node at the midpoint of each edge. Return the new node list and the 10-node elements.
///
/// The edge nodes of an element are at local positions 4 to 9, for the corner pairs
/// (2,3), (0,3), (0,1), (1,2), (1,3), (0,2).
pub fn add_edge_nodes(
    _nodes: &[[f64; 3]],
    _p1: &[u32],
    _numbering: EdgeNumbering,
) -> (Vec<[f64; 3]>, Vec<u32>) {
    todo!()
}
