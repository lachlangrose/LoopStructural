//! The Levenberg-Marquardt least squares of MINPACK (port of `lmdif`).

/// The result of a MINPACK `lmdif` run.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LmResult {
    pub x: Vec<f64>,
    /// The MINPACK `info` value. 1 to 4 is a success.
    pub info: i32,
    pub nfev: usize,
}

/// Minimise the sum of squares of `f(x)` (m residuals) from `x0` with the defaults of
/// `scipy.optimize.leastsq`. `m < x0.len()` gives `info = 0` and no call.
pub(crate) fn lmdif(_f: &dyn Fn(&[f64], &mut [f64]), _m: usize, _x0: &[f64]) -> LmResult {
    unimplemented!("spec 025 T020")
}
