//! Measure the build time of the fault frame coordinates of a golden case (spec 021, T023).
//! Use: fault_frame_times RECIPE.yaml METHOD
//! RECIPE.yaml is a version 2 golden recipe. METHOD is `FDI`, `PLI` or `P2`.
//! The program converts the recipe to version 3 in a temporary folder, sets
//! `interpolatortype` of each fault to METHOD, loads the model and does the first update.
//! It prints one line of JSON: `{"case", "method", "seconds": {"<fault>__<c>": s}}`.
//! The seconds come from `UpdateReport::build_seconds`. If the update fails, the program
//! prints the error on the standard error and exits with code 1. It prints no times then,
//! because a failed update gives no report.
//! Exit code: 0 done, 1 the update failed, 2 usage, convert or load error.
use loop_model_core::api::{LoadOptions, Model};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;

#[path = "convert_recipe/convert.rs"]
mod convert;

fn fail(message: String) -> ! {
    eprintln!("error: {message}");
    std::process::exit(2)
}

/// Convert the version 2 recipe at `input` to version 3 in `work` and return its JSON text
/// with `method` on each fault.
fn recipe_text(input: &Path, method: &str, work: &Path) -> String {
    let ext = input
        .extension()
        .map_or("json".to_string(), |e| e.to_string_lossy().into_owned());
    let text = std::fs::read_to_string(input)
        .unwrap_or_else(|e| fail(format!("cannot read {}: {e}", input.display())));
    let converted = convert::convert(&text, ext == "json", input.parent())
        .unwrap_or_else(|e| fail(format!("cannot convert: {e}")));
    let target = work.join(format!("recipe.{ext}"));
    convert::write(&converted, &target).unwrap_or_else(|e| fail(format!("cannot write: {e}")));
    let v3 = std::fs::read_to_string(&target)
        .unwrap_or_else(|e| fail(format!("cannot read the converted recipe: {e}")));
    let mut recipe: Value = serde_yaml_ng::from_str(&v3)
        .unwrap_or_else(|e| fail(format!("cannot parse the converted recipe: {e}")));
    let features = recipe["model"]["features"]
        .as_array_mut()
        .unwrap_or_else(|| fail("the recipe has no feature list".to_string()));
    for feature in features.iter_mut().filter(|f| f["kind"] == "fault") {
        feature["settings"]["interpolatortype"] = json!(method);
    }
    recipe.to_string()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        fail("use: fault_frame_times RECIPE.yaml METHOD".to_string());
    }
    let (input, method) = (Path::new(&args[1]), args[2].as_str());
    if !["FDI", "PLI", "P2"].contains(&method) {
        fail(format!("unknown method {method}: use FDI, PLI or P2"));
    }
    let case = input
        .parent()
        .and_then(Path::file_name)
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let work = std::env::temp_dir().join(format!("fault_frame_times-{}", std::process::id()));
    std::fs::create_dir_all(&work)
        .unwrap_or_else(|e| fail(format!("cannot make {}: {e}", work.display())));
    let text = recipe_text(input, method, &work);
    let options = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    let factory = Arc::new(loop_interpolation_core::StandardFactory);
    let loaded = Model::from_recipe_str(&text, true, Some(&work), factory, options);
    let mut engine = loaded.unwrap_or_else(|e| fail(format!("cannot load {case}: {e}")));
    let result = engine.update();
    let _ = std::fs::remove_dir_all(&work);
    match result {
        Ok(report) => {
            let seconds: serde_json::Map<String, Value> = report
                .build_seconds
                .iter()
                .map(|(name, s)| (name.clone(), json!(s)))
                .collect();
            println!(
                "{}",
                json!({"case": case, "method": method, "seconds": seconds})
            );
        }
        Err(e) => {
            eprintln!("error: {case} {method}: update failed: {e}");
            std::process::exit(1);
        }
    }
}
