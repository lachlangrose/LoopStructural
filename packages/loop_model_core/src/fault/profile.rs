//! Displacement profiles of a fault.

use super::{BlockSettings, Extension, Side};

/// The knots of a pchip profile are not valid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PchipError {
    /// Fewer than 2 knots, or the number of values is not the number of knots.
    KnotCount,
    /// The knots are not finite or not strictly increasing.
    KnotOrder,
}

impl std::fmt::Display for PchipError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            PchipError::KnotCount => "a pchip needs at least 2 knots and one value for each knot",
            PchipError::KnotOrder => "the knots of a pchip must be finite and strictly increasing",
        })
    }
}

impl std::error::Error for PchipError {}

/// A one-dimensional displacement profile.
#[derive(Debug, Clone)]
pub enum Profile1 {
    /// The value is always one.
    Ones,
    /// The value is always zero.
    Zeros,
    /// A smooth peak function.
    SmoothPeak,
    /// A cubic function with limits.
    Cubic {
        /// The cubic coefficients.
        w: [f64; 4],
        /// The lower and upper limit of the input.
        lim: [f64; 2],
        /// The minimum output value.
        min: f64,
        /// The maximum output value.
        max: f64,
        /// The points (input, value) that define the function.
        value_points: Vec<(f64, f64)>,
    },
    /// A monotone piecewise cubic through knots, held at the end values.
    /// Make it with [`Profile1::pchip`].
    Pchip {
        /// The knots, strictly increasing.
        x: Vec<f64>,
        /// The values at the knots.
        y: Vec<f64>,
        /// The slopes at the knots.
        slope: Vec<f64>,
    },
    /// One profile for positive input and one for negative input.
    Composite {
        /// The profile for positive input.
        positive: Box<Profile1>,
        /// The profile for negative input.
        negative: Box<Profile1>,
    },
}

impl Profile1 {
    /// Return the ends (1, -1) of the input beyond which the profile is zero: the tip of
    /// the fault. As Python `tip_ends`, but a composite profile has the ends of its parts.
    pub fn tip_ends(&self) -> Vec<f64> {
        let ends = match self {
            Profile1::Ones | Profile1::Zeros => [false, false],
            Profile1::SmoothPeak => [true, true],
            // Beyond a limit the cubic is clamped: a tip if the limit is the end.
            Profile1::Cubic { lim, .. } => [
                lim[1] == 1.0 && self.eval(1.0) == 0.0,
                lim[0] == -1.0 && self.eval(-1.0) == 0.0,
            ],
            // The end values hold beyond the knots: the same rule as for a cubic.
            Profile1::Pchip { x, y, .. } => [
                x.last() == Some(&1.0) && y.last() == Some(&0.0),
                x.first() == Some(&-1.0) && y.first() == Some(&0.0),
            ],
            Profile1::Composite { positive, negative } => [
                positive.tip_ends().contains(&1.0),
                negative.tip_ends().contains(&-1.0),
            ],
        };
        [1.0, -1.0]
            .into_iter()
            .zip(ends)
            .filter_map(|(end, tip)| tip.then_some(end))
            .collect()
    }

    /// Make a `Pchip` profile. The slopes are those of scipy `PchipInterpolator`.
    pub fn pchip(x: Vec<f64>, y: Vec<f64>) -> Result<Self, PchipError> {
        if x.len() < 2 || x.len() != y.len() {
            return Err(PchipError::KnotCount);
        }
        if !x.iter().chain(&y).all(|v| v.is_finite()) || x.windows(2).any(|w| w[1] <= w[0]) {
            return Err(PchipError::KnotOrder);
        }
        let n = x.len();
        let h: Vec<f64> = x.windows(2).map(|w| w[1] - w[0]).collect();
        let m: Vec<f64> = y
            .windows(2)
            .zip(&h)
            .map(|(w, h)| (w[1] - w[0]) / h)
            .collect();
        let mut slope = vec![m[0]; n];
        if n > 2 {
            for k in 1..n - 1 {
                slope[k] = if m[k - 1] * m[k] <= 0.0 {
                    0.0
                } else {
                    let (w1, w2) = (2.0 * h[k] + h[k - 1], h[k] + 2.0 * h[k - 1]);
                    (w1 + w2) / (w1 / m[k - 1] + w2 / m[k])
                };
            }
            slope[0] = end_slope(h[0], h[1], m[0], m[1]);
            slope[n - 1] = end_slope(h[n - 2], h[n - 3], m[n - 2], m[n - 3]);
        }
        Ok(Profile1::Pchip { x, y, slope })
    }

    /// Return the value of the profile at `v`.
    pub fn eval(&self, v: f64) -> f64 {
        match self {
            Profile1::Ones => 1.0,
            Profile1::Zeros => 0.0,
            Profile1::SmoothPeak => {
                if (-1.0..=1.0).contains(&v) {
                    v.powi(4) - 2.0 * v.powi(2) + 1.0
                } else {
                    0.0
                }
            }
            Profile1::Cubic {
                w,
                lim,
                min,
                max,
                value_points,
            } => {
                let limit_value = |x: f64| {
                    value_points
                        .iter()
                        .find(|p| p.0 == x)
                        .map_or_else(|| cubic(w, x), |p| p.1)
                };
                let mut e = cubic(w, v);
                if v >= lim[1] {
                    e = limit_value(lim[1]);
                }
                if v <= lim[0] {
                    e = limit_value(lim[0]);
                }
                if e > *max {
                    e = *max;
                }
                if e < *min {
                    e = *min;
                }
                e
            }
            Profile1::Pchip { x, y, slope } => {
                let last = x.len() - 1;
                if v.is_nan() {
                    return v;
                }
                if v <= x[0] {
                    return y[0];
                }
                if v >= x[last] {
                    return y[last];
                }
                let k = x.partition_point(|&a| a <= v) - 1;
                let h = x[k + 1] - x[k];
                let t = (v - x[k]) / h;
                let s = 1.0 - t;
                s * s * ((1.0 + 2.0 * t) * y[k] + t * h * slope[k])
                    + t * t * ((3.0 - 2.0 * t) * y[k + 1] - s * h * slope[k + 1])
            }
            Profile1::Composite { positive, negative } => {
                if v > 0.0 {
                    positive.eval(v)
                } else if v < 0.0 {
                    negative.eval(v)
                } else {
                    0.0
                }
            }
        }
    }
}

/// The slope of a pchip at an end knot (three-point formula, limited to keep the shape).
fn end_slope(h0: f64, h1: f64, m0: f64, m1: f64) -> f64 {
    let d = ((2.0 * h0 + h1) * m0 - h0 * m1) / (h0 + h1);
    if d * m0 <= 0.0 {
        0.0
    } else if m0 * m1 <= 0.0 && d.abs() > 3.0 * m0.abs() {
        3.0 * m0
    } else {
        d
    }
}

fn cubic(w: &[f64; 4], v: f64) -> f64 {
    w[0] * v.powi(3) + w[1] * v.powi(2) + w[2] * v + w[3]
}

/// Limit a distance from the fault: the identity up to `exact`, constant
/// beyond `limit`, and C2 in between.
fn saturate(distance: f64, block: &BlockSettings) -> f64 {
    let length = block.limit - block.exact;
    let t = ((distance - block.exact) / length).clamp(0.0, 1.0);
    distance.min(block.exact) + length * (t - t.powi(3) + 0.5 * t.powi(4))
}

/// Second-order expansion of `f` at the fault, seen from the side `side`.
fn taylor(f: impl Fn(f64) -> f64, x: f64, side: f64, block: &BlockSettings) -> f64 {
    let h = block.step;
    let x0 = side * block.side_epsilon;
    let k = |i: f64| f(x0 + side * i * h);
    let (f0, f1, f2, f3, f4, f5) = (k(0.0), k(1.0), k(2.0), k(3.0), k(4.0), k(5.0));
    let slope = side * (-25.0 * f0 + 48.0 * f1 - 36.0 * f2 + 16.0 * f3 - 3.0 * f4) / (12.0 * h);
    let curvature =
        (45.0 * f0 - 154.0 * f1 + 214.0 * f2 - 156.0 * f3 + 61.0 * f4 - 10.0 * f5) / (12.0 * h * h);
    f0 + slope * (x - x0) + 0.5 * curvature * (x - x0) * (x - x0)
}

/// Continue the profile of the side `side` to the other side of the fault.
fn continue_profile(profile: &Profile1, x: f64, side: f64, block: &BlockSettings) -> f64 {
    match profile {
        Profile1::Ones | Profile1::Zeros => return profile.eval(x),
        _ => {}
    }
    let x = -side * saturate(x.abs(), block);
    if let Profile1::Cubic { w, .. } = profile {
        // The cubic is the profile at the fault unless a limit, a floor or a ceiling acts there.
        let near = [side * block.side_epsilon, side * block.step];
        if near
            .iter()
            .all(|&n| (profile.eval(n) - cubic(w, n)).abs() <= 1e-12)
        {
            return cubic(w, x);
        }
    }
    taylor(|v| profile.eval(v), x, side, block)
}

/// The displacement profile of a fault in the three frame coordinates.
#[derive(Debug, Clone)]
pub struct Profile {
    /// The scale of the displacement.
    pub scale: f64,
    /// The profile along frame coordinate 0.
    pub gx: Profile1,
    /// The profile along frame coordinate 1.
    pub gy: Profile1,
    /// The profile along frame coordinate 2.
    pub gz: Profile1,
}

impl Profile {
    /// Return the displacement for the frame coordinates `gx`, `gy` and `gz`.
    pub fn eval(&self, gx: f64, gy: f64, gz: f64) -> f64 {
        self.scale * self.gx.eval(gx) * self.gy.eval(gy) * self.gz.eval(gz)
    }

    /// Return the displacement of a block point, with `forced_gx` as the forced
    /// value of frame coordinate 0 for the given `side`.
    pub fn block_displacement(
        &self,
        gx: f64,
        forced_gx: f64,
        gy: f64,
        gz: f64,
        side: Side,
        block: &BlockSettings,
    ) -> f64 {
        let s = match side {
            Side::Hanging => 1.0,
            Side::Foot => -1.0,
            _ => return self.eval(forced_gx, gy, gz),
        };
        if block.extension != Extension::Smooth || s * gx >= 0.0 {
            return self.eval(forced_gx, gy, gz);
        }
        let part = match &self.gx {
            Profile1::Composite { positive, negative } => {
                if s > 0.0 {
                    positive
                } else {
                    negative
                }
            }
            other => other,
        };
        self.scale * continue_profile(part, gx, s, block) * self.gy.eval(gy) * self.gz.eval(gz)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cubic with the value `(1 - v)^2 (1 + 2 v)` in [`lim`]: 1 at 0 and 0 at 1.
    fn cubic_to_zero(w: [f64; 4], lim: [f64; 2], max: f64) -> Profile1 {
        Profile1::Cubic {
            w,
            lim,
            min: -1.0,
            max,
            value_points: Vec::new(),
        }
    }

    const RIGHT: [f64; 4] = [2.0, -3.0, 0.0, 1.0];
    const LEFT: [f64; 4] = [-2.0, -3.0, 0.0, 1.0];

    #[test]
    fn tip_ends_of_a_smooth_peak() {
        assert_eq!(Profile1::SmoothPeak.tip_ends(), [1.0, -1.0]);
    }

    #[test]
    fn tip_ends_of_a_cubic() {
        assert_eq!(cubic_to_zero(RIGHT, [0.0, 1.0], 1.0).tip_ends(), [1.0]);
        assert_eq!(cubic_to_zero(LEFT, [-1.0, 0.0], 1.0).tip_ends(), [-1.0]);
        // The limit is not at 1: no tip there.
        assert!(cubic_to_zero(RIGHT, [0.0, 0.9], 1.0).tip_ends().is_empty());
        // The ceiling makes the value at the limit zero.
        assert_eq!(
            cubic_to_zero([0.0, 0.0, 0.0, 0.5], [0.0, 1.0], 0.0).tip_ends(),
            [1.0]
        );
        // A value point gives the value at the limit.
        let mut fitted = cubic_to_zero([0.0, 0.0, 0.0, 1e-14], [-1.0, 1.0], 1.0);
        if let Profile1::Cubic { value_points, .. } = &mut fitted {
            value_points.push((-1.0, 0.0));
        }
        assert_eq!(fitted.tip_ends(), [-1.0]);
    }

    #[test]
    fn tip_ends_of_a_pchip() {
        let ends = |x: [f64; 3], y: [f64; 3]| {
            let profile = Profile1::pchip(x.to_vec(), y.to_vec()).expect("a profile");
            profile.tip_ends()
        };
        assert_eq!(ends([-1.0, 0.0, 1.0], [0.0, 1.0, 0.0]), [1.0, -1.0]);
        assert_eq!(ends([-1.0, 0.0, 1.0], [0.5, 1.0, 0.0]), [1.0]);
        assert!(ends([-0.9, 0.0, 0.9], [0.0, 1.0, 0.0]).is_empty());
    }

    #[test]
    fn tip_ends_of_ones_and_zeros() {
        assert!(Profile1::Ones.tip_ends().is_empty());
        assert!(Profile1::Zeros.tip_ends().is_empty());
    }

    #[test]
    fn tip_ends_of_a_composite() {
        let composite = |positive: Profile1, negative: Profile1| Profile1::Composite {
            positive: Box::new(positive),
            negative: Box::new(negative),
        };
        let peak = || Profile1::SmoothPeak;
        assert_eq!(composite(peak(), peak()).tip_ends(), [1.0, -1.0]);
        assert_eq!(composite(peak(), Profile1::Ones).tip_ends(), [1.0]);
        assert_eq!(composite(Profile1::Ones, peak()).tip_ends(), [-1.0]);
    }
}
