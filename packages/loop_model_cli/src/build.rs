//! The `build` command of `loop-model`.

use std::collections::HashSet;
use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

use loop_io_core::{ModelObject, Surface, vtk::write_object};
use loop_model_core::api::{LoadOptions, Model, UpdateReport};
use loop_model_core::error::ModelError;
use loop_model_core::progress::{ProgressEvent, Stage, UpdateControl};
use loop_model_core::report_json::update_report;
use loop_model_core::surfaces::{BlockModelRequest, SkipReason, Skipped};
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

/// The error of `build_files`: an engine error, or a file system step that failed.
enum BuildError {
    /// The engine gave an error.
    Engine(ModelError),
    /// A file system step failed. The text names the final output path.
    Io(String),
    /// The cancel flag is set, or the poll function asked to stop.
    Cancelled,
    /// The update thread panicked. The text is the panic message.
    Panic(String),
}

/// True when a cancel was asked for: the flag is set, or the poll function says so.
fn stopped(cancel: &AtomicBool, poll: Option<&(dyn Fn() -> bool + Sync)>) -> bool {
    cancel.load(Ordering::SeqCst) || poll.is_some_and(|poll| poll())
}

/// The text of a panic payload.
fn panic_text(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown panic".to_string())
}

impl From<ModelError> for BuildError {
    fn from(error: ModelError) -> Self {
        BuildError::Engine(error)
    }
}

/// The text of an error on one line.
fn one_line(error: &ModelError) -> String {
    error.to_string().replace('\n', " ")
}

/// True for an error that says a feature or an event is not built.
fn is_not_built(error: &ModelError) -> bool {
    matches!(
        error,
        ModelError::Blocked { .. } | ModelError::UnsupportedEvents { .. }
    )
}

/// Take the result of a step. A "not built" error becomes a warning and gives `None`.
fn or_warn<T>(
    step: &str,
    result: Result<T, ModelError>,
    warnings: &mut Vec<String>,
) -> Result<Option<T>, BuildError> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if is_not_built(&error) => {
            warnings.push(format!("{step}: {}", one_line(&error)));
            Ok(None)
        }
        Err(error) => Err(error.into()),
    }
}

/// Load, update and write the model. Return the report and the warnings of the writers.
fn build_files(
    args: &BuildArgs,
    tmp: &Path,
    cancel: &AtomicBool,
    poll: Option<&(dyn Fn() -> bool + Sync)>,
    err: &mut dyn Write,
) -> Result<(UpdateReport, Vec<String>), BuildError> {
    let options = LoadOptions {
        solved_fields: !args.no_saved_fields,
        threads: args.threads.unwrap_or(LoadOptions::default().threads),
    };
    let mut model = Model::from_recipe_file(
        &args.recipe,
        Arc::new(loop_interpolation_core::StandardFactory),
        options,
    )?;
    // A cancel before the update is not lost: the update clears the flag at its start.
    if stopped(cancel, poll) {
        return Err(BuildError::Cancelled);
    }
    // `err` is not `Sync`, so the hook sends the lines to this thread, which writes them
    // while the update runs on a second thread. The loop ends when the worker drops the hook.
    let (sender, receiver) = std::sync::mpsc::channel::<String>();
    let show = args.progress;
    let report = std::thread::scope(|scope| {
        let model = &mut model;
        // The update needs more stack than the default of 2 MiB.
        let worker = std::thread::Builder::new()
            .stack_size(8 * 1024 * 1024)
            .spawn_scoped(scope, move || {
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
                };
                model.update_with(UpdateControl {
                    progress: Some(&hook),
                    cancel: Some(cancel),
                })
            })
            .map_err(|e| {
                BuildError::Io(format!(
                    "cannot start the update thread for {}: {e}",
                    args.out.display()
                ))
            })?;
        // This thread called `run`, so it polls here. A signal check of Python works
        // only on the thread of the caller.
        loop {
            match receiver.recv_timeout(Duration::from_millis(50)) {
                Ok(line) => {
                    let _ = writeln!(err, "{line}");
                }
                Err(RecvTimeoutError::Timeout) => {
                    if let Some(poll) = poll
                        && poll()
                    {
                        cancel.store(true, Ordering::SeqCst);
                    }
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        match worker.join() {
            Ok(result) => Ok(result),
            Err(payload) => Err(BuildError::Panic(panic_text(&*payload))),
        }
    })??;
    if stopped(cancel, poll) {
        return Err(BuildError::Cancelled);
    }

    let io = |reason: String| BuildError::Io(format!("{}: {reason}", args.out.display()));
    let file_name = args
        .recipe
        .file_name()
        .ok_or_else(|| io("the recipe path has no file name".to_string()))?;
    let recipe_path = tmp.join(file_name);
    let mut warnings = Vec::new();
    // Each write step checks for a cancel first.
    if stopped(cancel, poll) {
        return Err(BuildError::Cancelled);
    }
    if report.blocked.is_empty() && report.not_built_events.is_empty() {
        model.save_with_fields(&recipe_path)?;
    } else {
        // The solved fields are not complete. Write the recipe and the data only.
        match model.save_with_fields(&recipe_path) {
            Ok(()) => {}
            Err(error) if is_not_built(&error) => {
                model.save(&recipe_path)?;
                warnings.push(format!("solved fields not written: {}", one_line(&error)));
            }
            Err(error) => return Err(error.into()),
        }
    }
    if args.surfaces {
        if stopped(cancel, poll) {
            return Err(BuildError::Cancelled);
        }
        let dir = tmp.join("surfaces");
        std::fs::create_dir_all(&dir)
            .map_err(|e| io(format!("cannot make the surfaces folder: {e}")))?;
        let mut used = HashSet::new();
        if let Some(found) = or_warn(
            "stratigraphic surfaces",
            model.stratigraphic_surfaces(None, false, None),
            &mut warnings,
        )? {
            left_out(&found.skipped, &mut warnings);
            write_surfaces(found.surfaces, &dir, &mut used, &mut warnings).map_err(io)?;
        }
        if let Some(found) = or_warn(
            "fault surfaces",
            model.fault_surfaces(None, None),
            &mut warnings,
        )? {
            left_out(&found.skipped, &mut warnings);
            write_surfaces(found.surfaces, &dir, &mut used, &mut warnings).map_err(io)?;
        }
    }
    if args.block_model {
        if stopped(cancel, poll) {
            return Err(BuildError::Cancelled);
        }
        let cells = match args.cells.as_deref() {
            Some([x, y, z]) => Some([*x, *y, *z]),
            _ => None,
        };
        let request = BlockModelRequest {
            cells,
            features: vec![],
            displacement: false,
        };
        if let Some(found) = or_warn("block model", model.block_model(&request), &mut warnings)? {
            left_out(&found.skipped, &mut warnings);
            let (_, warning) = write_object(
                &ModelObject::BlockModel(found.block_model),
                &tmp.join("block_model"),
            )
            .map_err(|e| io(format!("block_model: {e}")))?;
            if let Some(warning) = warning {
                warnings.push(warning.to_string());
            }
        }
    }
    Ok((report, warnings))
}

/// Add one warning for each feature that a surface or block model request left out (spec
/// 027 `skipped`): "left out: <feature>[ unit <unit>][ value <value>]: <reason>".
fn left_out(skipped: &[Skipped], warnings: &mut Vec<String>) {
    for skip in skipped {
        let mut text = format!("left out: {}", skip.feature);
        if let Some(unit) = &skip.unit {
            text += &format!(" unit {unit}");
        }
        if let Some(value) = skip.value {
            text += &format!(" value {value}");
        }
        let reason = match skip.reason {
            SkipReason::NoSurface => "no surface at the value",
            SkipReason::NoValues => "no finite value on the grid",
            SkipReason::NoBoundary => "the unit boundary has no value",
            SkipReason::Blocked => "the feature is blocked",
            SkipReason::NotBuilt => "the feature is not built",
        };
        warnings.push(format!("{text}: {reason}"));
    }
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
            let text = match error {
                BuildError::Engine(ModelError::Cancelled { .. }) | BuildError::Cancelled => {
                    let _ = writeln!(err, "cancelled");
                    return 130;
                }
                BuildError::Panic(text) => format!("the engine panicked: {text}"),
                BuildError::Engine(error) => one_line(&error),
                BuildError::Io(text) => text,
            };
            let _ = writeln!(err, "error: {text}");
            return 2;
        }
    };
    let seconds = start.elapsed().as_secs_f64();
    if stopped(cancel, poll) {
        output::discard(&tmp);
        let _ = writeln!(err, "cancelled");
        return 130;
    }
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
