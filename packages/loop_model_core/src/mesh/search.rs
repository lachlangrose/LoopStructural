//! The Python element search of a mesh (recipe key `search`).
//!
//! On a shared face, edge or node, this search gives the element that Python gives. The
//! common mesh lookup gives the lowest element index (C-006), which is a different element.

use loop_common_core::mesh::{ElementSearch, Location, Order, TetraSupport};

/// Tolerance of the barycentric tests; the value of the Python `_BARYCENTRIC_TOLERANCE`.
const BARYCENTRIC_TOLERANCE: f64 = 1e-10;

type V3 = [f64; 3];

/// How to find the element of a point.
#[derive(Debug, Clone, PartialEq)]
pub enum Search {
    /// `TetMesh`: cells of 5 tetrahedra, element `5 * cell + j`.
    Cells {
        origin: [f64; 3],
        nsteps_cells: [usize; 3],
        step_vector: [f64; 3],
    },
    /// `UnStructuredTetMesh`: buckets of a regular grid.
    Buckets {
        origin: [f64; 3],
        nsteps: [usize; 3],
        step_vector: [f64; 3],
        starts: Vec<u32>,
        items: Vec<u32>,
    },
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Return the four corner points of element `e`.
fn corners(s: &TetraSupport, e: usize) -> [V3; 4] {
    let n = s.element(e);
    std::array::from_fn(|i| s.nodes()[n[i] as usize])
}

/// Return the barycentric coordinates of `p` in a P1 tetrahedron (scalar triple products).
fn barycentric_p1(v: &[V3; 4], p: V3) -> [f64; 4] {
    let vap = sub(p, v[0]);
    let vbp = sub(p, v[1]);
    let vab = sub(v[1], v[0]);
    let vac = sub(v[2], v[0]);
    let vad = sub(v[3], v[0]);
    let vbc = sub(v[2], v[1]);
    let vbd = sub(v[3], v[1]);
    let va = dot(vbp, cross(vbd, vbc)) / 6.0;
    let vb = dot(vap, cross(vac, vad)) / 6.0;
    let vc = dot(vap, cross(vad, vab)) / 6.0;
    let vd = dot(vap, cross(vab, vac)) / 6.0;
    let vol = dot(vab, cross(vac, vad)) / 6.0;
    [va / vol, vb / vol, vc / vol, vd / vol]
}

/// Return the barycentric coordinates of `p` in the P2 corners `v` (`get_element_for_location`).
fn barycentric_p2(v: &[V3; 4], p: V3) -> [f64; 4] {
    let (vap, vbp) = (sub(p, v[0]), sub(p, v[1]));
    let (vab, vac, vad) = (sub(v[1], v[0]), sub(v[2], v[0]), sub(v[3], v[0]));
    let (vbc, vbd) = (sub(v[2], v[1]), sub(v[3], v[1]));
    let vol = dot(vab, cross(vac, vad));
    [
        dot(vbp, cross(vbd, vbc)) / vol,
        dot(vap, cross(vac, vad)) / vol,
        dot(vap, cross(vad, vab)) / vol,
        dot(vap, cross(vab, vac)) / vol,
    ]
}

/// Return the index of the grid cell of `p` on each axis. None: the point is outside.
fn cell_of(p: V3, origin: &V3, cells: [usize; 3], step_vector: &V3) -> Option<[usize; 3]> {
    let mut index = [0usize; 3];
    for k in 0..3 {
        let max = origin[k] + cells[k] as f64 * step_vector[k];
        // Same tolerance as `StructuredGrid.inside`.
        let tol = f64::EPSILON * 32.0 * (max - origin[k]).abs().max(1.0);
        // The negated form is also false for NaN.
        if !(p[k] >= origin[k] - tol && p[k] <= max + tol) {
            return None;
        }
        let i = ((p[k] - origin[k]) / step_vector[k]).floor();
        index[k] = (i.max(0.0) as usize).min(cells[k] - 1);
    }
    Some(index)
}

impl Search {
    /// Find the element of a local point. None: the point is outside.
    pub fn locate(&self, s: &TetraSupport, p: [f64; 3]) -> Option<Location> {
        match self {
            Search::Cells {
                origin,
                nsteps_cells,
                step_vector,
            } => {
                let cell = cell_of(p, origin, *nsteps_cells, step_vector)?;
                let base = 5 * (cell[0] + nsteps_cells[0] * (cell[1] + nsteps_cells[1] * cell[2]));
                // The last tetrahedron of the cell that holds the point wins: search from the end.
                (0..5).rev().find_map(|j| {
                    let bary = barycentric_p1(&corners(s, base + j), p);
                    bary.iter()
                        .all(|&c| c >= -BARYCENTRIC_TOLERANCE)
                        .then_some(Location {
                            element: base + j,
                            bary,
                        })
                })
            }
            Search::Buckets {
                origin,
                nsteps,
                step_vector,
                starts,
                items,
            } => {
                let cells: [usize; 3] = std::array::from_fn(|k| nsteps[k] - 1);
                let index = cell_of(p, origin, cells, step_vector)?;
                let g = index[0] + cells[0] * index[1] + cells[0] * cells[1] * index[2];
                let mut found = None;
                let mut near = None;
                // The last candidate with all coordinates >= 0 wins (Python overwrites).
                // Round-off can make all elements of a shared face fail this test. Then the
                // first candidate in the tolerance wins.
                for &e in &items[starts[g] as usize..starts[g + 1] as usize] {
                    let b = barycentric_p2(&corners(s, e as usize), p);
                    let location = Location {
                        element: e as usize,
                        bary: b,
                    };
                    if b.iter().all(|&c| c >= 0.0) {
                        found = Some(location);
                    } else if near.is_none() && b.iter().all(|&c| c >= -BARYCENTRIC_TOLERANCE) {
                        near = Some(location);
                    }
                }
                found.or(near)
            }
        }
    }

    /// Hash the mesh (order, nodes, elements) and the search (warm start check).
    pub fn digest(&self, s: &TetraSupport) -> u64 {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut h = DefaultHasher::new();
        let bits = |h: &mut DefaultHasher, v: &[f64]| v.iter().for_each(|x| x.to_bits().hash(h));
        (s.order() == Order::P2).hash(&mut h);
        // The mesh digest is the hash of the node bits and the elements.
        s.digest().hash(&mut h);
        match self {
            Search::Cells {
                origin,
                nsteps_cells,
                step_vector,
            } => {
                0u8.hash(&mut h);
                bits(&mut h, origin);
                nsteps_cells.hash(&mut h);
                bits(&mut h, step_vector);
            }
            Search::Buckets {
                origin,
                nsteps,
                step_vector,
                ..
            } => {
                1u8.hash(&mut h);
                bits(&mut h, origin);
                nsteps.hash(&mut h);
                bits(&mut h, step_vector);
            }
        }
        h.finish()
    }
}

/// The mesh methods use this search: the element of each data point and of each evaluation.
impl ElementSearch for Search {
    fn locate(&self, mesh: &TetraSupport, local: [f64; 3]) -> Option<Location> {
        Search::locate(self, mesh, local)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use loop_common_core::mesh::Orientation;

    #[test]
    fn bucket_search_accepts_round_off_and_rejects_outside_points() {
        let corners = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
        ];
        // The edge nodes have no effect on the search.
        let nodes = (0..10).map(|i| corners[i % 4]).collect();
        let s = TetraSupport::new(
            Order::P2,
            nodes,
            (0..10).collect(),
            None,
            Orientation::Any,
            None,
        )
        .expect("P2 support");
        let search = Search::Buckets {
            origin: [-1.0; 3],
            nsteps: [2; 3],
            step_vector: [3.0; 3],
            starts: vec![0, 1],
            items: vec![0],
        };
        assert!(search.locate(&s, [0.2, 0.2, -1e-12]).is_some());
        assert!(search.locate(&s, [0.2, 0.2, -1e-8]).is_none());
        assert!(search.locate(&s, [0.6, 0.6, 0.6]).is_none());
    }
}
