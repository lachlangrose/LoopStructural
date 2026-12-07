//! Element quality measures.

use super::TetraSupport;

/// The quality of one element.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElementQuality {
    /// The smallest dihedral angle, in degrees.
    pub min_dihedral_deg: f64,
    /// The radius ratio `3 * r_in / R_circ`. It is 1 for a regular tetrahedron.
    pub radius_ratio: f64,
}

/// The quality of a whole mesh.
#[derive(Debug, Clone, PartialEq)]
pub struct QualityReport {
    /// The quality of each element.
    pub elements: Vec<ElementQuality>,
    /// The smallest dihedral angle of the mesh, in degrees.
    pub min_dihedral_deg: f64,
    /// The mean over the elements of the smallest dihedral angle, in degrees.
    pub mean_min_dihedral_deg: f64,
    /// The smallest radius ratio of the mesh.
    pub min_radius_ratio: f64,
    /// The mean radius ratio.
    pub mean_radius_ratio: f64,
}

/// Return the quality of one tetrahedron with the given 4 corners.
pub fn element_quality(_corners: [[f64; 3]; 4]) -> ElementQuality {
    todo!()
}

impl TetraSupport {
    /// Return the quality of all elements. P2 elements use their 4 corners.
    pub fn quality(&self) -> QualityReport {
        todo!()
    }
}
