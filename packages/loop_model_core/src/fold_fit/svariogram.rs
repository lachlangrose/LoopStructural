//! The experimental semivariogram of a rotation profile.

/// The experimental semivariogram of a rotation profile and its wavelength guesses.
#[derive(Debug, Clone, PartialEq)]
pub struct Semivariogram {
    pub lags: Vec<f64>,
    pub variogram: Vec<f64>,
    pub npairs: Vec<f64>,
    /// The result of `find_wavelengths`; the guess is the first value.
    pub wavelengths: Vec<f64>,
}

/// The NumPy `sign`: 0 for 0, NaN for NaN.
fn np_sign(v: f64) -> f64 {
    if v.is_nan() {
        f64::NAN
    } else if v > 0.0 {
        1.0
    } else if v < 0.0 {
        -1.0
    } else {
        0.0
    }
}

/// The NumPy `pairwise_sum` for a contiguous array. The order of the additions is the
/// order of NumPy, so the result is the same bit for bit.
fn pairwise_sum(a: &[f64]) -> f64 {
    let n = a.len();
    if n < 8 {
        let mut res = 0.0;
        for v in a {
            res += v;
        }
        res
    } else if n <= 128 {
        let mut r = [a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7]];
        let mut i = 8;
        while i < n - (n % 8) {
            for (j, rj) in r.iter_mut().enumerate() {
                *rj += a[i + j];
            }
            i += 8;
        }
        let mut res = ((r[0] + r[1]) + (r[2] + r[3])) + ((r[4] + r[5]) + (r[6] + r[7]));
        while i < n {
            res += a[i];
            i += 1;
        }
        res
    } else {
        let mut n2 = n / 2;
        n2 -= n2 % 8;
        pairwise_sum(&a[..n2]) + pairwise_sum(&a[n2..])
    }
}

/// Port of `find_peaks_and_troughs` (NumPy `sign`: 0 for 0; NaN is not equal to anything).
/// The first and last point are always kept. If `x` and `y` have different lengths,
/// only the common length is used (Python raises).
pub(crate) fn peaks_and_troughs(x: &[f64], y: &[f64]) -> (Vec<f64>, Vec<f64>) {
    let n = x.len().min(y.len());
    let mut px = Vec::new();
    let mut py = Vec::new();
    for i in 0..n {
        let keep = if i == 0 || i == n - 1 {
            true
        } else {
            let left = (y[i - 1] - y[i]) / (x[i - 1] - x[i]);
            let right = (y[i] - y[i + 1]) / (x[i] - x[i + 1]);
            np_sign(left) != np_sign(right)
        };
        if keep {
            px.push(x[i]);
            py.push(y[i]);
        }
    }
    (px, py)
}

/// The values of `np.arange(start, stop, step)` for a positive step: `ceil((stop - start) /
/// step)` values. NumPy fills them with `start + k * delta`, where `delta` is
/// `(start + step) - start`.
fn arange(start: f64, stop: f64, step: f64) -> Vec<f64> {
    let len = ((stop - start) / step).ceil();
    if len.is_nan() || len < 1.0 {
        return Vec::new();
    }
    let delta = (start + step) - start;
    (0..len as usize)
        .map(|k| start + k as f64 * delta)
        .collect()
}

/// The most lags that Rust calculates. A larger number of lags comes from data points that
/// are almost equal, and Python does not end with it.
const MAX_LAGS: f64 = 100_000.0;

/// The lags of `initialise_lags` with no step and no nsteps. Python guesses the step as
/// 4 times the mean of the nearest neighbour distances. If there are more than 200
/// steps, Python changes only the step and keeps the number of steps.
fn initial_lags(x: &[f64], range: f64) -> Result<Option<Vec<f64>>, String> {
    let mut nearest = Vec::with_capacity(x.len());
    for (i, xi) in x.iter().enumerate() {
        let mut min = f64::NAN;
        for (j, xj) in x.iter().enumerate() {
            let d = (xi - xj).abs();
            if i == j || d == 0.0 || d.is_nan() {
                continue;
            }
            if min.is_nan() || d < min {
                min = d;
            }
        }
        nearest.push(min);
    }
    let count = nearest.iter().filter(|v| !v.is_nan()).count();
    let filled: Vec<f64> = nearest
        .iter()
        .map(|v| if v.is_nan() { 0.0 } else { *v })
        .collect();
    let mut step = pairwise_sum(&filled) / count as f64 * 4.0;
    if !step.is_finite() || step <= 0.0 {
        return Err("the S-variogram step is not finite".to_string());
    }
    let nsteps = (range / step).ceil();
    if !nsteps.is_finite() {
        return Err("the S-variogram number of steps is not finite".to_string());
    }
    if nsteps > MAX_LAGS {
        return Ok(None);
    }
    if nsteps > 200.0 {
        let maximum = step * nsteps;
        step = maximum / 200.0;
    }
    Ok(Some(arange(step / 2.0, nsteps * step, step)))
}

/// Port of `SVariogram(coordinate, angle).find_wavelengths()` with no step, no nsteps
/// and no lags. An error is a case where Python raises (fewer than 2 lags, a step that
/// is not finite).
pub(crate) fn semivariogram(coordinate: &[f64], angle: &[f64]) -> Result<Semivariogram, String> {
    let (x, y): (Vec<f64>, Vec<f64>) = coordinate
        .iter()
        .zip(angle)
        .filter(|(a, b)| !a.is_nan() && !b.is_nan())
        .map(|(a, b)| (*a, *b))
        .unzip();
    let n = x.len();
    let xmax = x.iter().copied().fold(f64::NAN, f64::max);
    let xmin = x.iter().copied().fold(f64::NAN, f64::min);
    let range = xmax - xmin;
    let Some(lags) = initial_lags(&x, range)? else {
        // Python would make this many lags and not end in a useful time. Rust uses the
        // rule of no peak: the wavelength is 2 times the range.
        return Ok(Semivariogram {
            lags: Vec::new(),
            variogram: Vec::new(),
            npairs: Vec::new(),
            wavelengths: vec![2.0 * range, 0.0],
        });
    };
    if lags.len() < 2 {
        return Err("the S-variogram has fewer than 2 lags".to_string());
    }
    let tol = lags[1] - lags[0];
    let mut variogram = vec![f64::NAN; lags.len()];
    let mut npairs = vec![0.0; lags.len()];
    let mut values = Vec::new();
    for (k, lag) in lags.iter().enumerate() {
        values.clear();
        for i in 0..n {
            for j in 0..n {
                let dist = (x[i] - x[j]).abs();
                if dist > lag - tol / 2.0 && dist < lag + tol / 2.0 {
                    values.push((y[i] - y[j]).powi(2));
                }
            }
        }
        npairs[k] = values.len() as f64;
        if !values.is_empty() {
            variogram[k] = pairwise_sum(&values) / values.len() as f64;
        }
    }
    let wavelengths = find_wavelengths(&lags, &variogram, range);
    Ok(Semivariogram {
        lags,
        variogram,
        npairs,
        wavelengths,
    })
}

/// Port of `find_wavelengths` after `calc_semivariogram`. The thresholds and the order
/// of the tests are the Python ones.
fn find_wavelengths(lags: &[f64], variogram: &[f64], range: f64) -> Vec<f64> {
    let (px, py) = peaks_and_troughs(lags, variogram);
    let (averagex, averagey): (Vec<f64>, Vec<f64>) = if px.len() > 1 {
        (
            px.windows(2).map(|w| (w[0] + w[1]) / 2.0).collect(),
            py.windows(2).map(|w| (w[0] + w[1]) / 2.0).collect(),
        )
    } else {
        (Vec::new(), Vec::new())
    };
    let (px2, py2) = peaks_and_troughs(&averagex, &averagey);
    let mut wl1 = 0.0;
    let mut wl1py = 0.0;
    for i in 0..px.len() {
        if i > 0
            && i < px.len() - 1
            && py[i] > 10.0
            && py[i - 1] < py[i] * 0.7
            && py[i + 1] < py[i] * 0.7
        {
            wl1 = px[i];
            if wl1 > 0.0 {
                wl1py = py[i];
                break;
            }
        }
    }
    let mut wl2 = 0.0;
    for i in 0..px2.len() {
        if i > 0 && i < px2.len() - 1 && py2[i - 1] < py2[i] * 0.90 && py2[i + 1] < py2[i] * 0.90 {
            wl2 = px2[i];
            if wl2 > 0.0 && wl2 > wl1 * 2.0 && wl1py < py2[i] {
                break;
            }
        }
    }
    if wl1 == 0.0 && wl2 == 0.0 {
        vec![2.0 * range, 0.0]
    } else if f64::abs(wl1) <= 1e-8 {
        vec![wl2]
    } else {
        vec![wl1 * 2.0, wl2 * 2.0]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The numbers come from this Python run (the LoopStructural copy of `_svariogram.py`):
    //
    //   import numpy as np
    //   from LoopStructural.modelling.features.fold._svariogram import (
    //       SVariogram, find_peaks_and_troughs)
    //   x = np.linspace(0, 1000, 50)
    //   a = 30.0 * np.sin(2 * np.pi * x / 300.0)                  # profile A
    //   b = a.copy(); b[[3, 11, 12, 30, 44]] = np.nan             # profile B
    //   c = 0.1 * x                                               # profile C
    //   dx = np.sort(np.concatenate(
    //       [np.arange(30) * 33.3 + k for k in (0.0, 1.0)]))      # profile D
    //   dy = 20.0 * np.sin(2 * np.pi * dx / 300.0)
    //   sv = SVariogram(x, a); wl = sv.find_wavelengths()
    //   # sv.lags, sv.variogram, the npairs of calc_semivariogram, wl
    //   ex = np.arange(10.0)
    //   ey = np.array([0, 0, 1, 0, -1, np.nan, 2, 2, 1, 0])
    //   find_peaks_and_troughs(ex, ey)
    //
    // Profile D has 242 lags before the 200-lag branch (Python keeps the lag count and
    // changes the step).
    const A_LAGS: &[f64] = &[
        40.816326530612216,
        122.44897959183665,
        204.0816326530611,
        285.7142857142855,
        367.34693877550995,
        448.97959183673436,
        530.6122448979588,
        612.2448979591833,
        693.8775510204076,
        775.5102040816321,
        857.1428571428565,
        938.775510204081,
        1020.4081632653053,
    ];
    const A_VARIOGRAM: &[f64] = &[
        332.556773061242,
        1453.142133106103,
        1431.0826270723119,
        210.9754170421526,
        576.8146844914539,
        1700.1633298887796,
        1036.7068236907332,
        96.0544170666178,
        979.740607918412,
        1783.31181675728,
        645.21489184604,
        120.76740676865406,
        583.3879846784623,
    ];
    const A_NPAIRS: &[f64] = &[
        288.0, 356.0, 324.0, 292.0, 260.0, 228.0, 196.0, 164.0, 132.0, 100.0, 68.0, 36.0, 6.0,
    ];
    const A_WAVELENGTHS: &[f64] = &[244.8979591836733, 0.0];
    const B_LAGS: &[f64] = &[
        40.816326530612216,
        122.44897959183665,
        204.0816326530611,
        285.7142857142855,
        367.34693877550995,
        448.97959183673436,
        530.6122448979588,
        612.2448979591833,
        693.8775510204076,
        775.5102040816321,
        857.1428571428565,
        938.775510204081,
        1020.4081632653053,
    ];
    const B_VARIOGRAM: &[f64] = &[
        331.68473496639587,
        1433.4396802414942,
        1415.5788113321737,
        206.76244294192767,
        581.5949113351074,
        1657.0724690388454,
        1060.6916753172784,
        102.47622328034181,
        905.1518424209554,
        1607.8214176248366,
        635.7516585275597,
        154.50570614271265,
        583.3879846784623,
    ];
    const B_NPAIRS: &[f64] = &[
        230.0, 288.0, 264.0, 244.0, 216.0, 188.0, 158.0, 126.0, 104.0, 74.0, 54.0, 28.0, 6.0,
    ];
    const B_WAVELENGTHS: &[f64] = &[244.8979591836733, 0.0];
    const C_LAGS: &[f64] = &[
        40.816326530612216,
        122.44897959183665,
        204.0816326530611,
        285.7142857142855,
        367.34693877550995,
        448.97959183673436,
        530.6122448979588,
        612.2448979591833,
        693.8775510204076,
        775.5102040816321,
        857.1428571428565,
        938.775510204081,
        1020.4081632653053,
    ];
    const C_VARIOGRAM: &[f64] = &[
        19.204960895922998,
        129.9084183088507,
        378.6488140229637,
        760.413754542913,
        1275.1097299202256,
        1922.59073339325,
        2702.615406845787,
        3614.754015095336,
        4658.160110055153,
        5830.903790087465,
        7127.42239753044,
        8522.374936369108,
        9730.667777315008,
    ];
    const C_NPAIRS: &[f64] = &[
        288.0, 356.0, 324.0, 292.0, 260.0, 228.0, 196.0, 164.0, 132.0, 100.0, 68.0, 36.0, 6.0,
    ];
    const C_WAVELENGTHS: &[f64] = &[2000.0, 0.0];
    const D_LAGS: &[f64] = &[
        2.42,
        7.26,
        12.1,
        16.939999999999998,
        21.78,
        26.619999999999997,
        31.46,
        36.3,
        41.14,
        45.98,
        50.82,
        55.66,
        60.5,
        65.34,
        70.17999999999999,
        75.02,
        79.86,
        84.7,
        89.53999999999999,
        94.38,
        99.22,
        104.06,
        108.89999999999999,
        113.74,
        118.58,
        123.42,
        128.26,
        133.1,
        137.94,
        142.78,
        147.62,
        152.46,
        157.29999999999998,
        162.14,
        166.98,
        171.82,
        176.66,
        181.5,
        186.34,
        191.18,
        196.01999999999998,
        200.85999999999999,
        205.7,
        210.54,
        215.38,
        220.22,
        225.06,
        229.9,
        234.73999999999998,
        239.57999999999998,
        244.42,
        249.26,
        254.1,
        258.94,
        263.78,
        268.62,
        273.46,
        278.3,
        283.14,
        287.98,
        292.82,
        297.65999999999997,
        302.5,
        307.34,
        312.18,
        317.02,
        321.86,
        326.7,
        331.53999999999996,
        336.38,
        341.21999999999997,
        346.06,
        350.9,
        355.74,
        360.58,
        365.42,
        370.26,
        375.09999999999997,
        379.94,
        384.78,
        389.62,
        394.46,
        399.3,
        404.14,
        408.97999999999996,
        413.82,
        418.65999999999997,
        423.5,
        428.34,
        433.18,
        438.02,
        442.86,
        447.7,
        452.53999999999996,
        457.38,
        462.21999999999997,
        467.06,
        471.9,
        476.74,
        481.58,
        486.41999999999996,
        491.26,
        496.09999999999997,
        500.94,
        505.78,
        510.62,
        515.46,
        520.3,
        525.14,
        529.98,
        534.8199999999999,
        539.66,
        544.5,
        549.34,
        554.18,
        559.02,
        563.86,
        568.6999999999999,
        573.54,
        578.38,
        583.22,
        588.06,
        592.9,
        597.74,
        602.5799999999999,
        607.42,
        612.26,
        617.1,
        621.9399999999999,
        626.78,
        631.62,
        636.46,
        641.3,
        646.14,
        650.98,
        655.8199999999999,
        660.66,
        665.5,
        670.34,
        675.18,
        680.02,
        684.86,
        689.6999999999999,
        694.54,
        699.38,
        704.22,
        709.06,
        713.9,
        718.74,
        723.5799999999999,
        728.42,
        733.26,
        738.1,
        742.9399999999999,
        747.78,
        752.62,
        757.4599999999999,
        762.3,
        767.14,
        771.98,
        776.8199999999999,
        781.66,
        786.5,
        791.34,
        796.18,
        801.02,
        805.86,
        810.6999999999999,
        815.54,
        820.38,
        825.22,
        830.06,
        834.9,
        839.74,
        844.5799999999999,
        849.42,
        854.26,
        859.1,
        863.9399999999999,
        868.78,
        873.62,
        878.4599999999999,
        883.3,
        888.14,
        892.98,
        897.8199999999999,
        902.66,
        907.5,
        912.3399999999999,
        917.18,
        922.02,
        926.86,
        931.6999999999999,
        936.54,
        941.38,
        946.22,
        951.06,
        955.9,
        960.74,
        965.5799999999999,
        970.42,
        975.26,
        980.1,
        984.9399999999999,
        989.78,
        994.62,
        999.4599999999999,
        1004.3,
        1009.14,
        1013.98,
        1018.8199999999999,
        1023.66,
        1028.5,
        1033.34,
        1038.18,
        1043.02,
        1047.86,
        1052.7,
        1057.54,
        1062.3799999999999,
        1067.22,
        1072.06,
        1076.8999999999999,
        1081.74,
        1086.58,
        1091.42,
        1096.26,
        1101.1,
        1105.94,
        1110.78,
        1115.62,
        1120.46,
        1125.3,
        1130.1399999999999,
        1134.98,
        1139.82,
        1144.6599999999999,
        1149.5,
        1154.34,
        1159.18,
        1164.02,
        1168.86,
    ];
    const D_VARIOGRAM: &[f64] = &[
        0.08841670289351473,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        92.46654154472881,
        99.75076455439967,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        331.9904735270675,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        599.1395443062177,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        770.1792561742034,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        768.0523819268699,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        595.640727905636,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        339.4339793909998,
        328.45751469490665,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        100.9487608003169,
        93.64522753651369,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        0.05529420044100839,
        0.043468236137299124,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        91.22805569119124,
        98.48763413343552,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        330.4618999661966,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        596.957084821961,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        766.5815038612727,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        764.2497867649531,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        601.3436763614734,
        591.9090400515804,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        341.02748018123805,
        330.06831562845184,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        99.2126809457388,
        91.92406991517909,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        0.09778356098402013,
        0.014310805432018042,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        92.40502596041102,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        330.634995164924,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        594.7668483393368,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        756.8400921773471,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        748.4861876804459,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        589.1476721384253,
        579.9734593153121,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        339.40635041703933,
        328.56776109824096,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        102.47849864799804,
        95.02020649961416,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        0.1238583211424736,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        100.40043946809806,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        378.37772299126766,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        f64::NAN,
    ];
    const D_NPAIRS: &[f64] = &[
        60.0, 0.0, 0.0, 0.0, 0.0, 0.0, 174.0, 58.0, 0.0, 0.0, 0.0, 0.0, 0.0, 224.0, 0.0, 0.0, 0.0,
        0.0, 0.0, 0.0, 216.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 208.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        200.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 192.0, 0.0, 0.0, 0.0, 0.0, 0.0, 46.0, 138.0, 0.0, 0.0,
        0.0, 0.0, 0.0, 44.0, 132.0, 0.0, 0.0, 0.0, 0.0, 0.0, 126.0, 42.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        120.0, 40.0, 0.0, 0.0, 0.0, 0.0, 0.0, 152.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 144.0, 0.0, 0.0,
        0.0, 0.0, 0.0, 0.0, 136.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 128.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        30.0, 90.0, 0.0, 0.0, 0.0, 0.0, 0.0, 28.0, 84.0, 0.0, 0.0, 0.0, 0.0, 0.0, 78.0, 26.0, 0.0,
        0.0, 0.0, 0.0, 0.0, 72.0, 24.0, 0.0, 0.0, 0.0, 0.0, 0.0, 88.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        0.0, 80.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 72.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 64.0, 0.0,
        0.0, 0.0, 0.0, 0.0, 0.0, 56.0, 0.0, 0.0, 0.0, 0.0, 0.0, 12.0, 36.0, 0.0, 0.0, 0.0, 0.0,
        0.0, 10.0, 30.0, 0.0, 0.0, 0.0, 0.0, 0.0, 24.0, 8.0, 0.0, 0.0, 0.0, 0.0, 0.0, 24.0, 0.0,
        0.0, 0.0, 0.0, 0.0, 0.0, 16.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 8.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        0.0,
    ];
    const D_WAVELENGTHS: &[f64] = &[1933.3999999999999, 0.0];
    const E_PX: &[f64] = &[0.0, 1.0, 2.0, 4.0, 5.0, 6.0, 7.0, 9.0];
    const E_PY: &[f64] = &[0.0, 0.0, 1.0, -1.0, f64::NAN, 2.0, 2.0, 0.0];

    fn close(actual: f64, expected: f64, rel: f64) -> bool {
        if expected.is_nan() {
            return actual.is_nan();
        }
        (actual - expected).abs() <= rel * expected.abs().max(f64::MIN_POSITIVE)
    }

    fn assert_close(name: &str, actual: &[f64], expected: &[f64], rel: f64) {
        assert_eq!(actual.len(), expected.len(), "{name}: length");
        for (k, (a, e)) in actual.iter().zip(expected).enumerate() {
            assert!(close(*a, *e, rel), "{name}[{k}]: {a:?} against {e:?}");
        }
    }

    fn check(
        coordinate: &[f64],
        angle: &[f64],
        lags: &[f64],
        variogram: &[f64],
        npairs: &[f64],
        wavelengths: &[f64],
    ) {
        let sv = semivariogram(coordinate, angle).expect("semivariogram");
        assert_close("lags", &sv.lags, lags, 1e-12);
        assert_close("variogram", &sv.variogram, variogram, 1e-12);
        assert_close("npairs", &sv.npairs, npairs, 1e-12);
        assert_close("wavelengths", &sv.wavelengths, wavelengths, 1e-9);
    }

    fn profile_x() -> Vec<f64> {
        (0..50).map(|i| 1000.0 * i as f64 / 49.0).collect()
    }

    fn profile_a() -> Vec<f64> {
        profile_x()
            .iter()
            .map(|x| 30.0 * (2.0 * std::f64::consts::PI * x / 300.0).sin())
            .collect()
    }

    #[test]
    fn sine_profile_matches_python() {
        check(
            &profile_x(),
            &profile_a(),
            A_LAGS,
            A_VARIOGRAM,
            A_NPAIRS,
            A_WAVELENGTHS,
        );
    }

    #[test]
    fn nan_angles_are_dropped() {
        let mut angle = profile_a();
        for i in [3, 11, 12, 30, 44] {
            angle[i] = f64::NAN;
        }
        check(
            &profile_x(),
            &angle,
            B_LAGS,
            B_VARIOGRAM,
            B_NPAIRS,
            B_WAVELENGTHS,
        );
    }

    #[test]
    fn straight_line_has_no_peak() {
        let x = profile_x();
        let angle: Vec<f64> = x.iter().map(|v| 0.1 * v).collect();
        check(&x, &angle, C_LAGS, C_VARIOGRAM, C_NPAIRS, C_WAVELENGTHS);
    }

    #[test]
    fn more_than_200_lags_keep_the_python_lag_count() {
        let mut x: Vec<f64> = (0..30)
            .flat_map(|i| [i as f64 * 33.3, i as f64 * 33.3 + 1.0])
            .collect();
        x.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let angle: Vec<f64> = x
            .iter()
            .map(|v| 20.0 * (2.0 * std::f64::consts::PI * v / 300.0).sin())
            .collect();
        assert_eq!(D_LAGS.len(), 242);
        check(&x, &angle, D_LAGS, D_VARIOGRAM, D_NPAIRS, D_WAVELENGTHS);
    }

    #[test]
    fn almost_equal_points_give_no_hang_and_the_2x_range_wavelength() {
        let x: Vec<f64> = (0..10)
            .flat_map(|i| [i as f64 * 100.0, i as f64 * 100.0 + 1e-9])
            .collect();
        let angle: Vec<f64> = x.iter().map(|v| 0.01 * v).collect();
        let sv = semivariogram(&x, &angle).unwrap();
        assert!(sv.lags.is_empty());
        assert_eq!(sv.wavelengths, vec![2.0 * (x[19] - x[0]), 0.0]);
    }

    #[test]
    fn peaks_and_troughs_handle_zero_and_nan() {
        let x: Vec<f64> = (0..10).map(f64::from).collect();
        let y = [0.0, 0.0, 1.0, 0.0, -1.0, f64::NAN, 2.0, 2.0, 1.0, 0.0];
        let (px, py) = peaks_and_troughs(&x, &y);
        assert_close("px", &px, E_PX, 1e-12);
        assert_close("py", &py, E_PY, 1e-12);
    }

    #[test]
    fn fewer_than_two_lags_is_an_error() {
        assert!(semivariogram(&[0.0, 1.0], &[0.0, 1.0]).is_err());
        assert!(semivariogram(&[5.0], &[1.0]).is_err());
    }
}
