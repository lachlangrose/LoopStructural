//! The `convert` command of `loop-model`.

use std::io::Write;

use loop_model_core::convert::convert_file;

use crate::args::ConvertArgs;

/// Run `loop-model convert`. Return the exit code.
pub fn run(args: &ConvertArgs, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let (notes, differences) = match convert_file(&args.input, &args.output) {
        Ok(result) => result,
        Err(text) => {
            let _ = writeln!(err, "error: {}", text.replace('\n', " "));
            return 2;
        }
    };
    let mut text = String::new();
    for note in &notes {
        text += &format!("note: {note}\n");
    }
    for difference in &differences {
        text += &format!("difference: {difference}\n");
    }
    text += &format!("wrote: {}\n", args.output.display());
    if let Err(e) = write!(out, "{text}") {
        let _ = writeln!(err, "error: cannot write the summary: {e}");
        return 2;
    }
    if differences.is_empty() || args.accept_differences {
        0
    } else {
        1
    }
}
