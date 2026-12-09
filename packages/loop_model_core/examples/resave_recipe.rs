//! Load a recipe into a `Model` and save it again, to check that Python loads the output.
//! Use: resave_recipe INPUT OUTPUT
//! The INPUT argument is a version 3 recipe. `convert_recipe` converts a version 2 recipe:
//! `cargo run -p loop-model-core --example convert_recipe -- IN OUT`.
//! The load does not read the solved fields.
//! Exit code: 0 done, 2 usage, load or save error.
use loop_model_core::api::{LoadOptions, Model};
use std::path::Path;
use std::sync::Arc;

fn fail(message: String) -> ! {
    eprintln!("error: {message}");
    std::process::exit(2)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        fail("use: resave_recipe INPUT OUTPUT".to_string());
    }
    let (input, output) = (&args[1], &args[2]);
    let factory = Arc::new(loop_interpolation_core::fdi_method::Factory);
    let opts = LoadOptions {
        solved_fields: false,
        ..LoadOptions::default()
    };
    let engine = Model::from_recipe_file(Path::new(input), factory, opts)
        .unwrap_or_else(|e| fail(format!("cannot load {input}: {e}")));
    engine
        .save(Path::new(output))
        .unwrap_or_else(|e| fail(format!("cannot save {output}: {e}")));
}
