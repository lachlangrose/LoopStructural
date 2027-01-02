//! Native build of model features: the job types and the build entry point.

use crate::fault::{Fault, GridField, Profile, Region};
use crate::frame_check::{FrameCheck, NodeFlag, flag_nodes, trace_data};
use crate::frame_direction::{Distance, DistanceRows, FrameDirection, distance_rows};
use crate::mesh::field::{FieldEval, SupportField, TetraField};
use crate::model::constraints::{
    GradientCache, fold_constraints, orthogonal_rows_cached, splay_constraint,
};
use crate::model::fold::FoldSpec;
use crate::model::mesh_extra::MeshExtra;
use crate::model::restore_data::restore_data;
use crate::model::{Feature, ModelSnapshot};
use crate::timer::Timer;
use loop_common_core::error::CoreError;
use loop_common_core::evaluate::VectorEvaluator;
use loop_common_core::factory::{MethodFactory, SupportSpec};
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::interpolator::{Interpolator, SettingValue, setting};
use loop_common_core::mesh::{Order, TetraSupport};
use loop_common_core::observation::Observation;
use loop_common_core::report::{DroppedCount, SolveReport};
use loop_common_core::support_constraint::SupportConstraint;
use loop_common_core::transform::RigidTransform;
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

/// The name of the method that builds a structured-grid job.
const GRID_METHOD: &str = "fdi";

/// What a job builds.
#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    /// A model feature (`ModelSnapshot.features` index).
    Feature(usize),
    /// One frame coordinate (0, 1 or 2) of a fault (chain index).
    FaultMember { fault: usize, coordinate: usize },
}

/// A table of constraint rows: `cols` values for each row, row-major.
#[derive(Debug, Clone, Default)]
pub struct Table {
    pub cols: usize,
    pub values: Vec<f64>,
}

/// The constraint data of one feature, in the local frame of its grid, not restored.
#[derive(Debug, Clone, Default)]
pub struct Data {
    /// x y z v w
    pub value: Table,
    /// x y z vx vy vz w
    pub gradient: Table,
    /// x y z vx vy vz w
    pub normal: Table,
    /// x y z vx vy vz w
    pub tangent: Table,
    /// x y z id w
    pub interface: Table,
    /// x y z lower upper
    pub inequality: Table,
    /// x y z id
    pub inequality_pairs: Table,
}

/// Rows of one family and their core weights (from `_native.problem_inputs`).
#[derive(Debug, Clone, Default)]
pub struct Rows {
    pub rows: Vec<usize>,
    pub weights: Vec<f64>,
}

/// Pair-bound rows: row indices into `inequality_pairs`.
#[derive(Debug, Clone, Default)]
pub struct Pairs {
    pub a: Vec<usize>,
    pub b: Vec<usize>,
    pub lower: Vec<f64>,
    pub upper: Vec<f64>,
    pub weights: Vec<f64>,
}

/// The solver inputs of one feature.
#[derive(Debug, Clone)]
pub struct Inputs {
    pub value: Rows,
    pub gradient: Rows,
    pub normal: Rows,
    pub tangent: Rows,
    /// Interface rows and the one weight; None: no interface rows.
    pub interface: Option<(Vec<usize>, f64)>,
    pub value_bound: Rows,
    pub pair_bound: Pairs,
    /// Weights of the regulariser: dxx, dyy, dzz, dxy, dxz, dyz.
    pub regularisation: [f64; 6],
    /// Weights of the border regulariser: dx, dy, dz.
    pub border: [f64; 3],
    /// Node directions (3 values for each node, local frame) and weight.
    pub directional: Vec<(Vec<f64>, f64)>,
    pub ridge_factor: Option<f64>,
    /// Settings of the method (name and value), set in this order.
    pub settings: Vec<(String, SettingValue)>,
}

/// A field that a job reads: a fault member or a model feature.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Reference {
    Feature(usize),
    FaultMember {
        fault: usize,
        coordinate: usize,
    },
    /// A fixed vector in world coordinates. It is the gradient at each point.
    Direction([f64; 3]),
}

/// Tangent rows orthogonal to the gradient of another field (frames).
#[derive(Debug, Clone)]
pub struct Orthogonal {
    pub reference: Reference,
    /// Sample points (element barycentres, local frame), 3 values each.
    pub points: Vec<f64>,
    pub weight: f64,
    /// Element scale of the gradient.
    pub scale: f64,
}

/// Splay rows: values of the host fault at grid nodes (default splay region).
#[derive(Debug, Clone)]
pub struct Equality {
    pub host: usize,
    /// The name of the main fault, for the warning of a splay with no region.
    pub host_name: String,
    pub scale: f64,
    pub weight: f64,
    /// World points of the value-0 rows of coordinate 0 of the splay fault.
    pub surface_points: Vec<[f64; 3]>,
}

/// One feature to build.
#[derive(Debug, Clone)]
pub struct Job {
    pub target: Target,
    pub name: String,
    /// The grid of the job, in the local frame.
    pub grid: StructuredGrid3D,
    /// The local frame of the grid (007). `None`: the local frame is the world frame.
    pub frame: Option<RigidTransform>,
    /// Faults that restore the points, in restore order.
    pub order: Vec<usize>,
    /// Faults that rotate the vectors, one by one.
    pub vector_order: Vec<usize>,
    pub data: Data,
    pub inputs: Inputs,
    pub orthogonal: Vec<Orthogonal>,
    pub equality: Vec<Equality>,
    /// Start from the previous field when the grid did not change.
    pub warm_start: bool,
    /// For `Target::Feature`: the feature without its field.
    pub feature: Option<FeatureShell>,
    /// None: a structured-grid job. Some: a mesh job.
    pub mesh: Option<MeshJob>,
    /// True: `data` is already restored (fold jobs).
    pub data_restored: bool,
    /// Solve a frame coordinate as a distance (spec 035). `None`: a scalar field.
    pub distance: Option<Distance>,
}

/// A job on a tetrahedral mesh. `Job.frame` holds the local frame of the mesh.
#[derive(Debug, Clone)]
pub struct MeshJob {
    pub support: Arc<TetraSupport>,
    /// The recipe data that the mesh does not hold (search, faces).
    pub extra: MeshExtra,
    pub weights: MeshWeights,
    pub fold: Option<FoldJob>,
}

/// Interpolation weights of a P1 or P2 interpolator.
#[derive(Debug, Clone)]
pub struct MeshWeights {
    pub cgw: f64,
    pub cpw: f64,
    pub npw: f64,
    pub gpw: f64,
    pub tpw: f64,
    /// P2 only: the steepness weight.
    pub steepness: f64,
    /// P2 only: quadrature points of the edge jumps (None: support default).
    pub quadrature_points: Option<usize>,
}

/// How to treat a fold normalisation that disagrees with the data.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Alignment {
    None,
    Warn,
    Correct,
}

/// The sample points of the P2 fold rows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SampleRule {
    Centroid,
    Gauss4,
}

/// The fold weights. None: the family is not added.
#[derive(Debug, Clone)]
pub struct FoldWeights {
    pub orientation: Option<f64>,
    pub axis: Option<f64>,
    pub normalisation: Option<f64>,
    pub norm: f64,
    /// P1 only (`fold_regularisation`).
    pub regularisation: Option<[f64; 3]>,
    pub alignment: Alignment,
    /// P2 only.
    pub sample_rule: SampleRule,
}

/// The fold of a mesh job and its weights.
#[derive(Debug, Clone)]
pub struct FoldJob {
    pub geometry: FoldSpec,
    pub weights: FoldWeights,
}

impl MeshJob {
    /// Check that the job has what its rows need. Return the key name on error.
    pub fn check(&self) -> Result<(), String> {
        let faces = self.extra.faces.as_ref();
        if faces.is_none() && self.weights.cgw > 0.0 {
            return Err("mesh.weights.cgw needs mesh.support.faces".into());
        }
        let reg = self.fold.as_ref().and_then(|f| f.weights.regularisation);
        if faces.is_none() && reg.is_some_and(|r| r.iter().any(|&w| w > 0.0)) {
            return Err("mesh.fold.weights.regularisation needs mesh.support.faces".into());
        }
        if self.support.order() == Order::P2
            && self.weights.cgw > 0.0
            && faces.is_some_and(|f| f.quadrature.is_none())
        {
            return Err("mesh.weights.cgw needs mesh.support.faces.quadrature".into());
        }
        Ok(())
    }
}

/// The parts of a `Feature` that are not the field.
#[derive(Debug, Clone)]
pub struct FeatureShell {
    pub order: Vec<usize>,
    pub regions: Vec<Region>,
}

/// The parts of a fault that are not the frame.
#[derive(Debug, Clone)]
pub struct FaultShell {
    pub index: usize,
    pub cutters: Vec<usize>,
    pub regions: [Vec<Region>; 3],
    pub profile: Profile,
    pub displacement: f64,
    pub steps: usize,
}

/// The result of one job.
#[derive(Debug, Clone)]
pub struct BuildReport {
    pub target: Target,
    pub name: String,
    pub converged: bool,
    pub iterations: usize,
    pub residual: f64,
    /// The largest violation of a bound of the solve.
    pub max_violation: f64,
    /// The peak memory of the solve in bytes, as the method reports it.
    pub peak_bytes: u64,
    pub warm_start: bool,
    pub seconds: f64,
    pub warnings: Vec<String>,
    /// Rows left out: ("orthogonal", n), ("equality", n) or ("interface", n).
    pub excluded: Vec<(String, usize)>,
    /// The restored data, same tables and rows as `Job.data`.
    pub data: Data,
    /// The node values that the snapshot holds for this target.
    pub values: Vec<f64>,
    /// The frame check of a distance job (spec 035).
    pub frame_check: Option<FrameCheck>,
}

impl From<BuildReport> for SolveReport {
    fn from(r: BuildReport) -> Self {
        SolveReport {
            converged: r.converged,
            iterations: r.iterations,
            residual: r.residual,
            max_violation: r.max_violation,
            peak_bytes: r.peak_bytes,
            warnings: r.warnings,
            dropped: r
                .excluded
                .into_iter()
                .map(|(constraint, count)| DroppedCount { constraint, count })
                .collect(),
        }
    }
}

/// An error of a build. The snapshot does not change.
#[derive(Debug, Clone)]
pub enum NativeBuildError {
    /// A dependency cycle; the job names.
    Cycle(Vec<String>),
    /// A bad job; the job name and the reason.
    Invalid { job: String, reason: String },
    /// A solver error (`CoreError` as text) for the named job.
    Solve { job: String, reason: String },
}

/// Take `n` columns from column `start` of the given rows of a table.
fn gather(t: &Table, rows: &[usize], start: usize, n: usize) -> Result<Vec<f64>, String> {
    let mut out = Vec::with_capacity(rows.len() * n);
    for &r in rows {
        let a = r * t.cols + start;
        match t.values.get(a..a + n) {
            Some(v) if start + n <= t.cols => out.extend_from_slice(v),
            _ => return Err(format!("row {r} is not in a table of {} columns", t.cols)),
        }
    }
    Ok(out)
}

/// The warning for a splay with no overlap region.
///
/// The name of the splay is the name of the job without the suffix `__0`.
fn no_splay_region(job: &Job, e: &Equality) -> String {
    let splay = job.name.strip_suffix("__0").unwrap_or(&job.name);
    format!(
        "Not adding splay, cannot identify splay overlap region for {splay} and {}",
        e.host_name
    )
}

/// Compare the grid and the local frame of a field with the grid and the frame of a job.
fn same_grid(f: &GridField, g: &StructuredGrid3D, frame: &Option<RigidTransform>) -> bool {
    f.grid.origin == g.origin
        && f.grid.nsteps == g.nsteps
        && f.grid.step_vector == g.step_vector
        && f.frame == *frame
}

/// Set the regulariser weights, the ridge factor and the settings of a method.
fn apply_settings(method: &mut dyn Interpolator, inp: &Inputs) -> Result<(), CoreError> {
    const REGULARISATION: [&str; 6] = [
        "regularisation_dxx",
        "regularisation_dyy",
        "regularisation_dzz",
        "regularisation_dxy",
        "regularisation_dxz",
        "regularisation_dyz",
    ];
    const BORDER: [&str; 3] = ["border_dx", "border_dy", "border_dz"];
    for (name, w) in REGULARISATION.iter().zip(inp.regularisation) {
        method.set_setting(name, SettingValue::Float(w))?;
    }
    for (name, w) in BORDER.iter().zip(inp.border) {
        method.set_setting(name, SettingValue::Float(w))?;
    }
    if let Some(r) = inp.ridge_factor {
        method.set_setting(setting::RIDGE_FACTOR, SettingValue::Float(r))?;
    }
    for (name, value) in &inp.settings {
        method.set_setting(name, value.clone())?;
    }
    Ok(())
}

/// Node directions from the local frame, as a `VectorEvaluator` in world vectors.
///
/// The method calls it at all of its nodes in node order: the vector of the point `i` is the
/// direction `i`. The method turns each world vector back to the local frame.
struct NodeDirections {
    /// 3 values for each node, local frame.
    local: Vec<f64>,
    frame: Option<RigidTransform>,
}

impl VectorEvaluator for NodeDirections {
    fn vectors(&self, _points: &[f64]) -> Vec<f64> {
        let mut out = self.local.clone();
        if let Some(f) = self.frame {
            for v in out.as_chunks_mut::<3>().0 {
                *v = f.vector_to_world(*v);
            }
        }
        out
    }
}

/// The rows of a data table whose weight is the last of `min` columns, and their weights
/// times `factor`. A row with a weight of 0 (or not finite) is left out. A smaller table has
/// no rows.
fn weighted_rows(t: &Table, min: usize, factor: f64) -> (Vec<&[f64]>, Vec<f64>) {
    if t.cols < min {
        return (vec![], vec![]);
    }
    t.values
        .chunks_exact(t.cols)
        .filter_map(|r| {
            // The rows are squared, so the sign of a weight has no effect.
            let w = (factor * r[min - 1]).abs();
            (w > 0.0 && w.is_finite()).then_some((r, w))
        })
        .unzip()
}

/// The observations of a mesh job, from the restored data (local frame). The weights of the
/// job multiply the weights of the points.
fn mesh_observations(data: &Data, w: &MeshWeights) -> Vec<Observation> {
    let columns = |rows: &[&[f64]], a: usize| -> Vec<f64> {
        rows.iter().flat_map(|r| &r[a..a + 3]).copied().collect()
    };
    let mut out = Vec::new();
    let (rows, weights) = weighted_rows(&data.gradient, 7, w.gpw);
    if !rows.is_empty() {
        out.push(Observation::Gradient {
            points: columns(&rows, 0),
            vectors: columns(&rows, 3),
            weights,
        });
    }
    let (rows, weights) = weighted_rows(&data.normal, 7, w.npw);
    if !rows.is_empty() {
        out.push(Observation::Normal {
            points: columns(&rows, 0),
            vectors: columns(&rows, 3),
            weights,
        });
    }
    let (rows, weights) = weighted_rows(&data.value, 5, w.cpw);
    if !rows.is_empty() {
        out.push(Observation::Value {
            points: columns(&rows, 0),
            values: rows.iter().map(|r| r[3]).collect(),
            weights,
        });
    }
    let (rows, weights) = weighted_rows(&data.tangent, 7, w.tpw);
    if !rows.is_empty() {
        out.push(Observation::Tangent {
            points: columns(&rows, 0),
            vectors: columns(&rows, 3),
            weights,
            element_weighted: false,
        });
    }
    out
}

/// True for a solver setting that the mesh methods do not have and that cannot change the
/// result of a mesh job: it has no bound rows and no memory budget.
fn unused_by_mesh(name: &str, value: &SettingValue) -> bool {
    match name {
        setting::PRECISION => matches!(value, SettingValue::Text(t) if t == "f64"),
        "budget_bytes" | "rho" | "inner_max_iter" | "inner_tol" | "admm_abs_tol"
        | "admm_rel_tol" => true,
        _ => false,
    }
}

/// Solve one mesh job. `extra` are more observations (the rows of the orthogonal entries),
/// added after the data. Return the node values and the report.
fn solve_mesh(
    factory: &dyn MethodFactory,
    job: &Job,
    mesh: &MeshJob,
    data: &Data,
    constraints: Vec<SupportConstraint>,
    extra: Vec<Observation>,
    x0: Option<&[f64]>,
) -> Result<(Vec<f64>, SolveReport), CoreError> {
    let order = mesh.support.order();
    let method_name = match order {
        Order::P1 => "pli",
        Order::P2 => "p2",
    };
    let support = SupportSpec::TetraWith {
        mesh: mesh.support.clone(),
        overrides: mesh.extra.overrides(),
    };
    let mut method = factory.create(method_name, &support)?;
    let w = &mesh.weights;
    let cgw = if w.cgw > 0.0 { w.cgw } else { 0.0 };
    method.set_setting(setting::REGULARISATION, SettingValue::Float(cgw))?;
    if order == Order::P2 {
        method.set_setting("steepness_weight", SettingValue::Float(w.steepness))?;
        // A distance has one sample rule (D5 step 5).
        let fold = mesh.fold.as_ref().map(|f| f.weights.sample_rule);
        if let Some(rule) = job.distance.as_ref().map(|_| SampleRule::Gauss4).or(fold) {
            let rule = match rule {
                SampleRule::Centroid => "centroid",
                SampleRule::Gauss4 => "gauss4",
            };
            method.set_setting("sample_rule", SettingValue::Text(rule.into()))?;
        }
    }
    if let Some(r) = job.inputs.ridge_factor {
        method.set_setting(setting::RIDGE_FACTOR, SettingValue::Float(r))?;
    }
    // A P1 fault member stops at `10 * nodes` iterations: the SC-002 limit of spec 029. The
    // settings of the job can replace it.
    if matches!(job.target, Target::FaultMember { .. }) && order == Order::P1 {
        let n = 10 * mesh.support.nodes().len() as i64;
        method.set_setting(setting::MAX_ITER, SettingValue::Int(n))?;
    }
    for (name, value) in &job.inputs.settings {
        if !unused_by_mesh(name, value) {
            method.set_setting(name, value.clone())?;
        }
    }
    for o in mesh_observations(data, w) {
        method.add_observation(o)?;
    }
    for o in extra {
        method.add_observation(o)?;
    }
    for c in constraints {
        method.add_support_constraint(c)?;
    }
    if let Some(x0) = x0 {
        method.set_start(x0)?;
    }
    let report = method.solve()?;
    Ok((method.values().to_vec(), report))
}

/// Prepare the distance `d` of `job`: the rows, the frame check and, with `fit_offset`, the
/// restored `data` without the median offset of the value rows, also in the bounds of the
/// inequality rows. `value_rows` are the value rows that the solver uses.
fn prepare_distance(
    work: &ModelSnapshot,
    frames: &HashMap<usize, [Option<SupportField>; 3]>,
    job: &Job,
    d: &Distance,
    data: &mut Data,
    value_rows: &[usize],
) -> Result<(DistanceRows, FrameCheck), String> {
    let own = match job.target {
        Target::FaultMember { fault, .. } => Some(fault),
        Target::Feature(_) => None,
    };
    let f0 = match d.reference {
        Reference::Feature(i) => work
            .features
            .get(i)
            .and_then(Option::as_ref)
            .map(|f| &f.field),
        // The own fault is not installed yet.
        Reference::FaultMember { fault, coordinate } if own == Some(fault) => frames
            .get(&fault)
            .and_then(|m| m.get(coordinate))
            .and_then(Option::as_ref),
        Reference::FaultMember { fault, coordinate } => work
            .chain
            .faults
            .get(fault)
            .and_then(|f| f.frame.get(coordinate)),
        Reference::Direction(_) => None,
    }
    .ok_or("the distance reference is not a field")?;
    let rows = distance_rows(work, job, d, f0)?;
    let t = |p: [f64; 3]| {
        let world = job.frame.map_or(p, |f| f.to_world(p));
        let t = rows.direction.direction(d.coordinate, f0.gradient(world));
        job.frame.map_or(t, |f| f.vector_to_local(t))
    };
    let trace = |data: &Data| -> Result<_, String> {
        let values = gather(&data.value, value_rows, 0, 4)?;
        let (point, normal) = (rows.start_point, rows.start_normal);
        let values = values.as_chunks::<4>().0;
        Ok(trace_data(&d.grid, &t, point, normal, values, d.rate))
    };
    let mut checked = trace(data)?;
    let mut data_offset = 0.0;
    if d.fit_offset {
        let mut differences: Vec<f64> = checked
            .iter()
            .filter_map(|c| c.difference.filter(|x| x.is_finite()))
            .collect();
        differences.sort_by(f64::total_cmp);
        let n = differences.len();
        if n > 0 {
            data_offset = 0.5 * (differences[(n - 1) / 2] + differences[n / 2]);
            let cols = data.value.cols;
            for row in data.value.values.chunks_exact_mut(cols) {
                row[3] -= data_offset;
            }
            // The bounds `l` and `u` have the same origin. An infinite or NaN bound stays.
            let cols = data.inequality.cols.max(1); // An empty table can have 0 columns.
            for row in data.inequality.values.chunks_exact_mut(cols) {
                row[3] -= data_offset;
                row[4] -= data_offset;
            }
            // The differences and their order change with the values.
            checked = trace(data)?;
        }
    }
    // From the index in `value_rows` to the row of the table. The report gives the input
    // datum: `job.data` has the rows of `data` before the restore and the offset.
    let cols = job.data.value.cols;
    for c in &mut checked {
        c.row = value_rows[c.row];
        let input = &job.data.value.values[c.row * cols..][..4];
        let p = [input[0], input[1], input[2]];
        c.point = job.frame.map_or(p, |f| f.to_world(p));
        c.value = input[3];
        c.path_value = c.path_value.map(|v| v + data_offset);
        c.partner = c.partner.map(|p| value_rows[p]);
    }
    let frame = job.name.rsplit_once("__").map_or(&*job.name, |(n, _)| n);
    let mut flags = flag_nodes(&d.grid, &t, rows.start_point, rows.start_normal);
    // The grid has a buffer, so the report uses only the nodes in the model box.
    let in_box = |i| {
        let ijk: [usize; 3] = d.grid.node_ijk(i).into();
        let p = std::array::from_fn(|a| d.grid.origin[a] + ijk[a] as f64 * d.grid.step_vector[a]);
        work.bounds.contains(job.frame.map_or(p, |f| f.to_world(p)))
    };
    let inside: Vec<NodeFlag> = (0..flags.len())
        .filter(|&i| in_box(i))
        .map(|i| flags[i])
        .collect();
    // No node in the box: use all nodes.
    if !inside.is_empty() {
        flags = inside;
    }
    let count = |flag| flags.iter().filter(|&&f| f == flag).count();
    let check = FrameCheck {
        frame: frame.to_string(),
        coordinate: d.coordinate,
        nodes: flags.len(),
        unconnected: count(NodeFlag::Unconnected),
        closed: count(NodeFlag::Closed),
        undefined: count(NodeFlag::Undefined),
        data_offset,
        data: checked,
        flags,
    };
    Ok((rows, check))
}

/// The value-0 rows of a distance at its start points.
fn start_observation(start: &[f64], weight: f64) -> Observation {
    let n = start.len() / 3;
    Observation::Value {
        points: start.to_vec(),
        values: vec![0.0; n],
        weights: vec![weight; n],
    }
}

/// Subtract the value at the start point from all node values of `field`, so the distance is
/// 0 there. If the start point is not in the support, use the mean at the start points.
fn zero_at_start(
    field: &SupportField,
    frame: &Option<RigidTransform>,
    point: [f64; 3],
    start: &[f64],
    values: &mut [f64],
) -> Result<(), String> {
    let at = |p| field.value(frame.map_or(p, |f| f.to_world(p)));
    let mut shift = at(point);
    if !shift.is_finite() {
        let finite: Vec<f64> = start
            .as_chunks::<3>()
            .0
            .iter()
            .map(|&p| at(p))
            .filter(|v| v.is_finite())
            .collect();
        shift = finite.iter().sum::<f64>() / finite.len() as f64;
    }
    if !shift.is_finite() {
        return Err("the start surface does not cross the support".into());
    }
    for v in values {
        *v -= shift;
    }
    Ok(())
}

/// The jobs that job `j` reads (indices into `jobs`).
fn dependencies(jobs: &[Job], j: usize) -> BTreeSet<usize> {
    let job = &jobs[j];
    let mut wanted = Vec::new();
    for &f in job.order.iter().chain(&job.vector_order) {
        wanted.extend((0..3).map(|c| Target::FaultMember {
            fault: f,
            coordinate: c,
        }));
    }
    for e in &job.equality {
        wanted.extend((0..3).map(|c| Target::FaultMember {
            fault: e.host,
            coordinate: c,
        }));
    }
    let own = match job.target {
        Target::FaultMember { fault, .. } => Some(fault),
        _ => None,
    };
    // A fold job reads the fields of its frame.
    if let Some(f) = job.mesh.as_ref().and_then(|m| m.fold.as_ref()) {
        for r in &f.geometry.frame {
            if let Reference::Feature(i) = r {
                wanted.push(Target::Feature(*i));
            }
        }
    }
    let distance = job.distance.iter().map(|d| d.reference);
    for reference in job.orthogonal.iter().map(|o| o.reference).chain(distance) {
        match reference {
            Reference::Feature(i) => wanted.push(Target::Feature(i)),
            // A direction has no dependency.
            Reference::Direction(_) => {}
            // Another fault is read from the work copy, which has it only when all 3
            // members are built. The own fault is not installed yet: wait for the member only.
            Reference::FaultMember { fault, .. } if Some(fault) != own => {
                wanted.extend((0..3).map(|c| Target::FaultMember {
                    fault,
                    coordinate: c,
                }));
            }
            Reference::FaultMember { fault, coordinate } => {
                wanted.push(Target::FaultMember { fault, coordinate })
            }
        }
    }
    (0..jobs.len())
        .filter(|&k| wanted.contains(&jobs[k].target))
        .collect()
}

/// Put one solved member in `frames`. When the 3 members exist, install the fault in
/// `work.chain` with its shell.
fn install_member(
    work: &mut ModelSnapshot,
    frames: &mut HashMap<usize, [Option<SupportField>; 3]>,
    faults: &[FaultShell],
    directions: &HashMap<usize, FrameDirection>,
    fault: usize,
    coordinate: usize,
    field: SupportField,
) -> Result<(), NativeBuildError> {
    let invalid = |reason: &str| NativeBuildError::Invalid {
        job: String::new(),
        reason: reason.into(),
    };
    let slot = frames.entry(fault).or_default();
    slot[coordinate] = Some(field);
    if !slot.iter().all(Option::is_some) {
        return Ok(());
    }
    let [a, b, c] = frames.remove(&fault).unwrap_or_default();
    let s = faults
        .iter()
        .find(|s| s.index == fault)
        .ok_or_else(|| invalid("no fault shell"))?;
    let (Some(a), Some(b), Some(c)) = (a, b, c) else {
        return Err(invalid("a frame member is missing"));
    };
    let new = Arc::new(Fault {
        frame: [a, b, c],
        cutters: s.cutters.clone(),
        regions: s.regions.clone(),
        profile: s.profile.clone(),
        displacement: s.displacement,
        steps: s.steps,
        direction: directions.get(&fault).copied(),
    });
    // A fault with a higher index may be done first: fill the gap with this fault; the
    // later fault replaces it.
    while work.chain.faults.len() <= fault {
        work.chain.faults.push(new.clone());
    }
    work.chain.faults[fault] = new;
    Ok(())
}

impl ModelSnapshot {
    /// Check the jobs and the fault shells against this model (D6 step 1).
    fn check_jobs(&self, jobs: &[Job], faults: &[FaultShell]) -> Result<(), NativeBuildError> {
        let invalid = |job: &str, reason: String| NativeBuildError::Invalid {
            job: job.to_string(),
            reason,
        };
        let n_old = self.chain.faults.len();
        let new: BTreeSet<usize> = faults
            .iter()
            .map(|s| s.index)
            .filter(|&i| i >= n_old)
            .collect();
        let mut indices: Vec<usize> = faults.iter().map(|s| s.index).collect();
        indices.sort_unstable();
        indices.dedup();
        if indices.len() != faults.len() || !new.iter().copied().eq(n_old..n_old + new.len()) {
            return Err(invalid("", "the fault shell indices are not valid".into()));
        }
        let fault_ok = |f: usize| f < n_old || new.contains(&f);
        // New features extend the feature list contiguously.
        let nf_old = self.features.len();
        let new_features: BTreeSet<usize> = jobs
            .iter()
            .filter_map(|j| match j.target {
                Target::Feature(i) if i >= nf_old => Some(i),
                _ => None,
            })
            .collect();
        if !new_features
            .iter()
            .copied()
            .eq(nf_old..nf_old + new_features.len())
        {
            return Err(invalid(
                "",
                "the new feature indices are not contiguous".into(),
            ));
        }
        let nf_all = nf_old + new_features.len();
        for (a, job) in jobs.iter().enumerate() {
            if jobs[..a].iter().any(|o| o.target == job.target) {
                return Err(invalid(&job.name, "the target is built twice".into()));
            }
            match job.target {
                Target::Feature(_) if job.feature.is_none() => {
                    return Err(invalid(&job.name, "a feature job needs a feature".into()));
                }
                Target::FaultMember { fault, coordinate }
                    if coordinate > 2 || !faults.iter().any(|s| s.index == fault) =>
                {
                    return Err(invalid(&job.name, "the fault member has no shell".into()));
                }
                _ => {}
            }
            if let Some(m) = &job.mesh {
                m.check().map_err(|e| invalid(&job.name, e))?;
                self.check_fold_frame(m, |i| jobs.iter().any(|o| o.target == Target::Feature(i)))
                    .map_err(|e| invalid(&job.name, e))?;
            }
            let bad_fault = job
                .order
                .iter()
                .chain(&job.vector_order)
                .chain(job.equality.iter().map(|e| &e.host))
                .find(|&&f| !fault_ok(f));
            if let Some(f) = bad_fault {
                return Err(invalid(&job.name, format!("fault {f} does not exist")));
            }
            let distance = job.distance.iter().map(|d| d.reference);
            for reference in job.orthogonal.iter().map(|o| o.reference).chain(distance) {
                let ok = match reference {
                    Reference::Feature(i) => i < nf_all,
                    Reference::Direction(_) => true,
                    Reference::FaultMember { fault, coordinate } => {
                        fault_ok(fault) && coordinate < 3
                    }
                };
                if !ok {
                    return Err(invalid(&job.name, "the reference does not exist".into()));
                }
            }
        }
        for s in faults {
            let members: Vec<&Job> = jobs
                .iter()
                .filter(
                    |j| matches!(j.target, Target::FaultMember { fault, .. } if fault == s.index),
                )
                .collect();
            let n = members.len();
            if n != 3 {
                return Err(invalid(
                    "",
                    format!("fault {} needs 3 jobs, has {n}", s.index),
                ));
            }
            // The 3 jobs are all grid jobs or all mesh jobs, and the mesh jobs share one support.
            let first = members[0].mesh.as_ref();
            let same = members.iter().all(|j| match (first, j.mesh.as_ref()) {
                (None, None) => true,
                (Some(a), Some(b)) => Arc::ptr_eq(&a.support, &b.support),
                _ => false,
            });
            if !same {
                return Err(invalid(
                    "",
                    format!("the 3 coordinates of fault {} need one support", s.index),
                ));
            }
        }
        Ok(())
    }

    /// Check that each feature of the fold frame is in the model or built by `in_batch`.
    pub fn check_fold_frame(
        &self,
        mesh: &MeshJob,
        in_batch: impl Fn(usize) -> bool,
    ) -> Result<(), String> {
        let Some(f) = &mesh.fold else { return Ok(()) };
        for r in &f.geometry.frame {
            if let Reference::Feature(i) = *r
                && !(matches!(self.features.get(i), Some(Some(_))) || in_batch(i))
            {
                return Err(format!("mesh.fold.frame: feature {i} does not exist"));
            }
        }
        Ok(())
    }

    /// Build one mesh job on the work copy with the method "pli" or "p2" of `factory`.
    ///
    /// `frames` holds the members of the faults in progress, and `cutters` the cutters of the
    /// own fault. `cache` holds the restored points of the orthogonal entries. Also return
    /// the direction of a distance job.
    #[allow(clippy::too_many_arguments)]
    fn build_mesh_job(
        &self,
        work: &mut ModelSnapshot,
        job: &Job,
        mesh: &MeshJob,
        threads: usize,
        factory: &dyn MethodFactory,
        frames: &HashMap<usize, [Option<SupportField>; 3]>,
        cutters: Option<&[usize]>,
        cache: &mut GradientCache,
    ) -> Result<(BuildReport, Option<FrameDirection>), NativeBuildError> {
        let invalid = |reason: &str| NativeBuildError::Invalid {
            job: job.name.clone(),
            reason: reason.into(),
        };
        let start = Timer::start();
        // A feature job needs its shell. A fault member is installed by the caller.
        let feature = match job.target {
            Target::Feature(i) => Some((
                i,
                job.feature.as_ref().ok_or_else(|| invalid("no feature"))?,
            )),
            Target::FaultMember { .. } => None,
        };
        let mut data = if job.data_restored {
            job.data.clone()
        } else {
            restore_data(
                &work.chain,
                &job.frame,
                &job.order,
                &job.vector_order,
                &job.data,
                threads,
            )
        };
        let own = match job.target {
            Target::FaultMember { fault, .. } => frames.get(&fault).zip(cutters),
            Target::Feature(_) => None,
        };
        let mut distance = match &job.distance {
            Some(d) => {
                // The rows that `mesh_observations` keeps.
                let used = |r: &[f64]| {
                    let w = mesh.weights.cpw * r[4];
                    w != 0.0 && w.is_finite()
                };
                let cols = data.value.cols;
                let rows: Vec<usize> = if cols < 5 {
                    Vec::new()
                } else {
                    let table = data.value.values.chunks_exact(cols).enumerate();
                    table.filter(|(_, r)| used(r)).map(|(i, _)| i).collect()
                };
                let (rows, check) = prepare_distance(work, frames, job, d, &mut data, &rows)
                    .map_err(|e| invalid(&e))?;
                Some((rows, check, d.start_weight))
            }
            None => None,
        };
        let (constraints, mut warnings) = match &mesh.fold {
            Some(f) => fold_constraints(
                work,
                &job.frame,
                mesh.support.order(),
                f,
                &data.normal,
                threads,
            ),
            None => Default::default(),
        };
        // The previous field of the target, from the snapshot before this call.
        let n = mesh.support.nodes().len();
        let previous: Option<&TetraField> = feature
            .and_then(|(i, _)| self.features.get(i))
            .and_then(|f| f.as_ref())
            .and_then(|f| match &f.field {
                SupportField::Tetra(t) => Some(t),
                SupportField::Grid(_) => None,
            })
            .filter(|t| {
                t.search.digest(&t.support) == mesh.extra.search.digest(&mesh.support)
                    && t.values.len() == n
            });
        let finite = previous.filter(|t| t.values.iter().all(|v| v.is_finite()));
        let warm = job.warm_start && finite.is_some();
        let x0 = finite.filter(|_| warm).map(|t| t.values.as_slice());
        // The orthogonal entries give one tangent observation each. A reference to a member
        // of the own fault reads the member from `own`.
        let mut excluded = Vec::new();
        let mut extra = Vec::new();
        for o in &job.orthogonal {
            let own_member = match (job.target.clone(), o.reference, own) {
                (
                    Target::FaultMember { fault: f, .. },
                    Reference::FaultMember { fault, coordinate },
                    Some((frames, cutters)),
                ) if f == fault => frames
                    .get(coordinate)
                    .and_then(|m| m.as_ref())
                    .map(|m| (m as &(dyn FieldEval + Sync), cutters)),
                _ => None,
            };
            let r = orthogonal_rows_cached(work, &job.frame, o, own_member, cache);
            if r.excluded > 0 {
                excluded.push(("orthogonal".to_string(), r.excluded));
            }
            if r.rows.is_empty() {
                continue;
            }
            let column = |a: usize, n: usize| -> Vec<f64> {
                r.rows
                    .chunks(7)
                    .flat_map(|row| row[a..a + n].to_vec())
                    .collect()
            };
            extra.push(Observation::Tangent {
                points: column(0, 3),
                vectors: column(3, 3),
                weights: column(6, 1),
                element_weighted: true,
            });
        }
        let mut constraints = constraints;
        if let Some((rows, _, weight)) = &distance {
            extra.push(start_observation(&rows.start, *weight));
            constraints.push(rows.constraint.clone());
        }
        for e in &job.equality {
            match splay_constraint(work, e) {
                Some(c) => constraints.push(c),
                None => warnings.push(no_splay_region(job, e)),
            }
        }
        let (mut values, rep) = solve_mesh(factory, job, mesh, &data, constraints, extra, x0)
            .map_err(|e| NativeBuildError::Solve {
                job: job.name.clone(),
                reason: e.to_string(),
            })?;
        // The support constraints of a mesh job are the fold constraints.
        let mut fixed = 0;
        for d in &rep.dropped {
            let family = match d.constraint.as_str() {
                "fixed_values" => {
                    fixed += d.count;
                    continue;
                }
                "gradient_orthogonal" => "fold orientation and axis",
                "gradient_norm" if distance.is_some() => {
                    excluded.push(("distance".to_string(), d.count));
                    continue;
                }
                "gradient_norm" => "fold normalisation",
                "directional_regularisation" => "fold regularisation",
                _ => continue,
            };
            warnings.push(format!("Dropped {} non-finite rows from {family}", d.count));
        }
        if fixed != 0 {
            excluded.push(("equality".to_string(), fixed));
        }
        // The message below replaces the message of the method for no convergence.
        let kept = rep.warnings.into_iter();
        warnings.extend(kept.filter(|w| !w.starts_with("cg did not converge")));
        if !rep.converged {
            warnings.push(format!(
                "The native solver did not converge: {} iterations, residual {}.",
                rep.iterations, rep.residual
            ));
            if let Some(t) = previous.filter(|t| t.values.iter().any(|v| v.is_finite())) {
                values = t.values.clone();
            }
        }
        let mut direction = None;
        let mut frame_check = None;
        if let Some((rows, check, _)) = distance.take() {
            let field = SupportField::Tetra(TetraField::new(
                mesh.support.clone(),
                mesh.extra.search.clone(),
                values.clone(),
            ));
            zero_at_start(
                &field,
                &job.frame,
                rows.start_point,
                &rows.start,
                &mut values,
            )
            .map_err(|e| invalid(&e))?;
            direction = Some(rows.direction);
            frame_check = Some(check);
        }
        if let Some((i, shell)) = feature {
            work.features[i] = Some(Arc::new(Feature {
                name: job.name.clone(),
                field: SupportField::Tetra(TetraField::new(
                    mesh.support.clone(),
                    mesh.extra.search.clone(),
                    values.clone(),
                )),
                order: shell.order.clone(),
                regions: shell.regions.clone(),
            }));
        }
        let report = BuildReport {
            target: job.target.clone(),
            name: job.name.clone(),
            converged: rep.converged,
            iterations: rep.iterations,
            residual: rep.residual,
            max_violation: rep.max_violation,
            peak_bytes: rep.peak_bytes,
            warm_start: warm,
            seconds: start.seconds(),
            warnings,
            excluded,
            data,
            values,
            frame_check,
        };
        Ok((report, direction))
    }

    /// The job indices in dependency order (D6 step 2).
    fn job_order(jobs: &[Job]) -> Result<Vec<usize>, NativeBuildError> {
        let deps: Vec<BTreeSet<usize>> = (0..jobs.len()).map(|j| dependencies(jobs, j)).collect();
        let mut done = vec![false; jobs.len()];
        let mut order = Vec::with_capacity(jobs.len());
        while order.len() < jobs.len() {
            let ready = (0..jobs.len()).find(|&j| !done[j] && deps[j].iter().all(|&d| done[d]));
            let Some(j) = ready else {
                let names = (0..jobs.len())
                    .filter(|&j| !done[j])
                    .map(|j| jobs[j].name.clone())
                    .collect();
                return Err(NativeBuildError::Cycle(names));
            };
            done[j] = true;
            order.push(j);
        }
        Ok(order)
    }

    /// Build the jobs in dependency order. Return a new snapshot and one report for each job.
    ///
    /// `self` does not change. A job that fails gives an error and no snapshot.
    /// A structured-grid job is built by the method "fdi" of `factory`, and a mesh job by
    /// the method "pli" or "p2".
    pub fn build_features(
        &self,
        jobs: Vec<Job>,
        faults: Vec<FaultShell>,
        threads: usize,
        factory: Arc<dyn MethodFactory>,
    ) -> Result<(ModelSnapshot, Vec<BuildReport>), NativeBuildError> {
        self.check_jobs(&jobs, &faults)?;
        let mut work = self.clone();
        let nf = jobs
            .iter()
            .filter_map(|j| match j.target {
                Target::Feature(i) => Some(i + 1),
                _ => None,
            })
            .max()
            .unwrap_or(0);
        if nf > work.features.len() {
            work.features.resize(nf, None);
        }
        let mut reports = Vec::with_capacity(jobs.len());
        // The frame members of the faults that are in progress.
        let mut frames: HashMap<usize, [Option<SupportField>; 3]> = HashMap::new();
        // The directions of the faults that are in progress, from their coordinate 1 jobs.
        let mut directions: HashMap<usize, FrameDirection> = HashMap::new();
        let mut gradient_cache = GradientCache::default();
        // Keep the direction of a distance job with its solved member.
        let keep = |work: &mut ModelSnapshot,
                    directions: &mut HashMap<usize, FrameDirection>,
                    job: &Job,
                    direction: Option<FrameDirection>| {
            // A new coordinate 0 makes the old direction of its fold frame out of date.
            if let Target::Feature(i) = job.target {
                work.frame_directions.remove(&i);
            }
            let Some((d, direction)) = job.distance.as_ref().zip(direction) else {
                return;
            };
            match (&job.target, d.reference) {
                (Target::FaultMember { fault, .. }, _) if d.coordinate == 1 => {
                    directions.insert(*fault, direction);
                }
                (Target::Feature(_), Reference::Feature(i)) if d.coordinate == 1 => {
                    work.frame_directions.insert(i, direction);
                }
                _ => {}
            }
        };
        for j in Self::job_order(&jobs)? {
            let job = &jobs[j];
            let solve_err = |reason: String| NativeBuildError::Solve {
                job: job.name.clone(),
                reason,
            };
            let invalid = |reason: String| NativeBuildError::Invalid {
                job: job.name.clone(),
                reason,
            };
            if let Some(m) = &job.mesh {
                let factory = factory.as_ref();
                let shell = match job.target {
                    Target::FaultMember { fault, .. } => faults.iter().find(|s| s.index == fault),
                    Target::Feature(_) => None,
                };
                let cutters = shell.map(|s| s.cutters.as_slice());
                let (report, direction) = self.build_mesh_job(
                    &mut work,
                    job,
                    m,
                    threads,
                    factory,
                    &frames,
                    cutters,
                    &mut gradient_cache,
                )?;
                keep(&mut work, &mut directions, job, direction);
                if let Target::FaultMember { fault, coordinate } = job.target {
                    let field = SupportField::Tetra(TetraField::new(
                        m.support.clone(),
                        m.extra.search.clone(),
                        report.values.clone(),
                    ));
                    install_member(
                        &mut work,
                        &mut frames,
                        &faults,
                        &directions,
                        fault,
                        coordinate,
                        field,
                    )
                    .map_err(|e| match e {
                        NativeBuildError::Invalid { reason, .. } => invalid(reason),
                        other => other,
                    })?;
                }
                reports.push(report);
                continue;
            }
            let start = Timer::start();
            let mut data = restore_data(
                &work.chain,
                &job.frame,
                &job.order,
                &job.vector_order,
                &job.data,
                threads,
            );
            let g = &job.grid;
            let mut method = factory
                .create(
                    GRID_METHOD,
                    &SupportSpec::Grid {
                        grid: *g,
                        frame: job.frame,
                    },
                )
                .map_err(|e| solve_err(e.to_string()))?;
            let inp = &job.inputs;
            apply_settings(method.as_mut(), inp).map_err(|e| solve_err(e.to_string()))?;
            for (d, w) in &inp.directional {
                let directions = Arc::new(NodeDirections {
                    local: d.clone(),
                    frame: job.frame,
                });
                method
                    .add_support_constraint(SupportConstraint::DirectionalRegularisation {
                        directions,
                        weight: *w,
                    })
                    .map_err(|e| solve_err(e.to_string()))?;
            }
            let mut distance = match &job.distance {
                Some(d) => {
                    let used = &inp.value.rows;
                    let (rows, check) = prepare_distance(&work, &frames, job, d, &mut data, used)
                        .map_err(invalid)?;
                    Some((rows, check, d.start_weight))
                }
                None => None,
            };
            let mut warnings = Vec::new();
            let mut excluded = Vec::new();
            let rows =
                |t: &Table, r: &[usize], s: usize, n: usize| gather(t, r, s, n).map_err(invalid);
            let add = |m: &mut dyn Interpolator, o: Observation| {
                m.add_observation(o).map_err(|e| solve_err(e.to_string()))
            };
            let v = &inp.value;
            if !v.rows.is_empty() {
                add(
                    method.as_mut(),
                    Observation::Value {
                        points: rows(&data.value, &v.rows, 0, 3)?,
                        values: rows(&data.value, &v.rows, 3, 1)?,
                        weights: v.weights.clone(),
                    },
                )?;
            }
            for k in 0..3 {
                let (t, r) = [
                    (&data.gradient, &inp.gradient),
                    (&data.normal, &inp.normal),
                    (&data.tangent, &inp.tangent),
                ][k];
                if r.rows.is_empty() {
                    continue;
                }
                let (points, vectors) = (rows(t, &r.rows, 0, 3)?, rows(t, &r.rows, 3, 3)?);
                let weights = r.weights.clone();
                add(
                    method.as_mut(),
                    match k {
                        0 => Observation::Gradient {
                            points,
                            vectors,
                            weights,
                        },
                        1 => Observation::Normal {
                            points,
                            vectors,
                            weights,
                        },
                        _ => Observation::Tangent {
                            points,
                            vectors,
                            weights,
                            element_weighted: false,
                        },
                    },
                )?;
            }
            if let Some((r, w)) = inp.interface.as_ref().filter(|(r, _)| !r.is_empty()) {
                add(
                    method.as_mut(),
                    Observation::Interface {
                        points: rows(&data.interface, r, 0, 3)?,
                        ids: rows(&data.interface, r, 3, 1)?,
                        weight: *w,
                    },
                )?;
            }
            let b = &inp.value_bound;
            if !b.rows.is_empty() {
                add(
                    method.as_mut(),
                    Observation::ValueBound {
                        points: rows(&data.inequality, &b.rows, 0, 3)?,
                        lower: rows(&data.inequality, &b.rows, 3, 1)?,
                        upper: rows(&data.inequality, &b.rows, 4, 1)?,
                        weights: b.weights.clone(),
                    },
                )?;
            }
            let p = &inp.pair_bound;
            if !p.a.is_empty() {
                add(
                    method.as_mut(),
                    Observation::PairBound {
                        points_a: rows(&data.inequality_pairs, &p.a, 0, 3)?,
                        points_b: rows(&data.inequality_pairs, &p.b, 0, 3)?,
                        lower: p.lower.clone(),
                        upper: p.upper.clone(),
                        weights: p.weights.clone(),
                    },
                )?;
            }
            // Rows that read other fields of the work copy.
            for o in &job.orthogonal {
                // A reference to a member of the own fault reads the built member from `frames`.
                let own = match (job.target.clone(), o.reference) {
                    (
                        Target::FaultMember { fault: f, .. },
                        Reference::FaultMember {
                            fault,
                            coordinate: c,
                        },
                    ) if f == fault => {
                        let cutters = faults
                            .iter()
                            .find(|s| s.index == fault)
                            .map(|s| s.cutters.as_slice());
                        frames
                            .get(&fault)
                            .and_then(|m| m.get(c))
                            .and_then(|m| m.as_ref())
                            .zip(cutters)
                            .map(|(f, c)| (f as &(dyn FieldEval + Sync), c))
                    }
                    _ => None,
                };
                let r = orthogonal_rows_cached(&work, &job.frame, o, own, &mut gradient_cache);
                if r.excluded > 0 {
                    excluded.push(("orthogonal".to_string(), r.excluded));
                }
                if !r.rows.is_empty() {
                    // The sample points are not the nodes of the grid: the rows are
                    // tangent observations (unit local gradient of the reference).
                    let t = Table {
                        cols: 7,
                        values: r.rows,
                    };
                    let all: Vec<usize> = (0..t.values.len() / 7).collect();
                    add(
                        method.as_mut(),
                        Observation::Tangent {
                            points: rows(&t, &all, 0, 3)?,
                            vectors: rows(&t, &all, 3, 3)?,
                            weights: rows(&t, &all, 6, 1)?,
                            element_weighted: true,
                        },
                    )?;
                }
            }
            if let Some((r, _, weight)) = &distance {
                add(method.as_mut(), start_observation(&r.start, *weight))?;
                method
                    .add_support_constraint(r.constraint.clone())
                    .map_err(|e| solve_err(e.to_string()))?;
            }
            for e in &job.equality {
                match splay_constraint(&work, e) {
                    Some(c) => method
                        .add_support_constraint(c)
                        .map_err(|e| solve_err(e.to_string()))?,
                    None => warnings.push(no_splay_region(job, e)),
                }
            }
            // The previous field of the target, from the snapshot before this call.
            let previous: Option<&GridField> = match job.target {
                Target::Feature(i) => {
                    self.features
                        .get(i)
                        .and_then(|f| f.as_ref())
                        .and_then(|f| match &f.field {
                            SupportField::Grid(g) => Some(g),
                            SupportField::Tetra(_) => None,
                        })
                }
                Target::FaultMember { fault, coordinate } => {
                    self.chain
                        .faults
                        .get(fault)
                        .and_then(|f| match &f.frame[coordinate] {
                            SupportField::Grid(g) => Some(g),
                            SupportField::Tetra(_) => None,
                        })
                }
            }
            .filter(|f| same_grid(f, g, &job.frame));
            let finite = previous.filter(|f| f.data.as_f64().iter().all(|v| v.is_finite()));
            let warm = job.warm_start && finite.is_some();
            if let (true, Some(f)) = (warm, finite) {
                method
                    .set_start(&f.data.as_f64())
                    .map_err(|e| solve_err(e.to_string()))?;
            }
            let rep = method.solve().map_err(|e| solve_err(e.to_string()))?;
            // The splay nodes with a reference value that is not finite.
            let fixed: usize = rep
                .dropped
                .iter()
                .filter(|d| d.constraint == "fixed_values")
                .map(|d| d.count)
                .sum();
            if fixed != 0 {
                excluded.push(("equality".to_string(), fixed));
            }
            if distance.is_some() {
                let dropped = rep.dropped.iter();
                let n: usize = dropped
                    .filter(|d| d.constraint == "gradient_norm")
                    .map(|d| d.count)
                    .sum();
                if n != 0 {
                    excluded.push(("distance".to_string(), n));
                }
            }
            // The contact points outside the grid.
            let ties = rep.dropped.iter().filter(|d| d.constraint == "interface");
            excluded.extend(ties.map(|d| (d.constraint.clone(), d.count)));
            let mut values = method.values().to_vec();
            if !rep.converged {
                warnings.push(format!(
                    "The native solver did not converge: {} iterations, residual {}.",
                    rep.iterations, rep.residual
                ));
                if let Some(f) = previous.filter(|f| f.data.as_f64().iter().any(|v| v.is_finite()))
                {
                    values = f.data.to_f64();
                }
            }
            let mut direction = None;
            let mut frame_check = None;
            if let Some((r, check, _)) = distance.take() {
                let field = SupportField::Grid(GridField {
                    grid: *g,
                    frame: job.frame,
                    data: values.clone().into(),
                });
                zero_at_start(&field, &job.frame, r.start_point, &r.start, &mut values)
                    .map_err(invalid)?;
                direction = Some(r.direction);
                frame_check = Some(check);
            }
            keep(&mut work, &mut directions, job, direction);
            let grid_field = GridField {
                grid: *g,
                frame: job.frame,
                data: values.clone().into(),
            };
            match job.target {
                Target::Feature(i) => {
                    let shell = job
                        .feature
                        .as_ref()
                        .ok_or_else(|| invalid("no feature".into()))?;
                    let regions: Vec<Region> = shell
                        .regions
                        .iter()
                        .cloned()
                        .map(|mut r| {
                            // A region of the feature itself reads the new field.
                            if let Region::Unconformity { field, .. } = &mut r
                                && let SupportField::Grid(own) = field.as_ref()
                                && own.data.is_empty()
                            {
                                *field = Arc::new(SupportField::Grid(grid_field.clone()));
                            }
                            r
                        })
                        .collect();
                    work.features[i] = Some(Arc::new(Feature {
                        name: job.name.clone(),
                        field: SupportField::Grid(grid_field),
                        order: shell.order.clone(),
                        regions,
                    }));
                }
                Target::FaultMember { fault, coordinate } => {
                    let field = SupportField::Grid(grid_field);
                    install_member(
                        &mut work,
                        &mut frames,
                        &faults,
                        &directions,
                        fault,
                        coordinate,
                        field,
                    )
                    .map_err(|e| match e {
                        NativeBuildError::Invalid { reason, .. } => invalid(reason),
                        other => other,
                    })?;
                }
            }
            reports.push(BuildReport {
                target: job.target.clone(),
                name: job.name.clone(),
                converged: rep.converged,
                iterations: rep.iterations,
                residual: rep.residual,
                max_violation: rep.max_violation,
                peak_bytes: rep.peak_bytes,
                warm_start: warm,
                seconds: start.seconds(),
                warnings,
                excluded,
                data,
                values,
                frame_check,
            });
        }
        Ok((work, reports))
    }
}
