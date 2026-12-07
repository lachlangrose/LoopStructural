//! Load a recipe with its stored fields and compare one feature with a Python reference.
//! Use: evaluate_recipe RECIPE [REFERENCE_JSON]
//! Exit code: 0 pass, 1 the values differ, 2 usage or load error.
use loop_model_core::api::{Engine, LoadOptions};
use std::path::PathBuf;
use std::sync::Arc;

const DEFAULT_REFERENCE: &str = "tests/native/data/example.reference.json";
// Tier "same-field" of spec 008: a value may differ by 1e-8 of the largest box side.
const VALUE_REL: f64 = 1e-8;

fn fail(message: String) -> ! {
    eprintln!("error: {message}");
    std::process::exit(2)
}

fn numbers(v: &serde_json::Value, key: &str) -> Vec<f64> {
    let list = v.get(key).and_then(|a| a.as_array());
    let list = list.unwrap_or_else(|| fail(format!("the reference has no list '{key}'")));
    list.iter()
        .map(|x| x.as_f64().unwrap_or(f64::NAN)) // null is NaN
        .collect()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 || args.len() > 3 {
        fail("use: evaluate_recipe RECIPE [REFERENCE_JSON]".to_string());
    }
    let reference = args.get(2).map_or(DEFAULT_REFERENCE, |s| s.as_str());
    let text = std::fs::read_to_string(reference)
        .unwrap_or_else(|e| fail(format!("cannot read {reference}: {e}")));
    let r: serde_json::Value =
        serde_json::from_str(&text).unwrap_or_else(|e| fail(format!("bad JSON: {e}")));
    let feature = r["feature"]
        .as_str()
        .unwrap_or_else(|| fail("no feature".into()));
    let grid = &r["grid"];
    let n: Vec<usize> = numbers(grid, "n").iter().map(|&x| x as usize).collect();
    let (origin, maximum) = (numbers(grid, "origin"), numbers(grid, "maximum"));
    let expected = numbers(&r, "values");
    if n.len() != 3 || origin.len() != 3 || maximum.len() != 3 || grid["points"] != "centres" {
        fail("the grid must have 3 cells, an origin, a maximum and 'centres'".into());
    }
    if expected.len() != n.iter().product::<usize>() {
        fail("the number of values does not fit the grid".into());
    }

    // Cell centres of the box, x slowest, as flat x, y, z values.
    let step: Vec<f64> = (0..3)
        .map(|a| (maximum[a] - origin[a]) / n[a] as f64)
        .collect();
    let mut points = Vec::with_capacity(3 * expected.len());
    for i in 0..n[0] {
        for j in 0..n[1] {
            for k in 0..n[2] {
                for (a, c) in [i, j, k].into_iter().enumerate() {
                    points.push(origin[a] + (c as f64 + 0.5) * step[a]);
                }
            }
        }
    }

    let path = PathBuf::from(&args[1]);
    let factory = Arc::new(loop_interpolation_core::fdi_method::Factory);
    let engine = Engine::from_recipe_file(&path, factory, LoadOptions::default())
        .unwrap_or_else(|e| fail(format!("cannot load the recipe: {e}")));
    let values = engine
        .evaluate_feature(feature, &points)
        .unwrap_or_else(|e| fail(format!("cannot evaluate '{feature}': {e}")));

    // A NaN must be on both sides, or the point fails.
    let size = (0..3).map(|a| maximum[a] - origin[a]).fold(0.0, f64::max);
    let tolerance = VALUE_REL * size;
    let mut max_diff = 0.0_f64;
    for (a, b) in values.iter().zip(&expected) {
        let diff = match (a.is_nan(), b.is_nan()) {
            (true, true) => 0.0,
            (false, false) => (a - b).abs(),
            _ => f64::INFINITY,
        };
        max_diff = max_diff.max(diff);
    }
    let pass = values.len() == expected.len() && max_diff <= tolerance;
    println!(
        "feature {feature}: {} points, max difference {max_diff:e}, tier same-field (tolerance {tolerance:e}): {}",
        values.len(),
        if pass { "pass" } else { "FAIL" }
    );
    std::process::exit(if pass { 0 } else { 1 });
}
