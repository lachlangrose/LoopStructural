//! Timing tests of the surfaces and the block model (SC-006 to SC-008).
//!
//! All tests are `#[ignore]`. Run them one by one on a quiet machine:
//! `cargo test --release --test surface_timing -- --ignored --test-threads=1`.
//! Each test prints one line `TIMING <name> <seconds> <limit>` and asserts the limit.
//! Each timed call runs 1 time.

#![cfg(feature = "recipe")]

pub mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use loop_common_core::bbox::BoundingBox;
use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::surfaces::BlockModelRequest;
use loop_model_core::surfaces::grid::{NodeGrid, cell_centres};
use loop_model_core::surfaces::kernel::isosurface;

/// The cell counts of SC-007 and SC-008, and the node counts of SC-007.
const CELLS: [usize; 3] = [100, 100, 50];

/// Return the version 3 recipe of the golden case `case`.
fn v3_recipe_of(case: &str) -> PathBuf {
    static CONVERT: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = CONVERT.lock().unwrap_or_else(|e| e.into_inner());
    common::v3::v3_recipe(&case_dir(case).join("recipe.yaml"))
}

fn case_dir(case: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/model_golden/cases")
        .join(case)
}

/// Make an engine from a golden recipe with 1 thread, and do the first update.
fn golden(case: &str) -> Model {
    let options = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    let mut engine =
        Model::from_recipe_file(&v3_recipe_of(case), Arc::new(StandardFactory), options)
            .expect("engine of the golden recipe");
    engine.set_threads(1);
    engine.update().expect("update");
    engine
}

/// SC-006: 1 isosurface on a grid of 1,000,000 nodes in 0.2 s or less.
#[test]
#[ignore = "timing test: run on a quiet machine"]
fn sc006_one_isosurface_on_a_million_nodes() {
    let limit = 0.2;
    let nodes = 100;
    let step = 1.0 / (nodes - 1) as f64;
    let grid = NodeGrid {
        origin: [0.0; 3],
        step: [step; 3],
        nodes: [nodes; 3],
    };
    let values: Vec<f64> = grid
        .points()
        .into_iter()
        .map(|p| (3.0 * p[0]).sin() + (2.0 * p[1]).cos() + p[2])
        .collect();

    let start = Instant::now();
    let mesh = isosurface(&grid, &values, 0.7, &|_| false);
    let seconds = start.elapsed().as_secs_f64();

    println!("TIMING sc006_one_isosurface_on_a_million_nodes {seconds} {limit}");
    assert!(!mesh.triangles.is_empty(), "the isosurface has no triangle");
    assert!(seconds <= limit, "{seconds} s is more than {limit} s");
}

/// SC-007: the surfaces of `ex_advanced_1_map_with_faults` in half of the Python time.
/// The Python time (seconds) is in the variable `PYTHON_SURFACE_SECONDS`. If it is not
/// set, the test prints the time and does not assert.
#[test]
#[ignore = "timing test: run on a quiet machine"]
fn sc007_surfaces_of_advanced_1() {
    let engine = golden("ex_advanced_1_map_with_faults");
    let nodes = Some(CELLS);

    let start = Instant::now();
    let strat = engine
        .stratigraphic_surfaces(None, false, nodes)
        .expect("stratigraphic surfaces");
    let faults = engine.fault_surfaces(None, nodes).expect("fault surfaces");
    let seconds = start.elapsed().as_secs_f64();

    let python: Option<f64> = std::env::var("PYTHON_SURFACE_SECONDS")
        .ok()
        .and_then(|text| text.trim().parse().ok());
    match python {
        Some(python) => {
            let limit = 0.5 * python;
            println!("TIMING sc007_surfaces_of_advanced_1 {seconds} {limit}");
            assert!(
                !strat.surfaces.is_empty() && !faults.surfaces.is_empty(),
                "a surface set is empty"
            );
            assert!(seconds <= limit, "{seconds} s is more than {limit} s");
        }
        None => println!("TIMING sc007_surfaces_of_advanced_1 {seconds} not-set"),
    }
}

/// SC-008: the block model takes at most 1.05 times the time of `evaluate_ids` at the same
/// cell centres.
///
/// The case `ex_basic_6_unconformities_and_faults` has 3 groups and a fault. The engine
/// evaluates these, so `evaluate_ids` takes a measurable time. The case
/// `ex_basic_4_multiple_groups` has no group in the engine. Its lookup takes about 2 ms, and
/// the fixed cost of the block model would decide the ratio.
#[test]
#[ignore = "timing test: run on a quiet machine"]
fn sc008_block_model_against_lookup() {
    let limit = 1.05;
    let engine = golden("ex_basic_6_unconformities_and_faults");
    let request = BlockModelRequest {
        cells: Some(CELLS),
        ..BlockModelRequest::default()
    };

    let start = Instant::now();
    let result = engine.block_model(&request).expect("block model");
    let block_seconds = start.elapsed().as_secs_f64();

    // The centres are made from the grid of the block model and not timed.
    let block = &result.block_model;
    let maximum =
        std::array::from_fn(|a| block.origin[a] + block.cells[a] as f64 * block.cell_sizes[a]);
    let bounds = BoundingBox::new(block.origin, maximum).expect("box of the block model");
    let (centres, _) = cell_centres(&bounds, CELLS).expect("cell centres");
    let flat: Vec<f64> = centres.into_iter().flatten().collect();

    let start = Instant::now();
    let ids = engine.evaluate_ids(&flat).expect("ids");
    let lookup_seconds = start.elapsed().as_secs_f64();

    let ratio = block_seconds / lookup_seconds;
    println!("TIMING sc008_block_model_against_lookup {ratio} {limit}");
    assert_eq!(ids.len(), CELLS.iter().product::<usize>());
    assert!(ratio <= limit, "ratio {ratio} is more than {limit}");
}
