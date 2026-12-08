//! Adapter between the tetrahedral mesh and the mesh methods.
//!
//! This is the only file of `mesh_method` that names the mesh type. All points and vectors
//! are in the local frame of the support, if the name does not say "world".

use super::rows::par_map;
use loop_common_core::mesh::{
    Faces, Located, MeshOverrides, NO_ELEMENT, NO_NEIGHBOUR, Order, TetraSupport,
};
use loop_common_core::transform::RigidTransform;
use std::sync::Arc;

/// Axis pairs of the second derivative components `[xx, xy, xz, yy, yz, zz]`.
const D2_AXES: [(usize, usize); 6] = [(0, 0), (0, 1), (0, 2), (1, 1), (1, 2), (2, 2)];

/// The corners of the edge of each P2 edge node (element positions 4 to 9).
const P2_EDGES: [(usize, usize); 6] = [(2, 3), (0, 3), (0, 1), (1, 2), (1, 3), (0, 2)];

/// Reference coordinates `(r, s)` of the quadrature points on a face.
const FACE_POINTS: [(f64, f64); 3] = [
    (1.0 / 6.0, 1.0 / 6.0),
    (2.0 / 3.0, 1.0 / 6.0),
    (1.0 / 6.0, 2.0 / 3.0),
];

/// Quadrature points of the shared faces. The point `i` of face `k` has the index `k * q + i`.
pub(crate) struct FaceSamples {
    /// Number of points on each face.
    pub(crate) q: usize,
    /// Weight of each point, if `weights` is `None`.
    pub(crate) weight: f64,
    /// Weights of the caller, one for each point.
    pub(crate) weights: Option<Vec<f64>>,
    /// Barycentric coordinates in the element `pairs[k][0]`.
    pub(crate) bary_a: Vec<[f64; 4]>,
    /// Barycentric coordinates in the element `pairs[k][1]`.
    pub(crate) bary_b: Vec<[f64; 4]>,
    /// The points in the local frame.
    pub(crate) local: Vec<[f64; 3]>,
}

impl FaceSamples {
    /// Return the weight of point `p`.
    pub(crate) fn weight_at(&self, p: usize) -> f64 {
        self.weights.as_ref().map_or(self.weight, |w| w[p])
    }
}

/// View of the mesh. The data of the caller replaces the data of the mesh.
pub(crate) struct MeshView {
    mesh: Arc<TetraSupport>,
    overrides: MeshOverrides,
    /// Number of faces of the caller on each element.
    shared: Option<Vec<usize>>,
}

impl MeshView {
    /// Make a view of `mesh`.
    pub(crate) fn new(mesh: Arc<TetraSupport>) -> MeshView {
        MeshView {
            mesh,
            overrides: MeshOverrides::default(),
            shared: None,
        }
    }

    /// Use the data of the caller. Error: the reason why the data does not fit the mesh.
    pub(crate) fn set_overrides(&mut self, o: MeshOverrides) -> Result<(), &'static str> {
        let (n_elements, n_nodes) = (self.n_elements(), self.n_nodes());
        if let Some(f) = &o.faces {
            if f.nodes.len() != f.pairs.len() || f.normals.len() != f.pairs.len() {
                return Err("faces: pairs, nodes and normals must have the same length");
            }
            if f.pairs.iter().flatten().any(|&e| e as usize >= n_elements) {
                return Err("faces: an element index is out of range");
            }
            if f.nodes.iter().flatten().any(|&n| n as usize >= n_nodes) {
                return Err("faces: a node index is out of range");
            }
        }
        if let Some(q) = &o.quadrature {
            let Some(f) = &o.faces else {
                return Err("quadrature needs faces");
            };
            let n = q.per_face.checked_mul(f.pairs.len());
            if n.and_then(|n| n.checked_mul(3)) != Some(q.points.len()) {
                return Err("quadrature: points must have 3 * per_face * n_faces values");
            }
            if n != Some(q.weights.len()) {
                return Err("quadrature: weights must have per_face * n_faces values");
            }
        }
        self.shared = o.faces.as_ref().map(|f| {
            let mut count = vec![0; n_elements];
            for &e in f.pairs.iter().flatten() {
                count[e as usize] += 1;
            }
            count
        });
        self.overrides = o;
        Ok(())
    }

    /// Return the barycentric coordinates of the local point `p` in element `e`. The point
    /// can be outside the element.
    fn bary_at(&self, e: usize, p: [f64; 3]) -> [f64; 4] {
        let g = self.bary_gradients(e);
        let x0 = self.node(self.element(e)[0] as usize);
        let d = [p[0] - x0[0], p[1] - x0[1], p[2] - x0[2]];
        let mut b = [0.0; 4];
        for i in 1..4 {
            b[i] = g[i][0] * d[0] + g[i][1] * d[1] + g[i][2] * d[2];
        }
        b[0] = 1.0 - b[1] - b[2] - b[3];
        b
    }

    /// Return the order of the elements.
    pub(crate) fn order(&self) -> Order {
        self.mesh.order()
    }

    /// Return the number of nodes of one element (4 or 10).
    pub(crate) fn width(&self) -> usize {
        self.mesh.width()
    }

    /// Return the number of nodes.
    pub(crate) fn n_nodes(&self) -> usize {
        self.mesh.n_nodes()
    }

    /// Return the number of elements.
    pub(crate) fn n_elements(&self) -> usize {
        self.mesh.n_elements()
    }

    /// Return the position of node `i`.
    pub(crate) fn node(&self, i: usize) -> [f64; 3] {
        self.mesh.nodes()[i]
    }

    /// Return the node indices of element `e`.
    pub(crate) fn element(&self, e: usize) -> &[u32] {
        self.mesh.element(e)
    }

    /// Return the mean of the 4 corners of element `e`.
    pub(crate) fn barycentre(&self, e: usize) -> [f64; 3] {
        self.mesh.barycentre(e)
    }

    /// Find the element of each local point (3 values for each point).
    ///
    /// # Panics
    ///
    /// Panics if `points.len()` is not a multiple of 3. The caller must check the length.
    pub(crate) fn locate_batch(&self, points: &[f64]) -> Located {
        assert!(
            points.len().is_multiple_of(3),
            "the number of values must be a multiple of 3"
        );
        if let Some(search) = &self.overrides.search {
            let points = points.as_chunks::<3>().0;
            let found = par_map(points.len(), |i| {
                let p = points[i];
                let e = p
                    .iter()
                    .all(|x| x.is_finite())
                    .then(|| search.locate(&self.mesh, p))
                    .flatten()
                    .map(|l| l.element)
                    .filter(|&e| e < self.n_elements());
                e.map_or((NO_ELEMENT, [f64::NAN; 4]), |e| {
                    (e as u32, self.bary_at(e, p))
                })
            });
            let (element, bary) = found.into_iter().unzip();
            return Located { element, bary };
        }
        if self.mesh.frame().is_none() {
            return self.mesh.locate_batch(points);
        }
        // The mesh takes world points.
        let world: Vec<f64> = points
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|&p| self.to_world(p))
            .collect();
        self.mesh.locate_batch(&world)
    }

    /// Return the shape function values. The first `width` entries are used.
    pub(crate) fn shape(&self, bary: [f64; 4]) -> [f64; 10] {
        self.mesh.shape(bary)
    }

    /// Return the shape function gradients `[node][axis]` of element `e`.
    pub(crate) fn shape_gradients(&self, e: usize, bary: [f64; 4]) -> [[f64; 3]; 10] {
        self.mesh.shape_gradients(e, bary)
    }

    /// Return the gradients of the 4 barycentric coordinates of element `e`.
    pub(crate) fn bary_gradients(&self, e: usize) -> [[f64; 3]; 4] {
        self.mesh.bary_gradients(e)
    }

    /// Return the second derivatives `[component][node]` of the shape functions of element
    /// `e`, components `[xx, xy, xz, yy, yz, zz]`. They are constant in the element.
    /// Use this for a P2 mesh only.
    pub(crate) fn shape_d2(&self, e: usize) -> [[f64; 10]; 6] {
        let g = self.bary_gradients(e);
        D2_AXES.map(|(j, k)| {
            let mut d2 = [0.0; 10];
            for i in 0..4 {
                d2[i] = 4.0 * g[i][j] * g[i][k];
            }
            for (n, &(a, b)) in P2_EDGES.iter().enumerate() {
                d2[4 + n] = 4.0 * (g[a][j] * g[b][k] + g[b][j] * g[a][k]);
            }
            d2
        })
    }

    /// Return the shared faces.
    pub(crate) fn faces(&self) -> &Faces {
        self.overrides.faces.as_ref().unwrap_or(self.mesh.faces())
    }

    /// Return the number of faces of element `e` that have a neighbour.
    pub(crate) fn n_shared_faces(&self, e: usize) -> usize {
        if let Some(count) = &self.shared {
            return count[e];
        }
        self.mesh
            .neighbours(e)
            .iter()
            .filter(|&&n| n != NO_NEIGHBOUR)
            .count()
    }

    /// Return the quadrature points of the shared faces: the points of the caller, or 3
    /// points for each face.
    pub(crate) fn face_samples(&self) -> FaceSamples {
        let faces = self.faces();
        if let Some(quadrature) = &self.overrides.quadrature {
            let local = quadrature.points.as_chunks::<3>().0.to_vec();
            let bary = |side: usize| {
                par_map(local.len(), |p| {
                    let e = faces.pairs[p / quadrature.per_face][side];
                    self.bary_at(e as usize, local[p])
                })
            };
            let (bary_a, bary_b) = (bary(0), bary(1));
            return FaceSamples {
                q: quadrature.per_face,
                weight: 0.0,
                weights: Some(quadrature.weights.clone()),
                bary_a,
                bary_b,
                local,
            };
        }
        let q = FACE_POINTS.len();
        let n = q * faces.nodes.len();
        let mut s = FaceSamples {
            q,
            weight: 1.0 / 6.0,
            weights: None,
            bary_a: Vec::with_capacity(n),
            bary_b: Vec::with_capacity(n),
            local: Vec::with_capacity(n),
        };
        for (nodes, pair) in faces.nodes.iter().zip(&faces.pairs) {
            let x = nodes.map(|node| self.node(node as usize));
            for (r, t) in FACE_POINTS {
                let w = [1.0 - r - t, r, t];
                let point: [f64; 3] =
                    std::array::from_fn(|k| w[0] * x[0][k] + w[1] * x[1][k] + w[2] * x[2][k]);
                // The coordinates in element `e`: 0 for the corner that is not on the face.
                let bary = |e: u32| -> [f64; 4] {
                    // The nodes of a face of the caller can be different from the corners.
                    if self.overrides.faces.is_some() {
                        return self.bary_at(e as usize, point);
                    }
                    let corners = self.element(e as usize);
                    std::array::from_fn(|c| {
                        nodes
                            .iter()
                            .position(|&node| node == corners[c])
                            .map_or(0.0, |i| w[i])
                    })
                };
                s.bary_a.push(bary(pair[0]));
                s.bary_b.push(bary(pair[1]));
                s.local.push(point);
            }
        }
        s
    }

    /// Return the mean of the 3 nodes of each shared face.
    pub(crate) fn face_centres(&self) -> Vec<[f64; 3]> {
        self.faces()
            .nodes
            .iter()
            .map(|nodes| {
                let x = nodes.map(|node| self.node(node as usize));
                std::array::from_fn(|k| (x[0][k] + x[1][k] + x[2][k]) / 3.0)
            })
            .collect()
    }

    /// Return the world position of a local point.
    pub(crate) fn to_world(&self, q: [f64; 3]) -> [f64; 3] {
        self.frame().to_world(q)
    }

    /// Return a world vector in the local frame.
    pub(crate) fn vector_to_local(&self, v: [f64; 3]) -> [f64; 3] {
        self.frame().vector_to_local(v)
    }

    /// Return the frame of the mesh. No frame is the identity.
    fn frame(&self) -> RigidTransform {
        self.mesh
            .frame()
            .copied()
            .unwrap_or(RigidTransform::IDENTITY)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use loop_common_core::mesh::Orientation;

    /// P2 mesh of the unit corner tetrahedron, with a second element on the face x+y+z=1
    /// if `two` is true.
    fn view(two: bool, frame: Option<RigidTransform>) -> MeshView {
        let mut nodes = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
        ];
        let mut elements = vec![0, 1, 2, 3];
        if two {
            nodes.push([1.0, 1.0, 1.0]);
            elements.extend([4, 3, 2, 1]);
        }
        let mesh =
            TetraSupport::new_p2_from_p1(nodes, elements, None, Orientation::Any, frame).unwrap();
        MeshView::new(Arc::new(mesh))
    }

    #[test]
    fn shape_d2_equals_the_difference_of_the_gradients() {
        let v = view(false, None);
        let bary = [0.1, 0.2, 0.3, 0.4];
        let g = v.bary_gradients(0);
        let h = 1e-5;
        let d2 = v.shape_d2(0);
        for (c, &(j, k)) in D2_AXES.iter().enumerate() {
            let at = |s: f64| v.shape_gradients(0, std::array::from_fn(|i| bary[i] + s * g[i][k]));
            let (plus, minus) = (at(h), at(-h));
            for n in 0..10 {
                let diff = (plus[n][j] - minus[n][j]) / (2.0 * h);
                assert!(
                    (d2[c][n] - diff).abs() < 1e-6,
                    "component {c}, node {n}: {} and {diff}",
                    d2[c][n]
                );
            }
        }
    }

    #[test]
    fn shape_d2_sums_to_zero_over_the_nodes() {
        for component in view(false, None).shape_d2(0) {
            assert!(component.iter().sum::<f64>().abs() < 1e-12);
        }
    }

    #[test]
    fn face_samples_are_the_same_points_in_both_elements() {
        let v = view(true, None);
        let s = v.face_samples();
        let n_faces = v.faces().pairs.len();
        assert_eq!(n_faces, 1);
        assert_eq!((s.q, s.weight), (3, 1.0 / 6.0));
        assert_eq!(s.local.len(), 3 * n_faces);
        for (k, pair) in v.faces().pairs.iter().enumerate() {
            for i in 0..s.q {
                let p = k * s.q + i;
                for (e, bary) in [(pair[0], s.bary_a[p]), (pair[1], s.bary_b[p])] {
                    assert!((bary.iter().sum::<f64>() - 1.0).abs() < 1e-12);
                    let corners = &v.element(e as usize)[..4];
                    for axis in 0..3 {
                        let x: f64 = (0..4)
                            .map(|c| bary[c] * v.node(corners[c] as usize)[axis])
                            .sum();
                        assert!((x - s.local[p][axis]).abs() < 1e-12);
                    }
                }
            }
        }
        let centre = v.face_centres()[0];
        assert!(centre.iter().all(|x| (x - 1.0 / 3.0).abs() < 1e-12));
    }

    #[test]
    fn locate_batch_takes_local_points() {
        let turn = [[0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
        let frame = RigidTransform::new([10.0, 20.0, 30.0], turn).unwrap();
        let v = view(true, Some(frame));
        assert_eq!((v.n_shared_faces(0), v.n_shared_faces(1)), (1, 1));
        let found = v.locate_batch(&[0.1, 0.2, 0.3, 0.6, 0.6, 0.6]);
        assert_eq!(found.element, [0, 1]);
        for (a, b) in found.bary[0].iter().zip([0.4, 0.1, 0.2, 0.3]) {
            assert!((a - b).abs() < 1e-12);
        }
    }

    #[test]
    #[should_panic(expected = "multiple of 3")]
    fn locate_batch_panics_on_a_bad_length() {
        let frame = RigidTransform::IDENTITY;
        view(false, Some(frame)).locate_batch(&[0.1, 0.2, 0.3, 0.4]);
    }
}
