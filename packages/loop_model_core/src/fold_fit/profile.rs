//! The fit of one rotation profile.

use super::svariogram::Semivariogram;
use crate::model::fold::RotationProfile;
use crate::recipe::ProfileType;

/// How a profile was made.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProfileSource {
    Supplied,
    Fitted { converged: bool },
}

/// The result of the fit of one rotation profile.
#[derive(Debug, Clone, PartialEq)]
pub struct ProfileFit {
    pub profile: RotationProfile,
    pub converged: bool,
    pub svariogram: Option<Semivariogram>,
    /// The first guess of the wavelength (from the S-variogram or the recipe).
    pub wavelength_guess: f64,
}

/// Port of `BaseFoldRotationAngleProfile.fit` for a new profile of `kind`.
///
/// `Err` is a Python build error (the guess fails). `converged == false` is a caught
/// failure (the guess, or a partial update, is kept).
pub(crate) fn fit_profile(
    _kind: ProfileType,
    _coordinate: &[f64],
    _angle: &[f64],
    _wavelength: Option<f64>,
    _calculate_wavelength: bool,
) -> Result<ProfileFit, String> {
    unimplemented!("spec 025 T021")
}
