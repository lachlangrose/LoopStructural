//! Tetrahedral meshes: element search, shape functions and fields.

pub mod field;
pub mod p2;
pub mod tetra;

/// The order of the shape functions of a mesh.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Order {
    /// Linear elements with 4 nodes.
    P1,
    /// Quadratic elements with 10 nodes.
    P2,
}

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

/// Shared faces of neighbour elements (edge-jump rows).
#[derive(Debug, Clone, PartialEq)]
pub struct Faces {
    /// The two elements of each face (`shared_element_relationships`).
    pub pairs: Vec<[u32; 2]>,
    /// The three nodes of each face (`shared_elements`).
    pub nodes: Vec<[u32; 3]>,
    /// The normal of each face (`shared_element_norm`).
    pub normals: Vec<[f64; 3]>,
    /// P2: number of points per face, points (n_faces x q x 3, local) and weights (n_faces x q).
    pub quadrature: Option<(usize, Vec<f64>, Vec<f64>)>,
}

/// A tetrahedral mesh in the local frame.
#[derive(Debug, Clone)]
pub struct TetraSupport {
    /// The order of the elements.
    pub order: Order,
    /// The node coordinates, local frame.
    pub nodes: Vec<[f64; 3]>,
    /// 4 (P1) or 10 (P2) node indices for each element, Python order.
    pub elements: Vec<u32>,
    /// The element search.
    pub search: Search,
    /// None for a field that is only evaluated.
    pub faces: Option<Faces>,
    /// The origin of the local frame, if any.
    pub local_origin: Option<[f64; 3]>,
    /// The rotation of the local frame, if any.
    pub local_rotation: Option<[[f64; 3]; 3]>,
    /// Hash of nodes, elements and search (warm start check).
    pub digest: u64,
}

/// The element of a point and its barycentric coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Location {
    pub element: usize,
    pub bary: [f64; 4],
}

impl TetraSupport {
    /// Return the number of elements.
    pub fn n_elements(&self) -> usize {
        self.elements.len() / self.width()
    }

    /// Return the number of nodes of an element: 4 or 10.
    pub fn width(&self) -> usize {
        match self.order {
            Order::P1 => 4,
            Order::P2 => 10,
        }
    }

    /// Return the node indices of element `e`.
    pub fn element(&self, e: usize) -> &[u32] {
        let w = self.width();
        &self.elements[w * e..w * (e + 1)]
    }

    /// Find the element of a local point. None: the point is outside.
    pub fn locate(&self, p: [f64; 3]) -> Option<Location> {
        match self.order {
            Order::P1 => tetra::locate(self, p),
            Order::P2 => p2::locate(self, p),
        }
    }

    /// Return the shape function values (the first `width` entries are used).
    pub fn shape(&self, e: usize, p: [f64; 3]) -> [f64; 10] {
        match self.order {
            Order::P1 => tetra::shape(self, e, p),
            Order::P2 => p2::shape(self, e, p),
        }
    }

    /// Return the shape function derivatives, local frame.
    pub fn shape_derivatives(&self, e: usize, p: [f64; 3]) -> [[f64; 3]; 10] {
        match self.order {
            Order::P1 => tetra::shape_derivatives(self, e, p),
            Order::P2 => p2::shape_derivatives(self, e, p),
        }
    }

    /// Return the barycentre of element `e`.
    pub fn barycentre(&self, e: usize) -> [f64; 3] {
        match self.order {
            Order::P1 => tetra::barycentre(self, e),
            Order::P2 => p2::barycentre(self, e),
        }
    }

    /// Return the volume of element `e`: `|det| / 6`.
    pub fn volume(&self, e: usize) -> f64 {
        match self.order {
            Order::P1 => tetra::volume(self, e),
            Order::P2 => p2::volume(self, e),
        }
    }
}
