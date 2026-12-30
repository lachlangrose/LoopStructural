//! Tests of the users of the frame directions of spec 035 (plan D6, D10).

#[path = "common/frames.rs"]
mod frames;

use std::sync::Arc;

use frames::{Case, DISPLACEMENT, Options};
use loop_common_core::bbox::BoundingBox;
use loop_common_core::grid::StructuredGrid3D;
use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::fault::{BlockSettings, Extension, FaultChain, GridField};
use loop_model_core::frame_direction::{FrameDirection, FrameHeading};
use loop_model_core::mesh::field::{FieldEval, SupportField};
use loop_model_core::model::build::{Job, Reference};
use loop_model_core::model::fold::{FoldAxis, FoldSpec, RotationProfile, deformed_orientation};
use loop_model_core::model::{Feature, ModelSnapshot};
use serde_json::{Value, json};

type P = [f64; 3];

/// The number of nodes of the grid in each direction.
const N: usize = 11;

/// The fold axis rotation angle of the test, in degrees.
const ANGLE: f64 = 30.0;

fn dot(a: P, b: P) -> f64 {
    (0..3).map(|k| a[k] * b[k]).sum()
}

fn cross(a: P, b: P) -> P {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(a: P) -> P {
    let n = dot(a, a).sqrt();
    a.map(|x| x / n)
}

/// `v` after a rotation of `ANGLE` degrees about the unit vector `n` (Rodrigues).
fn turn(n: P, v: P) -> P {
    let (s, c) = ANGLE.to_radians().sin_cos();
    let (w, d) = (cross(n, v), dot(n, v));
    std::array::from_fn(|k| c * v[k] + s * w[k] + (1.0 - c) * d * n[k])
}

/// The angle in degrees between the unit vectors `a` and `b`.
fn angle(a: P, b: P) -> f64 {
    let c = cross(a, b);
    dot(c, c).sqrt().atan2(dot(a, b)).to_degrees()
}

/// A feature on the grid [-5, 5]^3 with the node values `g . p`.
fn linear(g: P) -> Option<Arc<Feature>> {
    let values = (0..N * N * N)
        .map(|i| dot(g, [i % N, i / N % N, i / N / N].map(|k| k as f64 - 5.0)))
        .collect::<Vec<f64>>();
    Some(Arc::new(Feature {
        name: "frame".into(),
        field: SupportField::Grid(GridField {
            grid: StructuredGrid3D::new([-5.0; 3], [N; 3], [1.0; 3]),
            frame: None,
            data: values.into(),
        }),
        order: vec![],
        regions: vec![],
    }))
}

/// The fold axis follows `t1`, and not the gradient of coordinate 1.
#[test]
fn fold_axis_uses_t1() {
    // The gradients of the coordinates 0 and 1 of the fold frame.
    const G0: P = [1.0, 0.5, 0.0];
    const G1: P = [0.3, 0.0, 1.0];
    // Coordinate 0 is in the slot 1, so the entry of the directions must use this slot.
    let mut view = ModelSnapshot {
        chain: FaultChain {
            faults: vec![],
            block: BlockSettings {
                side_epsilon: 1e-9,
                extension: Extension::Smooth,
                exact: 0.25,
                limit: 0.5,
                step: 1e-3,
            },
        },
        features: vec![linear(G1), linear(G0)],
        groups: Arc::new(vec![]),
        bounds: BoundingBox {
            origin: [-5.0; 3],
            maximum: [5.0; 3],
        },
        basement: None,
        frame_directions: Default::default(),
    };
    // A profile with `c1 = c2 = 0` gives the same angle everywhere.
    let constant = |c0| RotationProfile::Fourier {
        c0,
        c1: 0.0,
        c2: 0.0,
        w: 4.0,
    };
    let fold = FoldSpec {
        frame: [Reference::Feature(1), Reference::Feature(0)],
        scale: [1.0, 1.0],
        axis: FoldAxis::Rotation(constant(ANGLE.to_radians().tan())),
        limb: constant(0.3),
        invert_norm: false,
    };
    let points = [[0.5, 1.0, -1.0], [2.0, -1.0, 0.5], [-1.5, 2.0, 3.0]];
    let n0 = unit(G0);
    let axis_error = |view: &ModelSnapshot, expected: P| {
        let (_, axis, _) = deformed_orientation(view, &fold, &points, 1).unwrap();
        axis.iter()
            .map(|&a| {
                let error = angle(a, expected);
                assert!(error.is_finite(), "the axis {a:?} is not finite");
                error
            })
            .fold(0.0, f64::max)
    };

    // No entry: the gradient of coordinate 1, as today.
    let today = turn(n0, unit(G1));
    let error = axis_error(&view, today);
    println!("no frame direction: the axis differs by {error} degrees from the axis of today");
    assert!(error <= 1e-6, "the axis differs by {error} degrees");

    let direction = FrameDirection {
        heading: FrameHeading {
            axis: unit([0.2, 1.0, 0.4]),
            pitch: 1.0,
        },
        min_gradient: 0.1,
    };
    view.frame_directions.insert(1, direction);
    let expected = turn(n0, direction.direction(1, G0));
    let apart = angle(expected, today);
    assert!(apart > 20.0, "t1 is only {apart} degrees from the gradient");
    let error = axis_error(&view, expected);
    println!("frame direction: the axis differs by {error} degrees from the axis of t1");
    assert!(
        error <= 1e-6,
        "the axis differs by {error} degrees from the axis of t1 (the gradient of coordinate 1 \
         gives {apart})"
    );
}

/// Make a model of `text` and build it.
fn build(text: &str) -> Model {
    let mut model = Model::from_recipe_str(
        text,
        true,
        None,
        Arc::new(StandardFactory),
        LoadOptions::default(),
    )
    .expect("model");
    model.update().expect("update");
    model
}

/// Make sure that the frame of `case` in `model` uses the new model.
#[track_caller]
fn assert_new_model(model: &Model, case: Case) {
    let snapshot = model.snapshot();
    let new = if case.is_fault() {
        snapshot.chain.faults[0].direction.is_some()
    } else {
        snapshot.frame_directions.len() == 1
    };
    assert!(new, "{case:?}: no frame direction");
}

/// The gradient of the coordinate 0 of the frame of `case` at `p`, from the solved field.
fn grad_f0(model: &Model, case: Case, p: P) -> P {
    let snapshot = model.snapshot();
    if case.is_fault() {
        return snapshot.chain.faults[0].frame[0].gradient(p);
    }
    let slot = *snapshot.frame_directions.keys().next().expect("a frame");
    let feature = snapshot.features[slot].as_ref().expect("built");
    feature.field.gradient(p)
}

fn directions(model: &Model, case: Case, coordinate: usize, points: &[P]) -> Vec<P> {
    let t = model
        .evaluate_frame_direction(case.name(), coordinate, points.as_flattened())
        .expect("directions");
    assert_eq!(t.len(), points.len());
    t
}

fn gradients(model: &Model, case: Case, coordinate: usize, points: &[P]) -> Vec<P> {
    let g = model
        .evaluate_frame_gradient(case.name(), coordinate, points.as_flattened())
        .expect("gradients");
    assert_eq!(g.len(), points.len());
    g
}

/// The stored values of a frame coordinate at `points`.
fn values(model: &Model, case: Case, coordinate: usize, points: &[P]) -> Vec<f64> {
    let points = points.as_flattened();
    if case.is_fault() {
        model.evaluate_fault_frame(case.name(), coordinate, points)
    } else {
        model.evaluate_fold_frame(case.name(), coordinate, points)
    }
    .expect("values")
}

/// The part of `a` normal to the unit vector `n`.
fn reject(a: P, n: P) -> P {
    let d = dot(a, n);
    std::array::from_fn(|k| a[k] - d * n[k])
}

/// The constant axis of a fold frame with no noise: the mean of the vector rows of
/// coordinate 1 of `Case::recipe`.
fn fold_axis(case: Case) -> P {
    let sum = case
        .points(12, 1)
        .into_iter()
        .map(|p| unit(case.t(p)))
        .fold([0.0; 3], |a: P, b| std::array::from_fn(|k| a[k] + b[k]));
    unit(sum)
}

fn median(mut values: Vec<f64>) -> f64 {
    assert!(!values.is_empty(), "no values");
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

/// `t1` and `t2` are unit vectors in the level set of `f0`, with `t2 = n0 x t1`.
#[test]
fn direction_is_in_the_level_set() {
    for case in [
        Case::PlanarFault,
        Case::CurvedFault,
        Case::SimilarFold,
        Case::ConcentricFold,
    ] {
        for (method, nelements) in [("FDI", 4000.0), ("PLI", 500.0), ("P2", 500.0)] {
            let model = build(&case.recipe(&Options {
                method,
                nelements,
                ..Options::default()
            }));
            assert_new_model(&model, case);
            let points = case.points(200, 5);
            let [n0, t1, t2] = [0, 1, 2].map(|c| directions(&model, case, c, &points));
            let axis = (!case.is_fault()).then(|| fold_axis(case));
            // The largest angle error in degrees.
            let mut worst = 0.0_f64;
            let (mut off1, mut off2) = (vec![], vec![]);
            let mut constant = 0;
            for (i, &p) in points.iter().enumerate() {
                let (n0, t1, t2) = (n0[i], t1[i], t2[i]);
                if !t1.iter().all(|v| v.is_finite()) {
                    continue;
                }
                let n = unit(grad_f0(&model, case, p));
                let mut errors = vec![
                    angle(n0, n),
                    (angle(t1, n) - 90.0).abs(),
                    (angle(t2, n) - 90.0).abs(),
                    (angle(t1, t2) - 90.0).abs(),
                    angle(t2, cross(n, t1)),
                ];
                // A fold frame has the pitch 90 degrees: `t1` is the projected axis.
                if let Some(a) = axis {
                    let s = reject(a, n);
                    if dot(s, s).sqrt() > 0.1 {
                        errors.push(angle(t1, unit(s)));
                        constant += 1;
                    }
                }
                for error in errors {
                    assert!(error.is_finite(), "{case:?} {method}: NaN at {p:?}");
                    worst = worst.max(error);
                }
                for t in [n0, t1, t2] {
                    let length = dot(t, t).sqrt();
                    assert!((length - 1.0).abs() <= 1e-9, "length {length} at {p:?}");
                }
                off1.push(angle(t1, unit(case.t(p))));
                off2.push(angle(t2, unit(case.t2(p))));
            }
            let found = off1.len();
            assert!(found > 150, "{case:?} {method}: only {found} directions");
            assert!(case.is_fault() || constant > 100, "only {constant} points");
            // The signs: `f0` is a fit, so the limit is large, but below 90 degrees.
            let (off1, off2) = (median(off1), median(off2));
            println!(
                "{case:?} {method}: {found} points, largest error {worst} degrees, median angle \
                 to the exact t1 {off1} and t2 {off2}"
            );
            assert!(worst < 1e-6, "{case:?} {method}: {worst} degrees");
            assert!(off1 <= 20.0, "{case:?} {method}: t1 median {off1} degrees");
            assert!(off2 <= 20.0, "{case:?} {method}: t2 median {off2} degrees");
        }
    }
}

/// The centres of approximately `n` cells of the grid of `job` that are in `eval_bounds`.
/// A finite difference at a centre stays in one cell.
fn cell_centres(job: &Job, case: Case, n: usize) -> Vec<P> {
    let (grid, frame) = (job.grid, job.frame);
    let (lo, hi) = case.eval_bounds();
    let centres: Vec<P> = (0..grid.n_nodes())
        .filter_map(|m| {
            let (i, j, k) = grid.node_ijk(m);
            let ijk = [i, j, k];
            if (0..3).any(|a| ijk[a] + 1 >= grid.nsteps[a]) {
                return None;
            }
            let q = std::array::from_fn(|a| {
                grid.origin[a] + grid.step_vector[a] * (ijk[a] as f64 + 0.5)
            });
            let p: P = frame.map_or(q, |t| t.to_world(q));
            (0..3).all(|a| p[a] >= lo[a] && p[a] <= hi[a]).then_some(p)
        })
        .collect();
    assert!(centres.len() >= n, "only {} cells", centres.len());
    centres.iter().step_by(centres.len() / n).copied().collect()
}

/// The central difference of `value` with the step `h` at each point.
fn differences(points: &[P], h: f64, value: impl Fn(&[P]) -> Vec<f64>) -> Vec<P> {
    let mut out = vec![[0.0; 3]; points.len()];
    for k in 0..3 {
        let shift = |d: f64| {
            let mut moved = points.to_vec();
            moved.iter_mut().for_each(|p| p[k] += d);
            value(&moved)
        };
        for ((out, a), b) in out.iter_mut().zip(shift(h)).zip(shift(-h)) {
            out[k] = (a - b) / (2.0 * h);
        }
    }
    out
}

/// The largest `|a - b| / |b|`.
fn relative_error(a: &[P], b: &[P]) -> f64 {
    assert_eq!(a.len(), b.len());
    a.iter().zip(b).fold(0.0, |worst, (&a, &b)| {
        let d: P = std::array::from_fn(|k| a[k] - b[k]);
        let error = (dot(d, d) / dot(b, b)).sqrt();
        assert!(error.is_finite(), "gradient {a:?}, expected {b:?}");
        f64::max(worst, error)
    })
}

/// The direction query gives `t`, and the gradient query gives the gradient of the distance.
#[test]
fn direction_and_gradient_are_different() {
    let case = Case::SimilarFold;
    let data = case.values(12, 1);
    let model = build(&case.recipe(&Options {
        values: &data,
        nelements: 30000.0,
        ..Options::default()
    }));
    assert_new_model(&model, case);
    let jobs = model.fold_instructions("frame").expect("instructions").jobs;
    let points = cell_centres(&jobs[1], case, 100);

    for coordinate in 0..3 {
        let g = gradients(&model, case, coordinate, &points);
        // A fold stores `T` (OP1). The values are linear along each axis in one FDI cell.
        let fd = differences(&points, 1e-5, |p| values(&model, case, coordinate, p));
        let error = relative_error(&g, &fd);
        println!("coordinate {coordinate}: gradient query, relative error {error}");
        assert!(error <= 1e-6, "coordinate {coordinate}: {error}");
    }

    let t1 = directions(&model, case, 1, &points);
    let g1 = gradients(&model, case, 1, &points);
    let axis = fold_axis(case);
    let (mut apart, mut off) = (vec![], vec![]);
    for (i, &p) in points.iter().enumerate() {
        let expected = unit(reject(axis, unit(grad_f0(&model, case, p))));
        let error = angle(t1[i], expected);
        assert!(
            error <= 1e-6,
            "t1 {:?} at {p:?}, expected {expected:?}",
            t1[i]
        );
        apart.push(angle(unit(g1[i]), t1[i]));
        off.push(angle(t1[i], case.t(p)));
    }
    let (apart, off) = (median(apart), median(off));
    println!("median angle: gradient to t1 {apart} degrees, t1 to the exact t1 {off} degrees");
    assert!(apart > 30.0, "median angle {apart}");
    assert!(off <= 20.0, "median angle to the exact t1 {off}");
}

/// The curved fault with the displacement profile `gx`, `gy` and `gz`.
fn profile_fault(gx: &Value, gy: &Value, gz: &Value) -> Model {
    let text = Case::CurvedFault.recipe(&Options::default());
    let mut recipe: Value = serde_json::from_str(&text).expect("JSON");
    recipe["model"]["features"][0]["profile"] =
        json!({"type": "displacement", "scale": 1.0, "gx": gx, "gy": gy, "gz": gz});
    let model = build(&recipe.to_string());
    assert_new_model(&model, Case::CurvedFault);
    model
}

fn tip(model: &Model, points: &[P]) -> (Vec<f64>, Vec<P>) {
    let (value, gradient) = model
        .evaluate_fault_tip("fault", points.as_flattened())
        .expect("tip");
    assert_eq!((value.len(), gradient.len()), (points.len(), points.len()));
    (value, gradient)
}

/// The tip gradient and the displacement gradient use the true gradient of the distance.
#[test]
fn tip_gradient() {
    let case = Case::CurvedFault;
    let ones = json!({"type": "ones"});
    let peak = json!({"type": "smooth_peak"});
    let one_end = |positive: &Value, negative: &Value| json!({"type": "composite", "positive": positive, "negative": negative});

    // The tip parts `1 - |g|` (2 ends) and `1 - e g` (1 end `e`), for each profile.
    type Part = fn(f64) -> f64;
    let two: Part = |g| 1.0 - g.abs();
    let positive: Part = |g| 1.0 - g;
    let negative: Part = |g| 1.0 + g;
    let none: Part = |_| f64::INFINITY;
    let profiles = [
        (peak.clone(), peak.clone(), two, two),
        (one_end(&peak, &ones), ones.clone(), positive, none),
        (ones.clone(), one_end(&ones, &peak), none, negative),
    ];
    for (gy, gz, part1, part2) in profiles {
        let model = profile_fault(&ones, &gy, &gz);
        let jobs = model
            .fault_instructions("fault")
            .expect("instructions")
            .jobs;
        let mut points = cell_centres(&jobs[1], case, 300);
        let g1 = values(&model, case, 1, &points);
        let g2 = values(&model, case, 2, &points);
        // Not near a kink of the minimum, so that a finite difference is correct.
        let keep: Vec<bool> = g1
            .iter()
            .zip(&g2)
            .map(|(&a, &b)| a.abs() > 0.01 && b.abs() > 0.01 && (part1(a) - part2(b)).abs() > 0.01)
            .collect();
        let mut flags = keep.iter();
        points.retain(|_| *flags.next().expect("one flag for each point"));
        assert!(points.len() > 100, "only {} points", points.len());

        let (value, gradient) = tip(&model, &points);
        let g1 = values(&model, case, 1, &points);
        let g2 = values(&model, case, 2, &points);
        let mut first = 0;
        for i in 0..points.len() {
            let (a, b) = (part1(g1[i]), part2(g2[i]));
            first += usize::from(a < b);
            let expected = a.min(b);
            assert!(
                (value[i] - expected).abs() <= 1e-12,
                "gy {gy}, gz {gz}: tip {} at {:?}, expected {expected}",
                value[i],
                points[i]
            );
        }
        // With 2 tips, each coordinate must give the minimum at some points.
        if gy == peak {
            assert!(first > 0 && first < points.len(), "{first} points");
        }
        let fd = differences(&points, 1e-4, |p| tip(&model, p).0);
        let error = relative_error(&gradient, &fd);
        println!("gy {gy}, gz {gz}: tip gradient, relative error {error}");
        assert!(error <= 1e-4, "gy {gy}, gz {gz}: {error}");
    }

    // No tip: an infinite value and a zero gradient.
    let model = profile_fault(&ones, &ones, &ones);
    let (value, gradient) = tip(&model, &case.points(10, 5));
    assert!(value.iter().all(|&v| v == f64::INFINITY), "{value:?}");
    assert!(gradient.iter().all(|&g| g == [0.0; 3]), "{gradient:?}");

    // The displacement along a profile of coordinate 1: `D p(g1)` with `p = (1 - g^2)^2`.
    let model = profile_fault(&ones, &peak, &ones);
    let jobs = model
        .fault_instructions("fault")
        .expect("instructions")
        .jobs;
    let mut points = cell_centres(&jobs[1], case, 300);
    let g1 = values(&model, case, 1, &points);
    // `p' = 0` at `g1 = 0`, so there is no relative error there.
    let mut g = g1.iter();
    points.retain(|_| g.next().expect("a value").abs() > 0.01);
    assert!(points.len() > 100, "only {} points", points.len());
    let g1 = values(&model, case, 1, &points);
    let analytic: Vec<P> = gradients(&model, case, 1, &points)
        .iter()
        .zip(g1)
        .map(|(d, g)| d.map(|d| DISPLACEMENT * (4.0 * g.powi(3) - 4.0 * g) * d))
        .collect();
    let fd = differences(&points, 1e-4, |p| {
        model
            .evaluate_fault_displacement("fault", p.as_flattened())
            .expect("displacement")
    });
    let error = relative_error(&analytic, &fd);
    println!("displacement gradient D p'(g1) grad g1, relative error {error}");
    assert!(error <= 1e-4, "{error}");
}

/// The planar fault `x = at` that moves the side `x > at` by 3 along y, and a fold frame
/// `f0 = z` with the axis y that the fault displaces. All lengths have the factor `k`.
fn translated_frame(at: f64, k: f64) -> String {
    let case = Case::PlanarFault;
    let mut r: Value = serde_json::from_str(&case.recipe(&Options::default())).expect("JSON");
    let scale = |p: P| p.map(|x| x * k);
    let fault = &mut r["model"]["features"][0];
    fault["settings"]["fault_slip_vector"] = json!([0.0, 1.0, 0.0]);
    fault["settings"]["fault_center"] = json!([at * k, 0.0, 0.0]);
    for axis in ["minor_axis", "major_axis", "intermediate_axis"] {
        fault["settings"][axis] = json!(40.0 * k);
    }
    fault["displacement"] = json!(3.0 * k);
    fault["profile"] = json!({"type": "displacement", "scale": 1.0,
        "gx": {"type": "composite", "positive": {"type": "ones"}, "negative": {"type": "zeros"}},
        "gy": {"type": "ones"}, "gz": {"type": "ones"}});
    for row in fault["data_source"]["dataframe"]["data"]
        .as_array_mut()
        .expect("rows")
    {
        row[0] = json!(at * k);
        for c in [1, 2] {
            row[c] = json!(row[c].as_f64().expect("number") * k);
        }
    }
    let mut rows = vec![];
    for p in case.points(200, 3) {
        if (p[0] - at).abs() > 0.5 {
            let p = scale(p);
            rows.push(json!([
                p[0], p[1], p[2], p[2], 0.0, 0.0, 1.0, "gradient", 0
            ]));
        }
    }
    for p in case.points(12, 4) {
        if (p[0] - at).abs() > 1.5 {
            let p = scale(p);
            rows.push(json!([p[0], p[1], p[2], null, 0.0, 1.0, 0.0, "normal", 1]));
        }
    }
    r["model"]["features"]
        .as_array_mut()
        .expect("features")
        .push(json!({
        "kind": "fold_frame", "name": "frame", "faults": ["fault"],
        "settings": {"interpolatortype": "FDI", "nelements": 4000.0},
        "data_source": {"kind": "inline", "dataframe": {
            "columns": ["X", "Y", "Z", "val", "vx", "vy", "vz", "vector_type", "coord"],
            "data": rows}}}));
    r["model"]["bounding_box"]["origin"] = json!(scale([-10.0; 3]));
    r["model"]["bounding_box"]["maximum"] = json!(scale([10.0; 3]));
    r.to_string()
}

/// The fault translates its hanging wall, so the exact `t1` of the frame is y everywhere.
/// The start point of the frame is the centre of the box, on or near the fault.
#[test]
fn a_fault_at_the_start_point_does_not_turn_the_heading() {
    let mut failed = vec![];
    for k in [0.01, 1.0, 100.0] {
        for at in [0.0, 0.4, 3.0] {
            let model = build(&translated_frame(at, k));
            let points: Vec<P> = Case::PlanarFault
                .points(200, 8)
                .into_iter()
                .filter(|p| (p[0] - at).abs() > 1.0)
                .map(|p| p.map(|x| x * k))
                .collect();
            let t = model
                .evaluate_frame_direction("frame", 1, points.as_flattened())
                .expect("direction");
            let worst = t
                .iter()
                .map(|&t| angle(t, [0.0, 1.0, 0.0]))
                .fold(0.0, |a: f64, b| if b.is_nan() { b } else { a.max(b) });
            println!("fault at {at}, box x{k}: largest angle of t1 to y {worst}");
            if worst.is_nan() || worst >= 1.0 {
                failed.push((at, k, worst));
            }
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
}

/// A second translation fault `z = -3` abuts the first one near the centre of the box. Its
/// region edge is then at or near the start point, and `t1` of the frame stays y.
#[test]
fn a_region_edge_at_the_start_point_does_not_turn_the_heading() {
    let mut failed = vec![];
    for at in [0.0, 0.03, -0.03, 0.08, -0.08] {
        for side in [1, -1] {
            let mut r: Value = serde_json::from_str(&translated_frame(at, 1.0)).expect("JSON");
            let mut b = r["model"]["features"][0].clone();
            b["name"] = json!("b");
            b["settings"]["fault_center"] = json!([at + 4.0 * f64::from(side), 0.0, -3.0]);
            b["settings"]["fault_normal_vector"] = json!([0.0, 0.0, 1.0]);
            b["abuts"] = json!([{"fault": "fault", "side": side}]);
            for row in b["data_source"]["dataframe"]["data"]
                .as_array_mut()
                .expect("rows")
            {
                row[0] = row[2].clone();
                row[2] = json!(-3.0);
            }
            let features = r["model"]["features"].as_array_mut().expect("features");
            features[1]["faults"] = json!(["fault", "b"]);
            features.insert(1, b);
            r["model"]["history"] = json!([
                {"kind": "fault", "feature": "fault", "acts_on": []},
                {"kind": "fault", "feature": "b", "acts_on": []}
            ]);
            let model = build(&r.to_string());
            let snapshot = model.snapshot();
            let heading = snapshot.frame_directions.values().next().expect("a frame");
            let error = angle(heading.heading.axis, [0.0, 1.0, 0.0]);
            println!("fault at {at}, side {side}: angle of the axis to y {error}");
            if error.is_nan() || error >= 1.0 {
                failed.push((at, side, error));
            }
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
}
