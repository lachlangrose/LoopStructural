//! The constraints: adding, counting and the bound rows.

use super::*;

impl FiniteDifferenceInterpolator {
    /// Add a scalar value observation at `point` with weight `weight`.
    /// Points outside the grid's bounding box are silently dropped (matching
    /// the Python interpolator's `inside` masking).
    pub fn add_value_constraint(&mut self, point: [f64; 3], value: f64, weight: f64) {
        let Some((indices, raw_coefs)) = self.grid.trilinear_coeffs(point) else {
            return;
        };
        let norm = raw_coefs.iter().map(|c| c * c).sum::<f64>().sqrt();
        if norm <= 0.0 {
            return;
        }
        let coefs = raw_coefs.map(|c| c / norm);
        self.value_constraints.push(PointConstraint {
            indices,
            coefs,
            value: value / norm,
            weight,
        });
    }

    pub fn n_value_constraints(&self) -> usize {
        self.value_constraints.len()
    }

    /// Shared machinery for gradient-orthogonal constraints (`strike . grad
    /// f = 0`, `dip . grad f = 0`, from `add_gradient_constraint`) and
    /// tangent constraints (`v . grad f = 0`, from `add_tangent_constraint`):
    /// both reduce to "one row constraining the field gradient at `point` to
    /// be orthogonal to `vector`", i.e. the Python
    /// `add_gradient_orthogonal_constraints`. `vector` is given in world
    /// space and normalised before being dotted with the trilinear gradient
    /// shape function. `rate` is the target of the derivative along the unit
    /// vector: 0 for an orthogonal row, `|vector|` for a gradient rate row
    /// (`add_gradient_rate_constraint`); the row value is `rate / row_norm`.
    /// `None` if `point` is outside the grid or `vector` is (numerically) zero.
    pub(super) fn build_orthogonal_constraint(
        &self,
        point: [f64; 3],
        vector: [f64; 3],
        rate: f64,
        weight: f64,
    ) -> Option<PointConstraint> {
        let (indices, grad) = self.grid.trilinear_gradient(point)?;
        let v_local = vector;
        let v_norm = norm3(v_local);
        if v_norm <= 0.0 {
            return None;
        }
        let v_unit = scale3(v_local, 1.0 / v_norm);
        let mut raw_coefs = [0.0; 8];
        for c in 0..8 {
            raw_coefs[c] = v_unit[0] * grad[c][0] + v_unit[1] * grad[c][1] + v_unit[2] * grad[c][2];
        }
        let row_norm = raw_coefs.iter().map(|c| c * c).sum::<f64>().sqrt();
        if row_norm <= 0.0 {
            return None;
        }
        let coefs = raw_coefs.map(|c| c / row_norm);
        Some(PointConstraint {
            indices,
            coefs,
            value: rate / row_norm,
            weight,
        })
    }

    /// Add an orientation-data (gradient) constraint at `point`: `normal` is
    /// a (not necessarily unit) vector giving the target gradient
    /// *direction* only (its magnitude is discarded -- use
    /// [`add_norm_constraint`](Self::add_norm_constraint) to also constrain
    /// magnitude). Internally split into two orthogonal directions spanning
    /// the plane perpendicular to `normal` (see
    /// [`orthonormal_basis`]/Python's `get_vectors` strike/dip split), each
    /// constrained to be orthogonal to the field gradient at `point`. Points
    /// outside the grid, or a zero `normal`, are silently dropped.
    pub fn add_gradient_constraint(&mut self, point: [f64; 3], normal: [f64; 3], weight: f64) {
        let n_norm = norm3(normal);
        if n_norm <= 0.0 {
            return;
        }
        let unit = scale3(normal, 1.0 / n_norm);
        let (u, v) = orthonormal_basis(unit);
        if let Some(c) = self.build_orthogonal_constraint(point, u, 0.0, weight) {
            self.gradient_constraints.push(c);
        }
        if let Some(c) = self.build_orthogonal_constraint(point, v, 0.0, weight) {
            self.gradient_constraints.push(c);
        }
    }

    pub fn n_gradient_constraints(&self) -> usize {
        self.gradient_constraints.len()
    }

    /// Add a tangent constraint at `point`: constrains the field gradient to
    /// be orthogonal to the given (arbitrary, not necessarily unit) `vector`
    /// -- a single row, unlike [`add_gradient_constraint`](Self::add_gradient_constraint)'s
    /// two (strike/dip) rows. Points outside the grid, or a zero `vector`,
    /// are silently dropped.
    pub fn add_tangent_constraint(&mut self, point: [f64; 3], vector: [f64; 3], weight: f64) {
        if let Some(c) = self.build_orthogonal_constraint(point, vector, 0.0, weight) {
            self.tangent_constraints.push(c);
        }
    }

    /// Add a gradient rate row at `point`: `(vector/|vector|) . grad f =
    /// |vector|`. Points outside the grid, or a zero `vector`, are silently
    /// dropped.
    pub fn add_gradient_rate_constraint(&mut self, point: [f64; 3], vector: [f64; 3], weight: f64) {
        let rate = norm3(vector);
        if let Some(c) = self.build_orthogonal_constraint(point, vector, rate, weight) {
            self.tangent_constraints.push(c);
        }
    }

    pub fn n_tangent_constraints(&self) -> usize {
        self.tangent_constraints.len()
    }

    /// Add a norm constraint at `point`: constrains each of the 3 gradient
    /// components directly to the corresponding component of
    /// `target_gradient` (given in world space), one row per axis. Unlike
    /// [`add_gradient_constraint`](Self::add_gradient_constraint), this is
    /// non-homogeneous (targets an actual value, not just "= 0"), so it
    /// constrains gradient *magnitude* as well as direction. Points outside
    /// the grid are silently dropped.
    pub fn add_norm_constraint(&mut self, point: [f64; 3], target_gradient: [f64; 3], weight: f64) {
        let Some((indices, grad)) = self.grid.trilinear_gradient(point) else {
            return;
        };
        let target_local = target_gradient;
        for axis in 0..3 {
            let mut raw_coefs = [0.0; 8];
            for c in 0..8 {
                raw_coefs[c] = grad[c][axis];
            }
            let row_norm = raw_coefs.iter().map(|c| c * c).sum::<f64>().sqrt();
            if row_norm <= 0.0 {
                continue;
            }
            let coefs = raw_coefs.map(|c| c / row_norm);
            let value = target_local[axis] / row_norm;
            self.norm_constraints.push(PointConstraint {
                indices,
                coefs,
                value,
                weight,
            });
        }
    }

    pub fn n_norm_constraints(&self) -> usize {
        self.norm_constraints.len()
    }

    /// Add interface (equal-value) constraints: the points in `points` with the same `id`
    /// (compared by bit-exact equality, matching `np.unique`-based grouping on a float id
    /// column) get equal field values. Each point is tied to the first point of its group
    /// that is inside the grid ("star" pairing). Points outside the grid, `NaN` ids, and
    /// groups with fewer than 2 points inside the grid give no rows.
    ///
    /// With `scale_by_count`, the weight of each tie is `weight` times
    /// [`interface_tie_scale`]. This makes a group about as stiff as a tie between every pair
    /// of its points, which is the default of the Python solver. Without it, each tie has
    /// the weight `weight`, as in the Python pair mode "star".
    pub fn add_interface_constraints(
        &mut self,
        points: &[[f64; 3]],
        ids: &[f64],
        weight: f64,
        scale_by_count: bool,
    ) {
        assert_eq!(
            points.len(),
            ids.len(),
            "points and ids must be the same length"
        );
        type Corners = ([usize; 8], [f64; 8]);
        // A `BTreeMap` gives the rows the same order in each run.
        let mut groups: BTreeMap<u64, Vec<Corners>> = BTreeMap::new();
        for (&point, id) in points.iter().zip(ids) {
            if id.is_nan() {
                continue;
            }
            if let Some(cell) = self.grid.trilinear_coeffs(point) {
                groups.entry(id.to_bits()).or_default().push(cell);
            }
        }
        for group in groups.values() {
            let weight = if scale_by_count {
                weight * interface_tie_scale(group.len())
            } else {
                weight
            };
            let (idx_a, coefs_a) = group[0];
            for (idx_b, coefs_b) in &group[1..] {
                let mut indices = [0usize; 16];
                let mut coefs = [0.0f64; 16];
                indices[..8].copy_from_slice(&idx_a);
                indices[8..].copy_from_slice(idx_b);
                for k in 0..8 {
                    coefs[k] = coefs_a[k];
                    coefs[8 + k] = -coefs_b[k];
                }
                let norm = coefs.iter().map(|c| c * c).sum::<f64>().sqrt();
                if norm <= 0.0 {
                    continue;
                }
                for c in coefs.iter_mut() {
                    *c /= norm;
                }
                self.interface_constraints.push(PairConstraint {
                    indices,
                    coefs,
                    weight,
                });
            }
        }
    }

    pub fn n_interface_constraints(&self) -> usize {
        self.interface_constraints.len()
    }

    /// Add an anisotropic directional-regularisation term: penalises the
    /// directional second derivative `(v.grad)^2 f = 0` at every interior
    /// grid node, for a direction field `v` given one (world-space) vector
    /// per grid node in `directions` (length must equal
    /// [`dof`](Self::dof) -- mismatched lengths are silently dropped,
    /// matching every other constraint family's out-of-grid drop
    /// convention). This is the generic primitive fold interpolation's
    /// anisotropic smoothing is built from (see the Python
    /// `FiniteDifferenceInterpolator.minimise_directional_gradient_change`):
    /// callers evaluate their own directional geometry (e.g. a fold frame's
    /// axis/normal/deformed-orientation directions) and pass the resulting
    /// per-node vectors in here.
    ///
    /// Expanding `(v.grad)^2 f` in the six second-derivative families gives
    /// `vx^2 f_xx + vy^2 f_yy + vz^2 f_zz + 2vx*vy f_xy + 2vx*vz f_xz + 2vy*vz
    /// f_yz`, so each family stays independent (no cross-family terms in the
    /// squared residual) -- only its *weight* becomes per-node instead of one
    /// uniform scalar. Multiple calls (e.g. fold's three orthogonal
    /// directions, each with its own weight) accumulate independently: this
    /// method adds `(weight * comp_w_family(node))^2` to that family's
    /// running per-node squared-weight total, exactly as if each call were
    /// its own independent least-squares row set.
    ///
    /// `directions` are used raw (not renormalised), matching the Python
    /// original.
    ///
    /// Unlike the uniform-weight `stencils`, these per-node weights cannot
    /// use the fused single-kernel regularisation fast path (see
    /// `build_combined_kernel`'s docs), so they are accumulated into the
    /// normal operator via their own unfused pass -- see
    /// `apply_normal_operator_into`.
    pub fn add_directional_regularisation(&mut self, directions: &[[f64; 3]], weight: f64) {
        if directions.len() != self.dof() {
            return;
        }
        let dof = self.dof();
        let weight2 = self
            .directional_weight2
            .get_or_insert_with(|| std::array::from_fn(|_| vec![0.0; dof]));
        for (c, dir) in directions.iter().enumerate() {
            let [vx, vy, vz] = *dir;
            let comp_w = [
                vx * vx,
                vy * vy,
                vz * vz,
                2.0 * vx * vy,
                2.0 * vx * vz,
                2.0 * vy * vz,
            ];
            for family in 0..6 {
                let cw = weight * comp_w[family];
                weight2[family][c] += cw * cw;
            }
        }
    }

    /// Add a value-bound inequality constraint at `point`: constrains the
    /// predicted trilinear value there to lie in `[lower, upper]` (instead
    /// of an equality target), weighted by `weight`. Only used by
    /// the ADMM solver (`admm` module) -- [`solve`](Self::solve)/
    /// [`solve_with`](Self::solve_with) never look at inequality rows at all.
    ///
    /// Points outside the grid are silently dropped, matching every other
    /// constraint family. A non-positive `weight` is also silently dropped:
    /// unlike the equality families (which always use `weight^2` and so
    /// don't care about its sign), scaling an inequality row's `coefs` *and*
    /// its `lower`/`upper` bounds by the same factor only preserves the
    /// constraint's meaning if that factor is strictly positive.
    pub fn add_value_inequality_constraint(
        &mut self,
        point: [f64; 3],
        lower: f64,
        upper: f64,
        weight: f64,
    ) {
        if weight <= 0.0 {
            return;
        }
        let Some((indices, raw_coefs)) = self.grid.trilinear_coeffs(point) else {
            return;
        };
        let norm = raw_coefs.iter().map(|c| c * c).sum::<f64>().sqrt();
        if norm <= 0.0 {
            return;
        }
        let scale = weight / norm;
        let coefs = raw_coefs.map(|c| c * scale);
        self.value_inequality_constraints
            .push(InequalityPointConstraint {
                indices,
                coefs,
                lower: lower * scale,
                upper: upper * scale,
            });
    }

    pub fn n_value_inequality_constraints(&self) -> usize {
        self.value_inequality_constraints.len()
    }

    /// Add a pairwise-ordering inequality constraint: constrains the
    /// difference between the predicted trilinear values at `point_a` and
    /// `point_b` (`f(point_a) - f(point_b)`) to lie in `[lower, upper]`.
    /// This is the stratigraphic-ordering case -- e.g. `lower = -inf`,
    /// `upper = 0` encodes "`point_a`'s unit must not be above `point_b`'s",
    /// i.e. `f(point_a) <= f(point_b)`. Only used by
    /// the ADMM solver (`admm` module); see
    /// [`add_value_inequality_constraint`](Self::add_value_inequality_constraint)'s
    /// docs for the drop conditions (either point outside the grid, or
    /// non-positive `weight`), which apply identically here.
    pub fn add_inequality_pair_constraint(
        &mut self,
        point_a: [f64; 3],
        point_b: [f64; 3],
        lower: f64,
        upper: f64,
        weight: f64,
    ) {
        if weight <= 0.0 {
            return;
        }
        let Some((idx_a, coefs_a)) = self.grid.trilinear_coeffs(point_a) else {
            return;
        };
        let Some((idx_b, coefs_b)) = self.grid.trilinear_coeffs(point_b) else {
            return;
        };
        let mut indices = [0usize; 16];
        let mut coefs = [0.0f64; 16];
        indices[..8].copy_from_slice(&idx_a);
        indices[8..].copy_from_slice(&idx_b);
        for k in 0..8 {
            coefs[k] = coefs_a[k];
            coefs[8 + k] = -coefs_b[k];
        }
        let norm = coefs.iter().map(|c| c * c).sum::<f64>().sqrt();
        if norm <= 0.0 {
            return;
        }
        let scale = weight / norm;
        for c in coefs.iter_mut() {
            *c *= scale;
        }
        self.pair_inequality_constraints
            .push(InequalityPairConstraint {
                indices,
                coefs,
                lower: lower * scale,
                upper: upper * scale,
            });
    }

    pub fn n_inequality_pair_constraints(&self) -> usize {
        self.pair_inequality_constraints.len()
    }

    /// Total inequality-constraint row count (value-bound + pairwise-ordering).
    pub fn n_inequality_constraints(&self) -> usize {
        self.value_inequality_constraints.len() + self.pair_inequality_constraints.len()
    }

    /// `Q x`: one entry per inequality-constraint row, in the fixed order
    /// value-bound rows (in add order) then pairwise-ordering rows (in add
    /// order) -- the same order [`inequality_bounds`](Self::inequality_bounds)
    /// and the ADMM `z`/`u` state vectors use.
    pub fn apply_inequality_operator<S: Scalar>(&self, x: &[S]) -> Vec<f64> {
        let mut out = Vec::with_capacity(self.n_inequality_constraints());
        for c in &self.value_inequality_constraints {
            out.push(ineq_point_row_value(c, x));
        }
        for c in &self.pair_inequality_constraints {
            out.push(ineq_pair_row_value(c, x));
        }
        out
    }

    /// `(lower, upper)` bound vectors, in the same row order as
    /// [`apply_inequality_operator`](Self::apply_inequality_operator).
    pub fn inequality_bounds(&self) -> (Vec<f64>, Vec<f64>) {
        let n = self.n_inequality_constraints();
        let mut lower = Vec::with_capacity(n);
        let mut upper = Vec::with_capacity(n);
        for c in &self.value_inequality_constraints {
            lower.push(c.lower);
            upper.push(c.upper);
        }
        for c in &self.pair_inequality_constraints {
            lower.push(c.lower);
            upper.push(c.upper);
        }
        (lower, upper)
    }

    /// Per row: the factor that turns a row violation into field units.
    /// A row is stored with `scale = weight / norm`. The first 8 coefficients
    /// of every row are trilinear weights times `scale`, and trilinear weights
    /// sum to 1. So the sum of the first 8 coefficients is `scale`. The
    /// result is `1 / scale`. Row order is the same as `inequality_bounds`.
    pub(crate) fn inequality_inverse_scales(&self) -> Vec<f64> {
        let inv = |first8: &[f64]| {
            let s: f64 = first8.iter().sum();
            if s > 0.0 { 1.0 / s } else { 1.0 }
        };
        let mut out = Vec::with_capacity(self.n_inequality_constraints());
        for c in &self.value_inequality_constraints {
            out.push(inv(&c.coefs[..8]));
        }
        for c in &self.pair_inequality_constraints {
            out.push(inv(&c.coefs[..8]));
        }
        out
    }

    /// `out += rho * Q^T y`, `y` given in the same row order as
    /// [`apply_inequality_operator`](Self::apply_inequality_operator). Used
    /// for the ADMM x-update rhs term `rho * Q^T (z - u)`.
    pub(crate) fn accumulate_inequality_transpose<S: Scalar>(
        &self,
        y: &[f64],
        rho: f64,
        out: &mut [S],
    ) {
        let mut idx = 0usize;
        for c in &self.value_inequality_constraints {
            let s = rho * y[idx];
            for k in 0..8 {
                let o = &mut out[c.indices[k]];
                *o = S::from_f64(o.to_f64() + s * c.coefs[k]);
            }
            idx += 1;
        }
        for c in &self.pair_inequality_constraints {
            let s = rho * y[idx];
            for k in 0..16 {
                let o = &mut out[c.indices[k]];
                *o = S::from_f64(o.to_f64() + s * c.coefs[k]);
            }
            idx += 1;
        }
    }

    /// `out += rho * Q^T Q x`, accumulated directly (each row is a rank-1
    /// outer product `coefs (coefs . x[indices])`, so this needs no
    /// intermediate `Q x` buffer) -- the inequality-constraint contribution
    /// to the ADMM x-update operator `N + rho * Q^T Q`.
    pub(crate) fn point_bound_stencil(
        &self,
        tracker: &mut MemTracker,
        rho: f64,
    ) -> PointBoundStencil {
        let n = self.dof();
        // Sparse point rows cost less to apply directly. The optional cache
        // must also fit the solver's memory budget.
        if self.n_value_inequality_constraints() < n.saturating_mul(4) {
            return PointBoundStencil::default();
        }
        let Some(len) = n.checked_mul(27) else {
            return PointBoundStencil::default();
        };
        let Ok(mut bands) = tracker.try_zeroed::<f64>(len) else {
            return PointBoundStencil::default();
        };
        let [nx, ny, _] = self.grid.nsteps;
        let offsets = std::array::from_fn(|i| {
            let dx = (i % 3) as isize - 1;
            let dy = (i / 3 % 3) as isize - 1;
            let dz = (i / 9) as isize - 1;
            dx + nx as isize * (dy + ny as isize * dz)
        });
        for c in &self.value_inequality_constraints {
            for (i, (&node, &weight)) in c.indices.iter().zip(&c.coefs).enumerate() {
                for (j, other) in c.coefs.iter().enumerate() {
                    let dx = 1 + (j & 1) - (i & 1);
                    let dy = 1 + (j >> 1 & 1) - (i >> 1 & 1);
                    let dz = 1 + (j >> 2) - (i >> 2);
                    bands[(dx + 3 * dy + 9 * dz) * n + node] += rho * weight * other;
                }
            }
        }
        PointBoundStencil { bands, offsets }
    }

    pub(crate) fn accumulate_inequality_normal<S: Scalar>(&self, x: &[S], rho: f64, out: &mut [S]) {
        self.accumulate_inequality_normal_with_stencil(x, rho, out, &PointBoundStencil::default());
    }

    pub(crate) fn accumulate_inequality_normal_with_stencil<S: Scalar>(
        &self,
        x: &[S],
        rho: f64,
        out: &mut [S],
        stencil: &PointBoundStencil,
    ) {
        if stencil.bands.is_empty() {
            for c in &self.value_inequality_constraints {
                let s = rho * ineq_point_row_value(c, x);
                for k in 0..8 {
                    let o = &mut out[c.indices[k]];
                    *o = S::from_f64(o.to_f64() + s * c.coefs[k]);
                }
            }
        } else {
            stencil.accumulate(x, out);
        }
        for c in &self.pair_inequality_constraints {
            let s = rho * ineq_pair_row_value(c, x);
            for k in 0..16 {
                let o = &mut out[c.indices[k]];
                *o = S::from_f64(o.to_f64() + s * c.coefs[k]);
            }
        }
    }

    /// Number of nodes on each axis.
    pub(crate) fn grid_dims(&self) -> [usize; 3] {
        self.grid.nsteps
    }

    /// The rows of `N + rho Q^T Q` that tie two points together: interface rows and, if
    /// `rho` is not zero, pair bounds.
    pub(crate) fn long_rows(&self, rho: f64) -> Vec<LongRow> {
        let interface = self.interface_constraints.iter();
        let mut rows: Vec<LongRow> = interface
            .map(|c| (c.indices, c.coefs.map(|v| v * c.weight)))
            .collect();
        if rho != 0.0 {
            let bounds = self.pair_inequality_constraints.iter();
            rows.extend(bounds.map(|c| (c.indices, c.coefs.map(|v| v * rho.sqrt()))));
        }
        rows
    }

    /// Identical linear functionals with disjoint intervals certify infeasibility.
    pub(crate) fn has_conflicting_bound(&self, row: &ViolatedConstraint) -> bool {
        macro_rules! conflicts {
            ($rows:expr) => {{
                let rows = $rows;
                let a = &rows[row.index];
                rows.iter().any(|b| {
                    (a.lower > b.upper || b.lower > a.upper)
                        && a.indices == b.indices
                        && a.coefs == b.coefs
                })
            }};
        }
        match row.kind {
            BoundKind::Value => conflicts!(&self.value_inequality_constraints),
            BoundKind::Pair => conflicts!(&self.pair_inequality_constraints),
        }
    }

    /// `diag += rho * diag(Q^T Q)`. As `inequality_diagonal`, but it adds
    /// into `diag` and allocates no new full-size vector.
    pub(crate) fn add_inequality_diagonal(&self, rho: f64, diag: &mut [f64]) {
        for c in &self.value_inequality_constraints {
            for k in 0..8 {
                diag[c.indices[k]] += rho * c.coefs[k] * c.coefs[k];
            }
        }
        for c in &self.pair_inequality_constraints {
            for k in 0..16 {
                diag[c.indices[k]] += rho * c.coefs[k] * c.coefs[k];
            }
        }
    }

    /// Reserve room for `n` more value rows (exact size, no doubling).
    pub(crate) fn reserve_value(&mut self, n: usize) {
        self.value_constraints.reserve_exact(n);
    }

    /// Reserve room for `n` more gradient points (2 rows each).
    pub(crate) fn reserve_gradient(&mut self, n: usize) {
        self.gradient_constraints.reserve_exact(2 * n);
    }

    /// Reserve room for `n` more norm points (3 rows each).
    pub(crate) fn reserve_norm(&mut self, n: usize) {
        self.norm_constraints.reserve_exact(3 * n);
    }

    /// Reserve room for `n` more tangent rows.
    pub(crate) fn reserve_tangent(&mut self, n: usize) {
        self.tangent_constraints.reserve_exact(n);
    }

    /// Reserve room for `n` more interface rows.
    pub(crate) fn reserve_interface(&mut self, n: usize) {
        self.interface_constraints.reserve_exact(n);
    }

    /// Reserve room for `n` more value-bound rows.
    pub(crate) fn reserve_value_inequality(&mut self, n: usize) {
        self.value_inequality_constraints.reserve_exact(n);
    }

    /// Reserve room for `n` more pair-bound rows.
    pub(crate) fn reserve_pair_inequality(&mut self, n: usize) {
        self.pair_inequality_constraints.reserve_exact(n);
    }
}
