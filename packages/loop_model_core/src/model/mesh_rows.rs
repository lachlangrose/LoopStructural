//! Constraint rows of a mesh job.

use crate::mesh::{Order, TetraSupport, p2};
use crate::model::build::{Data, FoldJob, Grid, Job, MeshJob, Reference, Table};
use crate::model::fold::{FoldDirections, deformed_orientation, fold_norm_target};
use crate::model::{Model, PAR_MIN_POINTS};

type V3 = [f64; 3];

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
        return crate::fault::pool::pool(threads)
            .install(|| (0..n).into_par_iter().map(&f).collect());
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
fn to_local_vector(g: &Grid, v: V3) -> V3 {
    match g.local_rotation {
        Some(r) => std::array::from_fn(|i| (0..3).map(|j| r[i][j] * v[j]).sum()),
        None => v,
    }
}

/// Rotate a local vector into the world frame (`R^T v`).
fn to_world_vector(g: &Grid, v: V3) -> V3 {
    match g.local_rotation {
        Some(r) => std::array::from_fn(|i| (0..3).map(|j| r[j][i] * v[j]).sum()),
        None => v,
    }
}

/// Move a local point to the world frame.
fn to_world_point(g: &Grid, p: V3) -> V3 {
    let w = to_world_vector(g, p);
    match g.local_origin {
        Some(o) => std::array::from_fn(|i| w[i] + o[i]),
        None => w,
    }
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
    let w = &mesh.weights;
    let mut blocks: Vec<RowBlock> = vec![];
    let mut warnings = vec![];
    if w.cgw > 0.0 {
        match s.order {
            Order::P1 => blocks.extend(edge_jumps_p1(s, w.cgw, None, "edge jump", threads)),
            Order::P2 => {
                blocks.extend(edge_jumps_p2(s, w.cgw, threads));
                blocks.extend(steepness(s, w.steepness, threads));
            }
        }
    }
    blocks.extend(gradient_rows(s, &data.gradient, w.gpw, threads));
    blocks.extend(norm_rows(s, &data.normal, w.npw, threads));
    blocks.extend(value_rows(s, &data.value, w.cpw, threads));
    blocks.extend(tangent_rows(s, &data.tangent, w.tpw, threads));
    if let Some(f) = &mesh.fold {
        let missing = f.geometry.frame.iter().any(|r| match r {
            Reference::Feature(i) => !matches!(view.features.get(*i), Some(Some(_))),
            Reference::FaultMember { .. } => false,
        });
        if missing {
            warnings.push("fold rows skipped: a fold frame feature is not in the model".into());
        } else {
            match s.order {
                Order::P1 => {
                    fold_rows_p1(view, job, s, f, data, threads, &mut blocks, &mut warnings)
                }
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
    w: f64,
    vectors: Option<&[V3]>,
    name: &str,
    threads: usize,
) -> Option<RowBlock> {
    let f = s.faces.as_ref()?;
    let n = s.width();
    let rows = par_map(f.pairs.len(), threads, |i| {
        let [a, b] = f.pairs[i].map(|e| e as usize);
        let nv = vectors.map_or(f.normals[i], |v| v[i]);
        let dt = s.shape_derivatives(a, s.barycentre(a));
        let dn = s.shape_derivatives(b, s.barycentre(b));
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
fn edge_jumps_p2(s: &TetraSupport, w: f64, threads: usize) -> Vec<RowBlock> {
    let Some(f) = &s.faces else { return vec![] };
    let Some((q, pts, wts)) = &f.quadrature else {
        return vec![];
    };
    let n = s.width();
    (0..*q)
        .filter_map(|i| {
            let rows = par_map(f.pairs.len(), threads, |k| {
                let [a, b] = f.pairs[k].map(|e| e as usize);
                let o = (k * q + i) * 3;
                let p = [pts[o], pts[o + 1], pts[o + 2]];
                let ct = contract(&s.shape_derivatives(a, p), f.normals[k], n);
                let cn = contract(&s.shape_derivatives(b, p), f.normals[k], n).map(|x| -x);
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
fn steepness(s: &TetraSupport, w: f64, threads: usize) -> Vec<RowBlock> {
    let Some(f) = &s.faces else { return vec![] };
    // An element with 4 shared faces has 4 neighbours.
    let mut count = vec![0u8; s.n_elements()];
    for p in &f.pairs {
        count[p[0] as usize] += 1;
        count[p[1] as usize] += 1;
    }
    let inner: Vec<usize> = (0..count.len()).filter(|&e| count[e] == 4).collect();
    let d2 = par_map(inner.len(), threads, |k| p2::shape_d2(s, inner[k]));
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
fn gradient_rows(s: &TetraSupport, t: &Table, gpw: f64, threads: usize) -> Option<RowBlock> {
    let r = table_rows(t, 7);
    let n = s.width();
    let items = par_map(r.len(), threads, |i| {
        let l = s.locate(point(r[i]))?;
        let d = s.shape_derivatives(l.element, point(r[i]));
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
fn norm_rows(s: &TetraSupport, t: &Table, npw: f64, threads: usize) -> Option<RowBlock> {
    let r = table_rows(t, 7);
    let n = s.width();
    let items = par_map(r.len(), threads, |i| {
        let l = s.locate(point(r[i]))?;
        Some((l.element, s.shape_derivatives(l.element, point(r[i])), i))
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
fn value_rows(s: &TetraSupport, t: &Table, cpw: f64, threads: usize) -> Option<RowBlock> {
    let r = table_rows(t, 5);
    let n = s.width();
    let rows = par_map(r.len(), threads, |i| {
        let l = s.locate(point(r[i]))?;
        let a = s.shape(l.element, point(r[i]));
        Some(Row::new(
            &[(s.element(l.element), &a[..n])],
            r[i][3],
            cpw * r[i][4],
        ))
    });
    block("value", n, rows.into_iter().flatten())
}

/// Port of `add_tangent_constraints`. P1 normalises the vector and weights by the volume.
fn tangent_rows(s: &TetraSupport, t: &Table, tpw: f64, threads: usize) -> Option<RowBlock> {
    let r = table_rows(t, 7);
    let n = s.width();
    let rows = par_map(r.len(), threads, |i| {
        let l = s.locate(point(r[i]))?;
        let d = s.shape_derivatives(l.element, point(r[i]));
        let mut v = vector(r[i]);
        let mut w = tpw * r[i][6];
        if s.order == Order::P1 {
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
        .map(|&p| to_world_point(&job.grid, p))
        .collect();
    let (a, b, c) = deformed_orientation(view, &f.geometry, &world, threads);
    let conv =
        |v: Vec<V3>| -> Vec<V3> { v.iter().map(|&x| to_local_vector(&job.grid, x)).collect() };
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
            let p = to_world_point(&job.grid, point(r));
            let v = to_world_vector(&job.grid, vector(r));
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
    let grad = par_map(ne, threads, |e| s.shape_derivatives(e, bc[e]));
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
    if let (Some(reg), Some(faces)) = (fw.regularisation, &s.faces)
        && reg.iter().any(|&w| w != 0.0)
    {
        let centres: Vec<V3> = faces
            .nodes
            .iter()
            .map(|t| {
                std::array::from_fn(|c| {
                    (s.nodes[t[0] as usize][c]
                        + s.nodes[t[1] as usize][c]
                        + s.nodes[t[2] as usize][c])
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
    let rule = p2::tet_quadrature(fw.sample_rule);
    let q = rule.len();
    let n = s.width();
    let pts = par_map(s.n_elements() * q, threads, |i| {
        let v: Vec<V3> = s.element(i / q)[..4]
            .iter()
            .map(|&k| s.nodes[k as usize])
            .collect();
        let b = rule[i % q].0;
        std::array::from_fn(|c| b[0] * v[0][c] + b[1] * v[1][c] + b[2] * v[2][c] + b[3] * v[3][c])
    });
    let (dir, axis, dgz) = local_directions(view, job, f, &pts, threads);
    let grad = par_map(pts.len(), threads, |i| s.shape_derivatives(i / q, pts[i]));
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
