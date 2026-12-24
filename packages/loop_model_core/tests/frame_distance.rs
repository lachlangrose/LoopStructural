//! Acceptance tests of the frame distance of spec 035 for faults and folds (plan D10).
//!
//! The displacement errors are distances between moved points: the points that the engine
//! moves and the points that the exact frame moves (`Case::displaced`).

#[path = "common/frames.rs"]
mod frames;

use std::sync::Arc;

use frames::{Case, DISPLACEMENT, Datum, Options, P, rate_cv, rates, rms};
use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::fault::{Fault, FaultChain, GridField, Side};
use loop_model_core::frame_direction::{Distance, FrameDirection};
use loop_model_core::mesh::field::{FieldEval, SupportField};
use loop_model_core::model::build::{Data, FeatureShell, Job, Reference, Table, Target};
use loop_model_core::model::restore_data::{restore_data, restore_on_one_side};
use loop_model_core::model::{Feature, ModelSnapshot};
use serde_json::{Value, json};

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

/// The recipe `text` with the old model.
fn scalar(text: &str) -> String {
    let mut recipe: Value = serde_json::from_str(text).expect("JSON");
    recipe["model"]["frame_model"] = "scalar".into();
    recipe.to_string()
}

/// Move `points` through the fault `fault` of `chain`.
fn moved(chain: &FaultChain, fault: usize, points: &[P]) -> Vec<P> {
    let sides = vec![Side::Free; chain.faults.len()];
    let restored = vec![false; chain.faults.len()];
    points
        .iter()
        .map(|&p| chain.apply(fault, p, false, &sides, &restored))
        .collect()
}

fn distance(a: P, b: P) -> f64 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt()
}

fn distances(a: &[P], b: &[P]) -> Vec<f64> {
    assert_eq!(a.len(), b.len());
    a.iter().zip(b).map(|(&a, &b)| distance(a, b)).collect()
}

fn largest(values: &[f64]) -> f64 {
    // `max` would ignore a NaN.
    assert!(
        values.iter().all(|v| v.is_finite()),
        "a value is not finite"
    );
    values.iter().copied().fold(0.0, f64::max)
}

/// Make sure that the fault `fault` of `model` uses the new model.
#[track_caller]
fn assert_new_model(model: &Model, fault: usize) {
    assert!(
        model.snapshot().chain.faults[fault].direction.is_some(),
        "the fault has no frame direction"
    );
}

/// The points of the investigation report: a grid of step 1 in `[-8, 8]^3`, not near the fault.
fn report_points(case: Case) -> Vec<P> {
    let axis = || (-8..=8).map(f64::from);
    axis()
        .flat_map(|x| axis().flat_map(move |y| axis().map(move |z| [x, y, z])))
        .filter(|&p| case.f0(p).abs() >= 0.5)
        .collect()
}

#[test]
fn curved_fault_default() {
    let case = Case::CurvedFault;
    let text = case.recipe(&Options::default());
    let points = report_points(case);
    let exact: Vec<P> = points.iter().map(|&p| case.displaced(p)).collect();
    let error = |model: &Model| {
        let chain = &model.snapshot().chain;
        rms(&distances(&moved(chain, 0, &points), &exact))
    };
    let new = build(&text);
    let (new_error, old_error) = (error(&new), error(&build(&scalar(&text))));
    println!("curved fault, rms of the moved points: new {new_error}, old {old_error}");
    assert_new_model(&new, 0);
    assert!(new_error <= 0.4, "rms {new_error} (old model {old_error})");
}

/// Put the exact `f0` of `case` on the nodes of the support, and build the distance jobs
/// `job1` and `job2` of `model` with it as the reference. The result is the snapshot that
/// has only `f0`, the built snapshot with the coordinates 0, 1 and 2 in the slots 0, 1 and
/// 2, and `f0`.
fn with_true_f0(
    case: Case,
    model: &Model,
    job1: Job,
    job2: Job,
) -> (ModelSnapshot, ModelSnapshot, SupportField) {
    // The exact f0, in the stored unit, at the nodes of the support.
    let (grid, frame) = (job1.grid, job1.frame);
    let values: Vec<f64> = (0..grid.n_nodes())
        .map(|m| {
            let (i, j, k) = grid.node_ijk(m);
            let ijk = [i, j, k];
            let p = std::array::from_fn(|a| grid.origin[a] + grid.step_vector[a] * ijk[a] as f64);
            case.f0(frame.map_or(p, |t| t.to_world(p))) / case.lengths()[0]
        })
        .collect();
    let f0 = SupportField::Grid(GridField {
        grid,
        frame,
        data: values.into(),
    });

    // The distance jobs of the engine, with the exact f0 as the reference.
    let as_feature = |mut job: Job, slot: usize| {
        let d = job.distance.take().expect("a distance job");
        job.distance = Some(Distance {
            reference: Reference::Feature(0),
            ..d
        });
        job.target = Target::Feature(slot);
        job.feature = Some(FeatureShell {
            order: vec![],
            regions: vec![],
        });
        job
    };
    let mut base: ModelSnapshot = model.snapshot().clone();
    base.features = vec![Some(Arc::new(Feature {
        name: "f0".to_string(),
        field: f0.clone(),
        order: vec![],
        regions: vec![],
    }))];
    let (built, _) = base
        .build_features(
            vec![as_feature(job1, 1), as_feature(job2, 2)],
            vec![],
            1,
            Arc::new(StandardFactory),
        )
        .expect("build the distances");
    (base, built, f0)
}

#[test]
fn curved_fault_true_f0() {
    let case = Case::CurvedFault;
    let model = Model::from_recipe_str(
        &case.recipe(&Options::default()),
        true,
        None,
        Arc::new(StandardFactory),
        LoadOptions::default(),
    )
    .expect("model");
    let instructions = model.fault_instructions("fault").expect("instructions");

    let [_, job1, job2] = instructions.jobs;
    let heading = job1.distance.as_ref().expect("a distance job").heading;
    let (base, built, f0) = with_true_f0(case, &model, job1, job2);
    let member = |slot: usize| built.features[slot].as_ref().expect("built").field.clone();

    let shell = instructions.shell;
    let direction = FrameDirection::new(heading, &f0);
    let fault = Fault {
        frame: [f0, member(1), member(2)],
        cutters: shell.cutters,
        regions: shell.regions,
        profile: shell.profile,
        displacement: shell.displacement,
        steps: shell.steps,
        direction: Some(direction),
    };
    let chain = FaultChain {
        faults: vec![Arc::new(fault)],
        block: base.chain.block.clone(),
    };

    let points = report_points(case);
    let exact: Vec<P> = points.iter().map(|&p| case.displaced(p)).collect();
    let error = rms(&distances(&moved(&chain, 0, &points), &exact));
    println!("curved fault with the true f0, rms of the moved points: {error}");
    assert!(error <= 0.01, "rms {error}");
}

#[test]
fn planar_fault_equals_the_old_model() {
    let case = Case::PlanarFault;
    let points = case.points(500, 7);
    let exact: Vec<P> = points.iter().map(|&p| case.displaced(p)).collect();
    for (method, nelements) in [("FDI", 4000.0), ("PLI", 500.0), ("P2", 500.0)] {
        let text = case.recipe(&Options {
            method,
            nelements,
            ..Options::default()
        });
        let (new, old) = (build(&text), build(&scalar(&text)));
        assert_new_model(&new, 0);
        let a = moved(&new.snapshot().chain, 0, &points);
        let b = moved(&old.snapshot().chain, 0, &points);
        let difference = largest(&distances(&a, &b));
        let (new_error, old_error) = (rms(&distances(&a, &exact)), rms(&distances(&b, &exact)));
        println!(
            "planar fault {method}: difference {difference}, rms new {new_error}, \
             rms old {old_error}"
        );
        assert!(
            new_error <= old_error + 1e-6,
            "{method}: rms {new_error} (old model {old_error})"
        );
        // With P2 the new model is nearer to the exact points than the old model (SC-004).
        if method != "P2" {
            assert!(difference <= 1e-6, "{method}: difference {difference}");
        }
    }
}

/// The recipe `text` with all lengths multiplied by `k`.
fn scaled(text: &str, k: f64) -> String {
    fn times(value: &mut Value, k: f64) {
        match value {
            Value::Array(a) => a.iter_mut().for_each(|v| times(v, k)),
            v => *v = json!(v.as_f64().expect("a number") * k),
        }
    }
    let mut recipe: Value = serde_json::from_str(text).expect("JSON");
    let model = &mut recipe["model"];
    times(&mut model["bounding_box"]["origin"], k);
    times(&mut model["bounding_box"]["maximum"], k);
    let feature = &mut model["features"][0];
    times(&mut feature["displacement"], k);
    for key in [
        "fault_center",
        "minor_axis",
        "major_axis",
        "intermediate_axis",
    ] {
        times(&mut feature["settings"][key], k);
    }
    let rows = feature["data_source"]["dataframe"]["data"].as_array_mut();
    for row in rows.expect("rows") {
        for column in 0..3 {
            times(&mut row[column], k);
        }
    }
    recipe.to_string()
}

#[test]
fn length_unit_does_not_change_the_result() {
    // The fault box is a cube with a whole number of cells. With the factor 1000, the rounding
    // of `fault_support` (as in Python) gives 17 nodes and not 16, also in the old model.
    const K: f64 = 0.001;
    let case = Case::CurvedFault;
    let text = case.recipe(&Options::default());
    let points = case.points(500, 7);
    let large: Vec<P> = points.iter().map(|p| p.map(|c| c * K)).collect();
    let (one, thousand) = (build(&text), build(&scaled(&text, K)));
    assert_new_model(&one, 0);
    assert_new_model(&thousand, 0);
    let a = moved(&one.snapshot().chain, 0, &points);
    let b: Vec<P> = moved(&thousand.snapshot().chain, 0, &large)
        .iter()
        .map(|p| p.map(|c| c / K))
        .collect();
    // The solvers are iterative, so the limit is a small part of the displacement.
    let difference = largest(&distances(&a, &b));
    println!("length unit 1 and {K}: difference {difference}");
    assert!(difference <= 1e-3 * DISPLACEMENT, "difference {difference}");
}

/// The strike-slip planar fault `fault` that the younger fault `young` (plane `z = 4`,
/// slip `+y`) displaces. The displacement of `young` changes with `z` at the centre of `fault`,
/// so it turns the slip of `fault`.
fn cut_fault_recipe(slip: P) -> String {
    let text = Case::PlanarFault.recipe(&Options::default());
    let mut recipe: Value = serde_json::from_str(&text).expect("JSON");
    let model = &mut recipe["model"];
    let mut old = model["features"][0].clone();
    old["settings"]["fault_slip_vector"] = json!([0.0, 1.0, 0.0]);
    let mut young = old.clone();
    old["settings"]["fault_slip_vector"] = json!(slip);
    old["faults"] = json!(["young"]);
    young["name"] = "young".into();
    young["settings"]["fault_center"] = json!([0.0, 0.0, 4.0]);
    young["settings"]["fault_normal_vector"] = json!([0.0, 0.0, 1.0]);
    young["settings"]["minor_axis"] = json!(16.0);
    young["settings"]["major_axis"] = json!(40.0);
    young["settings"]["intermediate_axis"] = json!(40.0);
    let rows = young["data_source"]["dataframe"]["data"].as_array_mut();
    for row in rows.expect("rows") {
        // The points (0, y, a) of the plane x = 0 go to (a, y, 4) on the plane z = 4.
        row[0] = row[2].clone();
        row[2] = json!(4.0);
    }
    model["features"] = json!([old, young]);
    model["history"] = json!([
        {"kind": "fault", "feature": "fault", "acts_on": []},
        {"kind": "fault", "feature": "young", "acts_on": []},
    ]);
    recipe.to_string()
}

/// The angle in degrees between the unit vector `a` and the vector `b`.
fn angle(a: P, b: P) -> f64 {
    let dot: f64 = (0..3).map(|k| a[k] * b[k]).sum();
    let length = distance(b, [0.0; 3]);
    (dot / length).clamp(-1.0, 1.0).acos().to_degrees()
}

#[test]
fn cut_fault_uses_the_restored_heading() {
    assert_restored_heading([0.0, 1.0, 0.0]);
    // An oblique slip: the restored axis with the pitch of the data is not sufficient.
    let k = std::f64::consts::FRAC_1_SQRT_2;
    assert_restored_heading([0.0, k, -k]);
}

/// Make sure that `t1` of the cut fault with the slip `slip` is the restored slip.
fn assert_restored_heading(slip: P) {
    let model = build(&cut_fault_recipe(slip));
    let chain = &model.snapshot().chain;
    let index = chain
        .faults
        .iter()
        .position(|f| !f.cutters.is_empty())
        .expect("a cut fault");
    assert_new_model(&model, index);
    let fault = &chain.faults[index];

    // Restore the centre and the slip of the data, as the engine restores a data row.
    let instructions = model.fault_instructions("fault").expect("instructions");
    let job = &instructions.jobs[1];
    let local_slip = job.frame.map_or(slip, |t| t.vector_to_local(slip));
    let centre = job.frame.map_or([0.0; 3], |t| t.to_local([0.0; 3]));
    let data = Data {
        normal: Table {
            cols: 7,
            values: [&centre[..], &local_slip[..], &[1.0]].concat(),
        },
        ..Data::default()
    };
    let restored = restore_data(chain, &job.frame, &job.order, &job.vector_order, &data, 1);
    let row = &restored.normal.values;
    let centre = [row[0], row[1], row[2]];
    let centre = job.frame.map_or(centre, |t| t.to_world(centre));
    let expected = [row[3], row[4], row[5]];
    let expected = job.frame.map_or(expected, |t| t.vector_to_world(expected));

    // The test has a value only if the restore turns the slip.
    let turn = angle(slip, expected);
    assert!(
        turn > 3.0,
        "the young fault turns the slip by {turn} degrees"
    );

    let t1 = fault
        .direction
        .expect("a frame direction")
        .direction(1, fault.frame[0].gradient(centre));
    let error = angle(t1, expected);
    println!("cut fault: the slip turns {turn} degrees, t1 differs by {error} degrees");
    assert!(error <= 1.0, "t1 {t1:?}, restored slip {expected:?}");
}

/// The cells of the support of a fold test. With the default 4000, the interpolation of the
/// exact `T1` of the similar fold already has a CV above 0.05.
const FOLD_NELEMENTS: f64 = 30000.0;

/// The number of start points of the streamlines of a fold test.
const STARTS: usize = 200;

/// The coefficient of variation and the mean of `dT/ds` for the coordinate `coordinate` of
/// the fold frame.
fn fold_rate_of(
    model: &Model,
    case: Case,
    coordinate: usize,
    t: impl Fn(P) -> P,
    core: f64,
) -> (f64, f64) {
    let value = |p: P| {
        model
            .evaluate_fold_frame("frame", coordinate, &p)
            .expect("values")[0]
    };
    fold_rate(case, value, t, core)
}

/// The coefficient of variation and the mean of `dT/ds` for the coordinate `value` of a
/// fold frame, on the streamlines of the exact direction `t`. A streamline stops where it
/// leaves `eval_bounds` or comes nearer than `core` to the fold axis of `case`.
fn fold_rate(
    case: Case,
    coordinate: impl Fn(P) -> f64,
    t: impl Fn(P) -> P,
    core: f64,
) -> (f64, f64) {
    let (lo, hi) = case.eval_bounds();
    let inside = |p: P| {
        (0..3).all(|k| p[k] >= lo[k] && p[k] <= hi[k]) && (core == 0.0 || case.f0(p) >= core)
    };
    let value = |p: P| if inside(p) { coordinate(p) } else { f64::NAN };
    let mut starts = case.points(STARTS, 3);
    starts.retain(|&p| inside(p));
    let r = rates(&t, value, &starts, 0.1);
    assert!(r.len() > 500, "only {} rates", r.len());
    let mean = r.iter().sum::<f64>() / r.len() as f64;
    (rate_cv(t, value, &starts, 0.1), mean)
}

/// Make sure that the fold frame of `model` uses the new model.
#[track_caller]
fn assert_new_fold_model(model: &Model) {
    assert!(
        !model.snapshot().frame_directions.is_empty(),
        "the fold frame has no frame direction"
    );
}

/// The radius of the core of the concentric fold that a test does not use: 2 cells.
fn core_radius(model: &Model, case: Case) -> f64 {
    if case != Case::ConcentricFold {
        return 0.0;
    }
    let jobs = model.fold_instructions("frame").expect("instructions").jobs;
    2.0 * jobs[1].grid.step_vector.into_iter().fold(0.0, f64::max)
}

#[test]
fn fold_rates() {
    let mut failed = Vec::new();
    for case in [Case::SimilarFold, Case::ConcentricFold] {
        let values = case.values(12, 1);
        // The old model for comparison, one seed only: the test must stay short.
        let mut old_cv = None;
        for seed in 1..=3 {
            let text = case.recipe(&Options {
                noise: Some(seed),
                values: &values,
                nelements: FOLD_NELEMENTS,
                ..Options::default()
            });
            let new = build(&text);
            let core = core_radius(&new, case);
            let rate = |model: &Model| fold_rate_of(model, case, 1, |p| case.t(p), core);
            let old = *old_cv.get_or_insert_with(|| rate(&build(&scalar(&text))).0);
            let (new_cv, mean) = rate(&new);
            println!(
                "{case:?}, seed {seed}: dT1/ds has the mean {mean} and the CV {new_cv}, \
                 CV of the old model (seed 1) {old}"
            );
            if (mean - 1.0).abs() > 0.05 || mean.is_nan() {
                failed.push(format!("{case:?} seed {seed}: mean rate {mean}"));
            }
            if new_cv > 0.07 || new_cv.is_nan() {
                failed.push(format!(
                    "{case:?} seed {seed}: CV {new_cv} (old model {old})"
                ));
            }
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// As `fold_rates`, but with the exact `f0`: the error of the distance alone.
#[test]
fn fold_rates_true_f0() {
    let mut failed = Vec::new();
    for case in [Case::SimilarFold, Case::ConcentricFold] {
        let values = case.values(12, 1);
        for seed in 1..=3 {
            let model = Model::from_recipe_str(
                &case.recipe(&Options {
                    noise: Some(seed),
                    values: &values,
                    nelements: FOLD_NELEMENTS,
                    ..Options::default()
                }),
                true,
                None,
                Arc::new(StandardFactory),
                LoadOptions::default(),
            )
            .expect("model");
            let core = core_radius(&model, case);
            let jobs = model.fold_instructions("frame").expect("instructions").jobs;
            let Ok([_, job1, job2]) = <[Job; 3]>::try_from(jobs) else {
                panic!("a fold frame has 3 jobs");
            };
            let (_, built, _) = with_true_f0(case, &model, job1, job2);
            let t1 = &built.features[1].as_ref().expect("built").field;
            let (cv, mean) = fold_rate(case, |p| t1.value(p), |p| case.t(p), core);
            println!("{case:?}, seed {seed}, exact f0: dT1/ds has the mean {mean} and the CV {cv}");
            if (mean - 1.0).abs() > 0.05 || mean.is_nan() {
                failed.push(format!("{case:?} seed {seed}: mean rate {mean}"));
            }
            if cv > 0.055 || cv.is_nan() {
                failed.push(format!("{case:?} seed {seed}: CV {cv}"));
            }
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

#[test]
fn t2_distance_without_data() {
    for case in [Case::SimilarFold, Case::ConcentricFold] {
        // Values of coordinate 1 only.
        let values = case.values(12, 1);
        let model = build(&case.recipe(&Options {
            values: &values,
            nelements: FOLD_NELEMENTS,
            ..Options::default()
        }));

        let jobs = model.fold_instructions("frame").expect("instructions").jobs;
        let (grid, frame) = (jobs[2].grid, jobs[2].frame);
        let nodes: Vec<f64> = (0..grid.n_nodes())
            .flat_map(|m| {
                let (i, j, k) = grid.node_ijk(m);
                let ijk = [i, j, k];
                let p =
                    std::array::from_fn(|a| grid.origin[a] + grid.step_vector[a] * ijk[a] as f64);
                frame.map_or(p, |t| t.to_world(p))
            })
            .collect();
        let t2 = model
            .evaluate_fold_frame("frame", 2, &nodes)
            .expect("values");
        let not_finite = t2.iter().filter(|v| !v.is_finite()).count();
        assert_eq!(not_finite, 0, "{case:?}: nodes with no T2 of {}", t2.len());

        let core = core_radius(&model, case);
        let (cv, mean) = fold_rate_of(&model, case, 2, |p| case.t2(p), core);
        println!("{case:?}: dT2/ds has the mean {mean} and the CV {cv}");
        assert_new_fold_model(&model);
        assert!((mean - 1.0).abs() <= 0.05, "{case:?}: mean rate {mean}");
        assert!(cv <= 0.05, "{case:?}: CV {cv}");
    }
}

/// Value data on a constant `t` give the rate 1 along `t`.
#[test]
fn constant_direction_has_rate_one() {
    let case = Case::PlanarFault;
    let points = case.points(100, 7);
    for (method, nelements) in [("FDI", 4000.0), ("PLI", 500.0), ("P2", 500.0)] {
        let values = case.values(12, 1);
        let model = build(&case.recipe(&Options {
            method,
            nelements,
            values: &values,
            ..Options::default()
        }));
        assert_new_model(&model, 0);
        // `t1 = -z` and `t2 = n0 x t1 = y`.
        for (coordinate, exact) in [(1, [0.0, 0.0, -1.0]), (2, [0.0, 1.0, 0.0])] {
            let t = model
                .evaluate_frame_direction("fault", coordinate, points.as_flattened())
                .expect("directions");
            let g = model
                .evaluate_frame_gradient("fault", coordinate, points.as_flattened())
                .expect("gradients");
            assert_eq!((t.len(), g.len()), (points.len(), points.len()));
            // A fault stores `T / L` (OP1), so the rate in model units is `L t . grad`.
            let length = case.lengths()[coordinate];
            let errors: Vec<f64> = t
                .iter()
                .zip(&g)
                .map(|(t, g)| (length * (0..3).map(|k| t[k] * g[k]).sum::<f64>() - 1.0).abs())
                .collect();
            let error = largest(&errors);
            let turn = largest(&t.iter().map(|&t| angle(exact, t)).collect::<Vec<_>>());
            println!(
                "{method}, coordinate {coordinate}: the rate differs from 1 by {error}, \
                 t differs by {turn} degrees"
            );
            assert!(turn <= 0.1, "{method} {coordinate}: angle {turn}");
            assert!(error <= 1e-3, "{method} {coordinate}: rate error {error}");
        }
    }
}

/// Points of the plane through `centre` with the normal `normal`, inside `eval_bounds`.
fn plane_points(case: Case, centre: P, normal: P) -> Vec<P> {
    let length = distance(normal, [0.0; 3]);
    let n = normal.map(|c| c / length);
    let (lo, hi) = case.eval_bounds();
    let mut points: Vec<P> = case
        .points(2000, 11)
        .iter()
        .map(|p| {
            let d: f64 = (0..3).map(|k| (p[k] - centre[k]) * n[k]).sum();
            std::array::from_fn(|k| p[k] - d * n[k])
        })
        .collect();
    points.retain(|p| (0..3).all(|k| p[k] >= lo[k] && p[k] <= hi[k]));
    assert!(points.len() > 300, "only {} points", points.len());
    points
}

/// The errors of a coordinate on its start surface, as parts of its range in `eval_bounds`:
/// the value at `centre` and the rms on the plane.
fn on_start_surface(
    case: Case,
    value: impl Fn(&[P]) -> Vec<f64>,
    centre: P,
    normal: P,
) -> (f64, f64) {
    let inside = value(&case.points(2000, 7));
    let plane = value(&plane_points(case, centre, normal));
    // A NaN value is a point outside the support.
    assert!(
        inside.iter().chain(&plane).all(|v| v.is_finite()),
        "a value is not finite"
    );
    let range = inside.iter().copied().fold(f64::NEG_INFINITY, f64::max)
        - inside.iter().copied().fold(f64::INFINITY, f64::min);
    assert!(range > 0.0, "the range is {range}");
    (value(&[centre])[0].abs() / range, rms(&plane) / range)
}

#[test]
fn start_surface_of_a_fault() {
    let case = Case::CurvedFault;
    let text = case.recipe(&Options::default());
    let (new, old) = (build(&text), build(&scalar(&text)));
    let values = |model: &Model, coordinate: usize, points: &[P]| {
        model
            .evaluate_fault_frame("fault", coordinate, points.as_flattened())
            .expect("values")
    };
    // The plane normal to the slip of the recipe through the fault centre.
    let recipe: Value = serde_json::from_str(&text).expect("JSON");
    let slip = &recipe["model"]["features"][0]["settings"]["fault_slip_vector"];
    let slip: P = std::array::from_fn(|k| slip[k].as_f64().expect("a number"));
    let errors = |model: &Model| on_start_surface(case, |p| values(model, 1, p), [0.0; 3], slip);
    let ((centre, plane), (old_centre, old_plane)) = (errors(&new), errors(&old));
    println!(
        "start surface of a fault, parts of the range: new centre {centre:e}, plane {plane:e}; \
         old centre {old_centre:e}, plane {old_plane:e}"
    );
    assert_new_model(&new, 0);
    assert!(
        centre <= 1e-6,
        "centre {centre:e} (old model {old_centre:e})"
    );
    assert!(
        plane <= 0.01,
        "plane rms {plane:e} (old model {old_plane:e})"
    );

    // Coordinate 0 does not change.
    let points = case.points(500, 7);
    let bits = |model| -> Vec<u64> {
        values(model, 0, &points)
            .iter()
            .map(|v| v.to_bits())
            .collect()
    };
    assert_eq!(bits(&new), bits(&old), "coordinate 0 changed");
}

/// A fold frame with `f0 = z` and the axis `x`.
fn planar_fold_recipe(values: &[Datum], start_surface: Option<(P, P)>) -> String {
    let text = Case::SimilarFold.recipe(&Options {
        values,
        ..Options::default()
    });
    let mut recipe: Value = serde_json::from_str(&text).expect("JSON");
    let feature = &mut recipe["model"]["features"][0];
    if let Some((point, normal)) = start_surface {
        feature["settings"]["start_surface"] = json!({"point": point, "normal": normal});
    }
    let rows = feature["data_source"]["dataframe"]["data"].as_array_mut();
    for row in rows.expect("rows") {
        let vector = match row[7].as_str() {
            Some("gradient") => {
                row[3] = row[2].clone();
                [0.0, 0.0, 1.0]
            }
            Some(_) => [1.0, 0.0, 0.0],
            None => continue,
        };
        for k in 0..3 {
            row[4 + k] = json!(vector[k]);
        }
    }
    recipe.to_string()
}

#[test]
fn start_surface_of_a_fold() {
    let case = Case::SimilarFold;
    // The centre of the model box.
    let middle = [6.0, 1.0, 0.0];
    // Value data with an origin that is 5 units from the default start surface (plan OP3).
    let shifted: Vec<Datum> = case
        .points(12, 1)
        .into_iter()
        .map(|point| Datum {
            point,
            coordinate: 1,
            value: point[0] - middle[0] + 5.0,
        })
        .collect();
    let (point, normal) = ([4.0, 1.0, 0.0], [1.0, 1.0, 0.0]);
    let mut failed = Vec::new();
    for (name, text, centre, normal) in [
        (
            "default",
            planar_fold_recipe(&[], None),
            middle,
            [1.0, 0.0, 0.0],
        ),
        (
            "default with shifted values",
            planar_fold_recipe(&shifted, None),
            middle,
            [1.0, 0.0, 0.0],
        ),
        (
            "recipe",
            planar_fold_recipe(&[], Some((point, normal))),
            point,
            normal,
        ),
    ] {
        let new = build(&text);
        // The old model does not permit the `start_surface` key.
        let mut old: Value = serde_json::from_str(&scalar(&text)).expect("JSON");
        let settings = old["model"]["features"][0]["settings"].as_object_mut();
        settings.expect("settings").remove("start_surface");
        let old = build(&old.to_string());
        let errors = |model: &Model| {
            let values = |p: &[P]| {
                model
                    .evaluate_fold_frame("frame", 1, p.as_flattened())
                    .expect("values")
            };
            on_start_surface(case, values, centre, normal)
        };
        let ((at_centre, plane), (old_centre, old_plane)) = (errors(&new), errors(&old));
        println!(
            "start surface of a fold, {name}, parts of the range: new centre {at_centre:e}, \
             plane {plane:e}; old centre {old_centre:e}, plane {old_plane:e}"
        );
        if new.snapshot().frame_directions.is_empty() {
            failed.push(format!("{name}: the fold frame has no frame direction"));
        }
        for (what, error, old) in [
            ("centre", at_centre, old_centre),
            ("plane", plane, old_plane),
        ] {
            if error > 1e-6 || error.is_nan() {
                failed.push(format!("{name}: {what} {error:e} (old model {old:e})"));
            }
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// The fault `x = 0` with the slip y, cut by the younger fault `z = at`, which translates the
/// side `z > at` by 3 along y. The exact slip of the older fault stays along y.
fn cut_at_the_centre_recipe(at: f64) -> String {
    let text = Case::PlanarFault.recipe(&Options::default());
    let mut recipe: Value = serde_json::from_str(&text).expect("JSON");
    let mut old = recipe["model"]["features"][0].clone();
    old["settings"]["fault_slip_vector"] = json!([0.0, 1.0, 0.0]);
    let mut young = old.clone();
    old["faults"] = json!(["young"]);
    young["name"] = "young".into();
    young["settings"]["fault_center"] = json!([0.0, 0.0, at]);
    young["settings"]["fault_normal_vector"] = json!([0.0, 0.0, 1.0]);
    young["profile"] = json!({"type": "displacement", "scale": 1.0,
        "gx": {"type": "composite", "positive": {"type": "ones"}, "negative": {"type": "zeros"}},
        "gy": {"type": "ones"}, "gz": {"type": "ones"}});
    for row in young["data_source"]["dataframe"]["data"]
        .as_array_mut()
        .expect("rows")
    {
        row[0] = row[2].clone();
        row[2] = json!(at);
    }
    recipe["model"]["features"] = json!([old, young]);
    recipe["model"]["history"] = json!([
        {"kind": "fault", "feature": "fault", "acts_on": []},
        {"kind": "fault", "feature": "young", "acts_on": []}
    ]);
    recipe.to_string()
}

#[test]
fn a_cut_at_the_start_point_does_not_turn_the_slip() {
    let mut failed = vec![];
    for at in [0.0, 0.4] {
        let model = build(&cut_at_the_centre_recipe(at));
        let chain = &model.snapshot().chain;
        let cut = chain
            .faults
            .iter()
            .position(|f| !f.cutters.is_empty())
            .expect("a cut fault");
        let points: Vec<P> = Case::PlanarFault
            .points(200, 8)
            .into_iter()
            .filter(|p| (p[2] - at).abs() > 1.0)
            .collect();
        let slip = model
            .evaluate_frame_direction("fault", 1, points.as_flattened())
            .expect("direction");
        let slip: Vec<f64> = slip.iter().map(|&t| angle(t, [0.0, 1.0, 0.0])).collect();
        // The fault moves its points along y or against y.
        let movement: Vec<f64> = moved(chain, cut, &points)
            .iter()
            .zip(&points)
            .map(|(&q, &p)| {
                let length = distance(q, p);
                angle(
                    std::array::from_fn(|k| (q[k] - p[k]) / length),
                    [0.0, 1.0, 0.0],
                )
            })
            .map(|a| a.min(180.0 - a))
            .collect();
        println!(
            "{} {} {}",
            points.len(),
            slip.iter().filter(|x| x.is_nan()).count(),
            movement.iter().filter(|x| x.is_nan()).count()
        );
        let (slip, movement) = (largest(&slip), largest(&movement));
        println!("cutter at {at}: largest angle to y, slip {slip}, movement {movement}");
        if slip >= 1.0 || movement >= 1.0 {
            failed.push((at, slip, movement));
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
}

/// A cutter with no displacement does not change the geometry. So a curved fault that it cuts
/// turns the vectors as the fault without the cutter does.
#[test]
fn a_restored_cutter_does_not_change_the_turned_vectors() {
    let model = build(&Case::CurvedFault.recipe(&Options::default()));
    let plain = model.snapshot().chain.clone();
    let mut cut = plain.clone();
    let mut cutter = (*cut.faults[0]).clone();
    cutter.displacement = 0.0;
    cut.faults.push(Arc::new(cutter));
    Arc::make_mut(&mut cut.faults[0]).cutters = vec![1];
    let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    let errors: Vec<f64> = Case::CurvedFault
        .points(400, 5)
        .into_iter()
        .filter(|p| p.iter().all(|x| x.abs() < 7.0))
        .flat_map(|p| {
            let (_, a) = restore_on_one_side(&cut, &[1, 0], &[1, 0], p, axes, 0.125);
            let (_, b) = restore_on_one_side(&plain, &[0], &[0], p, axes, 0.125);
            [0, 1, 2].map(|k| {
                let length = distance(a[k], [0.0; 3]);
                angle(a[k].map(|x| x / length), b[k])
            })
        })
        .collect();
    let worst = largest(&errors);
    println!("largest angle between the cut and the plain fault {worst}");
    assert!(worst < 1.0, "{worst}");
}
