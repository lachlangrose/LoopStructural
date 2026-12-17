//! The `build` command of `loop-model`.

use std::collections::HashSet;
use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use loop_io_core::{ModelObject, Surface, vtk::write_object};
use loop_model_core::api::{LoadOptions, Model, UpdateReport};
use loop_model_core::error::ModelError;
use loop_model_core::progress::{ProgressEvent, Stage, UpdateControl};
use loop_model_core::report_json::update_report;
use loop_model_core::surfaces::BlockModelRequest;
use serde_json::json;

use crate::args::BuildArgs;
use crate::output;

/// A file name from a surface name: a letter, a digit, `-` and `_` stay, all else becomes `_`.
fn file_stem(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Write the surfaces to `dir`. Add the warnings of the writer to `warnings`.
fn write_surfaces(
    surfaces: Vec<Surface>,
    dir: &Path,
    used: &mut HashSet<String>,
    warnings: &mut Vec<String>,
) -> Result<(), String> {
    for (i, surface) in surfaces.into_iter().enumerate() {
        let mut stem = file_stem(&surface.name);
        // A stem that is already used gets a number.
        let mut extra = i;
        while !used.insert(stem.clone()) {
            stem = format!("{}_{extra}", file_stem(&surface.name));
            extra += 1;
        }
        let mut named = surface;
        named.name = stem.clone();
        let (_, warning) = write_object(&ModelObject::Surface(named), &dir.join(&stem))
            .map_err(|e| format!("{stem}: {e}"))?;
        if let Some(warning) = warning {
            warnings.push(warning.to_string());
        }
    }
    Ok(())
}

/// Load, update and write the model. Return the report and the warnings of the writers.
fn build_files(
    args: &BuildArgs,
    tmp: &Path,
    cancel: &AtomicBool,
    poll: Option<&(dyn Fn() -> bool + Sync)>,
    err: &mut dyn Write,
) -> Result<(UpdateReport, Vec<String>), ModelError> {
    let io = |reason: String| ModelError::Recipe {
        path: tmp.display().to_string(),
        reason,
    };
    let options = LoadOptions {
        solved_fields: !args.no_saved_fields,
        threads: args.threads.unwrap_or(LoadOptions::default().threads),
    };
    let mut model = Model::from_recipe_file(
        &args.recipe,
        Arc::new(loop_interpolation_core::StandardFactory),
        options,
    )?;
    // `err` is not `Sync`, so the hook sends the lines to this thread, which writes them
    // while the update runs on a second thread. The loop ends when the hook is dropped.
    let (sender, receiver) = std::sync::mpsc::channel::<String>();
    let show = args.progress;
    let report = std::thread::scope(|scope| {
        let model = &mut model;
        let worker = scope.spawn(move || {
            let hook = move |event: &ProgressEvent| {
                if show {
                    let line = match event.stage {
                        Stage::Start => format!("start {}", event.feature),
                        Stage::End => {
                            format!("end {} {} s", event.feature, event.seconds.unwrap_or(0.0))
                        }
                    };
                    let _ = sender.send(line);
                }
                if let Some(poll) = poll
                    && poll()
                {
                    cancel.store(true, Ordering::SeqCst);
                }
            };
            model.update_with(UpdateControl {
                progress: Some(&hook),
                cancel: Some(cancel),
            })
        });
        for line in &receiver {
            let _ = writeln!(err, "{line}");
        }
        worker
            .join()
            .unwrap_or_else(|p| std::panic::resume_unwind(p))
    })?;

    let file_name = args
        .recipe
        .file_name()
        .ok_or_else(|| io("the recipe path has no file name".to_string()))?;
    model.save_with_fields(&tmp.join(file_name))?;
    let mut warnings = Vec::new();
    if args.surfaces {
        let dir = tmp.join("surfaces");
        std::fs::create_dir_all(&dir)
            .map_err(|e| io(format!("cannot make {}: {e}", dir.display())))?;
        let mut used = HashSet::new();
        let strat = model.stratigraphic_surfaces(None, false, None)?.surfaces;
        write_surfaces(strat, &dir, &mut used, &mut warnings).map_err(io)?;
        let fault = model.fault_surfaces(None, None)?.surfaces;
        write_surfaces(fault, &dir, &mut used, &mut warnings).map_err(io)?;
    }
    if args.block_model {
        let cells = match args.cells.as_deref() {
            Some([x, y, z]) => Some([*x, *y, *z]),
            _ => None,
        };
        let block = model
            .block_model(&BlockModelRequest {
                cells,
                features: vec![],
                displacement: false,
            })?
            .block_model;
        let (_, warning) = write_object(&ModelObject::BlockModel(block), &tmp.join("block_model"))
            .map_err(|e| io(format!("block_model: {e}")))?;
        if let Some(warning) = warning {
            warnings.push(warning.to_string());
        }
    }
    Ok((report, warnings))
}

/// Run `loop-model build`. Return the exit code.
pub fn run(
    args: &BuildArgs,
    cancel: &AtomicBool,
    poll: Option<&(dyn Fn() -> bool + Sync)>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let tmp = match output::prepare(&args.out, args.force) {
        Ok(tmp) => tmp,
        Err(text) => {
            let _ = writeln!(err, "error: {text}");
            return 2;
        }
    };
    let start = Instant::now();
    let (report, writer_warnings) = match build_files(args, &tmp, cancel, poll, err) {
        Ok(result) => result,
        Err(error) => {
            output::discard(&tmp);
            if matches!(error, ModelError::Cancelled { .. }) {
                let _ = writeln!(err, "cancelled");
                return 130;
            }
            let text = error.to_string().replace('\n', " ");
            let _ = writeln!(err, "error: {text}");
            return 2;
        }
    };
    let seconds = start.elapsed().as_secs_f64();
    if let Err(text) = output::commit(&tmp, &args.out) {
        output::discard(&tmp);
        let _ = writeln!(err, "error: {text}");
        return 2;
    }

    let mut warnings = report.warnings.clone();
    warnings.extend(writer_warnings);
    let incomplete = !report.blocked.is_empty() || !report.not_built_events.is_empty();
    let written = if args.json {
        let summary = json!({
            "status": if incomplete { "incomplete" } else { "ok" },
            "built": report.built,
            "blocked": report.blocked,
            "not_built_events": report.not_built_events,
            "warnings": warnings,
            "seconds": seconds,
            "output": args.out.display().to_string(),
            "report": update_report(&report),
        });
        writeln!(out, "{summary}")
    } else {
        let mut text = format!("built: {}\n", report.built.join(", "));
        if !report.blocked.is_empty() {
            text += &format!("blocked: {}\n", report.blocked.join(", "));
        }
        if !report.not_built_events.is_empty() {
            text += &format!("not built events: {}\n", report.not_built_events.join(", "));
        }
        text += &format!("warnings: {}\n", warnings.len());
        for warning in &warnings {
            text += &format!("  {warning}\n");
        }
        text += &format!("time: {seconds:.2} s\n");
        write!(out, "{text}")
    };
    if let Err(e) = written {
        let _ = writeln!(err, "error: cannot write the summary: {e}");
        return 2;
    }
    if incomplete { 1 } else { 0 }
}
