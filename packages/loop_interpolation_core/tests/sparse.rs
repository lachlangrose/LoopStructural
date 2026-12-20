//! Tests of `SparseProblem` (T007). They fail while the bodies are stubs.

use loop_interpolation_core::{CoreError, Precision, Settings, SparseProblem};

const N: usize = 50;

/// A dense row: its entries (column, coefficient), target and weight.
type DenseRow = (Vec<(usize, f64)>, f64, f64);

/// Settings with a tight tolerance, so that the solve error is small.
fn tight() -> Settings {
    Settings {
        tol: 1e-14,
        max_iter: 20000,
        ..Settings::default()
    }
}

/// The chain of 50 unknowns: 49 rows `x[i] - x[i+1] = 0` (weight 1) and the
/// 2 value rows `x[0] = 0`, `x[49] = 1` (weight 10).
fn chain(ridge: Option<f64>) -> Result<SparseProblem, CoreError> {
    let mut p = SparseProblem::new(N)?;
    let mut cols = Vec::new();
    let mut coefs = Vec::new();
    for i in 0..N - 1 {
        cols.extend([i, i + 1]);
        coefs.extend([1.0, -1.0]);
    }
    p.add_rows("chain", 2, &cols, &coefs, &[0.0; N - 1], &[1.0; N - 1])?;
    p.add_rows(
        "value",
        1,
        &[0, N - 1],
        &[1.0, 1.0],
        &[0.0, 1.0],
        &[10.0, 10.0],
    )?;
    if let Some(r) = ridge {
        p.set_ridge_factor(r)?;
    }
    Ok(p)
}

/// Dense solution of `(A^T W^2 A + r^2 I) x = A^T W^2 b` for the chain.
/// The chain rows have the norm sqrt(2), so the solver divides them by it.
fn dense_chain(ridge: f64) -> Vec<f64> {
    let s = 0.5f64.sqrt();
    let mut rows: Vec<DenseRow> = Vec::new();
    for i in 0..N - 1 {
        rows.push((vec![(i, s), (i + 1, -s)], 0.0, 1.0));
    }
    rows.push((vec![(0, 1.0)], 0.0, 10.0));
    rows.push((vec![(N - 1, 1.0)], 1.0, 10.0));
    let mut m = vec![vec![0.0; N + 1]; N];
    for (r, row) in m.iter_mut().enumerate() {
        row[r] = ridge * ridge;
    }
    for (entries, b, w) in &rows {
        for &(i, ai) in entries {
            for &(j, aj) in entries {
                m[i][j] += w * w * ai * aj;
            }
            m[i][N] += w * w * ai * b;
        }
    }
    // Gaussian elimination with partial pivoting.
    for c in 0..N {
        let p = (c..N)
            .max_by(|&a, &b| m[a][c].abs().total_cmp(&m[b][c].abs()))
            .unwrap();
        m.swap(c, p);
        for r in c + 1..N {
            let f = m[r][c] / m[c][c];
            let pivot_row = m[c].clone();
            for (k, v) in pivot_row.iter().enumerate().skip(c) {
                m[r][k] -= f * v;
            }
        }
    }
    let mut x = vec![0.0; N];
    for c in (0..N).rev() {
        let tail: f64 = (c + 1..N).map(|k| m[c][k] * x[k]).sum();
        x[c] = (m[c][N] - tail) / m[c][c];
    }
    x
}

fn max_diff(a: &[f64], b: &[f64]) -> f64 {
    assert_eq!(a.len(), b.len());
    a.iter()
        .zip(b)
        .map(|(p, q)| (p - q).abs())
        .fold(0.0, f64::max)
}

#[test]
fn chain_equals_dense_solution() {
    let (x, report) = chain(None).unwrap().solve(&tight()).unwrap();
    assert!(report.converged);
    assert!(max_diff(&x, &dense_chain(1e-8)) < 1e-8);
}

#[test]
fn nan_row_is_dropped_with_warning() {
    let mut p = SparseProblem::new(2).unwrap();
    let kept = p
        .add_rows(
            "blk",
            1,
            &[0, 1, 1],
            &[1.0, 1.0, 1.0],
            &[1.0, f64::NAN, 2.0],
            &[1.0, 1.0, 1.0],
        )
        .unwrap();
    assert_eq!(kept, 2);
    assert_eq!(p.n_rows(), 2);
    assert_eq!(p.warnings().len(), 1);
    // Plan D1: "<name>: <k> rows with NaN were dropped".
    assert!(p.warnings()[0].contains("blk: 1 rows with NaN"));
}

#[test]
fn row_is_normalised() {
    let solve = |coef: f64, target: f64| {
        let mut p = SparseProblem::new(2).unwrap();
        p.add_rows("a", 2, &[0, 1], &[coef, coef], &[target], &[1.0])
            .unwrap();
        p.add_rows("b", 1, &[0], &[1.0], &[1.0], &[1.0]).unwrap();
        p.solve(&tight()).unwrap().0
    };
    let s = 0.5f64.sqrt();
    let a = solve(2.0, 4.0);
    let b = solve(s, 2.0 * s); // target 4 / norm 2.828 = 1.414 (Python parity)
    assert!(max_diff(&a, &b) < 1e-10);
}

#[test]
fn equal_columns_add() {
    let mut p = SparseProblem::new(2).unwrap();
    // The row [1, 1] on the columns [0, 0] is the row [2] on the column 0.
    p.add_rows("a", 2, &[0, 0], &[1.0, 1.0], &[2.0], &[1.0])
        .unwrap();
    p.add_rows("b", 1, &[1], &[1.0], &[3.0], &[1.0]).unwrap();
    let (x, _) = p.solve(&tight()).unwrap();
    assert!(max_diff(&x, &[1.0, 3.0]) < 1e-8);
}

#[test]
fn ridge_changes_result_as_dense_formula() {
    let (x0, _) = chain(None).unwrap().solve(&tight()).unwrap();
    let (x, _) = chain(Some(1e-3)).unwrap().solve(&tight()).unwrap();
    let dense = dense_chain(1e-3);
    assert!(max_diff(&x, &dense) < 1e-8);
    assert!(max_diff(&x, &x0) > 1e-8);
}

#[test]
fn start_with_solution_needs_at_most_one_iteration() {
    let (x, _) = chain(None).unwrap().solve(&tight()).unwrap();
    let mut p = chain(None).unwrap();
    p.set_start(&x).unwrap();
    let (_, report) = p.solve(&Settings::default()).unwrap();
    assert!(report.iterations <= 1);
}

#[test]
fn errors() {
    let mut p = chain(None).unwrap();
    let f32_settings = Settings {
        precision: Precision::F32,
        ..Settings::default()
    };
    assert!(matches!(
        p.clone().solve(&f32_settings),
        Err(CoreError::Unsupported { .. })
    ));
    assert!(matches!(
        SparseProblem::new(3).unwrap().solve(&Settings::default()),
        Err(CoreError::NoConstraints)
    ));
    assert!(matches!(
        p.add_rows("bad", 1, &[N], &[1.0], &[0.0], &[1.0]),
        Err(CoreError::InvalidInput { .. })
    ));
}
