//! Tetrahedral meshes: construction, element lookup and shape functions.

mod error;
mod lookup;
pub mod p2;
pub mod quality;
mod split;
pub mod tetgen;
mod tetra;

pub use error::MeshError;
pub use quality::{ElementQuality, QualityReport};
pub use tetgen::{TetgenSource, read_tetgen, read_tetgen_paths};

use crate::transform::RigidTransform;
use std::sync::Arc;

/// The value of a missing neighbour (a border face).
pub const NO_NEIGHBOUR: u32 = u32::MAX;
/// The value of a missing element in a batch result.
pub const NO_ELEMENT: u32 = u32::MAX;
/// A point is in an element when the smallest barycentric coordinate is at least `-BARY_TOL`.
pub const BARY_TOL: f64 = 1e-9;

/// The order of the shape functions of a mesh.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    /// Linear elements with 4 nodes.
    P1,
    /// Quadratic elements with 10 nodes.
    P2,
}

/// The rule for the sign of the element volume.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    /// Accept any sign of the volume.
    Any,
    /// Accept only a positive volume.
    Positive,
}

/// The element of a point and its barycentric coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Location {
    /// The element index.
    pub element: usize,
    /// The barycentric coordinates of the point.
    pub bary: [f64; 4],
}

/// The result of a batch lookup. A point with no element has `NO_ELEMENT` and NaN coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct Located {
    /// The element of each point, or `NO_ELEMENT`.
    pub element: Vec<u32>,
    /// The barycentric coordinates of each point.
    pub bary: Vec<[f64; 4]>,
}

/// Shared faces of neighbour elements.
#[derive(Debug, Clone, PartialEq)]
pub struct Faces {
    /// The two elements `[i, j]` of each face, `i > j`, sorted by `i` then `j`.
    pub pairs: Vec<[u32; 2]>,
    /// The 3 corner nodes of each face, ascending.
    pub nodes: Vec<[u32; 3]>,
    /// The normal of each face, `cross(n1 - n0, n2 - n0)`. It is not unit length.
    pub normals: Vec<[f64; 3]>,
}

/// An element search that the caller gives in place of the lookup of the mesh.
pub trait ElementSearch: std::fmt::Debug + Send + Sync {
    /// Find the element of a point in the local frame. `None`: the point is outside.
    ///
    /// A mesh method uses only the element. It computes the shape functions from the point.
    /// An element that is not in the mesh is the same as `None`.
    fn locate(&self, mesh: &TetraSupport, local: [f64; 3]) -> Option<Location>;
}

/// Quadrature points of the shared faces. The point `i` of face `k` has the index
/// `k * per_face + i`.
#[derive(Debug, Clone, PartialEq)]
pub struct FaceQuadrature {
    /// The number of points on each face.
    pub per_face: usize,
    /// The points in the local frame: 3 values for each point.
    pub points: Vec<f64>,
    /// The weight of each point.
    pub weights: Vec<f64>,
}

/// Data of the caller that a mesh method uses in place of the data of the mesh. A field that
/// is `None` keeps the data of the mesh.
#[derive(Debug, Clone, Default)]
pub struct MeshOverrides {
    /// The element search.
    pub search: Option<Arc<dyn ElementSearch>>,
    /// The shared faces.
    pub faces: Option<Faces>,
    /// The quadrature points of the faces in `faces`. It needs `faces`.
    pub quadrature: Option<FaceQuadrature>,
}

/// An oriented box. A local point `p` has box coordinates `q = axes * (p - origin)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Obb {
    /// The corner of the box with the lowest box coordinates.
    pub origin: [f64; 3],
    /// The 3 orthonormal axes, as rows.
    pub axes: [[f64; 3]; 3],
    /// The size of the box along each axis.
    pub extent: [f64; 3],
}

/// A tetrahedral mesh. It cannot change after construction.
#[derive(Debug, Clone)]
pub struct TetraSupport {
    order: Order,
    nodes: Vec<[f64; 3]>,
    elements: Vec<u32>,
    neighbours: Vec<u32>,
    faces: Faces,
    frame: Option<RigidTransform>,
    // Fields are private; the sibling files of the module can read them.
    inv: Vec<[f64; 9]>,
    lookup: lookup::Lookup,
    digest: u64,
}
