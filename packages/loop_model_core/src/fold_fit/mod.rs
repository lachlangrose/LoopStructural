//! The fit of the fold angles and the rotation profiles (port of the Python fold fit).

pub mod lm;
pub mod profile;
pub mod svariogram;

// No code uses these exports until T033. Remove the allow then.
#[allow(unused_imports)]
pub use profile::{ProfileFit, ProfileSource};
#[allow(unused_imports)]
pub use svariogram::Semivariogram;

use crate::data::PreparedData;
use crate::model::ModelSnapshot;
use crate::model::fold::FoldSpec;

/// The data of a folded feature for the angles: world points and vectors, the gradient
/// rows first, then the normal rows (OP1: raw, not restored).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FoldData {
    pub points: Vec<[f64; 3]>,
    pub vectors: Vec<[f64; 3]>,
}

/// Return the rows of the prepared data with a finite `gx gy gz`, then those with a
/// finite `nx ny nz` (the order of `get_gradient_constraints` and `get_norm_constraints`).
pub(crate) fn fold_data(_data: &PreparedData) -> FoldData {
    unimplemented!("spec 025 T015")
}

/// Port of `calculate_intersection_lineation`. Coordinate 0 is read with no fault (its
/// field only, `faults_enabled = False`). An empty `data` is an error.
pub(crate) fn intersection_lineations(
    _view: &ModelSnapshot,
    _frame0: usize,
    _data: &FoldData,
) -> Result<Vec<[f64; 3]>, String> {
    unimplemented!("spec 025 T016")
}

/// The mean of the rows, as `np.mean(axis=0)` (NaN gives NaN).
pub(crate) fn mean_lineation(_lineations: &[[f64; 3]]) -> [f64; 3] {
    unimplemented!("spec 025 T016")
}

/// Port of `calculate_fold_axis_rotation`: (angles in degrees, frame coordinate 1).
pub(crate) fn axis_rotation_angles(
    _view: &ModelSnapshot,
    _frame: [usize; 2],
    _scale: [f64; 2],
    _data: &FoldData,
    _threads: usize,
) -> (Vec<f64>, Vec<f64>) {
    unimplemented!("spec 025 T017")
}

/// Port of `calculate_fold_limb_rotation` with an axis: (angles in degrees, frame
/// coordinate 0). `fold.limb` is not read. No data gives `([0.0], [0.0])`.
pub(crate) fn limb_rotation_angles(
    _view: &ModelSnapshot,
    _fold: &FoldSpec,
    _data: &FoldData,
    _threads: usize,
) -> (Vec<f64>, Vec<f64>) {
    unimplemented!("spec 025 T018")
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
                values,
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
            limb_rotation_angles(&plane_frame_model(), &constant_axis_fold(), &data(), 1);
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
        );
        assert_eq!((angles, coordinate), (vec![0.0], vec![0.0]));
    }

    #[test]
    fn axis_angles_match_python() {
        let (angles, coordinate) =
            axis_rotation_angles(&plane_frame_model(), [0, 1], [1.0, 1.0], &data(), 1);
        assert!(near(&angles, &AXIS, 1e-8), "{angles:?}");
        assert!(near(&coordinate, &AXIS_S, 1e-8), "{coordinate:?}");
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
