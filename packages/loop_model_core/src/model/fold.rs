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
    pub fn angle(&self, _s: f64) -> f64 {
        unimplemented!()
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

/// Return the fold direction, fold axis and dgz at world points (one row each).
pub fn deformed_orientation(
    _view: &Model,
    _fold: &FoldSpec,
    _points: &[[f64; 3]],
    _threads: usize,
) -> FoldDirections {
    unimplemented!()
}

/// Port of `resolve_fold_norm_target`. Return the target and the warnings.
pub fn fold_norm_target(
    _view: &Model,
    _fold: &FoldSpec,
    _normals: &[[f64; 6]],
    _fold_norm: f64,
    _alignment: Alignment,
    _threads: usize,
) -> (f64, Vec<String>) {
    unimplemented!()
}
