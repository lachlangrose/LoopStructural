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

const ZERO: ElementQuality = ElementQuality {
    min_dihedral_deg: 0.0,
    radius_ratio: 0.0,
};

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

/// Return the quality of one tetrahedron with the given 4 corners.
///
/// A degenerate or non-finite element gives 0.0 for both numbers.
pub fn element_quality(corners: [[f64; 3]; 4]) -> ElementQuality {
    let e1 = sub(corners[1], corners[0]);
    let e2 = sub(corners[2], corners[0]);
    let e3 = sub(corners[3], corners[0]);
    let det = dot(e1, cross(e2, e3));
    let scale = e1
        .iter()
        .chain(&e2)
        .chain(&e3)
        .fold(0.0f64, |m, v| m.max(v.abs()));
    if !det.is_finite() || !scale.is_finite() || det.abs() <= 1e-14 * scale * scale * scale {
        return ZERO;
    }

    // Outward unit normals and areas of the faces opposite each corner.
    let mut normals = [[0.0; 3]; 4];
    let mut area_sum = 0.0;
    for i in 0..4 {
        let f: Vec<usize> = (0..4).filter(|&k| k != i).collect();
        let a = corners[f[0]];
        let n = cross(sub(corners[f[1]], a), sub(corners[f[2]], a));
        let len = dot(n, n).sqrt();
        if len == 0.0 {
            return ZERO;
        }
        area_sum += 0.5 * len;
        let mut u = [n[0] / len, n[1] / len, n[2] / len];
        if dot(u, sub(corners[i], a)) > 0.0 {
            u = [-u[0], -u[1], -u[2]];
        }
        normals[i] = u;
    }

    let mut min_dihedral = f64::INFINITY;
    for i in 0..4 {
        for j in (i + 1)..4 {
            let c = (-dot(normals[i], normals[j])).clamp(-1.0, 1.0);
            min_dihedral = min_dihedral.min(c.acos().to_degrees());
        }
    }

    // Circumsphere centre c - v0 = x with 2 e_i . x = |e_i|^2 (Cramer's rule).
    let rhs = [dot(e1, e1), dot(e2, e2), dot(e3, e3)];
    let det2 = 2.0 * det;
    let x = [
        dot(rhs, [cross(e2, e3)[0], cross(e3, e1)[0], cross(e1, e2)[0]]) / det2,
        dot(rhs, [cross(e2, e3)[1], cross(e3, e1)[1], cross(e1, e2)[1]]) / det2,
        dot(rhs, [cross(e2, e3)[2], cross(e3, e1)[2], cross(e1, e2)[2]]) / det2,
    ];
    let r_circ = dot(x, x).sqrt();
    let r_in = det.abs() / 2.0 / area_sum;
    let radius_ratio = 3.0 * r_in / r_circ;
    if !radius_ratio.is_finite() || !min_dihedral.is_finite() {
        return ZERO;
    }
    ElementQuality {
        min_dihedral_deg: min_dihedral,
        radius_ratio,
    }
}

impl TetraSupport {
    /// Return the quality of all elements. P2 elements use their 4 corners.
    pub fn quality(&self) -> QualityReport {
        let nodes = self.nodes();
        let elements: Vec<ElementQuality> = (0..self.n_elements())
            .map(|e| {
                let el = self.element(e);
                element_quality([
                    nodes[el[0] as usize],
                    nodes[el[1] as usize],
                    nodes[el[2] as usize],
                    nodes[el[3] as usize],
                ])
            })
            .collect();
        if elements.is_empty() {
            return QualityReport {
                elements,
                min_dihedral_deg: 0.0,
                mean_min_dihedral_deg: 0.0,
                min_radius_ratio: 0.0,
                mean_radius_ratio: 0.0,
            };
        }
        let n = elements.len() as f64;
        QualityReport {
            min_dihedral_deg: elements
                .iter()
                .fold(f64::INFINITY, |m, q| m.min(q.min_dihedral_deg)),
            mean_min_dihedral_deg: elements.iter().map(|q| q.min_dihedral_deg).sum::<f64>() / n,
            min_radius_ratio: elements
                .iter()
                .fold(f64::INFINITY, |m, q| m.min(q.radius_ratio)),
            mean_radius_ratio: elements.iter().map(|q| q.radius_ratio).sum::<f64>() / n,
            elements,
        }
    }
}
