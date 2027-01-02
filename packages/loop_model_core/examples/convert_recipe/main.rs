//! Convert a version 2 recipe to a version 3 recipe.
//! Use: convert_recipe IN OUT [--accept-differences] [--scalar-frames]
//! If `<stem>.fields.npz` is next to IN, the program copies the solved fields to the
//! fields file of OUT. The engine uses the fields of a fault or a fold frame only with
//! `--scalar-frames`, which sets `frame_model: scalar` (the old frame model) in OUT.
//! Exit code: 0 done, 1 differences without the flag, 2 usage or error.
use loop_model_core::convert::convert_file_with;
use loop_model_core::recipe::FrameModel;
use std::path::Path;

fn fail(message: String) -> ! {
    eprintln!("error: {message}");
    std::process::exit(2)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let accept = args.iter().any(|a| a == "--accept-differences");
    let scalar = args.iter().any(|a| a == "--scalar-frames");
    let frame_model = scalar.then_some(FrameModel::Scalar);
    let paths: Vec<&String> = args
        .iter()
        .filter(|a| *a != "--accept-differences" && *a != "--scalar-frames")
        .collect();
    if paths.len() != 2 {
        fail("use: convert_recipe IN OUT [--accept-differences] [--scalar-frames]".to_string());
    }
    match convert_file_with(Path::new(paths[0]), Path::new(paths[1]), frame_model) {
        Ok((notes, differences)) => {
            for note in notes.iter().chain(&differences) {
                println!("{note}");
            }
            if !differences.is_empty() && !accept {
                std::process::exit(1);
            }
        }
        Err(message) => fail(message.to_string()),
    }
}
