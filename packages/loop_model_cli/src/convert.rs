//! The `convert` command of `loop-model`.

use std::io::Write;
use std::path::Path;

use loop_model_core::convert::convert_file;

use crate::args::ConvertArgs;

/// Convert into the folder `OUT.tmp-<pid>`, then move each written file next to `OUT`.
/// The folder holds the recipe, its data files and its fields file, with the final names.
/// On an error the function removes the folder and each file that it moved, so no `OUT`
/// stays.
fn convert_atomic(input: &Path, output: &Path) -> Result<(Vec<String>, Vec<String>), String> {
    let mut name = output.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".tmp-{}", std::process::id()));
    let folder = output.with_file_name(name);
    let target_folder = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut moved: Vec<std::path::PathBuf> = Vec::new();
    let result = (|| {
        std::fs::create_dir(&folder)
            .map_err(|e| format!("cannot write {}: {e}", folder.display()))?;
        let temporary = folder.join(output.file_name().unwrap_or_default());
        let done = convert_file(input, &temporary)?;
        let entries = std::fs::read_dir(&folder)
            .map_err(|e| format!("cannot read {}: {e}", folder.display()))?;
        for entry in entries {
            let entry = entry.map_err(|e| format!("cannot read {}: {e}", folder.display()))?;
            let target = target_folder.join(entry.file_name());
            std::fs::rename(entry.path(), &target)
                .map_err(|e| format!("cannot write {}: {e}", target.display()))?;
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

/// Run `loop-model convert`. Return the exit code.
pub fn run(args: &ConvertArgs, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let (notes, differences) = match convert_atomic(&args.input, &args.output) {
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
