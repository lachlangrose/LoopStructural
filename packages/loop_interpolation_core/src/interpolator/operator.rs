//! The normal operator, its right-hand side and its diagonal.

use super::*;

impl FiniteDifferenceInterpolator {
    /// `A_data^T W^2 A_data x`, accumulated directly from the stored
    /// trilinear rows -- there are normally far fewer constraints than grid
    /// nodes, so a plain scatter loop (no parallelism, no sparse matrix) is
    /// both simplest and fastest here.
    pub(super) fn accumulate_data_normal<S: Scalar>(&self, x: &[S], out: &mut [S]) {
        accumulate_point_constraints_normal(&self.value_constraints, x, out);
        accumulate_point_constraints_normal(&self.gradient_constraints, x, out);
        accumulate_point_constraints_normal(&self.norm_constraints, x, out);
        accumulate_point_constraints_normal(&self.tangent_constraints, x, out);
        accumulate_pair_constraints_normal(&self.interface_constraints, x, out);
    }

    /// `A_data^T W^2 b`. The `value`, `norm` and gradient rate rows (in the
    /// tangent list) have a nonzero target. Gradient, orthogonal tangent and
    /// interface rows target zero; they are included for symmetry with
    /// `accumulate_data_normal`/`diagonal`.
    pub(super) fn data_rhs(&self, tracker: &mut MemTracker) -> Result<Vec<f64>, CoreError> {
        let mut out: Vec<f64> = tracker.try_zeroed(self.dof())?;
        self.write_data_rhs::<f64>(&mut out);
        Ok(out)
    }

    /// Write the data right-hand side of `N` into `out`.
    /// The function sets `out` to zero first. It makes no new vector.
    /// `out` must have `dof()` entries.
    pub(crate) fn write_data_rhs<S: Scalar>(&self, out: &mut [S]) {
        out.iter_mut().for_each(|v| *v = S::from_f64(0.0));
        self.add_data_rhs(out);
    }

    /// Add the data right-hand side of `N` to `out`.
    pub(super) fn add_data_rhs<S: Scalar>(&self, out: &mut [S]) {
        point_constraints_rhs(&self.value_constraints, out);
        point_constraints_rhs(&self.gradient_constraints, out);
        point_constraints_rhs(&self.norm_constraints, out);
        point_constraints_rhs(&self.tangent_constraints, out);
    }

    /// Required length of the `scratch` buffer passed to
    /// [`apply_normal_operator_into`]: one `A x` slot per regularisation
    /// family, per *boundary-shell row* (see `shell_row_indices`; only these
    /// need the exact two-pass computation now that the deep interior is
    /// handled by the fused single-kernel pass), plus one dof-length buffer
    /// shared (reused sequentially) across the border stencils. The class
    /// kernels need no scratch, so the length is 0 when they apply.
    pub fn scratch_len(&self) -> usize {
        if self.class_kernels().is_some() {
            return 0;
        }
        self.shell().rows.len() * N_FAMILIES + self.dof()
    }

    /// As [`scratch_len`], but shorter: the shell part and the border part
    /// share one region. `apply_normal_operator_into` uses the shell part
    /// first and the border part after it, so the two can overlap. The
    /// length is at least `dof`, so that the final residual check can keep
    /// `rhs` in the buffer. Use it only with the `f32` session and that check.
    /// The class kernels need no scratch, so the length is 0 when they apply.
    pub(crate) fn scratch_len_compact(&self) -> usize {
        if self.class_kernels().is_some() {
            return 0;
        }
        (self.shell().rows.len() * N_FAMILIES).max(self.dof())
    }

    /// As [`scratch_len`], but for [`apply_normal_operator_into_unfused`]
    /// (the reference, pre-fusion computation): one `A x` slot per family
    /// per grid node (not just shell rows), plus the same border-stencil
    /// buffer.
    pub fn scratch_len_unfused(&self) -> usize {
        self.dof() * N_FAMILIES + self.dof()
    }

    /// The six families' `A x`, fused into one parallel pass over grid
    /// nodes (each node computes all six stencil rows in the same closure
    /// call) instead of six separate `Stencil::forward_into` dispatches.
    /// `scratch` is laid out as `dof` contiguous chunks of `N_FAMILIES`,
    /// i.e. `scratch[node * N_FAMILIES + family]`.
    pub(super) fn forward_all_families_into<S: Scalar>(&self, x: &[S], scratch: &mut [S]) {
        let grid = &self.grid;
        let nx = grid.nsteps[0];
        let ny = grid.nsteps[1];
        scratch
            .par_chunks_mut(N_FAMILIES)
            .enumerate()
            .with_min_len(PAR_MIN_LEN)
            .for_each(|(flat, chunk)| {
                let i = flat % nx;
                let j = (flat / nx) % ny;
                let k = flat / (nx * ny);
                for (slot, (stencil, _weight)) in chunk.iter_mut().zip(self.stencils.iter()) {
                    // The sum runs in f64. Only the stored value is S.
                    *slot = if stencil.is_row_active(grid, i, j, k) {
                        S::from_f64(
                            stencil
                                .offsets
                                .iter()
                                .zip(stencil.coeffs.iter())
                                .map(|(d, c)| {
                                    c * x[grid
                                        .neighbour_index(i, j, k, *d)
                                        .expect("row within margin")]
                                    .to_f64()
                                })
                                .sum::<f64>(),
                        )
                    } else {
                        S::default()
                    };
                }
            });
    }

    /// `out += sum_family w_family^2 * S_family^T (A x)`, reading the fused
    /// forward pass's output and fusing all six families' adjoint
    /// (correlation-with-flipped-stencil) contributions into one parallel
    /// pass over grid nodes as well.
    pub(super) fn adjoint_all_families_accumulate_into<S: Scalar>(
        &self,
        scratch: &[S],
        out: &mut [S],
    ) {
        let grid = &self.grid;
        let nx = grid.nsteps[0];
        let ny = grid.nsteps[1];
        out.par_iter_mut()
            .enumerate()
            .with_min_len(PAR_MIN_LEN)
            .for_each(|(flat, o)| {
                let i = flat % nx;
                let j = (flat / nx) % ny;
                let k = flat / (nx * ny);
                let mut acc = 0.0;
                for (family, (stencil, weight)) in self.stencils.iter().enumerate() {
                    if *weight == 0.0 {
                        continue;
                    }
                    let value: f64 = stencil
                        .offsets
                        .iter()
                        .zip(stencil.coeffs.iter())
                        .map(|(d, c)| {
                            let flipped = (-d.0, -d.1, -d.2);
                            match grid.neighbour_index(i, j, k, flipped) {
                                // The source row's (si, sj, sk) is just (i, j, k)
                                // shifted by `flipped`, which `neighbour_index`
                                // already validated as in-bounds -- so recover it
                                // with the same cheap add used to get `src`,
                                // instead of decomposing `src` back via
                                // `node_ijk`'s two divisions + two modulos. This
                                // was the single largest cost in this pass.
                                Some(src) => {
                                    let si = (i as i64 + flipped.0 as i64) as usize;
                                    let sj = (j as i64 + flipped.1 as i64) as usize;
                                    let sk = (k as i64 + flipped.2 as i64) as usize;
                                    if stencil.is_row_active(grid, si, sj, sk) {
                                        c * scratch[src * N_FAMILIES + family].to_f64()
                                    } else {
                                        0.0
                                    }
                                }
                                None => 0.0,
                            }
                        })
                        .sum();
                    acc += weight * weight * value;
                }
                *o += S::from_f64(acc);
            });
    }

    /// The six curvature families' contribution to the normal operator at
    /// every node at distance >= 2 from the true domain edge, computed in a
    /// *single* pass reading `x` once via the combined kernel
    /// (`self.combined_kernel`) instead of the two-pass "forward into
    /// scratch, then adjoint reading scratch" computation
    /// (`forward_all_families_into` + `adjoint_all_families_accumulate_into`,
    /// still used by [`apply_normal_operator_into_unfused`]).
    ///
    /// Correctness: composing two radius-1 stencils (one family's `S^T S`)
    /// is `(S^T S x)[c] = sum_d coeff[d] * (S x)[c-d] = sum_{d1,d2}
    /// coeff[d1]*coeff[d2]*x[c-d1+d2]` -- a translation-invariant
    /// radius-2 stencil in `e = d2-d1` -- *only* when every row the adjoint
    /// step reads from (`c-d1` for every tap `d1`) is itself a fully active
    /// row (full stencil footprint fits, i.e. not within margin 1 of the
    /// true edge). Since `dist(c) >= 2` guarantees `dist(c-d1) >= 1` for
    /// every `|d1| <= 1`, using the deep-interior (dist >= 2) threshold is
    /// exactly the condition under which every family's combination is
    /// valid at every node the fused kernel touches -- matching the
    /// reference Python `_build_fused_cg_regularisation_operator`'s
    /// `_dist_to_true_edge(...) >= 2` cutoff. Nodes at `dist < 2` are left
    /// untouched here (added to as 0) and are fixed up exactly by
    /// [`shell_regularisation_correction_into`].
    ///
    /// Since `dist(c) >= 2` also guarantees every `c + e` for `|e| <= 2`
    /// stays in bounds on every axis, the kernel taps can be applied via
    /// direct (unchecked) flat-index arithmetic instead of
    /// `grid.neighbour_index`'s bounds-checked lookup.
    pub(super) fn fused_interior_regularisation_into<S: Scalar>(&self, x: &[S], out: &mut [S]) {
        let kernel = self.kernel();
        if kernel.is_empty() {
            return;
        }
        let grid = &self.grid;
        let nx = grid.nsteps[0];
        let ny = grid.nsteps[1];
        let nz = grid.nsteps[2];
        out.par_iter_mut()
            .enumerate()
            .with_min_len(PAR_MIN_LEN)
            .for_each(|(flat, o)| {
                let i = flat % nx;
                let j = (flat / nx) % ny;
                let k = flat / (nx * ny);
                let dx = i.min(nx - 1 - i);
                let dy = j.min(ny - 1 - j);
                let dz = k.min(nz - 1 - k);
                if dx.min(dy).min(dz) >= 2 {
                    let flat_i = flat as i64;
                    let mut acc = 0.0;
                    for (flat_offset, coeff) in kernel.iter() {
                        acc += coeff * x[(flat_i + flat_offset) as usize].to_f64();
                    }
                    *o += S::from_f64(acc);
                }
            });
    }

    /// Exact (unfused) computation of the six curvature families'
    /// contribution to the normal operator, restricted to the boundary
    /// shell `fused_interior_regularisation_into` skips: forward-evaluates
    /// only the rows in `shell_row_indices` (dist to true edge <= 2, exactly
    /// the row centres that can ever influence a dist < 2 output -- see
    /// `build_shell_indices`), then adjoint-accumulates only into
    /// `shell_output_indices` (dist < 2). Both passes cost O(boundary
    /// surface area), not O(dof), for any grid where the interior is large
    /// relative to its boundary.
    ///
    /// Mirrors `forward_all_families_into`/`adjoint_all_families_accumulate_into`'s
    /// arithmetic exactly (same row-activity checks, same summation order
    /// per family), just restricted to the shell row/output index sets and
    /// using `shell_row_lookup` instead of a dense `flat * N_FAMILIES`
    /// offset to find a row's scratch slot -- so this produces bit-for-bit
    /// identical values to the unfused computation at every shell node.
    pub(super) fn shell_regularisation_correction_into<S: Scalar>(
        &self,
        x: &[S],
        shell_scratch: &mut [S],
        out: &mut [S],
    ) {
        let shell = self.shell();
        if shell.rows.is_empty() {
            return;
        }
        let grid = &self.grid;

        shell_scratch
            .par_chunks_mut(N_FAMILIES)
            .zip(shell.rows.par_iter())
            .with_min_len(PAR_MIN_LEN)
            .for_each(|(chunk, &flat)| {
                let (i, j, k) = grid.node_ijk(flat as usize);
                for (slot, (stencil, weight)) in chunk.iter_mut().zip(self.stencils.iter()) {
                    *slot = if *weight != 0.0 && stencil.is_row_active(grid, i, j, k) {
                        S::from_f64(
                            stencil
                                .offsets
                                .iter()
                                .zip(stencil.coeffs.iter())
                                .map(|(d, c)| {
                                    c * x[grid
                                        .neighbour_index(i, j, k, *d)
                                        .expect("row within margin")]
                                    .to_f64()
                                })
                                .sum::<f64>(),
                        )
                    } else {
                        S::default()
                    };
                }
            });

        let contributions: Vec<f64> = shell
            .outputs
            .par_iter()
            .with_min_len(PAR_MIN_LEN)
            .map(|&flat| {
                let (i, j, k) = grid.node_ijk(flat as usize);
                let mut acc = 0.0;
                for (family, (stencil, weight)) in self.stencils.iter().enumerate() {
                    if *weight == 0.0 {
                        continue;
                    }
                    let value: f64 = stencil
                        .offsets
                        .iter()
                        .zip(stencil.coeffs.iter())
                        .map(|(d, c)| {
                            let flipped = (-d.0, -d.1, -d.2);
                            match grid.neighbour_index(i, j, k, flipped) {
                                Some(src) => {
                                    let si = (i as i64 + flipped.0 as i64) as usize;
                                    let sj = (j as i64 + flipped.1 as i64) as usize;
                                    let sk = (k as i64 + flipped.2 as i64) as usize;
                                    if stencil.is_row_active(grid, si, sj, sk) {
                                        let pos = shell.lookup[src];
                                        debug_assert!(
                                            pos != u32::MAX,
                                            "shell adjoint referenced a row outside the precomputed shell row set"
                                        );
                                        c * shell_scratch[pos as usize * N_FAMILIES + family]
                                            .to_f64()
                                    } else {
                                        0.0
                                    }
                                }
                                None => 0.0,
                            }
                        })
                        .sum();
                    acc += weight * weight * value;
                }
                acc
            })
            .collect();

        for (&flat, value) in shell.outputs.iter().zip(contributions.iter()) {
            out[flat as usize] += S::from_f64(*value);
        }
    }

    /// The full weighted normal-equations operator, writing into `out` and
    /// using `scratch` (length [`scratch_len`]) as the boundary-shell family
    /// scratch plus the border stencils' (sequentially-reused) scratch:
    /// `N x = (A_data^T W^2 A_data + sum_family w_family^2 S_family^T S_family
    /// + sum_border w_border^2 B^T B + ridge^2 I) x`.
    ///
    /// This is the allocation-free form used inside the CG hot loop (see
    /// `solve`); `scratch`/`out` are reused across every iteration instead
    /// of being (re)allocated. The interior curvature regularisation term is
    /// now computed as one fused single-kernel pass over the deep interior
    /// (`fused_interior_regularisation_into`, reading `x` once) plus a small
    /// exact two-pass correction restricted to the boundary shell
    /// (`shell_regularisation_correction_into`) -- collapsing what used to
    /// be two full-`dof` passes (forward, then adjoint) into roughly one
    /// pass's worth of memory traffic; see [`apply_normal_operator_into_unfused`]
    /// for the reference (pre-fusion) computation this is checked against.
    /// `out`'s initial zeroing and the ridge term are folded into a single
    /// parallel pass (`out[i] = ridge^2 * x[i]`, or zero if there's no ridge
    /// damping) rather than a serial zero pass followed by a separate
    /// serial ridge pass at the end.
    ///
    /// When every axis has at least 7 nodes and there is no directional
    /// regularisation, the regularisation and the ridge term are one sweep
    /// with the per-class kernels (see `class_stencil.rs`), and `scratch` is
    /// not used. The data rows are added after the sweep.
    pub fn apply_normal_operator_into<S: Scalar>(&self, x: &[S], scratch: &mut [S], out: &mut [S]) {
        if let Some(kernels) = self.class_kernels() {
            kernels.apply_into(x, self.ridge_factor * self.ridge_factor, out);
            self.accumulate_data_normal(x, out);
            return;
        }
        if self.ridge_factor != 0.0 {
            let r2 = self.ridge_factor * self.ridge_factor;
            out.par_iter_mut()
                .zip(x.par_iter())
                .with_min_len(PAR_MIN_LEN)
                .for_each(|(o, xi)| *o = S::from_f64(r2 * xi.to_f64()));
        } else {
            out.par_iter_mut()
                .with_min_len(PAR_MIN_LEN)
                .for_each(|o| *o = S::from_f64(0.0));
        }
        self.accumulate_data_normal(x, out);
        // The border part follows the shell part. If the buffer is shorter
        // (see `scratch_len_compact`), the border part starts at 0. This is
        // safe: the shell step is finished before the border steps start,
        // and the border steps read only the entries that they wrote.
        let shell_len = self.shell().rows.len() * N_FAMILIES;
        let dof = self.dof();
        let border_start = if scratch.len() >= shell_len + dof {
            shell_len
        } else {
            0
        };
        self.fused_interior_regularisation_into(x, out);
        self.shell_regularisation_correction_into(x, &mut scratch[..shell_len], out);
        let border_scratch = &mut scratch[border_start..border_start + dof];
        self.accumulate_border_normal_into(x, border_scratch, out);
        self.accumulate_directional_normal_into(x, border_scratch, out);
    }

    /// The six curvature families' contribution to the normal operator from
    /// per-node directional-regularisation weights (see
    /// `add_directional_regularisation`), a no-op if none have been added.
    /// Reuses `scratch` (a `dof`-length buffer, e.g. the same one
    /// `border_stencils` sequentially reuses) as each family's intermediate
    /// `A x` buffer -- safe because `Stencil::forward_into` (unlike
    /// `EdgeStencil::forward_into`) always overwrites every entry of its
    /// output, so no stale data can leak between families.
    pub(super) fn accumulate_directional_normal_into<S: Scalar>(
        &self,
        x: &[S],
        scratch: &mut [S],
        out: &mut [S],
    ) {
        let Some(weight2) = &self.directional_weight2 else {
            return;
        };
        for (family, (stencil, _)) in self.stencils.iter().enumerate() {
            // Same steps as `Stencil::accumulate_normal_weighted_into`,
            // but for any vector element type S. Sums run in f64.
            stencil.forward_into(&self.grid, x, scratch);
            scratch
                .par_iter_mut()
                .zip(weight2[family].par_iter())
                .with_min_len(PAR_MIN_LEN)
                .for_each(|(s, w2)| *s = S::from_f64(s.to_f64() * w2));
            stencil.adjoint_accumulate_into(&self.grid, scratch, 1.0, out);
        }
    }

    /// `out += sum_border w_border^2 B^T B x`. `scratch` holds each
    /// border stencil's `B x` in turn. Same steps as
    /// `EdgeStencil::accumulate_normal_into`, for any vector element type S.
    pub(super) fn accumulate_border_normal_into<S: Scalar>(
        &self,
        x: &[S],
        scratch: &mut [S],
        out: &mut [S],
    ) {
        for (stencil, weight) in &self.border_stencils {
            if *weight == 0.0 {
                continue;
            }
            stencil.forward_into(&self.grid, x, scratch);
            stencil.adjoint_accumulate_into(&self.grid, scratch, weight * weight, out);
        }
    }

    /// Reference (pre-fusion) computation of the normal operator's interior
    /// curvature contribution, using the original "forward all six families
    /// into scratch, then adjoint pass reading scratch" two-pass approach
    /// (`forward_all_families_into` + `adjoint_all_families_accumulate_into`)
    /// unconditionally at every node, instead of
    /// `apply_normal_operator_into`'s fused-interior + exact-shell split.
    /// `scratch` must be at least [`scratch_len_unfused`] long. Kept only
    /// for cross-checking the fused fast path is bit-for-bit-close
    /// equivalent (see the `fused_matches_unfused_*` tests) and for
    /// before/after profiling (see `profile_apply_1e6`/`profile_apply_1e6_unfused`);
    /// not used by `solve()`.
    pub fn apply_normal_operator_into_unfused<S: Scalar>(
        &self,
        x: &[S],
        scratch: &mut [S],
        out: &mut [S],
    ) {
        if self.ridge_factor != 0.0 {
            let r2 = self.ridge_factor * self.ridge_factor;
            out.par_iter_mut()
                .zip(x.par_iter())
                .with_min_len(PAR_MIN_LEN)
                .for_each(|(o, xi)| *o = S::from_f64(r2 * xi.to_f64()));
        } else {
            out.par_iter_mut()
                .with_min_len(PAR_MIN_LEN)
                .for_each(|o| *o = S::from_f64(0.0));
        }
        self.accumulate_data_normal(x, out);
        let (family_scratch, border_scratch) = scratch.split_at_mut(self.dof() * N_FAMILIES);
        self.forward_all_families_into(x, family_scratch);
        self.adjoint_all_families_accumulate_into(family_scratch, out);
        self.accumulate_border_normal_into(x, border_scratch, out);
        self.accumulate_directional_normal_into(x, border_scratch, out);
    }

    /// `N x`, allocating its own output and scratch buffers. Convenience
    /// wrapper around [`apply_normal_operator_into`] for callers outside the
    /// CG hot loop (e.g. tests).
    pub fn apply_normal_operator(&self, x: &[f64]) -> Vec<f64> {
        let mut out = vec![0.0; self.dof()];
        let mut scratch = vec![0.0; self.scratch_len()];
        self.apply_normal_operator_into(x, &mut scratch, &mut out);
        out
    }

    /// `N x` via the reference (pre-fusion) computation -- see
    /// [`apply_normal_operator_into_unfused`]. Allocates its own output and
    /// scratch buffers; only used by tests/benchmarks.
    pub fn apply_normal_operator_unfused(&self, x: &[f64]) -> Vec<f64> {
        let mut out = vec![0.0; self.dof()];
        let mut scratch = vec![0.0; self.scratch_len_unfused()];
        self.apply_normal_operator_into_unfused(x, &mut scratch, &mut out);
        out
    }

    /// Relative residual `|rhs - N x| / |rhs|`, computed in f64.
    /// This is the same value that the CG reports: `rhs` is the data
    /// right-hand side, `N` has the regularisation and data terms, and
    /// the inequality term is not included. The norm in the divisor has
    /// the floor `1e-300`, as in `cg.rs`. The function allocates one
    /// output vector and one scratch buffer (the same size as for one
    /// operator apply). The scratch buffer also holds `rhs` after the
    /// apply. The function builds no matrix.
    pub(crate) fn residual_f64_of(&self, x: &[f64]) -> f64 {
        let n = self.dof();
        let mut out = vec![0.0_f64; n];
        // At least `n` entries, so that the buffer can hold rhs after the apply.
        let mut scratch = vec![0.0_f64; self.scratch_len().max(n)];
        self.apply_normal_operator_into(x, &mut scratch, &mut out);
        // The scratch buffer has at least `n` entries. Reuse it for rhs.
        let rhs = &mut scratch[..n];
        self.write_data_rhs::<f64>(rhs);
        Self::relative_residual(rhs, &out)
    }

    /// As [`residual_f64_of`](Self::residual_f64_of), with a low peak
    /// memory: the scratch buffer has no border part if the problem needs
    /// none. With the class kernels there is no scratch and no `rhs`
    /// vector: `out` becomes `rhs - N x` in place, and then holds `rhs` for
    /// the divisor. The value can differ from `residual_f64_of` in the
    /// last bits.
    pub(crate) fn residual_f64_compact(&self, x: &[f64]) -> f64 {
        let n = self.dof();
        let mut out = vec![0.0_f64; n];
        if self.class_kernels().is_some() {
            self.apply_normal_operator_into(x, &mut [], &mut out);
            out.iter_mut().for_each(|v| *v = -*v);
            self.add_data_rhs(&mut out);
            let r2: f64 = out.iter().map(|v| v * v).sum();
            self.write_data_rhs::<f64>(&mut out);
            let b2: f64 = out.iter().map(|v| v * v).sum();
            return r2.sqrt() / b2.sqrt().max(1e-300);
        }
        let mut scratch = vec![0.0_f64; self.scratch_len_compact().max(n)];
        self.apply_normal_operator_into(x, &mut scratch, &mut out);
        // The scratch buffer has at least `n` entries. Reuse it for rhs.
        let rhs = &mut scratch[..n];
        self.write_data_rhs::<f64>(rhs);
        Self::relative_residual(rhs, &out)
    }

    /// `|rhs - nx| / |rhs|`, with the floor `1e-300` in the divisor.
    pub(super) fn relative_residual(rhs: &[f64], nx: &[f64]) -> f64 {
        let mut r2 = 0.0_f64;
        let mut b2 = 0.0_f64;
        for (b, nx) in rhs.iter().zip(nx.iter()) {
            let d = b - nx;
            r2 += d * d;
            b2 += b * b;
        }
        r2.sqrt() / b2.sqrt().max(1e-300)
    }

    /// Public name for [`residual_f64_of`](Self::residual_f64_of).
    pub fn residual_f64(&self, x: &[f64]) -> f64 {
        self.residual_f64_of(x)
    }

    pub fn rhs(&self) -> Vec<f64> {
        self.try_rhs(&mut MemTracker::new(None))
            .expect("rhs must fit in memory")
    }

    /// As [`rhs`](Self::rhs). The vector is counted by `tracker`.
    pub(crate) fn try_rhs(&self, tracker: &mut MemTracker) -> Result<Vec<f64>, CoreError> {
        self.data_rhs(tracker)
    }

    /// `diag(N)`, the normal operator's diagonal, computed directly (no `N`
    /// ever assembled) for use as a Jacobi preconditioner.
    pub fn diagonal(&self) -> Vec<f64> {
        self.try_diagonal(&mut MemTracker::new(None))
            .expect("diagonal must fit in memory")
    }

    /// As [`diagonal`](Self::diagonal). The vector is counted by `tracker`.
    pub(crate) fn try_diagonal(&self, tracker: &mut MemTracker) -> Result<Vec<f64>, CoreError> {
        let mut diag: Vec<f64> = tracker.try_zeroed(self.dof())?;
        point_constraints_diagonal(&self.value_constraints, &mut diag);
        point_constraints_diagonal(&self.gradient_constraints, &mut diag);
        point_constraints_diagonal(&self.norm_constraints, &mut diag);
        point_constraints_diagonal(&self.tangent_constraints, &mut diag);
        pair_constraints_diagonal(&self.interface_constraints, &mut diag);
        for (stencil, weight) in &self.stencils {
            if *weight == 0.0 {
                continue;
            }
            let w2 = weight * weight;
            let d = stencil.diagonal(&self.grid);
            for (o, di) in diag.iter_mut().zip(d.iter()) {
                *o += w2 * di;
            }
        }
        for (stencil, weight) in &self.border_stencils {
            if *weight == 0.0 {
                continue;
            }
            let w2 = weight * weight;
            let d = stencil.diagonal(&self.grid);
            for (o, di) in diag.iter_mut().zip(d.iter()) {
                *o += w2 * di;
            }
        }
        if let Some(weight2) = &self.directional_weight2 {
            for (family, (stencil, _)) in self.stencils.iter().enumerate() {
                let d = stencil.diagonal_weighted(&self.grid, &weight2[family]);
                for (o, di) in diag.iter_mut().zip(d.iter()) {
                    *o += di;
                }
            }
        }
        if self.ridge_factor != 0.0 {
            let r2 = self.ridge_factor * self.ridge_factor;
            for o in diag.iter_mut() {
                *o += r2;
            }
        }
        Ok(diag)
    }

    /// The exact contribution of the `dxx` family plus any x-axis border
    /// (`dx_lower`/`dx_upper`) regularisation to the normal operator's
    /// x-adjacent off-diagonal entries `N[(i,j,k), (i+1,j,k)]`, one entry
    /// per dof (entry `flat`, for node `(i,j,k)`, is the coupling between
    /// that node and its `i+1` neighbour; the last node on each line has no
    /// `i+1` neighbour and is left at 0). Used to build
    /// `PreconditionerKind::BlockJacobiX`'s per-x-line tridiagonal system
    /// (`diagonal()` supplies the diagonal, this supplies the off-diagonal).
    ///
    /// SPD argument: this is the *principal submatrix* (restriction to one
    /// grid line's dof, i.e. fixed `j, k`, varying `i`) of `dxx`'s and
    /// border-`dx`'s own (each individually PSD, being an `S^T S` operator)
    /// contributions to `N` -- computed with the exact same row-activity
    /// masking `apply_normal_operator` uses (via `is_row_active`), not a
    /// deep-interior approximation, so it is the honest restriction, not an
    /// approximation of it. A principal submatrix of a PSD matrix is itself
    /// PSD, and the direct sum of the resulting per-line blocks (i.e. the
    /// block-diagonal matrix built from `diagonal()` + this off-diagonal) is
    /// therefore PSD; adding the *rest* of `diagonal()` (every other
    /// family's own diagonal, all individually PSD/nonneg) keeps it PSD, and
    /// adding `ridge_factor^2 * I` (strictly positive whenever
    /// `ridge_factor != 0`, the crate's default) makes the sum strictly
    /// positive definite. So `PreconditionerKind::BlockJacobiX` is
    /// guaranteed SPD under the same condition the plain Jacobi
    /// preconditioner already implicitly relies on (a strictly positive
    /// diagonal) -- see `solve_tridiagonal_line`'s fallback for the
    /// degenerate case.
    pub(super) fn dxx_and_border_dx_offdiagonal(&self) -> Vec<f64> {
        let grid = &self.grid;
        let (nx, ny) = (grid.nsteps[0], grid.nsteps[1]);
        let dof = self.dof();
        let mut off = vec![0.0; dof];

        let w_dxx = self.regularisation.dxx;
        if w_dxx != 0.0 && nx >= 2 {
            let dxx_stencil = &self.stencils[0].0;
            let c_m1 = coeff_at(dxx_stencil, (-1, 0, 0));
            let c0 = coeff_at(dxx_stencil, (0, 0, 0));
            let c_p1 = coeff_at(dxx_stencil, (1, 0, 0));
            let w2 = w_dxx * w_dxx;
            off.par_chunks_mut(nx)
                .enumerate()
                .with_min_len(PAR_MIN_LEN)
                .for_each(|(line, chunk)| {
                    let j = line % ny;
                    let k = line / ny;
                    #[allow(clippy::needless_range_loop)]
                    for i in 0..nx - 1 {
                        let active_here = dxx_stencil.is_row_active(grid, i, j, k);
                        let active_next = dxx_stencil.is_row_active(grid, i + 1, j, k);
                        let mut v = 0.0;
                        if active_next {
                            v += c_m1 * c0;
                        }
                        if active_here {
                            v += c0 * c_p1;
                        }
                        chunk[i] += w2 * v;
                    }
                });
        }

        for (stencil, weight) in &self.border_stencils {
            if stencil.axis != 0 || *weight == 0.0 || nx < 2 {
                continue;
            }
            let w2 = weight * weight;
            let c0 = stencil
                .taps
                .iter()
                .find(|(o, _)| *o == 0)
                .map(|(_, c)| *c)
                .unwrap_or(0.0);
            if let Some((_, c_m1)) = stencil.taps.iter().find(|(o, _)| *o == -1) {
                let pair_i = stencil.layer - 1;
                off.par_chunks_mut(nx)
                    .for_each(|chunk| chunk[pair_i] += w2 * c_m1 * c0);
            }
            if let Some((_, c_p1)) = stencil.taps.iter().find(|(o, _)| *o == 1) {
                let pair_i = stencil.layer;
                off.par_chunks_mut(nx)
                    .for_each(|chunk| chunk[pair_i] += w2 * c0 * c_p1);
            }
        }

        off
    }
}
