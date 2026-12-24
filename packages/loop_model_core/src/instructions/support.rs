//! The support of a build job.

use crate::error::ModelError;
use crate::fault::{FaultChain, Side};
use crate::mesh::search::Search;
use crate::model::build::{MeshJob, MeshWeights};
use crate::model::mesh_extra::{FaceQuadrature, MeshExtra, RecipeFaces};
use crate::recipe::BoundingBoxEntry;
use loop_common_core::error::CoreError;
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::mesh::{Order, TetraSupport};
use loop_common_core::transform::RigidTransform;
use std::sync::Arc;

/// The default of the setting `domain_buffer`: the support includes the model box grown by this
/// fraction of its largest side.
pub(crate) const DOMAIN_BUFFER: f64 = 0.3;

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

/// The error of a setting or a box that cannot make a grid.
fn invalid(constraint: &str, reason: &str) -> ModelError {
    ModelError::Core(CoreError::InvalidInput {
        constraint: constraint.into(),
        reason: reason.into(),
    })
}

/// The grid of a bounding box with its buffer, before the domain growth: the frame of the box,
/// the local origin, the cell counts and the steps.
type BaseGrid = (Option<RigidTransform>, [f64; 3], [f64; 3], [f64; 3]);

/// Return the rounding slack of the cell count. The default growth keeps the count of Python,
/// where 8000 cells in a cube become 21 on each side and not 20, because of a rounding error.
fn count_slack(domain_buffer: f64) -> f64 {
    if domain_buffer == DOMAIN_BUFFER {
        0.0
    } else {
        1e-9
    }
}

/// Return the grid of `buffer` and `nelements` with no domain growth.
///
/// The steps and their rounding are the steps of the Python support factory.
fn base_grid(
    bbox: &BoundingBoxEntry,
    buffer: f64,
    nelements: f64,
    slack: f64,
) -> Result<BaseGrid, ModelError> {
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
        let world = (side[k] / cube - slack).ceil();
        (world * local[k] / side[k] - 1e-9).ceil().max(1.0)
    });
    let step: [f64; 3] = std::array::from_fn(|k| local[k] / cells[k]);
    Ok((frame, low, cells, step))
}

/// Return the nodes of the model box grown by `domain_buffer`, on its `nsteps` grid, as the
/// Python `regular_grid`: the world points that a faulted feature must hold.
fn domain_points(bbox: &BoundingBoxEntry, domain_buffer: f64) -> Vec<[f64; 3]> {
    let (low, high) = grow(bbox.origin, bbox.maximum, domain_buffer);
    let axis = |k: usize, i: usize| {
        let n = bbox.nsteps[k].max(1) as usize;
        if n < 2 {
            low[k]
        } else {
            low[k] + (high[k] - low[k]) * i as f64 / (n - 1) as f64
        }
    };
    let [nx, ny, nz] = bbox.nsteps.map(|n| n.max(1) as usize);
    let mut points = Vec::with_capacity(nx * ny * nz);
    for i in 0..nx {
        for j in 0..ny {
            for l in 0..nz {
                points.push([axis(0, i), axis(1, j), axis(2, l)]);
            }
        }
    }
    points
}

/// Return the support grid of a bounding box, in the local frame of the box. `buffer` is a
/// fraction of the largest side. `nelements` is the target number of cells. `nsteps` of the
/// grid counts nodes.
///
/// The steps and their rounding are the steps of the Python support factory, then the
/// domain growth of the Python feature builder.
///
/// `domain_buffer` is the domain growth: the support holds the model box grown by this fraction
/// of its largest side.
///
/// `restore` is the chain and the chain indices of the faults of the feature.
/// With `restore`, the domain growth uses all the points of `domain_points`.
/// They are restored through the faults and made local, as in the Python
/// `check_interpolation_geometry`.
/// With `None`, the domain is the 8 corners of the grown box.
pub(crate) fn support_geometry(
    bbox: &BoundingBoxEntry,
    buffer: f64,
    nelements: f64,
    domain_buffer: f64,
    restore: Option<(&FaultChain, &[usize])>,
) -> Result<StructuredGrid3D, ModelError> {
    let base = base_grid(bbox, buffer, nelements, count_slack(domain_buffer))?;
    with_domain_growth(bbox, base, domain_buffer, restore)
}

/// Return the support grid of a fold frame or a folded feature, in the local frame of the box.
///
/// Python grows the box of a fold kind twice (factory, then interpolator factory). The base
/// grid is the model box grown by `b1` and then by the buffer `b2`. The domain growth uses the
/// original model box. `restore` is as in `support_geometry`. With `b1 = 0`, the result is the
/// result of `support_geometry` with the buffer `b2`.
pub(crate) fn fold_support_geometry(
    bbox: &BoundingBoxEntry,
    b1: f64,
    b2: f64,
    nelements: f64,
    domain_buffer: f64,
    restore: Option<(&FaultChain, &[usize])>,
) -> Result<StructuredGrid3D, ModelError> {
    let (origin, maximum) = grow(bbox.origin, bbox.maximum, b1);
    let grown = BoundingBoxEntry {
        origin,
        maximum,
        ..bbox.clone()
    };
    let base = base_grid(&grown, b2, nelements, count_slack(domain_buffer))?;
    with_domain_growth(bbox, base, domain_buffer, restore)
}

/// Return the support grid of a P2 fold job. Python makes no domain growth for a P2 mesh. The
/// grid is the base grid of `fold_support_geometry` and its nodes are its cells plus 1.
pub(crate) fn fold_p2_support_geometry(
    bbox: &BoundingBoxEntry,
    b1: f64,
    b2: f64,
    nelements: f64,
) -> Result<StructuredGrid3D, ModelError> {
    let (origin, maximum) = grow(bbox.origin, bbox.maximum, b1);
    let grown = BoundingBoxEntry {
        origin,
        maximum,
        ..bbox.clone()
    };
    let (_, low, cells, step) = base_grid(&grown, b2, nelements, 0.0)?;
    let nodes = cells.map(|c| c + 1.0);
    let total = nodes[0] * nodes[1] * nodes[2];
    if total.is_nan() || total > f64::from(u32::MAX) {
        return Err(ModelError::Core(CoreError::GridTooLarge {
            nodes: total as u64,
            max_nodes: u64::from(u32::MAX),
        }));
    }
    Ok(StructuredGrid3D::new(low, nodes.map(|n| n as usize), step))
}

/// Return the grid of a base grid with the domain growth of the model box `bbox`.
fn with_domain_growth(
    bbox: &BoundingBoxEntry,
    base: BaseGrid,
    domain_buffer: f64,
    restore: Option<(&FaultChain, &[usize])>,
) -> Result<StructuredGrid3D, ModelError> {
    let (domain_low, domain_high) = match restore {
        None => enclosure(
            grow(bbox.origin, bbox.maximum, domain_buffer),
            base.0.as_ref(),
        ),
        Some((chain, order)) => {
            let sides = vec![Side::Free; chain.faults.len()];
            let done = vec![false; chain.faults.len()];
            let points = domain_points(bbox, domain_buffer);
            let points = chain.restore_batch(order, &points, false, &sides, &done, 0);
            let mut lo = [f64::INFINITY; 3];
            let mut hi = [f64::NEG_INFINITY; 3];
            for p in points {
                let q = base.0.as_ref().map_or(p, |f| f.to_local(p));
                for k in 0..3 {
                    lo[k] = lo[k].min(q[k]);
                    hi[k] = hi[k].max(q[k]);
                }
            }
            (lo, hi)
        }
    };
    grid_holding(base, domain_low, domain_high)
}

/// Return the support grid of a feature with no domain growth: the base grid of the model
/// box grown by `buffer`. Python builds a domain fault this way (no `domain` build argument).
pub(crate) fn base_support_geometry(
    bbox: &BoundingBoxEntry,
    buffer: f64,
    nelements: f64,
) -> Result<StructuredGrid3D, ModelError> {
    let base = base_grid(bbox, buffer, nelements, 0.0)?;
    let (_, low, _, _) = base;
    grid_holding(base, low, low)
}

/// Return the grid of `base` grown to hold the local box `domain_low` to `domain_high`. The
/// step does not change.
fn grid_holding(
    base: BaseGrid,
    domain_low: [f64; 3],
    domain_high: [f64; 3],
) -> Result<StructuredGrid3D, ModelError> {
    let (_, low, cells, step) = base;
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

/// The settings of the support of a fault.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FaultSupportSettings {
    /// The `buffer` of the grid of the model.
    pub buffer: f64,
    /// The `nelements` of the grid of the model.
    pub nelements: f64,
    /// The `fault_buffer`: the fraction of the largest side added to the fault box.
    pub fault_buffer: f64,
    /// The `fault_bounding_box_buffer`: the fraction of the largest side of the model box
    /// that the fault box can not go out of.
    pub fault_bounding_box_buffer: f64,
    /// The `force_mesh_geometry` setting: use the model box for the fault box.
    pub force_mesh_geometry: bool,
}

/// Return the number of cells that cover `length` with `step`.
///
/// A count of 0 becomes 2. A negative count is an error.
fn cells_for_length(length: [f64; 3], step: [f64; 3]) -> Result<[f64; 3], ModelError> {
    let mut cells = [0.0; 3];
    for k in 0..3 {
        let count = (length[k] / step[k] - 1e-9).ceil();
        if count < 0.0 || count.is_nan() {
            return Err(invalid(
                "fault support",
                "the number of cells of the fault support must not be negative",
            ));
        }
        cells[k] = if count == 0.0 { 2.0 } else { count };
    }
    Ok(cells)
}

/// Return the support grid of a fault. The 3 coordinates of the fault use this grid.
///
/// `geometry_points` are the world points of the edges, the tips, the depth and all the data,
/// in this order. A set can be empty. The box is the box of these points, grown and cut to the
/// model box with `fault_bounding_box_buffer`. The steps are the steps of the Python fault
/// builder and of the Python grid.
///
/// `order` is the order of the mesh of the fault. `None` is the finite difference grid. The
/// Python mesh fault has these supports:
/// - `Some(Order::P1)`: the box of the finite difference fault. The target cell count is 5
///   times the cell count of the model grid.
/// - `Some(Order::P2)`: the model box with its buffer and the model grid cells. Python makes
///   no fault box for this method.
pub(crate) fn fault_support(
    bbox: &BoundingBoxEntry,
    frame: Option<&RigidTransform>,
    geometry_points: &[Vec<[f64; 3]>],
    opts: &FaultSupportSettings,
    order: Option<Order>,
) -> Result<StructuredGrid3D, ModelError> {
    let (_, g0_low, g0_cells, g0_step) = base_grid(bbox, opts.buffer, opts.nelements, 0.0)?;
    if order == Some(Order::P2) {
        let nodes = g0_cells.map(|c| c + 1.0);
        let total = nodes[0] * nodes[1] * nodes[2];
        if total.is_nan() || total > f64::from(u32::MAX) {
            return Err(ModelError::Core(CoreError::GridTooLarge {
                nodes: total as u64,
                max_nodes: u64::from(u32::MAX),
            }));
        }
        return Ok(StructuredGrid3D::new(
            g0_low,
            nodes.map(|n| n as usize),
            g0_step,
        ));
    }
    let n0: f64 = g0_cells.iter().product::<f64>() * if order.is_some() { 5.0 } else { 1.0 };
    let g0_high: [f64; 3] = std::array::from_fn(|k| g0_low[k] + g0_cells[k] * g0_step[k]);

    // The box of the points. A NaN is no value, as in `nanmin` and `nanmax`.
    let (limit_low, limit_high) = grow(bbox.origin, bbox.maximum, opts.fault_bounding_box_buffer);
    let mut low = [f64::NAN; 3];
    let mut high = [f64::NAN; 3];
    if !opts.force_mesh_geometry {
        for set in geometry_points.iter().filter(|set| !set.is_empty()) {
            for k in 0..3 {
                let (mut set_low, mut set_high) = (f64::INFINITY, f64::NEG_INFINITY);
                for p in set {
                    set_low = set_low.min(p[k]);
                    set_high = set_high.max(p[k]);
                }
                low[k] = if low[k].is_nan() {
                    set_low
                } else {
                    low[k].min(set_low)
                };
                high[k] = if high[k].is_nan() {
                    set_high
                } else {
                    high[k].max(set_high)
                };
            }
            for k in 0..3 {
                low[k] -= 0.1 * (high[k] - low[k]);
            }
            for k in 0..3 {
                high[k] += 0.1 * (high[k] - low[k]);
            }
            for k in 0..3 {
                low[k] = low[k].max(limit_low[k]);
                high[k] = high[k].min(limit_high[k]);
            }
        }
    }
    if low.iter().chain(&high).any(|v| v.is_nan()) {
        (low, high) = (bbox.origin, bbox.maximum);
    }

    // The fault buffer, then the local box of the 8 corners.
    let length = (0..3).fold(f64::NEG_INFINITY, |l, k| l.max(high[k] - low[k]));
    let (low, high) = enclosure(
        (
            low.map(|v| v - length * opts.fault_buffer),
            high.map(|v| v + length * opts.fault_buffer),
        ),
        frame,
    );

    // The origin, then the maximum, with the step of the model grid.
    let mut step = g0_step;
    let extent: [f64; 3] = std::array::from_fn(|k| g0_high[k] - low[k]);
    cells_for_length(extent, step)?;
    let extent: [f64; 3] = std::array::from_fn(|k| high[k] - low[k]);
    let mut cells = cells_for_length(extent, step)?;

    // At least 100 nodes. The extent does not change.
    while cells.iter().map(|c| c + 1.0).product::<f64>() < 100.0 {
        let extent: [f64; 3] = std::array::from_fn(|k| cells[k] * step[k]);
        step = step.map(|s| s * 0.9);
        cells = cells_for_length(extent, step)?;
    }

    // The target number of cells of the model grid.
    if cells.iter().product::<f64>() != n0 {
        let extent: [f64; 3] = std::array::from_fn(|k| cells[k] * step[k]);
        let volume: f64 = extent.iter().product();
        let size = (volume / n0).powf(1.0 / 3.0);
        for k in 0..3 {
            let nodes = (extent[k] / size).ceil().max(2.0);
            step[k] = extent[k] / (nodes - 1.0);
            cells[k] = nodes - 1.0;
        }
    }

    let nodes = cells.map(|c| c + 1.0);
    let total = nodes[0] * nodes[1] * nodes[2];
    if total.is_nan() || total > f64::from(u32::MAX) {
        return Err(ModelError::Core(CoreError::GridTooLarge {
            nodes: total as u64,
            max_nodes: u64::from(u32::MAX),
        }));
    }
    Ok(StructuredGrid3D::new(low, nodes.map(|n| n as usize), step))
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
    mesh_job_numbered(grid, order, frame, weights, false)
}

/// Return the mesh part of a fault job. A P2 fault mesh numbers its edge nodes by the sorted
/// node pair, as the Python fault support does. A P1 mesh is the same as `mesh_job`.
pub(crate) fn fault_mesh_job(
    grid: &StructuredGrid3D,
    order: Order,
    frame: Option<RigidTransform>,
    weights: MeshWeights,
) -> Result<MeshJob, ModelError> {
    mesh_job_numbered(grid, order, frame, weights, true)
}

/// Make a mesh job. `sorted` selects the sorted numbering of the P2 edge nodes.
fn mesh_job_numbered(
    grid: &StructuredGrid3D,
    order: Order,
    frame: Option<RigidTransform>,
    weights: MeshWeights,
    sorted: bool,
) -> Result<MeshJob, ModelError> {
    let mesh_error = |e: loop_common_core::mesh::MeshError| CoreError::InvalidInput {
        constraint: "mesh".into(),
        reason: e.to_string(),
    };
    let support = match order {
        Order::P2 if sorted => {
            let p1 = TetraSupport::from_grid(grid, Order::P1, frame).map_err(mesh_error)?;
            let elements: Vec<u32> = (0..p1.n_elements())
                .flat_map(|e| p1.element(e).to_vec())
                .collect();
            TetraSupport::new_p2_from_p1(
                p1.nodes().to_vec(),
                elements,
                None,
                loop_common_core::mesh::Orientation::Any,
                frame,
            )
            .map_err(mesh_error)?
        }
        _ => TetraSupport::from_grid(grid, order, frame).map_err(mesh_error)?,
    };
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
        let grid = support_geometry(&bbox, 0.2, 10_000.0, DOMAIN_BUFFER, None).expect("grid");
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
        let grid = support_geometry(&bbox, 0.3, 2000.0, DOMAIN_BUFFER, None).expect("grid");
        check(&grid, &expected);
    }

    #[test]
    fn a_domain_buffer_of_0_adds_no_nodes() {
        let bbox = BoundingBoxEntry {
            maximum: [1000.0; 3],
            ..cube()
        };
        let nodes = |domain| {
            let grid = support_geometry(&bbox, 0.0, 8000.0, domain, None).expect("grid");
            grid.n_nodes()
        };
        assert_eq!(nodes(0.0), 9_261);
        assert_eq!(nodes(DOMAIN_BUFFER), 42_875);
    }

    /// The box 0 to 10 on each axis, with no local frame.
    fn cube() -> BoundingBoxEntry {
        BoundingBoxEntry {
            local_origin: None,
            local_rotation: None,
            maximum: [10.0; 3],
            nsteps: [5; 3],
            origin: [0.0; 3],
        }
    }

    #[test]
    fn fold_support_grows_the_box_two_times() {
        // The box grown by 0.1 is -1 to 11 (side 12). Then 0.2 of 12 gives -3.4 to 13.4. The
        // domain growth of the original box (-3 to 13) is inside this box.
        let grid =
            fold_support_geometry(&cube(), 0.1, 0.2, 1000.0, DOMAIN_BUFFER, None).expect("grid");
        for k in 0..3 {
            assert!((grid.origin[k] + 3.4).abs() < 1e-12, "{:?}", grid.origin);
            let last = grid.origin[k] + (grid.nsteps[k] - 1) as f64 * grid.step_vector[k];
            assert!(last >= 13.4 - 1e-9 && last < 13.4 + grid.step_vector[k]);
        }
    }

    #[test]
    fn fold_support_with_no_first_buffer_is_the_support_geometry() {
        let bbox = cube();
        let fold =
            fold_support_geometry(&bbox, 0.0, 0.2, 1000.0, DOMAIN_BUFFER, None).expect("grid");
        let plain = support_geometry(&bbox, 0.2, 1000.0, DOMAIN_BUFFER, None).expect("grid");
        assert_eq!(fold.origin, plain.origin);
        assert_eq!(fold.nsteps, plain.nsteps);
        assert_eq!(fold.step_vector, plain.step_vector);
    }

    /// Return the 4 point sets of a fault fixture and its settings: the edges, the tips, the
    /// depth and all the data, as the Python fault builder gives them.
    fn fault_inputs(
        fixture: &Value,
        recipe: &str,
        fault: &str,
    ) -> (BoundingBoxEntry, Vec<Vec<[f64; 3]>>, FaultSupportSettings) {
        let recipe = crate::test_v3::fault_source(recipe);
        let settings = recipe
            .model
            .features
            .iter()
            .flatten()
            .find_map(|feature| match feature {
                crate::recipe::Feature::Fault(entry) if entry.name == fault => {
                    Some(entry.settings.clone())
                }
                _ => None,
            })
            .expect("fault");
        let vector = |name: &str| -> [f64; 3] {
            std::array::from_fn(|k| fixture["geometry"][name][k].as_f64().expect("number"))
        };
        let (center, normal, slip, strike) = (
            vector("center"),
            vector("normal"),
            vector("slip"),
            vector("strike"),
        );
        let axis = |name: &str| fixture["geometry"][name].as_f64().expect("number");
        let pair = |direction: [f64; 3], length: f64| {
            vec![
                std::array::from_fn(|k| center[k] + direction[k] * length),
                std::array::from_fn(|k| center[k] - direction[k] * length),
            ]
        };
        let mut data = Vec::new();
        for job in fixture["jobs"].as_array().expect("jobs") {
            for table in job["data"].as_object().expect("data").values() {
                let cols = table["cols"].as_u64().expect("cols") as usize;
                let values: Vec<f64> = table["values"]
                    .as_array()
                    .expect("values")
                    .iter()
                    .map(|v| v.as_f64().expect("number"))
                    .collect();
                data.extend(values.chunks(cols).map(|row| [row[0], row[1], row[2]]));
            }
        }
        let sets = vec![
            pair(normal, axis("minor_axis")),
            pair(strike, 0.5 * axis("major_axis")),
            pair(slip, axis("intermediate_axis")),
            data,
        ];
        let opts = FaultSupportSettings {
            buffer: settings.as_ref().and_then(|s| s.buffer).unwrap_or(0.2),
            nelements: settings
                .as_ref()
                .and_then(|s| s.nelements)
                .unwrap_or(10_000.0),
            fault_buffer: settings
                .as_ref()
                .and_then(|s| s.fault_buffer)
                .unwrap_or(0.2),
            fault_bounding_box_buffer: settings
                .as_ref()
                .and_then(|s| s.fault_bounding_box_buffer)
                .unwrap_or(0.2),
            force_mesh_geometry: settings
                .as_ref()
                .and_then(|s| s.force_mesh_geometry)
                .unwrap_or(false),
        };
        (recipe.model.bounding_box, sets, opts)
    }

    /// Compare `fault_support` with the support of the first job of a fault fixture.
    fn check_fault(fixture: &str, recipe: &str, fault: &str) {
        let fixture = reference(fixture);
        let (bbox, sets, opts) = fault_inputs(&fixture, recipe, fault);
        let frame =
            RigidTransform::from_optional(bbox.local_origin, bbox.local_rotation).expect("frame");
        let grid = fault_support(&bbox, frame.as_ref(), &sets, &opts, None).expect("grid");
        check(&grid, &fixture["jobs"][0]);
    }

    #[test]
    fn fault_support_of_a_fault_with_a_tip() {
        check_fault(
            include_str!("../../tests/data/instructions/an_fault_tip__fault.json"),
            include_str!("../../../../tests/model_golden/cases/an_fault_tip/recipe.yaml"),
            "fault",
        );
    }

    #[test]
    fn fault_support_of_a_fault_with_a_drag_displacement() {
        check_fault(
            include_str!("../../tests/data/instructions/ex_fault_3_drag_displacement__fault.json"),
            include_str!(
                "../../../../tests/model_golden/cases/ex_fault_3_drag_displacement/recipe.yaml"
            ),
            "fault",
        );
    }

    #[test]
    fn fault_support_of_a_fault_with_a_minor_axis() {
        check_fault(
            include_str!("../../tests/data/instructions/ex_fault_4_minor_axis_3__fault.json"),
            include_str!(
                "../../../../tests/model_golden/cases/ex_fault_4_minor_axis_3/recipe.yaml"
            ),
            "fault",
        );
    }

    #[test]
    fn fault_support_of_a_fault_with_parameters() {
        check_fault(
            include_str!("../../tests/data/instructions/ex_basic_7_fault_parameters_a__fault.json"),
            include_str!(
                "../../../../tests/model_golden/cases/ex_basic_7_fault_parameters_a/recipe.yaml"
            ),
            "fault",
        );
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
        assert!(support_geometry(&unit, 0.2, 0.0, DOMAIN_BUFFER, None).is_err());
        assert!(support_geometry(&unit, 0.2, f64::NAN, DOMAIN_BUFFER, None).is_err());
        assert!(support_geometry(&unit, 0.2, 1e30, DOMAIN_BUFFER, None).is_err());
        assert!(support_geometry(&bbox([1.0, 1.0, 0.0]), 0.0, 10.0, DOMAIN_BUFFER, None).is_err());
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
