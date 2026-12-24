//! V-cycle preconditioner of the conjugate gradient solver.
//!
//! The support grid stays matrix-free. Each coarser grid has a step of two cells and
//! keeps its operator `P^T A P` as a 5 x 5 x 5 stencil for each node, where `P` is the
//! trilinear interpolation from the coarse grid. The smoother is one damped Jacobi step
//! before and one after the coarse correction, so the preconditioner is symmetric. The
//! coarsest grid is solved with a dense Cholesky factor.

use crate::cg::dot_s;
use crate::error::CoreError;
use crate::interpolator::{FiniteDifferenceInterpolator, LongRow, cholesky, cholesky_solve};
use crate::memory::MemTracker;
use crate::par::*;
use crate::scalar::Scalar;

/// Entries of a stencil.
const W: usize = 125;
/// The grids stop at this number of nodes or less.
const DIRECT_NODES: usize = 400;
/// Vectors with fewer entries for each task are not split.
const MIN_LEN: usize = 4096;
/// Lines of nodes for each parallel task.
const MIN_LINES: usize = 16;
/// Products for the estimate of the largest eigenvalue.
const POWER_STEPS: usize = 15;

type Dims = [usize; 3];

fn count(n: Dims) -> usize {
    n[0] * n[1] * n[2]
}

/// Grid with a step of two cells. The last node can be one cell outside the grid, so
/// that every step is the same. An axis with 4 nodes or less stays as it is.
fn coarse_dims(n: Dims) -> Dims {
    n.map(|n| if n > 4 { (n - 1).div_ceil(2) + 1 } else { n })
}

/// Fine node `i` as up to two coarse nodes with weights.
fn parents(i: usize, halved: bool) -> [(usize, f64); 2] {
    if !halved {
        [(i, 1.0), (i, 0.0)]
    } else if i.is_multiple_of(2) {
        [(i / 2, 1.0), (i / 2, 0.0)]
    } else {
        [(i / 2, 0.5), (i / 2 + 1, 0.5)]
    }
}

/// Coarse node `c` as up to three fine nodes with weights.
fn children(c: usize, nf: usize, halved: bool) -> impl Iterator<Item = (usize, f64)> {
    let list = if halved {
        [
            (2 * c, 1.0),
            ((2 * c).wrapping_sub(1), 0.5),
            (2 * c + 1, 0.5),
        ]
    } else {
        [(c, 1.0), (usize::MAX, 0.0), (usize::MAX, 0.0)]
    };
    list.into_iter().filter(move |(i, _)| *i < nf)
}

/// `x += P xc`.
fn prolong_add<S: Scalar>(xc: &[f64], nc: Dims, x: &mut [S], nf: Dims) {
    let half = [0, 1, 2].map(|a| nc[a] != nf[a]);
    x.par_chunks_mut(nf[0])
        .enumerate()
        .with_min_len(MIN_LINES)
        .for_each(|(line, out)| {
            let (j, k) = (line % nf[1], line / nf[1]);
            let mut buf = vec![0.0; nc[0]];
            for (kc, wk) in parents(k, half[2]) {
                for (jc, wj) in parents(j, half[1]) {
                    let w = wk * wj;
                    if w != 0.0 {
                        let base = nc[0] * (jc + nc[1] * kc);
                        for (b, v) in buf.iter_mut().zip(&xc[base..base + nc[0]]) {
                            *b += w * v;
                        }
                    }
                }
            }
            for (i, o) in out.iter_mut().enumerate() {
                let [(a, wa), (b, wb)] = parents(i, half[0]);
                *o = S::from_f64(o.to_f64() + wa * buf[a] + wb * buf[b]);
            }
        });
}

/// `rc = P^T r`.
fn restrict<S: Scalar>(r: &[S], nf: Dims, rc: &mut [f64], nc: Dims) {
    let half = [0, 1, 2].map(|a| nc[a] != nf[a]);
    rc.par_chunks_mut(nc[0])
        .enumerate()
        .with_min_len(MIN_LINES)
        .for_each(|(line, out)| {
            let (j, k) = (line % nc[1], line / nc[1]);
            let mut buf = vec![0.0; nf[0]];
            for (kf, wk) in children(k, nf[2], half[2]) {
                for (jf, wj) in children(j, nf[1], half[1]) {
                    let base = nf[0] * (jf + nf[1] * kf);
                    for (b, v) in buf.iter_mut().zip(&r[base..base + nf[0]]) {
                        *b += wk * wj * v.to_f64();
                    }
                }
            }
            for (i, o) in out.iter_mut().enumerate() {
                *o = children(i, nf[0], half[0]).map(|(f, w)| w * buf[f]).sum();
            }
        });
}

/// Operator with a 5 x 5 x 5 stencil. Entry `(line * W + offset) * nx + i`.
#[derive(Debug)]
struct StencilMatrix {
    n: Dims,
    a: Vec<f64>,
}

impl StencilMatrix {
    /// `P^T A P`, from products of `A` with sums of coarse shape functions that do
    /// not overlap. `A` must couple only nodes that are at most 2 cells apart.
    fn galerkin(
        op: &mut dyn FnMut(&[f64], &mut [f64]),
        nf: Dims,
        n: Dims,
        tracker: &mut MemTracker,
    ) -> Result<Self, CoreError> {
        let mut a: Vec<f64> = tracker.try_zeroed(W * count(n))?;
        let mut x: Vec<f64> = tracker.try_zeroed(count(nf))?;
        let mut y: Vec<f64> = tracker.try_zeroed(count(nf))?;
        let mut e: Vec<f64> = tracker.try_zeroed(count(n))?;
        let mut yc: Vec<f64> = tracker.try_zeroed(count(n))?;
        for color in 0..W {
            let c = [color % 5, color / 5 % 5, color / 25];
            if (0..3).any(|d| c[d] >= n[d]) {
                continue;
            }
            e.fill(0.0);
            for k in (c[2]..n[2]).step_by(5) {
                for j in (c[1]..n[1]).step_by(5) {
                    for i in (c[0]..n[0]).step_by(5) {
                        e[i + n[0] * (j + n[1] * k)] = 1.0;
                    }
                }
            }
            x.fill(0.0);
            prolong_add(&e, n, &mut x, nf);
            op(&x, &mut y);
            restrict(&y, nf, &mut yc, n);
            a.par_chunks_mut(W * n[0])
                .enumerate()
                .with_min_len(16)
                .for_each(|(line, a)| {
                    let (j, k) = (line % n[1], line / n[1]);
                    // Position 0..5 in the stencil of the coloured node near this one.
                    let near = |p: usize, d: usize| {
                        let o = (c[d] + 5 + 2 - p % 5) % 5;
                        (p + o >= 2 && p + o - 2 < n[d]).then_some(o)
                    };
                    if let (Some(oj), Some(ok)) = (near(j, 1), near(k, 2)) {
                        for i in 0..n[0] {
                            if let Some(oi) = near(i, 0) {
                                a[(oi + 5 * (oj + 5 * ok)) * n[0] + i] = yc[line * n[0] + i];
                            }
                        }
                    }
                });
        }
        tracker.release(16 * (count(nf) + count(n)) as u64);
        Ok(Self { n, a })
    }

    fn apply(&self, x: &[f64], y: &mut [f64]) {
        let [nx, ny, nz] = self.n;
        y.par_chunks_mut(nx)
            .enumerate()
            .with_min_len(8)
            .for_each(|(line, y)| {
                let (j, k) = (line % ny, line / ny);
                let a = &self.a[line * W * nx..(line + 1) * W * nx];
                y.fill(0.0);
                for ok in 0..5 {
                    for oj in 0..5 {
                        if k + ok < 2 || k + ok - 2 >= nz || j + oj < 2 || j + oj - 2 >= ny {
                            continue;
                        }
                        let base = nx * (j + oj - 2 + ny * (k + ok - 2));
                        let x = &x[base..base + nx];
                        for oi in 0..5usize {
                            let o = (oi + 5 * (oj + 5 * ok)) * nx;
                            let a = &a[o..o + nx];
                            let (from, to) = (2usize.saturating_sub(oi), (nx + 2 - oi).min(nx));
                            if from >= to {
                                continue;
                            }
                            let x = &x[from + oi - 2..to + oi - 2];
                            for ((y, a), x) in y[from..to].iter_mut().zip(&a[from..to]).zip(x) {
                                *y += a * x;
                            }
                        }
                    }
                }
            });
    }

    fn diagonal(&self) -> Vec<f64> {
        let nx = self.n[0];
        (0..count(self.n))
            .map(|p| self.a[(p / nx * W + 62) * nx + p % nx])
            .collect()
    }
}

/// `y += sum of sign * q (q . x)` over the rows `q`.
fn add_rows(rows: &[LongRow], sign: f64, x: &[f64], y: &mut [f64]) {
    for (nodes, coefs) in rows {
        let value: f64 = nodes.iter().zip(coefs).map(|(i, c)| c * x[*i]).sum();
        for (i, c) in nodes.iter().zip(coefs) {
            y[*i] += sign * value * c;
        }
    }
}

/// The row `q P` on the coarse grid. The 8 corners of a fine cell are in one coarse
/// cell, so each half of the row stays 8 corners of a cell.
fn coarse_row(row: &LongRow, nf: Dims, nc: Dims) -> LongRow {
    let half = [0, 1, 2].map(|a| nc[a] != nf[a]);
    let ijk = |p: usize| [p % nf[0], p / nf[0] % nf[1], p / nf[0] / nf[1]];
    let mut out = ([0; 16], [0.0; 16]);
    for part in 0..2 {
        let range = 8 * part..8 * part + 8;
        let low = [0, 1, 2].map(|a| {
            let first = row.0[range.clone()].iter().map(|p| ijk(*p)[a]).min();
            first.unwrap_or(0) / if half[a] { 2 } else { 1 }
        });
        for c in 0..8 {
            let [i, j, k] = [low[0] + c % 2, low[1] + c / 2 % 2, low[2] + c / 4];
            out.0[8 * part + c] = i + nc[0] * (j + nc[1] * k);
        }
        for q in range {
            let node = ijk(row.0[q]);
            for (i, wi) in parents(node[0], half[0]) {
                for (j, wj) in parents(node[1], half[1]) {
                    for (k, wk) in parents(node[2], half[2]) {
                        let w = wi * wj * wk;
                        if w != 0.0 {
                            let c = (i - low[0]) + 2 * (j - low[1]) + 4 * (k - low[2]);
                            out.1[8 * part + c] += w * row.1[q];
                        }
                    }
                }
            }
        }
    }
    out
}

/// Weights `omega / diag` of a Jacobi step that damps the part of the spectrum of
/// `D^-1 A` from a quarter of the largest eigenvalue to the largest eigenvalue.
fn jacobi_weights<S: Scalar>(
    op: &mut dyn FnMut(&[f64], &mut [f64]),
    diag: &[f64],
    tracker: &mut MemTracker,
) -> Result<Vec<S>, CoreError> {
    let mut v: Vec<f64> = tracker.try_zeroed(diag.len())?;
    let mut y: Vec<f64> = tracker.try_zeroed(diag.len())?;
    for (i, v) in v.iter_mut().enumerate() {
        *v = ((i + 1) as f64 * 0.618_034).fract() - 0.5;
    }
    let mut top = 1.0;
    for _ in 0..POWER_STEPS {
        op(&v, &mut y);
        for (y, d) in y.iter_mut().zip(diag) {
            *y /= if *d > 0.0 { *d } else { 1.0 };
        }
        top = y.iter().map(|y| y * y).sum::<f64>().sqrt().max(1e-300);
        for (v, y) in v.iter_mut().zip(&y) {
            *v = y / top;
        }
    }
    tracker.release(16 * diag.len() as u64);
    // The estimate is a little low, so take 10 percent more.
    let omega = 1.0 / (0.625 * 1.1 * top);
    let mut w: Vec<S> = tracker.try_zeroed(diag.len())?;
    for (w, d) in w.iter_mut().zip(diag) {
        *w = S::from_f64(if *d > 0.0 { omega / d } else { omega });
    }
    Ok(w)
}

/// `x = w b`.
fn first_step<S: Scalar>(w: &[S], b: &[S], x: &mut [S]) {
    x.par_iter_mut()
        .zip(w.par_iter())
        .zip(b.par_iter())
        .with_min_len(MIN_LEN)
        .for_each(|((x, w), b)| *x = S::from_f64(w.to_f64() * b.to_f64()));
}

/// `x += w (b - ax)`.
fn last_step<S: Scalar>(w: &[S], b: &[S], ax: &[S], x: &mut [S]) {
    x.par_iter_mut()
        .zip(w.par_iter())
        .zip(b.par_iter())
        .zip(ax.par_iter())
        .with_min_len(MIN_LEN)
        .for_each(|(((x, w), b), a)| {
            *x = S::from_f64(x.to_f64() + w.to_f64() * (b.to_f64() - a.to_f64()));
        });
}

/// `r = b - r`.
fn residual<S: Scalar>(b: &[S], r: &mut [S]) {
    r.par_iter_mut()
        .zip(b.par_iter())
        .with_min_len(MIN_LEN)
        .for_each(|(r, b)| *r = S::from_f64(b.to_f64() - r.to_f64()));
}

/// Bytes that the preconditioner needs for a cube with `dof` nodes and `long` rows that
/// tie two points together.
pub(crate) fn estimate_bytes(dof: u64, long: u64) -> u64 {
    let mut n = [(dof as f64).cbrt().ceil() as usize; 3];
    let row = std::mem::size_of::<LongRow>() as u64;
    // `w`, `r` and `z` of the support grid, its long rows, and the dense factor.
    let mut bytes = 24 * dof + row * long + 8 * (DIRECT_NODES * DIRECT_NODES) as u64;
    while coarse_dims(n) != n {
        n = coarse_dims(n);
        // The stencil, and `w`, `b`, `x` and `r`.
        bytes += (8 * (W + 4) * count(n)) as u64 + row * long;
        if count(n) <= DIRECT_NODES {
            break;
        }
    }
    bytes
}

/// A coarse grid.
#[derive(Debug)]
struct Level {
    a: StencilMatrix,
    /// Rows that couple two cells at any distance. They are not in the stencil.
    rows: Vec<LongRow>,
    w: Vec<f64>,
    b: Vec<f64>,
    x: Vec<f64>,
    r: Vec<f64>,
}

impl Level {
    fn new(
        a: StencilMatrix,
        rows: Vec<LongRow>,
        tracker: &mut MemTracker,
    ) -> Result<Self, CoreError> {
        let mut diag = a.diagonal();
        for (nodes, coefs) in &rows {
            for (i, c) in nodes.iter().zip(coefs) {
                diag[*i] += c * c;
            }
        }
        let mut op = |x: &[f64], y: &mut [f64]| {
            a.apply(x, y);
            add_rows(&rows, 1.0, x, y);
        };
        let w = jacobi_weights(&mut op, &diag, tracker)?;
        let n = diag.len();
        Ok(Self {
            w,
            b: tracker.try_zeroed(n)?,
            x: tracker.try_zeroed(n)?,
            r: tracker.try_zeroed(n)?,
            a,
            rows,
        })
    }

    /// `r = A x`.
    fn product(&mut self) {
        self.a.apply(&self.x, &mut self.r);
        add_rows(&self.rows, 1.0, &self.x, &mut self.r);
    }

    /// Lower Cholesky factor of the operator.
    fn factor(&self) -> Option<Vec<f64>> {
        let n = self.b.len();
        let mut a = vec![0.0; n * n];
        let (mut e, mut y) = (vec![0.0; n], vec![0.0; n]);
        for c in 0..n {
            e[c] = 1.0;
            self.a.apply(&e, &mut y);
            add_rows(&self.rows, 1.0, &e, &mut y);
            e[c] = 0.0;
            for r in 0..n {
                a[r * n + c] = y[r];
            }
        }
        // Data that does not fix the field makes the operator singular, and rounding can
        // then make it indefinite. A small shift is safe in a preconditioner.
        let top = (0..n).map(|i| a[i * n + i]).fold(0.0, f64::max);
        [0.0, 1e-14, 1e-12, 1e-10, 1e-8]
            .into_iter()
            .find_map(|shift| {
                for i in 0..n {
                    a[i * n + i] += shift * top;
                }
                cholesky(&a, n)
            })
    }
}

/// The preconditioner. `S` is the type of the solver vectors; the coarse grids use `f64`.
#[derive(Debug)]
pub(crate) struct VCycle<S: Scalar> {
    n: Dims,
    w: Vec<S>,
    r: Vec<S>,
    /// The result of the last cycle.
    pub(crate) z: Vec<S>,
    levels: Vec<Level>,
    factor: Vec<f64>,
    /// Bytes from the tracker.
    bytes: u64,
}

impl<S: Scalar> VCycle<S> {
    /// Preconditioner of `N + rho Q^T Q`, where `Q` is the rows of the bounds. `None` if
    /// the grid is too small for a coarse grid, or the coarsest operator has no factor.
    pub(crate) fn new(
        interp: &FiniteDifferenceInterpolator,
        rho: f64,
        tracker: &mut MemTracker,
    ) -> Result<Option<Box<Self>>, CoreError> {
        let before = tracker.current();
        let n = interp.grid_dims();
        if coarse_dims(n) == n {
            return Ok(None);
        }
        let long = interp.long_rows(rho);
        let mut scratch: Vec<f64> = tracker.try_zeroed(interp.scratch_len())?;
        let mut op = |x: &[f64], y: &mut [f64]| {
            interp.apply_normal_operator_into(x, &mut scratch, y);
            if rho != 0.0 {
                interp.accumulate_inequality_normal(x, rho, y);
            }
        };
        let mut diag = interp.try_diagonal(tracker)?;
        if rho != 0.0 {
            interp.add_inequality_diagonal(rho, &mut diag);
        }
        let w = jacobi_weights(&mut op, &diag, tracker)?;
        tracker.release(8 * diag.len() as u64);
        drop(diag);

        let mut levels: Vec<Level> = Vec::new();
        let mut fine = n;
        while coarse_dims(fine) != fine && (levels.is_empty() || count(fine) > DIRECT_NODES) {
            let nc = coarse_dims(fine);
            let (a, rows) = match levels.last() {
                None => {
                    let mut near = |x: &[f64], y: &mut [f64]| {
                        op(x, y);
                        add_rows(&long, -1.0, x, y);
                    };
                    (
                        StencilMatrix::galerkin(&mut near, fine, nc, tracker)?,
                        &long,
                    )
                }
                Some(l) => {
                    let mut near = |x: &[f64], y: &mut [f64]| l.a.apply(x, y);
                    (
                        StencilMatrix::galerkin(&mut near, fine, nc, tracker)?,
                        &l.rows,
                    )
                }
            };
            let rows = rows.iter().map(|r| coarse_row(r, fine, nc)).collect();
            levels.push(Level::new(a, rows, tracker)?);
            fine = nc;
        }
        tracker.release(8 * scratch.len() as u64);
        drop(scratch);
        let Some(factor) = levels.last().and_then(Level::factor) else {
            tracker.release(tracker.current() - before);
            return Ok(None);
        };
        let r = tracker.try_zeroed(count(n))?;
        let z = tracker.try_zeroed(count(n))?;
        let bytes = tracker.current() - before;
        Ok(Some(Box::new(Self {
            n,
            w,
            r,
            z,
            levels,
            factor,
            bytes,
        })))
    }

    /// Bytes to give back to the tracker when the preconditioner is dropped.
    pub(crate) fn bytes(&self) -> u64 {
        self.bytes
    }

    /// One cycle: `z = M^-1 b`. `op(v, out)` must write `out = A v`.
    fn cycle(&mut self, op: &mut dyn FnMut(&[S], &mut [S]), b: &[S]) {
        first_step(&self.w, b, &mut self.z);
        op(&self.z, &mut self.r);
        residual(b, &mut self.r);
        let last = self.levels.len() - 1;
        let top = &mut self.levels[0];
        restrict(&self.r, self.n, &mut top.b, top.a.n);
        for l in 0..last {
            let (up, down) = self.levels.split_at_mut(l + 1);
            let (u, d) = (&mut up[l], &mut down[0]);
            first_step(&u.w, &u.b, &mut u.x);
            u.product();
            residual(&u.b, &mut u.r);
            restrict(&u.r, u.a.n, &mut d.b, d.a.n);
        }
        let c = &mut self.levels[last];
        c.x = cholesky_solve(&self.factor, c.b.len(), &c.b);
        for l in (0..last).rev() {
            let (up, down) = self.levels.split_at_mut(l + 1);
            let (u, d) = (&mut up[l], &down[0]);
            prolong_add(&d.x, d.a.n, &mut u.x, u.a.n);
            u.product();
            last_step(&u.w, &u.b, &u.r, &mut u.x);
        }
        let top = &self.levels[0];
        prolong_add(&top.x, top.a.n, &mut self.z, self.n);
        op(&self.z, &mut self.r);
        last_step(&self.w, b, &self.r, &mut self.z);
    }

    /// Next direction of CG: `p = z + (rz / rz_old) p`, or `p = z` without `rz_old`.
    /// Return `rz = r . z`, or `None` if it is not positive. `p` is then not changed.
    pub(crate) fn direction(
        &mut self,
        op: &mut dyn FnMut(&[S], &mut [S]),
        r: &[S],
        p: &mut [S],
        rz_old: Option<f64>,
    ) -> Option<f64> {
        self.cycle(op, r);
        let rz = dot_s(r, &self.z);
        if !(rz > 0.0 && rz.is_finite()) {
            return None;
        }
        let beta = rz_old.map_or(0.0, |old| rz / old);
        p.par_iter_mut()
            .zip(self.z.par_iter())
            .with_min_len(MIN_LEN)
            .for_each(|(p, z)| *p = S::from_f64(z.to_f64() + beta * p.to_f64()));
        Some(rz)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::StructuredGrid3D;

    /// The operator of the first coarse grid must be exactly `P^T A P`, with the rows
    /// that tie distant points together and for odd and even numbers of nodes.
    #[test]
    fn coarse_operator_is_the_galerkin_product() {
        for n in [[9, 9, 9], [10, 8, 11], [12, 4, 7], [6, 5, 14]] {
            let grid = StructuredGrid3D::new([0.0; 3], n, [1.0; 3]);
            let mut interp = FiniteDifferenceInterpolator::new(grid);
            let end = n.map(|n| n as f64 - 1.0);
            let at = |u: [f64; 3]| [u[0] * end[0], u[1] * end[1], u[2] * end[2]];
            interp.add_value_constraint(at([0.3, 0.6, 0.2]), 1.0, 1.0);
            interp.add_norm_constraint(at([0.99, 0.99, 0.99]), [0.0, 0.0, 1.0], 2.0);
            let points = [
                at([0.1, 0.2, 0.9]),
                at([0.95, 0.8, 0.1]),
                at([0.5, 0.99, 0.6]),
            ];
            interp.add_interface_constraints(&points, &[1.0; 3], 3.0, true);
            let (a, b) = (at([0.05, 0.5, 0.5]), at([0.97, 0.4, 0.98]));
            interp.add_inequality_pair_constraint(a, b, 0.0, 1.0, 1.0);
            interp.add_value_inequality_constraint(at([0.7, 0.1, 0.4]), 0.0, 1.0, 1.0);
            let mut tracker = MemTracker::new(None);
            interp.prepare(&mut tracker).unwrap();
            let rho = 0.7;
            assert_eq!(interp.long_rows(rho).len(), 3);
            let m = VCycle::<f64>::new(&interp, rho, &mut tracker);
            let mut m = m.unwrap().expect("the grid has a coarse grid");
            assert_eq!(m.bytes(), estimate_exact(&m));

            let level = &mut m.levels[0];
            for (i, x) in level.x.iter_mut().enumerate() {
                *x = (i as f64 * 0.7548).fract() - 0.5;
            }
            level.product();
            let nc = level.a.n;
            let (mut x, mut y) = (vec![0.0; count(n)], vec![0.0; count(n)]);
            prolong_add(&level.x, nc, &mut x, n);
            let mut scratch = vec![0.0; interp.scratch_len()];
            interp.apply_normal_operator_into(&x, &mut scratch, &mut y);
            interp.accumulate_inequality_normal(&x, rho, &mut y);
            let mut expected = vec![0.0; count(nc)];
            restrict(&y, n, &mut expected, nc);
            for (a, b) in level.r.iter().zip(&expected) {
                assert!((a - b).abs() < 1e-9, "{n:?}: {a} and {b}");
            }
        }
    }

    /// Bytes of the vectors that come from the tracker.
    fn estimate_exact(m: &VCycle<f64>) -> u64 {
        let coarse: usize = m.levels.iter().map(|l| (W + 4) * l.b.len()).sum();
        (8 * (3 * count(m.n) + coarse)) as u64
    }
}
