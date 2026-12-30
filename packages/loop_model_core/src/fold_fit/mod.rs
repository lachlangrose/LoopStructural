//! The fit of the fold angles and the rotation profiles (port of the Python fold fit).

pub mod lm;
pub mod profile;
pub mod svariogram;

pub use profile::ProfileSource;
pub use svariogram::Semivariogram;

use crate::data::PreparedData;
use crate::mesh::field::FieldEval;
use crate::model::ModelSnapshot;
use crate::model::build::Reference;
use crate::model::eval::EvalError;
use crate::model::fold::{FoldSpec, deformed_orientation};

/// The data of a folded feature for the angles: world points and vectors, the gradient
/// rows first, then the normal rows (OP1: raw, not restored).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FoldData {
    pub points: Vec<[f64; 3]>,
    pub vectors: Vec<[f64; 3]>,
}

/// Return the rows of the prepared data with a finite `gx gy gz`, then those with a
/// finite `nx ny nz` (the order of `get_gradient_constraints` and `get_norm_constraints`).
pub(crate) fn fold_data(data: &PreparedData) -> FoldData {
    let column = |name: &str| -> Option<&Vec<f64>> {
        data.columns
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| v)
    };
    let mut out = FoldData::default();
    let (Some(x), Some(y), Some(z)) = (column("X"), column("Y"), column("Z")) else {
        return out;
    };
    for names in [["gx", "gy", "gz"], ["nx", "ny", "nz"]] {
        let (Some(a), Some(b), Some(c)) = (column(names[0]), column(names[1]), column(names[2]))
        else {
            continue;
        };
        for i in 0..data.rows {
            let v = [a[i], b[i], c[i]];
            if v.iter().all(|t| t.is_finite()) {
                out.points.push([x[i], y[i], z[i]]);
                out.vectors.push(v);
            }
        }
    }
    out
}

/// Port of `calculate_intersection_lineation`. Coordinate 0 is read with no fault (its
/// field only, `faults_enabled = False`). An empty `data` is an error.
pub(crate) fn intersection_lineations(
    view: &ModelSnapshot,
    frame0: usize,
    data: &FoldData,
) -> Result<Vec<[f64; 3]>, String> {
    if data.points.is_empty() {
        return Err("No data points to calculate the intersection lineation".to_string());
    }
    let Some(Some(feature)) = view.features.get(frame0) else {
        return Err(format!("feature index {frame0} is not available"));
    };
    Ok(data
        .points
        .iter()
        .zip(&data.vectors)
        .map(|(&p, &v)| {
            // Python divides the gradient by the length of the point (not of the gradient).
            let s1g = feature.field.gradient(p).map(|x| x / dot(p, p).sqrt());
            unit(cross(s1g, unit(v)))
        })
        .collect())
}

/// The mean of the rows, as `np.mean(axis=0)` (NaN gives NaN).
pub(crate) fn mean_lineation(lineations: &[[f64; 3]]) -> [f64; 3] {
    let mut sum = [0.0; 3];
    for row in lineations {
        for (s, v) in sum.iter_mut().zip(row) {
            *s += v;
        }
    }
    sum.map(|s| s / lineations.len() as f64)
}

type V3 = [f64; 3];

fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Divide the vector by its length.
fn unit(v: V3) -> V3 {
    let n = dot(v, v).sqrt();
    v.map(|x| x / n)
}

/// Return the unit projection of `v` on the plane normal to the unit vector `n`
/// (`n x (v x n)`, then divided by its length).
fn project_unit(n: V3, v: V3) -> V3 {
    unit(cross(n, cross(v, n)))
}

/// Port of `calculate_fold_axis_rotation`: (angles in degrees, frame coordinate 1).
/// No data gives `([0.0], [0.0])`. If `view` has the directions of the frame, `t1` of
/// coordinate 0 replaces the gradient of coordinate 1 (spec 035).
pub(crate) fn axis_rotation_angles(
    view: &ModelSnapshot,
    frame: [usize; 2],
    scale: [f64; 2],
    data: &FoldData,
    threads: usize,
) -> Result<(Vec<f64>, Vec<f64>), EvalError> {
    let points = &data.points;
    if points.is_empty() {
        return Ok((vec![0.0], vec![0.0]));
    }
    let g0 = view
        .feature_gradients(frame[0], points, scale[0], threads)?
        .0;
    let g1 = match view.frame_directions.get(&frame[0]) {
        Some(d) => g0.iter().map(|&g| d.direction(1, g)).collect(),
        None => {
            view.feature_gradients(frame[1], points, scale[1], threads)?
                .0
        }
    };
    let coordinate = view.feature_values(frame[1], points, threads)?;
    let angles = (0..points.len())
        .map(|k| {
            let s1g = unit(g0[k]);
            let s1gyg = unit(g1[k]);
            let l1 = unit(data.vectors[k]);
            let far = dot(project_unit(s1g, l1), project_unit(s1g, s1gyg));
            let mut far = far.clamp(-1.0, 1.0).acos().to_degrees() - 90.0;
            if far > 90.0 {
                far -= 180.0;
            }
            if far < -90.0 {
                far += 180.0;
            }
            far
        })
        .collect();
    Ok((angles, coordinate))
}

/// Port of `calculate_fold_limb_rotation` with an axis: (angles in degrees, frame
/// coordinate 0). `fold.limb` is not read. No data gives `([0.0], [0.0])`.
pub(crate) fn limb_rotation_angles(
    view: &ModelSnapshot,
    fold: &FoldSpec,
    data: &FoldData,
    threads: usize,
) -> Result<(Vec<f64>, Vec<f64>), EvalError> {
    let points = &data.points;
    if points.is_empty() {
        return Ok((vec![0.0], vec![0.0]));
    }
    let [Reference::Feature(f0), _] = &fold.frame else {
        let missing = vec![f64::NAN; points.len()];
        return Ok((missing.clone(), missing));
    };
    let g0 = view
        .feature_gradients(*f0, points, fold.scale[0], threads)?
        .0;
    let coordinate = view.feature_values(*f0, points, threads)?;
    let axis = deformed_orientation(view, fold, points, threads)?.1;
    let angles = (0..points.len())
        .map(|k| {
            let s0g = unit(data.vectors[k]);
            let s1g = unit(g0[k]);
            let r2 = dot(project_unit(axis[k], s1g), project_unit(axis[k], s0g));
            r2.asin().to_degrees()
        })
        .collect();
    Ok((angles, coordinate))
}

/// Return the sum of the numbers in the order that NumPy uses: 8 partial sums for a block of up
/// to 128 numbers, and halves for more. A different order can change the last bit.
pub(crate) fn pairwise_sum(values: &[f64]) -> f64 {
    const BLOCK: usize = 128;
    let n = values.len();
    if n < 8 {
        return values.iter().fold(0.0, |s, v| s + v);
    }
    if n <= BLOCK {
        let mut r: [f64; 8] = std::array::from_fn(|k| values[k]);
        let mut i = 8;
        while i + 8 <= n {
            for (k, rk) in r.iter_mut().enumerate() {
                *rk += values[i + k];
            }
            i += 8;
        }
        let mut sum = ((r[0] + r[1]) + (r[2] + r[3])) + ((r[4] + r[5]) + (r[6] + r[7]));
        for v in &values[i..] {
            sum += v;
        }
        return sum;
    }
    let half = n / 2 - (n / 2) % 8;
    pairwise_sum(&values[..half]) + pairwise_sum(&values[half..])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fault::{BlockSettings, Extension, FaultChain, GridField};
    use crate::frame_direction::{FrameDirection, FrameHeading};
    use crate::mesh::field::SupportField;
    use crate::model::Feature;
    use crate::model::build::Reference;
    use crate::model::fold::{FoldAxis, RotationProfile};
    use loop_common_core::bbox::BoundingBox;
    use loop_common_core::grid::StructuredGrid3D;
    use std::sync::Arc;

    const N: usize = 11;

    fn feature(f: impl Fn(f64, f64, f64) -> f64) -> Option<Arc<Feature>> {
        let mut values = Vec::new();
        for k in 0..N {
            for j in 0..N {
                for i in 0..N {
                    values.push(f(i as f64 - 5.0, j as f64 - 5.0, k as f64 - 5.0));
                }
            }
        }
        Some(Arc::new(Feature {
            name: "frame".into(),
            field: SupportField::Grid(GridField {
                grid: StructuredGrid3D::new([-5.0; 3], [N; 3], [1.0; 3]),
                frame: None,
                data: values.into(),
            }),
            order: vec![],
            regions: vec![],
        }))
    }

    /// A plane fold frame: coordinate 0 is `x + 0.5 y`, coordinate 1 is `z`.
    fn plane_frame_model() -> ModelSnapshot {
        ModelSnapshot {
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
            features: vec![feature(|x, y, _| x + 0.5 * y), feature(|_, _, z| z)],
            groups: Arc::new(vec![]),
            bounds: BoundingBox {
                origin: [-5.0; 3],
                maximum: [5.0; 3],
            },
            basement: None,
            frame_directions: Default::default(),
        }
    }

    fn constant_axis_fold() -> FoldSpec {
        FoldSpec {
            frame: [Reference::Feature(0), Reference::Feature(1)],
            scale: [1.0, 1.0],
            axis: FoldAxis::Constant([0.0, 1.0, 0.0]),
            limb: RotationProfile::Fourier {
                c0: 0.3,
                c1: 0.5,
                c2: -0.2,
                w: 4.0,
            },
            invert_norm: false,
        }
    }

    // The numbers come from this Python run (real `FoldFrame` methods, with fake features
    // and a fake builder; the frame is `x + 0.5 y` and `z`):
    //
    //   import numpy as np
    //   from LoopStructural.modelling.features.fold._foldframe import FoldFrame
    //   class F:
    //       def __init__(s, v, g): s.v = v; s.g = g; s.faults_enabled = True
    //       def evaluate_gradient(s, p): return np.tile(np.array(s.g, float), (len(p), 1))
    //       def evaluate_value(s, p): return s.v(np.asarray(p))
    //   class B:
    //       name = "b"
    //       def __init__(s, g, n): s.g = np.array(g, float); s.n = np.array(n, float)
    //       def get_gradient_constraints(s): return s.g.copy()
    //       def get_norm_constraints(s): return s.n.copy()
    //   fr = FoldFrame.__new__(FoldFrame)
    //   fr.features = [F(lambda p: p[:, 0] + 0.5 * p[:, 1], [1, 0.5, 0]),
    //                  F(lambda p: p[:, 2], [0, 0, 1])]
    //   rng = np.random.default_rng(7)
    //   pts = np.round(rng.uniform(-2, 2, (10, 3)), 3)
    //   nor = np.round(rng.normal(size=(10, 3)), 3)
    //   b = B(np.hstack([pts[:6], nor[:6]]), np.hstack([pts[6:], nor[6:]]))
    //   axis = lambda p: np.tile([0., 1., 0.], (len(p), 1))
    //   fr.calculate_fold_limb_rotation(b, axis=axis)   # LIMB, LIMB_S
    //   fr.calculate_fold_axis_rotation(b)              # AXIS, AXIS_S
    //   fr.calculate_intersection_lineation(b)          # LINEATION
    const POINTS: [[f64; 3]; 10] = [
        [0.5, 1.589, 1.103],
        [-1.099, -0.799, 1.494],
        [-1.979, 1.285, 1.188],
        [-0.128, -0.788, -0.886],
        [-0.981, -0.22, 0.018],
        [0.214, 1.982, 1.171],
        [0.489, 1.956, -1.139],
        [-1.359, 0.45, -1.824],
        [-1.857, 0.06, -0.135],
        [1.669, 0.517, 0.056],
    ];
    const NORMALS: [[f64; 3]; 10] = [
        [-1.53, -0.478, -0.979],
        [-0.809, 1.061, -0.808],
        [-0.033, 0.884, -0.584],
        [-0.112, 0.11, 0.064],
        [-1.225, 0.076, 1.359],
        [-1.547, 0.859, 0.119],
        [-0.641, 2.0, 0.762],
        [-1.199, 0.075, 0.577],
        [-0.189, 0.683, -0.067],
        [0.667, 1.439, -0.676],
    ];
    const LIMB: [f64; 10] = [
        -57.386070556005016,
        -45.03543337798932,
        -3.234164650293479,
        -60.25511870305777,
        -42.03143835787416,
        -85.60129464500449,
        -40.07079332833066,
        -64.30154158534097,
        -70.4807179477895,
        44.61604296608772,
    ];
    const LIMB_S: [f64; 10] = [
        1.2945, -1.4985, -1.3365, -0.522, -1.091, 1.205, 1.467, -1.134, -1.827, 1.9275,
    ];
    const AXIS: [f64; 10] = [
        75.30740538244615,
        31.650736070144234,
        35.9450040034431,
        -23.318421851711875,
        -65.62296312659824,
        -4.659213820415246,
        -20.16006495791582,
        -43.72394000292062,
        5.503179237426153,
        34.35902554816492,
    ];
    const AXIS_S: [f64; 10] = [
        1.103, 1.494, 1.188, -0.886, 0.018, 1.171, -1.139, -1.824, -0.135, 0.056,
    ];
    const LINEATION: [[f64; 3]; 10] = [
        [-0.43258995353203555, 0.8651799070640711, 0.253632924747077],
        [-0.2346708238244504, 0.4693416476489008, 0.8512626047394356],
        [-0.2625181539693188, 0.5250363079386376, 0.8095808138677109],
        [
            0.17702537972135943,
            -0.35405075944271885,
            0.9183191573045519,
        ],
        [0.4073441244699278, -0.8146882489398556, 0.4127394108867481],
        [
            0.036326725891341734,
            -0.07265345178268347,
            0.9966954624809309,
        ],
        [0.15412947679252784, -0.3082589535850557, 0.9387334669214197],
        [0.3091070738600359, -0.6182141477200718, 0.7226784101164444],
        [-0.04288822434824975, 0.0857764486964995, 0.9953908785302741],
        [-0.25239697261712424, 0.5047939452342485, 0.8255173172432867],
    ];

    fn data() -> FoldData {
        FoldData {
            points: POINTS.to_vec(),
            vectors: NORMALS.to_vec(),
        }
    }

    fn near(a: &[f64], b: &[f64], tol: f64) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() <= tol)
    }

    #[test]
    fn limb_angles_match_python() {
        let (angles, coordinate) =
            limb_rotation_angles(&plane_frame_model(), &constant_axis_fold(), &data(), 1).unwrap();
        assert!(near(&angles, &LIMB, 1e-8), "{angles:?}");
        assert!(near(&coordinate, &LIMB_S, 1e-8), "{coordinate:?}");
    }

    #[test]
    fn limb_angles_of_no_data_are_zero() {
        let (angles, coordinate) = limb_rotation_angles(
            &plane_frame_model(),
            &constant_axis_fold(),
            &FoldData::default(),
            1,
        )
        .unwrap();
        assert_eq!((angles, coordinate), (vec![0.0], vec![0.0]));
    }

    #[test]
    fn axis_angles_match_python() {
        let (angles, coordinate) =
            axis_rotation_angles(&plane_frame_model(), [0, 1], [1.0, 1.0], &data(), 1).unwrap();
        assert!(near(&angles, &AXIS, 1e-8), "{angles:?}");
        assert!(near(&coordinate, &AXIS_S, 1e-8), "{coordinate:?}");
    }

    #[test]
    fn axis_angles_use_t1_of_the_frame_direction() {
        // Coordinate 0 is in the slot 1. The gradient of coordinate 1 is x, but `t1` is z.
        let mut view = plane_frame_model();
        view.features = vec![feature(|x, _, _| x), feature(|x, y, _| x + 0.5 * y)];
        let angles = |view: &ModelSnapshot| {
            axis_rotation_angles(view, [1, 0], [1.0, 1.0], &data(), 1)
                .unwrap()
                .0
        };
        assert!(!near(&angles(&view), &AXIS, 1.0));
        let heading = FrameHeading {
            axis: [0.0, 0.0, 1.0],
            pitch: std::f64::consts::FRAC_PI_2,
        };
        view.frame_directions.insert(
            1,
            FrameDirection {
                heading,
                min_gradient: 0.1,
            },
        );
        let got = angles(&view);
        assert!(near(&got, &AXIS, 1e-8), "{got:?}");
    }

    #[test]
    fn lineations_match_python() {
        let got = intersection_lineations(&plane_frame_model(), 0, &data()).unwrap();
        assert_eq!(got.len(), LINEATION.len());
        for (g, w) in got.iter().zip(&LINEATION) {
            assert!(near(g, w, 1e-12), "{g:?} {w:?}");
        }
    }

    #[test]
    fn a_missing_frame_feature_is_an_error() {
        let mut view = plane_frame_model();
        view.features[0] = None;
        let missing = EvalError::NotSupported { index: 0 };
        let axis = axis_rotation_angles(&view, [0, 1], [1.0, 1.0], &data(), 1);
        assert_eq!(axis.unwrap_err(), missing);
        let limb = limb_rotation_angles(&view, &constant_axis_fold(), &data(), 1);
        assert_eq!(limb.unwrap_err(), missing);
    }

    #[test]
    fn lineations_of_no_data_are_an_error() {
        assert!(intersection_lineations(&plane_frame_model(), 0, &FoldData::default()).is_err());
    }

    #[test]
    fn mean_lineation_is_the_column_mean() {
        let mean = mean_lineation(&LINEATION);
        let want: [f64; 3] =
            std::array::from_fn(|k| LINEATION.iter().map(|r| r[k]).sum::<f64>() / 10.0);
        assert!(near(&mean, &want, 1e-12), "{mean:?}");
    }

    #[test]
    fn mean_lineation_with_a_nan_row_is_nan() {
        let mut rows = LINEATION.to_vec();
        rows[3] = [f64::NAN; 3];
        assert!(mean_lineation(&rows).iter().all(|v| v.is_nan()));
    }

    #[test]
    fn fold_data_has_the_gradient_rows_then_the_normal_rows() {
        // Rows: 0 gradient, 1 normal, 2 both (gradient first), 3 neither, 4 gradient.
        let nan = f64::NAN;
        let column = |name, v: [f64; 5]| (name, v.to_vec());
        let data = PreparedData {
            rows: 5,
            columns: vec![
                column("X", [0.0, 1.0, 2.0, 3.0, 4.0]),
                column("Y", [10.0, 11.0, 12.0, 13.0, 14.0]),
                column("Z", [20.0, 21.0, 22.0, 23.0, 24.0]),
                column("gx", [1.0, nan, 2.0, nan, 3.0]),
                column("gy", [1.5, nan, 2.5, nan, 3.5]),
                column("gz", [1.7, nan, 2.7, nan, 3.7]),
                column("nx", [nan, 4.0, 5.0, nan, nan]),
                column("ny", [nan, 4.5, 5.5, nan, nan]),
                column("nz", [nan, 4.7, 5.7, nan, nan]),
            ],
        };
        let got = fold_data(&data);
        assert_eq!(
            got.points,
            vec![
                [0.0, 10.0, 20.0],
                [2.0, 12.0, 22.0],
                [4.0, 14.0, 24.0],
                [1.0, 11.0, 21.0],
                [2.0, 12.0, 22.0],
            ]
        );
        assert_eq!(
            got.vectors,
            vec![
                [1.0, 1.5, 1.7],
                [2.0, 2.5, 2.7],
                [3.0, 3.5, 3.7],
                [4.0, 4.5, 4.7],
                [5.0, 5.5, 5.7],
            ]
        );
    }
}
