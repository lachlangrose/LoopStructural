//! P2 nodes: edge nodes of a P1 mesh, and the P2 shape functions.

use std::collections::HashMap;

use super::TetraSupport;

/// The numbering of the new edge nodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeNumbering {
    /// An edge gets its index when it is first used, element by element.
    FirstUse,
    /// The edges are sorted by their node pair; the rank gives the index.
    Sorted,
}

/// The corner pairs of the 6 edges in the order of first use.
const EDGES: [(usize, usize); 6] = [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)];

/// The position (4 to 9) in the P2 element of each edge in `EDGES`.
const EDGE_SLOT: [usize; 6] = [6, 9, 5, 7, 8, 4];

/// Add one node at the midpoint of each edge. Return the new node list and the 10-node elements.
///
/// The edge nodes of an element are at local positions 4 to 9, for the corner pairs
/// (2,3), (0,3), (0,1), (1,2), (1,3), (0,2).
///
/// A node index in `p1` that is out of range gives a midpoint of `NaN`; check the P1 mesh first.
pub fn add_edge_nodes(
    nodes: &[[f64; 3]],
    p1: &[u32],
    numbering: EdgeNumbering,
) -> (Vec<[f64; 3]>, Vec<u32>) {
    let n_nodes = nodes.len();
    let n_elements = p1.len() / 4;
    let key = |a: u32, b: u32| if a < b { (a, b) } else { (b, a) };
    let mut ids: HashMap<(u32, u32), u32> = HashMap::new();
    let mut out_nodes = nodes.to_vec();
    if numbering == EdgeNumbering::Sorted {
        let mut keys: Vec<(u32, u32)> = p1
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|el| EDGES.iter().map(move |&(i, j)| key(el[i], el[j])))
            .collect();
        keys.sort_unstable();
        keys.dedup();
        for (r, k) in keys.into_iter().enumerate() {
            ids.insert(k, (n_nodes + r) as u32);
            out_nodes.push(midpoint(nodes, k));
        }
    }
    let mut out = Vec::with_capacity(n_elements * 10);
    for el in p1.as_chunks::<4>().0 {
        let mut row = [0u32; 10];
        row[..4].copy_from_slice(el);
        for (&(i, j), &slot) in EDGES.iter().zip(EDGE_SLOT.iter()) {
            let k = key(el[i], el[j]);
            let id = match ids.get(&k) {
                Some(&id) => id,
                None => {
                    // Only FirstUse reaches this: the edge is new.
                    let id = out_nodes.len() as u32;
                    ids.insert(k, id);
                    out_nodes.push(midpoint(nodes, k));
                    id
                }
            };
            row[slot] = id;
        }
        out.extend_from_slice(&row);
    }
    (out_nodes, out)
}

fn midpoint(nodes: &[[f64; 3]], k: (u32, u32)) -> [f64; 3] {
    match (nodes.get(k.0 as usize), nodes.get(k.1 as usize)) {
        (Some(a), Some(b)) => std::array::from_fn(|c| 0.5 * (a[c] + b[c])),
        _ => [f64::NAN; 3],
    }
}

/// Return the 10 P2 shape function values at the barycentric coordinates `bary`.
pub(super) fn shape(bary: [f64; 4]) -> [f64; 10] {
    let b = bary;
    [
        (2.0 * b[0] - 1.0) * b[0],
        (2.0 * b[1] - 1.0) * b[1],
        (2.0 * b[2] - 1.0) * b[2],
        (2.0 * b[3] - 1.0) * b[3],
        4.0 * b[3] * b[2],
        4.0 * b[0] * b[3],
        4.0 * b[0] * b[1],
        4.0 * b[1] * b[2],
        4.0 * b[1] * b[3],
        4.0 * b[0] * b[2],
    ]
}

/// Return the 10 P2 shape function gradients of element `e`, local frame.
pub(super) fn shape_gradients(s: &TetraSupport, e: usize, bary: [f64; 4]) -> [[f64; 3]; 10] {
    let g = s.bary_gradients(e);
    let b = bary;
    let corner = |i: usize| g[i].map(|v| (4.0 * b[i] - 1.0) * v);
    // The gradient of 4 b_i b_j.
    let edge =
        |i: usize, j: usize| std::array::from_fn(|c| 4.0 * (b[i] * g[j][c] + b[j] * g[i][c]));
    [
        corner(0),
        corner(1),
        corner(2),
        corner(3),
        edge(3, 2),
        edge(0, 3),
        edge(0, 1),
        edge(1, 2),
        edge(1, 3),
        edge(0, 2),
    ]
}
