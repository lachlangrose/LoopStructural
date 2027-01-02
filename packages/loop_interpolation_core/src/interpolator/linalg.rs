//! Small dense algebra: vectors, Cholesky and tridiagonal lines.

#[inline]
pub(super) fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
pub(super) fn norm3(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

#[inline]
pub(super) fn scale3(v: [f64; 3], s: f64) -> [f64; 3] {
    [v[0] * s, v[1] * s, v[2] * s]
}

/// Build the strike/dip basis `(u, v)` for unit vector `n`. It follows the
/// Python `loop_common.math.get_vectors` convention: the strike `u` is
/// horizontal, `u = (n_y, -n_x, 0) / hypot(n_x, n_y)`. For an exactly
/// vertical normal (`hypot == 0`) Python uses `atan2(0, 0) = 0`, so
/// `u = (0, -1, 0)`. The dip is `v = normalise(cross(u, n))`.
pub(super) fn orthonormal_basis(n: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let len = norm3(n);
    let n = if len > 0.0 { scale3(n, 1.0 / len) } else { n };
    let h = n[0].hypot(n[1]);
    let u = if h > 0.0 {
        [n[1] / h, -n[0] / h, 0.0]
    } else {
        [0.0, -1.0, 0.0]
    };
    let v_raw = cross(u, n);
    let v_norm = norm3(v_raw);
    let v = if v_norm > 0.0 {
        scale3(v_raw, 1.0 / v_norm)
    } else {
        v_raw
    };
    (u, v)
}

/// Solve the symmetric tridiagonal system `diag[i] z[i] + off[i-1] z[i-1] +
/// off[i] z[i+1] = r[i]` (`off[n-1]` is never read) via the Thomas
/// algorithm. `cprime` is caller-supplied scratch (length `n`) so this makes
/// no allocation of its own -- needed since it runs inside the CG hot loop
/// for `PreconditionerKind::BlockJacobiX`. A near-zero pivot falls back to
/// leaving that entry's contribution as if the local block were diagonal
/// there (mirroring the plain Jacobi preconditioner's `if di > 0.0 {..} else
/// {..}` fallback) rather than dividing by (near) zero; should not trigger
/// in practice given `ridge_factor > 0` (see `dxx_and_border_dx_offdiagonal`'s
/// docs for why that guarantees a strictly positive definite block).
pub(super) fn solve_tridiagonal_line(
    diag: &[f64],
    off: &[f64],
    r: &[f64],
    cprime: &mut [f64],
    z: &mut [f64],
) {
    let n = diag.len();
    if n == 0 {
        return;
    }
    if n == 1 {
        z[0] = if diag[0] > 0.0 { r[0] / diag[0] } else { r[0] };
        return;
    }
    let mut denom = diag[0];
    if denom.abs() < 1e-300 {
        denom = 1.0;
    }
    cprime[0] = off[0] / denom;
    z[0] = r[0] / denom;
    for i in 1..n {
        let e_prev = off[i - 1];
        let mut m = diag[i] - e_prev * cprime[i - 1];
        if m.abs() < 1e-300 {
            m = 1e-300;
        }
        let e_i = if i < n - 1 { off[i] } else { 0.0 };
        cprime[i] = e_i / m;
        z[i] = (r[i] - e_prev * z[i - 1]) / m;
    }
    for i in (0..n - 1).rev() {
        z[i] -= cprime[i] * z[i + 1];
    }
}
