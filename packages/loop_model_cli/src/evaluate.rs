//! The `evaluate` command of `loop-model`.

use std::fs::File;
use std::io::{BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::error::ModelError;
use loop_model_core::progress::{ProgressEvent, UpdateControl};
use npyz::WriterBuilder;

use crate::args::EvaluateArgs;

/// What `--what` asks for.
enum What {
    Value(String),
    Gradient(String),
    Ids,
    Displacement,
    FaultDisplacement(String),
}

/// The file formats of the points and of the result.
#[derive(Clone, Copy, PartialEq)]
enum Format {
    Csv,
    Npy,
}

/// The result columns of an evaluation.
enum Columns {
    /// One `f64` for each point.
    Real(Vec<f64>),
    /// Three `f64` for each point.
    Vector(Vec<[f64; 3]>),
    /// One `i64` for each point.
    Ids(Vec<i64>),
}

/// Read the value of `--what`.
fn parse_what(text: &str) -> Result<What, String> {
    let bad = || {
        format!(
            "bad --what '{text}': use value:<feature>, gradient:<feature>, ids, displacement \
             or displacement:<fault>"
        )
    };
    let named = |name: &str| {
        if name.is_empty() {
            Err(bad())
        } else {
            Ok(name.to_string())
        }
    };
    match text.split_once(':') {
        Some(("value", name)) => named(name).map(What::Value),
        Some(("gradient", name)) => named(name).map(What::Gradient),
        Some(("displacement", name)) => named(name).map(What::FaultDisplacement),
        None if text == "ids" => Ok(What::Ids),
        None if text == "displacement" => Ok(What::Displacement),
        _ => Err(bad()),
    }
}

/// The format of a file from its suffix.
fn format_of(path: &Path) -> Result<Format, String> {
    match path.extension().and_then(|e| e.to_str()) {
        Some("csv") => Ok(Format::Csv),
        Some("npy") => Ok(Format::Npy),
        _ => Err(format!(
            "{}: the suffix must be .csv or .npy",
            path.display()
        )),
    }
}

/// Read the points of a CSV file.
fn read_csv(path: &Path) -> Result<Vec<[f64; 3]>, String> {
    let fail = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let mut reader = csv::Reader::from_path(path).map_err(|e| fail(&e))?;
    let headers = reader.headers().map_err(|e| fail(&e))?.clone();
    let column = |name: &str| {
        headers
            .iter()
            .position(|h| h.trim() == name)
            .ok_or_else(|| format!("{}: no column {name}", path.display()))
    };
    let columns = [column("X")?, column("Y")?, column("Z")?];
    let mut points = Vec::new();
    for (row, record) in reader.records().enumerate() {
        let record = record.map_err(|e| fail(&e))?;
        let mut point = [0.0; 3];
        for (k, &c) in columns.iter().enumerate() {
            let field = record.get(c).unwrap_or("").trim();
            point[k] = field.parse::<f64>().map_err(|_| {
                format!(
                    "{}: row {}: '{field}' is not a number",
                    path.display(),
                    row + 2
                )
            })?;
        }
        points.push(point);
    }
    Ok(points)
}

/// Read the points of a `.npy` file: `f64`, shape `[N, 3]`, C order.
fn read_npy(path: &Path) -> Result<Vec<[f64; 3]>, String> {
    let fail = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let file = File::open(path).map_err(|e| fail(&e))?;
    let npy = npyz::NpyFile::new(BufReader::new(file)).map_err(|e| fail(&e))?;
    let shape = npy.shape().to_vec();
    if shape.len() != 2 || shape[1] != 3 {
        return Err(fail(&format!("the shape must be [N, 3], not {shape:?}")));
    }
    if npy.order() != npyz::Order::C {
        return Err(fail(&"the array must be in C order"));
    }
    let flat: Vec<f64> = npy
        .into_vec::<f64>()
        .map_err(|_| fail(&"the type must be float64"))?;
    Ok(flat.as_chunks::<3>().0.to_vec())
}

/// Write a CSV result: the header `X,Y,Z,<names>` and a row for each point.
fn write_csv(
    file: &mut dyn Write,
    points: &[[f64; 3]],
    names: &[&str],
    column: impl Fn(usize) -> Vec<String>,
) -> std::io::Result<()> {
    writeln!(file, "X,Y,Z,{}", names.join(","))?;
    for (i, p) in points.iter().enumerate() {
        write!(file, "{},{},{}", p[0], p[1], p[2])?;
        for cell in column(i) {
            write!(file, ",{cell}")?;
        }
        writeln!(file)?;
    }
    Ok(())
}

/// Write a `.npy` result with the shape `[N]` or `[N, 3]`.
fn write_npy(file: &mut dyn Write, columns: &Columns) -> std::io::Result<()> {
    match columns {
        Columns::Real(v) => {
            let mut w = npyz::WriteOptions::new()
                .default_dtype()
                .shape(&[v.len() as u64])
                .writer(file)
                .begin_nd()?;
            w.extend(v.iter().copied())?;
            w.finish()
        }
        Columns::Ids(v) => {
            let mut w = npyz::WriteOptions::new()
                .default_dtype()
                .shape(&[v.len() as u64])
                .writer(file)
                .begin_nd()?;
            w.extend(v.iter().copied())?;
            w.finish()
        }
        Columns::Vector(v) => {
            let mut w = npyz::WriteOptions::new()
                .default_dtype()
                .shape(&[v.len() as u64, 3])
                .writer(file)
                .begin_nd()?;
            w.extend(v.iter().flatten().copied())?;
            w.finish()
        }
    }
}

/// Write the result to `<out>.tmp-<pid>` and rename it to `out`.
fn write_result(
    out: &Path,
    format: Format,
    points: &[[f64; 3]],
    names: &[&str],
    columns: &Columns,
    stop: &dyn Fn() -> bool,
) -> Result<bool, String> {
    let mut name = out
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_default();
    name.push(format!(".tmp-{}", std::process::id()));
    let tmp: PathBuf = out.with_file_name(name);
    let written = (|| -> std::io::Result<()> {
        let mut file = BufWriter::new(File::create(&tmp)?);
        match (format, columns) {
            (Format::Npy, _) => write_npy(&mut file, columns)?,
            (Format::Csv, Columns::Real(v)) => {
                write_csv(&mut file, points, names, |i| vec![v[i].to_string()])?
            }
            (Format::Csv, Columns::Ids(v)) => {
                write_csv(&mut file, points, names, |i| vec![v[i].to_string()])?
            }
            (Format::Csv, Columns::Vector(v)) => write_csv(&mut file, points, names, |i| {
                v[i].iter().map(f64::to_string).collect()
            })?,
        }
        file.flush()
    })();
    if let Err(e) = written {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("cannot write {}: {e}", out.display()));
    }
    // A cancel before the rename leaves no result.
    if stop() {
        let _ = std::fs::remove_file(&tmp);
        return Ok(false);
    }
    std::fs::rename(&tmp, out).map(|()| true).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("cannot make {}: {e}", out.display())
    })
}

/// Run `update_with` when a feature that `what` needs is stale.
fn refresh(
    model: &mut Model,
    what: &What,
    cancel: &AtomicBool,
    poll: Option<&(dyn Fn() -> bool + Sync)>,
) -> Result<(), Failure> {
    let stale = model.stale();
    let needed = match what {
        What::Ids | What::Displacement => !stale.is_empty(),
        What::Value(name) | What::Gradient(name) | What::FaultDisplacement(name) => {
            stale.contains(name)
        }
    };
    if !needed {
        return Ok(());
    }
    let hook = move |_: &ProgressEvent| {
        if let Some(poll) = poll
            && poll()
        {
            cancel.store(true, Ordering::SeqCst);
        }
    };
    // The update needs more stack than the default of 2 MiB.
    std::thread::scope(|scope| {
        let model = &mut *model;
        let worker = std::thread::Builder::new()
            .stack_size(8 << 20)
            .spawn_scoped(scope, move || {
                model.update_with(UpdateControl {
                    progress: Some(&hook),
                    cancel: Some(cancel),
                })
            })
            .map_err(|e| Failure::Text(format!("cannot start the update thread: {e}")))?;
        match worker.join() {
            Ok(result) => result.map(|_| ()).map_err(Failure::Engine),
            Err(payload) => Err(Failure::Text(format!(
                "the engine panicked: {}",
                panic_text(&*payload)
            ))),
        }
    })
}

/// Why an evaluation stopped.
enum Failure {
    /// The engine gave an error.
    Engine(ModelError),
    /// A cancel was asked for.
    Cancelled,
    /// Any other error, as text.
    Text(String),
}

impl From<ModelError> for Failure {
    fn from(error: ModelError) -> Self {
        Failure::Engine(error)
    }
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

/// Evaluate `what` at `points`.
fn evaluate(model: &Model, what: &What, points: &[[f64; 3]]) -> Result<Columns, ModelError> {
    let flat: Vec<f64> = points.iter().flatten().copied().collect();
    Ok(match what {
        What::Value(name) => Columns::Real(model.evaluate_feature(name, &flat)?),
        What::Gradient(name) => Columns::Vector(model.evaluate_gradients(name, points)?),
        What::Ids => Columns::Ids(model.evaluate_ids(&flat)?),
        What::Displacement => Columns::Real(model.evaluate_displacement(&flat)?),
        What::FaultDisplacement(name) => {
            Columns::Real(model.evaluate_fault_displacement(name, &flat)?)
        }
    })
}

/// The column names of a CSV result of `what`.
fn csv_names(what: &What) -> &'static [&'static str] {
    match what {
        What::Value(_) => &["value"],
        What::Gradient(_) => &["gx", "gy", "gz"],
        What::Ids => &["unit_id"],
        What::Displacement | What::FaultDisplacement(_) => &["displacement"],
    }
}

/// Run `loop-model evaluate`. Return the exit code.
pub fn run(
    args: &EvaluateArgs,
    cancel: &AtomicBool,
    poll: Option<&(dyn Fn() -> bool + Sync)>,
    _out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let usage = |err: &mut dyn Write, text: String| {
        let _ = writeln!(err, "error: {}", text.replace('\n', " "));
        2
    };
    let what = match parse_what(&args.what) {
        Ok(what) => what,
        Err(text) => return usage(err, text),
    };
    let (in_format, out_format) = match (format_of(&args.points), format_of(&args.out)) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(text), _) | (_, Err(text)) => return usage(err, text),
    };
    let points = match in_format {
        Format::Csv => read_csv(&args.points),
        Format::Npy => read_npy(&args.points),
    };
    let points = match points {
        Ok(points) => points,
        Err(text) => return usage(err, text),
    };
    let options = LoadOptions {
        solved_fields: true,
        threads: args.threads.unwrap_or(LoadOptions::default().threads),
    };
    let loaded = Model::from_recipe_file(
        &args.recipe,
        Arc::new(loop_interpolation_core::StandardFactory),
        options,
    );
    let result = loaded.map_err(Failure::from).and_then(|mut model| {
        // A cancel before the update is not lost: the update clears the flag at its start.
        if stopped(cancel, poll) {
            return Err(Failure::Cancelled);
        }
        refresh(&mut model, &what, cancel, poll)?;
        if stopped(cancel, poll) {
            return Err(Failure::Cancelled);
        }
        evaluate(&model, &what, &points).map_err(Failure::from)
    });
    let columns = match result {
        Ok(columns) => columns,
        Err(Failure::Engine(ModelError::Cancelled { .. }) | Failure::Cancelled) => {
            let _ = writeln!(err, "cancelled");
            return 130;
        }
        Err(Failure::Engine(error)) => return usage(err, error.to_string()),
        Err(Failure::Text(text)) => return usage(err, text),
    };
    let stop = || stopped(cancel, poll);
    match write_result(
        &args.out,
        out_format,
        &points,
        csv_names(&what),
        &columns,
        &stop,
    ) {
        Ok(true) => 0,
        Ok(false) => {
            let _ = writeln!(err, "cancelled");
            130
        }
        Err(text) => usage(err, text),
    }
}
