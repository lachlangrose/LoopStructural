//! Time `evaluate_feature` on a grid of 100 x 100 x 100 cell centres.
//! Use: evaluate_timing RECIPE
//! The program loads the recipe with no saved fields, builds it with one thread, and
//! prints the first built feature that is not a fault and the best of 5 times.

use std::sync::Arc;
use std::time::Instant;

use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::recipe::Feature;

const CELLS: usize = 100;
const RUNS: usize = 5;

fn fail(message: String) -> ! {
    eprintln!("error: {message}");
    std::process::exit(2)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        fail("use: evaluate_timing RECIPE".to_string());
    }
    let options = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    let mut model = Model::from_recipe_file(
        std::path::Path::new(&args[1]),
        Arc::new(loop_interpolation_core::StandardFactory),
        options,
    )
    .unwrap_or_else(|e| fail(format!("cannot load the recipe: {e}")));
    let report = model
        .update()
        .unwrap_or_else(|e| fail(format!("cannot build the model: {e}")));
    let recipe = model.recipe();
    // Only a non-fault entry of the top-level features list. It must be built.
    let feature = recipe
        .model
        .features
        .iter()
        .flatten()
        .filter(|f| !matches!(f, Feature::Fault(_)))
        .map(|f| f.name())
        .find(|name| report.built.iter().any(|b| b == name));
    let Some(feature) = feature else {
        fail("the model has no built feature that is not a fault".to_string());
    };
    // Cell centres of the box, x slowest, as flat x, y, z values.
    let bbox = &recipe.model.bounding_box;
    let step: Vec<f64> = (0..3)
        .map(|a| (bbox.maximum[a] - bbox.origin[a]) / CELLS as f64)
        .collect();
    let mut points = Vec::with_capacity(3 * CELLS * CELLS * CELLS);
    for q in 0..CELLS * CELLS * CELLS {
        let c = [q / (CELLS * CELLS), q / CELLS % CELLS, q % CELLS];
        points.extend((0..3).map(|a| bbox.origin[a] + (c[a] as f64 + 0.5) * step[a]));
    }
    let mut best = f64::INFINITY;
    for _ in 0..RUNS {
        let start = Instant::now();
        let values = model
            .evaluate_feature(feature, &points)
            .unwrap_or_else(|e| fail(format!("cannot evaluate '{feature}': {e}")));
        let seconds = start.elapsed().as_secs_f64();
        std::hint::black_box(values);
        best = best.min(seconds);
    }
    println!("feature {feature}");
    println!("seconds {best}");
}
