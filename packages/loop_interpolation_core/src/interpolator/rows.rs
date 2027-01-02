//! The constraint rows and their products.

use super::*;

/// A single (row-normalised) linear constraint over the 8 trilinear corner
/// dofs of one point: `coefs . x[indices] = value`, weighted by `weight`.
/// Used for value, gradient-orthogonal, norm, and tangent constraints alike
/// -- they only differ in how `coefs`/`value` are built (see
/// `add_value_constraint`, `build_orthogonal_constraint`,
/// `add_norm_constraint`), not in how they're accumulated into the normal
/// equations.
pub(super) struct PointConstraint {
    pub(super) indices: [usize; 8],
    pub(super) coefs: [f64; 8],
    pub(super) value: f64,
    pub(super) weight: f64,
}

/// A single (row-normalised) linear constraint tying two points' trilinear
/// corner dofs together: `coefs_a . x[indices_a] - coefs_b . x[indices_b] =
/// 0`, weighted by `weight`. Used for interface (equal-value) constraints.
pub(super) struct PairConstraint {
    /// First 8 entries are point A's corner indices, next 8 are point B's.
    pub(super) indices: [usize; 16],
    /// Row-normalised combined coefficients: point A's value coefs followed
    /// by the *negated* point B's value coefs.
    pub(super) coefs: [f64; 16],
    pub(super) weight: f64,
}

// The sums run in f64. Only the stored vector values use the type S.
pub(super) fn accumulate_point_constraints_normal<S: Scalar>(
    constraints: &[PointConstraint],
    x: &[S],
    out: &mut [S],
) {
    for c in constraints {
        let mut row_value = 0.0;
        for k in 0..8 {
            row_value += c.coefs[k] * x[c.indices[k]].to_f64();
        }
        let scaled = c.weight * c.weight * row_value;
        for k in 0..8 {
            let o = &mut out[c.indices[k]];
            *o = S::from_f64(o.to_f64() + scaled * c.coefs[k]);
        }
    }
}

pub(super) fn point_constraints_rhs<S: Scalar>(constraints: &[PointConstraint], out: &mut [S]) {
    for c in constraints {
        let scaled = c.weight * c.weight * c.value;
        for k in 0..8 {
            let o = &mut out[c.indices[k]];
            *o = S::from_f64(o.to_f64() + scaled * c.coefs[k]);
        }
    }
}

pub(super) fn point_constraints_diagonal(constraints: &[PointConstraint], diag: &mut [f64]) {
    for c in constraints {
        let w2 = c.weight * c.weight;
        for k in 0..8 {
            diag[c.indices[k]] += w2 * c.coefs[k] * c.coefs[k];
        }
    }
}

pub(super) fn accumulate_pair_constraints_normal<S: Scalar>(
    constraints: &[PairConstraint],
    x: &[S],
    out: &mut [S],
) {
    for c in constraints {
        let mut row_value = 0.0;
        for k in 0..16 {
            row_value += c.coefs[k] * x[c.indices[k]].to_f64();
        }
        let scaled = c.weight * c.weight * row_value;
        for k in 0..16 {
            let o = &mut out[c.indices[k]];
            *o = S::from_f64(o.to_f64() + scaled * c.coefs[k]);
        }
    }
}

pub(super) fn pair_constraints_diagonal(constraints: &[PairConstraint], diag: &mut [f64]) {
    for c in constraints {
        let w2 = c.weight * c.weight;
        for k in 0..16 {
            diag[c.indices[k]] += w2 * c.coefs[k] * c.coefs[k];
        }
    }
}

/// A single box (inequality) constraint over the 8 trilinear corner dofs of
/// one point: `lower <= coefs . x[indices] <= upper`. Used for value-bound
/// inequality constraints (see `add_value_inequality_constraint`).
///
/// `coefs`/`lower`/`upper` already have both the row's L2 normalisation
/// *and* `weight` folded in (`scale = weight / norm`, applied uniformly to
/// `coefs`, `lower`, and `upper` -- see `add_value_inequality_constraint`),
/// unlike the equality [`PointConstraint`]/[`PairConstraint`] families, which
/// keep `weight` separate and square it in at accumulation time. Folding it
/// in here instead keeps the ADMM box-projection z-update
/// (`z = clip(Q x + u, lower, upper)`) a single elementwise op against a flat
/// per-row bound pair, with no separate per-row weight to thread through the
/// ADMM state (`z`/`u`) -- `weight` only ever needs to scale this row's
/// contribution to `Q`/the bounds once, at constraint-build time, since a
/// positive rescaling of both a row and its bounds together leaves the
/// constraint it encodes (`lower_raw <= raw_row_value <= upper_raw`)
/// unchanged.
pub(super) struct InequalityPointConstraint {
    pub(super) indices: [usize; 8],
    pub(super) coefs: [f64; 8],
    pub(super) lower: f64,
    pub(super) upper: f64,
}

/// As [`InequalityPointConstraint`], but over the *difference* of two
/// points' trilinear corner dofs (`coefs_a . x[indices_a] - coefs_b .
/// x[indices_b]`), bounded to `[lower, upper]` instead of forced to zero --
/// the pairwise-ordering case (see `add_inequality_pair_constraint`), e.g.
/// stratigraphic ordering (`lower = -inf`, `upper = 0` encodes "unit A's
/// value must not exceed unit B's").
pub(super) struct InequalityPairConstraint {
    /// First 8 entries are point A's corner indices, next 8 are point B's.
    pub(super) indices: [usize; 16],
    /// Row-normalised, weight-scaled combined coefficients: point A's value
    /// coefs followed by the *negated* point B's value coefs (see
    /// [`PairConstraint::coefs`]'s doc comment for the same layout).
    pub(super) coefs: [f64; 16],
    pub(super) lower: f64,
    pub(super) upper: f64,
}

#[inline]
pub(super) fn ineq_point_row_value<S: Scalar>(c: &InequalityPointConstraint, x: &[S]) -> f64 {
    let mut v = 0.0;
    for k in 0..8 {
        v += c.coefs[k] * x[c.indices[k]].to_f64();
    }
    v
}

#[inline]
pub(super) fn ineq_pair_row_value<S: Scalar>(c: &InequalityPairConstraint, x: &[S]) -> f64 {
    let mut v = 0.0;
    for k in 0..16 {
        v += c.coefs[k] * x[c.indices[k]].to_f64();
    }
    v
}
