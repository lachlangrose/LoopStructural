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
