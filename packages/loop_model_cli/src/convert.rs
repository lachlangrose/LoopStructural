//! The `convert` command of `loop-model`.

use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use loop_model_core::convert::convert_file;
use loop_model_core::orientation::{export_file, import_file};

use crate::args::{ConvertArgs, OrientationMode};

/// Why a conversion stopped.
enum Failure {
    /// An error, as text.
    Text(String),
    /// A cancel was asked for.
    Cancelled,
}

/// Convert into the folder `OUT.tmp-<pid>`, then move each written file next to `OUT`.
/// The folder holds the recipe, its data files and its fields file, with the final names.
/// On an error the function removes the folder and each file that it moved, so no `OUT`
/// stays.
fn convert_atomic(
    input: &Path,
    output: &Path,
    cancel: &AtomicBool,
    poll: Option<&(dyn Fn() -> bool + Sync)>,
) -> Result<(Vec<String>, Vec<String>), Failure> {
    let mut name = output.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".tmp-{}", std::process::id()));
    let folder = output.with_file_name(name);
    let target_folder = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut moved: Vec<std::path::PathBuf> = Vec::new();
    let result = (|| -> Result<_, Failure> {
        std::fs::create_dir(&folder)
            .map_err(|e| Failure::Text(format!("cannot write {}: {e}", folder.display())))?;
        let temporary = folder.join(output.file_name().unwrap_or_default());
        let done = convert_file(input, &temporary).map_err(|e| Failure::Text(e.to_string()))?;
        let read_error =
            |e: std::io::Error| Failure::Text(format!("cannot read {}: {e}", folder.display()));
        let mut entries = Vec::new();
        for entry in std::fs::read_dir(&folder).map_err(read_error)? {
            entries.push(entry.map_err(read_error)?);
        }
        // Check all targets before a file moves. An old file that is not the output
        // recipe is not replaced.
        for entry in &entries {
            let target = target_folder.join(entry.file_name());
            if entry.file_name() != output.file_name().unwrap_or_default() && target.exists() {
                return Err(Failure::Text(format!(
                    "{} exists; convert would replace it",
                    target.display()
                )));
            }
        }
        // A cancel before the first move leaves no file.
        if cancel.load(Ordering::SeqCst) || poll.is_some_and(|poll| poll()) {
            return Err(Failure::Cancelled);
        }
        for entry in entries {
            let target = target_folder.join(entry.file_name());
            std::fs::rename(entry.path(), &target)
                .map_err(|e| Failure::Text(format!("cannot write {}: {e}", target.display())))?;
            moved.push(target);
        }
        Ok(done)
    })();
    if result.is_err() {
        for path in &moved {
            let _ = std::fs::remove_file(path);
        }
    }
    let _ = std::fs::remove_dir_all(&folder);
    result
}

/// Run `loop-model convert --orientations`. Return the exit code.
fn run_orientations(
    args: &ConvertArgs,
    mode: OrientationMode,
    vector_type_given: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let name = match mode {
        OrientationMode::Import => "import",
        OrientationMode::Export => "export",
    };
    let unused = if args.accept_differences {
        Some("--accept-differences")
    } else if vector_type_given && matches!(mode, OrientationMode::Export) {
        Some("--vector-type")
    } else {
        None
    };
    if let Some(option) = unused {
        let _ = writeln!(
            err,
            "error: {option} is not used with --orientations {name}"
        );
        return 2;
    }
    let result = match mode {
        OrientationMode::Import => import_file(&args.input, &args.output, args.vector_type.into()),
        OrientationMode::Export => export_file(&args.input, &args.output),
    };
    match result {
        Ok(notes) => {
            let mut text = String::new();
            for note in &notes {
                text += &format!("note: {note}\n");
            }
            text += &format!("wrote: {}\n", args.output.display());
            if let Err(e) = write!(out, "{text}") {
                let _ = writeln!(err, "error: cannot write the summary: {e}");
                return 2;
            }
            0
        }
        Err(e) => {
            let _ = writeln!(err, "error: {}", e.to_string().replace('\n', " "));
            2
        }
    }
}

/// Run `loop-model convert`. `vector_type_given` is true when `--vector-type` is on the
/// command line. Return the exit code.
pub fn run(
    args: &ConvertArgs,
    vector_type_given: bool,
    cancel: &AtomicBool,
    poll: Option<&(dyn Fn() -> bool + Sync)>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    if let Some(mode) = args.orientations {
        return run_orientations(args, mode, vector_type_given, out, err);
    }
    let (notes, differences) = match convert_atomic(&args.input, &args.output, cancel, poll) {
        Ok(result) => result,
        Err(Failure::Cancelled) => {
            let _ = writeln!(err, "cancelled");
            return 130;
        }
        Err(Failure::Text(text)) => {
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
