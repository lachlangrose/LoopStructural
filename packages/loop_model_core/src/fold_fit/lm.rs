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

#[cfg(test)]
mod tests {
    use super::*;

    fn norm(v: &[f64]) -> f64 {
        v.iter().map(|a| a * a).sum::<f64>().sqrt()
    }

    #[test]
    fn linear_function_full_rank() {
        // MINPACK test problem 1: n = 5, m = 10, x0 = 1.
        let (n, m) = (5, 10);
        let f = |x: &[f64], r: &mut [f64]| {
            let sum: f64 = x.iter().sum();
            let t = 2.0 * sum / m as f64 + 1.0;
            for (i, ri) in r.iter_mut().enumerate() {
                *ri = if i < n { x[i] - t } else { -t };
            }
        };
        let res = lmdif(&f, m, &[1.0; 5]);
        assert!((1..=4).contains(&res.info), "info = {}", res.info);
        for xi in &res.x {
            assert!((xi + 1.0).abs() < 1e-10, "x = {:?}", res.x);
        }
        let mut r = vec![0.0; m];
        f(&res.x, &mut r);
        let expected = ((m - n) as f64).sqrt();
        assert!((norm(&r) - expected).abs() < 1e-10);
    }

    #[test]
    fn rosenbrock() {
        let f = |x: &[f64], r: &mut [f64]| {
            r[0] = 10.0 * (x[1] - x[0] * x[0]);
            r[1] = 1.0 - x[0];
        };
        let res = lmdif(&f, 2, &[-1.2, 1.0]);
        assert!((1..=4).contains(&res.info), "info = {}", res.info);
        assert!((res.x[0] - 1.0).abs() < 1e-7, "x = {:?}", res.x);
        assert!((res.x[1] - 1.0).abs() < 1e-7, "x = {:?}", res.x);
    }

    #[test]
    fn fewer_residuals_than_unknowns() {
        let calls = std::cell::Cell::new(0usize);
        let f = |_: &[f64], r: &mut [f64]| {
            calls.set(calls.get() + 1);
            r.fill(0.0);
        };
        let res = lmdif(&f, 2, &[1.0, 2.0, 3.0]);
        assert_eq!(res.info, 0);
        assert_eq!(res.nfev, 0);
        assert_eq!(calls.get(), 0);
    }

    // Python (scipy 1.x, defaults ftol = xtol = 1.49012e-8, gtol = 0,
    // maxfev = 200 * (n + 1), epsfcn = machine epsilon, factor = 100):
    //   t = np.array([0.5 * k for k in range(20)])
    //   y = np.array([3.0*np.sin(0.7*tk+0.3) + 0.5*np.cos(1.4*tk)
    //                 + 0.1*((k*7) % 5 - 2) for k, tk in enumerate(t)])
    //   def f(p): return p[0] + p[1]*np.cos(p[3]*t) + p[2]*np.sin(p[3]*t) - y
    //   x, cov, info, msg, ier = leastsq(f, [0.0, 1.0, 1.0, 0.8], full_output=True)
    //   x = [0.035330666428557304, 0.9424419568960067,
    //        2.8917926295980982, 0.701111045289356]
    //   info['nfev'] = 41, ier = 1
    #[test]
    fn fourier_fit_matches_scipy_leastsq() {
        let y: [f64; 20] = [
            1.1865606199840186,
            2.1979803108503626,
            2.80939652587381,
            2.5747470211800483,
            2.6038832610230767,
            1.9938587622547284,
            1.7812591309831036,
            1.4382391608682836,
            0.4125249265549976,
            -0.31069521993357907,
            -1.6586225456565045,
            -2.4612641722074056,
            -2.9922346800536324,
            -3.5455004089656956,
            -3.0155771032128373,
            -2.4454880358267825,
            -1.0201275625813355,
            0.493497498427846,
            1.334341383290636,
            2.326832970840905,
        ];
        let f = |p: &[f64], r: &mut [f64]| {
            for (k, rk) in r.iter_mut().enumerate() {
                let t = 0.5 * k as f64;
                *rk = p[0] + p[1] * (p[3] * t).cos() + p[2] * (p[3] * t).sin() - y[k];
            }
        };
        let res = lmdif(&f, 20, &[0.0, 1.0, 1.0, 0.8]);
        let expected = [
            0.035330666428557304,
            0.9424419568960067,
            2.8917926295980982,
            0.701111045289356,
        ];
        assert_eq!(res.nfev, 41);
        assert_eq!(res.info, 1);
        for (a, b) in res.x.iter().zip(expected) {
            assert!((a - b).abs() <= 1e-10 * b.abs(), "x = {:?}", res.x);
        }
    }
}
