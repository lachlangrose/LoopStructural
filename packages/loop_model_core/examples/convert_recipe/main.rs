//! Convert a version 2 recipe to a version 3 recipe.
//! Use: convert_recipe IN OUT [--accept-differences]
//! If `<stem>.fields.npz` is next to IN, the program copies the solved fields to the
//! fields file of OUT.
//! Exit code: 0 done, 1 differences without the flag, 2 usage or error.
use loop_model_core::{load_solved_fields, recipe_digest, write_solved_fields};
use std::path::{Path, PathBuf};

mod convert;

fn fail(message: String) -> ! {
    eprintln!("error: {message}");
    std::process::exit(2)
}

/// True if the path has the extension `json`.
fn is_json(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "json")
}

/// The path of the fields file of a recipe: `<stem>.fields.npz` next to the recipe.
fn fields_path(recipe: &Path) -> PathBuf {
    let stem = recipe.file_stem().unwrap_or_default().to_string_lossy();
    recipe.with_file_name(format!("{stem}.fields.npz"))
}

/// Convert the file. Return the differences that the check of the result finds.
fn run(input: &Path, output: &Path) -> Result<Vec<String>, String> {
    let v2_text = std::fs::read_to_string(input)
        .map_err(|e| format!("cannot read {}: {e}", input.display()))?;
    let (in_json, out_json) = (is_json(input), is_json(output));
    let converted = convert::convert(&v2_text, in_json, input.parent())?;
    convert::write(&converted, output)?;
    let differences = convert::check(&v2_text, in_json, output)?;
    for note in converted.notes.iter().chain(&differences) {
        println!("{note}");
    }
    let in_fields = fields_path(input);
    if in_fields.exists() {
        let v3_text = std::fs::read_to_string(output)
            .map_err(|e| format!("cannot read {}: {e}", output.display()))?;
        let old_digest = recipe_digest(&v2_text, in_json).map_err(|e| e.to_string())?;
        let new_digest = recipe_digest(&v3_text, out_json).map_err(|e| e.to_string())?;
        let fields = load_solved_fields(&in_fields, &old_digest).map_err(|e| e.to_string())?;
        write_solved_fields(
            &fields_path(output),
            &new_digest,
            &fields.fields,
            &fields.folds,
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(differences)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let accept = args.iter().any(|a| a == "--accept-differences");
    let paths: Vec<&String> = args
        .iter()
        .filter(|a| *a != "--accept-differences")
        .collect();
    if paths.len() != 2 {
        fail("use: convert_recipe IN OUT [--accept-differences]".to_string());
    }
    match run(Path::new(paths[0]), Path::new(paths[1])) {
        Ok(differences) if !differences.is_empty() && !accept => std::process::exit(1),
        Ok(_) => {}
        Err(message) => fail(message),
    }
}
