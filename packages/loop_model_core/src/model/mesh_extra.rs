//! Recipe data of a mesh that the common mesh does not hold: the element search and the
//! shared faces. The mesh methods use them in place of the data of the mesh.

use crate::mesh::search::Search;
pub use loop_common_core::mesh::FaceQuadrature;
use loop_common_core::mesh::{Faces, MeshOverrides};
use std::sync::Arc;

/// The shared faces of neighbour elements in the recipe (edge-jump rows), in the recipe order.
#[derive(Debug, Clone, PartialEq)]
pub struct RecipeFaces {
    /// The two elements of each face (`shared_element_relationships`).
    pub pairs: Vec<[u32; 2]>,
    /// The three nodes of each face (`shared_elements`).
    pub nodes: Vec<[u32; 3]>,
    /// The normal of each face (`shared_element_norm`).
    pub normals: Vec<[f64; 3]>,
    /// The face quadrature of the recipe (P2), if any.
    pub quadrature: Option<FaceQuadrature>,
}

/// The parts of a mesh recipe that `TetraSupport` does not hold.
#[derive(Debug, Clone, PartialEq)]
pub struct MeshExtra {
    /// The Python element search of the recipe key `search`.
    pub search: Arc<Search>,
    /// The faces of the recipe key `faces`. None for a field that is only evaluated.
    pub faces: Option<RecipeFaces>,
}

impl MeshExtra {
    /// Return the data that a mesh method uses in place of the data of the mesh.
    ///
    /// Without recipe faces, the method keeps the faces of the mesh. `MeshJob::check` makes
    /// sure that such a job asks for no row on the faces.
    pub(crate) fn overrides(&self) -> MeshOverrides {
        MeshOverrides {
            search: Some(self.search.clone()),
            faces: self.faces.as_ref().map(|f| Faces {
                pairs: f.pairs.clone(),
                nodes: f.nodes.clone(),
                normals: f.normals.clone(),
            }),
            quadrature: self.faces.as_ref().and_then(|f| f.quadrature.clone()),
        }
    }
}
