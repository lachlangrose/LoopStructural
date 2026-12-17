//! The marching cubes kernel.

use std::collections::HashMap;

use super::grid::NodeGrid;
use super::table::{CaseTable, EDGE_CORNERS};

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

/// The key of a vertex. Cells that share a vertex give the same key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum VertexKey {
    /// The vertex is on a node (the value is equal to the node value): the node index.
    Node(usize),
    /// The vertex is inside an edge: the lower node index and the axis of the edge.
    Edge(usize, u8),
}

/// The place where the isovalue cuts one cell edge.
#[derive(Clone, Copy, Debug)]
pub(crate) struct EdgeCut {
    /// The key of the vertex.
    pub(crate) key: VertexKey,
    /// The distance from the lower node, as a part of the edge, from 0 to 1.
    pub(crate) t: f64,
    /// The axis of the edge.
    pub(crate) axis: usize,
    /// The grid index (i, j, k) of the lower node.
    pub(crate) lower: [usize; 3],
}

/// Return the grid index (i, j, k) of corner `c` of the cell with base node `base`.
fn corner_node(base: [usize; 3], c: u8) -> [usize; 3] {
    [
        base[0] + (c & 1) as usize,
        base[1] + ((c >> 1) & 1) as usize,
        base[2] + ((c >> 2) & 1) as usize,
    ]
}

/// Find where `iso` cuts edge `edge` (0 to 11) of the cell with base node `base`.
///
/// The edge must have one corner with a value that is not less than `iso` and one corner
/// with a smaller value.
pub(crate) fn edge_cut(
    grid: &NodeGrid,
    values: &[f64],
    base: [usize; 3],
    edge: usize,
    iso: f64,
) -> EdgeCut {
    let [c0, c1] = EDGE_CORNERS[edge];
    let (lo, hi) = (corner_node(base, c0), corner_node(base, c1));
    let axis = edge / 4;
    let (n_lo, n_hi) = (
        grid.index(lo[0], lo[1], lo[2]),
        grid.index(hi[0], hi[1], hi[2]),
    );
    let (a, b) = (values[n_lo], values[n_hi]);
    let t = cut_t(a, b, iso);
    let key = if t == 0.0 {
        VertexKey::Node(n_lo)
    } else if t == 1.0 {
        VertexKey::Node(n_hi)
    } else {
        VertexKey::Edge(n_lo, axis as u8)
    };
    EdgeCut {
        key,
        t,
        axis,
        lower: lo,
    }
}

/// Return the part of an edge, from 0 to 1, where `iso` cuts it. `a` is the value at the lower
/// end and `b` is the value at the upper end. The kernel and the clip both use this function.
pub(crate) fn cut_t(a: f64, b: f64, iso: f64) -> f64 {
    ((iso - a) / (b - a)).clamp(0.0, 1.0)
}

/// Return the world position of the cut at part `t` of an edge. `lo` and `hi` are the end
/// points, `axis` is the axis of the edge and `step` is the grid step on that axis. The
/// kernel and the clip both use this function, so they give bit-equal positions.
pub(crate) fn edge_vertex(lo: [f64; 3], hi: [f64; 3], axis: usize, step: f64, t: f64) -> [f64; 3] {
    if t == 1.0 {
        hi
    } else {
        let mut p = lo;
        p[axis] += t * step;
        p
    }
}

/// Return the world position of a cut.
fn cut_position(grid: &NodeGrid, cut: &EdgeCut) -> [f64; 3] {
    let mut hi = cut.lower;
    hi[cut.axis] += 1;
    edge_vertex(
        grid.point(cut.lower[0], cut.lower[1], cut.lower[2]),
        grid.point(hi[0], hi[1], hi[2]),
        cut.axis,
        grid.step[cut.axis],
        cut.t,
    )
}

/// Return the gradient of the node values at node (i, j, k): central differences, one-sided at
/// the grid edge or next to a NaN node. A component with no finite difference is NaN.
fn node_gradient(grid: &NodeGrid, values: &[f64], ijk: [usize; 3]) -> [f64; 3] {
    let at = |n: [usize; 3]| values[grid.index(n[0], n[1], n[2])];
    let centre = at(ijk);
    std::array::from_fn(|a| {
        let last = grid.nodes[a] - 1;
        let step = |d: isize| -> Option<[usize; 3]> {
            let m = ijk[a] as isize + d;
            if m < 0 || m > last as isize {
                return None;
            }
            let mut n = ijk;
            n[a] = m as usize;
            Some(n)
        };
        let up = step(1).map(at).filter(|v| v.is_finite());
        let down = step(-1).map(at).filter(|v| v.is_finite());
        match (down, up) {
            (Some(d), Some(u)) => (u - d) / (2.0 * grid.step[a]),
            (None, Some(u)) => (u - centre) / grid.step[a],
            (Some(d), None) => (centre - d) / grid.step[a],
            (None, None) => f64::NAN,
        }
    })
}

/// Return the normal `-g / |g|` at a cut, with g the linear interpolation along the edge of
/// the node gradients. The normal is `[NaN; 3]` when g is not finite or is zero.
fn cut_normal(grid: &NodeGrid, values: &[f64], cut: &EdgeCut) -> [f64; 3] {
    let mut hi = cut.lower;
    hi[cut.axis] += 1;
    let (ga, gb) = (
        node_gradient(grid, values, cut.lower),
        node_gradient(grid, values, hi),
    );
    let g: [f64; 3] = std::array::from_fn(|a| (1.0 - cut.t) * ga[a] + cut.t * gb[a]);
    let len = (g[0] * g[0] + g[1] * g[1] + g[2] * g[2]).sqrt();
    if len.is_finite() && len > 0.0 {
        g.map(|c| -c / len)
    } else {
        [f64::NAN; 3]
    }
}

/// Make the isosurface of `values` (one value for each node of `grid`, x fastest) at `iso`.
///
/// A cell with a NaN corner gives no triangle (the mask of Python). A cell for which
/// `skip(cell)` is true gives no triangle: the clip makes the triangles of these cells. A
/// value outside the range of the finite node values gives an empty mesh. The cells are
/// visited in index order and the vertices are numbered at first use, so the output is
/// always the same. The triangle order makes `(v1 - v0) x (v2 - v0)` point to the side with
/// the larger values.
pub fn isosurface(grid: &NodeGrid, values: &[f64], iso: f64, skip: &dyn Fn(usize) -> bool) -> Mesh {
    let mut mesh = Mesh::default();
    let cells = grid.cell_count();
    if cells.contains(&0) || values.len() != grid.nodes.iter().product::<usize>() {
        return mesh;
    }
    let finite = || values.iter().copied().filter(|v| v.is_finite());
    let min = finite().fold(f64::INFINITY, f64::min);
    let max = finite().fold(f64::NEG_INFINITY, f64::max);
    if !(iso >= min && iso <= max) {
        return mesh;
    }
    let table = CaseTable::new();
    let mut index: HashMap<VertexKey, u32> = HashMap::new();
    for k in 0..cells[2] {
        for j in 0..cells[1] {
            for i in 0..cells[0] {
                let cell = i + cells[0] * (j + cells[1] * k);
                let mut case = 0u8;
                let mut nan = false;
                for c in 0..8u8 {
                    let n = corner_node([i, j, k], c);
                    let v = values[grid.index(n[0], n[1], n[2])];
                    nan |= v.is_nan();
                    case |= u8::from(v >= iso) << c;
                }
                if nan || skip(cell) {
                    continue;
                }
                for tri in table.triangles(case) {
                    let cuts = tri.map(|e| edge_cut(grid, values, [i, j, k], e as usize, iso));
                    let [a, b, c] = cuts.map(|c| c.key);
                    if a == b || b == c || a == c {
                        continue;
                    }
                    let ids = cuts.map(|cut| {
                        *index.entry(cut.key).or_insert_with(|| {
                            mesh.vertices.push(cut_position(grid, &cut));
                            mesh.normals.push(cut_normal(grid, values, &cut));
                            (mesh.vertices.len() - 1) as u32
                        })
                    });
                    mesh.triangles.push(ids);
                }
            }
        }
    }
    mesh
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
/// The isovalues. No finite value gives no isovalue.
pub fn choose_values(values: &[f64], choice: &Isovalues) -> Vec<f64> {
    if let Isovalues::Values(v) = choice {
        return v.clone();
    }
    let finite = || values.iter().copied().filter(|v| v.is_finite());
    let min = finite().fold(f64::INFINITY, f64::min);
    let max = finite().fold(f64::NEG_INFINITY, f64::max);
    if min > max {
        return Vec::new();
    }
    match choice {
        Isovalues::Mean => vec![(min + max) / 2.0],
        Isovalues::Count(n) => {
            let range = max - min;
            let (first, last) = (min + 0.05 * range, max - 0.05 * range);
            match *n {
                0 => Vec::new(),
                1 => vec![first],
                n => (0..n)
                    .map(|i| first + (last - first) * i as f64 / (n - 1) as f64)
                    .collect(),
            }
        }
        Isovalues::Values(_) => unreachable!("handled above"),
    }
}
