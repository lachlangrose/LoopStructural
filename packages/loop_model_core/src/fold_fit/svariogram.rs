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

/// Port of `find_peaks_and_troughs` (NumPy `sign`: 0 for 0; NaN is not equal to anything).
pub(crate) fn peaks_and_troughs(_x: &[f64], _y: &[f64]) -> (Vec<f64>, Vec<f64>) {
    unimplemented!("spec 025 T019")
}

/// Port of `SVariogram(coordinate, angle).find_wavelengths()` with no step, no nsteps
/// and no lags. An error is a case where Python raises (fewer than 2 lags, a step that
/// is not finite).
pub(crate) fn semivariogram(_coordinate: &[f64], _angle: &[f64]) -> Result<Semivariogram, String> {
    unimplemented!("spec 025 T019")
}
