//! Constraint rows of a mesh job.

#[cfg(feature = "loop-interpolation-core")]
use crate::mesh::field::SupportField;
#[cfg(feature = "loop-interpolation-core")]
use crate::mesh::field::TetraField;
use crate::mesh::search::Search;
#[cfg(feature = "loop-interpolation-core")]
use crate::model::Feature;
#[cfg(feature = "loop-interpolation-core")]
use crate::model::build::{BuildReport, NativeBuildError, Target};
use crate::model::build::{Data, FoldJob, Job, MeshJob, Reference, SampleRule, Table};
use crate::model::fold::{FoldDirections, deformed_orientation, fold_norm_target};
use crate::model::mesh_extra::{MeshExtra, shape_at, shape_d2, shape_derivatives_at};
#[cfg(feature = "loop-interpolation-core")]
use crate::model::restore_data::restore_data;
use crate::model::{Model, PAR_MIN_POINTS};
#[cfg(feature = "loop-interpolation-core")]
use loop_common_core::interpolator::{SettingValue, setting};
use loop_common_core::mesh::{Order, TetraSupport};
use loop_common_core::transform::RigidTransform;
#[cfg(feature = "loop-interpolation-core")]
use std::sync::Arc;
#[cfg(feature = "loop-interpolation-core")]
use std::time::Instant;

type V3 = [f64; 3];

const GAUSS4_A: f64 = 0.1381966011250105;
const GAUSS4_B: f64 = 0.5854101966249685;
const CENTROID: [([f64; 4], f64); 1] = [([0.25; 4], 1.0)];
const GAUSS4: [([f64; 4], f64); 4] = [
    ([GAUSS4_B, GAUSS4_A, GAUSS4_A, GAUSS4_A], 0.25),
    ([GAUSS4_A, GAUSS4_B, GAUSS4_A, GAUSS4_A], 0.25),
    ([GAUSS4_A, GAUSS4_A, GAUSS4_B, GAUSS4_A], 0.25),
    ([GAUSS4_A, GAUSS4_A, GAUSS4_A, GAUSS4_B], 0.25),
];

/// Return the quadrature points (barycentric) and weights of a tetrahedron. The weights sum to 1.
fn tet_quadrature(rule: SampleRule) -> &'static [([f64; 4], f64)] {
    match rule {
        SampleRule::Centroid => &CENTROID,
        SampleRule::Gauss4 => &GAUSS4,
    }
}

/// One named family of rows, before `SparseProblem::add_rows`.
#[derive(Debug, Clone)]
pub struct RowBlock {
    pub name: String,
    pub width: usize,
    pub cols: Vec<usize>,
    pub coefs: Vec<f64>,
    pub rhs: Vec<f64>,
    pub weights: Vec<f64>,
}

/// One row with at most 20 entries.
struct Row {
    n: usize,
    cols: [usize; 20],
    coefs: [f64; 20],
    rhs: f64,
    w: f64,
}

impl Row {
    /// Join the parts (node indices and their coefficients) into one row.
    fn new(parts: &[(&[u32], &[f64])], rhs: f64, w: f64) -> Row {
        let mut r = Row {
            n: 0,
            cols: [0; 20],
            coefs: [0.0; 20],
            rhs,
            w,
        };
        for (nodes, coefs) in parts {
            for (&c, &a) in nodes.iter().zip(*coefs) {
                r.cols[r.n] = c as usize;
                r.coefs[r.n] = a;
                r.n += 1;
            }
        }
        r
    }
}

/// Make a block of rows. None: no rows.
fn block(name: &str, width: usize, rows: impl IntoIterator<Item = Row>) -> Option<RowBlock> {
    let mut b = RowBlock {
        name: name.to_string(),
        width,
        cols: vec![],
        coefs: vec![],
        rhs: vec![],
        weights: vec![],
    };
    for r in rows {
        b.cols.extend_from_slice(&r.cols[..r.n]);
        b.coefs.extend_from_slice(&r.coefs[..r.n]);
        b.rhs.push(r.rhs);
        b.weights.push(r.w);
    }
    (!b.rhs.is_empty()).then_some(b)
}

/// Map `f` over `0..n`. Use the thread pool for a large batch with the feature `parallel`.
fn par_map<T: Send>(n: usize, threads: usize, f: impl Fn(usize) -> T + Sync + Send) -> Vec<T> {
    #[cfg(feature = "parallel")]
    if n >= PAR_MIN_POINTS {
        use rayon::prelude::*;
        return crate::fault::pool::scoped(threads, || (0..n).into_par_iter().map(&f).collect());
    }
    let _ = (threads, PAR_MIN_POINTS);
    (0..n).map(f).collect()
}

/// The rows of a table with at least `min` columns. A smaller table has no rows.
fn table_rows(t: &Table, min: usize) -> Vec<&[f64]> {
    if t.cols < min || t.cols == 0 {
        return vec![];
    }
    t.values.chunks_exact(t.cols).collect()
}

fn point(r: &[f64]) -> V3 {
    [r[0], r[1], r[2]]
}

fn vector(r: &[f64]) -> V3 {
    [r[3], r[4], r[5]]
}

fn norm(v: V3) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// Return the dot product of `v` with the gradient of each of the first `width` shape functions.
fn contract(d: &[[f64; 3]; 10], v: V3, width: usize) -> [f64; 10] {
    let mut a = [0.0; 10];
    for (a, d) in a.iter_mut().zip(d).take(width) {
        *a = v[0] * d[0] + v[1] * d[1] + v[2] * d[2];
    }
    a
}

/// Rotate a world vector into the local frame (`R v`).
fn to_local_vector(f: &Option<RigidTransform>, v: V3) -> V3 {
    f.map_or(v, |f| f.vector_to_local(v))
}

/// Rotate a local vector into the world frame (`R^T v`).
fn to_world_vector(f: &Option<RigidTransform>, v: V3) -> V3 {
    f.map_or(v, |f| f.vector_to_world(v))
}

/// Move a local point to the world frame.
fn to_world_point(f: &Option<RigidTransform>, p: V3) -> V3 {
    f.map_or(p, |f| f.to_world(p))
}

/// Port of `get_vectors` for one normal: the strike and dip vectors, scaled by the normal length.
fn strike_dip(n: V3) -> (V3, V3) {
    let len = norm(n);
    let u = n.map(|x| x / len);
    let strike = (-u[1].atan2(u[0])).to_degrees().to_radians();
    let s = [(-strike).sin(), -(-strike).cos(), 0.0];
    let s = s.map(|x| x / norm(s));
    let d = [
        s[1] * u[2] - s[2] * u[1],
        s[2] * u[0] - s[0] * u[2],
        s[0] * u[1] - s[1] * u[0],
    ];
    let dn = norm(d);
    (s.map(|x| x * len), d.map(|x| x / dn * len))
}

/// Make all rows of a mesh job (data in the local frame, restored). Return the blocks and warnings.
pub fn mesh_rows(
    view: &Model,
    job: &Job,
    mesh: &MeshJob,
    data: &Data,
    threads: usize,
) -> (Vec<RowBlock>, Vec<String>) {
    let s = &*mesh.support;
    let ex = &mesh.extra;
    let w = &mesh.weights;
    let mut blocks: Vec<RowBlock> = vec![];
    let mut warnings = vec![];
    if w.cgw > 0.0 {
        match s.order() {
            Order::P1 => blocks.extend(edge_jumps_p1(s, ex, w.cgw, None, "edge jump", threads)),
            Order::P2 => {
                blocks.extend(edge_jumps_p2(s, ex, w.cgw, threads));
                blocks.extend(steepness(s, ex, w.steepness, threads));
            }
        }
    }
    blocks.extend(gradient_rows(s, &ex.search, &data.gradient, w.gpw, threads));
    blocks.extend(norm_rows(s, &ex.search, &data.normal, w.npw, threads));
    blocks.extend(value_rows(s, &ex.search, &data.value, w.cpw, threads));
    blocks.extend(tangent_rows(s, &ex.search, &data.tangent, w.tpw, threads));
    if let Some(f) = &mesh.fold {
        let missing = f.geometry.frame.iter().any(|r| match r {
            Reference::Feature(i) => !matches!(view.features.get(*i), Some(Some(_))),
            Reference::FaultMember { .. } => false,
        });
        if missing {
            warnings.push("fold rows skipped: a fold frame feature is not in the model".into());
        } else {
            match s.order() {
                Order::P1 => fold_rows_p1(
                    view,
                    job,
                    s,
                    ex,
                    f,
                    data,
                    threads,
                    &mut blocks,
                    &mut warnings,
                ),
                Order::P2 => {
                    fold_rows_p2(view, job, s, f, data, threads, &mut blocks, &mut warnings)
                }
            }
        }
    }
    (blocks, warnings)
}

/// Port of `P1Interpolator.minimise_edge_jumps`. `vectors` replace the face normals.
fn edge_jumps_p1(
    s: &TetraSupport,
    ex: &MeshExtra,
    w: f64,
    vectors: Option<&[V3]>,
    name: &str,
    threads: usize,
) -> Option<RowBlock> {
    let f = ex.faces.as_ref()?;
    let n = s.width();
    let rows = par_map(f.pairs.len(), threads, |i| {
        let [a, b] = f.pairs[i].map(|e| e as usize);
        let nv = vectors.map_or(f.normals[i], |v| v[i]);
        let dt = s.shape_gradients(a, [0.25; 4]);
        let dn = s.shape_gradients(b, [0.25; 4]);
        let ct = contract(&dt, nv, n);
        let cn = contract(&dn, nv, n).map(|x| -x);
        Row::new(
            &[(s.element(a), &ct[..n]), (s.element(b), &cn[..n])],
            0.0,
            w,
        )
    });
    block(name, 2 * n, rows)
}

/// Port of `P2Interpolator.minimise_edge_jumps`: one block for each face quadrature point.
fn edge_jumps_p2(s: &TetraSupport, ex: &MeshExtra, w: f64, threads: usize) -> Vec<RowBlock> {
    let Some(f) = &ex.faces else { return vec![] };
    let Some(qd) = &f.quadrature else {
        return vec![];
    };
    let (q, pts, wts) = (&qd.per_face, &qd.points, &qd.weights);
    let n = s.width();
    (0..*q)
        .filter_map(|i| {
            let rows = par_map(f.pairs.len(), threads, |k| {
                let [a, b] = f.pairs[k].map(|e| e as usize);
                let o = (k * q + i) * 3;
                let p = [pts[o], pts[o + 1], pts[o + 2]];
                let ct = contract(&shape_derivatives_at(s, a, p), f.normals[k], n);
                let cn = contract(&shape_derivatives_at(s, b, p), f.normals[k], n).map(|x| -x);
                Row::new(
                    &[(s.element(a), &ct[..n]), (s.element(b), &cn[..n])],
                    0.0,
                    w * wts[k * q + i],
                )
            });
            block(&format!("shared element jump cp{i}"), 2 * n, rows)
        })
        .collect()
}

/// Port of `P2Interpolator.minimise_grad_steepness` (internal elements only).
fn steepness(s: &TetraSupport, ex: &MeshExtra, w: f64, threads: usize) -> Vec<RowBlock> {
    let Some(f) = &ex.faces else { return vec![] };
    // An element with 4 shared faces has 4 neighbours.
    let mut count = vec![0u8; s.n_elements()];
    for p in &f.pairs {
        count[p[0] as usize] += 1;
        count[p[1] as usize] += 1;
    }
    let inner: Vec<usize> = (0..count.len()).filter(|&e| count[e] == 4).collect();
    let d2 = par_map(inner.len(), threads, |k| shape_d2(s, inner[k]));
    (0..6)
        .filter_map(|i| {
            let rows = inner
                .iter()
                .zip(&d2)
                .map(|(&e, d)| Row::new(&[(s.element(e), &d[i])], 0.0, w));
            block(&format!("gradsteepness_{i}"), 10, rows)
        })
        .collect()
}

/// Port of `DiscreteInterpolator.add_gradient_constraints`: all strike rows, then all dip rows.
fn gradient_rows(
    s: &TetraSupport,
    search: &Search,
    t: &Table,
    gpw: f64,
    threads: usize,
) -> Option<RowBlock> {
    let r = table_rows(t, 7);
    let n = s.width();
    let items = par_map(r.len(), threads, |i| {
        let l = search.locate(s, point(r[i]))?;
        let d = shape_derivatives_at(s, l.element, point(r[i]));
        let (sv, dv) = strike_dip(vector(r[i]));
        Some((
            l.element,
            contract(&d, sv, n),
            contract(&d, dv, n),
            gpw * r[i][6],
        ))
    });
    let items: Vec<_> = items.into_iter().flatten().collect();
    let strike = items
        .iter()
        .map(|(e, a, _, w)| Row::new(&[(s.element(*e), &a[..n])], 0.0, *w));
    let dip = items
        .iter()
        .map(|(e, _, a, w)| Row::new(&[(s.element(*e), &a[..n])], 0.0, *w));
    block("gradient", n, strike.chain(dip))
}

/// Port of `add_norm_constraints`: one row for each axis of each point.
fn norm_rows(
    s: &TetraSupport,
    search: &Search,
    t: &Table,
    npw: f64,
    threads: usize,
) -> Option<RowBlock> {
    let r = table_rows(t, 7);
    let n = s.width();
    let items = par_map(r.len(), threads, |i| {
        let l = search.locate(s, point(r[i]))?;
        Some((
            l.element,
            shape_derivatives_at(s, l.element, point(r[i])),
            i,
        ))
    });
    let rows = items.into_iter().flatten().flat_map(|(e, d, i)| {
        (0..3).map(move |c| (e, d, i, c)).map(|(e, d, i, c)| {
            let a: [f64; 10] = std::array::from_fn(|k| d[k][c]);
            Row::new(&[(s.element(e), &a[..n])], r[i][3 + c], npw * r[i][6])
        })
    });
    block("norm", n, rows.collect::<Vec<_>>())
}

/// Port of `add_value_constraints`.
fn value_rows(
    s: &TetraSupport,
    search: &Search,
    t: &Table,
    cpw: f64,
    threads: usize,
) -> Option<RowBlock> {
    let r = table_rows(t, 5);
    let n = s.width();
    let rows = par_map(r.len(), threads, |i| {
        let l = search.locate(s, point(r[i]))?;
        let a = shape_at(s, l.element, point(r[i]));
        Some(Row::new(
            &[(s.element(l.element), &a[..n])],
            r[i][3],
            cpw * r[i][4],
        ))
    });
    block("value", n, rows.into_iter().flatten())
}

/// Port of `add_tangent_constraints`. P1 normalises the vector and weights by the volume.
fn tangent_rows(
    s: &TetraSupport,
    search: &Search,
    t: &Table,
    tpw: f64,
    threads: usize,
) -> Option<RowBlock> {
    let r = table_rows(t, 7);
    let n = s.width();
    let rows = par_map(r.len(), threads, |i| {
        let l = search.locate(s, point(r[i]))?;
        let d = shape_derivatives_at(s, l.element, point(r[i]));
        let mut v = vector(r[i]);
        let mut w = tpw * r[i][6];
        if s.order() == Order::P1 {
            let len = norm(v);
            if len > 0.0 {
                v = v.map(|x| x / len);
            }
            w *= s.volume(l.element);
        }
        let a = contract(&d, v, n);
        Some(Row::new(&[(s.element(l.element), &a[..n])], 0.0, w))
    });
    block("tangent", n, rows.into_iter().flatten())
}

/// World fold directions at local points, as local vectors.
fn local_directions(
    view: &Model,
    job: &Job,
    f: &FoldJob,
    local: &[V3],
    threads: usize,
) -> FoldDirections {
    let world: Vec<V3> = local
        .iter()
        .map(|&p| to_world_point(&job.frame, p))
        .collect();
    let (a, b, c) = deformed_orientation(view, &f.geometry, &world, threads);
    let conv =
        |v: Vec<V3>| -> Vec<V3> { v.iter().map(|&x| to_local_vector(&job.frame, x)).collect() };
    (conv(a), conv(b), conv(c))
}

/// The fold target norm, with the normal data of the job in the world frame.
fn norm_target(
    view: &Model,
    job: &Job,
    f: &FoldJob,
    data: &Data,
    threads: usize,
    warnings: &mut Vec<String>,
) -> f64 {
    let normals: Vec<[f64; 6]> = table_rows(&data.normal, 6)
        .iter()
        .map(|r| {
            let p = to_world_point(&job.frame, point(r));
            let v = to_world_vector(&job.frame, vector(r));
            [p[0], p[1], p[2], v[0], v[1], v[2]]
        })
        .collect();
    let (t, w) = fold_norm_target(
        view,
        &f.geometry,
        &normals,
        f.weights.norm,
        f.weights.alignment,
        threads,
    );
    warnings.extend(w);
    t
}

/// Port of `DiscreteFoldInterpolator.add_fold_constraints`, at the element barycentres.
#[allow(clippy::too_many_arguments)]
fn fold_rows_p1(
    view: &Model,
    job: &Job,
    s: &TetraSupport,
    ex: &MeshExtra,
    f: &FoldJob,
    data: &Data,
    threads: usize,
    blocks: &mut Vec<RowBlock>,
    warnings: &mut Vec<String>,
) {
    let fw = &f.weights;
    let ne = s.n_elements();
    let n = s.width();
    let bc = par_map(ne, threads, |e| s.barycentre(e));
    let (dir, axis, dgz) = local_directions(view, job, f, &bc, threads);
    let grad = par_map(ne, threads, |e| shape_derivatives_at(s, e, bc[e]));
    let vol = par_map(ne, threads, |e| s.volume(e));
    let family = |vectors: &[V3], name: &str, rhs: f64, w: f64| {
        let rows = (0..ne).map(|e| {
            let mut a = contract(&grad[e], vectors[e], n);
            a[..n].iter_mut().for_each(|x| *x *= vol[e]);
            Row::new(&[(s.element(e), &a[..n])], rhs * vol[e], w)
        });
        block(name, n, rows)
    };
    if let Some(w) = fw.orientation {
        blocks.extend(family(&dir, "fold orientation", 0.0, w));
    }
    if let Some(w) = fw.axis {
        blocks.extend(family(&axis, "fold axis", 0.0, w));
    }
    if let Some(w) = fw.normalisation {
        let t = norm_target(view, job, f, data, threads, warnings);
        // Python: the target is multiplied by the weight and by the volume.
        blocks.extend(family(&dgz, "fold normalisation", t * w, w));
    }
    if let (Some(reg), Some(faces)) = (fw.regularisation, &ex.faces)
        && reg.iter().any(|&w| w != 0.0)
    {
        let centres: Vec<V3> = faces
            .nodes
            .iter()
            .map(|t| {
                std::array::from_fn(|c| {
                    (s.nodes()[t[0] as usize][c]
                        + s.nodes()[t[1] as usize][c]
                        + s.nodes()[t[2] as usize][c])
                        / 3.0
                })
            })
            .collect();
        let (dir, axis, dgz) = local_directions(view, job, f, &centres, threads);
        let terms = [(&dgz, reg[0]), (&dir, reg[1]), (&axis, reg[2])];
        for (i, (v, w)) in terms.into_iter().enumerate() {
            if w != 0.0 {
                blocks.extend(edge_jumps_p1(
                    s,
                    ex,
                    w,
                    Some(v),
                    &format!("fold regularisation {}", i + 1),
                    threads,
                ));
            }
        }
    }
}

/// Port of `P2FoldInterpolator.add_fold_constraints`, at the quadrature points of each element.
#[allow(clippy::too_many_arguments)]
fn fold_rows_p2(
    view: &Model,
    job: &Job,
    s: &TetraSupport,
    f: &FoldJob,
    data: &Data,
    threads: usize,
    blocks: &mut Vec<RowBlock>,
    warnings: &mut Vec<String>,
) {
    let fw = &f.weights;
    let rule = tet_quadrature(fw.sample_rule);
    let q = rule.len();
    let n = s.width();
    let pts = par_map(s.n_elements() * q, threads, |i| {
        let v: Vec<V3> = s.element(i / q)[..4]
            .iter()
            .map(|&k| s.nodes()[k as usize])
            .collect();
        let b = rule[i % q].0;
        std::array::from_fn(|c| b[0] * v[0][c] + b[1] * v[1][c] + b[2] * v[2][c] + b[3] * v[3][c])
    });
    let (dir, axis, dgz) = local_directions(view, job, f, &pts, threads);
    let grad = par_map(pts.len(), threads, |i| {
        shape_derivatives_at(s, i / q, pts[i])
    });
    let family = |vectors: &[V3],
                  name: &str,
                  rhs: f64,
                  w: f64,
                  out: &mut (&mut Vec<RowBlock>, &mut Vec<String>)| {
        let mut rows = vec![];
        let mut dropped = 0;
        for i in 0..pts.len() {
            let a = contract(&grad[i], vectors[i], n);
            let ok = grad[i].iter().flatten().all(|x| x.is_finite())
                && vectors[i].iter().all(|x| x.is_finite());
            if ok {
                rows.push(Row::new(
                    &[(s.element(i / q), &a[..n])],
                    rhs,
                    w * rule[i % q].1.sqrt(),
                ));
            } else {
                dropped += 1;
            }
        }
        if dropped > 0 {
            out.1
                .push(format!("Dropped {dropped} non-finite rows from {name}"));
        }
        out.0.extend(block(name, n, rows));
    };
    let mut out = (blocks, warnings);
    if let Some(w) = fw.orientation {
        family(&dir, "fold orientation", 0.0, w, &mut out);
    }
    if let Some(w) = fw.axis {
        family(&axis, "fold axis", 0.0, w, &mut out);
    }
    if let Some(w) = fw.normalisation {
        let t = norm_target(view, job, f, data, threads, out.1);
        family(&dgz, "fold normalisation", t, w, &mut out);
    }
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

#[cfg(feature = "loop-interpolation-core")]
impl Model {
    /// Build one mesh job on the work copy (D6 steps 1 to 7).
    pub(crate) fn build_mesh_job(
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
        let n = mesh.support.nodes().len();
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
            .filter(|t| {
                t.search.digest(&t.support) == mesh.extra.search.digest(&mesh.support)
                    && t.values.len() == n
            });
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
                search: mesh.extra.search.clone(),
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
}
