//! Matrix-free port of `loop_interpolation`'s `FiniteDifferenceInterpolator`.
//!
//! Ports the ingredients that make the original interesting to reimplement
//! in Rust -- trilinear value/gradient/norm/tangent/interface constraints,
//! isotropic curvature regularisation, centred second-derivative border regularisation,
//! anisotropic directional regularisation -- on a
//! `StructuredGrid`, and solves the resulting weighted least squares system
//! with conjugate gradient on the normal equations, entirely through
//! [`Stencil`]/[`EdgeStencil`] operators (see `stencil.rs`) and dense
//! per-constraint row storage instead of building any sparse matrix. Box
//! (inequality) constraints -- value-bound (`add_value_inequality_constraint`)
//! and pairwise-ordering (`add_inequality_pair_constraint`, e.g.
//! stratigraphic ordering) -- are also matrix-free, stored the same "own
//! row(s), accumulate into the shared operator" way as every equality
//! constraint family. The ADMM solver of the `admm` module solves them; see
//! `Inequalities.md` for the design rationale.
//!
//! Anisotropic directional regularisation
//! ([`FiniteDifferenceInterpolator::add_directional_regularisation`]) is the
//! generic primitive fold interpolation's anisotropic smoothing is built
//! from (the Rust analogue of the Python
//! `minimise_directional_gradient_change`): it penalises the directional
//! second derivative `(v.grad)^2 f = 0` at every interior node for a
//! caller-supplied per-node direction field `v`, weighting the six curvature
//! families by a per-node `comp_w = [vx^2, vy^2, vz^2, 2vxvy, 2vxvz, 2vyvz]`
//! instead of one uniform scalar. Since per-node weights can't use the fused
//! single-kernel fast path (`build_combined_kernel` requires a uniform
//! weight), this goes through its own unfused accumulation pass -- see
//! `Stencil::accumulate_normal_weighted_into`/`diagonal_weighted`. Left out on
//! purpose (unlike the Python class): the fold-frame geometry itself (deriving
//! direction vectors from a fold's scalar fields) and column scaling. Column
//! scaling slots into the same `apply_normal_operator` / `rhs` accumulation
//! pattern used here if it's added later.

mod constraints;
mod kernel;
mod linalg;
mod operator;
mod rows;

use crate::PAR_MIN_LEN;
use crate::cg::{CgResult, conjugate_gradient_preconditioned};
use crate::class_stencil::ClassKernels;
use crate::error::{BoundKind, CoreError, ViolatedConstraint};
use crate::grid::StructuredGrid3D;
use crate::memory::MemTracker;
use crate::par::*;
use crate::scalar::Scalar;
use crate::stencil::{
    EdgeStencil, Stencil, dxx, dxy, dxz, dyy, dyz, dzz, edge_backward, edge_forward,
};
use kernel::{
    KernelTap, ShellTables, build_border_stencils, build_combined_kernel, build_shell_indices,
    coeff_at,
};
use linalg::{norm3, orthonormal_basis, scale3, solve_tridiagonal_line};
use rows::{
    InequalityPairConstraint, InequalityPointConstraint, PairConstraint, PointConstraint,
    accumulate_pair_constraints_normal, accumulate_point_constraints_normal, ineq_pair_row_value,
    ineq_point_row_value, pair_constraints_diagonal, point_constraints_diagonal,
    point_constraints_rhs,
};
use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

/// Number of curvature-regularisation stencil families (dxx, dyy, dzz, dxy,
/// dxz, dyz). `apply_normal_operator_into` computes all six per grid node in
/// a single fused rayon pass (see below) rather than looping over families
/// and dispatching a separate parallel pass per family: on a modest-sized
/// grid, thread-pool coordination overhead for a small parallel task can
/// dwarf the O(1)-taps-per-node arithmetic it's doing, so amortising that
/// overhead across all six families in one dispatch (instead of twelve --
/// forward and adjoint, times six) is what actually makes this fast.
const N_FAMILIES: usize = 6;

/// Return the factor for the weight of each tie of an interface with `n` points.
///
/// Ties between every pair of `n` points pull each point `n` times as hard as the ties to one
/// point, and a row uses the square of its weight. Two points have only one pair.
pub(crate) fn interface_tie_scale(n: usize) -> f64 {
    if n > 2 { (n as f64).sqrt() } else { 1.0 }
}

/// Nodes and coefficients of a row that ties two points together, with the weight in the
/// coefficients. The first 8 entries are the cell of the first point.
pub(crate) type LongRow = ([usize; 16], [f64; 16]);

/// Banded representation of the pointwise contribution to `rho Q^T Q`.
#[derive(Debug, Default)]
pub(crate) struct PointBoundStencil {
    bands: Vec<f64>,
    offsets: [isize; 27],
}

impl PointBoundStencil {
    pub(crate) fn bytes(&self) -> u64 {
        (self.bands.len() * size_of::<f64>()) as u64
    }

    fn accumulate<S: Scalar>(&self, x: &[S], out: &mut [S]) {
        for (band, offset) in self.bands.chunks_exact(x.len()).zip(self.offsets) {
            let row = (-offset).max(0) as usize;
            let col = offset.max(0) as usize;
            let len = x.len() - row - col;
            for ((dst, weight), src) in out[row..row + len]
                .iter_mut()
                .zip(&band[row..row + len])
                .zip(&x[col..col + len])
            {
                *dst = S::from_f64(dst.to_f64() + weight * src.to_f64());
            }
        }
    }
}

/// Dense Cholesky factorisation of a small SPD matrix `a` (row-major, `n x
/// n`): returns the lower-triangular factor `L` (same row-major layout)
/// with `A = L L^T`, or `None` if a pivot is non-positive.
pub(crate) fn cholesky(a: &[f64], n: usize) -> Option<Vec<f64>> {
    let mut l = vec![0.0; n * n];
    for i in 0..n {
        for j in 0..=i {
            let mut sum = a[i * n + j];
            for k in 0..j {
                sum -= l[i * n + k] * l[j * n + k];
            }
            if i == j {
                if sum <= 0.0 {
                    return None;
                }
                l[i * n + j] = sum.sqrt();
            } else {
                l[i * n + j] = sum / l[j * n + j];
            }
        }
    }
    Some(l)
}

/// Solve `A y = b` given `A`'s Cholesky factor `l` (see [`cholesky`]), via
/// forward + back substitution.
pub(crate) fn cholesky_solve(l: &[f64], n: usize, b: &[f64]) -> Vec<f64> {
    let mut y = vec![0.0; n];
    for i in 0..n {
        let mut sum = b[i];
        for k in 0..i {
            sum -= l[i * n + k] * y[k];
        }
        y[i] = sum / l[i * n + i];
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        let mut sum = y[i];
        for k in (i + 1)..n {
            sum -= l[k * n + i] * x[k];
        }
        x[i] = sum / l[i * n + i];
    }
    x
}

#[derive(Debug, Clone, Copy)]
pub struct RegularisationWeights {
    pub dxx: f64,
    pub dyy: f64,
    pub dzz: f64,
    pub dxy: f64,
    pub dxz: f64,
    pub dyz: f64,
}

impl Default for RegularisationWeights {
    fn default() -> Self {
        Self {
            dxx: 1.0,
            dyy: 1.0,
            dzz: 1.0,
            dxy: 1.0,
            dxz: 1.0,
            dyz: 1.0,
        }
    }
}

/// Border (centred second-derivative `[1, -2, 1]`) regularisation weights,
/// one per axis, matching the Python `interpolation_weights["dx"/"dy"/"dz"]`.
#[derive(Debug, Clone, Copy)]
pub struct BorderRegularisationWeights {
    pub dx: f64,
    pub dy: f64,
    pub dz: f64,
}

impl Default for BorderRegularisationWeights {
    fn default() -> Self {
        Self {
            dx: 1.0,
            dy: 1.0,
            dz: 1.0,
        }
    }
}

/// Which preconditioner [`FiniteDifferenceInterpolator::solve_with`] uses.
/// `Jacobi` is the original plain-diagonal preconditioner (cheap, always
/// applicable, kept as the default so existing callers are unaffected).
/// `BlockJacobiX` solves a small tridiagonal system per x-axis grid line,
/// exactly capturing the `dxx` family's and any x-axis border
/// regularisation's line-local coupling instead of discarding it to the
/// diagonal -- see `dxx_and_border_dx_offdiagonal` for the SPD argument.
/// It degenerates to plain Jacobi's tridiagonal-with-zero-off-diagonal
/// special case whenever there's no such coupling (e.g. `dxx` weight is
/// zero and no x-axis border regularisation is configured), so it is never
/// worse than Jacobi in that sense, only ever adds real information.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PreconditionerKind {
    #[default]
    Jacobi,
    BlockJacobiX,
}

pub struct FiniteDifferenceInterpolator {
    /// The tables below depend on the grid and the weights, so these are private.
    grid: StructuredGrid3D,
    regularisation: RegularisationWeights,
    /// Diagonal Tikhonov damping added to the normal equations so the
    /// system stays positive definite even with sparse/degenerate data
    /// constraints, matching `DiscreteInterpolator.ridge_factor`.
    pub ridge_factor: f64,
    value_constraints: Vec<PointConstraint>,
    gradient_constraints: Vec<PointConstraint>,
    norm_constraints: Vec<PointConstraint>,
    tangent_constraints: Vec<PointConstraint>,
    interface_constraints: Vec<PairConstraint>,
    /// Value-bound inequality rows (see `add_value_inequality_constraint`);
    /// row order here, followed by `pair_inequality_constraints`, is the
    /// fixed order of the ADMM `Q`/`z`/`u`.
    value_inequality_constraints: Vec<InequalityPointConstraint>,
    /// Pairwise-ordering inequality rows (see `add_inequality_pair_constraint`).
    pair_inequality_constraints: Vec<InequalityPairConstraint>,
    stencils: [(Stencil, f64); 6],
    border_stencils: Vec<(EdgeStencil, f64)>,
    /// Fused single-kernel regularisation's combined kernel (see
    /// `build_combined_kernel`/`fused_interior_regularisation_into`);
    /// rebuilt whenever `stencils`'/weights change (`with_regularisation`).
    /// The table is empty until `prepare` (or the first use) builds it.
    combined_kernel: OnceLock<Vec<KernelTap>>,
    /// Row centres (dist to true edge <= 2) / output nodes (dist < 2) / the
    /// former's flat-index inverse -- grid-shape-only, built once (see
    /// `build_shell_indices`). The tables are empty until `prepare` (or the
    /// first use) builds them. `new` does not allocate them.
    shell: OnceLock<ShellTables>,
    /// The 343 per-class regularisation kernels (see `class_stencil.rs`).
    /// `None` inside when the grid has an axis with fewer than 7 nodes.
    /// Built on first use; rebuilt when the weights change.
    class_kernels: OnceLock<Option<ClassKernels>>,
    /// Per-node squared weight for each of the six curvature families
    /// (`[dxx, dyy, dzz, dxy, dxz, dyz]`), accumulated across every
    /// [`add_directional_regularisation`](Self::add_directional_regularisation)
    /// call. `None` until the first such call (lazily allocated so grids that
    /// never use directional regularisation -- i.e. every caller except fold
    /// interpolation -- pay no extra memory or per-iteration cost). Unlike
    /// `stencils`' uniform scalar weights, these vary per grid node, so they
    /// cannot go through the fused single-kernel fast path (which requires a
    /// uniform weight per family -- see `build_combined_kernel`'s docs) and
    /// are instead applied via their own unfused pass, the same way
    /// `border_stencils` are.
    directional_weight2: Option<[Vec<f64>; 6]>,
}

impl FiniteDifferenceInterpolator {
    pub fn new(grid: StructuredGrid3D) -> Self {
        let regularisation = RegularisationWeights::default();
        let stencils = [
            (dxx(), regularisation.dxx),
            (dyy(), regularisation.dyy),
            (dzz(), regularisation.dzz),
            (dxy(), regularisation.dxy),
            (dxz(), regularisation.dxz),
            (dyz(), regularisation.dyz),
        ];
        let border_stencils = build_border_stencils(&grid, BorderRegularisationWeights::default());
        Self {
            grid,
            regularisation,
            ridge_factor: 1e-8,
            value_constraints: Vec::new(),
            gradient_constraints: Vec::new(),
            norm_constraints: Vec::new(),
            tangent_constraints: Vec::new(),
            interface_constraints: Vec::new(),
            value_inequality_constraints: Vec::new(),
            pair_inequality_constraints: Vec::new(),
            stencils,
            border_stencils,
            combined_kernel: OnceLock::new(),
            shell: OnceLock::new(),
            class_kernels: OnceLock::new(),
            directional_weight2: None,
        }
    }

    pub fn with_regularisation(mut self, weights: RegularisationWeights) -> Self {
        self.regularisation = weights;
        self.stencils = [
            (dxx(), weights.dxx),
            (dyy(), weights.dyy),
            (dzz(), weights.dzz),
            (dxy(), weights.dxy),
            (dxz(), weights.dxz),
            (dyz(), weights.dyz),
        ];
        // The weights changed, so the old kernels are not valid. Drop them.
        self.combined_kernel = OnceLock::new();
        self.class_kernels = OnceLock::new();
        self
    }

    /// Build the tables of the regularisation operator: the class kernels,
    /// or (for a grid with an axis of fewer than 7 nodes, or with
    /// directional regularisation) the shell tables and the combined
    /// kernel. Call it once before a solve. A second call does nothing.
    /// The grid-sized shell lookup is counted by `tracker`.
    #[allow(dead_code)]
    pub(crate) fn prepare(&mut self, tracker: &mut MemTracker) -> Result<(), CoreError> {
        self.ensure_tables(tracker)
    }

    /// As `prepare`, but it takes `&self`. The tables use `OnceLock`.
    fn ensure_tables(&self, tracker: &mut MemTracker) -> Result<(), CoreError> {
        if self.class_kernels().is_some() {
            return Ok(());
        }
        if self.shell.get().is_none() {
            let tables = build_shell_indices(&self.grid, tracker)?;
            // If another thread set the tables first, keep that value.
            let _ = self.shell.set(tables);
        }
        self.kernel();
        Ok(())
    }

    /// The shell tables. Built without a budget if `prepare` did not run.
    fn shell(&self) -> &ShellTables {
        self.shell.get_or_init(|| {
            build_shell_indices(&self.grid, &mut MemTracker::new(None))
                .expect("shell tables must fit in memory")
        })
    }

    /// The combined kernel. Built on first use.
    fn kernel(&self) -> &[KernelTap] {
        self.combined_kernel
            .get_or_init(|| build_combined_kernel(&self.stencils, &self.grid))
    }

    /// The class kernels, if the operator can use them: every axis has at
    /// least 7 nodes and there is no directional regularisation. Built on
    /// first use.
    fn class_kernels(&self) -> Option<&ClassKernels> {
        if self.directional_weight2.is_some() {
            return None;
        }
        self.class_kernels
            .get_or_init(|| ClassKernels::build(&self.grid, &self.stencils, &self.border_stencils))
            .as_ref()
    }

    pub fn with_border_regularisation(mut self, weights: BorderRegularisationWeights) -> Self {
        self.border_stencils = build_border_stencils(&self.grid, weights);
        self.class_kernels = OnceLock::new();
        self
    }

    /// The grid of the interpolator.
    pub fn grid(&self) -> &StructuredGrid3D {
        &self.grid
    }

    pub fn dof(&self) -> usize {
        self.grid.n_nodes()
    }

    /// Bytes held by the interpolator's own tables: the shell lookup, the
    /// shell index lists, the directional weights (if any) and the combined
    /// kernel. It counts the capacity of each table. It does not count the
    /// constraint records or the vectors made during a solve.
    pub fn table_bytes(&self) -> usize {
        let directional = self
            .directional_weight2
            .as_ref()
            .map_or(0, |w| w.iter().map(|v| v.capacity()).sum::<usize>())
            * std::mem::size_of::<f64>();
        // Before `prepare` the tables are not built, so they count 0 bytes.
        let shell = self.shell.get().map_or(0, |s| {
            (s.lookup.capacity() + s.rows.capacity() + s.outputs.capacity())
                * std::mem::size_of::<u32>()
        });
        let kernel = self
            .combined_kernel
            .get()
            .map_or(0, |k| k.capacity() * std::mem::size_of::<KernelTap>());
        let class = self
            .class_kernels
            .get()
            .and_then(|k| k.as_ref())
            .map_or(0, ClassKernels::bytes);
        shell + directional + kernel + class
    }

    /// Solve for the node values with Jacobi-preconditioned, matrix-free
    /// conjugate gradient. Convenience wrapper around
    /// [`solve_with`](Self::solve_with) fixed to
    /// [`PreconditionerKind::Jacobi`], kept so existing callers (Rust and
    /// Python) don't need to know about `PreconditionerKind` at all.
    pub fn solve(&self, max_iter: usize, tol: f64) -> CgResult {
        self.solve_with(max_iter, tol, PreconditionerKind::Jacobi)
    }

    /// Solve for the node values with matrix-free conjugate gradient, using
    /// `kind` to choose the preconditioner (see [`PreconditionerKind`]). No
    /// sparse matrix is ever built, and -- since `apply`/`precondition`
    /// write into caller-supplied buffers -- the only allocations for the
    /// whole solve are `rhs`, `diag`, the shared `apply` scratch buffer,
    /// `BlockJacobiX`'s off-diagonal + Thomas-algorithm scratch (only built
    /// if that variant is requested), and conjugate gradient's own five
    /// `dof`-length vectors; nothing is (re)allocated per iteration.
    pub fn solve_with(&self, max_iter: usize, tol: f64, kind: PreconditionerKind) -> CgResult {
        self.solve_with_tracked(max_iter, tol, kind, &mut MemTracker::new(None))
            .expect("solve must fit in memory")
    }

    /// As [`solve_with`](Self::solve_with). It builds the tables first (like
    /// `prepare`) and counts the rhs, diagonal, scratch and line buffers with
    /// `tracker`. It returns an error, not an abort, if a buffer is too big.
    pub(crate) fn solve_with_tracked(
        &self,
        max_iter: usize,
        tol: f64,
        kind: PreconditionerKind,
        tracker: &mut MemTracker,
    ) -> Result<CgResult, CoreError> {
        // This function takes `&self`, so it uses the `OnceLock` path of `prepare`.
        self.ensure_tables(tracker)?;
        let rhs = self.try_rhs(tracker)?;
        let diag = self.try_diagonal(tracker)?;
        let mut scratch: Vec<f64> = tracker.try_zeroed(self.scratch_len())?;

        let apply = |x: &[f64], out: &mut [f64]| {
            self.apply_normal_operator_into(x, &mut scratch, out);
        };

        match kind {
            PreconditionerKind::Jacobi => {
                let precondition = |r: &[f64], out: &mut [f64]| {
                    out.par_iter_mut()
                        .zip(r.par_iter())
                        .zip(diag.par_iter())
                        .with_min_len(PAR_MIN_LEN)
                        .for_each(|((o, ri), di)| {
                            *o = if *di > 0.0 { ri / di } else { *ri };
                        });
                };
                Ok(conjugate_gradient_preconditioned(
                    apply,
                    precondition,
                    &rhs,
                    None,
                    max_iter,
                    tol,
                ))
            }
            PreconditionerKind::BlockJacobiX => {
                let nx = self.grid.nsteps[0];
                let offdiag = self.dxx_and_border_dx_offdiagonal();
                let mut cprime: Vec<f64> = tracker.try_zeroed(self.dof())?;
                let precondition = |r: &[f64], out: &mut [f64]| {
                    out.par_chunks_mut(nx)
                        .zip(cprime.par_chunks_mut(nx))
                        .enumerate()
                        .with_min_len(PAR_MIN_LEN)
                        .for_each(|(line, (out_chunk, cprime_chunk))| {
                            let base = line * nx;
                            let r_chunk = &r[base..base + nx];
                            let d_chunk = &diag[base..base + nx];
                            let e_chunk = &offdiag[base..base + nx];
                            solve_tridiagonal_line(
                                d_chunk,
                                e_chunk,
                                r_chunk,
                                cprime_chunk,
                                out_chunk,
                            );
                        });
                };
                Ok(conjugate_gradient_preconditioned(
                    apply,
                    precondition,
                    &rhs,
                    None,
                    max_iter,
                    tol,
                ))
            }
        }
    }

    /// Evaluate the solved field at arbitrary points via trilinear
    /// interpolation. Points outside the grid are returned as `NaN`.
    pub fn evaluate(&self, c: &[f64], points: &[[f64; 3]]) -> Vec<f64> {
        points
            .iter()
            .map(|p| match self.grid.trilinear_coeffs(*p) {
                Some((idx, coefs)) => idx.iter().zip(coefs.iter()).map(|(i, w)| w * c[*i]).sum(),
                None => f64::NAN,
            })
            .collect()
    }

    /// Evaluate the solved field's gradient at arbitrary (world-space)
    /// points via the trilinear gradient shape function. Points outside the
    /// grid are returned as `[NaN; 3]`.
    pub fn evaluate_gradient(&self, c: &[f64], points: &[[f64; 3]]) -> Vec<[f64; 3]> {
        points
            .iter()
            .map(|p| match self.grid.trilinear_gradient(*p) {
                Some((idx, grad)) => {
                    let mut local = [0.0; 3];
                    for axis in 0..3 {
                        local[axis] = idx
                            .iter()
                            .zip(grad.iter())
                            .map(|(i, g)| c[*i] * g[axis])
                            .sum();
                    }
                    local
                }
                None => [f64::NAN; 3],
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
