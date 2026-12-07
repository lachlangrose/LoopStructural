//! Tests of the bounded solve of `SparseProblem` (T005). They fail while the
//! bodies are stubs.

use loop_interpolation_core::{CoreError, Settings, SparseProblem};

const INF: f64 = f64::INFINITY;

/// Settings with a tight CG tolerance. The ADMM tolerances are the defaults.
fn settings() -> Settings {
    Settings {
        tol: 1e-10,
        ..Settings::default()
    }
}

/// A problem with 3 unknowns and the 3 rows `x[i] = target[i]` (weight 1).
fn values(target: [f64; 3]) -> Result<SparseProblem, CoreError> {
    let mut p = SparseProblem::new(3)?;
    p.add_rows("value", 1, &[0, 1, 2], &[1.0; 3], &target, &[1.0; 3])?;
    Ok(p)
}

fn assert_close(x: &[f64], expected: &[f64], tol: f64) {
    assert_eq!(x.len(), expected.len());
    for (i, (a, b)) in x.iter().zip(expected).enumerate() {
        assert!((a - b).abs() <= tol, "x[{i}] = {a}, expected {b}");
    }
}

/// Minimise `|x - [5, 1, 0]|^2` with `x0 <= 2`: only `x0` moves to the bound.
#[test]
fn upper_bound_is_active() -> Result<(), CoreError> {
    let mut p = values([5.0, 1.0, 0.0])?;
    assert_eq!(p.add_bounds("upper", 1, &[0], &[1.0], &[-INF], &[2.0])?, 1);
    assert_eq!(p.n_bounds(), 1);
    let (x, report) = p.solve_bounded(&settings())?;
    assert!(report.converged);
    assert_close(&x, &[2.0, 1.0, 0.0], 2e-3);
    Ok(())
}

/// Minimise `|x - [1, 0, 0]|^2` with `x0 - x1 <= 0`. The minimum is on
/// `x0 = x1 = t`, where `(t - 1)^2 + t^2` gives `t = 0.5`.
#[test]
fn pair_bound_is_active() -> Result<(), CoreError> {
    let mut p = values([1.0, 0.0, 0.0])?;
    assert_eq!(
        p.add_bounds("pair", 2, &[0, 1], &[1.0, -1.0], &[-INF], &[0.0])?,
        1
    );
    let (x, report) = p.solve_bounded(&settings())?;
    assert!(report.converged);
    assert!((x[0] - x[1]).abs() <= 2e-3, "x = {x:?}");
    assert!((x[0] + x[1] - 1.0).abs() <= 2e-3, "x = {x:?}");
    assert!(x[2].abs() <= 2e-3, "x = {x:?}");
    Ok(())
}

#[test]
fn no_bounds_equals_the_plain_solve() -> Result<(), CoreError> {
    let p = values([5.0, 1.0, 0.0])?;
    let (plain, _) = p.clone().solve(&settings())?;
    let (bounded, _) = p.solve_bounded(&settings())?;
    assert_close(&bounded, &plain, 1e-9);
    Ok(())
}

#[test]
fn bad_bound_rows_are_dropped_with_a_warning() -> Result<(), CoreError> {
    for (lower, upper) in [(2.0, 1.0), (f64::NAN, 1.0), (0.0, f64::NAN)] {
        let mut p = values([5.0, 1.0, 0.0])?;
        let kept = p.add_bounds("bad", 1, &[0], &[1.0], &[lower], &[upper])?;
        assert_eq!(kept, 0, "bounds ({lower}, {upper})");
        assert_eq!(p.n_bounds(), 0);
        assert!(!p.warnings().is_empty(), "bounds ({lower}, {upper})");
    }
    Ok(())
}

/// `x0 >= 3` and `x0 <= 1` cannot both hold.
#[test]
fn contradictory_bounds_are_infeasible() -> Result<(), CoreError> {
    let mut p = values([5.0, 1.0, 0.0])?;
    p.add_bounds(
        "contradiction",
        1,
        &[0, 0],
        &[1.0, 1.0],
        &[3.0, -INF],
        &[INF, 1.0],
    )?;
    match p.solve_bounded(&settings()) {
        Err(CoreError::Infeasible { worst }) => {
            assert!(!worst.is_empty());
            assert!(worst.iter().all(|v| v.index < 2 && v.violation > 0.0));
        }
        other => panic!("expected Infeasible, got {other:?}"),
    }
    Ok(())
}

/// A large data weight must not make a feasible bound slow to reach.
#[test]
fn active_bound_with_a_large_data_weight() -> Result<(), CoreError> {
    let mut p = SparseProblem::new(3)?;
    p.add_rows(
        "value",
        1,
        &[0, 1, 2],
        &[1.0; 3],
        &[5.0, 1.0, 0.0],
        &[100.0, 1.0, 1.0],
    )?;
    p.add_bounds("upper", 1, &[0], &[1.0], &[-INF], &[2.0])?;
    let (x, report) = p.solve_bounded(&settings())?;
    assert!(report.converged);
    assert_close(&x, &[2.0, 1.0, 0.0], 2e-3);
    Ok(())
}

/// `2 x0 <= 4`, `x1 >= 4` and `-10 <= x2 <= 10` (not active).
#[test]
fn lower_and_unscaled_bounds() -> Result<(), CoreError> {
    let mut p = values([5.0, 1.0, 0.0])?;
    p.add_bounds(
        "mixed",
        1,
        &[0, 1, 2],
        &[2.0, 1.0, 1.0],
        &[-INF, 4.0, -10.0],
        &[4.0, INF, 10.0],
    )?;
    let (x, report) = p.solve_bounded(&settings())?;
    assert!(report.converged);
    assert_close(&x, &[2.0, 4.0, 0.0], 1e-2);
    Ok(())
}
