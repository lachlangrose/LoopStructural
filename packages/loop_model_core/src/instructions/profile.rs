//! The displacement profile of a fault entry.

use crate::error::ModelError;
use crate::fault::Profile;
use crate::fault::profile::Profile1;
use crate::recipe::{self, CubicConstraint, CubicConstraintType, FaultEntry, FunctionSpec};

/// The coefficients of the cubic of the Python class `BaseFault` for positive input.
const BASE_POSITIVE: [f64; 4] = [
    1.9999999999998892,
    -2.999999999999839,
    -2.8257447813134585e-16,
    0.9999999999999727,
];
/// The coefficients of the cubic of the Python class `BaseFault` for negative input.
const BASE_NEGATIVE: [f64; 4] = [
    1.9999999999998892,
    2.999999999999839,
    -2.8257447813134585e-16,
    -0.9999999999999727,
];

/// A cubic part of a built-in profile.
fn cubic(w: [f64; 4], lim: [f64; 2], min: f64, max: f64, points: [(f64, f64); 2]) -> Profile1 {
    Profile1::Cubic {
        w,
        lim,
        min,
        max,
        value_points: points.to_vec(),
    }
}

/// The profile `BaseFault` (`three` is false) or `BaseFault3D` (`three` is true) of the Python code.
fn base_profile(three: bool) -> Profile {
    let (pos_lim, neg_lim) = if three {
        ([-1.0, 1.0], [-1.0, 1.0])
    } else {
        ([0.0, 1.0], [-1.0, 0.0])
    };
    let (pos_max, neg_min) = if three {
        (1.0, -1.0)
    } else {
        (999999.0, -99999.0)
    };
    let positive = cubic(
        BASE_POSITIVE,
        pos_lim,
        -99999.0,
        pos_max,
        [(0.0, 1.0), (1.0, 0.0)],
    );
    let negative = cubic(
        BASE_NEGATIVE,
        neg_lim,
        neg_min,
        999999.0,
        [(0.0, -1.0), (-1.0, 0.0)],
    );
    Profile {
        scale: 0.5,
        gx: Profile1::Composite {
            positive: Box::new(positive),
            negative: Box::new(negative),
        },
        gy: if three {
            Profile1::SmoothPeak
        } else {
            Profile1::Ones
        },
        gz: Profile1::SmoothPeak,
    }
}

/// Make the eigenvalues and eigenvectors of a symmetric 4 x 4 matrix with the Jacobi method.
///
/// The columns of the second result are the eigenvectors.
fn jacobi(mut a: [[f64; 4]; 4]) -> ([f64; 4], [[f64; 4]; 4]) {
    let mut v = [[0.0; 4]; 4];
    for (i, row) in v.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    for _ in 0..100 {
        let off: f64 = (0..4)
            .flat_map(|i| (0..4).filter(move |&j| j != i).map(move |j| (i, j)))
            .map(|(i, j)| a[i][j] * a[i][j])
            .sum();
        if off < 1e-300 {
            break;
        }
        for p in 0..3 {
            for q in p + 1..4 {
                if a[p][q] == 0.0 {
                    continue;
                }
                let theta = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
                let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
                let t = if theta == 0.0 { 1.0 } else { t };
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for row in a.iter_mut() {
                    let (akp, akq) = (row[p], row[q]);
                    row[p] = c * akp - s * akq;
                    row[q] = s * akp + c * akq;
                }
                let (rp, rq) = (a[p], a[q]);
                for (k, (apk, aqk)) in rp.iter().zip(rq.iter()).enumerate() {
                    a[p][k] = c * apk - s * aqk;
                    a[q][k] = s * apk + c * aqk;
                }
                for row in v.iter_mut() {
                    let (vp, vq) = (row[p], row[q]);
                    row[p] = c * vp - s * vq;
                    row[q] = s * vp + c * vq;
                }
            }
        }
    }
    ([a[0][0], a[1][1], a[2][2], a[3][3]], v)
}

/// The 4 coefficients `[x^3, x^2, x, 1]` of a cubic part.
///
/// A value row is `[x^3, x^2, x, 1] = y`. A gradient row is `[3x^2, 2x, 1, 0] = y`.
/// The solution of the normal equations has the least norm: each eigenvalue of
/// `A^T A` with a size of at most `4 * f64::EPSILON` times the largest one is dropped.
fn solve_cubic(constraints: &[CubicConstraint]) -> Result<[f64; 4], String> {
    if constraints.len() < 3 {
        return Err("a cubic needs at least 3 constraints".to_string());
    }
    let mut ata = [[0.0; 4]; 4];
    let mut atb = [0.0; 4];
    for c in constraints {
        let row = match c.kind {
            CubicConstraintType::Value => [c.x.powi(3), c.x.powi(2), c.x, 1.0],
            CubicConstraintType::Gradient => [3.0 * c.x.powi(2), 2.0 * c.x, 1.0, 0.0],
        };
        for i in 0..4 {
            atb[i] += row[i] * c.y;
            for j in 0..4 {
                ata[i][j] += row[i] * row[j];
            }
        }
    }
    let (values, vectors) = jacobi(ata);
    let largest = values.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
    let mut w = [0.0; 4];
    for (k, &lambda) in values.iter().enumerate() {
        if lambda.abs() <= 4.0 * f64::EPSILON * largest {
            continue;
        }
        let coefficient: f64 = (0..4).map(|i| vectors[i][k] * atb[i]).sum::<f64>() / lambda;
        for (i, wi) in w.iter_mut().enumerate() {
            *wi += coefficient * vectors[i][k];
        }
    }
    if w.iter().all(|x| x.is_finite()) {
        Ok(w)
    } else {
        Err("the cubic constraints give no finite coefficients".to_string())
    }
}

/// Make a profile part from a function entry.
fn part(f: &FunctionSpec) -> Result<Profile1, String> {
    Ok(match f {
        FunctionSpec::Ones(_) => Profile1::Ones,
        FunctionSpec::Zeros(_) => Profile1::Zeros,
        FunctionSpec::SmoothPeak(_) => Profile1::SmoothPeak,
        FunctionSpec::Cubic(c) => Profile1::Cubic {
            w: solve_cubic(&c.constraints)?,
            lim: c.lim.unwrap_or([-1.0, 1.0]),
            max: c.max.unwrap_or(999999.0),
            min: c.min.unwrap_or(-99999.0),
            value_points: c
                .constraints
                .iter()
                .filter(|k| k.kind == CubicConstraintType::Value)
                .map(|k| (k.x, k.y))
                .collect(),
        },
        FunctionSpec::Pchip(p) => {
            Profile1::pchip(p.x.clone(), p.y.clone()).map_err(|e| e.to_string())?
        }
        FunctionSpec::Composite(c) => Profile1::Composite {
            positive: Box::new(part(&c.positive)?),
            negative: Box::new(part(&c.negative)?),
        },
    })
}

/// The profile of a fault entry. No `profile` block gives `BaseFault`.
///
/// A bad profile gives `Instructions`.
pub(crate) fn profile_of(entry: &FaultEntry) -> Result<Profile, ModelError> {
    let bad = |reason: String| ModelError::Instructions {
        feature: entry.name.clone(),
        reason,
    };
    match entry.profile.as_ref() {
        None | Some(recipe::Profile::BaseFault(_)) => Ok(base_profile(false)),
        Some(recipe::Profile::BaseFault3D(_)) => Ok(base_profile(true)),
        Some(recipe::Profile::Displacement(d)) => Ok(Profile {
            scale: d.scale,
            gx: part(&d.gx).map_err(bad)?,
            gy: part(&d.gy).map_err(bad)?,
            gz: part(&d.gz).map_err(bad)?,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REFERENCE: &str =
        include_str!("../../tests/data/instructions/ex_fault_3_drag_displacement__profile.json");

    fn con(kind: CubicConstraintType, x: f64, y: f64) -> CubicConstraint {
        CubicConstraint { kind, x, y }
    }

    #[test]
    fn drag_constraints_are_met() {
        use CubicConstraintType::{Gradient, Value};
        let c = [
            con(Value, 0.0, -1.0),
            con(Value, 1.0, 0.0),
            con(Gradient, 0.0, 0.0),
            con(Gradient, 1.0, 0.0),
        ];
        let w = solve_cubic(&c).unwrap();
        let f = |x: f64| w[0] * x.powi(3) + w[1] * x.powi(2) + w[2] * x + w[3];
        let g = |x: f64| 3.0 * w[0] * x * x + 2.0 * w[1] * x + w[2];
        assert!((f(0.0) + 1.0).abs() < 1e-10);
        assert!(f(1.0).abs() < 1e-10);
        assert!(g(0.0).abs() < 1e-10);
        assert!(g(1.0).abs() < 1e-10);
    }

    #[test]
    fn rank_deficient_matches_numpy() {
        let v: serde_json::Value = serde_json::from_str(REFERENCE).unwrap();
        let r = &v["rank_deficient"];
        let nums = |x: &serde_json::Value| -> Vec<f64> {
            x.as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_f64().unwrap())
                .collect()
        };
        let cs: Vec<CubicConstraint> = r["constraints"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| {
                let kind = if c["type"] == "value" {
                    CubicConstraintType::Value
                } else {
                    CubicConstraintType::Gradient
                };
                con(kind, c["x"].as_f64().unwrap(), c["y"].as_f64().unwrap())
            })
            .collect();
        let w = solve_cubic(&cs).unwrap();
        for (a, b) in w.iter().zip(nums(&r["w"])) {
            assert!((a - b).abs() < 1e-10, "{w:?}");
        }
        let lim = nums(&r["lim"]);
        let profile = Profile1::Cubic {
            w,
            lim: [lim[0], lim[1]],
            min: -99999.0,
            max: 999999.0,
            value_points: cs
                .iter()
                .filter(|k| k.kind == CubicConstraintType::Value)
                .map(|k| (k.x, k.y))
                .collect(),
        };
        for (x, y) in nums(&v["gx"]).into_iter().zip(nums(&r["values"])) {
            assert!((profile.eval(x) - y).abs() < 1e-9, "x = {x}");
        }
    }

    #[test]
    fn fewer_than_three_constraints_is_an_error() {
        let c = [
            con(CubicConstraintType::Value, 0.0, -1.0),
            con(CubicConstraintType::Gradient, 0.0, 0.0),
        ];
        assert!(solve_cubic(&c).is_err());
    }
}
