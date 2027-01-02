//! Support constraints and the fold misfit on a mesh (SC-003, story 3).
//!
//! The fold is the cylindrical fold `z = z0 + A sin(k x)` of the fixtures `fold_an_fold_*`.
//! The fixture meshes have no frame, so local and world coordinates are the same. Only the
//! frame test uses a mesh with a frame.

mod common;

use std::f64::consts::PI;
use std::sync::Arc;

use common::mesh_fixture::{MeshFixture, load};
use loop_common_core::evaluate::{RegionEvaluator, ScalarEvaluator, VectorEvaluator};
use loop_common_core::interpolator::{Interpolator, SettingValue, setting};
use loop_common_core::mesh::{Order, Orientation, TetraSupport};
use loop_common_core::observation::Observation;
use loop_common_core::report::{DroppedCount, SolveReport};
use loop_common_core::support_constraint::{SupportConstraint, SupportConstraintKind};
use loop_common_core::transform::RigidTransform;
use loop_interpolation_core::mesh_method::MeshMethod;
use loop_interpolation_core::mesh_method::method::{SAMPLE_RULE, STEEPNESS_WEIGHT};

/// Amplitude of the fold.
const A: f64 = 50.0;
/// Wave number of the fold.
const K: f64 = 2.0 * PI / 500.0;
/// Barycentric coordinate of the 3 far corners of a `gauss4` point.
const GAUSS_A: f64 = 0.138_196_601_125_010_5;
/// Barycentric coordinate of the near corner of a `gauss4` point.
const GAUSS_B: f64 = 0.585_410_196_624_968_5;

/// Return the angle of the folded surface at `x`.
fn angle(x: f64) -> f64 {
    (A * K * (K * x).cos()).atan()
}

/// Return the fold axis.
fn axis(_p: [f64; 3]) -> [f64; 3] {
    [0.0, 1.0, 0.0]
}

/// Return the fold direction, tangent to the folded surface.
fn direction(p: [f64; 3]) -> [f64; 3] {
    let t = angle(p[0]);
    [t.cos(), 0.0, t.sin()]
}

/// Return the dip isogon, the upward normal of the folded surface.
fn isogon(p: [f64; 3]) -> [f64; 3] {
    let t = angle(p[0]);
    [-t.sin(), 0.0, t.cos()]
}

/// Apply `f` to each point of the flat array `points`.
fn vector_field(points: &[f64], f: fn([f64; 3]) -> [f64; 3]) -> Vec<f64> {
    points
        .as_chunks::<3>()
        .0
        .iter()
        .flat_map(|&p| f(p))
        .collect()
}

/// Evaluator of the fold axis.
struct FoldAxis;

impl VectorEvaluator for FoldAxis {
    fn vectors(&self, points: &[f64]) -> Vec<f64> {
        vector_field(points, axis)
    }
}

/// Evaluator of the fold direction.
struct FoldDir;

impl VectorEvaluator for FoldDir {
    fn vectors(&self, points: &[f64]) -> Vec<f64> {
        vector_field(points, direction)
    }
}

/// Evaluator of the dip isogon, with norm 1.
struct DipIsogon;

impl VectorEvaluator for DipIsogon {
    fn vectors(&self, points: &[f64]) -> Vec<f64> {
        vector_field(points, isogon)
    }
}

/// The same vector at all points.
struct Constant([f64; 3]);

impl VectorEvaluator for Constant {
    fn vectors(&self, points: &[f64]) -> Vec<f64> {
        self.0.repeat(points.len() / 3)
    }
}

/// The fold axis, but NaN at the given points.
struct AxisWithHoles(Vec<[f64; 3]>);

impl VectorEvaluator for AxisWithHoles {
    fn vectors(&self, points: &[f64]) -> Vec<f64> {
        points
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|&p| {
                if self.0.iter().any(|&h| distance(p, h) < 1e-6) {
                    [f64::NAN; 3]
                } else {
                    axis(p)
                }
            })
            .collect()
    }
}

/// The folded surface through each point, as a scalar field.
struct FoldValue;

/// Return the value of [`FoldValue`] at `p`.
fn fold_value(p: [f64; 3]) -> f64 {
    p[2] - 250.0 - A * (K * p[0]).sin()
}

impl ScalarEvaluator for FoldValue {
    fn values(&self, points: &[f64]) -> Vec<f64> {
        points
            .as_chunks::<3>()
            .0
            .iter()
            .map(|&p| fold_value(p))
            .collect()
    }
}

/// [`FoldValue`], but with a large offset at `x >= 300`, outside the region [`LowX`].
struct FoldValueFarOutside;

/// Return the value of [`FoldValueFarOutside`] at `p`.
fn far_outside_value(p: [f64; 3]) -> f64 {
    fold_value(p) + if p[0] < 300.0 { 0.0 } else { 1000.0 }
}

impl ScalarEvaluator for FoldValueFarOutside {
    fn values(&self, points: &[f64]) -> Vec<f64> {
        points
            .as_chunks::<3>()
            .0
            .iter()
            .map(|&p| far_outside_value(p))
            .collect()
    }
}

/// The region `x < 300`.
struct LowX;

impl RegionEvaluator for LowX {
    fn contains(&self, points: &[f64]) -> Vec<bool> {
        points
            .as_chunks::<3>()
            .0
            .iter()
            .map(|p| p[0] < 300.0)
            .collect()
    }
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    let d: [f64; 3] = std::array::from_fn(|k| a[k] - b[k]);
    dot(d, d).sqrt()
}

fn rms(values: &[f64]) -> f64 {
    assert!(!values.is_empty());
    (values.iter().map(|v| v * v).sum::<f64>() / values.len() as f64).sqrt()
}

/// Add the support constraint to `m`.
fn add(m: &mut MeshMethod, c: SupportConstraint) {
    m.add_support_constraint(c)
        .unwrap_or_else(|e| panic!("add_support_constraint: {e}"));
}

/// Add the constraint "the gradient is orthogonal to `vectors`" with weight 1.
fn add_orthogonal(m: &mut MeshMethod, vectors: impl VectorEvaluator + 'static) {
    add(
        m,
        SupportConstraint::GradientOrthogonal {
            vectors: Arc::new(vectors),
            weight: 1.0,
        },
    );
}

/// Set the sample rule of a P2 method. A PLI method has no sample rule.
fn set_rule(m: &mut MeshMethod, order: Order, rule: &str) {
    if order == Order::P2 {
        m.set_setting(SAMPLE_RULE, SettingValue::Text(rule.into()))
            .unwrap_or_else(|e| panic!("set_setting {SAMPLE_RULE}: {e}"));
    }
}

/// Solve and check that the solve converged.
fn solve(m: &mut MeshMethod) -> SolveReport {
    let report = m.solve().unwrap_or_else(|e| panic!("solve: {e}"));
    assert!(report.converged, "the solve did not converge: {report:?}");
    report
}

/// Return the point with the barycentric coordinates `bary` in element `e`.
fn point(mesh: &TetraSupport, e: usize, bary: [f64; 4]) -> [f64; 3] {
    let corners = mesh.element(e);
    std::array::from_fn(|k| {
        (0..4)
            .map(|c| bary[c] * mesh.nodes()[corners[c] as usize][k])
            .sum()
    })
}

/// Return the sample points of all elements, flat: `centroid` (also PLI) or `gauss4`.
fn sample_points(mesh: &TetraSupport, rule: &str) -> Vec<f64> {
    let barys: Vec<[f64; 4]> = match rule {
        "centroid" => vec![[0.25; 4]],
        "gauss4" => (0..4)
            .map(|i| std::array::from_fn(|c| if c == i { GAUSS_B } else { GAUSS_A }))
            .collect(),
        other => panic!("unknown sample rule {other}"),
    };
    (0..mesh.n_elements())
        .flat_map(|e| barys.iter().flat_map(move |&b| point(mesh, e, b)))
        .collect()
}

/// Return the gradient and the point for each point of the flat array `points`.
fn gradients(m: &MeshMethod, points: &[f64]) -> Vec<([f64; 3], [f64; 3])> {
    let g = m
        .evaluate_gradient(points)
        .unwrap_or_else(|e| panic!("evaluate_gradient: {e}"));
    assert_eq!(g.len(), points.len());
    g.as_chunks::<3>()
        .0
        .iter()
        .copied()
        .zip(points.as_chunks::<3>().0.iter().copied())
        .collect()
}

/// Return `misfit_python[rule]` of the fixture `name`.
fn misfit_python(name: &str, rule: &str) -> f64 {
    let path = format!("{}/fixtures/mesh/{name}.json", env!("CARGO_MANIFEST_DIR"));
    let file = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let v: serde_json::Value =
        serde_json::from_str(&file).unwrap_or_else(|e| panic!("{path}: {e}"));
    v["misfit_python"][rule]
        .as_f64()
        .unwrap_or_else(|| panic!("{path}: no misfit_python for {rule}"))
}

/// SC-003: the fold solve is at most 1.1 times as bad as the Python fold solve.
fn fold_misfit(name: &str, rule: &str) {
    let f = load(name);
    let mut m = f.method();
    set_rule(&mut m, f.order, rule);
    add_orthogonal(&mut m, FoldAxis);
    add_orthogonal(&mut m, FoldDir);
    // The target norm of the gradient is 1.
    add(
        &mut m,
        SupportConstraint::GradientNorm {
            vectors: Arc::new(DipIsogon),
            weight: 1.0,
        },
    );
    solve(&mut m);

    let cosines: Vec<f64> = gradients(&m, &f.eval_points)
        .into_iter()
        .flat_map(|(g, p)| {
            let n = dot(g, g).sqrt();
            [dot(g, direction(p)) / n, dot(g, axis(p)) / n]
        })
        .collect();
    let misfit = rms(&cosines);
    let python = misfit_python(name, rule);
    println!("{name} {rule}: misfit {misfit}, Python {python}");
    assert!(
        misfit <= 1.1 * python,
        "{name} {rule}: misfit {misfit} > 1.1 * {python}"
    );
    // A P2 method that always uses `gauss4` has a much lower misfit than with `centroid`.
    if f.order == Order::P2 && rule == "centroid" {
        assert!(
            misfit >= 0.9 * python,
            "{name} {rule}: misfit {misfit} < 0.9 * {python}, is the sample rule used?"
        );
    }
}

#[test]
fn fold_misfit_p1() {
    fold_misfit("fold_an_fold_p1", "centroid");
}

#[test]
fn fold_misfit_p2_centroid() {
    fold_misfit("fold_an_fold_p2", "centroid");
}

#[test]
fn fold_misfit_p2_gauss4() {
    fold_misfit("fold_an_fold_p2", "gauss4");
}

/// Story 3, scenario 1: data and one direction constraint (the fold axis).
#[test]
fn gradient_is_orthogonal_to_the_fold_axis_at_the_sample_points() {
    for (name, rule) in [
        ("fold_an_fold_p1", "centroid"),
        ("fold_an_fold_p2", "gauss4"),
    ] {
        let f = load(name);
        let mut m = f.method();
        set_rule(&mut m, f.order, rule);
        add_orthogonal(&mut m, FoldAxis);
        solve(&mut m);

        let cosines: Vec<f64> = gradients(&m, &sample_points(&f.mesh(), rule))
            .into_iter()
            .map(|(g, p)| dot(g, axis(p)).abs() / dot(g, g).sqrt())
            .collect();
        let error = rms(&cosines);
        assert!(error <= 1e-2, "{name}: RMS of |g . a| / |g| is {error}");
    }
}

/// Story 3, scenario 2.
#[test]
fn fixed_values_give_the_scaled_reference_in_the_region() {
    for name in ["fold_an_fold_p1", "fold_an_fold_p2"] {
        let f = load(name);
        let mut m = f.method();
        add(
            &mut m,
            SupportConstraint::FixedValues {
                reference: Arc::new(FoldValueFarOutside),
                scale: 2.0,
                region: Arc::new(LowX),
                weight: 1e3,
            },
        );
        solve(&mut m);

        let u = m.values();
        assert_eq!(u.len(), f.nodes.len());
        let max = u.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let min = u.iter().copied().fold(f64::INFINITY, f64::min);
        let tol = 1e-4 * (max - min);
        let region: Vec<usize> = (0..f.nodes.len())
            .filter(|&i| f.nodes[i][0] < 300.0)
            .collect();
        assert!(!region.is_empty());
        for i in region {
            let expected = 2.0 * fold_value(f.nodes[i]);
            assert!(
                (u[i] - expected).abs() <= tol,
                "{name}: node {i}: {} and {expected}, tolerance {tol}",
                u[i]
            );
        }
        // The nodes outside the region are free: they do not follow the reference.
        let away = (0..f.nodes.len())
            .filter(|&i| f.nodes[i][0] >= 300.0)
            .map(|i| (u[i] - 2.0 * far_outside_value(f.nodes[i])).abs())
            .fold(0.0, f64::max);
        assert!(
            away > 1000.0,
            "{name}: the nodes outside the region follow the reference, maximum distance {away}"
        );
    }
}

/// Return the RMS jump of `gradient . direction` at 3 points of each shared face.
fn directional_jump(f: &MeshFixture, u: &[f64]) -> f64 {
    let mesh = f.mesh();
    let faces = mesh.faces();
    let mut jumps = Vec::new();
    for (nodes, pair) in faces.nodes.iter().zip(&faces.pairs) {
        for i in 0..3 {
            let w: [f64; 3] = std::array::from_fn(|k| if k == i { 2.0 / 3.0 } else { 1.0 / 6.0 });
            let x: [f64; 3] = std::array::from_fn(|k| {
                (0..3)
                    .map(|n| w[n] * mesh.nodes()[nodes[n] as usize][k])
                    .sum()
            });
            let d = direction(x);
            // The derivative along `d` at the point, from the side of element `e`.
            let side = |e: u32| -> f64 {
                let element = mesh.element(e as usize);
                let bary: [f64; 4] = std::array::from_fn(|c| {
                    nodes
                        .iter()
                        .position(|&n| n == element[c])
                        .map_or(0.0, |n| w[n])
                });
                let g = mesh.shape_gradients(e as usize, bary);
                element
                    .iter()
                    .zip(g)
                    .map(|(&n, g)| u[n as usize] * dot(g, d))
                    .sum()
            };
            jumps.push(side(pair[0]) - side(pair[1]));
        }
    }
    rms(&jumps)
}

/// Check that two solutions are the same within the solver tolerance.
fn assert_same_values(name: &str, u: &[f64], expected: &[f64]) {
    assert_eq!(u.len(), expected.len());
    let max = expected.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let min = expected.iter().copied().fold(f64::INFINITY, f64::min);
    let tol = 1e-6 * (max - min);
    for (i, (a, b)) in u.iter().zip(expected).enumerate() {
        assert!(
            (a - b).abs() <= tol,
            "{name}: node {i}: {a} and {b}, tolerance {tol}"
        );
    }
}

/// Story 3, scenario 3.
#[test]
fn directional_regularisation_lowers_the_jump_along_the_direction() {
    for name in ["fold_an_fold_p1", "fold_an_fold_p2"] {
        let f = load(name);
        let values = |directions: Option<Arc<dyn VectorEvaluator>>| {
            let mut m = f.method();
            if let Some(directions) = directions {
                add(
                    &mut m,
                    SupportConstraint::DirectionalRegularisation {
                        directions,
                        weight: 1.0,
                    },
                );
            }
            solve(&mut m);
            m.values().to_vec()
        };
        let plain = values(None);
        // A zero direction field gives rows with no effect.
        assert_same_values(name, &values(Some(Arc::new(Constant([0.0; 3])))), &plain);
        let without = directional_jump(&f, &plain);
        let with = directional_jump(&f, &values(Some(Arc::new(FoldDir))));
        assert!(
            with < without,
            "{name}: jump with the term {with}, without {without}"
        );
    }
}

/// The vector is `2 g`, with a constant unit vector `g`: the field `2 g . x` solves all rows.
/// One value fixes the constant. The fold data are not used, because their norm is not 2.
#[test]
fn gradient_norm_gives_the_norm_of_the_vector() {
    let g = [0.6, 0.0, 0.8];
    for (name, rule) in [
        ("fold_an_fold_p1", "centroid"),
        ("fold_an_fold_p2", "gauss4"),
    ] {
        let f = load(name);
        let new = match f.order {
            Order::P1 => MeshMethod::new_pli,
            Order::P2 => MeshMethod::new_p2,
        };
        let mut m = new(f.mesh()).unwrap_or_else(|e| panic!("{name}: new: {e}"));
        for (key, value) in [
            (setting::TOL, SettingValue::Float(f.settings.tol)),
            (
                setting::MAX_ITER,
                SettingValue::Int(f.settings.max_iter as i64),
            ),
        ] {
            m.set_setting(key, value)
                .unwrap_or_else(|e| panic!("{name}: set_setting {key}: {e}"));
        }
        set_rule(&mut m, f.order, rule);
        m.add_observation(Observation::Value {
            points: vec![500.0, 500.0, 250.0],
            values: vec![0.0],
            weights: vec![1.0],
        })
        .unwrap_or_else(|e| panic!("{name}: add_observation: {e}"));
        add(
            &mut m,
            SupportConstraint::GradientNorm {
                vectors: Arc::new(Constant(g.map(|x| 2.0 * x))),
                weight: 1.0,
            },
        );
        solve(&mut m);

        for (gradient, p) in gradients(&m, &sample_points(&f.mesh(), rule)) {
            let component = dot(gradient, g);
            assert!(
                (component - 2.0).abs() <= 1e-2,
                "{name}: component {component} at {p:?}"
            );
        }
    }
}

/// A field of local coordinates, as an evaluator of world points and world vectors.
struct InWorld<T>(RigidTransform, T);

impl<T> InWorld<T> {
    /// Return the local points of the world points `points`.
    fn local(&self, points: &[f64]) -> Vec<f64> {
        points
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|&p| self.0.to_local(p))
            .collect()
    }
}

impl<T: ScalarEvaluator> ScalarEvaluator for InWorld<T> {
    fn values(&self, points: &[f64]) -> Vec<f64> {
        self.1.values(&self.local(points))
    }
}

impl<T: RegionEvaluator> RegionEvaluator for InWorld<T> {
    fn contains(&self, points: &[f64]) -> Vec<bool> {
        self.1.contains(&self.local(points))
    }
}

impl<T: VectorEvaluator> VectorEvaluator for InWorld<T> {
    fn vectors(&self, points: &[f64]) -> Vec<f64> {
        self.1
            .vectors(&self.local(points))
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|&v| self.0.vector_to_world(v))
            .collect()
    }
}

/// The region `x < 325`. 325 is not a node coordinate of the P1 or P2 mesh, so round-off
/// cannot move a node across the limit.
struct BelowX325;

impl RegionEvaluator for BelowX325 {
    fn contains(&self, points: &[f64]) -> Vec<bool> {
        points
            .as_chunks::<3>()
            .0
            .iter()
            .map(|p| p[0] < 325.0)
            .collect()
    }
}

/// Return the method of [`MeshFixture::method`], on a mesh with the frame `frame`.
/// The nodes and the observations are local, so they do not change.
fn framed_method(f: &MeshFixture, frame: RigidTransform) -> MeshMethod {
    let mesh = TetraSupport::new(
        f.order,
        f.nodes.clone(),
        f.elements.clone(),
        None,
        Orientation::Any,
        Some(frame),
    )
    .unwrap_or_else(|e| panic!("{}: {e:?}", f.name));
    let new = match f.order {
        Order::P1 => MeshMethod::new_pli,
        Order::P2 => MeshMethod::new_p2,
    };
    let mut m = new(Arc::new(mesh)).unwrap_or_else(|e| panic!("{}: new: {e}", f.name));
    for o in &f.observations {
        m.add_observation(o.clone())
            .unwrap_or_else(|e| panic!("{}: add_observation: {e}", f.name));
    }
    let s = &f.settings;
    let mut settings = vec![
        (
            setting::REGULARISATION,
            SettingValue::Float(s.regularisation),
        ),
        (setting::TOL, SettingValue::Float(s.tol)),
        (setting::MAX_ITER, SettingValue::Int(s.max_iter as i64)),
    ];
    if f.order == Order::P2 {
        settings.push((STEEPNESS_WEIGHT, SettingValue::Float(s.steepness_weight)));
        settings.push((SAMPLE_RULE, SettingValue::Text(s.sample_rule.clone())));
    }
    for (name, value) in settings {
        m.set_setting(name, value)
            .unwrap_or_else(|e| panic!("{}: set_setting {name}: {e}", f.name));
    }
    m
}

/// Evaluators get world points and give world vectors. A mesh with a frame and world
/// evaluators has the same solution as a mesh with no frame and the same local fields.
#[test]
fn a_mesh_frame_converts_the_evaluator_points_and_vectors() {
    // A rotation about z and then about x, and a translation.
    let (sz, cz) = 0.7_f64.sin_cos();
    let (sx, cx) = 0.4_f64.sin_cos();
    let frame = RigidTransform::new(
        [1000.0, -2000.0, 300.0],
        [
            [cz, sz, 0.0],
            [-cx * sz, cx * cz, sx],
            [sx * sz, -sx * cz, cx],
        ],
    )
    .unwrap_or_else(|e| panic!("frame: {e}"));

    let fixed = |reference: Arc<dyn ScalarEvaluator>, region: Arc<dyn RegionEvaluator>| {
        SupportConstraint::FixedValues {
            reference,
            scale: 2.0,
            region,
            // Not 1e3: the relative CG stop criterion then leaves round-off in the P2 solution.
            weight: 1.0,
        }
    };
    let orthogonal = |vectors: Arc<dyn VectorEvaluator>| SupportConstraint::GradientOrthogonal {
        vectors,
        weight: 1.0,
    };
    let norm = |vectors: Arc<dyn VectorEvaluator>| SupportConstraint::GradientNorm {
        vectors,
        weight: 1.0,
    };
    let directional =
        |directions: Arc<dyn VectorEvaluator>| SupportConstraint::DirectionalRegularisation {
            directions,
            weight: 1.0,
        };
    // (name, constraint with the local field, constraint with the world evaluator).
    let cases = [
        (
            "fixed values",
            fixed(Arc::new(FoldValue), Arc::new(BelowX325)),
            fixed(
                Arc::new(InWorld(frame, FoldValue)),
                Arc::new(InWorld(frame, BelowX325)),
            ),
        ),
        (
            "gradient orthogonal",
            orthogonal(Arc::new(FoldDir)),
            orthogonal(Arc::new(InWorld(frame, FoldDir))),
        ),
        (
            "gradient norm",
            norm(Arc::new(DipIsogon)),
            norm(Arc::new(InWorld(frame, DipIsogon))),
        ),
        (
            "directional regularisation",
            directional(Arc::new(FoldDir)),
            directional(Arc::new(InWorld(frame, FoldDir))),
        ),
    ];

    for name in ["fold_an_fold_p1", "fold_an_fold_p2"] {
        let f = load(name);
        for (case, local, world) in &cases {
            let values = |mut m: MeshMethod, c: &SupportConstraint| {
                add(&mut m, c.clone());
                solve(&mut m);
                m.values().to_vec()
            };
            assert_same_values(
                &format!("{name}, {case}"),
                &values(framed_method(&f, frame), world),
                &values(f.method(), local),
            );
        }
    }
}

/// A NaN vector drops the location and the report counts it.
#[test]
fn non_finite_vectors_are_dropped_and_counted() {
    let f = load("fold_an_fold_p1");
    let mesh = f.mesh();
    // PLI queries the vectors at the element centres.
    let holes: Vec<[f64; 3]> = [0, 100, 200].map(|e| mesh.barycentre(e)).to_vec();
    let mut m = f.method();
    add_orthogonal(&mut m, AxisWithHoles(holes));
    let report = solve(&mut m);
    assert_eq!(
        report.dropped,
        vec![DroppedCount {
            constraint: SupportConstraintKind::GradientOrthogonal.into(),
            count: 3,
        }]
    );
}
