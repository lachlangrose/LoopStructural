//! Mesh data that the common mesh does not hold: the face quadrature, the recipe flag for
//! the faces, and the helpers for points and second derivatives.
//!
//! Spec 015 moves this module to `loop_interpolation_core`.

use loop_common_core::mesh::{Location, TetraSupport};

/// The quadrature points of the shared faces (P2 edge jumps).
#[derive(Debug, Clone, PartialEq)]
pub struct FaceQuadrature {
    /// The number of points on each face.
    pub per_face: usize,
    /// The points in the local frame: `n_faces * per_face * 3` values.
    pub points: Vec<f64>,
    /// The weights: `n_faces * per_face` values.
    pub weights: Vec<f64>,
}

/// The parts of a mesh recipe that `TetraSupport` does not hold.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MeshExtra {
    /// True when the recipe has a `faces` key (the edge-jump rows then use the mesh faces).
    pub has_faces: bool,
    /// The face quadrature of the recipe, if any.
    pub quadrature: Option<FaceQuadrature>,
}

/// Return the barycentric coordinates of a local point in element `e`.
pub fn bary_at(s: &TetraSupport, e: usize, p: [f64; 3]) -> [f64; 4] {
    let g = s.bary_gradients(e);
    let x0 = s.nodes()[s.element(e)[0] as usize];
    let d = [p[0] - x0[0], p[1] - x0[1], p[2] - x0[2]];
    let mut b = [0.0; 4];
    for i in 1..4 {
        b[i] = g[i][0] * d[0] + g[i][1] * d[1] + g[i][2] * d[2];
    }
    b[0] = 1.0 - b[1] - b[2] - b[3];
    b
}

/// Return the shape function values at a local point of element `e`.
pub fn shape_at(s: &TetraSupport, e: usize, p: [f64; 3]) -> [f64; 10] {
    s.shape(bary_at(s, e, p))
}

/// Return the shape function gradients (local frame) at a local point of element `e`.
pub fn shape_derivatives_at(s: &TetraSupport, e: usize, p: [f64; 3]) -> [[f64; 3]; 10] {
    s.shape_gradients(e, bary_at(s, e, p))
}

/// Find the element of a local point. The mesh `locate` takes world points.
pub fn locate_local(s: &TetraSupport, p: [f64; 3]) -> Option<Location> {
    match s.frame() {
        Some(f) => s.locate(f.to_world(p)),
        None => s.locate(p),
    }
}

/// Return the second derivatives of the P2 shape functions of element `e` (6 components:
/// xx, xy, xz, yy, yz, zz).
pub fn shape_d2(s: &TetraSupport, e: usize) -> [[f64; 10]; 6] {
    let g = s.bary_gradients(e);
    // Second derivatives of the 10 shape functions with respect to the 4 barycentric
    // coordinates. A corner node has 4 on its diagonal; an edge node has 4 off the diagonal.
    let mut h = [[[0.0; 10]; 4]; 4];
    for (i, hi) in h.iter_mut().enumerate() {
        hi[i][i] = 4.0;
    }
    // Edge nodes 4 to 9 are the edges (3,2), (0,3), (0,1), (1,2), (1,3), (0,2).
    for (n, (a, b)) in [(3, 2), (0, 3), (0, 1), (1, 2), (1, 3), (0, 2)]
        .into_iter()
        .enumerate()
    {
        h[a][b][n + 4] = 4.0;
        h[b][a][n + 4] = 4.0;
    }
    let mut d2 = [[0.0; 10]; 6];
    let mut ii = 0;
    for a in 0..3 {
        for b in a..3 {
            for k in 0..4 {
                for l in 0..4 {
                    let w = g[k][a] * g[l][b];
                    for n in 0..10 {
                        d2[ii][n] += w * h[k][l][n];
                    }
                }
            }
            ii += 1;
        }
    }
    d2
}
