//! Acceptance tests of the frame distance of spec 035 for faults and folds (plan D10).
//!
//! The displacement errors are distances between moved points: the points that the engine
//! moves and the points that the exact frame moves (`Case::displaced`).

#[path = "common/frames.rs"]
mod frames;

use std::sync::Arc;

use frames::{Case, DISPLACEMENT, Options, P, rate_cv, rates, rms};
use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::fault::{Fault, FaultChain, GridField, Side};
use loop_model_core::frame_direction::{Distance, FrameDirection};
use loop_model_core::mesh::field::{FieldEval, SupportField};
use loop_model_core::model::build::{Data, FeatureShell, Job, Reference, Table, Target};
use loop_model_core::model::restore_data::restore_data;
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

    // The exact f0, in the stored unit, at the nodes of the support.
    let [_, job1, job2] = instructions.jobs;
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
    let heading = job1.distance.as_ref().expect("a distance job").heading;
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
        println!(
            "planar fault {method}: difference {difference}, rms new {}, rms old {}",
            rms(&distances(&a, &exact)),
            rms(&distances(&b, &exact))
        );
        assert!(difference <= 1e-6, "{method}: difference {difference}");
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
    const K: f64 = 1000.0;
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
/// exact `T1` of the similar fold already has a CV above the limit of 0.05.
const FOLD_NELEMENTS: f64 = 30000.0;

/// The number of start points of the streamlines of a fold test.
const STARTS: usize = 200;

/// The coefficient of variation and the mean of `dT/ds` for the coordinate `coordinate` of
/// the fold frame, on the streamlines of the exact direction `t`. A streamline stops where it
/// leaves `eval_bounds` or comes nearer than `core` to the fold axis of `case`.
fn fold_rate(
    model: &Model,
    case: Case,
    coordinate: usize,
    t: impl Fn(P) -> P,
    core: f64,
) -> (f64, f64) {
    let (lo, hi) = case.eval_bounds();
    let inside = |p: P| {
        (0..3).all(|k| p[k] >= lo[k] && p[k] <= hi[k]) && (core == 0.0 || case.f0(p) >= core)
    };
    let value = |p: P| {
        if !inside(p) {
            return f64::NAN;
        }
        model
            .evaluate_fold_frame("frame", coordinate, &p)
            .expect("values")[0]
    };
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
            let rate = |model: &Model| fold_rate(model, case, 1, |p| case.t(p), core);
            let old = *old_cv.get_or_insert_with(|| rate(&build(&scalar(&text))).0);
            let (new_cv, mean) = rate(&new);
            println!(
                "{case:?}, seed {seed}: dT1/ds has the mean {mean} and the CV {new_cv}, \
                 CV of the old model (seed 1) {old}"
            );
            if (mean - 1.0).abs() > 0.05 || mean.is_nan() {
                failed.push(format!("{case:?} seed {seed}: mean rate {mean}"));
            }
            if new_cv > 0.05 || new_cv.is_nan() {
                failed.push(format!(
                    "{case:?} seed {seed}: CV {new_cv} (old model {old})"
                ));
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
        let (cv, mean) = fold_rate(&model, case, 2, |p| case.t2(p), core);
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
