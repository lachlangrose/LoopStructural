//! The methods of `TetraSupport`.

use super::{Faces, Located, Location, MeshError, Obb, Order, Orientation, TetraSupport};
use crate::transform::RigidTransform;

impl TetraSupport {
    /// Make a mesh. `elements` has `width` values for each element (4 for P1, 10 for P2).
    ///
    /// `neighbours`: `None` makes the table; `Some` checks it against the elements (4 values
    /// for each element, `NO_NEIGHBOUR` for a border). The nodes are in the local frame.
    /// `frame` maps world to local coordinates (`None` is the identity).
    pub fn new(
        _order: Order,
        _nodes: Vec<[f64; 3]>,
        _elements: Vec<u32>,
        _neighbours: Option<Vec<u32>>,
        _orientation: Orientation,
        _frame: Option<RigidTransform>,
    ) -> Result<TetraSupport, MeshError> {
        todo!()
    }

    /// Make a P2 mesh from P1 elements. The edge nodes use `EdgeNumbering::Sorted`.
    pub fn new_p2_from_p1(
        _nodes: Vec<[f64; 3]>,
        _elements: Vec<u32>,
        _neighbours: Option<Vec<u32>>,
        _orientation: Orientation,
        _frame: Option<RigidTransform>,
    ) -> Result<TetraSupport, MeshError> {
        todo!()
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
    pub fn volume(&self, _e: usize) -> f64 {
        todo!()
    }

    /// Return the mean of the 4 corners of element `e`, local frame.
    pub fn barycentre(&self, _e: usize) -> [f64; 3] {
        todo!()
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
    pub fn bary_gradients(&self, _e: usize) -> [[f64; 3]; 4] {
        todo!()
    }

    /// Return the shape function values. The first `width` entries are used.
    pub fn shape(&self, _bary: [f64; 4]) -> [f64; 10] {
        todo!()
    }

    /// Return the shape function gradients of element `e`, local frame.
    pub fn shape_gradients(&self, _e: usize, _bary: [f64; 4]) -> [[f64; 3]; 10] {
        todo!()
    }
}
