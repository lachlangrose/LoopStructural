//! The analytic frame cases of spec 035 (plan D10).
//!
//! The cases come from the investigation `frame-direction-distance` (commit `3a555ee9` of
//! LoopStructural). All lengths are model units and the rate `t . grad(T)` is 1.
//! A recipe stores each coordinate divided by the length that `Case::lengths` gives.

#![allow(dead_code)]

use std::f64::consts::{PI, TAU};

use serde_json::{Value, json};

/// A point or a vector.
pub type P = [f64; 3];

/// The displacement of the fault cases.
pub const DISPLACEMENT: f64 = 3.0;

/// The number of displacement steps of the recipe of a fault case.
pub const STEPS: usize = 20;

/// The radius of the cylinder of the curved fault.
const RADIUS: f64 = 15.0;

/// The radius of the fault surface of the full ring.
const RING: f64 = 3.0;

/// The pitch of the slip of the curved fault.
const PITCH: f64 = 35.0 * PI / 180.0;

/// The analytic cases.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Case {
    /// The fault `x = 0` with the slip `-z`.
    PlanarFault,
    /// A cylinder of radius 15 with an oblique slip. The slip lines are helices.
    CurvedFault,
    /// The similar fold `z = profile(x) + c`, as a fold frame.
    SimilarFold,
    /// The concentric fold about the y axis, in the half `z >= 0`, as a fold frame.
    ConcentricFold,
    /// The concentric fold with the full ring in the box, so the streamlines are loops.
    /// It is a fault: the direction of a fold frame is a projected axis and makes no loop.
    /// `T` has a jump on the half plane `x = 0, z < 0`.
    FullRing,
}

/// All the cases.
pub const CASES: [Case; 5] = [
    Case::PlanarFault,
    Case::CurvedFault,
    Case::SimilarFold,
    Case::ConcentricFold,
    Case::FullRing,
];

/// A value row of one frame coordinate, in the stored unit.
#[derive(Debug, Clone, Copy)]
pub struct Datum {
    pub point: P,
    pub coordinate: u8,
    pub value: f64,
}

/// The parameters of a recipe text.
#[derive(Debug, Clone, Copy)]
pub struct Options<'a> {
    /// `FDI`, `PLI` or `P2`.
    pub method: &'a str,
    /// The number of cells of the support. Use a small number for a fast test.
    pub nelements: f64,
    /// The seed of the heading noise of 5 degrees. `None`: no noise.
    pub noise: Option<u64>,
    /// The value rows of the coordinates 1 and 2.
    pub values: &'a [Datum],
}

impl Default for Options<'_> {
    fn default() -> Self {
        Options {
            method: "FDI",
            nelements: 4000.0,
            noise: None,
            values: &[],
        }
    }
}

/// A small seeded generator (SplitMix64).
pub struct Rng(pub u64);

impl Rng {
    /// A number in `[0, 1)`.
    pub fn unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }

    /// A number in `[lo, hi)`.
    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }

    /// A standard normal number (Box-Muller).
    pub fn normal(&mut self) -> f64 {
        let r = (-2.0 * (1.0 - self.unit()).ln()).sqrt();
        r * (TAU * self.unit()).cos()
    }
}

fn add(a: P, k: f64, b: P) -> P {
    std::array::from_fn(|i| a[i] + k * b[i])
}

fn unit(a: P) -> P {
    let n = a.iter().map(|c| c * c).sum::<f64>().sqrt();
    a.map(|c| c / n)
}

/// Turn the unit vector `v` by a random angle with an rms of 5 degrees.
fn noisy(v: P, rng: &mut Rng) -> P {
    // Only the 2 components normal to `v` turn it, thus divide by the square root of 2.
    let sigma = 5.0_f64.to_radians() / 2.0_f64.sqrt();
    unit(v.map(|c| c + sigma * rng.normal()))
}

/// The height of the reference layer of the similar fold.
fn profile(x: f64) -> f64 {
    1.2 * (TAU / 7.0 * x).sin() + 0.2 * (TAU / 3.5 * x + 0.7).sin()
}

fn slope(x: f64) -> f64 {
    1.2 * TAU / 7.0 * (TAU / 7.0 * x).cos() + 0.2 * TAU / 3.5 * (TAU / 3.5 * x + 0.7).cos()
}

/// The length of the reference layer from `x = 6` to `x` (Simpson).
fn arc_length(x: f64) -> f64 {
    const N: usize = 200;
    let h = (x - 6.0) / N as f64;
    let sum: f64 = (0..=N)
        .map(|i| {
            let w = match i {
                0 | N => 1.0,
                _ if i % 2 == 1 => 4.0,
                _ => 2.0,
            };
            w * slope(6.0 + i as f64 * h).hypot(1.0)
        })
        .sum();
    sum * h / 3.0
}

impl Case {
    pub fn is_fault(self) -> bool {
        matches!(self, Case::PlanarFault | Case::CurvedFault | Case::FullRing)
    }

    /// The name of the feature in the recipe.
    pub fn name(self) -> &'static str {
        if self.is_fault() { "fault" } else { "frame" }
    }

    /// The model box.
    pub fn bounds(self) -> (P, P) {
        match self {
            Case::PlanarFault | Case::CurvedFault => ([-10.0; 3], [10.0; 3]),
            Case::SimilarFold => ([0.0, 0.0, -3.0], [12.0, 2.0, 3.0]),
            Case::ConcentricFold => ([-6.0, 0.0, 0.0], [6.0, 2.0, 6.0]),
            Case::FullRing => ([-6.0, 0.0, -6.0], [6.0, 2.0, 6.0]),
        }
    }

    /// The part of the box, away from the border, where a test measures the errors.
    pub fn eval_bounds(self) -> (P, P) {
        match self {
            Case::PlanarFault | Case::CurvedFault => ([-9.0; 3], [9.0; 3]),
            Case::SimilarFold => ([0.5, 0.4, -2.5], [11.5, 1.6, 2.5]),
            Case::ConcentricFold => ([-5.5, 0.4, 0.2], [5.5, 1.6, 5.8]),
            Case::FullRing => ([-5.5, 0.4, -5.5], [5.5, 1.6, 5.5]),
        }
    }

    /// `n` random points in `eval_bounds`.
    pub fn points(self, n: usize, seed: u64) -> Vec<P> {
        let (lo, hi) = self.eval_bounds();
        let mut rng = Rng(seed);
        (0..n)
            .map(|_| std::array::from_fn(|k| rng.range(lo[k], hi[k])))
            .collect()
    }

    /// The model length of one stored unit of the coordinates 0, 1 and 2.
    pub fn lengths(self) -> [f64; 3] {
        match self {
            Case::PlanarFault | Case::CurvedFault => [20.0; 3],
            // Half of the minor axis, then the intermediate and the major axis.
            Case::FullRing => [6.0, 12.0, 12.0],
            Case::SimilarFold | Case::ConcentricFold => [1.0; 3],
        }
    }

    pub fn f0(self, p: P) -> f64 {
        match self {
            Case::PlanarFault => p[0],
            Case::CurvedFault => (p[0] + RADIUS).hypot(p[2]) - RADIUS,
            Case::SimilarFold => p[2] - profile(p[0]),
            Case::ConcentricFold => p[0].hypot(p[2]),
            Case::FullRing => p[0].hypot(p[2]) - RING,
        }
    }

    pub fn grad_f0(self, p: P) -> P {
        match self {
            Case::PlanarFault => [1.0, 0.0, 0.0],
            Case::CurvedFault => unit([p[0] + RADIUS, 0.0, p[2]]),
            Case::SimilarFold => [-slope(p[0]), 0.0, 1.0],
            Case::ConcentricFold | Case::FullRing => unit([p[0], 0.0, p[2]]),
        }
    }

    /// The exact direction `t1`.
    pub fn t(self, p: P) -> P {
        match self {
            Case::PlanarFault => [0.0, 0.0, -1.0],
            Case::CurvedFault => {
                let th = p[2].atan2(p[0] + RADIUS);
                [-th.sin() * PITCH.cos(), PITCH.sin(), th.cos() * PITCH.cos()]
            }
            Case::SimilarFold => unit([1.0, 0.0, slope(p[0])]),
            Case::ConcentricFold | Case::FullRing => {
                let n = self.grad_f0(p);
                [n[2], 0.0, -n[0]]
            }
        }
    }

    /// The exact direction `t2 = n0 x t1`.
    pub fn t2(self, p: P) -> P {
        let (n, t) = (unit(self.grad_f0(p)), self.t(p));
        [
            n[1] * t[2] - n[2] * t[1],
            n[2] * t[0] - n[0] * t[2],
            n[0] * t[1] - n[1] * t[0],
        ]
    }

    /// The exact distance `T1` in model units.
    ///
    /// The curved fault uses the start surface of the investigation: the lines of `n0`
    /// through the line of `t2` through the centre. It is not the plane of the engine.
    pub fn distance(self, p: P) -> f64 {
        match self {
            Case::PlanarFault => -p[2],
            Case::CurvedFault => {
                let (x, z) = (p[0] + RADIUS, p[2]);
                let (r, th) = (x.hypot(z), z.atan2(x));
                let sigma = RADIUS * th + p[1] * PITCH.tan();
                sigma * r / RADIUS / (PITCH.cos() + r / RADIUS * PITCH.tan() * PITCH.sin())
            }
            Case::SimilarFold => arc_length(p[0]),
            Case::ConcentricFold | Case::FullRing => p[0].hypot(p[2]) * p[0].atan2(p[2]),
        }
    }

    /// The exact distance `T2` in model units.
    pub fn distance2(self, p: P) -> f64 {
        match self {
            Case::PlanarFault => p[1],
            Case::CurvedFault => {
                let (x, z) = (p[0] + RADIUS, p[2]);
                PITCH.sin() * x.hypot(z) * z.atan2(x) - PITCH.cos() * p[1]
            }
            _ => p[1] - 1.0,
        }
    }

    /// `n` exact values of the coordinate 1 at random points, in the stored unit.
    pub fn values(self, n: usize, seed: u64) -> Vec<Datum> {
        self.points(n, seed)
            .into_iter()
            .map(|point| Datum {
                point,
                coordinate: 1,
                value: self.distance(point) / self.lengths()[1],
            })
            .collect()
    }

    /// The exact displacement value of a fault at `p` for the profile `BaseFault`.
    /// It compares with `Model::evaluate_fault_displacement`.
    pub fn throw(self, p: P) -> f64 {
        assert!(self.is_fault());
        let [l0, _, l2] = self.lengths();
        let (g0, g2) = (self.f0(p) / l0, self.distance2(p) / l2);
        let gx = if g0 > 0.0 && g0 < 1.0 {
            2.0 * g0.powi(3) - 3.0 * g0.powi(2) + 1.0
        } else if g0 < 0.0 && g0 > -1.0 {
            2.0 * g0.powi(3) + 3.0 * g0.powi(2) - 1.0
        } else {
            0.0
        };
        let gz = if g2.abs() < 1.0 {
            (1.0 - g2 * g2).powi(2)
        } else {
            0.0
        };
        DISPLACEMENT * 0.5 * gx * gz
    }

    /// The exact position of `p` after the fault: the exact frame with 2000 Euler steps.
    pub fn displaced(self, p: P) -> P {
        const N: usize = 2000;
        (0..N).fold(p, |q, _| add(q, self.throw(q) / N as f64, self.t(q)))
    }

    /// The recipe text (version 3, JSON).
    ///
    /// The data of the coordinate 0 are points on the fault for the planar and the curved
    /// fault (the engine adds the normal at the centre). They are values and gradients at
    /// 300 points for the other cases. The heading is the slip vector of a fault and the
    /// vector rows of the coordinate 1 of a fold frame (at the points `points(12, 1)`,
    /// which are the points of `values(12, 1)`).
    pub fn recipe(self, options: &Options) -> String {
        let mut rng = options.noise.map(Rng);
        let mut heading = |v: P| match rng.as_mut() {
            Some(rng) => noisy(v, rng),
            None => v,
        };
        const NONE: P = [f64::NAN; 3];
        // `kind` is the `vector_type` of the row: `normal`, `gradient` or empty.
        let row = |p: P, val: f64, v: P, kind: Option<&str>, coord: u8| {
            json!([p[0], p[1], p[2], val, v[0], v[1], v[2], kind, coord])
        };
        let l0 = self.lengths()[0];
        let mut rows: Vec<Value> = Vec::new();
        match self {
            Case::PlanarFault | Case::CurvedFault => {
                for a in [-8.0, -4.0, 0.0, 4.0, 8.0] {
                    for y in [-8.0, -4.0, 0.0, 4.0, 8.0] {
                        let p = if self == Case::PlanarFault {
                            [0.0, y, a]
                        } else {
                            let th: f64 = a / RADIUS;
                            [RADIUS * th.cos() - RADIUS, y, RADIUS * th.sin()]
                        };
                        rows.push(row(p, 0.0, NONE, None, 0));
                    }
                }
            }
            Case::FullRing => {
                for p in self.points(300, 100) {
                    let n = self.grad_f0(p);
                    rows.push(row(p, self.f0(p) / l0, n, Some("normal"), 0));
                }
            }
            Case::SimilarFold | Case::ConcentricFold => {
                for p in self.points(300, 100) {
                    rows.push(row(p, self.f0(p), self.grad_f0(p), Some("gradient"), 0));
                }
                for p in self.points(12, 1) {
                    rows.push(row(p, f64::NAN, heading(self.t(p)), Some("normal"), 1));
                }
            }
        }
        for d in options.values {
            rows.push(row(d.point, d.value, NONE, None, d.coordinate));
        }
        let data = json!({"kind": "inline", "dataframe": {
            "columns": ["X", "Y", "Z", "val", "vx", "vy", "vz", "vector_type", "coord"],
            "data": rows,
        }});

        let mut settings = json!({
            "interpolatortype": options.method,
            "nelements": options.nelements,
        });
        let (mut feature, history) = if self.is_fault() {
            let (center, slip, [minor, major]) = match self {
                Case::PlanarFault => ([0.0; 3], [0.0, 0.0, -1.0], [40.0, 20.0]),
                Case::CurvedFault => ([0.0; 3], [0.0, PITCH.sin(), PITCH.cos()], [40.0, 20.0]),
                _ => ([0.0, 1.0, 0.0], [0.0, 0.0, -1.0], [12.0, 12.0]),
            };
            settings["fault_center"] = json!(center);
            settings["fault_normal_vector"] = json!([1.0, 0.0, 0.0]);
            settings["fault_slip_vector"] = json!(heading(slip));
            settings["minor_axis"] = json!(minor);
            settings["major_axis"] = json!(major);
            settings["intermediate_axis"] = json!(major);
            (
                json!({"kind": "fault", "displacement": DISPLACEMENT, "steps": STEPS}),
                json!([{"kind": "fault", "feature": self.name(), "acts_on": []}]),
            )
        } else {
            (json!({"kind": "fold_frame"}), json!([]))
        };
        feature["name"] = json!(self.name());
        feature["settings"] = settings;
        feature["data_source"] = data;

        let (lo, hi) = self.bounds();
        json!({
            "schema": "LoopStructural.GeologicalModelRecipe",
            "version": 3,
            "model": {
                "bounding_box": {"origin": lo, "maximum": hi, "nsteps": [11, 11, 11]},
                "history": history,
                "features": [feature],
            },
        })
        .to_string()
    }
}

/// The root of the mean of the squares.
pub fn rms(values: &[f64]) -> f64 {
    (values.iter().map(|v| v * v).sum::<f64>() / values.len() as f64).sqrt()
}

/// `dT/ds` on the streamlines of `t` from `starts`: 20 RK4 steps of length `step` for each
/// start. A streamline stops where `t` or `value` is NaN.
pub fn rates(t: impl Fn(P) -> P, value: impl Fn(P) -> f64, starts: &[P], step: f64) -> Vec<f64> {
    let mut out = Vec::new();
    for &start in starts {
        let mut p = start;
        let mut v = value(p);
        for _ in 0..20 {
            let k1 = t(p);
            let k2 = t(add(p, step / 2.0, k1));
            let k3 = t(add(p, step / 2.0, k2));
            let k4 = t(add(p, step, k3));
            let k = std::array::from_fn(|i| (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i]) / 6.0);
            p = add(p, step, k);
            let next = value(p);
            let rate = (next - v) / step;
            if !rate.is_finite() {
                break;
            }
            out.push(rate);
            v = next;
        }
    }
    out
}

/// The coefficient of variation of `rates`.
pub fn rate_cv(t: impl Fn(P) -> P, value: impl Fn(P) -> f64, starts: &[P], step: f64) -> f64 {
    let r = rates(t, value, starts, step);
    let mean = r.iter().sum::<f64>() / r.len() as f64;
    rms(&r.iter().map(|v| v - mean).collect::<Vec<_>>()) / mean.abs()
}
