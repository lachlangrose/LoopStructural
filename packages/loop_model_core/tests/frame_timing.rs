//! Timing test of the frame check and the build of spec 035 (SC-007, SC-008).
//!
//! The test is `#[ignore]`. Run it when the computer has no other work:
//! `cargo test --release --test frame_timing -- --ignored --nocapture`.
//! `FRAME_TIMES_RUNS` sets the number of runs. The default is 5.

#![cfg(feature = "recipe")]

#[path = "common/frames.rs"]
mod frames;

use std::sync::Arc;
use std::time::Instant;

use frames::{Case, Options, P};
use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{LoadOptions, Model, UpdateReport};
use loop_model_core::frame_check::{DatumCheck, NodeFlag, flag_nodes, trace_data};
use loop_model_core::frame_direction::distance_rows;
use loop_model_core::mesh::field::FieldEval;
use loop_model_core::model::build::Job;
use serde_json::Value;

/// The cell count that gives a distance grid of 57 x 57 x 57 = 185 193 nodes.
const NELEMENTS: f64 = 185_193.0;

/// The data checks and the node flags of one coordinate.
type Checked = (Vec<DatumCheck>, Vec<NodeFlag>);

/// Load a model of `text`. It is not built.
fn load(text: &str) -> Model {
    Model::from_recipe_str(
        text,
        true,
        None,
        Arc::new(StandardFactory),
        LoadOptions::default(),
    )
    .expect("model")
}

/// The recipe `text` with the old model.
fn scalar(text: &str) -> String {
    let mut recipe: Value = serde_json::from_str(text).expect("JSON");
    recipe["model"]["frame_model"] = "scalar".into();
    recipe.to_string()
}

/// Build the model of `text`. The time is the time of the build only, not of the load.
fn build(text: &str) -> (f64, Model, UpdateReport) {
    let mut model = load(text);
    let start = Instant::now();
    let report = model.update().expect("update");
    (start.elapsed().as_secs_f64(), model, report)
}

/// The frame check of the coordinates 1 and 2, as `prepare_distance` of the build does it for
/// a fault (no offset fit, thus one trace). `jobs` are the fault jobs. `model` is built.
fn check(model: &Model, jobs: &[Job]) -> (f64, Vec<Checked>) {
    let snapshot = model.snapshot();
    let f0 = &snapshot.chain.faults[0].frame[0];
    // The start surface and the direction. They are not part of the check, thus not timed.
    let inputs: Vec<_> = jobs
        .iter()
        .map(|job| {
            // No frame and no younger fault: the job data are the data that the build uses.
            assert!(job.frame.is_none() && job.order.is_empty());
            let d = job.distance.as_ref().expect("a distance job");
            assert!(!d.fit_offset);
            let rows = distance_rows(snapshot, job, d, f0, LoadOptions::default().threads)
                .expect("distance rows");
            let values = &job.data.value;
            let values: Vec<[f64; 4]> = values
                .values
                .chunks_exact(values.cols.max(1))
                .map(|r| [r[0], r[1], r[2], r[3]])
                .collect();
            (d, rows, values)
        })
        .collect();
    let run = || {
        let start = Instant::now();
        let out: Vec<_> = inputs
            .iter()
            .map(|(d, rows, values)| {
                let t = |p: P| rows.direction.direction(d.coordinate, f0.gradient(p));
                let (point, normal) = (rows.start_point, rows.start_normal);
                let data = trace_data(&d.grid, &t, point, normal, values, d.rate);
                (data, flag_nodes(&d.grid, &t, point, normal))
            })
            .collect();
        (start.elapsed().as_secs_f64(), out)
    };
    // The build runs the check in the pool of the model, so use a pool of the same size.
    #[cfg(feature = "parallel")]
    return loop_model_core::fault::pool::PoolSet::new()
        .install(LoadOptions::default().threads, run);
    #[cfg(not(feature = "parallel"))]
    run()
}

fn median(times: &[f64]) -> f64 {
    let mut sorted = times.to_vec();
    sorted.sort_by(f64::total_cmp);
    let n = sorted.len();
    0.5 * (sorted[(n - 1) / 2] + sorted[n / 2])
}

#[test]
#[ignore = "timing test: run on a quiet machine"]
fn frame_times() {
    let runs: usize = std::env::var("FRAME_TIMES_RUNS")
        .map_or(5, |v| v.parse().expect("FRAME_TIMES_RUNS is a number"));
    assert!(runs > 0, "FRAME_TIMES_RUNS is 0");
    let case = Case::CurvedFault;
    let values = case.values(12, 1);
    let new_text = case.recipe(&Options {
        nelements: NELEMENTS,
        values: &values,
        ..Options::default()
    });
    let old_text = scalar(&new_text);
    let [_, job1, job2] = load(&new_text)
        .fault_instructions("fault")
        .expect("instructions")
        .jobs;
    let jobs = [job1, job2];
    let nodes = jobs.each_ref().map(|j| {
        let d = j.distance.as_ref().expect("a distance job");
        d.grid.n_nodes()
    });
    println!(
        "nodes {nodes:?}, threads {}, parallel {}",
        LoadOptions::default().threads,
        cfg!(feature = "parallel")
    );

    let [mut new, mut old, mut checks] = [const { Vec::new() }; 3];
    for _ in 0..runs {
        let (seconds, model, report) = build(&new_text);
        new.push(seconds);
        old.push(build(&old_text).0);
        let (seconds, checked) = check(&model, &jobs);
        checks.push(seconds);

        // The timed check gives the results of the check of the build.
        assert_eq!(report.frames.len(), checked.len());
        for (built, (data, flags)) in report.frames.iter().zip(&checked) {
            let paths = |d: &[DatumCheck]| d.iter().map(|d| d.path_value).collect::<Vec<_>>();
            assert_eq!(paths(&built.data), paths(data));
            assert!(built.flags.len() <= flags.len());
        }
        assert_eq!(checked[0].0.len(), values.len());
    }

    let (new_median, old_median, check_median) = (median(&new), median(&old), median(&checks));
    println!("TIMING new build {new:?} s, median {new_median}");
    println!("TIMING old build {old:?} s, median {old_median}");
    println!("TIMING frame check {checks:?} s, median {check_median}");
    println!(
        "TIMING check / new {}, new / old {}",
        check_median / new_median,
        new_median / old_median
    );
    assert!(
        check_median <= 0.10 * new_median,
        "SC-007: the check takes {check_median} s of {new_median} s"
    );
    assert!(
        new_median <= 1.5 * old_median,
        "SC-008: the new model takes {new_median} s, the old model {old_median} s"
    );
}
