//! The fit of one rotation profile.

use super::lm::lmdif;
use super::pairwise_sum;
use super::svariogram::{Semivariogram, semivariogram};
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
    kind: ProfileType,
    coordinate: &[f64],
    angle: &[f64],
    wavelength: Option<f64>,
    calculate_wavelength: bool,
) -> Result<ProfileFit, String> {
    // Step 1: the guess. This part is outside the `try` of Python, so an error is an `Err`.
    let svariogram = if calculate_wavelength {
        Some(semivariogram(coordinate, angle)?)
    } else {
        None
    };
    let default_wavelength = match kind {
        ProfileType::FourierSeries => 1.0,
        _ => 0.0,
    };
    let mut w = default_wavelength;
    if let Some(sv) = &svariogram {
        w = sv.wavelengths.first().copied().ok_or_else(|| {
            "the semivariogram gives no wavelength; give the wavelength".to_string()
        })?;
    }
    if let Some(given) = wavelength {
        w = given;
    }
    match kind {
        ProfileType::FourierSeries => {
            if w <= 0.0 || !w.is_finite() {
                return Err(format!("the wavelength guess is {w}; give the wavelength"));
            }
            let guess = [0.0, 0.0, 0.0, w];
            // Step 2: the finite points.
            let (xs, ts) = finite_points(coordinate, angle);
            // Step 3: the fit.
            let residual = |p: &[f64], out: &mut [f64]| {
                for ((o, x), t) in out.iter_mut().zip(&xs).zip(&ts) {
                    let tau_w = std::f64::consts::TAU / p[3];
                    *o = t - (p[0] + p[1] * (tau_w * x).cos() + p[2] * (tau_w * x).sin());
                }
            };
            let result = lmdif(&residual, xs.len(), &guess);
            let success = (1..=4).contains(&result.info);
            let p = if success { result.x } else { guess.to_vec() };
            // Step 4: the update in order. A `w <= 0` stops it.
            let mut profile = RotationProfile::Fourier {
                c0: 0.0,
                c1: 0.0,
                c2: 0.0,
                w,
            };
            let mut updated = false;
            if let RotationProfile::Fourier { c0, c1, c2, w } = &mut profile {
                *c0 = p[0];
                *c1 = p[1];
                *c2 = p[2];
                if p[3] > 0.0 || p[3].is_nan() {
                    *w = p[3];
                    updated = true;
                }
            }
            Ok(ProfileFit {
                profile,
                converged: success && updated,
                svariogram,
                wavelength_guess: w,
            })
        }
        _ => {
            // Step 3: the fit always fails (3 guesses, 4 parameters).
            // Step 4: the update takes `origin`, `wavelength` and `min` from the guess
            // and stops at the missing `max`. A value that is not valid stops it earlier.
            let origin = mean(coordinate);
            let min =
                angle
                    .iter()
                    .map(|a| a.to_radians().atan())
                    .fold(f64::NEG_INFINITY, |m, v| {
                        if v.is_nan() || m.is_nan() {
                            f64::NAN
                        } else {
                            m.max(v)
                        }
                    });
            let mut parts = [0.0; 3];
            if origin.is_finite() {
                parts[0] = origin;
                if w.is_finite() {
                    parts[1] = w;
                    if min.is_finite() && min.abs() <= std::f64::consts::FRAC_PI_2 {
                        parts[2] = min;
                    }
                }
            }
            let profile = RotationProfile::Trigonometric {
                origin: parts[0],
                wavelength: parts[1],
                min: parts[2],
                max: 0.0,
            };
            Ok(ProfileFit {
                profile,
                converged: false,
                svariogram,
                wavelength_guess: w,
            })
        }
    }
}

/// Return the points where the coordinate and the angle are finite, with `tan(angle)`.
fn finite_points(coordinate: &[f64], angle: &[f64]) -> (Vec<f64>, Vec<f64>) {
    coordinate
        .iter()
        .zip(angle)
        .filter(|(x, a)| x.is_finite() && a.is_finite())
        .map(|(x, a)| (*x, a.to_radians().tan()))
        .unzip()
}

/// Return the mean of `values` (NaN for an empty slice).
fn mean(values: &[f64]) -> f64 {
    pairwise_sum(values) / values.len() as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    // The numbers come from this Python run (the LoopStructural copy of `fold_function/`):
    //
    //   import numpy as np
    //   from scipy.optimize import curve_fit
    //   from LoopStructural.modelling.features.fold.fold_function import (
    //       FourierSeriesFoldRotationAngleProfile as F, TrigoFoldRotationAngleProfile as T)
    //   x = np.linspace(0, 1000, 50)
    //   t = 0.2 + 0.5 * np.cos(2 * np.pi * x / 400) + 0.3 * np.sin(2 * np.pi * x / 400)
    //   a = np.rad2deg(np.arctan(t))                      # A1_ANGLE
    //   p = F(a, x); p.fit({})                            # case 1
    //   p.svario.find_wavelengths()[0]                    # 408.1632653061222
    //   p.params                                          # FIT1
    //   p = F(a, x); p.fit({"wavelength": 400.0})         # case 2
    //   p = F(a[:3], x[:3])                               # case 3
    //   p.fit({"wavelength": 400.0, "calculate_wavelength": False})
    //   p = T(a, x); p.fit({"wavelength": 400.0})         # case 5
    //   p.params   # origin 499.99999999999994, wavelength 400.0,
    //              # min 0.5862274530912983, max 0.0
    //   # case 6: 22 random points (X6, A6), guess wavelength 2552.225535122903
    //   curve_fit(F._function, X6, np.tan(np.deg2rad(A6)), p0=[0, 0, 0, 2552.225535122903])
    //   # gives w = -505.278181; the update sets c0, c1, c2 and then raises on w
    //   p = F(A6, X6)
    //   p.fit({"wavelength": 2552.225535122903, "calculate_wavelength": False})  # False
    //   p.params   # C6 below, w stays 2552.225535122903
    const A1_ANGLE: &[f64] = &[
        34.99202019855866,
        37.56245667402999,
        37.95921666881972,
        36.20823142952194,
        32.20535527549332,
        25.81862923013998,
        17.163721812205157,
        7.001127928821557,
        -3.170006990231487,
        -11.725325500986415,
        -17.650745655203817,
        -20.60819224853591,
        -20.565663914215936,
        -17.522944537404044,
        -11.51576415921684,
        -2.8968228592039087,
        7.298023081739708,
        17.435785226889603,
        26.032922654725883,
        32.35147769196124,
        36.288280319148306,
        37.97736260704024,
        37.51991749932848,
        34.88609529795798,
        29.939984235758654,
        22.604627532970312,
        13.20883910653367,
        2.8355478882245264,
        -6.860808261474113,
        -14.441676953956641,
        -19.194395422607492,
        -20.950574699589882,
        -19.709242698170087,
        -15.46758917607991,
        -8.341568363636792,
        1.0760081630295082,
        11.456042011120875,
        21.11927612296516,
        28.849414022502618,
        34.20597006565981,
        37.225528322970526,
        38.05044737942607,
        36.733772026747566,
        33.193636581685254,
        27.287926300810536,
        19.05166508243415,
        9.089905208368718,
        -1.218706635072524,
        -10.203718881746228,
        -16.699244233993586,
    ];
    const X6: &[f64] = &[
        25.879495077199778,
        50.22218766565156,
        58.73140290659406,
        109.0849550965145,
        334.1744315687054,
        386.58149591153267,
        414.17612108291854,
        432.8321602052811,
        482.5192052379781,
        492.17556349173907,
        545.6344879910806,
        552.626928309991,
        555.4019793428788,
        556.2610551524533,
        607.2503505915622,
        629.6096314984715,
        711.6082700743117,
        714.6949778296456,
        742.9484300075837,
        764.8750067376936,
        802.738921607071,
        925.8647183698712,
    ];
    const A6: &[f64] = &[
        -0.9509045050869119,
        -11.532533799499076,
        -14.83204123159029,
        -27.97506940433825,
        27.49008589812156,
        34.83335987775444,
        34.34158767579528,
        32.324738637705266,
        19.805939888764097,
        16.169365849521803,
        -7.4065759771129684,
        -10.361053975081534,
        -11.492870474891598,
        -11.83808171616808,
        -26.816677974889128,
        -29.702829889800547,
        -21.749030910581663,
        -20.862661274763937,
        -10.850572743095277,
        -1.2858664259494297,
        15.432484148851449,
        33.80530444069743,
    ];

    const GUESS1: f64 = 408.1632653061222;
    const FIT1: [f64; 4] = [
        0.19999999999999998,
        0.49999999999999883,
        0.2999999999999991,
        400.0,
    ];
    const GUESS6: f64 = 2552.225535122903;
    const C6: [f64; 3] = [0.05606614604851509, 0.13345253551428127, 0.6300129527749174];

    fn x1() -> Vec<f64> {
        (0..50).map(|i| 1000.0 * i as f64 / 49.0).collect()
    }

    fn assert_rel(name: &str, actual: f64, expected: f64, rel: f64) {
        assert!(
            (actual - expected).abs() <= rel * expected.abs().max(1.0),
            "{name}: {actual} against {expected}"
        );
    }

    #[test]
    fn fourier_fit_with_calculated_wavelength() {
        let x = x1();
        let fit = fit_profile(ProfileType::FourierSeries, &x, A1_ANGLE, None, true).unwrap();
        assert!(fit.converged);
        assert_rel("guess", fit.wavelength_guess, GUESS1, 1e-9);
        assert!(fit.svariogram.is_some());
        let RotationProfile::Fourier { c0, c1, c2, w } = fit.profile else {
            panic!("not a Fourier profile");
        };
        for (name, actual, expected) in [
            ("c0", c0, FIT1[0]),
            ("c1", c1, FIT1[1]),
            ("c2", c2, FIT1[2]),
            ("w", w, FIT1[3]),
        ] {
            assert_rel(name, actual, expected, 1e-6);
        }
        for (s, a) in x.iter().zip(A1_ANGLE) {
            assert!((fit.profile.angle(*s) - a).abs() < 0.1, "angle at {s}");
        }
    }

    #[test]
    fn fourier_fit_with_given_wavelength() {
        let x = x1();
        let fit = fit_profile(ProfileType::FourierSeries, &x, A1_ANGLE, Some(400.0), true).unwrap();
        assert!(fit.converged);
        assert_eq!(fit.wavelength_guess, 400.0);
        for (s, a) in x.iter().zip(A1_ANGLE) {
            assert!((fit.profile.angle(*s) - a).abs() < 0.1, "angle at {s}");
        }
    }

    #[test]
    fn fewer_points_than_parameters_keeps_the_guess() {
        let x = x1();
        let fit = fit_profile(
            ProfileType::FourierSeries,
            &x[..3],
            &A1_ANGLE[..3],
            Some(400.0),
            false,
        )
        .unwrap();
        assert!(!fit.converged);
        assert_eq!(fit.wavelength_guess, 400.0);
        assert_eq!(
            fit.profile,
            RotationProfile::Fourier {
                c0: 0.0,
                c1: 0.0,
                c2: 0.0,
                w: 400.0
            }
        );
    }

    #[test]
    fn a_wavelength_guess_of_zero_is_an_error() {
        let x = x1();
        let err =
            fit_profile(ProfileType::FourierSeries, &x, A1_ANGLE, Some(0.0), false).unwrap_err();
        assert!(err.contains("give the wavelength"), "{err}");
    }

    #[test]
    fn trigonometric_fit_gives_the_partial_profile_of_op6() {
        let x = x1();
        let fit = fit_profile(ProfileType::Trigonometric, &x, A1_ANGLE, Some(400.0), true).unwrap();
        assert!(!fit.converged);
        assert_eq!(fit.wavelength_guess, 400.0);
        let RotationProfile::Trigonometric {
            origin,
            wavelength,
            min,
            max,
        } = fit.profile
        else {
            panic!("not a trigonometric profile");
        };
        assert_rel("origin", origin, 499.99999999999994, 1e-9);
        assert_eq!(wavelength, 400.0);
        assert_rel("min", min, 0.5862274530912983, 1e-9);
        assert_eq!(max, 0.0);
    }

    #[test]
    fn a_negative_fitted_wavelength_gives_a_partial_update() {
        let fit = fit_profile(ProfileType::FourierSeries, X6, A6, Some(GUESS6), false).unwrap();
        assert!(!fit.converged);
        assert_eq!(fit.wavelength_guess, GUESS6);
        let RotationProfile::Fourier { c0, c1, c2, w } = fit.profile else {
            panic!("not a Fourier profile");
        };
        for (name, actual, expected) in [("c0", c0, C6[0]), ("c1", c1, C6[1]), ("c2", c2, C6[2])] {
            assert_rel(name, actual, expected, 1e-4);
        }
        assert_eq!(w, GUESS6);
    }
}
