//! The Levenberg-Marquardt least squares of MINPACK (port of `lmdif`).

/// The result of a MINPACK `lmdif` run.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LmResult {
    pub x: Vec<f64>,
    /// The MINPACK `info` value. 1 to 4 is a success.
    pub info: i32,
    pub nfev: usize,
}

/// Index of the element `(i, j)` of a column-major matrix with leading dimension `ld`.
#[inline]
fn ix(i: usize, j: usize, ld: usize) -> usize {
    i + j * ld
}

/// Euclidean norm of a vector, safe against overflow and underflow (MINPACK `enorm`).
fn enorm(x: &[f64]) -> f64 {
    const RDWARF: f64 = 3.834e-20;
    const RGIANT: f64 = 1.304e19;
    let n = x.len() as f64;
    let agiant = RGIANT / n;
    let (mut s1, mut s2, mut s3) = (0.0_f64, 0.0_f64, 0.0_f64);
    let (mut x1max, mut x3max) = (0.0_f64, 0.0_f64);
    for &xi in x {
        let xabs = xi.abs();
        if xabs > RDWARF && xabs < agiant {
            s2 += xabs * xabs;
        } else if xabs <= RDWARF {
            if xabs <= x3max {
                if xabs != 0.0 {
                    s3 += (xabs / x3max) * (xabs / x3max);
                }
            } else {
                s3 = 1.0 + s3 * (x3max / xabs) * (x3max / xabs);
                x3max = xabs;
            }
        } else if xabs <= x1max {
            s1 += (xabs / x1max) * (xabs / x1max);
        } else {
            s1 = 1.0 + s1 * (x1max / xabs) * (x1max / xabs);
            x1max = xabs;
        }
    }
    if s1 != 0.0 {
        x1max * (s1 + (s2 / x1max) / x1max).sqrt()
    } else if s2 != 0.0 {
        if s2 >= x3max {
            (s2 * (1.0 + (x3max / s2) * (x3max * s3))).sqrt()
        } else {
            (x3max * ((s2 / x3max) + (x3max * s3))).sqrt()
        }
    } else {
        x3max * s3.sqrt()
    }
}

/// QR factorisation with column pivoting of the `m` by `n` matrix `a` (MINPACK `qrfac`).
///
/// On exit the upper triangle of `a` holds `R` and the lower part holds the Householder
/// vectors. `ipvt` is the permutation, `rdiag` the diagonal of `R` and `acnorm` the
/// column norms of the input matrix.
fn qrfac(
    m: usize,
    n: usize,
    a: &mut [f64],
    ipvt: &mut [usize],
    rdiag: &mut [f64],
    acnorm: &mut [f64],
) {
    let mut wa = vec![0.0; n];
    for j in 0..n {
        acnorm[j] = enorm(&a[ix(0, j, m)..ix(0, j, m) + m]);
        rdiag[j] = acnorm[j];
        wa[j] = rdiag[j];
        ipvt[j] = j;
    }
    for j in 0..m.min(n) {
        let mut kmax = j;
        for k in j..n {
            if rdiag[k] > rdiag[kmax] {
                kmax = k;
            }
        }
        if kmax != j {
            for i in 0..m {
                a.swap(ix(i, j, m), ix(i, kmax, m));
            }
            rdiag[kmax] = rdiag[j];
            wa[kmax] = wa[j];
            ipvt.swap(j, kmax);
        }
        let mut ajnorm = enorm(&a[ix(j, j, m)..ix(0, j, m) + m]);
        if ajnorm != 0.0 {
            if a[ix(j, j, m)] < 0.0 {
                ajnorm = -ajnorm;
            }
            for i in j..m {
                a[ix(i, j, m)] /= ajnorm;
            }
            a[ix(j, j, m)] += 1.0;
            for k in j + 1..n {
                let mut sum = 0.0;
                for i in j..m {
                    sum += a[ix(i, j, m)] * a[ix(i, k, m)];
                }
                let temp = sum / a[ix(j, j, m)];
                for i in j..m {
                    a[ix(i, k, m)] -= temp * a[ix(i, j, m)];
                }
                if rdiag[k] != 0.0 {
                    let temp = a[ix(j, k, m)] / rdiag[k];
                    rdiag[k] *= (1.0 - temp * temp).max(0.0).sqrt();
                    let t = rdiag[k] / wa[k];
                    if 0.05 * t * t <= f64::EPSILON {
                        rdiag[k] = enorm(&a[ix(j + 1, k, m)..ix(0, k, m) + m]);
                        wa[k] = rdiag[k];
                    }
                }
            }
        }
        rdiag[j] = -ajnorm;
    }
}

/// Solve `A x = b`, `D x = 0` in the least squares sense, given the QR factorisation of
/// `A` with pivoting (MINPACK `qrsolv`).
///
/// `r` is the `n` by `n` upper triangle with leading dimension `ldr`. It is changed: the
/// strict lower triangle holds the transpose of the strict upper one and the diagonal
/// holds the diagonal of the new `S`, as in MINPACK. `sdiag` receives the diagonal of `S`.
fn qrsolv(
    r: &mut [f64],
    ldr: usize,
    ipvt: &[usize],
    diag: &[f64],
    qtb: &[f64],
    x: &mut [f64],
    sdiag: &mut [f64],
) {
    let n = diag.len();
    let mut wa = vec![0.0; n];
    for j in 0..n {
        for i in j..n {
            r[ix(i, j, ldr)] = r[ix(j, i, ldr)];
        }
        x[j] = r[ix(j, j, ldr)];
        wa[j] = qtb[j];
    }
    for j in 0..n {
        let l = ipvt[j];
        if diag[l] != 0.0 {
            sdiag[j..n].fill(0.0);
            sdiag[j] = diag[l];
            let mut qtbpj = 0.0;
            for k in j..n {
                if sdiag[k] == 0.0 {
                    continue;
                }
                let (sin, cos);
                if r[ix(k, k, ldr)].abs() < sdiag[k].abs() {
                    let cotan = r[ix(k, k, ldr)] / sdiag[k];
                    sin = 0.5 / (0.25 + 0.25 * cotan * cotan).sqrt();
                    cos = sin * cotan;
                } else {
                    let tan = sdiag[k] / r[ix(k, k, ldr)];
                    cos = 0.5 / (0.25 + 0.25 * tan * tan).sqrt();
                    sin = cos * tan;
                }
                r[ix(k, k, ldr)] = cos * r[ix(k, k, ldr)] + sin * sdiag[k];
                let temp = cos * wa[k] + sin * qtbpj;
                qtbpj = -sin * wa[k] + cos * qtbpj;
                wa[k] = temp;
                for i in k + 1..n {
                    let temp = cos * r[ix(i, k, ldr)] + sin * sdiag[i];
                    sdiag[i] = -sin * r[ix(i, k, ldr)] + cos * sdiag[i];
                    r[ix(i, k, ldr)] = temp;
                }
            }
        }
        sdiag[j] = r[ix(j, j, ldr)];
        r[ix(j, j, ldr)] = x[j];
    }
    let mut nsing = n;
    for j in 0..n {
        if sdiag[j] == 0.0 && nsing == n {
            nsing = j;
        }
        if nsing < n {
            wa[j] = 0.0;
        }
    }
    for k in 0..nsing {
        let j = nsing - 1 - k;
        let mut sum = 0.0;
        for i in j + 1..nsing {
            sum += r[ix(i, j, ldr)] * wa[i];
        }
        wa[j] = (wa[j] - sum) / sdiag[j];
    }
    for j in 0..n {
        x[ipvt[j]] = wa[j];
    }
}

/// The QR factor of the Jacobian with the scale `diag`, the input of `lmpar`.
struct Factor<'a> {
    /// The `n` by `n` upper triangle `R` (column-major).
    r: &'a mut [f64],
    /// The leading dimension of `r`.
    ldr: usize,
    /// The column permutation of the factorisation.
    ipvt: &'a [usize],
    /// The diagonal scale matrix `D`.
    diag: &'a [f64],
}

/// Determine the Levenberg-Marquardt parameter `par` (MINPACK `lmpar`).
///
/// `x` receives the step for the final `par` and `sdiag` the diagonal of `S`.
fn lmpar(
    fac: &mut Factor,
    qtb: &[f64],
    delta: f64,
    par: &mut f64,
    x: &mut [f64],
    sdiag: &mut [f64],
) {
    let Factor { r, ldr, ipvt, diag } = fac;
    let (ldr, ipvt, diag) = (*ldr, *ipvt, *diag);
    let n = diag.len();
    let dwarf = f64::MIN_POSITIVE;
    let mut wa1 = vec![0.0; n];
    let mut wa2 = vec![0.0; n];
    let mut nsing = n;
    for j in 0..n {
        wa1[j] = qtb[j];
        if r[ix(j, j, ldr)] == 0.0 && nsing == n {
            nsing = j;
        }
        if nsing < n {
            wa1[j] = 0.0;
        }
    }
    for k in 0..nsing {
        let j = nsing - 1 - k;
        wa1[j] /= r[ix(j, j, ldr)];
        let temp = wa1[j];
        for i in 0..j {
            wa1[i] -= r[ix(i, j, ldr)] * temp;
        }
    }
    for j in 0..n {
        x[ipvt[j]] = wa1[j];
    }
    let mut iter = 0;
    for j in 0..n {
        wa2[j] = diag[j] * x[j];
    }
    let mut dxnorm = enorm(&wa2);
    let mut fp = dxnorm - delta;
    if fp <= 0.1 * delta {
        *par = 0.0;
        return;
    }
    let mut parl = 0.0;
    if nsing == n {
        for j in 0..n {
            let l = ipvt[j];
            wa1[j] = diag[l] * (wa2[l] / dxnorm);
        }
        for j in 0..n {
            let mut sum = 0.0;
            for i in 0..j {
                sum += r[ix(i, j, ldr)] * wa1[i];
            }
            wa1[j] = (wa1[j] - sum) / r[ix(j, j, ldr)];
        }
        let temp = enorm(&wa1);
        parl = ((fp / delta) / temp) / temp;
    }
    for j in 0..n {
        let mut sum = 0.0;
        for i in 0..=j {
            sum += r[ix(i, j, ldr)] * qtb[i];
        }
        wa1[j] = sum / diag[ipvt[j]];
    }
    let gnorm = enorm(&wa1);
    let mut paru = gnorm / delta;
    if paru == 0.0 {
        paru = dwarf / delta.min(0.1);
    }
    *par = par.max(parl).min(paru);
    if *par == 0.0 {
        *par = gnorm / dxnorm;
    }
    loop {
        iter += 1;
        if *par == 0.0 {
            *par = dwarf.max(0.001 * paru);
        }
        let temp = par.sqrt();
        for j in 0..n {
            wa1[j] = temp * diag[j];
        }
        qrsolv(r, ldr, ipvt, &wa1, qtb, x, sdiag);
        for j in 0..n {
            wa2[j] = diag[j] * x[j];
        }
        dxnorm = enorm(&wa2);
        let temp = fp;
        fp = dxnorm - delta;
        if fp.abs() <= 0.1 * delta || (parl == 0.0 && fp <= temp && temp < 0.0) || iter == 10 {
            break;
        }
        for j in 0..n {
            let l = ipvt[j];
            wa1[j] = diag[l] * (wa2[l] / dxnorm);
        }
        for j in 0..n {
            wa1[j] /= sdiag[j];
            let temp = wa1[j];
            for i in j + 1..n {
                wa1[i] -= r[ix(i, j, ldr)] * temp;
            }
        }
        let temp = enorm(&wa1);
        let parc = ((fp / delta) / temp) / temp;
        if fp > 0.0 {
            parl = parl.max(*par);
        }
        if fp < 0.0 {
            paru = paru.min(*par);
        }
        *par = parl.max(*par + parc);
    }
    if iter == 0 {
        *par = 0.0;
    }
}

/// Forward-difference Jacobian (`m` by `n`, column-major) of `f` at `x` (MINPACK `fdjac2`).
///
/// The step of column `j` is `sqrt(max(epsfcn, eps)) * |x_j|`, or that root when `x_j` is 0.
fn fdjac2(
    f: &dyn Fn(&[f64], &mut [f64]),
    m: usize,
    x: &mut [f64],
    fvec: &[f64],
    fjac: &mut [f64],
    epsfcn: f64,
) {
    let eps = epsfcn.max(f64::EPSILON).sqrt();
    let mut wa = vec![0.0; m];
    for j in 0..x.len() {
        let temp = x[j];
        let mut h = eps * temp.abs();
        if h == 0.0 {
            h = eps;
        }
        x[j] = temp + h;
        f(x, &mut wa);
        x[j] = temp;
        for i in 0..m {
            fjac[ix(i, j, m)] = (wa[i] - fvec[i]) / h;
        }
    }
}

/// Minimise the sum of squares of `f(x)` (m residuals) from `x0` with the defaults of
/// `scipy.optimize.leastsq`. `m < x0.len()` gives `info = 0` and no call.
///
/// This is MINPACK `lmdif`: `ftol = xtol = 1.49012e-8`, `gtol = 0`,
/// `maxfev = 200 * (n + 1)`, `epsfcn = f64::EPSILON`, `factor = 100`, `mode = 1`.
pub(crate) fn lmdif(f: &dyn Fn(&[f64], &mut [f64]), m: usize, x0: &[f64]) -> LmResult {
    const FTOL: f64 = 1.49012e-8;
    const XTOL: f64 = 1.49012e-8;
    const GTOL: f64 = 0.0;
    const FACTOR: f64 = 100.0;
    const EPSFCN: f64 = f64::EPSILON;
    let n = x0.len();
    let mut x = x0.to_vec();
    let mut res = LmResult {
        x: x.clone(),
        info: 0,
        nfev: 0,
    };
    if n == 0 || m < n {
        return res;
    }
    let maxfev = 200 * (n + 1);
    let epsmch = f64::EPSILON;
    let mut fvec = vec![0.0; m];
    let mut fjac = vec![0.0; m * n];
    let mut diag = vec![0.0; n];
    let mut qtf = vec![0.0; n];
    let mut ipvt = vec![0usize; n];
    let mut wa1 = vec![0.0; n];
    let mut wa2 = vec![0.0; n];
    let mut wa3 = vec![0.0; n];
    let mut wa4 = vec![0.0; m];
    let mut info = 0;

    f(&x, &mut fvec);
    let mut nfev = 1;
    let mut fnorm = enorm(&fvec);
    let mut par = 0.0;
    let mut iter = 1;
    let mut delta = 0.0;
    let mut xnorm = 0.0;
    'outer: loop {
        fdjac2(f, m, &mut x, &fvec, &mut fjac, EPSFCN);
        nfev += n;
        qrfac(m, n, &mut fjac, &mut ipvt, &mut wa1, &mut wa2);
        if iter == 1 {
            for j in 0..n {
                diag[j] = if wa2[j] == 0.0 { 1.0 } else { wa2[j] };
                wa3[j] = diag[j] * x[j];
            }
            xnorm = enorm(&wa3);
            delta = FACTOR * xnorm;
            if delta == 0.0 {
                delta = FACTOR;
            }
        }
        wa4.copy_from_slice(&fvec);
        for j in 0..n {
            if fjac[ix(j, j, m)] != 0.0 {
                let mut sum = 0.0;
                for i in j..m {
                    sum += fjac[ix(i, j, m)] * wa4[i];
                }
                let temp = -sum / fjac[ix(j, j, m)];
                for i in j..m {
                    wa4[i] += fjac[ix(i, j, m)] * temp;
                }
            }
            fjac[ix(j, j, m)] = wa1[j];
            qtf[j] = wa4[j];
        }
        let mut gnorm: f64 = 0.0;
        if fnorm != 0.0 {
            for j in 0..n {
                let l = ipvt[j];
                if wa2[l] != 0.0 {
                    let mut sum = 0.0;
                    for i in 0..=j {
                        sum += fjac[ix(i, j, m)] * (qtf[i] / fnorm);
                    }
                    gnorm = gnorm.max((sum / wa2[l]).abs());
                }
            }
        }
        if gnorm <= GTOL {
            info = 4;
        }
        if info != 0 {
            break;
        }
        for j in 0..n {
            diag[j] = diag[j].max(wa2[j]);
        }
        loop {
            // wa1: step, wa2: trial x, wa3: scaled step, wa4: trial residuals.
            let mut sdiag = vec![0.0; n];
            let mut fac = Factor {
                r: &mut fjac,
                ldr: m,
                ipvt: &ipvt,
                diag: &diag,
            };
            lmpar(&mut fac, &qtf, delta, &mut par, &mut wa1, &mut sdiag);
            for j in 0..n {
                wa1[j] = -wa1[j];
                wa2[j] = x[j] + wa1[j];
                wa3[j] = diag[j] * wa1[j];
            }
            let pnorm = enorm(&wa3);
            if iter == 1 {
                delta = delta.min(pnorm);
            }
            f(&wa2, &mut wa4);
            nfev += 1;
            let fnorm1 = enorm(&wa4);
            let mut actred = -1.0;
            if 0.1 * fnorm1 < fnorm {
                actred = 1.0 - (fnorm1 / fnorm) * (fnorm1 / fnorm);
            }
            wa3.fill(0.0);
            for j in 0..n {
                let temp = wa1[ipvt[j]];
                for i in 0..=j {
                    wa3[i] += fjac[ix(i, j, m)] * temp;
                }
            }
            let temp1 = enorm(&wa3) / fnorm;
            let temp2 = (par.sqrt() * pnorm) / fnorm;
            let prered = temp1 * temp1 + temp2 * temp2 / 0.5;
            let dirder = -(temp1 * temp1 + temp2 * temp2);
            let ratio = if prered != 0.0 { actred / prered } else { 0.0 };
            if ratio <= 0.25 {
                let mut temp = if actred >= 0.0 {
                    0.5
                } else {
                    0.5 * dirder / (dirder + 0.5 * actred)
                };
                if 0.1 * fnorm1 >= fnorm || temp < 0.1 {
                    temp = 0.1;
                }
                delta = temp * delta.min(pnorm / 0.1);
                par /= temp;
            } else if par == 0.0 || ratio >= 0.75 {
                delta = pnorm / 0.5;
                par *= 0.5;
            }
            if ratio >= 1.0e-4 {
                x.copy_from_slice(&wa2);
                for j in 0..n {
                    wa2[j] = diag[j] * x[j];
                }
                fvec.copy_from_slice(&wa4);
                xnorm = enorm(&wa2);
                fnorm = fnorm1;
                iter += 1;
            }
            if actred.abs() <= FTOL && prered <= FTOL && 0.5 * ratio <= 1.0 {
                info = 1;
            }
            if delta <= XTOL * xnorm {
                info = 2;
            }
            if actred.abs() <= FTOL && prered <= FTOL && 0.5 * ratio <= 1.0 && info == 2 {
                info = 3;
            }
            if info != 0 {
                break 'outer;
            }
            if nfev >= maxfev {
                info = 5;
            }
            if actred.abs() <= epsmch && prered <= epsmch && 0.5 * ratio <= 1.0 {
                info = 6;
            }
            if delta <= epsmch * xnorm {
                info = 7;
            }
            if gnorm <= epsmch {
                info = 8;
            }
            if info != 0 {
                break 'outer;
            }
            if ratio >= 1.0e-4 {
                break;
            }
        }
    }
    res.x = x;
    res.info = info;
    res.nfev = nfev;
    res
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
        // The forward-difference Jacobian limits the accuracy to about 3e-8, and scipy `leastsq` also misses 1e-10 (maintainer decision, spec 025).
        for xi in &res.x {
            assert!((xi + 1.0).abs() <= 1e-7, "x = {:?}", res.x);
        }
        let mut r = vec![0.0; m];
        f(&res.x, &mut r);
        let expected = ((m - n) as f64).sqrt();
        assert!((norm(&r) - expected).abs() <= 1e-7 * expected);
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
        let expected: [f64; 4] = [
            0.035330666428557304,
            0.9424419568960067,
            2.8917926295980982,
            0.701111045289356,
        ];
        assert_eq!(res.nfev, 41);
        assert_eq!(res.info, 1);
        // The forward-difference Jacobian limits the accuracy to about 3e-8, and scipy `leastsq` also misses 1e-10; the check is relative to the largest parameter (maintainer decision, spec 025).
        let scale = expected.iter().fold(0.0_f64, |m, b| m.max(b.abs()));
        for (a, b) in res.x.iter().zip(expected) {
            assert!((a - b).abs() <= 1e-6 * scale, "x = {:?}", res.x);
        }
    }
}
