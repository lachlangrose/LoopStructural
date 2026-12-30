//! Tests of the gradient rate rows (spec 036): the support constraint
//! `GradientNorm` gives `grad f . (v/|v|) = |v|` at the sample points.
//! FDI has no cell mask, so all cells take a row.

use std::sync::Arc;

use loop_common_core::evaluate::VectorEvaluator;
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::interpolator::{Interpolator, SettingValue, setting};
use loop_common_core::mesh::{Order, TetraSupport};
use loop_common_core::observation::Observation;
use loop_common_core::support_constraint::{SupportConstraint, SupportConstraintKind};
use loop_common_core::transform::RigidTransform;
use loop_interpolation_core::fdi_method::FdiMethod;
use loop_interpolation_core::mesh_method::MeshMethod;
use loop_interpolation_core::mesh_method::method::SAMPLE_RULE;
use loop_interpolation_core::{Problem, Settings, Step};

/// The same vector at all points.
struct Constant([f64; 3]);

impl VectorEvaluator for Constant {
    fn vectors(&self, points: &[f64]) -> Vec<f64> {
        self.0.repeat(points.len() / 3)
    }
}

/// A vector that is a function of the point.
struct FnVectors(fn([f64; 3]) -> [f64; 3]);

impl VectorEvaluator for FnVectors {
    fn vectors(&self, points: &[f64]) -> Vec<f64> {
        points
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| (self.0)([p[0], p[1], p[2]]))
            .collect()
    }
}

/// A constant vector, but NaN at some cells of the box grid
/// (`CELLS` cells on each axis, step 1). The indices are cell-centre
/// indices, x fastest.
struct NanAt(Vec<usize>, [f64; 3]);

impl VectorEvaluator for NanAt {
    fn vectors(&self, points: &[f64]) -> Vec<f64> {
        points
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| {
                let (i, j, k) = (p[0] as usize, p[1] as usize, p[2] as usize);
                if self.0.contains(&(i + CELLS * (j + CELLS * k))) {
                    [f64::NAN; 3]
                } else {
                    self.1
                }
            })
            .collect()
    }
}

/// Unit direction of the rate in all box tests.
const D: [f64; 3] = [1.0 / 3.0, 2.0 / 3.0, 2.0 / 3.0];

/// Cells of the box tests on each axis (9 nodes).
const CELLS: usize = 8;

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn scaled(v: [f64; 3], l: f64) -> [f64; 3] {
    v.map(|c| c * l)
}

/// Cell centres of a grid with `cells` cells, x fastest.
fn centres(origin: [f64; 3], cells: [usize; 3], step: [f64; 3]) -> Vec<f64> {
    let mut out = Vec::new();
    for k in 0..cells[2] {
        for j in 0..cells[1] {
            for i in 0..cells[0] {
                for (a, n) in [i, j, k].into_iter().enumerate() {
                    out.push(origin[a] + (n as f64 + 0.5) * step[a]);
                }
            }
        }
    }
    out
}

fn rate_constraint(vectors: Arc<dyn VectorEvaluator>) -> SupportConstraint {
    SupportConstraint::GradientNorm {
        vectors,
        weight: 1.0,
    }
}

#[derive(Clone, Copy, Debug)]
enum Support {
    Fdi,
    Pli,
    P2Centroid,
    P2Gauss4,
}

const ALL: [Support; 4] = [
    Support::Fdi,
    Support::Pli,
    Support::P2Centroid,
    Support::P2Gauss4,
];

/// A method on the box `[0, 8*scale]^3` with the value `f(4,4,4) = 0` and the
/// rate rows of `vectors`. Tight solver tolerance, so that the tests see the
/// field and not the solver error.
fn box_method(
    support: Support,
    scale: f64,
    vectors: Arc<dyn VectorEvaluator>,
) -> Box<dyn Interpolator> {
    let grid = StructuredGrid3D::new([0.0; 3], [CELLS + 1; 3], [scale; 3]);
    let mut m: Box<dyn Interpolator> = match support {
        Support::Fdi => Box::new(FdiMethod::new(grid, None).expect("an FDI method")),
        Support::Pli => {
            let mesh = TetraSupport::from_grid(&grid, Order::P1, None).expect("a mesh");
            Box::new(MeshMethod::new_pli(Arc::new(mesh)).expect("a PLI method"))
        }
        Support::P2Centroid | Support::P2Gauss4 => {
            let mesh = TetraSupport::from_grid(&grid, Order::P2, None).expect("a mesh");
            let mut p2 = MeshMethod::new_p2(Arc::new(mesh)).expect("a P2 method");
            let rule = if matches!(support, Support::P2Centroid) {
                "centroid"
            } else {
                "gauss4"
            };
            p2.set_setting(SAMPLE_RULE, SettingValue::Text(rule.into()))
                .expect("a sample rule");
            Box::new(p2)
        }
    };
    m.set_setting(setting::TOL, SettingValue::Float(1e-12))
        .expect("tol");
    m.set_setting(setting::MAX_ITER, SettingValue::Int(100_000))
        .expect("max_iter");
    m.add_observation(Observation::Value {
        points: vec![4.0 * scale; 3],
        values: vec![0.0],
        weights: vec![1.0],
    })
    .expect("a value");
    m.add_support_constraint(rate_constraint(vectors))
        .unwrap_or_else(|e| panic!("{support:?}: {e}"));
    m
}

/// Largest `|grad f . D - l|` over the cell centres of the box.
fn max_rate_error(m: &dyn Interpolator, scale: f64, l: f64) -> f64 {
    let points = centres([0.0; 3], [CELLS; 3], [scale; 3]);
    let g = m.evaluate_gradient(&points).expect("gradients");
    g.as_chunks::<3>()
        .0
        .iter()
        .map(|g| (dot(g, &D) - l).abs())
        .fold(0.0, f64::max)
}

#[test]
fn fdi_rate_equals_vector_length() {
    for l in [0.5, 1.0, 2.0] {
        let mut m = box_method(Support::Fdi, 1.0, Arc::new(Constant(scaled(D, l))));
        m.solve().expect("a solve");
        let err = max_rate_error(m.as_ref(), 1.0, l);
        assert!(err < 1e-6, "L = {l}: rate error {err}");
    }
}

#[test]
fn all_supports_give_the_same_rate() {
    for support in ALL {
        let mut m = box_method(support, 1.0, Arc::new(Constant(scaled(D, 2.0))));
        m.solve().expect("a solve");
        let err = max_rate_error(m.as_ref(), 1.0, 2.0);
        assert!(err < 1e-6, "{support:?}: rate error {err}");
    }
}

#[test]
fn rate_does_not_change_with_the_length_unit() {
    for support in ALL {
        let mut iterations = Vec::new();
        for scale in [1.0, 1000.0] {
            let mut m = box_method(support, scale, Arc::new(Constant(scaled(D, 2.0))));
            iterations.push(m.solve().expect("a solve").iterations as f64);
            let err = max_rate_error(m.as_ref(), scale, 2.0);
            assert!(err < 1e-6, "{support:?} at scale {scale}: rate error {err}");
        }
        let (a, b) = (iterations[0], iterations[1]);
        assert!(
            (a - b).abs() <= 0.1 * a.max(b),
            "{support:?}: iterations {a} and {b}"
        );
    }
}

/// Unit vector round the axis `y`, in the plane of `x` and `z`.
fn fold_tangent([x, _, z]: [f64; 3]) -> [f64; 3] {
    let r = x.hypot(z);
    [z / r, 0.0, -x / r]
}

#[test]
fn concentric_fold_rate_is_constant() {
    let step = 0.25;
    let grid = StructuredGrid3D::new([-10.0, 0.0, 0.5], [81, 17, 39], [step; 3]);
    let mut m = FdiMethod::new(grid, None).expect("an FDI method");
    m.set_setting(setting::TOL, SettingValue::Float(1e-10))
        .expect("tol");
    m.set_setting(setting::MAX_ITER, SettingValue::Int(100_000))
        .expect("max_iter");
    // Value rows: f = 0 on the plane x = 0.
    let mut points = Vec::new();
    for j in 0..8 {
        for k in 0..19 {
            points.extend([0.0, 0.25 + 0.5 * j as f64, 0.75 + 0.5 * k as f64]);
        }
    }
    let n = points.len() / 3;
    m.add_observation(Observation::Value {
        points,
        values: vec![0.0; n],
        weights: vec![1.0; n],
    })
    .expect("values");
    m.add_support_constraint(rate_constraint(Arc::new(FnVectors(fold_tangent))))
        .expect("the rate rows");
    m.solve().expect("a solve");

    // Arcs outside 2 cells of the core, at y = 2.
    for a in 0..10 {
        let r = 2.5 + 7.0 * a as f64 / 9.0;
        let mut points = Vec::new();
        for s in 0..=20 {
            let theta = (-60.0 + 6.0 * s as f64).to_radians();
            points.extend([r * theta.sin(), 2.0, r * theta.cos()]);
        }
        let g = m.evaluate_gradient(&points).expect("gradients");
        let rates: Vec<f64> = g
            .as_chunks::<3>()
            .0
            .iter()
            .zip(points.as_chunks::<3>().0)
            .map(|(g, p)| dot(g, &fold_tangent([p[0], p[1], p[2]])))
            .collect();
        let mean = rates.iter().sum::<f64>() / rates.len() as f64;
        let var = rates.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / rates.len() as f64;
        let cv = var.sqrt() / mean.abs();
        assert!(cv <= 0.05, "arc r = {r}: mean {mean}, CV {cv}");
    }
}

#[test]
fn nan_vectors_are_dropped_and_counted() {
    let cells = vec![0, 7, 19, 100, 255, 256, 300, 400, 500, 511];
    let mut m = box_method(Support::Fdi, 1.0, Arc::new(NanAt(cells, scaled(D, 1.0))));
    let report = m.solve().expect("a solve without an error");
    let dropped = report
        .dropped
        .iter()
        .find(|d| d.constraint == SupportConstraintKind::GradientNorm.into())
        .unwrap_or_else(|| panic!("no gradient_norm in {:?}", report.dropped));
    assert_eq!(dropped.count, 10);
}

/// The method keeps the caller's vectors as they are, and it uses them:
/// the rate is the length of the held vector.
#[test]
fn caller_vectors_do_not_change() {
    let original = scaled(D, 2.1);
    let held = Arc::new(Constant(original));
    let mut m = box_method(Support::Fdi, 1.0, held.clone());
    m.solve().expect("a solve");
    let same = held
        .0
        .iter()
        .zip(&original)
        .all(|(a, b)| a.to_bits() == b.to_bits());
    assert!(same, "{:?} and {original:?}", held.0);
    let err = max_rate_error(m.as_ref(), 1.0, 2.1);
    assert!(err < 1e-6, "rate error {err}");
}

/// A problem with one value and, if `rows`, the rate rows at all cell centres.
fn rate_problem(rows: bool) -> Problem {
    let mut p = Problem::new([0.0; 3], [CELLS + 1; 3], [1.0; 3]).expect("a problem");
    p.add_value(&[4.0; 3], &[0.0], &[1.0]).expect("a value");
    if rows {
        let points = centres([0.0; 3], [CELLS; 3], [1.0; 3]);
        let vectors = scaled(D, 2.0).repeat(points.len() / 3);
        let weights = vec![1.0; points.len() / 3];
        p.add_gradient_rate(&points, &vectors, &weights)
            .expect("rate rows");
    }
    p
}

#[test]
fn session_and_memory_estimate_include_the_rows() {
    let settings = || Settings {
        tol: 1e-12,
        max_iter: 100_000,
        ..Settings::default()
    };
    let with = rate_problem(true)
        .estimate_memory(&settings())
        .expect("an estimate");
    let without = rate_problem(false)
        .estimate_memory(&settings())
        .expect("an estimate");
    assert!(with.total > without.total, "{with:?} and {without:?}");

    let (field, _) = rate_problem(true).solve(settings()).expect("a solve");
    let mut session = rate_problem(true).start(settings()).expect("a session");
    let mut done = false;
    for _ in 0..100_000 {
        if let Step::Done(_) = session.step(7).expect("a step") {
            done = true;
            break;
        }
    }
    assert!(done, "the session does not finish");
    let (stepped, _) = session.finish().expect("a field");
    for (i, (a, b)) in stepped
        .values_f64()
        .iter()
        .zip(field.values_f64())
        .enumerate()
    {
        assert!((a - b).abs() <= 1e-8, "node {i}: {a} and {b}");
    }
}

/// The support-constraint vectors are in world coordinates.
/// The observation, the evaluation points and the gradients use local
/// grid coordinates.
#[test]
fn frame_turns_the_vectors() {
    // Rotation of 30 degrees about z, and a translation.
    let (s, c) = 30.0_f64.to_radians().sin_cos();
    let frame = RigidTransform::new(
        [10.0, -5.0, 3.0],
        [[c, s, 0.0], [-s, c, 0.0], [0.0, 0.0, 1.0]],
    )
    .expect("a frame");
    let grid = StructuredGrid3D::new([0.0; 3], [CELLS + 1; 3], [1.0; 3]);
    let mut m = FdiMethod::new(grid, Some(frame)).expect("an FDI method");
    m.set_setting(setting::TOL, SettingValue::Float(1e-12))
        .expect("tol");
    m.set_setting(setting::MAX_ITER, SettingValue::Int(100_000))
        .expect("max_iter");
    m.add_observation(Observation::Value {
        // Observations use local coordinates.
        points: vec![4.0; 3],
        values: vec![0.0],
        weights: vec![1.0],
    })
    .expect("a value");
    // The vectors are in world coordinates.
    m.add_support_constraint(rate_constraint(Arc::new(Constant(scaled(D, 2.0)))))
        .expect("the rate rows");
    m.solve().expect("a solve");

    // The method returns local gradients at local points.
    let local = centres([0.0; 3], [CELLS; 3], [1.0; 3]);
    let g = m.evaluate_gradient(&local).expect("gradients");
    // The local image of the world direction D.
    let d_local = frame.vector_to_local(D);
    let err = g
        .as_chunks::<3>()
        .0
        .iter()
        .map(|g| (dot(g, &d_local) - 2.0).abs())
        .fold(0.0, f64::max);
    // The untransformed D must give a different rate, so that a method
    // which ignores the frame fails.
    let gap = g
        .as_chunks::<3>()
        .0
        .iter()
        .map(|g| (dot(g, &D) - 2.0).abs())
        .fold(0.0, f64::max);
    assert!(gap > 1e-3, "the frame has no effect: {gap}");
    assert!(err < 1e-6, "rate error {err}");
}

#[test]
#[ignore = "timing test; run in release mode"]
/// SC-006: the rate rows cost at most 0.2 of the solve time.
/// Time 1 is only `Problem::add_gradient_rate`; the caller's evaluator
/// owns the cost of the vectors. Time 2 is only `FdiMethod::solve`
/// with the default solver settings.
fn fdi_rate_rows_time() {
    use std::time::Instant;
    let n = 57;
    let cells = [n - 1; 3];
    let points = centres([0.0; 3], cells, [1.0; 3]);
    let count = points.len() / 3;
    let vectors = [1.0, 0.0, 0.0].repeat(count);
    let weights = vec![1.0; count];

    let mut p = Problem::new([0.0; 3], [n; 3], [1.0; 3]).expect("a problem");
    p.add_value(&[28.0; 3], &[0.0], &[1.0]).expect("a value");
    let start = Instant::now();
    p.add_gradient_rate(&points, &vectors, &weights)
        .expect("rate rows");
    let rows = start.elapsed();

    let grid = StructuredGrid3D::new([0.0; 3], [n; 3], [1.0; 3]);
    let mut m = FdiMethod::new(grid, None).expect("an FDI method");
    m.add_observation(Observation::Value {
        points: vec![28.0; 3],
        values: vec![0.0],
        weights: vec![1.0],
    })
    .expect("a value");
    m.add_support_constraint(rate_constraint(Arc::new(Constant([1.0, 0.0, 0.0]))))
        .expect("the rate rows");
    let start = Instant::now();
    m.solve().expect("a solve");
    let solve = start.elapsed();

    println!("rate rows: {rows:?}, solve: {solve:?}");
    println!("ratio: {:.4}", rows.as_secs_f64() / solve.as_secs_f64());
    assert!(rows.as_secs_f64() <= 0.2 * solve.as_secs_f64());
}
