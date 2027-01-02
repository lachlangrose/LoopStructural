//! Fold geometry: rotation profiles and the fold directions at points.

#[cfg(feature = "recipe")]
use crate::fold_fit::{ProfileSource, Semivariogram};
use crate::model::ModelSnapshot;
use crate::model::build::{Alignment, Reference};
use crate::model::eval::EvalError;
use loop_common_core::error::CoreError;
use loop_common_core::evaluate::VectorEvaluator;
use std::sync::Arc;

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

/// How the fold axis was found.
#[cfg(feature = "recipe")]
#[derive(Debug, Clone, PartialEq)]
pub enum AxisSource {
    /// The `fold_axis` key.
    Given([f64; 3]),
    /// The mean of the intersection lineations (`av_fold_axis`).
    MeanLineation([f64; 3]),
    /// An axis rotation profile against frame coordinate 1.
    Rotation(ProfileReport),
}

/// One rotation profile and its data.
#[cfg(feature = "recipe")]
#[derive(Debug, Clone, PartialEq)]
pub struct ProfileReport {
    /// How the profile was found.
    pub source: ProfileSource,
    /// The profile with its parameters.
    pub profile: RotationProfile,
    /// The rotation angles at the data points, in degrees.
    pub angles: Vec<f64>,
    /// The frame coordinate at the data points.
    pub coordinate: Vec<f64>,
    /// `None` for a supplied profile or a loaded model.
    pub svariogram: Option<Semivariogram>,
}

/// The fold of one folded feature after a build or a load.
#[cfg(feature = "recipe")]
#[derive(Debug, Clone, PartialEq)]
pub struct FoldReport {
    /// The name of the folded feature.
    pub feature: String,
    /// The name of its fold frame.
    pub frame: String,
    /// How the fold axis was found.
    pub axis: AxisSource,
    /// The limb rotation profile.
    pub limb: ProfileReport,
    /// True if the normal of the fold is inverted.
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

fn frame_values(
    view: &ModelSnapshot,
    r: &Reference,
    p: &[V3],
    threads: usize,
) -> Result<Vec<f64>, EvalError> {
    match r {
        Reference::Feature(i) => view.feature_values(*i, p, threads),
        Reference::FaultMember { .. } | Reference::Direction(_) => Ok(vec![f64::NAN; p.len()]),
    }
}

fn frame_gradients(
    view: &ModelSnapshot,
    r: &Reference,
    scale: f64,
    p: &[V3],
    threads: usize,
) -> Result<Vec<V3>, EvalError> {
    match r {
        Reference::Feature(i) => Ok(view.feature_gradients(*i, p, scale, threads)?.0),
        Reference::FaultMember { .. } | Reference::Direction(_) => Ok(vec![[f64::NAN; 3]; p.len()]),
    }
}

/// Return the fold direction, fold axis and dgz at world points (one row each). If `view`
/// has the directions of the fold frame, `t1` of coordinate 0 replaces the gradient of
/// coordinate 1 (spec 035). A frame feature that is not in `view` is an error.
pub fn deformed_orientation(
    view: &ModelSnapshot,
    fold: &FoldSpec,
    points: &[[f64; 3]],
    threads: usize,
) -> Result<FoldDirections, EvalError> {
    let [f0, f1] = &fold.frame;
    let [s0, s1] = fold.scale;
    let mut dgx = frame_gradients(view, f0, s0, points, threads)?;
    let gx = frame_values(view, f0, points, threads)?;
    let axis: Vec<V3> = match &fold.axis {
        FoldAxis::Constant(a) => vec![*a; points.len()],
        FoldAxis::Rotation(profile) => {
            let mut dx = dgx.clone();
            // The entry is under the slot of coordinate 0.
            let direction = match f0 {
                Reference::Feature(i) => view.frame_directions.get(i),
                Reference::FaultMember { .. } | Reference::Direction(_) => None,
            };
            let mut dy = match direction {
                Some(d) => dgx.iter().map(|&g| d.direction(1, g)).collect(),
                None => frame_gradients(view, f1, s1, points, threads)?,
            };
            unit_finite_rows(&mut dx);
            unit_finite_rows(&mut dy);
            let gy = frame_values(view, f1, points, threads)?;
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
    Ok((dir, axis, dgz))
}

/// The vector field of a fold that a [`FoldEvaluator`] gives.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FoldField {
    /// The unit fold direction.
    Orientation,
    /// The unit fold axis. A constant axis has a value at all points.
    Axis,
    /// `target * dgz`, with `dgz` a unit vector. The length is the absolute value of `target`
    /// (the fold norm target, see [`fold_norm_target`]). A negative target turns the vector.
    DipIsogon { target: f64 },
}

/// A fold vector field for a support constraint. It takes world points and gives world vectors.
/// A vector is NaN where the fold is not defined.
#[derive(Debug, Clone)]
pub struct FoldEvaluator {
    view: Arc<ModelSnapshot>,
    fold: Arc<FoldSpec>,
    kind: FoldField,
    threads: usize,
}

impl FoldEvaluator {
    /// Make an evaluator. `view` must have the features of the fold frame. If
    /// it does not, [`VectorEvaluator::try_vectors`] gives an error and
    /// [`VectorEvaluator::vectors`] gives NaN.
    pub fn new(
        view: Arc<ModelSnapshot>,
        fold: Arc<FoldSpec>,
        kind: FoldField,
        threads: usize,
    ) -> Self {
        Self {
            view,
            fold,
            kind,
            threads,
        }
    }
}

impl VectorEvaluator for FoldEvaluator {
    fn vectors(&self, points: &[f64]) -> Vec<f64> {
        self.try_vectors(points)
            .unwrap_or_else(|_| vec![f64::NAN; points.len()])
    }

    fn try_vectors(&self, points: &[f64]) -> Result<Vec<f64>, CoreError> {
        // The model and `deformed_orientation` use world coordinates: no frame change.
        let (dir, axis, dgz) = deformed_orientation(
            &self.view,
            &self.fold,
            points.as_chunks::<3>().0,
            self.threads,
        )
        .map_err(|e| CoreError::InvalidInput {
            constraint: "fold frame".to_string(),
            reason: e.to_string(),
        })?;
        let (mut v, length) = match self.kind {
            FoldField::Orientation => (dir, 1.0),
            FoldField::Axis => (axis, 1.0),
            FoldField::DipIsogon { target } => (dgz, target),
        };
        unit_finite_rows(&mut v);
        Ok(v.as_flattened().iter().map(|x| x * length).collect())
    }
}

/// Port of `resolve_fold_norm_target`. Return the target and the warnings.
pub fn fold_norm_target(
    view: &ModelSnapshot,
    fold: &FoldSpec,
    normals: &[[f64; 6]],
    fold_norm: f64,
    alignment: Alignment,
    threads: usize,
) -> Result<(f64, Vec<String>), EvalError> {
    let mut target = fold_norm;
    let mut warnings = Vec::new();
    if matches!(alignment, Alignment::None) || normals.is_empty() {
        return Ok((target, warnings));
    }
    let points: Vec<V3> = normals.iter().map(|r| [r[0], r[1], r[2]]).collect();
    let (_, _, dgz) = deformed_orientation(view, fold, &points, threads)?;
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
        return Ok((target, warnings));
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
    Ok((target, warnings))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fault::{BlockSettings, Extension, FaultChain, GridField};
    use crate::mesh::field::SupportField;
    use crate::model::Feature;
    use loop_common_core::bbox::BoundingBox;
    use loop_common_core::grid::StructuredGrid3D;
    use loop_common_core::transform::RigidTransform;

    const N: usize = 11;

    /// A rotation about z and then about x, with an origin that is not zero.
    fn frame() -> RigidTransform {
        let (s, c) = 0.6f64.sin_cos();
        let (t, d) = (-0.35f64).sin_cos();
        let r = [[c, -s, 0.0], [d * s, d * c, -t], [t * s, t * c, d]];
        RigidTransform::new([10.0, -4.0, 3.0], r).unwrap()
    }

    /// A feature on the local grid [-5, 5]^3 in `frame`, with node values `f(local point)`.
    fn feature(f: impl Fn([f64; 3]) -> f64) -> Option<Arc<Feature>> {
        let values = (0..N * N * N)
            .map(|i| f([i % N, i / N % N, i / N / N].map(|k| k as f64 - 5.0)))
            .collect::<Vec<f64>>();
        Some(Arc::new(Feature {
            name: "frame".into(),
            field: SupportField::Grid(GridField {
                grid: StructuredGrid3D::new([-5.0; 3], [N; 3], [1.0; 3]),
                frame: Some(frame()),
                data: values.into(),
            }),
            order: vec![],
            regions: vec![],
        }))
    }

    /// Return the evaluator of a plane fold frame. In the local frame, coordinate 0 is
    /// `x + 0.5 y`, coordinate 1 is `z` and the fold axis is y.
    fn evaluator(kind: FoldField) -> FoldEvaluator {
        let view = ModelSnapshot {
            chain: FaultChain {
                faults: vec![],
                block: BlockSettings {
                    side_epsilon: 1e-9,
                    extension: Extension::Smooth,
                    exact: 0.25,
                    limit: 0.5,
                    step: 1e-3,
                },
            },
            features: vec![feature(|p| p[0] + 0.5 * p[1]), feature(|p| p[2])],
            groups: Arc::new(vec![]),
            bounds: BoundingBox {
                origin: [-20.0; 3],
                maximum: [20.0; 3],
            },
            basement: None,
            frame_directions: Default::default(),
        };
        let fold = FoldSpec {
            frame: [Reference::Feature(0), Reference::Feature(1)],
            scale: [1.0, 1.0],
            axis: FoldAxis::Constant(frame().vector_to_world([0.0, 1.0, 0.0])),
            limb: RotationProfile::Fourier {
                c0: 0.3,
                c1: 0.5,
                c2: -0.2,
                w: 4.0,
            },
            invert_norm: false,
        };
        FoldEvaluator::new(Arc::new(view), Arc::new(fold), kind, 1)
    }

    const LOCAL: [[f64; 3]; 3] = [[0.5, 1.0, -1.0], [2.0, -1.0, 0.5], [-1.5, 2.0, 3.0]];

    /// The Python fold directions at `LOCAL` for the plane frame with no rotation
    /// (as in `tests/fold_build.rs`).
    const DIRECTION: [[f64; 3]; 3] = [
        [0.8899883189799697, 0.447213595499958, 0.08899883189799701],
        [0.877896155219394, 0.447213595499958, -0.17116758060744378],
        [0.700143292175441, 0.447213595499958, 0.5565962364423023],
    ];

    /// Check that the evaluator gives, at the world positions of `LOCAL`, the world vectors
    /// of the local vectors `want`.
    fn assert_world(kind: FoldField, want: [[f64; 3]; 3]) {
        let points = LOCAL.map(|p| frame().to_world(p));
        let got = evaluator(kind).vectors(points.as_flattened());
        let want = want.map(|v| frame().vector_to_world(v));
        assert_eq!(got.len(), 9);
        for (g, w) in got.iter().zip(want.as_flattened()) {
            assert!((g - w).abs() < 1e-12, "{kind:?}: {got:?} is not {want:?}");
        }
    }

    #[test]
    fn the_evaluator_takes_world_points_and_gives_world_vectors() {
        assert_world(FoldField::Orientation, DIRECTION);
        assert_world(FoldField::Axis, [[0.0, 1.0, 0.0]; 3]);
        for target in [2.5, -2.5] {
            assert_world(FoldField::DipIsogon { target }, [[0.0, 0.0, target]; 3]);
        }
    }

    #[test]
    fn a_point_outside_the_fold_frame_has_no_vector() {
        let outside = frame().to_world([20.0, 0.0, 0.0]);
        for kind in [FoldField::Orientation, FoldField::DipIsogon { target: 1.0 }] {
            let v = evaluator(kind).vectors(&outside);
            assert!(v.iter().all(|x| x.is_nan()), "{kind:?}: {v:?}");
        }
    }

    #[test]
    fn a_missing_frame_feature_is_an_error_and_not_a_panic() {
        let mut fold = evaluator(FoldField::Orientation);
        Arc::make_mut(&mut fold.view).features.truncate(1);
        Arc::make_mut(&mut fold.fold).frame = [Reference::Feature(1), Reference::Feature(0)];
        let error = fold.try_vectors(&[0.0; 6]).unwrap_err();
        assert_eq!(
            error.to_string(),
            "invalid input in fold frame: feature index 1 is out of range"
        );
        let vectors = fold.vectors(&[0.0; 6]);
        assert!(vectors.len() == 6 && vectors.iter().all(|v| v.is_nan()));
    }
}
