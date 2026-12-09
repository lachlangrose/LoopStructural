//! Load a recipe with its stored fields and compare one feature with a Python reference.
//! Use: evaluate_recipe RECIPE [REFERENCE_JSON]
//! The RECIPE argument is a version 3 recipe. `convert_recipe` converts a version 2 recipe:
//! `cargo run -p loop-model-core --example convert_recipe -- IN OUT`.
//! Exit code: 0 pass, 1 the values differ, 2 usage or load error.
use loop_model_core::api::{LoadOptions, Model};
use std::sync::Arc;

const DEFAULT_REFERENCE: &str = "tests/native/data/example.reference.json";
const MAX_POINTS: usize = 1 << 26; // Most points that this tool accepts.
// Tier "same-field" of spec 008: a value may differ by 1e-8 of the largest box side.
const VALUE_REL: f64 = 1e-8;

fn fail(message: String) -> ! {
    eprintln!("error: {message}");
    std::process::exit(2)
}

// Read a list. A number is itself; null is NaN only if `nulls`; else error.
fn numbers(v: &serde_json::Value, key: &str, nulls: bool) -> Vec<f64> {
    let list = v.get(key).and_then(|a| a.as_array());
    let list = list.unwrap_or_else(|| fail(format!("no list '{key}'")));
    let bad = || fail(format!("'{key}' has an entry that is not a number"));
    let item = |x: &serde_json::Value| x.as_f64().or((nulls && x.is_null()).then_some(f64::NAN));
    list.iter().map(|x| item(x).unwrap_or_else(bad)).collect()
}

// A cell count must be a whole number above zero.
fn cells(x: f64) -> usize {
    if x.fract() != 0.0 || !(1.0..=MAX_POINTS as f64).contains(&x) {
        fail(format!("bad cell count {x}"));
    }
    x as usize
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
    let n: Vec<usize> = numbers(grid, "n", false).into_iter().map(cells).collect();
    let (origin, maximum) = (
        numbers(grid, "origin", false),
        numbers(grid, "maximum", false),
    );
    let expected = numbers(&r, "values", true);
    if expected.iter().all(|x| x.is_nan()) {
        fail("the reference has no finite value".into());
    }
    if n.len() != 3 || origin.len() != 3 || maximum.len() != 3 || grid["points"] != "centres" {
        fail("the grid must have 3 cells, an origin, a maximum and 'centres'".into());
    }
    let total = n.iter().try_fold(1_usize, |t, &c| t.checked_mul(c));
    if total.is_none_or(|t| t > MAX_POINTS || t != expected.len()) {
        fail("the grid has too many points or does not fit the values".into());
    }
    // Cell centres of the box, x slowest, as flat x, y, z values.
    let step = |a: usize| (maximum[a] - origin[a]) / n[a] as f64;
    let mut points = Vec::with_capacity(3 * expected.len());
    for q in 0..expected.len() {
        let c = [q / (n[1] * n[2]), q / n[2] % n[1], q % n[2]];
        points.extend((0..3).map(|a| origin[a] + (c[a] as f64 + 0.5) * step(a)));
    }
    let factory = Arc::new(loop_interpolation_core::fdi_method::Factory);
    let path = std::path::Path::new(&args[1]);
    let engine = Model::from_recipe_file(path, factory, LoadOptions::default())
        .unwrap_or_else(|e| fail(format!("cannot load the recipe: {e}")));
    let values = engine
        .evaluate_feature(feature, &points)
        .unwrap_or_else(|e| fail(format!("cannot evaluate '{feature}': {e}")));
    // NaN on both sides is equal; NaN on one side fails; a NaN difference fails.
    let size = (0..3).map(|a| maximum[a] - origin[a]).fold(0.0, f64::max);
    let tolerance = VALUE_REL * size;
    let (mut max_diff, mut pass) = (0.0_f64, values.len() == expected.len());
    for (a, b) in values.iter().zip(&expected) {
        let diff = match (a.is_nan(), b.is_nan()) {
            (true, true) => 0.0,
            (false, false) if a == b => 0.0,
            (false, false) => (a - b).abs(),
            _ => f64::INFINITY,
        };
        pass &= diff <= tolerance;
        if diff.is_finite() {
            max_diff = max_diff.max(diff);
        }
    }
    let (count, verdict) = (values.len(), if pass { "pass" } else { "FAIL" });
    println!(
        "feature {feature}: {count} points, max difference {max_diff:e}, tolerance {tolerance:e}: {verdict}"
    );
    std::process::exit(if pass { 0 } else { 1 });
}
