//! The geometry, the data rows and the jobs of a fault.

use super::fold::fdi_orthogonal;
use super::frame::{
    FrameOrthogonality, MeshFrame, cell_centres, coordinate_rows, element_samples, mesh_frame,
};
use super::profile::profile_of;
use super::rows::{DataWeights, data_tables_with, grid_inputs, mesh_inputs};
use super::settings::{SharedSettings, check_shared, mesh_order, solve_settings};
use super::support::{FaultSupportSettings, fault_mesh_job, fault_support};
use crate::data::PreparedData;
use crate::definition::Definition;
use crate::error::ModelError;
use crate::fault::FaultChain;
use crate::fold_fit::pairwise_sum;
use crate::frame_direction::{Distance, FrameHeading};
use crate::model::build::{
    Data, Equality, FaultShell, Job, MeshJob, MeshWeights, Orthogonal, Reference, Table, Target,
};
use crate::recipe::{
    FaultEntry, FaultSettings, Feature, FrameModel, InterpolatorType, ModelSection, ScalarOrVec3,
};
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::mesh::{Order, TetraSupport};
use loop_common_core::transform::RigidTransform;
use std::collections::HashMap;

/// The geometry of a fault: the center, the directions and the axis lengths.
#[derive(Debug, Clone, PartialEq)]
pub struct FaultGeometry {
    /// The center of the fault.
    pub center: [f64; 3],
    /// The unit normal of the fault surface.
    pub normal: [f64; 3],
    /// The unit slip direction.
    pub slip: [f64; 3],
    /// The unit strike direction.
    pub strike: [f64; 3],
    /// The major axis length. `None` only for the raw data fallback.
    pub major_axis: Option<f64>,
    /// The minor axis length.
    pub minor_axis: Option<f64>,
    /// The intermediate axis length.
    pub intermediate_axis: Option<f64>,
}

/// The instructions of a fault. They solve nothing.
#[derive(Debug, Clone)]
pub struct FaultInstructions {
    /// The geometry that the engine uses.
    pub geometry: FaultGeometry,
    /// The index, the cutters and the empty regions, the profile, the displacement and the steps.
    pub shell: FaultShell,
    /// The jobs of the coordinates 0, 1 and 2.
    pub jobs: [Job; 3],
    /// The messages about settings that have no effect.
    pub warnings: Vec<String>,
}

/// The settings of a fault that has no `settings` key.
const NO_FAULT_SETTINGS: FaultSettings = FaultSettings {
    buffer: None,
    cpw: None,
    fault_bounding_box_buffer: None,
    fault_buffer: None,
    fault_center: None,
    fault_dip: None,
    fault_dip_anisotropy: None,
    fault_normal_vector: None,
    fault_pitch: None,
    fault_slip_vector: None,
    fault_trace_anisotropy: None,
    force_mesh_geometry: None,
    gpw: None,
    intermediate_axis: None,
    interpolatortype: None,
    ipw: None,
    major_axis: None,
    minor_axis: None,
    nelements: None,
    npw: None,
    orthogonal_sample_rule: None,
    points: None,
    position_tolerance: None,
    regularisation: None,
    solver: None,
    solver_kwargs: None,
    step: None,
    tol: None,
    tpw: None,
    w1: None,
    w2: None,
    w3: None,
};

/// A vector of 3 numbers.
type Vec3 = [f64; 3];

/// Return the error of a fault geometry.
fn geometry_error(fault: &str, reason: impl Into<String>) -> ModelError {
    ModelError::Instructions {
        feature: fault.to_string(),
        reason: reason.into(),
    }
}

/// Return the cross product of 2 vectors.
fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Return the dot product of 2 vectors.
fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Return the length of a vector.
fn length(a: Vec3) -> f64 {
    dot(a, a).sqrt()
}

/// Return the vector divided by its length.
fn unit(a: Vec3) -> Vec3 {
    let n = length(a);
    a.map(|c| c / n)
}

/// Return the vector `v` turned about the unit vector `axis` by `degrees` (Rodrigues).
fn rotate(axis: Vec3, degrees: f64, v: Vec3) -> Vec3 {
    let (s, c) = degrees.to_radians().sin_cos();
    let k = cross(axis, v);
    let d = dot(axis, v) * (1.0 - c);
    std::array::from_fn(|i| v[i] * c + k[i] * s + axis[i] * d)
}

/// Turn the sign of an eigenvector so that its component with the largest size is positive.
fn orient(v: Vec3) -> Vec3 {
    let mut largest = 0;
    for i in 1..3 {
        if v[i].abs() > v[largest].abs() {
            largest = i;
        }
    }
    if v[largest] < 0.0 { v.map(|c| -c) } else { v }
}

/// Return the eigenvalues (ascending) and the unit eigenvectors of a symmetric 3 x 3 matrix.
///
/// The method is the cyclic Jacobi method.
fn eigh3(matrix: [[f64; 3]; 3]) -> ([f64; 3], [Vec3; 3]) {
    let mut a = matrix;
    let mut v = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for _ in 0..64 {
        let off = a[0][1].abs() + a[0][2].abs() + a[1][2].abs();
        if off == 0.0 {
            break;
        }
        for (p, q) in [(0, 1), (0, 2), (1, 2)] {
            if a[p][q] == 0.0 {
                continue;
            }
            let theta = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
            let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
            let t = if theta == 0.0 { 1.0 } else { t };
            let c = 1.0 / (t * t + 1.0).sqrt();
            let s = t * c;
            for row in &mut a {
                let (akp, akq) = (row[p], row[q]);
                row[p] = c * akp - s * akq;
                row[q] = s * akp + c * akq;
            }
            let (row_p, row_q) = (a[p], a[q]);
            for k in 0..3 {
                a[p][k] = c * row_p[k] - s * row_q[k];
                a[q][k] = s * row_p[k] + c * row_q[k];
            }
            for row in &mut v {
                let (vp, vq) = (row[p], row[q]);
                row[p] = c * vp - s * vq;
                row[q] = s * vp + c * vq;
            }
        }
    }
    let mut order = [0, 1, 2];
    order.sort_by(|&i, &j| a[i][i].total_cmp(&a[j][j]));
    (
        order.map(|i| a[i][i]),
        order.map(|i| [v[0][i], v[1][i], v[2][i]]),
    )
}

/// Return the values of a column of the prepared data. A missing column has no values.
pub(crate) fn column<'a>(data: &'a PreparedData, name: &str) -> &'a [f64] {
    data.columns
        .iter()
        .find(|(n, _)| *n == name)
        .map_or(&[][..], |(_, v)| v.as_slice())
}

/// Return the mean of the 3 columns over the rows. NaN values give a NaN mean.
fn mean_rows(data: &PreparedData, names: [&str; 3], rows: &[usize]) -> Vec3 {
    let columns = names.map(|n| column(data, n));
    columns.map(|c| rows.iter().map(|&r| c[r]).sum::<f64>() / rows.len() as f64)
}

/// Return the unit normal of a fault from its trace on the map.
///
/// The strike is the main direction of the trace. The dip turns the normal about the strike.
fn normal_from_trace(trace: &[[f64; 2]], dip: f64) -> Vec3 {
    let n = trace.len() as f64;
    let mean = [
        trace.iter().map(|p| p[0]).sum::<f64>() / n,
        trace.iter().map(|p| p[1]).sum::<f64>() / n,
    ];
    let (mut a, mut b, mut c) = (0.0, 0.0, 0.0);
    for p in trace {
        let (x, y) = (p[0] - mean[0], p[1] - mean[1]);
        a += x * x;
        b += x * y;
        c += y * y;
    }
    // The vector of the largest eigenvalue of [[a, b], [b, c]].
    let angle = 0.5 * (2.0 * b).atan2(a - c);
    let strike = orient([angle.cos(), angle.sin(), 0.0]);
    rotate(strike, 90.0 - dip, cross(strike, [0.0, 0.0, 1.0]))
}

/// Return the normal of a fault from its data (step 1 of the geometry).
fn infer_normal(
    data: &PreparedData,
    fault: &str,
    dip: f64,
    trace: &[[f64; 2]],
    zero_rows: &[usize],
) -> Result<Vec3, ModelError> {
    let coord = column(data, "coord");
    let rows_with = |name: &str| -> Vec<usize> {
        let c = column(data, name);
        (0..data.rows)
            .filter(|&r| coord[r] == 0.0 && !c[r].is_nan())
            .collect()
    };
    let gradient = rows_with("gx");
    if !gradient.is_empty() {
        return Ok(mean_rows(data, ["gx", "gy", "gz"], &gradient));
    }
    let normal = rows_with("nx");
    if !normal.is_empty() {
        return Ok(mean_rows(data, ["nx", "ny", "nz"], &normal));
    }
    let points: Vec<Vec3> = zero_rows
        .iter()
        .map(|&r| ["X", "Y", "Z"].map(|n| column(data, n)[r]))
        .filter(|p| p.iter().all(|c| c.is_finite()))
        .collect();
    if points.len() >= 3 {
        let n = points.len() as f64;
        let mean: Vec3 = std::array::from_fn(|k| points.iter().map(|p| p[k]).sum::<f64>() / n);
        let mut cov = [[0.0; 3]; 3];
        for p in &points {
            for (i, row) in cov.iter_mut().enumerate() {
                for (j, cell) in row.iter_mut().enumerate() {
                    *cell += (p[i] - mean[i]) * (p[j] - mean[j]);
                }
            }
        }
        let (values, vectors) = eigh3(cov);
        if values[2] > 0.0 && values[1] / values[2] > 0.05 {
            return Ok(orient(vectors[0]));
        }
    }
    if trace.is_empty() {
        return Err(geometry_error(
            fault,
            "the fault has no data to find its normal",
        ));
    }
    Ok(normal_from_trace(trace, dip))
}

/// Return the slip that a pitch gives, in degrees from the strike in the fault plane.
fn slip_from_pitch(fault: &str, normal: Vec3, pitch: f64) -> Result<Vec3, ModelError> {
    let n = unit(normal);
    let down = [n[0] * n[2], n[1] * n[2], -1.0 + n[2] * n[2]];
    if length(down) < 1e-12 {
        return Err(geometry_error(
            fault,
            "fault_pitch needs a fault plane that is not horizontal",
        ));
    }
    Ok(rotate(n, pitch, cross(unit(down), n)))
}

/// Return the normal, the projected slip and the strike of a fault, all of unit length.
fn finish_directions(
    fault: &str,
    normal: Vec3,
    slip: Vec3,
) -> Result<(Vec3, Vec3, Vec3), ModelError> {
    if length(normal).is_nan() || length(normal) < 1e-12 {
        return Err(geometry_error(
            fault,
            "the fault normal vector has no length",
        ));
    }
    let normal = unit(normal);
    let d = dot(slip, normal);
    let in_plane: Vec3 = std::array::from_fn(|k| slip[k] - d * normal[k]);
    if length(in_plane).is_nan() || length(in_plane) < 1e-12 {
        return Err(geometry_error(
            fault,
            "the fault slip vector is parallel to the fault normal",
        ));
    }
    let slip = unit(in_plane);
    Ok((normal, slip, unit(cross(normal, slip))))
}

/// Return the geometry of a fault and the warnings about it.
///
/// The recipe values win over the values that the data give. The geometry updates then replace the
/// items that they name, in list order. `FaultGeometry::major_axis` is `None` when the fault has
/// no trace length and no major axis: the raw data fallback.
pub(crate) fn fault_geometry(
    def: &Definition,
    entry: &FaultEntry,
) -> Result<(FaultGeometry, Vec<String>), ModelError> {
    let fault = entry.name.as_str();
    let data = def.prepared_data(fault)?;
    let settings = entry.settings.as_ref();
    let mut warnings = Vec::new();
    let (x, y) = (column(&data, "X"), column(&data, "Y"));
    let (coord, val) = (column(&data, "coord"), column(&data, "val"));
    let zero_rows: Vec<usize> = (0..data.rows)
        .filter(|&r| coord[r] == 0.0 && val[r] == 0.0)
        .collect();
    let trace: Vec<[f64; 2]> = zero_rows
        .iter()
        .map(|&r| [x[r], y[r]])
        .filter(|p| p.iter().all(|c| c.is_finite()))
        .collect();

    // 1. The normal. A pitch gives the slip.
    let dip = settings.and_then(|s| s.fault_dip).unwrap_or(90.0);
    let mut normal = match settings.and_then(|s| s.fault_normal_vector) {
        Some(normal) => normal,
        None => infer_normal(&data, fault, dip, &trace, &zero_rows)?,
    };
    let mut slip = settings.and_then(|s| s.fault_slip_vector);
    if let Some(pitch) = settings.and_then(|s| s.fault_pitch) {
        slip = Some(slip_from_pitch(fault, normal, pitch)?);
    }

    // 2. The slip.
    let mut slip = match slip {
        Some(slip) => slip,
        None => {
            let rows: Vec<usize> = (0..data.rows)
                .filter(|&r| coord[r] == 1.0 && !column(&data, "nx")[r].is_nan())
                .collect();
            if rows.is_empty() {
                let mut s = cross(normal, [1.0, 0.0, 0.0]);
                if length(s) == 0.0 {
                    s = cross(normal, [0.0, 1.0, 0.0]);
                }
                unit(s)
            } else {
                mean_rows(&data, ["nx", "ny", "nz"], &rows)
            }
        }
    };

    // 3. The center.
    let mut center = match settings.and_then(|s| s.fault_center) {
        Some(center) => center,
        None => ["X", "Y", "Z"].map(|name| {
            let c = column(&data, name);
            let finite: Vec<f64> = zero_rows
                .iter()
                .map(|&r| c[r])
                .filter(|v| !v.is_nan())
                .collect();
            let mean = pairwise_sum(&finite) / finite.len() as f64;
            if mean.is_finite() { mean } else { 0.0 }
        }),
    };

    // 4. Normalise and project.
    (normal, slip, _) = finish_directions(fault, normal, slip)?;

    // 5. The major axis. No trace length and no major axis give the fallback.
    let mut major = settings.and_then(|s| s.major_axis);
    if major.is_none() {
        let mut sum = 0.0;
        let mut largest = 0.0_f64;
        for p in &trace {
            for q in &trace {
                let d = (p[0] - q[0]).hypot(p[1] - q[1]);
                sum += d;
                largest = largest.max(d);
            }
        }
        if sum != 0.0 {
            major = Some(largest);
        }
    }

    // 6. The other axes.
    let mut minor = settings.and_then(|s| s.minor_axis);
    let mut intermediate = settings.and_then(|s| s.intermediate_axis);
    if let Some(m) = major {
        minor = minor.or(Some(m / 2.0));
        intermediate = intermediate.or(Some(m));
    }

    // 7. The geometry updates.
    for update in entry.geometry_updates.iter().flatten() {
        center = update.fault_centre.unwrap_or(center);
        normal = update.fault_normal_vector.unwrap_or(normal);
        slip = update.fault_slip_vector.unwrap_or(slip);
        minor = update.fault_minor_axis.or(minor);
        major = update.fault_major_axis.or(major);
        intermediate = update.fault_intermediate_axis.or(intermediate);
        if update.fault_strike_vector.is_some() {
            warnings.push(format!(
                "fault {fault}: the update of fault_strike_vector has no effect"
            ));
        }
    }
    if let Some(m) = major {
        minor = minor.or(Some(m / 2.0));
        intermediate = intermediate.or(Some(m));
    } else {
        warnings.push(format!("fault {fault}: no trace length and no major axis"));
        (minor, intermediate) = (None, None);
    }
    let (normal, slip, strike) = finish_directions(fault, normal, slip)?;
    let geometry = FaultGeometry {
        center,
        normal,
        slip,
        strike,
        major_axis: major,
        minor_axis: minor,
        intermediate_axis: intermediate,
    };
    Ok((geometry, warnings))
}

/// Return the heading of a fault: the horizontal strike and the angle to the slip.
///
/// A horizontal fault plane has no horizontal strike, so its axis is the strike.
/// With this heading, `t1` for a gradient along the normal is the slip.
pub(crate) fn fault_heading(g: &FaultGeometry) -> FrameHeading {
    let a = cross([0.0, 0.0, 1.0], g.normal);
    let axis = if length(a) < 1e-6 { g.strike } else { unit(a) };
    let pitch = dot(g.slip, axis).atan2(dot(g.slip, cross(axis, g.normal)));
    FrameHeading { axis, pitch }
}

/// Return the rate of a fault with no axes: the mean length of the vector rows of one
/// coordinate, or 1 if there is no vector row.
fn mean_vector_length(data: &PreparedData) -> f64 {
    let lengths: Vec<f64> = [["gx", "gy", "gz"], ["nx", "ny", "nz"]]
        .iter()
        .flat_map(|names| {
            let [x, y, z] = names.map(|n| column(data, n));
            (0..data.rows).map(move |r| length([x[r], y[r], z[r]]))
        })
        .filter(|l| l.is_finite() && *l > 0.0)
        .collect();
    if lengths.is_empty() {
        1.0
    } else {
        lengths.iter().sum::<f64>() / lengths.len() as f64
    }
}

/// Return a column of the prepared data that can change.
fn column_mut<'a>(data: &'a mut PreparedData, name: &str) -> &'a mut [f64] {
    data.columns
        .iter_mut()
        .find(|(n, _)| *n == name)
        .map_or(&mut [][..], |(_, v)| v.as_mut_slice())
}

/// Add a data row. A column that `values` does not name has no value (NaN), but the weight
/// and the polarity are 1.
fn push_row(data: &mut PreparedData, values: &[(&str, f64)]) {
    for (name, column) in &mut data.columns {
        let default = if matches!(*name, "w" | "polarity") {
            1.0
        } else {
            f64::NAN
        };
        let value = values
            .iter()
            .find(|(n, _)| n == name)
            .map_or(default, |(_, v)| *v);
        column.push(value);
    }
    data.rows += 1;
}

/// Return `a + k * b`.
fn add_scaled(a: Vec3, k: f64, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] + k * b[i])
}

/// Divide the vector columns of the rows of coordinate 0 that have a vector. If `unit`, make
/// each vector a unit vector first.
fn scale_vectors(data: &mut PreparedData, names: [&str; 3], divisor: f64, unit: bool) {
    let coord = column(data, "coord").to_vec();
    let [x, y, z] = names.map(|n| column(data, n).to_vec());
    for r in 0..data.rows {
        if coord[r] != 0.0 || x[r].is_nan() {
            continue;
        }
        let norm = if unit {
            length([x[r], y[r], z[r]])
        } else {
            1.0
        };
        for (name, v) in names.iter().zip([x[r], y[r], z[r]]) {
            column_mut(data, name)[r] = v / norm / divisor;
        }
    }
}

/// Make the data rows of a fault from the geometry. Return the rows and the 4 sets of points
/// for the support: edges, tips, depth and all the data.
fn geometry_rows(
    data: &PreparedData,
    g: &FaultGeometry,
    (minor, major, intermediate): (f64, f64, f64),
    points: bool,
) -> (PreparedData, Vec<Vec<Vec3>>) {
    let mut data = data.clone();
    let normal = g.normal;
    let edges = [
        add_scaled(g.center, minor, normal),
        add_scaled(g.center, -minor, normal),
    ];
    let xyz = |p: Vec3| [("X", p[0]), ("Y", p[1]), ("Z", p[2])];
    let row = |data: &mut PreparedData, p: Vec3, extra: &[(&str, f64)]| {
        let values: Vec<(&str, f64)> = xyz(p).into_iter().chain(extra.iter().copied()).collect();
        push_row(data, &values);
    };

    // 1. The edges, or the length of the normal rows.
    let half = 0.5 * minor;
    if points {
        row(&mut data, edges[0], &[("val", 1.0), ("coord", 0.0)]);
        row(&mut data, edges[1], &[("val", -1.0), ("coord", 0.0)]);
        let coord = column(&data, "coord").to_vec();
        let nx = column(&data, "nx").to_vec();
        // Python copies the normals to the gradient columns with pandas, which aligns the
        // column names and gives NaN. Then it clears the normals. The rows lose their vector.
        for r in (0..data.rows).filter(|&r| coord[r] == 0.0 && !nx[r].is_nan()) {
            for name in ["nx", "ny", "nz"] {
                column_mut(&mut data, name)[r] = f64::NAN;
            }
        }
        scale_vectors(&mut data, ["gx", "gy", "gz"], half, false);
    } else {
        scale_vectors(&mut data, ["gx", "gy", "gz"], half, true);
        scale_vectors(&mut data, ["nx", "ny", "nz"], half, true);
        let coord = column(&data, "coord");
        let nx = column(&data, "nx");
        if !(0..data.rows).any(|r| coord[r] == 0.0 && !nx[r].is_nan()) {
            let n = g.normal.map(|c| c * 2.0 / minor);
            let extra = [("nx", n[0]), ("ny", n[1]), ("nz", n[2]), ("coord", 0.0)];
            row(&mut data, g.center, &extra);
        }
    }

    // 2. Coordinate 2.
    let s = g.strike.map(|c| c / major);
    let extra = [("nx", s[0]), ("ny", s[1]), ("nz", s[2]), ("coord", 2.0)];
    row(&mut data, g.center, &extra);
    let tips = [
        add_scaled(g.center, 0.5 * major, g.strike),
        add_scaled(g.center, -0.5 * major, g.strike),
    ];
    row(&mut data, g.center, &[("val", 0.0), ("coord", 2.0)]);
    row(&mut data, tips[1], &[("val", -0.5), ("coord", 2.0)]);
    row(&mut data, tips[0], &[("val", 0.5), ("coord", 2.0)]);

    // 3. Coordinate 1.
    row(&mut data, g.center, &[("val", 0.0), ("coord", 1.0)]);
    let s = g.slip.map(|c| c / intermediate);
    let extra = [
        ("nx", s[0]),
        ("ny", s[1]),
        ("nz", s[2]),
        ("val", 0.0),
        ("coord", 1.0),
    ];
    row(&mut data, g.center, &extra);
    let depth = [
        add_scaled(g.center, intermediate, g.slip),
        add_scaled(g.center, -intermediate, g.slip),
    ];

    let all: Vec<Vec3> = (0..data.rows)
        .map(|r| ["X", "Y", "Z"].map(|n| column(&data, n)[r]))
        .collect();
    (
        data,
        vec![edges.to_vec(), tips.to_vec(), depth.to_vec(), all],
    )
}

/// Return the error of a setting that is not valid.
fn invalid_setting(fault: &str, reason: String) -> ModelError {
    ModelError::Instructions {
        feature: fault.to_string(),
        reason,
    }
}

/// The weight of the equality rows of a splay fault. Python: `EQUALITY_WEIGHT`.
const SPLAY_WEIGHT: f64 = 100.0;

/// Return the warnings about the settings and the data that have no effect on a distance.
fn distance_warnings(
    entry: &FaultEntry,
    settings: &FaultSettings,
    raw: &PreparedData,
) -> Vec<String> {
    let fault = &entry.name;
    let mut warnings = Vec::new();
    let unused: Vec<&str> = [
        ("w1", settings.w1.is_some()),
        ("w2", settings.w2.is_some()),
        ("w3", settings.w3.is_some()),
        ("step", settings.step.is_some()),
        (
            "orthogonal_sample_rule",
            settings.orthogonal_sample_rule.is_some(),
        ),
    ]
    .into_iter()
    .filter_map(|(name, given)| given.then_some(name))
    .collect();
    if !unused.is_empty() {
        warnings.push(format!(
            "fault {fault}: these settings have no effect in the new model: {}",
            unused.join(", ")
        ));
    }
    let slip_given = settings.fault_slip_vector.is_some()
        || settings.fault_pitch.is_some()
        || entry
            .geometry_updates
            .iter()
            .flatten()
            .any(|u| u.fault_slip_vector.is_some());
    let coord = column(raw, "coord");
    let has_rows = |name: &str| {
        let v = column(raw, name);
        (0..raw.rows).any(|r| coord[r] == 1.0 && !v[r].is_nan())
    };
    if !slip_given && has_rows("gx") && !has_rows("nx") {
        warnings.push(format!(
            "fault {fault}: the gradient vectors of coordinate 1 do not give the slip in the \
             new model, and the default slip is used; give fault_slip_vector or normal vectors"
        ));
    }
    warnings
}

/// Return one equality entry for each main fault of the splay fault `entry`. `hosts` has the
/// chain index of each built fault.
fn splay_rows(
    def: &Definition,
    entry: &FaultEntry,
    geometry: &FaultGeometry,
    data: &PreparedData,
    hosts: &HashMap<String, usize>,
) -> Result<Vec<Equality>, ModelError> {
    let fault = &entry.name;
    let model = &def.recipe().model;
    let error = |reason: String| invalid_setting(fault, reason);
    let mut equality = Vec::new();
    for m in entry.splays.iter().flatten() {
        let Some(&host) = hosts.get(m) else {
            return Err(error(format!("fault {m} is not built; call update")));
        };
        let main_entry = model
            .features
            .iter()
            .flatten()
            .find_map(|f| match f {
                Feature::Fault(e) if e.name == *m => Some(e),
                _ => None,
            })
            .ok_or_else(|| ModelError::UnknownFeature { name: m.clone() })?;
        let main = fault_geometry(def, main_entry)?.0;
        let (Some(main_major), Some(splay_major)) = (main.major_axis, geometry.major_axis) else {
            return Err(error(format!(
                "the splay fault {fault} or its main fault {m} has no major axis"
            )));
        };
        let (x, y, z) = (column(data, "X"), column(data, "Y"), column(data, "Z"));
        let (coord, val) = (column(data, "coord"), column(data, "val"));
        let surface_points = (0..data.rows)
            .filter(|&r| {
                coord[r] == 0.0
                    && val[r] == 0.0
                    && x[r].is_finite()
                    && y[r].is_finite()
                    && z[r].is_finite()
            })
            .map(|r| [x[r], y[r], z[r]])
            .collect();
        equality.push(Equality {
            host,
            host_name: m.clone(),
            scale: main_major / splay_major,
            weight: SPLAY_WEIGHT,
            surface_points,
        });
    }
    Ok(equality)
}

/// Return the tables of the 3 coordinates, whether each one has data, and the number of
/// excluded rows. `data` has the geometry rows and `raw` has not. A distance uses `raw`.
fn coordinate_tables(
    fault: &str,
    [data, raw]: [&PreparedData; 2],
    frame: Option<&RigidTransform>,
    grid: &StructuredGrid3D,
    distance: bool,
) -> Result<(Vec<Data>, [bool; 3], usize), ModelError> {
    let mut excluded = 0;
    let mut tables = Vec::with_capacity(3);
    for c in 0..3 {
        // A distance has no geometry row and no vector row: its gradient is not the direction.
        let is_distance = distance && c > 0;
        let rows = coordinate_rows(if is_distance { raw } else { data }, c);
        let (mut table, n) = data_tables_with(fault, &rows, frame, true)?;
        if is_distance {
            table.gradient.values.clear();
            table.normal.values.clear();
            table.tangent.values.clear();
        }
        excluded += n;
        tables.push(table);
    }
    let has_data: Vec<bool> = tables
        .iter()
        .map(|t: &Data| {
            [
                &t.value,
                &t.gradient,
                &t.normal,
                &t.tangent,
                &t.interface,
                &t.inequality,
                &t.inequality_pairs,
            ]
            .iter()
            .any(|t| !t.values.is_empty())
        })
        .collect();
    // A coordinate with no data has one value row 0 at a node near the middle.
    for c in 1..3 {
        if !distance && !has_data[c] {
            let node: Vec<f64> = (0..3)
                .map(|k| grid.origin[k] + (grid.nsteps[k] / 2) as f64 * grid.step_vector[k])
                .chain([0.0, 1.0])
                .collect();
            tables[c].value = Table {
                cols: 5,
                values: node,
            };
        }
    }
    Ok((tables, std::array::from_fn(|c| has_data[c]), excluded))
}

/// Return the mesh of a mesh fault.
fn fault_mesh(
    grid: &StructuredGrid3D,
    order: Order,
    frame: Option<RigidTransform>,
    has_data: [bool; 3],
    orthogonality: &FrameOrthogonality,
    reference: impl Fn(usize) -> Reference,
) -> Result<MeshFrame, ModelError> {
    let mut made = mesh_frame(grid, order, frame, has_data, orthogonality, reference)?;
    if order == Order::P2 {
        // The edge nodes of a fault mesh use the sorted numbering of Python. The
        // elements and their corners do not change, so the sample points stay valid.
        let weights = MeshWeights {
            cgw: 0.0,
            cpw: 0.0,
            npw: 0.0,
            gpw: 0.0,
            tpw: 0.0,
            steepness: 0.0,
            quadrature_points: None,
        };
        let job = fault_mesh_job(grid, order, frame, weights)?;
        made.support = job.support;
        made.extra = job.extra;
    }
    Ok(made)
}

/// Return the anisotropy rows of coordinate 0: along the trace and along the dip, with
/// `weights`. The points are the centres of the mesh, or of the grid if there is no mesh.
fn anisotropy_rows(
    geometry: &FaultGeometry,
    mesh: Option<&TetraSupport>,
    grid: &StructuredGrid3D,
    weights: [f64; 2],
    scale: f64,
) -> Vec<Orthogonal> {
    let mut out = Vec::new();
    let plane = unit([geometry.normal[0], geometry.normal[1], 0.0]);
    let trace = [plane[1], -plane[0], 0.0];
    let dip = unit(cross(trace, geometry.normal));
    let centres = match mesh {
        Some(m) => element_samples(m, 1, None).0,
        None => cell_centres(grid, 1),
    };
    for (direction, weight) in [(trace, weights[0]), (dip, weights[1])] {
        if weight > 0.0 && direction.iter().all(|c| c.is_finite()) {
            out.push(Orthogonal {
                reference: Reference::Direction(direction),
                points: centres.clone(),
                weight,
                scale,
            });
        }
    }
    out
}

/// The settings of a fault, checked and with the defaults.
struct FaultNumbers {
    /// The order of the mesh. `None` is a structured grid.
    order: Option<Order>,
    weights: DataWeights,
    /// True if the coordinates 1 and 2 are distances (spec 035).
    distance: bool,
    /// The regularisation of each coordinate.
    regularisation: [f64; 3],
    /// The orthogonality weights `w1`, `w2` and `w3`.
    w: [f64; 3],
    /// The anisotropy weights along the trace and along the dip.
    anisotropy: [f64; 2],
    step: usize,
    /// The integration steps of the displacement.
    steps: usize,
}

/// Check the settings of a fault. The error is the first setting that is not valid.
fn fault_numbers(
    entry: &FaultEntry,
    settings: &FaultSettings,
    model: &ModelSection,
) -> Result<FaultNumbers, ModelError> {
    let fault = entry.name.as_str();
    let error = |reason: String| invalid_setting(fault, reason);
    // A method with no mesh or grid gives an error that names the fault.
    let method = settings.interpolatortype.unwrap_or(InterpolatorType::FDI);
    if let Err(name) = mesh_order(method) {
        return Err(error(format!(
            "the method {name} is not supported for fault {fault}"
        )));
    }
    let regularisation = match &settings.regularisation {
        None => Vec::new(),
        Some(ScalarOrVec3::Scalar(v)) => vec![*v; 3],
        Some(ScalarOrVec3::Vector(v)) => v.to_vec(),
    };
    let checked = check_shared(
        fault,
        &SharedSettings {
            method,
            cgw: None,
            cpw: settings.cpw,
            npw: settings.npw,
            gpw: settings.gpw,
            tpw: settings.tpw,
            ipw: settings.ipw,
            regularisation: &regularisation,
            tol: settings.tol,
            nelements: settings.nelements,
            buffer: settings.buffer,
            domain_buffer: None,
            solver: settings.solver.as_deref(),
            solver_kwargs: settings.solver_kwargs.as_ref(),
            position_tolerance: settings.position_tolerance.is_some(),
            model_position_tolerance: model.position_tolerance.is_some(),
            allow_lu: false,
        },
    )?;
    let order = checked.order;
    if order.is_none() && settings.orthogonal_sample_rule.is_some() {
        return Err(error(
            "the setting orthogonal_sample_rule is not supported".to_string(),
        ));
    }
    let weights = checked.weights;
    // The new model solves the coordinates 1 and 2 as distances (spec 035).
    let distance = model.frame_model != Some(FrameModel::Scalar);
    let regularisation = match checked.regularisation[..] {
        // A distance that is too smooth is too short.
        _ if distance && settings.regularisation.is_none() => [1.0, 0.1, 0.1],
        [v] => [v; 3],
        [a, b, c] => [a, b, c],
        _ => [1.0; 3],
    };
    let [w1, w2, w3] = [settings.w1, settings.w2, settings.w3].map(|w| w.unwrap_or(1.0));
    let trace_weight = settings.fault_trace_anisotropy.unwrap_or(0.0);
    let dip_weight = settings.fault_dip_anisotropy.unwrap_or(0.0);
    let fault_only = [
        ("w1", w1),
        ("w2", w2),
        ("w3", w3),
        ("fault_trace_anisotropy", trace_weight),
        ("fault_dip_anisotropy", dip_weight),
    ];
    if let Some((name, v)) = fault_only.iter().find(|(_, v)| !v.is_finite()) {
        return Err(error(format!("the setting {name} = {v} is not valid")));
    }
    let step = settings.step.unwrap_or(10);
    if step < 1 {
        return Err(error(format!("the setting step = {step} is not valid")));
    }
    let steps = entry.steps.unwrap_or(10);
    let steps = usize::try_from(steps)
        .map_err(|_| error(format!("the setting steps = {steps} is not valid")))?;
    Ok(FaultNumbers {
        order,
        weights,
        distance,
        regularisation,
        w: [w1, w2, w3],
        anisotropy: [trace_weight, dip_weight],
        step: step as usize,
        steps,
    })
}

/// Return the instructions of a fault and the number of excluded data rows.
///
/// `index` is the index of the fault in the chain.
///
/// `faults` is the chain and the chain indices of the closure of the `faults`
/// list of the fault, in restore order, without the faults with displacement 0.
/// With faults, the `order` and `vector_order` of each job and the `cutters` of
/// the shell are these indices. `hosts` has the chain index of each built fault. The splay
/// entries of the fault use it to find its main faults. The geometry comes from the data before
/// the restore. The data rows stay raw: `build_features` restores them.
///
/// A name that the recipe does not have gives
/// `UnknownFeature`. A feature that is not a fault gives `UnsupportedEvents`. A setting or a
/// datum that the engine cannot use gives `Instructions`.
pub(crate) fn fault_instructions(
    def: &Definition,
    fault: &str,
    index: usize,
    faults: Option<(&FaultChain, &[usize])>,
    hosts: &HashMap<String, usize>,
) -> Result<(FaultInstructions, usize), ModelError> {
    let restore: Vec<usize> = faults.map_or_else(Vec::new, |(_chain, order)| order.to_vec());
    let model = &def.recipe().model;
    let feature = model
        .features
        .iter()
        .flatten()
        .find(|f| f.name() == fault)
        .ok_or_else(|| ModelError::UnknownFeature {
            name: fault.to_string(),
        })?;
    let Feature::Fault(entry) = feature else {
        return Err(ModelError::UnsupportedEvents {
            events: vec![fault.to_string()],
        });
    };
    let error = |reason: String| invalid_setting(fault, reason);
    let settings = entry.settings.as_ref().unwrap_or(&NO_FAULT_SETTINGS);
    let FaultNumbers {
        order,
        weights,
        distance,
        regularisation,
        w: [w1, w2, w3],
        anisotropy,
        step,
        steps,
    } = fault_numbers(entry, settings, model)?;

    let profile = profile_of(entry)?;
    let raw = def.prepared_data(fault)?;
    if raw.rows == 0 {
        return Err(error("no data".to_string()));
    }
    let (geometry, mut warnings) = fault_geometry(def, entry)?;
    if distance {
        warnings.extend(distance_warnings(entry, settings, &raw));
    }

    // The data rows and the points of the support.
    let fallback = geometry.major_axis.is_none();
    let (data, sets) = match (
        geometry.major_axis,
        geometry.minor_axis,
        geometry.intermediate_axis,
    ) {
        (Some(major), Some(minor), Some(intermediate)) => geometry_rows(
            &raw,
            &geometry,
            (minor, major, intermediate),
            settings.points.unwrap_or(false),
        ),
        _ => (raw.clone(), Vec::new()),
    };

    let mut equality = splay_rows(def, entry, &geometry, &data, hosts)?;

    let bbox = &model.bounding_box;
    let frame = RigidTransform::from_optional(bbox.local_origin, bbox.local_rotation)?;
    let support_settings = FaultSupportSettings {
        buffer: settings.buffer.unwrap_or(0.2),
        nelements: settings.nelements.unwrap_or(10_000.0),
        fault_buffer: settings.fault_buffer.unwrap_or(0.2),
        fault_bounding_box_buffer: settings.fault_bounding_box_buffer.unwrap_or(0.2),
        force_mesh_geometry: fallback || settings.force_mesh_geometry.unwrap_or(false),
    };
    let support_error = |e: ModelError| {
        error(format!(
            "the support (nelements = {}, buffer = {}): {e}",
            support_settings.nelements, support_settings.buffer
        ))
    };
    let grid = fault_support(bbox, frame.as_ref(), &sets, &support_settings, order)
        .map_err(support_error)?;

    let (tables, has_data, excluded) =
        coordinate_tables(fault, [&data, &raw], frame.as_ref(), &grid, distance)?;

    // The settings of the solver, as for a foliation.
    let scale = (0..3)
        .map(|k| (bbox.maximum[k] - bbox.origin[k]) / bbox.nsteps[k] as f64)
        .fold(f64::INFINITY, f64::min)
        / 10.0;
    let reference = |c: usize| Reference::FaultMember {
        fault: index,
        coordinate: c,
    };
    let orthogonality = FrameOrthogonality {
        w1,
        w2,
        w3,
        step,
        sample_rule: settings.orthogonal_sample_rule,
        scale,
    };
    // The mesh of a mesh fault. The 3 coordinates share it.
    let mesh = order
        .map(|order| fault_mesh(&grid, order, frame, has_data, &orthogonality, reference))
        .transpose()
        .map_err(support_error)?;
    let nodes = mesh
        .as_ref()
        .map_or_else(|| grid.nsteps.iter().product(), |m| m.support.nodes().len());
    let solver_settings = solve_settings(
        settings.solver_kwargs.as_ref(),
        settings.tol,
        bbox,
        order,
        nodes,
    );

    // The orthogonality and the anisotropy rows. A mesh fault has its rows from the mesh frame.
    let mut orthogonal: [Vec<Orthogonal>; 3] = match &mesh {
        Some(m) => m.orthogonal.clone(),
        None => fdi_orthogonal(&grid, has_data, &orthogonality, reference),
    };
    if !fallback {
        let support = mesh.as_ref().map(|m| &*m.support);
        orthogonal[0].extend(anisotropy_rows(
            &geometry, support, &grid, anisotropy, scale,
        ));
    }

    let heading = fault_heading(&geometry);
    // The distance of coordinate `c`, on the support of the fault.
    let distance_of = |c: usize| {
        let (normal, axis_length) = if c == 1 {
            (geometry.slip, geometry.intermediate_axis)
        } else {
            (geometry.strike, geometry.major_axis)
        };
        Distance {
            reference: reference(0),
            coordinate: c,
            heading,
            rate: axis_length.map_or_else(
                || mean_vector_length(&coordinate_rows(&raw, c)),
                |l| 1.0 / l,
            ),
            grid,
            start_point: geometry.center,
            start_normal: Some(normal),
            slip: Some(geometry.slip),
            start_weight: weights.cpw,
            fit_offset: false,
        }
    };
    let mut jobs = Vec::with_capacity(3);
    for (c, (table, mut orthogonal)) in tables.into_iter().zip(orthogonal).enumerate() {
        let distance = (distance && c > 0).then(|| distance_of(c));
        let allow_empty = distance.is_some();
        if allow_empty {
            orthogonal.clear();
        }
        let (mut inputs, mesh, grid) = match (&mesh, order) {
            (Some(m), Some(_)) => {
                let inputs = mesh_inputs(fault, &table, allow_empty)?;
                let job = MeshJob {
                    support: m.support.clone(),
                    extra: m.extra.clone(),
                    weights: MeshWeights {
                        cgw: regularisation[c],
                        cpw: weights.cpw,
                        npw: weights.npw,
                        gpw: weights.gpw,
                        tpw: weights.tpw,
                        steepness: 0.01,
                        quadrature_points: None,
                    },
                    fold: None,
                };
                // Python gives this grid to each mesh job. The mesh is the support.
                let placeholder = StructuredGrid3D::new([0.0; 3], [2; 3], [1.0; 3]);
                (inputs, Some(job), placeholder)
            }
            _ => (
                grid_inputs(
                    fault,
                    &table,
                    &grid,
                    &weights,
                    regularisation[c],
                    allow_empty,
                )?,
                None,
                grid,
            ),
        };
        inputs.ridge_factor = Some(1e-8);
        inputs.settings = solver_settings.clone();
        jobs.push(Job {
            target: Target::FaultMember {
                fault: index,
                coordinate: c,
            },
            name: format!("{fault}__{c}"),
            grid,
            frame,
            order: restore.clone(),
            vector_order: restore.clone(),
            data: table,
            inputs,
            orthogonal,
            equality: if c == 0 {
                std::mem::take(&mut equality)
            } else {
                Vec::new()
            },
            warm_start: false,
            feature: None,
            mesh,
            data_restored: false,
            distance,
        });
    }
    let Ok(jobs) = <[Job; 3]>::try_from(jobs) else {
        unreachable!("the loop makes 3 jobs");
    };
    let shell = FaultShell {
        index,
        cutters: restore,
        regions: Default::default(),
        profile,
        displacement: entry.displacement,
        steps,
    };
    let instructions = FaultInstructions {
        geometry,
        shell,
        jobs,
        warnings,
    };
    Ok((instructions, excluded))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame_direction::FrameDirection;
    use serde_json::{Value, json};
    use std::path::Path;

    /// Compare numbers within `1e-12 * max(1, |x|)`.
    #[track_caller]
    fn near(label: &str, actual: &[f64], expected: &[f64]) {
        assert_eq!(actual.len(), expected.len(), "{label}: length");
        for (a, e) in actual.iter().zip(expected) {
            assert!(
                (a - e).abs() <= 1e-12 * e.abs().max(1.0),
                "{label}: {actual:?} is not {expected:?}"
            );
        }
    }

    /// Return the numbers of a list of a fixture.
    fn numbers(v: &Value) -> Vec<f64> {
        v.as_array()
            .expect("list")
            .iter()
            .map(|x| x.as_f64().expect("number"))
            .collect()
    }

    /// Make a definition from a version 2 or 3 recipe in JSON and the folder of its data.
    fn definition(recipe: &Value, folder: Option<&Path>) -> Definition {
        let source = crate::test_v3::fault_source(&recipe.to_string());
        Definition::load(source, folder).expect("definition")
    }

    /// Return the entry of the fault `name`.
    fn entry_of<'a>(def: &'a Definition, name: &str) -> &'a FaultEntry {
        def.recipe()
            .model
            .features
            .iter()
            .flatten()
            .find_map(|f| match f {
                crate::recipe::Feature::Fault(e) if e.name == name => Some(e),
                _ => None,
            })
            .expect("fault")
    }

    /// Compare the geometry with the `geometry` block of a fixture.
    #[track_caller]
    fn same(geometry: &FaultGeometry, fixture: &Value) {
        let expected = &fixture["geometry"];
        near("center", &geometry.center, &numbers(&expected["center"]));
        near("normal", &geometry.normal, &numbers(&expected["normal"]));
        near("slip", &geometry.slip, &numbers(&expected["slip"]));
        near("strike", &geometry.strike, &numbers(&expected["strike"]));
        for (name, actual) in [
            ("major_axis", geometry.major_axis),
            ("minor_axis", geometry.minor_axis),
            ("intermediate_axis", geometry.intermediate_axis),
        ] {
            let e = expected[name].as_f64().expect("number");
            near(name, &[actual.expect("axis")], &[e]);
        }
    }

    /// Check a fault of a golden case against its fixture.
    fn golden(case: &str, fault: &str) {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/model_golden/cases")
            .join(case);
        let text = std::fs::read_to_string(folder.join("recipe.yaml")).expect("recipe");
        let source = crate::test_v3::fault_source(&text);
        let imported = crate::test_v3::imported_folder(&folder);
        let def = Definition::load(source, Some(imported.path())).expect("definition");
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/data/instructions")
            .join(format!("{case}__{fault}.json"));
        let fixture: Value =
            serde_json::from_str(&std::fs::read_to_string(path).expect("fixture")).expect("JSON");
        let (geometry, warnings) = fault_geometry(&def, entry_of(&def, fault)).expect("geometry");
        same(&geometry, &fixture);
        assert!(warnings.is_empty(), "{warnings:?}");
    }

    /// Check the fault of an inline fixture.
    fn inline(name: &str) {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/data/instructions")
            .join(format!("{name}.json"));
        let fixture: Value =
            serde_json::from_str(&std::fs::read_to_string(path).expect("fixture")).expect("JSON");
        let def = definition(&fixture["recipe"], None);
        let (geometry, _) = fault_geometry(&def, entry_of(&def, "fault")).expect("geometry");
        same(&geometry, &fixture);
    }

    #[test]
    fn geometry_equals_the_fixture_of_a_fault_with_a_tip() {
        golden("an_fault_tip", "fault");
    }

    #[test]
    fn geometry_equals_the_fixture_of_a_basic_fault() {
        golden("ex_basic_6_unconformities_and_faults", "fault");
    }

    #[test]
    fn geometry_equals_the_fixture_of_a_dipping_fault() {
        golden("ex_fault_1_fault_only", "fault");
    }

    #[test]
    fn geometry_equals_the_fixture_of_a_fault_with_a_pitch() {
        inline("inline_fault_points_pitch");
    }

    #[test]
    fn geometry_updates_equal_the_fixture() {
        inline("ex_fault_4_minor_axis_3__updates");
    }

    /// Split the rows `[X, Y, Z, val, nx, ny, nz, gx, gy, gz, coord]` into table rows
    /// `[X, Y, Z, val, vx, vy, vz, vector_type, coord]`. A row with two sets gives two rows.
    fn split_rows(r: &[Option<f64>; 11]) -> Vec<Vec<Value>> {
        let make = |val: Option<f64>, v: &[Option<f64>], kind: Value| {
            let mut row: Vec<Value> = r[..3].iter().map(|c| json!(c)).collect();
            row.push(json!(val));
            row.extend(v.iter().map(|c| json!(c)));
            row.push(kind);
            row.push(json!(r[10]));
            row
        };
        let mut rows = Vec::new();
        let mut val = r[3];
        for (range, kind) in [(4..7, "normal"), (7..10, "gradient")] {
            if r[range.clone()].iter().any(Option::is_some) {
                rows.push(make(val.take(), &r[range], json!(kind)));
            }
        }
        if rows.is_empty() {
            rows.push(make(val, &[None; 3], Value::Null));
        }
        rows
    }

    /// A recipe with 1 fault. `rows` are `[X, Y, Z, val, nx, ny, nz, gx, gy, gz, coord]`.
    fn recipe_of(rows: &[[Option<f64>; 11]], settings: Value, updates: Value) -> Value {
        let data: Vec<Value> = rows
            .iter()
            .flat_map(split_rows)
            .map(|mut row| {
                row.push(json!("f"));
                json!(row)
            })
            .collect();
        json!({"schema": "LoopStructural.GeologicalModelRecipe", "version": 3, "model": {
            "history": [{"kind": "fault", "feature": "f", "acts_on": []}],
            "bounding_box": {"maximum": [10.0, 10.0, 10.0], "nsteps": [5, 5, 5],
                "origin": [0.0, 0.0, 0.0]},
            "data_source": {"kind": "inline", "dataframe": {
                "columns": ["X", "Y", "Z", "val", "vx", "vy", "vz", "vector_type",
                    "coord", "feature_name"],
                "data": data}},
            "features": [{"kind": "fault", "name": "f", "displacement": 1.0,
                "settings": settings, "geometry_updates": updates}],
        }})
    }

    /// A row with a position, a value and a coordinate.
    fn point(p: [f64; 3], val: f64, coord: f64) -> [Option<f64>; 11] {
        let mut r = [None; 11];
        r[..3].copy_from_slice(&p.map(Some));
        r[3] = Some(val);
        r[10] = Some(coord);
        r
    }

    /// Return the geometry and the warnings of the fault `f`.
    fn run(recipe: &Value) -> Result<(FaultGeometry, Vec<String>), ModelError> {
        let def = definition(recipe, None);
        fault_geometry(&def, entry_of(&def, "f"))
    }

    #[test]
    fn normal_is_the_mean_of_the_gradients() {
        let mut a = point([1.0, 1.0, 1.0], 0.0, 0.0);
        a[7..10].copy_from_slice(&[Some(3.0), Some(0.0), Some(0.0)]);
        let mut b = a;
        b[7..10].copy_from_slice(&[Some(1.0), Some(0.0), Some(0.0)]);
        // The normal rows are not read: the gradients win.
        a[4..7].copy_from_slice(&[Some(0.0), Some(1.0), Some(0.0)]);
        let (g, _) = run(&recipe_of(&[a, b], json!({"major_axis": 4.0}), json!([]))).expect("ok");
        near("normal", &g.normal, &[1.0, 0.0, 0.0]);
    }

    #[test]
    fn normal_is_the_mean_of_the_normals_without_gradients() {
        let mut a = point([1.0, 1.0, 1.0], 0.0, 0.0);
        a[4..7].copy_from_slice(&[Some(0.0), Some(2.0), Some(0.0)]);
        let (g, _) = run(&recipe_of(&[a], json!({"major_axis": 4.0}), json!([]))).expect("ok");
        near("normal", &g.normal, &[0.0, 1.0, 0.0]);
        near("strike", &g.strike.map(f64::abs), &[1.0, 0.0, 0.0]);
    }

    #[test]
    fn normal_is_the_smallest_eigenvector_of_a_surface() {
        // The plane x + z = 5, with the sign rule: the largest component is positive.
        let h = std::f64::consts::FRAC_1_SQRT_2;
        let mut rows = Vec::new();
        for a in [-3.0, 0.0, 3.0] {
            for b in [-2.0, 0.0, 2.0] {
                rows.push(point([5.0 + a * h, 5.0 + b, 5.0 - a * h], 0.0, 0.0));
            }
        }
        let (g, _) = run(&recipe_of(&rows, json!({}), json!([]))).expect("ok");
        near("normal", &g.normal, &[h, 0.0, h]);
        near("center", &g.center, &[5.0, 5.0, 5.0]);
        // The sign flips with the plane x - z.
        let flipped: Vec<_> = rows
            .iter()
            .map(|r| {
                let mut r = *r;
                r[2] = Some(10.0 - r[2].expect("z"));
                r
            })
            .collect();
        let (g, _) = run(&recipe_of(&flipped, json!({}), json!([]))).expect("ok");
        assert!(g.normal[0] > 0.0 && g.normal[2] < 0.0, "{:?}", g.normal);
        assert!(g.normal[0].abs() >= g.normal[2].abs() - 1e-12);
    }

    #[test]
    fn normal_comes_from_the_trace_for_points_on_a_line() {
        // A trace along x: the strike is x, the normal is cross(x, z) = -y for dip 90.
        let rows = [
            point([0.0, 5.0, 0.0], 0.0, 0.0),
            point([4.0, 5.0, 0.0], 0.0, 0.0),
            point([8.0, 5.0, 0.0], 0.0, 0.0),
        ];
        let (g, w) = run(&recipe_of(&rows, json!({}), json!([]))).expect("ok");
        near("normal", &g.normal, &[0.0, -1.0, 0.0]);
        near("major", &[g.major_axis.expect("major")], &[8.0]);
        near("minor", &[g.minor_axis.expect("minor")], &[4.0]);
        near("intermediate", &[g.intermediate_axis.expect("i")], &[8.0]);
        near("center", &g.center, &[4.0, 5.0, 0.0]);
        assert!(w.is_empty(), "{w:?}");
        // A dip of 45 degrees turns the normal about the strike.
        let (g, _) = run(&recipe_of(&rows, json!({"fault_dip": 45.0}), json!([]))).expect("ok");
        let h = std::f64::consts::FRAC_1_SQRT_2;
        near("tilted normal", &g.normal, &[0.0, -h, -h]);
    }

    #[test]
    fn pitch_gives_the_slip() {
        let settings = json!({"fault_normal_vector": [1.0, 0.0, 0.0], "major_axis": 2.0,
            "fault_pitch": 90.0});
        let (g, _) = run(&recipe_of(
            &[point([1.0, 1.0, 1.0], 0.0, 0.0)],
            settings,
            json!([]),
        ))
        .expect("ok");
        // The down dip is -z and strike = cross(down, normal) = -y, turned by 90 degrees about x.
        near("slip", &g.slip, &[0.0, 0.0, -1.0]);
        let settings = json!({"fault_normal_vector": [0.0, 0.0, 1.0], "fault_pitch": 30.0});
        let error = run(&recipe_of(
            &[point([1.0, 1.0, 1.0], 0.0, 0.0)],
            settings,
            json!([]),
        ))
        .expect_err("horizontal plane");
        assert!(error.to_string().contains('f'), "{error}");
    }

    #[test]
    fn slip_comes_from_the_rows_or_from_the_normal() {
        let mut slip_row = point([1.0, 1.0, 1.0], 0.0, 1.0);
        slip_row[4..7].copy_from_slice(&[Some(0.0), Some(1.0), Some(1.0)]);
        let settings = json!({"fault_normal_vector": [1.0, 0.0, 0.0], "major_axis": 2.0});
        let rows = [point([1.0, 1.0, 1.0], 0.0, 0.0), slip_row];
        let (g, _) = run(&recipe_of(&rows, settings.clone(), json!([]))).expect("ok");
        let h = std::f64::consts::FRAC_1_SQRT_2;
        near("slip row", &g.slip, &[0.0, h, h]);
        // No slip row: cross(normal, x) is zero, so cross(normal, y) is used.
        let (g, _) = run(&recipe_of(&rows[..1], settings, json!([]))).expect("ok");
        near("slip default", &g.slip, &[0.0, 0.0, 1.0]);
        // A normal that is not parallel to x gives cross(normal, x).
        let settings = json!({"fault_normal_vector": [0.0, 0.0, 1.0], "major_axis": 2.0});
        let (g, _) = run(&recipe_of(&rows[..1], settings, json!([]))).expect("ok");
        near("slip x", &g.slip, &[0.0, 1.0, 0.0]);
    }

    #[test]
    fn slip_is_projected_and_a_parallel_slip_is_an_error() {
        let settings = json!({"fault_normal_vector": [1.0, 0.0, 0.0], "major_axis": 2.0,
            "fault_slip_vector": [1.0, 0.0, 2.0]});
        let rows = [point([1.0, 1.0, 1.0], 0.0, 0.0)];
        let (g, _) = run(&recipe_of(&rows, settings, json!([]))).expect("ok");
        near("slip", &g.slip, &[0.0, 0.0, 1.0]);
        let settings = json!({"fault_normal_vector": [2.0, 0.0, 0.0], "major_axis": 2.0,
            "fault_slip_vector": [1.0, 0.0, 0.0]});
        let error = run(&recipe_of(&rows, settings, json!([]))).expect_err("parallel");
        assert!(error.to_string().contains('f'), "{error}");
    }

    #[test]
    fn the_fallback_has_no_axes_and_gives_a_warning() {
        let settings = json!({"fault_normal_vector": [1.0, 0.0, 0.0], "minor_axis": 3.0});
        let rows = [point([1.0, 1.0, 1.0], 0.0, 0.0)];
        let (g, w) = run(&recipe_of(&rows, settings, json!([]))).expect("ok");
        assert_eq!(
            (g.major_axis, g.minor_axis, g.intermediate_axis),
            (None, None, None)
        );
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(
            w[0].contains("fault f") && w[0].contains("no trace length"),
            "{w:?}"
        );
        // A named major axis in an update removes the fallback.
        let settings = json!({"fault_normal_vector": [1.0, 0.0, 0.0]});
        let updates = json!([{"fault_major_axis": 10.0}]);
        let (g, w) = run(&recipe_of(&rows, settings, updates)).expect("ok");
        assert_eq!(g.major_axis, Some(10.0));
        assert_eq!(g.minor_axis, Some(5.0));
        assert_eq!(g.intermediate_axis, Some(10.0));
        assert!(w.is_empty(), "{w:?}");
    }

    #[test]
    fn updates_replace_only_the_named_items_in_list_order() {
        let settings = json!({"fault_normal_vector": [1.0, 0.0, 0.0], "major_axis": 8.0,
            "fault_center": [1.0, 2.0, 3.0]});
        let rows = [point([1.0, 1.0, 1.0], 0.0, 0.0)];
        let (plain, _) = run(&recipe_of(&rows, settings.clone(), json!([]))).expect("ok");
        let updates = json!([
            {"fault_minor_axis": 3.0, "fault_slip_vector": [0.0, 1.0, 0.0]},
            {"fault_minor_axis": 2.0, "fault_centre": [9.0, 9.0, 9.0]},
            {"fault_normal_vector": [0.0, 0.0, 5.0]},
        ]);
        let (g, w) = run(&recipe_of(&rows, settings.clone(), updates)).expect("ok");
        assert!(w.is_empty(), "{w:?}");
        near("center", &g.center, &[9.0, 9.0, 9.0]);
        assert_eq!(g.minor_axis, Some(2.0));
        assert_eq!(g.major_axis, plain.major_axis);
        assert_eq!(g.intermediate_axis, plain.intermediate_axis);
        // The new normal is normalised and the slip (0, 1, 0) is in the new plane.
        near("normal", &g.normal, &[0.0, 0.0, 1.0]);
        near("slip", &g.slip, &[0.0, 1.0, 0.0]);
        near("strike", &g.strike, &[-1.0, 0.0, 0.0]);
        // An axis update keeps the defaults of the other axes.
        let updates = json!([{"fault_major_axis": 12.0}]);
        let (g, _) = run(&recipe_of(&rows, settings.clone(), updates)).expect("ok");
        assert_eq!(g.major_axis, Some(12.0));
        assert_eq!(g.minor_axis, plain.minor_axis);
        // The strike vector has no effect and gives a warning that names the fault.
        let updates = json!([{"fault_strike_vector": [0.0, 1.0, 0.0]}]);
        let (g, w) = run(&recipe_of(&rows, settings, updates)).expect("ok");
        near("strike", &g.strike, &plain.strike);
        assert!(
            w.iter()
                .any(|m| m.contains("fault f") && m.contains("fault_strike_vector"))
        );
    }

    #[test]
    fn an_update_with_a_zero_vector_is_an_error() {
        let settings = json!({"fault_normal_vector": [1.0, 0.0, 0.0], "major_axis": 8.0});
        let rows = [point([1.0, 1.0, 1.0], 0.0, 0.0)];
        let updates = json!([{"fault_slip_vector": [1.0, 0.0, 0.0]}]);
        assert!(run(&recipe_of(&rows, settings, updates)).is_err());
    }

    #[test]
    fn a_fault_with_no_data_has_no_normal() {
        let error = run(&recipe_of(&[], json!({}), json!([]))).expect_err("no data");
        assert!(error.to_string().contains("no data"), "{error}");
    }

    #[test]
    fn t1_at_the_centre_is_the_slip() {
        // An inclined plane with an oblique slip, a vertical plane and a horizontal plane.
        for (normal, slip) in [
            ([1.0, 2.0, 2.0], [2.0, 1.0, -2.0]),
            ([1.0, 0.0, 0.0], [0.0, 1.0, -1.0]),
            ([0.0, 0.0, -1.0], [1.0, 1.0, 0.0]),
        ] {
            let (normal, slip, strike) = finish_directions("f", normal, slip).expect("directions");
            let g = FaultGeometry {
                center: [0.0; 3],
                normal,
                slip,
                strike,
                major_axis: Some(1.0),
                minor_axis: Some(1.0),
                intermediate_axis: Some(1.0),
            };
            let direction = FrameDirection {
                heading: fault_heading(&g),
                min_gradient: 0.0,
            };
            near("t1", &direction.direction(1, g.normal), &g.slip);
        }
    }

    /// A recipe with 1 fault for the jobs: a plane `x = 5` with the slip along `-z`.
    fn jobs_of(settings: Value, scalar: bool, data: &[[Option<f64>; 11]]) -> FaultInstructions {
        let mut all = json!({"fault_normal_vector": [1.0, 0.0, 0.0],
            "fault_slip_vector": [0.0, 0.0, -1.0], "fault_center": [5.0, 5.0, 5.0],
            "major_axis": 8.0, "intermediate_axis": 4.0, "minor_axis": 2.0, "nelements": 500.0});
        for (k, v) in settings.as_object().expect("settings") {
            all[k] = v.clone();
        }
        let mut recipe = recipe_of(data, all, json!([]));
        if scalar {
            recipe["model"]["frame_model"] = "scalar".into();
        }
        let def = definition(&recipe, None);
        fault_instructions(&def, "f", 0, None, &HashMap::new())
            .expect("instructions")
            .0
    }

    /// Value rows of the 3 coordinates, each with a normal row of the same coordinate.
    fn job_data() -> Vec<[Option<f64>; 11]> {
        (0..3)
            .flat_map(|c| {
                let mut vector = point([5.0, 6.0, 5.0], 0.0, f64::from(c));
                vector[3] = None;
                vector[4..7].copy_from_slice(&[Some(3.0), Some(0.0), Some(4.0)]);
                [point([5.0, 4.0, 5.0], 0.25, f64::from(c)), vector]
            })
            .collect()
    }

    /// All the fields of a job as text. The mesh maps have no fixed order.
    fn text_of(job: &Job) -> String {
        let mut job = job.clone();
        let mesh = job.mesh.take().map(|m| {
            let digest = m.extra.search.digest(&m.support);
            let nodes = m.support.nodes().to_vec();
            format!("{nodes:?} {:?} {digest:?}", m.weights)
        });
        format!("{job:?} {mesh:?}")
    }

    #[test]
    fn the_new_model_makes_distance_jobs() {
        for method in ["FDI", "PLI", "P2"] {
            let settings = json!({"interpolatortype": method, "cpw": 3.0});
            let new = jobs_of(settings.clone(), false, &job_data());
            let old = jobs_of(settings, true, &job_data());
            assert_eq!(text_of(&new.jobs[0]), text_of(&old.jobs[0]), "{method}");
            assert!(new.warnings.is_empty(), "{:?}", new.warnings);
            let g = &new.geometry;
            for (c, normal, rate) in [(1, g.slip, 0.25), (2, g.strike, 0.125)] {
                let job = &new.jobs[c];
                let d = job.distance.as_ref().expect("a distance");
                assert_eq!(
                    d.reference,
                    Reference::FaultMember {
                        fault: 0,
                        coordinate: 0
                    }
                );
                assert_eq!((d.coordinate, d.rate, d.start_weight), (c, rate, 3.0));
                assert_eq!((d.start_point, d.start_normal), (g.center, Some(normal)));
                assert_eq!((d.slip, d.fit_offset), (Some(g.slip), false));
                assert_eq!(d.heading, fault_heading(g));
                assert!(job.orthogonal.is_empty() && job.equality.is_empty());
                // Only the value row of the recipe: no vector row, no geometry row.
                assert_eq!(job.data.value.values.len(), 5);
                assert!(job.data.normal.values.is_empty());
                assert!(job.data.gradient.values.is_empty());
                // The support does not change.
                if method == "FDI" {
                    let grid = format!("{:?}", old.jobs[c].grid);
                    assert_eq!(format!("{:?}", d.grid), grid);
                    assert_eq!(format!("{:?}", job.grid), grid);
                    assert_eq!(job.inputs.regularisation[0], 0.1);
                } else {
                    let [a, b] = [job, &old.jobs[c]].map(|j| j.mesh.as_ref().expect("a mesh"));
                    assert_eq!(a.support.nodes(), b.support.nodes());
                    assert_eq!(a.weights.cgw, 0.1);
                }
            }
        }
    }

    #[test]
    fn the_old_model_has_no_distance() {
        let old = jobs_of(json!({}), true, &job_data());
        assert!(old.jobs.iter().all(|j| j.distance.is_none()));
        assert!(!old.jobs[1].orthogonal.is_empty() && !old.jobs[1].data.normal.values.is_empty());
    }

    #[test]
    fn a_distance_job_needs_no_data_and_keeps_the_regularisation_of_the_recipe() {
        let settings = json!({"regularisation": [2.0, 3.0, 4.0], "w1": 1.0, "step": 5});
        let new = jobs_of(settings, false, &[point([5.0, 5.0, 5.0], 0.0, 0.0)]);
        for (c, regularisation) in [(1, 3.0), (2, 4.0)] {
            assert!(new.jobs[c].data.value.values.is_empty());
            assert_eq!(new.jobs[c].inputs.regularisation[0], regularisation);
        }
        assert_eq!(new.warnings.len(), 1, "{:?}", new.warnings);
        assert!(new.warnings[0].contains("w1, step"), "{:?}", new.warnings);
    }

    #[test]
    fn a_slip_given_only_as_gradients_gives_a_warning() {
        let gradient = |coord: f64| {
            let mut row = point([5.0, 6.0, 5.0], 0.0, coord);
            row[3] = None;
            row[7..10].copy_from_slice(&[Some(0.0), Some(0.0), Some(1.0)]);
            row
        };
        let value = point([5.0, 5.0, 5.0], 0.0, 0.0);
        let mut normal = gradient(1.0);
        normal[4..7].copy_from_slice(&[Some(0.0), Some(0.0), Some(1.0)]);
        normal[7..10].copy_from_slice(&[None; 3]);
        // `jobs_of` gives a slip vector, so remove it.
        let none = json!({"fault_slip_vector": null});
        let slip = json!({"fault_slip_vector": [0.0, 0.0, 1.0]});
        for (settings, scalar, rows, count) in [
            (none.clone(), false, vec![value, gradient(1.0)], 1),
            (none.clone(), true, vec![value, gradient(1.0)], 0),
            (none.clone(), false, vec![value, gradient(1.0), normal], 0),
            (none.clone(), false, vec![value, gradient(2.0)], 0),
            (slip, false, vec![value, gradient(1.0)], 0),
        ] {
            let out = jobs_of(settings, scalar, &rows).warnings;
            let found = out.iter().filter(|w| w.contains("default slip")).count();
            assert_eq!(found, count, "{out:?}");
        }
    }

    #[test]
    fn a_fault_with_no_axes_takes_the_rate_from_its_vector_rows() {
        let mut recipe = recipe_of(
            &job_data()[..4],
            json!({"fault_normal_vector": [1.0, 0.0, 0.0], "nelements": 500.0}),
            json!([]),
        );
        recipe["model"]["bounding_box"]["nsteps"] = json!([5, 5, 5]);
        let def = definition(&recipe, None);
        let (ins, _) = fault_instructions(&def, "f", 0, None, &HashMap::new()).expect("jobs");
        assert!(ins.geometry.major_axis.is_none());
        let rate = |c: usize| ins.jobs[c].distance.as_ref().expect("a distance").rate;
        // The vector of coordinate 1 has the length 5. Coordinate 2 has no vector row.
        assert_eq!((rate(1), rate(2)), (5.0, 1.0));
    }
}
