//! The methods of `TetraSupport`.

use super::lookup::Lookup;
use super::p2::{self, EdgeNumbering, add_edge_nodes};
use super::{
    Faces, Located, Location, MeshError, NO_NEIGHBOUR, Obb, Order, Orientation, TetraSupport,
};
use crate::transform::RigidTransform;

impl TetraSupport {
    /// Make a mesh. `elements` has `width` values for each element (4 for P1, 10 for P2).
    ///
    /// `neighbours`: `None` makes the table; `Some` checks it against the elements (4 values
    /// for each element, `NO_NEIGHBOUR` for a border). The nodes are in the local frame.
    /// `frame` maps world to local coordinates (`None` is the identity).
    pub fn new(
        order: Order,
        nodes: Vec<[f64; 3]>,
        elements: Vec<u32>,
        neighbours: Option<Vec<u32>>,
        orientation: Orientation,
        frame: Option<RigidTransform>,
    ) -> Result<TetraSupport, MeshError> {
        let width = match order {
            Order::P1 => 4,
            Order::P2 => 10,
        };
        // Step 1: element length and finite coordinates.
        if !elements.len().is_multiple_of(width) {
            return Err(MeshError::BadElementLength {
                len: elements.len(),
                width,
            });
        }
        if let Some(node) = nodes.iter().position(|p| p.iter().any(|c| !c.is_finite())) {
            return Err(MeshError::NonFiniteNode { node });
        }
        // Step 2: node indices.
        for (e, row) in elements.chunks_exact(width).enumerate() {
            if let Some(&node) = row.iter().find(|&&n| n as usize >= nodes.len()) {
                return Err(MeshError::NodeIndexOutOfRange { element: e, node });
            }
        }
        // Step 3: volumes.
        let n_elements = elements.len() / width;
        let mut corners = Vec::with_capacity(n_elements);
        for (e, row) in elements.chunks_exact(width).enumerate() {
            let c: [u32; 4] = [row[0], row[1], row[2], row[3]];
            let v = corner_points(&nodes, &c);
            let det = determinant(&edge_matrix(&v));
            let mut l = 0.0_f64;
            for i in 0..4 {
                for j in (i + 1)..4 {
                    l = l.max(norm(sub(v[j], v[i])));
                }
            }
            if !det.is_finite() || det.abs() <= 1e-14 * l * l * l {
                return Err(MeshError::EmptyElement { element: e });
            }
            let volume = det / 6.0;
            if orientation == Orientation::Positive && volume <= 0.0 {
                return Err(MeshError::InvertedElement { element: e, volume });
            }
            corners.push(c);
        }
        // Step 4: unused nodes.
        let mut used = vec![false; nodes.len()];
        for &n in &elements {
            used[n as usize] = true;
        }
        if let Some(node) = used.iter().position(|&u| !u) {
            return Err(MeshError::UnusedNode { node });
        }
        // Step 5: neighbours.
        let made = build_neighbours(&corners)?;
        let neighbours = match neighbours {
            None => made,
            Some(given) => {
                if given.len() != made.len() {
                    return Err(MeshError::NeighboursMismatch {
                        element: 0,
                        slot: 0,
                    });
                }
                if let Some(k) = given.iter().zip(&made).position(|(a, b)| a != b) {
                    return Err(MeshError::NeighboursMismatch {
                        element: k / 4,
                        slot: k % 4,
                    });
                }
                given
            }
        };
        // Step 6: faces, inverse matrices, lookup, digest.
        let faces = build_faces(&neighbours, &nodes, &corners);
        let inv = corners
            .iter()
            .map(|c| invert(&edge_matrix(&corner_points(&nodes, c))))
            .collect();
        let lookup = Lookup::build(&nodes, &elements, width, &neighbours, n_elements);
        let digest = fnv_digest(&nodes, &elements);
        Ok(TetraSupport {
            order,
            nodes,
            elements,
            neighbours,
            faces,
            frame,
            inv,
            lookup,
            digest,
        })
    }

    /// Make a P2 mesh from P1 elements. The edge nodes use `EdgeNumbering::Sorted`.
    pub fn new_p2_from_p1(
        nodes: Vec<[f64; 3]>,
        elements: Vec<u32>,
        neighbours: Option<Vec<u32>>,
        orientation: Orientation,
        frame: Option<RigidTransform>,
    ) -> Result<TetraSupport, MeshError> {
        // Check the 4-node elements first, so an error names the P1 element.
        TetraSupport::new(
            Order::P1,
            nodes.clone(),
            elements.clone(),
            neighbours.clone(),
            orientation,
            frame,
        )?;
        let (nodes, elements) = add_edge_nodes(&nodes, &elements, EdgeNumbering::Sorted);
        TetraSupport::new(Order::P2, nodes, elements, neighbours, orientation, frame)
    }

    /// Return the 4 corner nodes of element `e`.
    fn corners(&self, e: usize) -> [u32; 4] {
        let r = self.element(e);
        [r[0], r[1], r[2], r[3]]
    }

    /// Return the order of the elements.
    pub fn order(&self) -> Order {
        self.order
    }

    /// Return the number of nodes of an element: 4 or 10.
    pub fn width(&self) -> usize {
        match self.order {
            Order::P1 => 4,
            Order::P2 => 10,
        }
    }

    /// Return the number of nodes.
    pub fn n_nodes(&self) -> usize {
        self.nodes.len()
    }

    /// Return the number of elements.
    pub fn n_elements(&self) -> usize {
        self.elements.len() / self.width()
    }

    /// Return the node coordinates, local frame.
    pub fn nodes(&self) -> &[[f64; 3]] {
        &self.nodes
    }

    /// Return the node indices of element `e`, Python order.
    pub fn element(&self, e: usize) -> &[u32] {
        let w = self.width();
        &self.elements[w * e..w * (e + 1)]
    }

    /// Return the 4 neighbours of element `e`. `NO_NEIGHBOUR` is a border face.
    pub fn neighbours(&self, e: usize) -> [u32; 4] {
        std::array::from_fn(|k| self.neighbours[4 * e + k])
    }

    /// Return the shared faces.
    pub fn faces(&self) -> &Faces {
        &self.faces
    }

    /// Return the transform between world and local coordinates, if any.
    pub fn frame(&self) -> Option<&RigidTransform> {
        self.frame.as_ref()
    }

    /// Return the FNV-1a 64 hash of the node bits and the elements.
    pub fn digest(&self) -> u64 {
        self.digest
    }

    /// Return the volume `|V|` of element `e`.
    pub fn volume(&self, e: usize) -> f64 {
        let v = corner_points(&self.nodes, &self.corners(e));
        determinant(&edge_matrix(&v)).abs() / 6.0
    }

    /// Return the mean of the 4 corners of element `e`, local frame.
    pub fn barycentre(&self, e: usize) -> [f64; 3] {
        let v = corner_points(&self.nodes, &self.corners(e));
        std::array::from_fn(|k| 0.25 * (v[0][k] + v[1][k] + v[2][k] + v[3][k]))
    }

    /// Return the oriented box of the mesh.
    pub fn obb(&self) -> &Obb {
        &self.lookup.obb
    }

    /// Find the element of a point in world coordinates. `None`: the point is outside.
    pub fn locate(&self, _p: [f64; 3]) -> Option<Location> {
        todo!()
    }

    /// Find the elements of many points. `points` has 3 values for each point, world coordinates.
    pub fn locate_batch(&self, _points: &[f64]) -> Located {
        todo!()
    }

    /// Find the element of a point with the same test, but over all elements. For tests.
    pub fn locate_brute_force(&self, _p: [f64; 3]) -> Option<Location> {
        todo!()
    }

    /// Return the gradients of the 4 barycentric coordinates of element `e`, local frame.
    pub fn bary_gradients(&self, e: usize) -> [[f64; 3]; 4] {
        let m = &self.inv[e];
        let g1 = [m[0], m[1], m[2]];
        let g2 = [m[3], m[4], m[5]];
        let g3 = [m[6], m[7], m[8]];
        let g0 = std::array::from_fn(|k| -(g1[k] + g2[k] + g3[k]));
        [g0, g1, g2, g3]
    }

    /// Return the shape function values. The first `width` entries are used.
    pub fn shape(&self, bary: [f64; 4]) -> [f64; 10] {
        match self.order {
            Order::P1 => {
                let mut n = [0.0; 10];
                n[..4].copy_from_slice(&bary);
                n
            }
            Order::P2 => p2::shape(bary),
        }
    }

    /// Return the shape function gradients of element `e`, local frame.
    pub fn shape_gradients(&self, e: usize, bary: [f64; 4]) -> [[f64; 3]; 10] {
        match self.order {
            Order::P1 => {
                let mut n = [[0.0; 3]; 10];
                n[..4].copy_from_slice(&self.bary_gradients(e));
                n
            }
            Order::P2 => p2::shape_gradients(self, e, bary),
        }
    }
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn norm(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn corner_points(nodes: &[[f64; 3]], c: &[u32; 4]) -> [[f64; 3]; 4] {
    std::array::from_fn(|i| nodes[c[i] as usize])
}

/// Return `E = [v1 - v0, v2 - v0, v3 - v0]` as columns, row-major.
fn edge_matrix(v: &[[f64; 3]; 4]) -> [f64; 9] {
    let a = sub(v[1], v[0]);
    let b = sub(v[2], v[0]);
    let c = sub(v[3], v[0]);
    [a[0], b[0], c[0], a[1], b[1], c[1], a[2], b[2], c[2]]
}

fn determinant(m: &[f64; 9]) -> f64 {
    m[0] * (m[4] * m[8] - m[5] * m[7]) - m[1] * (m[3] * m[8] - m[5] * m[6])
        + m[2] * (m[3] * m[7] - m[4] * m[6])
}

/// Return the inverse of a row-major 3 by 3 matrix.
fn invert(m: &[f64; 9]) -> [f64; 9] {
    let d = determinant(m);
    [
        (m[4] * m[8] - m[5] * m[7]) / d,
        (m[2] * m[7] - m[1] * m[8]) / d,
        (m[1] * m[5] - m[2] * m[4]) / d,
        (m[5] * m[6] - m[3] * m[8]) / d,
        (m[0] * m[8] - m[2] * m[6]) / d,
        (m[2] * m[3] - m[0] * m[5]) / d,
        (m[3] * m[7] - m[4] * m[6]) / d,
        (m[1] * m[6] - m[0] * m[7]) / d,
        (m[0] * m[4] - m[1] * m[3]) / d,
    ]
}

/// Return the sorted corner nodes of the face of element `c` that is opposite corner `i`.
fn face_of(c: &[u32; 4], i: usize) -> [u32; 3] {
    let mut f: Vec<u32> = (0..4).filter(|&k| k != i).map(|k| c[k]).collect();
    f.sort_unstable();
    [f[0], f[1], f[2]]
}

/// Make the neighbour table: 4 values for each element, slot `i` is across corner `i`.
fn build_neighbours(corners: &[[u32; 4]]) -> Result<Vec<u32>, MeshError> {
    let mut list: Vec<([u32; 3], usize, usize)> = Vec::with_capacity(4 * corners.len());
    for (e, c) in corners.iter().enumerate() {
        for i in 0..4 {
            list.push((face_of(c, i), e, i));
        }
    }
    list.sort_unstable();
    let mut table = vec![NO_NEIGHBOUR; 4 * corners.len()];
    let mut k = 0;
    while k < list.len() {
        let mut end = k + 1;
        while end < list.len() && list[end].0 == list[k].0 {
            end += 1;
        }
        match end - k {
            1 => {}
            2 => {
                let (_, e0, i0) = list[k];
                let (_, e1, i1) = list[k + 1];
                table[4 * e0 + i0] = e1 as u32;
                table[4 * e1 + i1] = e0 as u32;
            }
            _ => return Err(MeshError::NonManifoldFace { face: list[k].0 }),
        }
        k = end;
    }
    Ok(table)
}

/// Make the shared faces in the order of the Python face table.
fn build_faces(neighbours: &[u32], nodes: &[[f64; 3]], corners: &[[u32; 4]]) -> Faces {
    let mut faces = Faces {
        pairs: Vec::new(),
        nodes: Vec::new(),
        normals: Vec::new(),
    };
    for (e, c) in corners.iter().enumerate() {
        let mut found: Vec<(u32, usize)> = (0..4)
            .map(|i| (neighbours[4 * e + i], i))
            .filter(|&(n, _)| n != NO_NEIGHBOUR && (n as usize) < e)
            .collect();
        found.sort_unstable();
        for (n, i) in found {
            let f = face_of(c, i);
            let p = |k: usize| nodes[f[k] as usize];
            faces.pairs.push([e as u32, n]);
            faces.nodes.push(f);
            faces.normals.push(cross(sub(p(1), p(0)), sub(p(2), p(0))));
        }
    }
    faces
}

/// Hash the node bits and the element indices with FNV-1a 64.
fn fnv_digest(nodes: &[[f64; 3]], elements: &[u32]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |bytes: &[u8]| {
        for &b in bytes {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    for p in nodes {
        for c in p {
            feed(&c.to_le_bytes());
        }
    }
    for n in elements {
        feed(&n.to_le_bytes());
    }
    h
}
