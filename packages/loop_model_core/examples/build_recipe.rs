//! Build the foliations of a recipe and save the model with its solved fields, to check that
//! Python loads the output.
//! Use: build_recipe INPUT OUTPUT
//! The INPUT argument is a version 3 recipe. `convert_recipe` converts a version 2 recipe:
//! `cargo run -p loop-model-core --example convert_recipe -- IN OUT`.
//! The load does not read the solved fields of the input.
//! The file `OUTPUT.values.json` holds the value of each built feature at fixed
//! points: the cell centres of the model box.
//! The key `displacement` of this file holds the fault displacement at the same points.
//! Exit code: 0 done, 2 usage, load, build or save error.
use loop_model_core::api::{LoadOptions, Model};
use std::path::Path;
use std::sync::Arc;

// Number of cells on each axis of the grid of fixed points.
const CELLS: usize = 10;

fn fail(message: String) -> ! {
    eprintln!("error: {message}");
    std::process::exit(2)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        fail("use: build_recipe INPUT OUTPUT".to_string());
    }
    let (input, output) = (&args[1], &args[2]);
    let factory = Arc::new(loop_interpolation_core::StandardFactory);
    let opts = LoadOptions {
        solved_fields: false,
        ..LoadOptions::default()
    };
    let mut engine = Model::from_recipe_file(Path::new(input), factory, opts)
        .unwrap_or_else(|e| fail(format!("cannot load {input}: {e}")));
    let report = engine
        .update()
        .unwrap_or_else(|e| fail(format!("cannot build {input}: {e}")));
    engine
        .save_with_fields(Path::new(output))
        .unwrap_or_else(|e| fail(format!("cannot save {output}: {e}")));

    // Cell centres of the box, x slowest, as flat x, y, z values.
    let bbox = &engine.recipe().model.bounding_box;
    let (origin, maximum) = (bbox.origin, bbox.maximum);
    let step = |a: usize| (maximum[a] - origin[a]) / CELLS as f64;
    let mut points = Vec::with_capacity(3 * CELLS.pow(3));
    for q in 0..CELLS.pow(3) {
        let c = [q / (CELLS * CELLS), q / CELLS % CELLS, q % CELLS];
        points.extend((0..3).map(|a| origin[a] + (c[a] as f64 + 0.5) * step(a)));
    }
    let mut features = serde_json::Map::new();
    let mut displacement = serde_json::Map::new();
    for name in &report.built {
        let is_fault =
            engine.recipe().model.features.iter().flatten().any(|f| {
                f.name() == name && matches!(f, loop_model_core::recipe::Feature::Fault(_))
            });
        if is_fault {
            let values = engine
                .evaluate_fault_displacement(name, &points)
                .unwrap_or_else(|e| fail(format!("cannot evaluate displacement '{name}': {e}")));
            displacement.insert(name.clone(), serde_json::json!(values));
            continue;
        }
        let values = engine
            .evaluate_feature(name, &points)
            .unwrap_or_else(|e| fail(format!("cannot evaluate '{name}': {e}")));
        // JSON writes NaN as null.
        features.insert(name.clone(), serde_json::json!(values));
    }
    let size = (0..3).map(|a| maximum[a] - origin[a]).fold(0.0, f64::max);
    let text = serde_json::json!({"size": size, "points": points, "features": features, "displacement": displacement});
    let path = format!("{output}.values.json");
    std::fs::write(&path, text.to_string())
        .unwrap_or_else(|e| fail(format!("cannot write {path}: {e}")));
}
