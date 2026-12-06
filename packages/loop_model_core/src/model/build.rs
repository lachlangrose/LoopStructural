//! Native build of model features: the job types and the build entry point.

use crate::fault::{Fault, GridField, Profile, Region};
use crate::mesh::Order;
use crate::mesh::TetraSupport;
#[cfg(feature = "loop-interpolation-core")]
use crate::mesh::field::TetraField;
use crate::mesh::field::{FieldEval, SupportField};
use crate::model::constraints::{GradientCache, orthogonal_rows_cached, splay_constraint};
use crate::model::fold::FoldSpec;
#[cfg(feature = "loop-interpolation-core")]
use crate::model::mesh_rows::mesh_rows;
use crate::model::restore_data::restore_data;
use crate::model::{Feature, Model};
use loop_common_core::error::CoreError;
use loop_common_core::evaluate::VectorEvaluator;
use loop_common_core::factory::{MethodFactory, SupportSpec};
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::interpolator::{Interpolator, SettingValue, setting};
use loop_common_core::observation::Observation;
use loop_common_core::support_constraint::SupportConstraint;
use loop_common_core::transform::RigidTransform;
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use std::time::Instant;

/// The name of the method that builds a structured-grid job.
const GRID_METHOD: &str = "fdi";

/// What a job builds.
#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    /// A model feature (`Model.features` index).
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
    FaultMember { fault: usize, coordinate: usize },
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
}

/// A job on a tetrahedral mesh. `Job.frame` holds the local frame of the mesh.
#[derive(Debug, Clone)]
pub struct MeshJob {
    pub support: Arc<TetraSupport>,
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
        let faces = self.support.faces.as_ref();
        if faces.is_none() && self.weights.cgw > 0.0 {
            return Err("mesh.weights.cgw needs mesh.support.faces".into());
        }
        let reg = self.fold.as_ref().and_then(|f| f.weights.regularisation);
        if faces.is_none() && reg.is_some_and(|r| r.iter().any(|&w| w > 0.0)) {
            return Err("mesh.fold.weights.regularisation needs mesh.support.faces".into());
        }
        if self.support.order == Order::P2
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
    pub warm_start: bool,
    pub seconds: f64,
    pub warnings: Vec<String>,
    /// Rows left out: ("orthogonal", n) or ("equality", n).
    pub excluded: Vec<(String, usize)>,
    /// The restored data, same tables and rows as `Job.data`.
    pub data: Data,
    /// The node values that the snapshot holds for this target.
    pub values: Vec<f64>,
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

/// Compare the grid and the local frame of a field with the grid and the frame of a job.
fn same_grid(f: &GridField, g: &StructuredGrid3D, frame: &Option<RigidTransform>) -> bool {
    f.origin == g.origin
        && f.nsteps == g.nsteps
        && f.step_vector == g.step_vector
        && f.frame == *frame
}

/// Make the solver settings of a mesh job from the settings of the method.
#[cfg(feature = "loop-interpolation-core")]
fn mesh_settings(
    list: &[(String, SettingValue)],
) -> Result<loop_interpolation_core::Settings, String> {
    use loop_interpolation_core::{Precision, Settings};
    let mut s = Settings::default();
    for (name, value) in list {
        let bad = || format!("the setting {name} has a wrong type or value");
        match (name.as_str(), value) {
            (setting::TOL, SettingValue::Float(v)) => s.tol = *v,
            (setting::MAX_ITER, SettingValue::Int(v)) => {
                s.max_iter = usize::try_from(*v).map_err(|_| bad())?;
            }
            (setting::PRECISION, SettingValue::Text(t)) => {
                s.precision = match t.as_str() {
                    "f64" => Precision::F64,
                    "f32" => Precision::F32,
                    _ => return Err(bad()),
                };
            }
            ("budget_bytes", SettingValue::Int(v)) => {
                s.budget_bytes = Some(u64::try_from(*v).map_err(|_| bad())?);
            }
            ("budget_bytes", SettingValue::Bool(false)) => s.budget_bytes = None,
            ("rho", SettingValue::Float(v)) => s.rho = *v,
            ("inner_max_iter", SettingValue::Int(v)) => {
                s.inner_max_iter = usize::try_from(*v).map_err(|_| bad())?;
            }
            ("inner_tol", SettingValue::Float(v)) => s.inner_tol = *v,
            ("admm_abs_tol", SettingValue::Float(v)) => s.admm_abs_tol = *v,
            ("admm_rel_tol", SettingValue::Float(v)) => s.admm_rel_tol = *v,
            _ => return Err(format!("unknown setting {name}")),
        }
    }
    Ok(s)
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
    for o in &job.orthogonal {
        match o.reference {
            Reference::Feature(i) => wanted.push(Target::Feature(i)),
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

impl Model {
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
                if !matches!(job.target, Target::Feature(_)) {
                    return Err(invalid(&job.name, "a mesh job builds a feature".into()));
                }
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
            for o in &job.orthogonal {
                let ok = match o.reference {
                    Reference::Feature(i) => i < nf_all,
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
            let n = jobs
                .iter()
                .filter(
                    |j| matches!(j.target, Target::FaultMember { fault, .. } if fault == s.index),
                )
                .count();
            if n != 3 {
                return Err(invalid(
                    "",
                    format!("fault {} needs 3 jobs, has {n}", s.index),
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

    /// Build one mesh job on the work copy. Without the solver feature, a mesh job is invalid.
    #[cfg(not(feature = "loop-interpolation-core"))]
    fn build_mesh_job(
        &self,
        _work: &mut Model,
        job: &Job,
        _mesh: &MeshJob,
        _threads: usize,
    ) -> Result<BuildReport, NativeBuildError> {
        Err(NativeBuildError::Invalid {
            job: job.name.clone(),
            reason: "a mesh job needs the feature loop-interpolation-core".into(),
        })
    }

    /// Build one mesh job on the work copy (D6 steps 1 to 7).
    #[cfg(feature = "loop-interpolation-core")]
    fn build_mesh_job(
        &self,
        work: &mut Model,
        job: &Job,
        mesh: &MeshJob,
        threads: usize,
    ) -> Result<BuildReport, NativeBuildError> {
        let solve_err = |reason: String| NativeBuildError::Solve {
            job: job.name.clone(),
            reason,
        };
        let start = Instant::now();
        let data = if job.data_restored {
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
        let (blocks, mut warnings) = mesh_rows(work, job, mesh, &data, threads);
        let n = mesh.support.nodes.len();
        let mut problem =
            loop_interpolation_core::SparseProblem::new(n).map_err(|e| solve_err(e.to_string()))?;
        for b in &blocks {
            problem
                .add_rows(&b.name, b.width, &b.cols, &b.coefs, &b.rhs, &b.weights)
                .map_err(|e| solve_err(e.to_string()))?;
        }
        problem
            .set_ridge_factor(job.inputs.ridge_factor.unwrap_or(1e-8))
            .map_err(|e| solve_err(e.to_string()))?;
        warnings.extend(problem.warnings().iter().cloned());
        let Target::Feature(i) = job.target else {
            return Err(NativeBuildError::Invalid {
                job: job.name.clone(),
                reason: "a mesh job builds a feature".into(),
            });
        };
        let previous: Option<&TetraField> = self
            .features
            .get(i)
            .and_then(|f| f.as_ref())
            .and_then(|f| match &f.field {
                SupportField::Tetra(t) => Some(t),
                SupportField::Grid(_) => None,
            })
            .filter(|t| t.support.digest == mesh.support.digest && t.values.len() == n);
        let finite = previous.filter(|t| t.values.iter().all(|v| v.is_finite()));
        let warm = job.warm_start && finite.is_some();
        if let (true, Some(t)) = (warm, finite) {
            problem
                .set_start(&t.values)
                .map_err(|e| solve_err(e.to_string()))?;
        }
        let settings = mesh_settings(&job.inputs.settings).map_err(solve_err)?;
        let (mut values, rep) = problem
            .solve(&settings)
            .map_err(|e| solve_err(e.to_string()))?;
        if !rep.converged {
            warnings.push(format!(
                "The native solver did not converge: {} iterations, residual {}.",
                rep.iterations, rep.residual
            ));
            if let Some(t) = previous.filter(|t| t.values.iter().any(|v| v.is_finite())) {
                values = t.values.clone();
            }
        }
        let shell = job
            .feature
            .as_ref()
            .ok_or_else(|| NativeBuildError::Invalid {
                job: job.name.clone(),
                reason: "no feature".into(),
            })?;
        work.features[i] = Some(Arc::new(Feature {
            name: job.name.clone(),
            field: SupportField::Tetra(TetraField {
                support: mesh.support.clone(),
                values: values.clone(),
            }),
            order: shell.order.clone(),
            regions: shell.regions.clone(),
        }));
        Ok(BuildReport {
            target: job.target.clone(),
            name: job.name.clone(),
            converged: rep.converged,
            iterations: rep.iterations,
            residual: rep.residual,
            warm_start: warm,
            seconds: start.elapsed().as_secs_f64(),
            warnings,
            excluded: vec![],
            data,
            values,
        })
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
    /// A structured-grid job is built by the method "fdi" of `factory`.
    pub fn build_features(
        &self,
        jobs: Vec<Job>,
        faults: Vec<FaultShell>,
        threads: usize,
        factory: Arc<dyn MethodFactory>,
    ) -> Result<(Model, Vec<BuildReport>), NativeBuildError> {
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
        let mut frames: HashMap<usize, [Option<GridField>; 3]> = HashMap::new();
        let mut gradient_cache = GradientCache::default();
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
                reports.push(self.build_mesh_job(&mut work, job, m, threads)?);
                continue;
            }
            let start = Instant::now();
            let data = restore_data(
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
                        },
                    )?;
                }
            }
            for e in &job.equality {
                match splay_constraint(&work, e) {
                    Some(c) => method
                        .add_support_constraint(c)
                        .map_err(|e| solve_err(e.to_string()))?,
                    None => warnings.push(format!(
                        "Not adding splay, cannot identify splay overlap region for {}",
                        job.name
                    )),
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
                    self.chain.faults.get(fault).map(|f| &f.frame[coordinate])
                }
            }
            .filter(|f| same_grid(f, g, &job.frame));
            let finite = previous.filter(|f| f.values.iter().all(|v| v.is_finite()));
            let warm = job.warm_start && finite.is_some();
            if let (true, Some(f)) = (warm, finite) {
                method
                    .set_start(&f.values)
                    .map_err(|e| solve_err(e.to_string()))?;
            }
            let rep = method.solve().map_err(|e| solve_err(e.to_string()))?;
            // The splay nodes with a reference value that is not finite.
            if let Some(d) = rep.dropped.iter().find(|d| d.constraint == "fixed_values") {
                excluded.push(("equality".to_string(), d.count));
            }
            let mut values = method.values().to_vec();
            if !rep.converged {
                warnings.push(format!(
                    "The native solver did not converge: {} iterations, residual {}.",
                    rep.iterations, rep.residual
                ));
                if let Some(f) = previous.filter(|f| f.values.iter().any(|v| v.is_finite())) {
                    values = f.values.clone();
                }
            }
            let grid_field = GridField {
                origin: g.origin,
                nsteps: g.nsteps,
                step_vector: g.step_vector,
                frame: job.frame,
                values: values.clone(),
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
                                && field.values.is_empty()
                            {
                                *field = grid_field.clone();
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
                    let slot = frames.entry(fault).or_default();
                    slot[coordinate] = Some(grid_field);
                    if slot.iter().all(Option::is_some) {
                        let [a, b, c] = frames.remove(&fault).unwrap_or_default();
                        let s = faults
                            .iter()
                            .find(|s| s.index == fault)
                            .ok_or_else(|| invalid("no fault shell".into()))?;
                        let (Some(a), Some(b), Some(c)) = (a, b, c) else {
                            return Err(invalid("a frame member is missing".into()));
                        };
                        let new = Arc::new(Fault {
                            frame: [a, b, c],
                            cutters: s.cutters.clone(),
                            regions: s.regions.clone(),
                            profile: s.profile.clone(),
                            displacement: s.displacement,
                            steps: s.steps,
                        });
                        // A fault with a higher index may be done first: fill the gap
                        // with this fault; the later fault replaces it.
                        while work.chain.faults.len() <= fault {
                            work.chain.faults.push(new.clone());
                        }
                        work.chain.faults[fault] = new;
                    }
                }
            }
            reports.push(BuildReport {
                target: job.target.clone(),
                name: job.name.clone(),
                converged: rep.converged,
                iterations: rep.iterations,
                residual: rep.residual,
                warm_start: warm,
                seconds: start.elapsed().as_secs_f64(),
                warnings,
                excluded,
                data,
                values,
            });
        }
        Ok((work, reports))
    }
}
