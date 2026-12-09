//! Element lookup table: the oriented box, the cell table and the point queries.

use super::{BARY_TOL, Located, Location, NO_ELEMENT, NO_NEIGHBOUR, Obb, TetraSupport};

/// The number of points that one parallel task handles.
const CHUNK: usize = 4096;
/// The largest number of cells along one axis.
const MAX_CELLS_AXIS: usize = 2048;
/// The largest mean number of table entries of one element. Grid meshes give 8 to 340 entries,
/// and the largest values are for cells with an aspect ratio of 1000. Only elements that are
/// large compared with their number reach the limit. Then the table gets larger cells.
const MAX_ENTRIES_PER_ELEMENT: usize = 512;

/// The lookup table of a mesh. It is a table of cells with the element list of each cell.
#[derive(Debug, Clone)]
pub(super) struct Lookup {
    pub(super) obb: Obb,
    pub(super) nc: [usize; 3],
    pub(super) inv_h: [f64; 3],
    pub(super) pad: f64,
    pub(super) starts: Vec<u32>,
    pub(super) items: Vec<u32>,
}

type Vec3 = [f64; 3];

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn norm(a: Vec3) -> f64 {
    dot(a, a).sqrt()
}

/// Return the box that the points fill on the given axes.
fn box_on_axes(points: &[Vec3], axes: [Vec3; 3]) -> Obb {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for &p in points {
        for d in 0..3 {
            let q = dot(axes[d], p);
            lo[d] = lo[d].min(q);
            hi[d] = hi[d].max(q);
        }
    }
    // With orthonormal axes, `origin` has the box coordinates `lo`.
    let mut origin = [0.0; 3];
    for d in 0..3 {
        for (k, o) in origin.iter_mut().enumerate() {
            *o += lo[d] * axes[d][k];
        }
    }
    Obb {
        origin,
        axes,
        extent: std::array::from_fn(|d| hi[d] - lo[d]),
    }
}

fn volume(b: &Obb) -> f64 {
    b.extent[0] * b.extent[1] * b.extent[2]
}

/// Return the principal axes of the points, largest spread first.
fn principal_axes(points: &[Vec3]) -> Option<[Vec3; 3]> {
    let n = points.len() as f64;
    let mut mean = [0.0; 3];
    for p in points {
        for k in 0..3 {
            mean[k] += p[k] / n;
        }
    }
    let mut a = [[0.0_f64; 3]; 3];
    for p in points {
        let d = sub(*p, mean);
        for (i, row) in a.iter_mut().enumerate() {
            for (j, c) in row.iter_mut().enumerate() {
                *c += d[i] * d[j] / n;
            }
        }
    }
    let mut v = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for _ in 0..50 {
        let off = (a[0][1].powi(2) + a[0][2].powi(2) + a[1][2].powi(2)).sqrt();
        let diag = (a[0][0].powi(2) + a[1][1].powi(2) + a[2][2].powi(2)).sqrt();
        if off < 1e-14 * diag || off == 0.0 {
            break;
        }
        for (p, q) in [(0, 1), (0, 2), (1, 2)] {
            if a[p][q] == 0.0 {
                continue;
            }
            let theta = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
            let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
            let t = if theta == 0.0 { 1.0 } else { t };
            let c = 1.0 / (t * t + 1.0).sqrt();
            let s = t * c;
            for row in a.iter_mut() {
                let (akp, akq) = (row[p], row[q]);
                row[p] = c * akp - s * akq;
                row[q] = s * akp + c * akq;
            }
            let (rp, rq) = (a[p], a[q]);
            a[p] = std::array::from_fn(|k| c * rp[k] - s * rq[k]);
            a[q] = std::array::from_fn(|k| s * rp[k] + c * rq[k]);
            for row in v.iter_mut() {
                let (vkp, vkq) = (row[p], row[q]);
                row[p] = c * vkp - s * vkq;
                row[q] = s * vkp + c * vkq;
            }
        }
    }
    let mut order = [0usize, 1, 2];
    order.sort_by(|&i, &j| a[j][j].total_cmp(&a[i][i]));
    let mut axes = [[0.0; 3]; 3];
    for (d, &col) in order.iter().enumerate() {
        let mut ax = [v[0][col], v[1][col], v[2][col]];
        let big = (0..3).fold(0, |m, k| if ax[k].abs() > ax[m].abs() { k } else { m });
        if ax[big] < 0.0 {
            ax = [-ax[0], -ax[1], -ax[2]];
        }
        axes[d] = ax;
    }
    axes.iter().flatten().all(|c| c.is_finite()).then_some(axes)
}

/// Return axes from the border faces: the largest face, then the largest face that turns away.
fn face_axes(nodes: &[Vec3], corners: &[[u32; 4]], neighbours: &[u32]) -> Option<[Vec3; 3]> {
    let mut faces: Vec<(f64, Vec3)> = Vec::new();
    for (e, c) in corners.iter().enumerate() {
        for i in 0..4 {
            if neighbours[4 * e + i] != NO_NEIGHBOUR {
                continue;
            }
            let f: Vec<Vec3> = (0..4)
                .filter(|&k| k != i)
                .map(|k| nodes[c[k] as usize])
                .collect();
            let n = cross(sub(f[1], f[0]), sub(f[2], f[0]));
            let len = norm(n);
            if len > 0.0 && len.is_finite() {
                faces.push((len, [n[0] / len, n[1] / len, n[2] / len]));
            }
        }
    }
    let mut first: Option<(f64, Vec3)> = None;
    for &f in &faces {
        if first.is_none_or(|b| f.0 > b.0) {
            first = Some(f);
        }
    }
    let a1 = first?.1;
    let mut second: Option<(f64, Vec3)> = None;
    for &f in &faces {
        if dot(f.1, a1).abs() < 0.9 && second.is_none_or(|b| f.0 > b.0) {
            second = Some(f);
        }
    }
    let n2 = second?.1;
    let d = dot(n2, a1);
    let t = [n2[0] - d * a1[0], n2[1] - d * a1[1], n2[2] - d * a1[2]];
    let len = norm(t);
    if len == 0.0 || !len.is_finite() {
        return None;
    }
    let a2 = [t[0] / len, t[1] / len, t[2] / len];
    Some([a1, a2, cross(a1, a2)])
}

/// Return the cell index of a box coordinate on one axis.
fn cell_of(q: f64, inv_h: f64, nc: usize) -> usize {
    let f = (q * inv_h).floor();
    // `max` and `min` also map NaN to a valid value.
    f.max(0.0).min((nc - 1) as f64) as usize
}

impl Lookup {
    /// Make the table for a mesh. An empty mesh gives an empty table.
    pub(super) fn build(
        nodes: &[[f64; 3]],
        elements: &[u32],
        width: usize,
        neighbours: &[u32],
        n_elements: usize,
    ) -> Lookup {
        let identity = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        if n_elements == 0 {
            return Lookup {
                obb: Obb {
                    origin: [0.0; 3],
                    axes: identity,
                    extent: [0.0; 3],
                },
                nc: [1; 3],
                inv_h: [0.0; 3],
                pad: 0.0,
                starts: vec![0, 0],
                items: Vec::new(),
            };
        }
        let corners: Vec<[u32; 4]> = elements
            .chunks_exact(width)
            .map(|r| [r[0], r[1], r[2], r[3]])
            .collect();
        let mut is_corner = vec![false; nodes.len()];
        for c in &corners {
            for &n in c {
                is_corner[n as usize] = true;
            }
        }
        let pts: Vec<Vec3> = nodes
            .iter()
            .zip(&is_corner)
            .filter(|&(_, &k)| k)
            .map(|(p, _)| *p)
            .collect();
        // Oriented box: the smallest volume wins, a tie goes to the earlier candidate.
        let mut obb = box_on_axes(&pts, identity);
        let others = [principal_axes(&pts), face_axes(nodes, &corners, neighbours)];
        for axes in others.into_iter().flatten() {
            let b = box_on_axes(&pts, axes);
            if volume(&b) < volume(&obb) {
                obb = b;
            }
        }
        // Longest corner edge.
        let mut lmax = 0.0_f64;
        for c in &corners {
            for i in 0..4 {
                for j in (i + 1)..4 {
                    lmax = lmax.max(norm(sub(nodes[c[j] as usize], nodes[c[i] as usize])));
                }
            }
        }
        let pad = 1e-8 * lmax;
        // The cell range of each element in a table of `nc` cells.
        let range = |c: &[u32; 4], nc: [usize; 3], inv_h: [f64; 3]| {
            let mut lo = [f64::INFINITY; 3];
            let mut hi = [f64::NEG_INFINITY; 3];
            for &n in c {
                let p = sub(nodes[n as usize], obb.origin);
                for d in 0..3 {
                    let q = dot(obb.axes[d], p);
                    lo[d] = lo[d].min(q);
                    hi[d] = hi[d].max(q);
                }
            }
            let a: [usize; 3] = std::array::from_fn(|d| cell_of(lo[d] - pad, inv_h[d], nc[d]));
            let b: [usize; 3] = std::array::from_fn(|d| cell_of(hi[d] + pad, inv_h[d], nc[d]));
            (a, b)
        };
        // Cell counts. Larger cells give a smaller table. They do not change the element that a
        // query finds: each cell has all elements whose box can hold its points, in index order.
        let cap = 64.max(4 * n_elements);
        // The prefix sums of the table are `u32`. With 1 cell, there is 1 entry for each element.
        let max_entries = n_elements
            .saturating_mul(MAX_ENTRIES_PER_ELEMENT)
            .min(u32::MAX as usize);
        let mut h = (volume(&obb) / n_elements as f64).cbrt();
        let mut nc = [1usize; 3];
        let mut inv_h: [f64; 3];
        loop {
            let usable = h > 0.0 && h.is_finite();
            if usable {
                nc = obb.extent.map(|x| {
                    if x > 0.0 {
                        (x / h).ceil().clamp(1.0, MAX_CELLS_AXIS as f64) as usize
                    } else {
                        1
                    }
                });
            }
            inv_h = std::array::from_fn(|d| {
                if obb.extent[d] > 0.0 {
                    nc[d] as f64 / obb.extent[d]
                } else {
                    0.0
                }
            });
            let n_cells = nc[0] * nc[1] * nc[2];
            if !usable || n_cells == 1 {
                break;
            }
            if n_cells <= cap {
                let entries = corners.iter().fold(0usize, |sum, c| {
                    let (a, b) = range(c, nc, inv_h);
                    sum.saturating_add((0..3).map(|d| b[d] - a[d] + 1).product())
                });
                if entries <= max_entries {
                    break;
                }
            }
            h *= 1.26;
        }
        let n_cells = nc[0] * nc[1] * nc[2];
        let index = |i: usize, j: usize, k: usize| (k * nc[1] + j) * nc[0] + i;
        // Pass 1: count.
        let mut starts = vec![0u32; n_cells + 1];
        for c in &corners {
            let (a, b) = range(c, nc, inv_h);
            for k in a[2]..=b[2] {
                for j in a[1]..=b[1] {
                    for i in a[0]..=b[0] {
                        starts[index(i, j, k) + 1] += 1;
                    }
                }
            }
        }
        for i in 0..n_cells {
            starts[i + 1] += starts[i];
        }
        // Pass 2: fill, in element order.
        let mut items = vec![0u32; starts[n_cells] as usize];
        let mut next: Vec<u32> = starts[..n_cells].to_vec();
        for (e, c) in corners.iter().enumerate() {
            let (a, b) = range(c, nc, inv_h);
            for k in a[2]..=b[2] {
                for j in a[1]..=b[1] {
                    for i in a[0]..=b[0] {
                        let cell = index(i, j, k);
                        items[next[cell] as usize] = e as u32;
                        next[cell] += 1;
                    }
                }
            }
        }
        Lookup {
            obb,
            nc,
            inv_h,
            pad,
            starts,
            items,
        }
    }
}

impl TetraSupport {
    /// Return the oriented box of the mesh.
    pub fn obb(&self) -> &Obb {
        &self.lookup.obb
    }

    /// Return the barycentric coordinates of a local point in element `e`.
    fn bary_local(&self, e: usize, p: Vec3) -> [f64; 4] {
        let v0 = self.nodes[self.elements[self.width() * e] as usize];
        let d = sub(p, v0);
        let m = &self.inv[e];
        let b1 = m[0] * d[0] + m[1] * d[1] + m[2] * d[2];
        let b2 = m[3] * d[0] + m[4] * d[1] + m[5] * d[2];
        let b3 = m[6] * d[0] + m[7] * d[1] + m[8] * d[2];
        [1.0 - b1 - b2 - b3, b1, b2, b3]
    }

    /// Return the world point in the local frame, or `None` if it is not finite.
    fn local_point(&self, p: Vec3) -> Option<Vec3> {
        if !p.iter().all(|c| c.is_finite()) {
            return None;
        }
        Some(match &self.frame {
            Some(f) => f.to_local(p),
            None => p,
        })
    }

    /// Return the first of the elements that holds the local point.
    fn first_holding(&self, p: Vec3, elements: impl Iterator<Item = usize>) -> Option<Location> {
        for e in elements {
            let bary = self.bary_local(e, p);
            if bary.iter().all(|&b| b >= -BARY_TOL) {
                return Some(Location { element: e, bary });
            }
        }
        None
    }

    /// Find the element of a point in world coordinates. `None`: the point is outside.
    pub fn locate(&self, p: [f64; 3]) -> Option<Location> {
        let p = self.local_point(p)?;
        let lk = &self.lookup;
        let rel = sub(p, lk.obb.origin);
        let mut cell = [0usize; 3];
        for (d, c) in cell.iter_mut().enumerate() {
            let q = dot(lk.obb.axes[d], rel);
            if !(q >= -lk.pad && q <= lk.obb.extent[d] + lk.pad) {
                return None;
            }
            *c = cell_of(q, lk.inv_h[d], lk.nc[d]);
        }
        let c = (cell[2] * lk.nc[1] + cell[1]) * lk.nc[0] + cell[0];
        let (s, t) = (lk.starts[c] as usize, lk.starts[c + 1] as usize);
        self.first_holding(p, lk.items[s..t].iter().map(|&e| e as usize))
    }

    /// Find the elements of many points. `points` has 3 values for each point, world coordinates.
    ///
    /// # Panics
    ///
    /// Panics if `points.len()` is not a multiple of 3.
    pub fn locate_batch(&self, points: &[f64]) -> Located {
        assert!(
            points.len().is_multiple_of(3),
            "locate_batch: the length of points ({}) must be a multiple of 3",
            points.len()
        );
        let n = points.len() / 3;
        let mut element = vec![NO_ELEMENT; n];
        let mut bary = vec![[f64::NAN; 4]; n];
        #[cfg(feature = "parallel")]
        {
            use rayon::prelude::*;
            points
                .par_chunks(3 * CHUNK)
                .zip(element.par_chunks_mut(CHUNK))
                .zip(bary.par_chunks_mut(CHUNK))
                .for_each(|((p, e), b)| self.fill(p, e, b));
        }
        #[cfg(not(feature = "parallel"))]
        for ((p, e), b) in points
            .chunks(3 * CHUNK)
            .zip(element.chunks_mut(CHUNK))
            .zip(bary.chunks_mut(CHUNK))
        {
            self.fill(p, e, b);
        }
        Located { element, bary }
    }

    /// Fill the results of one chunk of points.
    fn fill(&self, points: &[f64], element: &mut [u32], bary: &mut [[f64; 4]]) {
        for ((&p, e), b) in points.as_chunks::<3>().0.iter().zip(element).zip(bary) {
            if let Some(loc) = self.locate(p) {
                *e = loc.element as u32;
                *b = loc.bary;
            }
        }
    }

    /// Find the element of a point with the same test, but over all elements. For tests.
    pub fn locate_brute_force(&self, p: [f64; 3]) -> Option<Location> {
        let p = self.local_point(p)?;
        self.first_holding(p, 0..self.n_elements())
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Order, Orientation, TetraSupport};
    use super::*;

    /// Make separate thin tetrahedra on the plane x + y + z = 0. The square that holds their
    /// first corners has the side 1.
    fn tilted_sheet(n: usize) -> TetraSupport {
        let r2 = 0.5_f64.sqrt();
        let r3 = (1.0_f64 / 3.0).sqrt();
        let r6 = (1.0_f64 / 6.0).sqrt();
        let (u, v, w) = ([r2, -r2, 0.0], [r6, r6, -2.0 * r6], [r3; 3]);
        let side = (n as f64).sqrt().ceil() as usize;
        let mut nodes = Vec::with_capacity(4 * n);
        for e in 0..n {
            let x = (e % side) as f64 / side as f64;
            let y = (e / side) as f64 / side as f64;
            for [a, b, c] in [
                [0.0, 0.0, 0.0],
                [0.12, 0.0, 0.0],
                [0.0, 0.12, 0.0],
                [0.0, 0.0, 1e-6],
            ] {
                nodes.push(std::array::from_fn(|k| {
                    (x + a) * u[k] + (y + b) * v[k] + c * w[k]
                }));
            }
        }
        let elements = (0..4 * n as u32).collect();
        TetraSupport::new(Order::P1, nodes, elements, None, Orientation::Any, None).expect("mesh")
    }

    #[test]
    fn the_table_of_a_tilted_thin_mesh_is_bounded() {
        let n = 40_000;
        let mesh = tilted_sheet(n);
        let entries = mesh.lookup.items.len();
        assert!(entries <= MAX_ENTRIES_PER_ELEMENT * n, "{entries} entries");
        // Larger cells do not change the element that is found.
        for e in (0..n).step_by(97) {
            let p = mesh.barycentre(e);
            let found = mesh.locate(p).expect("locate").element;
            let expected = mesh.locate_brute_force(p).expect("brute force").element;
            assert_eq!(found, expected, "element {e}");
        }
    }
}
