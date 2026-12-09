//! The support of a build job.

use crate::error::ModelError;
use crate::mesh::search::Search;
use crate::model::build::{MeshJob, MeshWeights};
use crate::model::mesh_extra::{FaceQuadrature, MeshExtra, RecipeFaces};
use crate::recipe::BoundingBoxEntry;
use loop_common_core::error::CoreError;
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::mesh::{Order, TetraSupport};
use loop_common_core::transform::RigidTransform;
use std::sync::Arc;

/// The support always includes the model box grown by this fraction of its largest side.
const DOMAIN_BUFFER: f64 = 0.3;

/// Return the world box grown on each side by `buffer` times its largest side.
fn grow(origin: [f64; 3], maximum: [f64; 3], buffer: f64) -> ([f64; 3], [f64; 3]) {
    let side = (0..3).fold(0.0, |s: f64, k| s.max(maximum[k] - origin[k]));
    (
        origin.map(|v| v - buffer * side),
        maximum.map(|v| v + buffer * side),
    )
}

/// Return the box in the local frame that holds the 8 corners of a world box.
fn enclosure(
    (origin, maximum): ([f64; 3], [f64; 3]),
    frame: Option<&RigidTransform>,
) -> ([f64; 3], [f64; 3]) {
    let Some(frame) = frame else {
        return (origin, maximum);
    };
    let mut low = [f64::INFINITY; 3];
    let mut high = [f64::NEG_INFINITY; 3];
    for corner in 0..8 {
        let p = frame.to_local(std::array::from_fn(|k| {
            if corner & (1 << k) == 0 {
                origin[k]
            } else {
                maximum[k]
            }
        }));
        for k in 0..3 {
            low[k] = low[k].min(p[k]);
            high[k] = high[k].max(p[k]);
        }
    }
    (low, high)
}

/// Return the support grid of a bounding box, in the local frame of the box. `buffer` is a
/// fraction of the largest side. `nelements` is the target number of cells. `nsteps` of the
/// grid counts nodes.
///
/// The steps and their rounding are the steps of the Python support factory, then the
/// domain growth of the Python feature builder.
pub(crate) fn support_geometry(
    bbox: &BoundingBoxEntry,
    buffer: f64,
    nelements: f64,
) -> Result<StructuredGrid3D, ModelError> {
    let invalid = |constraint: &str, reason: &str| {
        ModelError::Core(CoreError::InvalidInput {
            constraint: constraint.into(),
            reason: reason.into(),
        })
    };
    let frame = RigidTransform::from_optional(bbox.local_origin, bbox.local_rotation)?;
    let (origin, maximum) = grow(bbox.origin, bbox.maximum, buffer);
    let side: [f64; 3] = std::array::from_fn(|k| maximum[k] - origin[k]);
    if !side.iter().all(|&s| s.is_finite() && s > 0.0) {
        return Err(invalid(
            "bounding_box",
            "each side of the box with its buffer must be more than 0",
        ));
    }
    if !(nelements.is_finite() && nelements > 0.0) {
        return Err(invalid("nelements", "it must be more than 0"));
    }

    // Cubic cells in the world box, then the same cell size in the local box.
    // `powf` and not `cbrt`: Python uses a power, and `ceil` shows a difference of 1 bit.
    let cube = (side[0] * side[1] * side[2] / nelements).powf(1.0 / 3.0);
    let (low, high) = enclosure((origin, maximum), frame.as_ref());
    let local: [f64; 3] = std::array::from_fn(|k| high[k] - low[k]);
    let cells: [f64; 3] = std::array::from_fn(|k| {
        let world = (side[k] / cube).ceil();
        (world * local[k] / side[k] - 1e-9).ceil().max(1.0)
    });
    let step: [f64; 3] = std::array::from_fn(|k| local[k] / cells[k]);

    // Domain growth. The step does not change.
    let domain = grow(bbox.origin, bbox.maximum, DOMAIN_BUFFER);
    let (domain_low, domain_high) = enclosure(domain, frame.as_ref());
    let grown_low: [f64; 3] = std::array::from_fn(|k| low[k].min(domain_low[k]));
    let nodes: [f64; 3] = std::array::from_fn(|k| {
        let end = (low[k] + cells[k] * step[k]).max(domain_high[k]);
        ((end - grown_low[k]) / step[k] - 1e-9).ceil() + 1.0
    });

    // A larger count does not fit in the node indices. NaN comes from a cell size of 0.
    let total = nodes[0] * nodes[1] * nodes[2];
    if total.is_nan() || total > f64::from(u32::MAX) {
        return Err(ModelError::Core(CoreError::GridTooLarge {
            nodes: total as u64,
            max_nodes: u64::from(u32::MAX),
        }));
    }
    Ok(StructuredGrid3D::new(
        grown_low,
        nodes.map(|n| n as usize),
        step,
    ))
}

/// Return the 3 quadrature points of each shared face of a P2 mesh.
fn face_quadrature(support: &TetraSupport) -> FaceQuadrature {
    // The barycentric coordinates of the second and the third node of the face.
    const POINTS: [(f64, f64); 3] = [
        (1.0 / 6.0, 1.0 / 6.0),
        (2.0 / 3.0, 1.0 / 6.0),
        (1.0 / 6.0, 2.0 / 3.0),
    ];
    let faces = &support.faces().nodes;
    let mut points = Vec::with_capacity(9 * faces.len());
    for face in faces {
        let v = face.map(|n| support.nodes()[n as usize]);
        for (s, t) in POINTS {
            points.extend((0..3).map(|k| (1.0 - s - t) * v[0][k] + s * v[1][k] + t * v[2][k]));
        }
    }
    FaceQuadrature {
        per_face: POINTS.len(),
        points,
        weights: vec![1.0 / 6.0; POINTS.len() * faces.len()],
    }
}

/// Return the mesh part of a PLI or P2 job, with no fold. `grid` is the support from
/// `support_geometry` and `frame` is the local frame of the job.
pub(crate) fn mesh_job(
    grid: &StructuredGrid3D,
    order: Order,
    frame: Option<RigidTransform>,
    weights: MeshWeights,
) -> Result<MeshJob, ModelError> {
    let support =
        TetraSupport::from_grid(grid, order, frame).map_err(|e| CoreError::InvalidInput {
            constraint: "mesh".into(),
            reason: e.to_string(),
        })?;
    let faces = support.faces();
    let faces = RecipeFaces {
        pairs: faces.pairs.clone(),
        nodes: faces.nodes.clone(),
        normals: faces.normals.clone(),
        quadrature: (order == Order::P2).then(|| face_quadrature(&support)),
    };
    // A P2 mesh has the corner elements of the P1 mesh, so the cell search is also correct.
    let search = Search::Cells {
        origin: grid.origin,
        nsteps_cells: grid.nsteps.map(|n| n - 1),
        step_vector: grid.step_vector,
    };
    Ok(MeshJob {
        support: Arc::new(support),
        extra: MeshExtra {
            search: Arc::new(search),
            faces: Some(faces),
        },
        weights,
        fold: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    /// Read a reference file of the Python jobs.
    fn reference(text: &str) -> Value {
        serde_json::from_str(text).expect("reference JSON")
    }

    /// Compare a grid with the support of a reference file.
    fn check(grid: &StructuredGrid3D, expected: &Value) {
        for k in 0..3 {
            for (name, actual) in [
                ("origin", grid.origin[k]),
                ("step", grid.step_vector[k]),
                ("cells", (grid.nsteps[k] - 1) as f64),
            ] {
                let e = expected[name][k].as_f64().expect("number");
                assert!(
                    (actual - e).abs() <= 1e-12 * e.abs().max(1.0),
                    "{name}[{k}]: {actual} is not {e}"
                );
            }
        }
    }

    #[test]
    fn support_geometry_of_flat_layers() {
        let expected = reference(include_str!(
            "../../tests/data/instructions/an_flat_layers.json"
        ));
        // The box of `tests/model_golden/cases/an_flat_layers/recipe.yaml`.
        let bbox = BoundingBoxEntry {
            local_origin: Some([0.0; 3]),
            local_rotation: Some([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]),
            maximum: [1000.0, 1000.0, 500.0],
            nsteps: [28, 28, 14],
            origin: [0.0; 3],
        };
        let grid = support_geometry(&bbox, 0.2, 10_000.0).expect("grid");
        check(&grid, &expected);
    }

    #[test]
    fn support_geometry_of_a_rotated_box() {
        let expected = reference(include_str!(
            "../../tests/data/instructions/rotated_box.json"
        ));
        let bbox: BoundingBoxEntry =
            serde_json::from_value(expected["recipe"]["model"]["bounding_box"].clone())
                .expect("box");
        let grid = support_geometry(&bbox, 0.3, 2000.0).expect("grid");
        check(&grid, &expected);
    }

    #[test]
    fn support_geometry_rejects_bad_input() {
        let bbox = |maximum| BoundingBoxEntry {
            local_origin: None,
            local_rotation: None,
            maximum,
            nsteps: [2; 3],
            origin: [0.0; 3],
        };
        let unit = bbox([1.0; 3]);
        assert!(support_geometry(&unit, 0.2, 0.0).is_err());
        assert!(support_geometry(&unit, 0.2, f64::NAN).is_err());
        assert!(support_geometry(&unit, 0.2, 1e30).is_err());
        assert!(support_geometry(&bbox([1.0, 1.0, 0.0]), 0.0, 10.0).is_err());
    }

    #[test]
    fn mesh_job_has_the_quadrature_only_for_p2() {
        let grid = StructuredGrid3D::new([0.0; 3], [3; 3], [1.0; 3]);
        for (order, per_face) in [(Order::P1, None), (Order::P2, Some(3))] {
            let weights = MeshWeights {
                cgw: 1.0,
                cpw: 1.0,
                npw: 1.0,
                gpw: 1.0,
                tpw: 1.0,
                steepness: 0.01,
                quadrature_points: None,
            };
            let mesh = mesh_job(&grid, order, None, weights).expect("mesh");
            assert_eq!(mesh.check(), Ok(()));
            let faces = mesh.extra.faces.expect("faces");
            assert_eq!(faces.quadrature.map(|q| q.per_face), per_face);
        }
    }
}
