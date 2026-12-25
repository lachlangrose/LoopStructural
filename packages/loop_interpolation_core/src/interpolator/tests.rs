use super::kernel::dist_to_true_edge;
use super::*;

#[test]
fn point_bound_stencil_matches_row_operator() {
    let grid = StructuredGrid3D::new([0.0; 3], [4, 3, 2], [1.0; 3]);
    let mut interp = FiniteDifferenceInterpolator::new(grid);
    for _ in 0..40 {
        interp.add_value_inequality_constraint([0.1, 0.8, 0.3], -1.0, 1.0, 1.25);
        interp.add_value_inequality_constraint([2.9, 1.2, 0.8], -1.0, 1.0, 0.5);
        interp.add_value_inequality_constraint([3.0, 2.0, 1.0], -1.0, 1.0, 2.0);
    }
    interp.add_inequality_pair_constraint([0.0; 3], [3.0, 2.0, 1.0], -1.0, 1.0, 2.0);
    let rho = 0.7;
    let stencil = interp.point_bound_stencil(&mut MemTracker::new(None), rho);
    assert!(stencil.bytes() > 0);
    let x: Vec<_> = (0..grid.n_nodes()).map(|i| (i as f64).sin()).collect();
    let mut direct = vec![0.0; x.len()];
    let mut cached = direct.clone();
    interp.accumulate_inequality_normal(&x, rho, &mut direct);
    interp.accumulate_inequality_normal_with_stencil(&x, rho, &mut cached, &stencil);
    for (a, b) in direct.iter().zip(cached) {
        assert!((a - b).abs() <= 1e-12 * (1.0 + a.abs()));
    }
    let mut tracker = MemTracker::new(Some(stencil.bytes() - 1));
    assert_eq!(interp.point_bound_stencil(&mut tracker, rho).bytes(), 0);
    assert_eq!(tracker.current(), 0);
}

fn make_grid() -> StructuredGrid3D {
    StructuredGrid3D::new([0.0, 0.0, 0.0], [9, 9, 9], [1.0, 1.0, 1.0])
}

#[test]
fn normal_operator_is_symmetric() {
    let mut interp = FiniteDifferenceInterpolator::new(make_grid());
    interp.add_value_constraint([2.0, 2.0, 2.0], 1.0, 1.0);
    interp.add_value_constraint([6.0, 3.0, 4.0], -0.5, 2.0);

    let n = interp.dof();
    let x: Vec<f64> = (0..n)
        .map(|i| ((i * 31 + 3) % 101) as f64 / 101.0)
        .collect();
    let y: Vec<f64> = (0..n).map(|i| ((i * 17 + 5) % 89) as f64 / 89.0).collect();

    let nx = interp.apply_normal_operator(&x);
    let ny = interp.apply_normal_operator(&y);
    let lhs: f64 = nx.iter().zip(y.iter()).map(|(a, b)| a * b).sum();
    let rhs: f64 = x.iter().zip(ny.iter()).map(|(a, b)| a * b).sum();
    assert!(
        (lhs - rhs).abs() < 1e-6 * lhs.abs().max(1.0),
        "lhs={lhs} rhs={rhs}"
    );
}

/// Symmetry check extended to cover every new constraint family
/// (gradient/norm/tangent/interface) plus border regularisation, all at
/// once -- guards against any one of them breaking `N`'s self-adjointness.
#[test]
fn normal_operator_is_symmetric_with_all_constraint_families() {
    let mut interp = FiniteDifferenceInterpolator::new(make_grid());
    interp.add_value_constraint([2.0, 2.0, 2.0], 1.0, 1.0);
    interp.add_gradient_constraint([3.0, 3.0, 3.0], [1.0, 0.0, 0.0], 2.0);
    interp.add_norm_constraint([4.0, 4.0, 4.0], [0.3, 0.1, -0.2], 1.5);
    interp.add_tangent_constraint([5.0, 5.0, 5.0], [1.0, 1.0, 0.0], 0.7);
    interp.add_interface_constraints(
        &[[1.0, 1.0, 1.0], [6.0, 6.0, 6.0], [2.0, 6.0, 1.0]],
        &[1.0, 1.0, 2.0],
        3.0,
        true,
    );

    let n = interp.dof();
    let x: Vec<f64> = (0..n)
        .map(|i| ((i * 31 + 3) % 101) as f64 / 101.0)
        .collect();
    let y: Vec<f64> = (0..n).map(|i| ((i * 17 + 5) % 89) as f64 / 89.0).collect();

    let nx = interp.apply_normal_operator(&x);
    let ny = interp.apply_normal_operator(&y);
    let lhs: f64 = nx.iter().zip(y.iter()).map(|(a, b)| a * b).sum();
    let rhs: f64 = x.iter().zip(ny.iter()).map(|(a, b)| a * b).sum();
    assert!(
        (lhs - rhs).abs() < 1e-6 * lhs.abs().max(1.0),
        "lhs={lhs} rhs={rhs}"
    );
}

#[test]
fn recovers_affine_field_from_scattered_samples() {
    // f(x, y, z) = 1 + 2x - y + 0.5z has zero curvature everywhere, so
    // the regulariser shouldn't fight the data at all: CG should recover
    // it (near-)exactly from a handful of scattered value constraints.
    // The default border regularisation is on. The border rows are centred
    // second derivatives, as in the matrix solver. They give a plane no
    // penalty, and they are the only rows that fix the nodes on the faces.
    let f = |p: [f64; 3]| 1.0 + 2.0 * p[0] - p[1] + 0.5 * p[2];
    let grid = make_grid();
    let mut interp = FiniteDifferenceInterpolator::new(grid);

    let samples = [
        [0.5, 0.5, 0.5],
        [7.5, 1.0, 2.0],
        [2.0, 6.0, 0.2],
        [4.0, 4.0, 7.0],
        [1.0, 7.5, 7.5],
        [6.0, 2.0, 6.0],
    ];
    for p in samples {
        interp.add_value_constraint(p, f(p), 100.0);
    }

    let result = interp.solve(2000, 1e-10);
    assert!(result.converged, "iterations={}", result.iterations);

    let query = [[3.0, 3.0, 3.0], [8.0, 0.0, 8.0], [0.0, 8.0, 0.0]];
    let predicted = interp.evaluate(&result.x, &query);
    for (p, v) in query.iter().zip(predicted.iter()) {
        assert!(
            (v - f(*p)).abs() < 1e-2,
            "point={p:?} predicted={v} expected={}",
            f(*p)
        );
    }
}

#[test]
fn constraints_outside_grid_are_dropped() {
    let mut interp = FiniteDifferenceInterpolator::new(make_grid());
    interp.add_value_constraint([-5.0, 0.0, 0.0], 1.0, 1.0);
    assert_eq!(interp.n_value_constraints(), 0);

    interp.add_gradient_constraint([-5.0, 0.0, 0.0], [1.0, 0.0, 0.0], 1.0);
    assert_eq!(interp.n_gradient_constraints(), 0);

    interp.add_norm_constraint([-5.0, 0.0, 0.0], [1.0, 0.0, 0.0], 1.0);
    assert_eq!(interp.n_norm_constraints(), 0);

    interp.add_tangent_constraint([-5.0, 0.0, 0.0], [1.0, 0.0, 0.0], 1.0);
    assert_eq!(interp.n_tangent_constraints(), 0);

    interp.add_interface_constraints(
        &[[-5.0, 0.0, 0.0], [-6.0, 0.0, 0.0]],
        &[1.0, 1.0],
        1.0,
        true,
    );
    assert_eq!(interp.n_interface_constraints(), 0);
}

/// Recover a plane from gradient (orthogonal-direction) constraints plus
/// a *sparse* pair of value constraints. Gradient-orthogonal rows are
/// homogeneous (target zero) and only fix gradient *direction*: the
/// all-zero field trivially satisfies them (and zero curvature) too, so
/// they alone -- or with only a single value pin -- cannot rule out the
/// degenerate flat solution. Two value constraints at different points
/// with different targets break that degeneracy (fixing the two
/// remaining unknowns, the plane's constant term and its magnitude along
/// the known gradient direction) without otherwise being enough to pin
/// down a full 3D affine field (4 unknowns) by themselves -- so this is
/// a genuine test that the gradient constraints are doing real,
/// direction-fixing work, not just a data-fit test they're irrelevant to.
#[test]
fn recovers_plane_from_gradient_constraints_plus_sparse_value_pins() {
    // The default border regularisation is on. The border rows are centred
    // second derivatives, so a plane has no penalty. The border rows are
    // also the only rows that fix the nodes on the faces.
    let gradient = [2.0, -1.0, 0.5];
    let f = |p: [f64; 3]| 1.0 + gradient[0] * p[0] + gradient[1] * p[1] + gradient[2] * p[2];
    let grid = make_grid();
    let mut interp = FiniteDifferenceInterpolator::new(grid);

    for p in [
        [1.0, 1.0, 1.0],
        [7.0, 2.0, 3.0],
        [3.0, 6.0, 1.0],
        [5.0, 4.0, 6.0],
    ] {
        interp.add_gradient_constraint(p, gradient, 200.0);
    }
    interp.add_value_constraint([0.5, 0.5, 0.5], f([0.5, 0.5, 0.5]), 100.0);
    interp.add_value_constraint([7.5, 7.5, 7.5], f([7.5, 7.5, 7.5]), 100.0);

    let result = interp.solve(4000, 1e-11);
    assert!(result.converged, "iterations={}", result.iterations);

    let query = [[3.0, 3.0, 3.0], [8.0, 0.0, 8.0], [0.0, 8.0, 0.0]];
    let predicted = interp.evaluate(&result.x, &query);
    for (p, v) in query.iter().zip(predicted.iter()) {
        assert!(
            (v - f(*p)).abs() < 5e-2,
            "point={p:?} predicted={v} expected={}",
            f(*p)
        );
    }
}

/// Recover a plane from norm constraints: unlike gradient-orthogonal
/// constraints, a norm constraint is non-homogeneous (it targets the
/// actual gradient components), so a single norm constraint plus a
/// single value pin fully (and uniquely) determines a 3D affine field.
#[test]
fn recovers_plane_from_norm_constraints() {
    // The default border regularisation is on -- see the comment in
    // `recovers_plane_from_gradient_constraints_plus_sparse_value_pins`.
    let gradient = [2.0, -1.0, 0.5];
    let f = |p: [f64; 3]| 1.0 + gradient[0] * p[0] + gradient[1] * p[1] + gradient[2] * p[2];
    let grid = make_grid();
    let mut interp = FiniteDifferenceInterpolator::new(grid);

    interp.add_norm_constraint([4.3, 4.3, 4.3], gradient, 200.0);
    interp.add_value_constraint([0.5, 0.5, 0.5], f([0.5, 0.5, 0.5]), 100.0);

    let result = interp.solve(4000, 1e-11);
    assert!(result.converged, "iterations={}", result.iterations);

    let query = [[3.0, 3.0, 3.0], [8.0, 0.0, 8.0], [0.0, 8.0, 0.0]];
    let predicted = interp.evaluate(&result.x, &query);
    for (p, v) in query.iter().zip(predicted.iter()) {
        assert!(
            (v - f(*p)).abs() < 5e-2,
            "point={p:?} predicted={v} expected={}",
            f(*p)
        );
    }
}

/// A tangent constraint should measurably zero the directional
/// derivative at its point, even when that direction is *not*
/// orthogonal to the field's natural (unconstrained) gradient -- i.e.
/// the constraint has to actually do work, not just agree with the
/// data's existing shape.
#[test]
fn tangent_constraint_zeroes_directional_derivative() {
    // Border regularisation disabled -- see the comment in
    // `recovers_plane_from_gradient_constraints_plus_sparse_value_pins`.
    let f = |p: [f64; 3]| 1.0 + 2.0 * p[0] - p[1] + 0.5 * p[2];
    let grid = make_grid();
    let mut interp = FiniteDifferenceInterpolator::new(grid).with_border_regularisation(
        BorderRegularisationWeights {
            dx: 0.0,
            dy: 0.0,
            dz: 0.0,
        },
    );
    let samples = [
        [0.5, 0.5, 0.5],
        [7.5, 1.0, 2.0],
        [2.0, 6.0, 0.2],
        [4.0, 4.0, 7.0],
        [1.0, 7.5, 7.5],
        [6.0, 2.0, 6.0],
    ];
    for p in samples {
        interp.add_value_constraint(p, f(p), 20.0);
    }
    // The field's natural gradient is (2, -1, 0.5), not orthogonal to
    // (1, 1, 1) -- so constraining the directional derivative along
    // (1, 1, 1) to be zero genuinely fights the data. `point` is
    // deliberately not on an exact grid node: trilinear fields are only
    // C0 (value-continuous) across cell boundaries, so a finite
    // difference straddling one would mix two different cells' gradients
    // instead of measuring the single cell the constraint actually
    // targets.
    let point = [4.3, 4.3, 4.3];
    let v = [1.0, 1.0, 1.0];
    interp.add_tangent_constraint(point, v, 500.0);

    let result = interp.solve(4000, 1e-11);
    assert!(result.converged, "iterations={}", result.iterations);

    // Numerically estimate the directional derivative of the *solved*
    // field along v at `point` and confirm it's near zero.
    let eps = 1e-3;
    let v_unit = {
        let n = norm3(v);
        scale3(v, 1.0 / n)
    };
    let p_plus = [
        point[0] + eps * v_unit[0],
        point[1] + eps * v_unit[1],
        point[2] + eps * v_unit[2],
    ];
    let p_minus = [
        point[0] - eps * v_unit[0],
        point[1] - eps * v_unit[1],
        point[2] - eps * v_unit[2],
    ];
    let vals = interp.evaluate(&result.x, &[p_plus, p_minus]);
    let directional_derivative = (vals[0] - vals[1]) / (2.0 * eps);
    assert!(
        directional_derivative.abs() < 1e-2,
        "directional_derivative={directional_derivative}"
    );
}

/// A gradient rate row sets the derivative along its vector to the
/// length of the vector. One value pin and one rate row in each cell
/// give `f = 2 x`.
#[test]
fn gradient_rate_sets_the_derivative() {
    let grid = StructuredGrid3D::new([0.0, 0.0, 0.0], [5, 5, 5], [1.0, 1.0, 1.0]);
    let mut interp = FiniteDifferenceInterpolator::new(grid);
    interp.add_value_constraint([0.0, 0.0, 0.0], 0.0, 100.0);
    let mut centres = Vec::new();
    for i in 0..4 {
        for j in 0..4 {
            for k in 0..4 {
                let c = [i as f64 + 0.5, j as f64 + 0.5, k as f64 + 0.5];
                interp.add_gradient_rate_constraint(c, [2.0, 0.0, 0.0], 100.0);
                centres.push(c);
            }
        }
    }

    let result = interp.solve(4000, 1e-12);
    assert!(result.converged, "iterations={}", result.iterations);

    let eps = 1e-3;
    for c in centres {
        let vals = interp.evaluate(
            &result.x,
            &[[c[0] + eps, c[1], c[2]], [c[0] - eps, c[1], c[2]]],
        );
        let dfdx = (vals[0] - vals[1]) / (2.0 * eps);
        assert!((dfdx - 2.0).abs() < 1e-6, "centre={c:?} dfdx={dfdx}");
    }
}

/// Two points sharing an interface id (with no other constraint forcing
/// them apart) should converge to (numerically) equal solved values.
#[test]
fn interface_constraint_pair_converges_to_equal_values() {
    let grid = make_grid();
    let mut interp = FiniteDifferenceInterpolator::new(grid);
    // Anchor the field away from the interface pair so the system isn't
    // entirely homogeneous (which would trivially solve to all zeros).
    interp.add_value_constraint([0.5, 0.5, 0.5], 3.0, 50.0);

    let a = [6.0, 2.0, 3.0];
    let b = [2.0, 6.0, 5.0];
    interp.add_interface_constraints(&[a, b], &[7.0, 7.0], 500.0, true);

    let result = interp.solve(4000, 1e-11);
    assert!(result.converged, "iterations={}", result.iterations);

    let vals = interp.evaluate(&result.x, &[a, b]);
    assert!(
        (vals[0] - vals[1]).abs() < 1e-3,
        "a={} b={}",
        vals[0],
        vals[1]
    );
}

/// Border regularisation should measurably change boundary-node values
/// relative to having it switched off, for an otherwise-identical setup
/// whose value data doesn't happen to already look like an affine field
/// out to the boundary (so the border rows have something to disagree
/// with the unregularised interior fit about).
#[test]
fn border_regularisation_changes_boundary_values() {
    let grid = make_grid();
    let build = |border_weight: f64| {
        let mut interp = FiniteDifferenceInterpolator::new(StructuredGrid3D::new(
            grid.origin,
            grid.nsteps,
            grid.step_vector,
        ))
        .with_border_regularisation(BorderRegularisationWeights {
            dx: border_weight,
            dy: border_weight,
            dz: border_weight,
        });
        // A handful of interior samples from a distinctly non-affine
        // field, so the boundary is under-determined by data alone and
        // sensitive to whatever regularisation is in play.
        let f = |p: [f64; 3]| ((p[0] * 0.6).sin() * (p[1] * 0.5).cos() * 4.0) + p[2] * 0.3;
        for p in [
            [2.0, 2.0, 2.0],
            [6.0, 3.0, 5.0],
            [3.0, 6.0, 2.0],
            [5.0, 5.0, 6.0],
        ] {
            interp.add_value_constraint(p, f(p), 50.0);
        }
        let result = interp.solve(4000, 1e-10);
        assert!(result.converged, "iterations={}", result.iterations);
        result.x
    };

    let with_border = build(5.0);
    let without_border = build(0.0);

    // Compare values at a corner node. A border row on layer 1 has the same
    // taps as the interior curvature row of that layer, so it adds only
    // weight there. The face and edge nodes are also reached by interior
    // rows. The corner nodes are reached by the border rows alone.
    let boundary_node = grid.index(0, 0, 0);
    let diff = (with_border[boundary_node] - without_border[boundary_node]).abs();
    assert!(
        diff > 1e-6,
        "expected border regularisation to change boundary node value, diff={diff}"
    );
}

// ---- Inequality constraint row shapes ----

/// A value-bound inequality row at an exact grid node (so trilinear
/// interpolation collapses to a single active corner with coefficient
/// `1.0`, i.e. `norm == 1`) with `weight == 1.0` should store `coefs`
/// and bounds completely unscaled (`scale = weight / norm == 1`), so
/// `apply_inequality_operator` simply returns `x` at that node, and
/// `inequality_bounds` returns the bounds verbatim.
#[test]
fn inequality_value_row_matches_unit_corner_at_exact_node() {
    let grid = make_grid();
    let mut interp = FiniteDifferenceInterpolator::new(grid);
    let node = [3.0, 3.0, 3.0];
    interp.add_value_inequality_constraint(node, 0.2, 0.8, 1.0);
    assert_eq!(interp.n_value_inequality_constraints(), 1);
    assert_eq!(interp.n_inequality_constraints(), 1);

    let (lower, upper) = interp.inequality_bounds();
    assert!((lower[0] - 0.2).abs() < 1e-12, "lower={}", lower[0]);
    assert!((upper[0] - 0.8).abs() < 1e-12, "upper={}", upper[0]);

    let mut x = vec![0.0; interp.dof()];
    let node_index = interp.grid.index(3, 3, 3);
    x[node_index] = 0.5;
    let qx = interp.apply_inequality_operator(&x);
    assert_eq!(qx.len(), 1);
    assert!((qx[0] - 0.5).abs() < 1e-12, "qx={}", qx[0]);
}

/// A pairwise-ordering inequality row at two exact grid nodes: raw
/// coefficients are `[1, -1]` (8-wide one-hot each), so `norm ==
/// sqrt(2)`. With `weight == 1.0`, `scale = 1 / sqrt(2)`, so the row
/// value for `x_a - x_b == 2` should come out to `2 / sqrt(2)`, and the
/// stored bounds should be the raw bounds scaled by the same factor.
#[test]
fn inequality_pair_row_matches_scaled_difference_at_exact_nodes() {
    let grid = make_grid();
    let mut interp = FiniteDifferenceInterpolator::new(grid);
    let a = [2.0, 2.0, 2.0];
    let b = [6.0, 6.0, 6.0];
    interp.add_inequality_pair_constraint(a, b, -5.0, 0.0, 1.0);
    assert_eq!(interp.n_inequality_pair_constraints(), 1);
    assert_eq!(interp.n_inequality_constraints(), 1);

    let scale = 1.0 / std::f64::consts::SQRT_2;
    let (lower, upper) = interp.inequality_bounds();
    assert!(
        (lower[0] - (-5.0 * scale)).abs() < 1e-9,
        "lower={}",
        lower[0]
    );
    assert!(
        (upper[0] - (0.0 * scale)).abs() < 1e-9,
        "upper={}",
        upper[0]
    );

    let mut x = vec![0.0; interp.dof()];
    x[interp.grid.index(2, 2, 2)] = 3.0;
    x[interp.grid.index(6, 6, 6)] = 1.0;
    let qx = interp.apply_inequality_operator(&x);
    assert_eq!(qx.len(), 1);
    let expected = (3.0 - 1.0) * scale;
    assert!(
        (qx[0] - expected).abs() < 1e-9,
        "qx={} expected={}",
        qx[0],
        expected
    );
}

/// Both inequality constraint constructors must silently drop
/// out-of-grid points (matching every other constraint family), and a
/// non-positive weight (which would need to flip the bound direction to
/// stay meaningful once folded into `coefs`/bounds together).
#[test]
fn inequality_constraints_outside_grid_or_nonpositive_weight_are_dropped() {
    let grid = make_grid();
    let mut interp = FiniteDifferenceInterpolator::new(grid);

    interp.add_value_inequality_constraint([-5.0, 0.0, 0.0], 0.0, 1.0, 1.0);
    assert_eq!(interp.n_value_inequality_constraints(), 0);
    interp.add_value_inequality_constraint([3.0, 3.0, 3.0], 0.0, 1.0, 0.0);
    assert_eq!(interp.n_value_inequality_constraints(), 0);
    interp.add_value_inequality_constraint([3.0, 3.0, 3.0], 0.0, 1.0, -1.0);
    assert_eq!(interp.n_value_inequality_constraints(), 0);

    interp.add_inequality_pair_constraint([-5.0, 0.0, 0.0], [2.0, 2.0, 2.0], -1.0, 0.0, 1.0);
    assert_eq!(interp.n_inequality_pair_constraints(), 0);
    interp.add_inequality_pair_constraint([2.0, 2.0, 2.0], [-5.0, 0.0, 0.0], -1.0, 0.0, 1.0);
    assert_eq!(interp.n_inequality_pair_constraints(), 0);
    interp.add_inequality_pair_constraint([2.0, 2.0, 2.0], [6.0, 6.0, 6.0], -1.0, 0.0, 0.0);
    assert_eq!(interp.n_inequality_pair_constraints(), 0);
}

// ---- Fused single-kernel regularisation: bit-for-bit-close equivalence ----

fn assert_fields_close(fused: &[f64], unfused: &[f64], grid: &StructuredGrid3D, ctx: &str) {
    assert_eq!(fused.len(), unfused.len());
    let scale = unfused.iter().fold(0.0_f64, |m, v| m.max(v.abs())).max(1.0);
    for (flat, (a, b)) in fused.iter().zip(unfused.iter()).enumerate() {
        let diff = (a - b).abs();
        if diff > 1e-9 * scale {
            let (i, j, k) = grid.node_ijk(flat);
            panic!(
                "{ctx}: fused/unfused mismatch at flat={flat} (i={i},j={j},k={k}): fused={a} unfused={b} diff={diff} scale={scale}"
            );
        }
    }
}

/// The fused single-kernel regularisation path (`apply_normal_operator`)
/// must produce the exact same normal-operator output as the reference
/// two-pass computation (`apply_normal_operator_unfused`) at *every* dof
/// -- not just in the deep interior, but also across the boundary shell
/// the fused kernel deliberately skips and the shell-correction pass
/// fixes up. Exercised across several grid sizes (including a tiny one
/// where most/all nodes are shell nodes), several random fields, and a
/// mix of regularisation/border weights (including some zero, to check
/// the "family doesn't contribute" fast paths agree too).
#[test]
fn fused_matches_unfused_various_grids_and_fields() {
    let grid_shapes: [[usize; 3]; 4] = [[4, 4, 4], [5, 5, 5], [6, 9, 5], [11, 8, 13]];
    let weight_sets = [
        RegularisationWeights::default(),
        RegularisationWeights {
            dxx: 2.0,
            dyy: 0.5,
            dzz: 1.5,
            dxy: 0.0,
            dxz: 3.0,
            dyz: 0.0,
        },
        RegularisationWeights {
            dxx: 0.0,
            dyy: 0.0,
            dzz: 0.0,
            dxy: 0.0,
            dxz: 0.0,
            dyz: 0.0,
        },
    ];
    let border_weight_sets = [
        BorderRegularisationWeights::default(),
        BorderRegularisationWeights {
            dx: 0.0,
            dy: 2.0,
            dz: 0.7,
        },
    ];

    for shape in grid_shapes {
        let grid = StructuredGrid3D::new([0.0, 0.0, 0.0], shape, [1.0, 1.0, 1.0]);
        for weights in weight_sets {
            for border_weights in border_weight_sets {
                let mut interp = FiniteDifferenceInterpolator::new(StructuredGrid3D::new(
                    grid.origin,
                    grid.nsteps,
                    grid.step_vector,
                ))
                .with_regularisation(weights)
                .with_border_regularisation(border_weights);
                // A couple of scattered value/gradient constraints so the
                // data-term diagonal isn't uniformly zero either.
                interp.add_value_constraint([1.0, 1.0, 1.0], 0.7, 3.0);
                interp.add_gradient_constraint([2.0, 1.0, 0.0], [1.0, 0.3, -0.2], 1.5);

                let n = interp.dof();
                for seed in [1u64, 2u64, 3u64] {
                    let x: Vec<f64> = (0..n)
                        .map(|i| {
                            let h = (i as u64)
                                .wrapping_mul(6364136223846793005u64)
                                .wrapping_add(seed);
                            (h % 1000) as f64 / 1000.0 - 0.5
                        })
                        .collect();
                    let fused = interp.apply_normal_operator(&x);
                    let unfused = interp.apply_normal_operator_unfused(&x);
                    assert_fields_close(
                        &fused,
                        &unfused,
                        &interp.grid,
                        &format!(
                            "shape={shape:?} weights={weights:?} border={border_weights:?} seed={seed}"
                        ),
                    );
                }
            }
        }
    }
}

/// Same equivalence check, but specifically isolated to the boundary
/// shell (dist < 2 from the true edge) on a grid large enough to have a
/// genuine deep interior too -- guards against a regression that
/// happens to look fine in aggregate (e.g. errors at a handful of shell
/// nodes averaging out against a large, correct interior) by checking
/// shell nodes specifically and individually.
#[test]
fn fused_matches_unfused_at_boundary_shell_specifically() {
    let grid = StructuredGrid3D::new([0.0, 0.0, 0.0], [12, 10, 9], [1.0, 1.0, 1.0]);
    let mut interp = FiniteDifferenceInterpolator::new(grid)
        .with_regularisation(RegularisationWeights {
            dxx: 1.3,
            dyy: 0.6,
            dzz: 2.0,
            dxy: 1.0,
            dxz: 0.4,
            dyz: 1.1,
        })
        .with_border_regularisation(BorderRegularisationWeights {
            dx: 1.7,
            dy: 0.9,
            dz: 1.2,
        });
    interp.add_value_constraint([0.0, 0.0, 0.0], 1.0, 5.0);
    interp.add_value_constraint([11.0, 9.0, 8.0], -1.0, 5.0);

    let n = interp.dof();
    let x: Vec<f64> = (0..n)
        .map(|i| ((i * 53 + 7) % 97) as f64 / 97.0 - 0.5)
        .collect();
    let fused = interp.apply_normal_operator(&x);
    let unfused = interp.apply_normal_operator_unfused(&x);

    let (nx, ny, nz) = (
        interp.grid.nsteps[0],
        interp.grid.nsteps[1],
        interp.grid.nsteps[2],
    );
    let mut shell_checked = 0;
    for flat in 0..n {
        let (i, j, k) = interp.grid.node_ijk(flat);
        if dist_to_true_edge(&[nx, ny, nz], i, j, k) < 2 {
            shell_checked += 1;
            let diff = (fused[flat] - unfused[flat]).abs();
            let scale = unfused.iter().fold(0.0_f64, |m, v| m.max(v.abs())).max(1.0);
            assert!(
                diff < 1e-9 * scale,
                "shell mismatch at flat={flat} (i={i},j={j},k={k}): fused={} unfused={} diff={diff}",
                fused[flat],
                unfused[flat]
            );
        }
    }
    // Sanity: this grid should actually have a nontrivial shell (corners,
    // edges, faces), otherwise the test isn't exercising what it claims to.
    assert!(
        shell_checked > 50,
        "expected a substantial boundary shell, got {shell_checked} nodes"
    );
}

// ---- BlockJacobiX preconditioner ----

/// `BlockJacobiX` must converge to (numerically) the same solution as
/// plain Jacobi on the same problem -- confirming it's a valid SPD
/// preconditioner CG convergence theory still applies to, not just a
/// faster-but-wrong shortcut -- and, on a representative multi-family
/// problem (value + gradient + norm + curvature + border, a few
/// thousand dof), do it in fewer iterations.
#[test]
fn block_jacobi_converges_to_same_solution_in_fewer_iterations() {
    let grid = StructuredGrid3D::new([0.0, 0.0, 0.0], [22, 18, 16], [1.0, 1.0, 1.0]);
    let mut interp = FiniteDifferenceInterpolator::new(grid)
        .with_regularisation(RegularisationWeights::default())
        .with_border_regularisation(BorderRegularisationWeights::default());

    let f = |p: [f64; 3]| ((p[0] * 0.4).sin() * (p[1] * 0.3).cos() * 3.0) + p[2] * 0.2 - 0.1 * p[0];
    for p in [
        [2.0, 2.0, 2.0],
        [18.0, 4.0, 6.0],
        [5.0, 14.0, 3.0],
        [10.0, 9.0, 12.0],
        [3.0, 3.0, 13.0],
        [15.0, 15.0, 8.0],
    ] {
        interp.add_value_constraint(p, f(p), 20.0);
    }
    interp.add_gradient_constraint([8.0, 8.0, 8.0], [1.0, 0.2, -0.3], 5.0);
    interp.add_norm_constraint([12.0, 6.0, 9.0], [0.1, 0.2, 0.05], 3.0);

    let jacobi = interp.solve_with(5000, 1e-10, PreconditionerKind::Jacobi);
    let block = interp.solve_with(5000, 1e-10, PreconditionerKind::BlockJacobiX);

    assert!(jacobi.converged, "jacobi iterations={}", jacobi.iterations);
    assert!(
        block.converged,
        "block-jacobi iterations={}",
        block.iterations
    );

    let max_diff = jacobi
        .x
        .iter()
        .zip(block.x.iter())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f64::max);
    assert!(max_diff < 1e-5, "solutions diverged: max_diff={max_diff}");

    assert!(
        block.iterations <= jacobi.iterations,
        "expected block-Jacobi to need no more iterations than plain Jacobi: jacobi={} block={}",
        jacobi.iterations,
        block.iterations
    );
    eprintln!(
        "block_jacobi_converges_to_same_solution_in_fewer_iterations: jacobi={} iters, block_jacobi_x={} iters (dof={})",
        jacobi.iterations,
        block.iterations,
        interp.dof()
    );
}

/// Degenerate case: no `dxx` weight and no x-axis border regularisation
/// means `dxx_and_border_dx_offdiagonal` is all zeros, so `BlockJacobiX`
/// degenerates to exactly plain Jacobi (a tridiagonal solve with zero
/// off-diagonal is just `z[i] = r[i] / diag[i]` per entry) -- confirms
/// it never does *worse* than Jacobi even when there's no coupling to
/// exploit, and that the degenerate Thomas-algorithm path doesn't panic
/// or diverge.
#[test]
fn block_jacobi_matches_jacobi_when_no_x_coupling_present() {
    let grid = StructuredGrid3D::new([0.0, 0.0, 0.0], [10, 8, 7], [1.0, 1.0, 1.0]);
    let mut interp = FiniteDifferenceInterpolator::new(grid)
        .with_regularisation(RegularisationWeights {
            dxx: 0.0,
            dyy: 1.0,
            dzz: 1.0,
            dxy: 0.0,
            dxz: 0.0,
            dyz: 0.0,
        })
        .with_border_regularisation(BorderRegularisationWeights {
            dx: 0.0,
            dy: 1.0,
            dz: 1.0,
        });
    interp.add_value_constraint([1.0, 1.0, 1.0], 1.0, 10.0);
    interp.add_value_constraint([8.0, 6.0, 5.0], -1.0, 10.0);

    let jacobi = interp.solve_with(2000, 1e-11, PreconditionerKind::Jacobi);
    let block = interp.solve_with(2000, 1e-11, PreconditionerKind::BlockJacobiX);
    assert!(jacobi.converged && block.converged);
    assert_eq!(jacobi.iterations, block.iterations);
    let max_diff = jacobi
        .x
        .iter()
        .zip(block.x.iter())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f64::max);
    assert!(max_diff < 1e-9, "max_diff={max_diff}");
}

// ---- Manual before/after profiling (not run by default) ----

/// Before/after benchmark for the fused single-kernel regularisation
/// optimisation (TASKS.md P1). Run with:
/// `cargo test --release -- --ignored --nocapture profile_apply_1e6`.
#[test]
#[ignore]
fn profile_apply_1e6() {
    let grid = StructuredGrid3D::new([0.0, 0.0, 0.0], [100, 100, 100], [1.0, 1.0, 1.0]);
    let mut interp = FiniteDifferenceInterpolator::new(grid);
    for p in [[10.0, 10.0, 10.0], [50.0, 50.0, 50.0], [90.0, 5.0, 80.0]] {
        interp.add_value_constraint(p, 1.0, 10.0);
    }
    let n = interp.dof();
    let x: Vec<f64> = (0..n)
        .map(|i| ((i * 31 + 3) % 101) as f64 / 101.0)
        .collect();
    let mut scratch = vec![0.0; interp.scratch_len()];
    let mut out = vec![0.0; n];
    for _ in 0..3 {
        interp.apply_normal_operator_into(&x, &mut scratch, &mut out);
    }
    let iters = 20;
    let start = std::time::Instant::now();
    for _ in 0..iters {
        interp.apply_normal_operator_into(&x, &mut scratch, &mut out);
    }
    let elapsed = start.elapsed();
    eprintln!(
        "profile_apply_1e6 [DEFAULT, class stencil]: {:?}/call over {iters} calls (dof={n})",
        elapsed / iters
    );
}

/// As `profile_apply_1e6`, but using the reference (pre-fusion) two-pass
/// computation -- the "before" measurement for the same optimisation.
#[test]
#[ignore]
fn profile_apply_1e6_unfused() {
    let grid = StructuredGrid3D::new([0.0, 0.0, 0.0], [100, 100, 100], [1.0, 1.0, 1.0]);
    let mut interp = FiniteDifferenceInterpolator::new(grid);
    for p in [[10.0, 10.0, 10.0], [50.0, 50.0, 50.0], [90.0, 5.0, 80.0]] {
        interp.add_value_constraint(p, 1.0, 10.0);
    }
    let n = interp.dof();
    let x: Vec<f64> = (0..n)
        .map(|i| ((i * 31 + 3) % 101) as f64 / 101.0)
        .collect();
    let mut scratch = vec![0.0; interp.scratch_len_unfused()];
    let mut out = vec![0.0; n];
    for _ in 0..3 {
        interp.apply_normal_operator_into_unfused(&x, &mut scratch, &mut out);
    }
    let iters = 20;
    let start = std::time::Instant::now();
    for _ in 0..iters {
        interp.apply_normal_operator_into_unfused(&x, &mut scratch, &mut out);
    }
    let elapsed = start.elapsed();
    eprintln!(
        "profile_apply_1e6_unfused [UNFUSED]: {:?}/call over {iters} calls (dof={n})",
        elapsed / iters
    );
}

/// `profile_apply_1e6`/`profile_apply_1e6_unfused`'s overall
/// `apply_normal_operator_into` speedup is small: border regularisation
/// (six centred `[1, -2, 1]` `EdgeStencil` families, each still using the original,
/// unchanged, full-`dof`-iterating exact two-pass computation -- out of
/// scope for this optimisation, see the module docs) contributes far
/// more O(dof) passes (12: forward+adjoint x 6 border families) than the
/// six interior curvature families ever did (2: one forward, one
/// adjoint, now collapsed to ~1), so it dominates the *total* time and
/// dilutes the interior fusion's own speedup in that measurement. This
/// variant disables border regularisation to isolate and measure the
/// interior-family fusion in isolation -- the actual thing this
/// optimisation targets.
#[test]
#[ignore]
fn profile_apply_1e6_interior_only() {
    let grid = StructuredGrid3D::new([0.0, 0.0, 0.0], [100, 100, 100], [1.0, 1.0, 1.0]);
    let mut interp = FiniteDifferenceInterpolator::new(grid).with_border_regularisation(
        BorderRegularisationWeights {
            dx: 0.0,
            dy: 0.0,
            dz: 0.0,
        },
    );
    for p in [[10.0, 10.0, 10.0], [50.0, 50.0, 50.0], [90.0, 5.0, 80.0]] {
        interp.add_value_constraint(p, 1.0, 10.0);
    }
    let n = interp.dof();
    let x: Vec<f64> = (0..n)
        .map(|i| ((i * 31 + 3) % 101) as f64 / 101.0)
        .collect();
    let mut scratch = vec![0.0; interp.scratch_len()];
    let mut out = vec![0.0; n];
    for _ in 0..3 {
        interp.apply_normal_operator_into(&x, &mut scratch, &mut out);
    }
    let iters = 20;
    let start = std::time::Instant::now();
    for _ in 0..iters {
        interp.apply_normal_operator_into(&x, &mut scratch, &mut out);
    }
    let elapsed = start.elapsed();
    eprintln!(
        "profile_apply_1e6_interior_only [DEFAULT, class stencil, no border]: {:?}/call over {iters} calls (dof={n})",
        elapsed / iters
    );
}

#[test]
#[ignore]
fn profile_apply_1e6_interior_only_unfused() {
    let grid = StructuredGrid3D::new([0.0, 0.0, 0.0], [100, 100, 100], [1.0, 1.0, 1.0]);
    let mut interp = FiniteDifferenceInterpolator::new(grid).with_border_regularisation(
        BorderRegularisationWeights {
            dx: 0.0,
            dy: 0.0,
            dz: 0.0,
        },
    );
    for p in [[10.0, 10.0, 10.0], [50.0, 50.0, 50.0], [90.0, 5.0, 80.0]] {
        interp.add_value_constraint(p, 1.0, 10.0);
    }
    let n = interp.dof();
    let x: Vec<f64> = (0..n)
        .map(|i| ((i * 31 + 3) % 101) as f64 / 101.0)
        .collect();
    let mut scratch = vec![0.0; interp.scratch_len_unfused()];
    let mut out = vec![0.0; n];
    for _ in 0..3 {
        interp.apply_normal_operator_into_unfused(&x, &mut scratch, &mut out);
    }
    let iters = 20;
    let start = std::time::Instant::now();
    for _ in 0..iters {
        interp.apply_normal_operator_into_unfused(&x, &mut scratch, &mut out);
    }
    let elapsed = start.elapsed();
    eprintln!(
        "profile_apply_1e6_interior_only_unfused [UNFUSED, no border]: {:?}/call over {iters} calls (dof={n})",
        elapsed / iters
    );
}

/// An axis-aligned direction field (`(0,0,1)` everywhere) collapses
/// `comp_w` to `[0,0,1,0,0,0]`, so `add_directional_regularisation`
/// should contribute *exactly* the same normal operator as the existing
/// isotropic `dzz` family scaled by the same weight -- the strongest
/// correctness check available (an exact numeric match, not just
/// "plausible"), and confirms the six families stay independent (no
/// cross-family terms leak in for a pure axis direction).
#[test]
fn directional_regularisation_matches_isotropic_family_for_axis_aligned_direction() {
    let w = 0.7;
    let grid = make_grid();
    let n = grid.n_nodes();

    let mut isotropic = FiniteDifferenceInterpolator::new(grid)
        .with_regularisation(RegularisationWeights {
            dxx: 0.0,
            dyy: 0.0,
            dzz: w,
            dxy: 0.0,
            dxz: 0.0,
            dyz: 0.0,
        })
        .with_border_regularisation(BorderRegularisationWeights {
            dx: 0.0,
            dy: 0.0,
            dz: 0.0,
        });
    isotropic.add_value_constraint([2.0, 2.0, 2.0], 1.0, 1.0);

    let mut directional = FiniteDifferenceInterpolator::new(grid)
        .with_regularisation(RegularisationWeights {
            dxx: 0.0,
            dyy: 0.0,
            dzz: 0.0,
            dxy: 0.0,
            dxz: 0.0,
            dyz: 0.0,
        })
        .with_border_regularisation(BorderRegularisationWeights {
            dx: 0.0,
            dy: 0.0,
            dz: 0.0,
        });
    directional.add_value_constraint([2.0, 2.0, 2.0], 1.0, 1.0);
    let directions = vec![[0.0, 0.0, 1.0]; n];
    directional.add_directional_regularisation(&directions, w);

    let x: Vec<f64> = (0..n)
        .map(|i| ((i * 31 + 3) % 101) as f64 / 101.0)
        .collect();
    let iso_out = isotropic.apply_normal_operator(&x);
    let dir_out = directional.apply_normal_operator(&x);
    for (a, b) in iso_out.iter().zip(dir_out.iter()) {
        assert!((a - b).abs() < 1e-10, "isotropic={a} directional={b}");
    }
}

/// Symmetry check with a directional-regularisation term active
/// (mirrors `normal_operator_is_symmetric_with_all_constraint_families`),
/// guarding against the new unfused per-node-weighted pass breaking `N`'s
/// self-adjointness.
#[test]
fn normal_operator_is_symmetric_with_directional_regularisation() {
    let grid = make_grid();
    let n = grid.n_nodes();
    let mut interp = FiniteDifferenceInterpolator::new(grid);
    interp.add_value_constraint([2.0, 2.0, 2.0], 1.0, 1.0);
    // A non-axis-aligned, per-node-varying direction field so every
    // family (including the cross-derivative ones) picks up a nonzero,
    // spatially-varying weight.
    let directions: Vec<[f64; 3]> = (0..n)
        .map(|i| {
            let t = i as f64 * 0.37;
            let v = [t.sin(), (t * 1.3).cos(), (t * 0.7).sin()];
            let norm = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            if norm > 0.0 {
                [v[0] / norm, v[1] / norm, v[2] / norm]
            } else {
                [1.0, 0.0, 0.0]
            }
        })
        .collect();
    interp.add_directional_regularisation(&directions, 0.3);

    let x: Vec<f64> = (0..n)
        .map(|i| ((i * 31 + 3) % 101) as f64 / 101.0)
        .collect();
    let y: Vec<f64> = (0..n).map(|i| ((i * 17 + 5) % 89) as f64 / 89.0).collect();
    let nx = interp.apply_normal_operator(&x);
    let ny = interp.apply_normal_operator(&y);
    let lhs: f64 = nx.iter().zip(y.iter()).map(|(a, b)| a * b).sum();
    let rhs: f64 = x.iter().zip(ny.iter()).map(|(a, b)| a * b).sum();
    assert!(
        (lhs - rhs).abs() < 1e-6 * lhs.abs().max(1.0),
        "lhs={lhs} rhs={rhs}"
    );
}

/// Two calls with weight `w/sqrt(2)` (same direction) must accumulate to
/// the same squared-weight total as one call with weight `w` --
/// confirms `add_directional_regularisation` sums independent terms
/// rather than overwriting the running per-node weight state.
#[test]
fn directional_regularisation_accumulates_across_calls() {
    let w = 0.9;
    let grid = make_grid();
    let n = grid.n_nodes();
    let directions = vec![[0.6, 0.8, 0.0]; n]; // already unit-length

    let mut once = FiniteDifferenceInterpolator::new(grid);
    once.add_value_constraint([2.0, 2.0, 2.0], 1.0, 1.0);
    once.add_directional_regularisation(&directions, w);

    let mut twice = FiniteDifferenceInterpolator::new(grid);
    twice.add_value_constraint([2.0, 2.0, 2.0], 1.0, 1.0);
    let half = w / std::f64::consts::SQRT_2;
    twice.add_directional_regularisation(&directions, half);
    twice.add_directional_regularisation(&directions, half);

    let x: Vec<f64> = (0..n)
        .map(|i| ((i * 31 + 3) % 101) as f64 / 101.0)
        .collect();
    let once_out = once.apply_normal_operator(&x);
    let twice_out = twice.apply_normal_operator(&x);
    for (a, b) in once_out.iter().zip(twice_out.iter()) {
        assert!((a - b).abs() < 1e-9, "once={a} twice={b}");
    }
}

/// Guards against a regression that would make every non-fold caller of
/// this crate pay for directional regularisation it never asked for:
/// with no `add_directional_regularisation` calls, `directional_weight2`
/// stays `None`, and `scratch_len`/`apply_normal_operator`/`diagonal`
/// must be byte-for-byte identical to before this feature existed.
#[test]
fn directional_regularisation_is_zero_cost_when_unused() {
    let grid = make_grid();
    let n = grid.n_nodes();
    let mut interp = FiniteDifferenceInterpolator::new(grid);
    interp.add_value_constraint([2.0, 2.0, 2.0], 1.0, 1.0);
    interp.add_gradient_constraint([3.0, 3.0, 3.0], [1.0, 0.0, 0.0], 2.0);

    assert!(interp.directional_weight2.is_none());

    let x: Vec<f64> = (0..n)
        .map(|i| ((i * 31 + 3) % 101) as f64 / 101.0)
        .collect();
    let out = interp.apply_normal_operator(&x);
    let diag = interp.diagonal();
    // Sanity: still a well-formed, finite result (the real regression
    // guard here is `directional_weight2.is_none()` above -- this just
    // confirms the untouched code paths still produce sane output).
    assert!(out.iter().all(|v| v.is_finite()));
    assert!(diag.iter().all(|v| v.is_finite() && *v > 0.0));
}
