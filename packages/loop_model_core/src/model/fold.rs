//! Fold geometry: rotation profiles and the fold directions at points.

use crate::model::Model;
use crate::model::build::{Alignment, Reference};

/// A built-in fold rotation profile with the fitted parameters.
#[derive(Debug, Clone, PartialEq)]
pub enum RotationProfile {
    Fourier {
        c0: f64,
        c1: f64,
        c2: f64,
        w: f64,
    },
    Trigonometric {
        origin: f64,
        wavelength: f64,
        min: f64,
        max: f64,
    },
}

impl RotationProfile {
    /// Return the rotation angle in degrees at the frame coordinate `s`.
    pub fn angle(&self, s: f64) -> f64 {
        let tau = std::f64::consts::TAU;
        let f = match *self {
            Self::Fourier { c0, c1, c2, w } => {
                c0 + c1 * (tau / w * s).cos() + c2 * (tau / w * s).sin()
            }
            Self::Trigonometric {
                origin,
                wavelength,
                min,
                max,
            } => {
                ((max - min) / 2.0).tan() * (tau * (s - origin) / wavelength).sin()
                    + ((max + min) / 2.0).tan()
            }
        };
        f.atan().to_degrees()
    }
}

/// The fold axis: a constant direction or a rotation profile.
#[derive(Debug, Clone, PartialEq)]
pub enum FoldAxis {
    Constant([f64; 3]),
    Rotation(RotationProfile),
}

/// The fold of a folded feature (port of `FoldEvent`).
#[derive(Debug, Clone, PartialEq)]
pub struct FoldSpec {
    /// Fold frame coordinates 0 and 1 (model features).
    pub frame: [Reference; 2],
    /// Gradient scale of each frame coordinate.
    pub scale: [f64; 2],
    pub axis: FoldAxis,
    pub limb: RotationProfile,
    pub invert_norm: bool,
}

/// Fold direction, fold axis and dgz, one world row for each point.
pub type FoldDirections = (Vec<[f64; 3]>, Vec<[f64; 3]>, Vec<[f64; 3]>);

type V3 = [f64; 3];

fn norm(v: V3) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(v: V3) -> V3 {
    let n = norm(v);
    v.map(|x| x / n)
}

/// Divide the rows without NaN by their norm (rows with NaN stay as they are).
fn unit_finite_rows(v: &mut [V3]) {
    for r in v.iter_mut().filter(|r| r.iter().all(|x| !x.is_nan())) {
        *r = unit(*r);
    }
}

/// Return `R^T v`, with `R` the rotation matrix of `angle` degrees about `axis` (`rot_mat`).
fn rotate(axis: V3, angle: f64, v: V3) -> V3 {
    let (s, c) = angle.to_radians().sin_cos();
    let cc = 1.0 - c;
    let [x, y, z] = axis;
    let r = [
        [x * x * cc + c, x * y * cc - z * s, z * x * cc + y * s],
        [x * y * cc + z * s, y * y * cc + c, y * z * cc - x * s],
        [z * x * cc - y * s, y * z * cc + x * s, z * z * cc + c],
    ];
    // The Python einsum "ijk,ki->kj" sums over the first matrix index.
    [0, 1, 2].map(|j| r[0][j] * v[0] + r[1][j] * v[1] + r[2][j] * v[2])
}

fn frame_values(view: &Model, r: &Reference, p: &[V3], threads: usize) -> Vec<f64> {
    match r {
        Reference::Feature(i) => view
            .feature_values(*i, p, threads)
            .expect("fold frame feature exists"),
        Reference::FaultMember { .. } => vec![f64::NAN; p.len()],
    }
}

fn frame_gradients(view: &Model, r: &Reference, scale: f64, p: &[V3], threads: usize) -> Vec<V3> {
    match r {
        Reference::Feature(i) => {
            view.feature_gradients(*i, p, scale, threads)
                .expect("fold frame feature exists")
                .0
        }
        Reference::FaultMember { .. } => vec![[f64::NAN; 3]; p.len()],
    }
}

/// Return the fold direction, fold axis and dgz at world points (one row each).
pub fn deformed_orientation(
    view: &Model,
    fold: &FoldSpec,
    points: &[[f64; 3]],
    threads: usize,
) -> FoldDirections {
    let [f0, f1] = &fold.frame;
    let [s0, s1] = fold.scale;
    let mut dgx = frame_gradients(view, f0, s0, points, threads);
    let gx = frame_values(view, f0, points, threads);
    let axis: Vec<V3> = match &fold.axis {
        FoldAxis::Constant(a) => vec![*a; points.len()],
        FoldAxis::Rotation(profile) => {
            let mut dx = dgx.clone();
            let mut dy = frame_gradients(view, f1, s1, points, threads);
            unit_finite_rows(&mut dx);
            unit_finite_rows(&mut dy);
            let gy = frame_values(view, f1, points, threads);
            (0..points.len())
                .map(|k| unit(rotate(dx[k].map(|x| -x), profile.angle(gy[k]), dy[k])))
                .collect()
        }
    };
    unit_finite_rows(&mut dgx);
    let (mut dir, mut dgz) = (Vec::new(), Vec::new());
    for k in 0..points.len() {
        let finite = dgx[k].iter().all(|x| !x.is_nan());
        let (g, a) = (dgx[k], axis[k]);
        let mut z = if finite {
            unit([
                g[1] * a[2] - g[2] * a[1],
                g[2] * a[0] - g[0] * a[2],
                g[0] * a[1] - g[1] * a[0],
            ])
        } else {
            [f64::NAN; 3]
        };
        if fold.invert_norm {
            z = z.map(|x| -x);
        }
        dgz.push(z);
        dir.push(unit(rotate(a, fold.limb.angle(gx[k]), g)));
    }
    (dir, axis, dgz)
}

/// Port of `resolve_fold_norm_target`. Return the target and the warnings.
pub fn fold_norm_target(
    view: &Model,
    fold: &FoldSpec,
    normals: &[[f64; 6]],
    fold_norm: f64,
    alignment: Alignment,
    threads: usize,
) -> (f64, Vec<String>) {
    let mut target = fold_norm;
    let mut warnings = Vec::new();
    if matches!(alignment, Alignment::None) || normals.is_empty() {
        return (target, warnings);
    }
    let points: Vec<V3> = normals.iter().map(|r| [r[0], r[1], r[2]]).collect();
    let (_, _, dgz) = deformed_orientation(view, fold, &points, threads);
    let mut dots: Vec<f64> = normals
        .iter()
        .zip(&dgz)
        .filter_map(|(r, &z)| {
            let n = [r[3], r[4], r[5]];
            let (nn, zn) = (norm(n), norm(z));
            let finite = n.iter().chain(&z).all(|x| x.is_finite());
            (finite && nn > 1e-12 && zn > 1e-12).then(|| dot(unit(z), unit(n)))
        })
        .collect();
    if dots.is_empty() {
        return (target, warnings);
    }
    dots.sort_by(f64::total_cmp);
    let m = dots.len();
    let median = if m % 2 == 1 {
        dots[m / 2]
    } else {
        (dots[m / 2 - 1] + dots[m / 2]) / 2.0
    };
    if median < -0.2 {
        warnings.push(format!(
            "Detected dgz opposite to normal constraints (median dot {median:.3}). fold_norm may need sign inversion."
        ));
        if matches!(alignment, Alignment::Correct) {
            target *= -1.0;
            warnings.push(format!(
                "Auto-correcting fold_norm sign to {target:.3} using dgz_alignment='correct'."
            ));
        }
    }
    (target, warnings)
}
