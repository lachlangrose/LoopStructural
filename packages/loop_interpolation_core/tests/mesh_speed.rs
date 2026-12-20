//! PLI speed on the claudius volume (SC-004). The case is in the file `measurements.md`
//! of spec 015, and `scripts/native_mesh_baseline.py` times it in Python.
//!
//! `cargo test --release --features parallel --test mesh_speed -- --ignored --nocapture`

use std::sync::Arc;
use std::time::Instant;

use loop_common_core::StructuredGrid3D;
use loop_common_core::interpolator::{Interpolator, SettingValue, setting};
use loop_common_core::mesh::{Order, TetraSupport};
use loop_common_core::observation::Observation;
use loop_common_core::report::SolveReport;
use loop_interpolation_core::mesh_method::MeshMethod;

/// Median time of Python P1 in seconds (`measurements.md`).
const PYTHON_P1_MEDIAN: f64 = 2.016;
/// SC-004: the native time must not be more than this part of the Python time.
const TARGET_RATIO: f64 = 0.25;

/// Read the text file `name` of the claudius dataset.
fn dataset(name: &str) -> String {
    let path = format!(
        "{}/../../LoopStructural/datasets/data/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// Return the value and normal observations of the feature `strati`, with all weights 1.
/// The points are relative to `origin`.
fn observations(origin: [f64; 3]) -> [Observation; 2] {
    let file = dataset("claudius.csv");
    let mut lines = file.lines();
    assert_eq!(lines.next(), Some(",X,Y,Z,val,feature_name,nx,ny,nz"));
    let (mut value_points, mut values) = (Vec::new(), Vec::new());
    let (mut normal_points, mut vectors) = (Vec::new(), Vec::new());
    for line in lines {
        let f: Vec<&str> = line.split(',').collect();
        if f[5] != "strati" {
            continue;
        }
        let number = |i: usize| -> f64 { f[i].parse().expect("a number") };
        let point: [f64; 3] = std::array::from_fn(|k| number(1 + k) - origin[k]);
        if !f[4].is_empty() {
            value_points.extend(point);
            values.push(number(4));
        }
        if !f[6].is_empty() {
            normal_points.extend(point);
            vectors.extend([number(6), number(7), number(8)]);
        }
    }
    assert_eq!((values.len(), vectors.len() / 3), (21023, 25));
    [
        Observation::Value {
            points: value_points,
            weights: vec![1.0; values.len()],
            values,
        },
        Observation::Normal {
            points: normal_points,
            weights: vec![1.0; vectors.len() / 3],
            vectors,
        },
    ]
}

/// Time `solve` 3 times, each time with a new method (no warm start). Return the median in
/// seconds and the last report. `max_iter` replaces the default of the method.
fn time_solve(
    mesh: &Arc<TetraSupport>,
    data: &[Observation],
    max_iter: Option<i64>,
) -> (f64, SolveReport) {
    let mut times = Vec::new();
    let mut last = None;
    for run in 1..=3 {
        let mut m = MeshMethod::new_pli(mesh.clone()).expect("a P1 mesh");
        for o in data {
            m.add_observation(o.clone()).expect("a valid observation");
        }
        if let Some(n) = max_iter {
            m.set_setting(setting::MAX_ITER, SettingValue::Int(n))
                .expect("a valid setting");
        }
        let start = Instant::now();
        let report = m.solve().expect("solve");
        let time = start.elapsed().as_secs_f64();
        println!(
            "  run {run}: {time:.3} s, iterations {}, converged {}, residual {:e}",
            report.iterations, report.converged, report.residual
        );
        times.push(time);
        last = Some(report);
    }
    times.sort_by(f64::total_cmp);
    (times[1], last.expect("3 runs"))
}

#[test]
#[ignore = "timed run, use a release build"]
fn pli_speed_on_claudius() {
    let bounds: Vec<f64> = dataset("claudiusbb.txt")
        .split_whitespace()
        .map(|x| x.parse().expect("a number"))
        .collect();
    let origin = [bounds[0], bounds[1], bounds[2]];
    // `nsteps` counts nodes.
    let grid = StructuredGrid3D::new([0.0; 3], [38, 55, 27], [100.0, 100.0, 2610.0 / 26.0]);
    let mesh = Arc::new(TetraSupport::from_grid(&grid, Order::P1, None).expect("a valid grid"));
    let data = observations(origin);
    assert_eq!((mesh.n_nodes(), mesh.n_elements()), (56430, 259740));

    println!(
        "parallel feature: {}, RAYON_NUM_THREADS: {:?}",
        cfg!(feature = "parallel"),
        std::env::var("RAYON_NUM_THREADS").ok()
    );
    println!("solve with the default settings:");
    let (median, report) = time_solve(&mesh, &data, None);
    println!(
        "warnings {:?}, dropped {:?}",
        report.warnings, report.dropped
    );
    // With 1 iteration, the time is almost all row build and problem setup.
    println!("solve with max_iter = 1:");
    let (assembly, _) = time_solve(&mesh, &data, Some(1));

    let ratio = median / PYTHON_P1_MEDIAN;
    println!("median {median:.3} s, iterations {}", report.iterations);
    println!(
        "median with 1 iteration {assembly:.3} s, the other {:.3} s",
        median - assembly
    );
    println!("ratio to Python P1 median {ratio:.3} (target {TARGET_RATIO})");
    assert!(report.converged, "the solve did not converge");
}
