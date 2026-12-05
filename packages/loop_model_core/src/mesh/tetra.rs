//! P1 meshes: element search and shape functions.

use super::{Location, Search, TetraSupport};
use crate::model::PAR_MIN_POINTS;

/// Tolerance of the barycentric test; the value of the Python `_BARYCENTRIC_TOLERANCE`.
const BARYCENTRIC_TOLERANCE: f64 = 1e-10;

type V3 = [f64; 3];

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
fn corners(support: &TetraSupport, e: usize) -> [V3; 4] {
    let n = &support.elements[4 * e..4 * e + 4];
    std::array::from_fn(|i| support.nodes[n[i] as usize])
}

/// Return the barycentric coordinates of `p` in a tetrahedron (scalar triple products).
fn barycentric(v: &[V3; 4], p: V3) -> [f64; 4] {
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

/// Find the element of a local point in a P1 mesh.
pub fn locate(support: &TetraSupport, p: [f64; 3]) -> Option<Location> {
    let Search::Cells {
        origin,
        nsteps_cells,
        step_vector,
    } = &support.search
    else {
        return None;
    };
    let mut cell = [0usize; 3];
    for a in 0..3 {
        let max = origin[a] + nsteps_cells[a] as f64 * step_vector[a];
        let tol = f64::EPSILON * 32.0 * (max - origin[a]).abs().max(1.0);
        // The negated form is also false for NaN.
        if !(p[a] >= origin[a] - tol && p[a] <= max + tol) {
            return None;
        }
        let f = ((p[a] - origin[a]) / step_vector[a]).floor();
        cell[a] = (f.max(0.0) as usize).min(nsteps_cells[a] - 1);
    }
    let base = 5 * (cell[0] + nsteps_cells[0] * (cell[1] + nsteps_cells[1] * cell[2]));
    // The last tetrahedron of the cell that holds the point wins: search from the end.
    (0..5).rev().find_map(|j| {
        let bary = barycentric(&corners(support, base + j), p);
        bary.iter()
            .all(|&c| c >= -BARYCENTRIC_TOLERANCE)
            .then_some(Location {
                element: base + j,
                bary,
            })
    })
}

/// Find the elements of many local points. Use the pool for many points.
pub fn locate_points(
    support: &TetraSupport,
    points: &[[f64; 3]],
    threads: usize,
) -> Vec<Option<Location>> {
    #[cfg(feature = "parallel")]
    if points.len() >= PAR_MIN_POINTS {
        use rayon::prelude::*;
        return crate::fault::pool::pool(threads)
            .install(|| points.par_iter().map(|&p| locate(support, p)).collect());
    }
    let _ = (threads, PAR_MIN_POINTS);
    points.iter().map(|&p| locate(support, p)).collect()
}

/// Return the P1 shape function values: the barycentric coordinates.
pub fn shape(support: &TetraSupport, e: usize, p: [f64; 3]) -> [f64; 10] {
    let b = barycentric(&corners(support, e), p);
    let mut out = [0.0; 10];
    out[..4].copy_from_slice(&b);
    out
}

/// Return the P1 shape function derivatives: the element gradients.
pub fn shape_derivatives(support: &TetraSupport, e: usize, _p: [f64; 3]) -> [[f64; 3]; 10] {
    let v = corners(support, e);
    // Rows of `m` are the edges from node 0; the gradient of node k is column k - 1 of its inverse.
    let m = [sub(v[1], v[0]), sub(v[2], v[0]), sub(v[3], v[0])];
    let inv = inverse(&m);
    let mut out = [[0.0; 3]; 10];
    for c in 0..3 {
        for k in 1..4 {
            out[k][c] = inv[c][k - 1];
            out[0][c] -= inv[c][k - 1];
        }
    }
    out
}

/// Return the inverse of a 3 x 3 matrix. NaN for a singular matrix.
fn inverse(m: &[V3; 3]) -> [V3; 3] {
    let c0 = cross(m[1], m[2]);
    let c1 = cross(m[2], m[0]);
    let c2 = cross(m[0], m[1]);
    let det = dot(m[0], c0);
    std::array::from_fn(|i| [c0[i] / det, c1[i] / det, c2[i] / det])
}

/// Return the barycentre of a P1 element.
pub fn barycentre(support: &TetraSupport, e: usize) -> [f64; 3] {
    let v = corners(support, e);
    std::array::from_fn(|k| v.iter().map(|c| c[k]).sum::<f64>() / 4.0)
}

/// Return the volume of a P1 element.
pub fn volume(support: &TetraSupport, e: usize) -> f64 {
    let v = corners(support, e);
    dot(sub(v[1], v[0]), cross(sub(v[2], v[0]), sub(v[3], v[0]))).abs() / 6.0
}
