//! P2 meshes: bucket search, shape functions and quadrature.

use super::{Location, Search, TetraSupport};
use crate::model::build::SampleRule;

/// The second derivatives of the P2 shape functions in the reference tetrahedron
/// (`P2UnstructuredTetMesh.hessian`), indexed `[k][l][node]`.
const HESSIAN: [[[f64; 10]; 3]; 3] = [
    [
        [4., 4., 0., 0., 0., 0., -8., 0., 0., 0.],
        [4., 0., 0., 0., 0., 0., -4., 4., 0., -4.],
        [4., 0., 0., 0., 0., -4., -4., 0., 4., 0.],
    ],
    [
        [4., 0., 0., 0., 0., 0., -4., 4., 0., -4.],
        [4., 0., 4., 0., 0., 0., 0., 0., 0., -8.],
        [4., 0., 0., 0., 4., -4., 0., 0., 0., -4.],
    ],
    [
        [4., 0., 0., 0., 0., -4., -4., 0., 4., 0.],
        [4., 0., 0., 0., 4., -4., 0., 0., 0., -4.],
        [4., 0., 0., 4., 0., -8., 0., 0., 0., 0.],
    ],
];

const GAUSS4_A: f64 = 0.1381966011250105;
const GAUSS4_B: f64 = 0.5854101966249685;
static CENTROID: [([f64; 4], f64); 1] = [([0.25; 4], 1.0)];
static GAUSS4: [([f64; 4], f64); 4] = [
    ([GAUSS4_B, GAUSS4_A, GAUSS4_A, GAUSS4_A], 0.25),
    ([GAUSS4_A, GAUSS4_B, GAUSS4_A, GAUSS4_A], 0.25),
    ([GAUSS4_A, GAUSS4_A, GAUSS4_B, GAUSS4_A], 0.25),
    ([GAUSS4_A, GAUSS4_A, GAUSS4_A, GAUSS4_B], 0.25),
];

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Return the four corners of element `e`.
fn corners(s: &TetraSupport, e: usize) -> [[f64; 3]; 4] {
    std::array::from_fn(|i| s.nodes[s.elements[10 * e + i] as usize])
}

/// Return the barycentric coordinates of `p` in the corners `v` (`get_element_for_location`).
fn bary(v: &[[f64; 3]; 4], p: [f64; 3]) -> [f64; 4] {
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

/// Return the inverse of the matrix whose rows are the edges `v1-v0`, `v2-v0`, `v3-v0`.
fn inverse_jacobian(v: &[[f64; 3]; 4]) -> [[f64; 3]; 3] {
    let (a, b, c) = (sub(v[1], v[0]), sub(v[2], v[0]), sub(v[3], v[0]));
    let (bc, ca, ab) = (cross(b, c), cross(c, a), cross(a, b));
    let det = dot(a, bc);
    // The columns of the inverse are the cross products divided by the determinant.
    std::array::from_fn(|i| [bc[i] / det, ca[i] / det, ab[i] / det])
}

/// Find the element of a local point in a P2 mesh.
pub fn locate(support: &TetraSupport, p: [f64; 3]) -> Option<Location> {
    let Search::Buckets {
        origin,
        nsteps,
        step_vector,
        starts,
        items,
    } = &support.search
    else {
        return None;
    };
    let cells: [usize; 3] = std::array::from_fn(|k| nsteps[k] - 1);
    let mut index = [0usize; 3];
    for k in 0..3 {
        let max = origin[k] + cells[k] as f64 * step_vector[k];
        // Same tolerance as `StructuredGrid.inside`.
        let tol = f64::EPSILON * 32.0 * (max - origin[k]).abs().max(1.0);
        if !(p[k] >= origin[k] - tol && p[k] <= max + tol) {
            return None;
        }
        let i = ((p[k] - origin[k]) / step_vector[k]).floor();
        index[k] = (i.max(0.0) as usize).min(cells[k] - 1);
    }
    let g = index[0] + cells[0] * index[1] + cells[0] * cells[1] * index[2];
    let mut found = None;
    // The last candidate with all coordinates >= 0 wins (Python overwrites).
    for &e in &items[starts[g] as usize..starts[g + 1] as usize] {
        let b = bary(&corners(support, e as usize), p);
        if b.iter().all(|&c| c >= 0.0) {
            found = Some(Location {
                element: e as usize,
                bary: b,
            });
        }
    }
    found
}

/// Return the P2 shape function values.
pub fn shape(support: &TetraSupport, e: usize, p: [f64; 3]) -> [f64; 10] {
    let c = bary(&corners(support, e), p);
    let mut n = [0.0; 10];
    for i in 0..4 {
        n[i] = (2.0 * c[i] - 1.0) * c[i];
    }
    n[4] = 4.0 * c[3] * c[2];
    n[5] = 4.0 * c[0] * c[3];
    n[6] = 4.0 * c[0] * c[1];
    n[7] = 4.0 * c[1] * c[2];
    n[8] = 4.0 * c[1] * c[3];
    n[9] = 4.0 * c[0] * c[2];
    n
}

/// Return the P2 shape function derivatives.
pub fn shape_derivatives(support: &TetraSupport, e: usize, p: [f64; 3]) -> [[f64; 3]; 10] {
    let v = corners(support, e);
    let c = bary(&v, p);
    let (r, s, t) = (c[1], c[2], c[3]);
    // d(node)/d(r, s, t)
    let mut dn = [[0.0; 10]; 3];
    dn[0] = [
        4. * r + 4. * s + 4. * t - 3.,
        4. * r - 1.,
        0.,
        0.,
        0.,
        -4. * t,
        -8. * r - 4. * s - 4. * t + 4.,
        4. * s,
        4. * t,
        -4. * s,
    ];
    dn[1] = [
        4. * r + 4. * s + 4. * t - 3.,
        0.,
        4. * s - 1.,
        0.,
        4. * t,
        -4. * t,
        -4. * r,
        4. * r,
        0.,
        -4. * r - 8. * s - 4. * t + 4.,
    ];
    dn[2] = [
        4. * r + 4. * s + 4. * t - 3.,
        0.,
        0.,
        4. * t - 1.,
        4. * s,
        -4. * r - 4. * s - 8. * t + 4.,
        -4. * r,
        0.,
        4. * r,
        -4. * s,
    ];
    let m = inverse_jacobian(&v);
    std::array::from_fn(|n| std::array::from_fn(|a| (0..3).map(|b| m[a][b] * dn[b][n]).sum()))
}

/// Return the second derivatives of the P2 shape functions (6 components).
pub fn shape_d2(support: &TetraSupport, e: usize) -> [[f64; 10]; 6] {
    let jac = inverse_jacobian(&corners(support, e));
    let mut d2 = [[0.0; 10]; 6];
    let mut ii = 0;
    for i in 0..3 {
        for j in i..3 {
            for k in 0..3 {
                for l in 0..3 {
                    for n in 0..10 {
                        d2[ii][n] += jac[i][k] * jac[j][l] * HESSIAN[k][l][n];
                    }
                }
            }
            ii += 1;
        }
    }
    d2
}

/// Return the barycentre of a P2 element.
pub fn barycentre(support: &TetraSupport, e: usize) -> [f64; 3] {
    let v = corners(support, e);
    std::array::from_fn(|k| v.iter().map(|c| c[k]).sum::<f64>() / 4.0)
}

/// Return the volume of a P2 element.
pub fn volume(support: &TetraSupport, e: usize) -> f64 {
    let v = corners(support, e);
    dot(sub(v[1], v[0]), cross(sub(v[2], v[0]), sub(v[3], v[0]))).abs() / 6.0
}

/// Return the quadrature points (barycentric) and weights of a tetrahedron. The weights sum to 1.
pub fn tet_quadrature(rule: SampleRule) -> &'static [([f64; 4], f64)] {
    match rule {
        SampleRule::Centroid => &CENTROID,
        SampleRule::Gauss4 => &GAUSS4,
    }
}
