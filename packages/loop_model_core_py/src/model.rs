//! The Python class `Model`: one engine model that Python edits, updates and evaluates.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use ::loop_model_core::data::VectorType;
use ::loop_model_core::orientation;
use ::loop_model_core::report_json;
use ::loop_model_core::{
    BlockModelRequest, DataTarget, Isovalues, LoadOptions, Model, ModelError, ProgressEvent,
    RawTable, SkipReason, Skipped, Stage, SurfaceResult, UpdateControl, edit_json,
};
use loop_io_core::{Association, DataArray, Values};
use numpy::{Element, PyArray1, PyArrayMethods};
use pyo3::exceptions::{PyRuntimeError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyType};

use crate::errors::{EnginePanicError, guarded, to_py};
use crate::values;

/// The text of the error for a copy or a pickle of a model.
const COPY_TEXT: &str = "a Model cannot be copied or pickled; save it with Model.save(path) and load the file with Model.from_file(path)";

/// The text of the error for a model that a panic broke.
const PANIC_TEXT: &str = "the engine panicked in an earlier call; load the model again";

/// The state of the running update. Python reads it with `Model.progress()`.
#[derive(Clone, Default)]
struct ProgressInfo {
    running: bool,
    feature: Option<String>,
    started: usize,
    finished: usize,
}

thread_local! {
    /// True while this thread runs the Python progress function of an update.
    static IN_PROGRESS_FN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Set `IN_PROGRESS_FN` for the life of the guard.
struct ProgressFnGuard;

impl ProgressFnGuard {
    fn enter() -> Self {
        IN_PROGRESS_FN.with(|f| f.set(true));
        Self
    }
}

impl Drop for ProgressFnGuard {
    fn drop(&mut self) {
        IN_PROGRESS_FN.with(|f| f.set(false));
    }
}

/// Lock a mutex. A poisoned lock gives its data.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The factory of the interpolation methods.
fn factory() -> Arc<loop_interpolation_core::StandardFactory> {
    Arc::new(loop_interpolation_core::StandardFactory)
}

/// A model of the engine.
///
/// Make it with `Model.from_file`, `Model.from_text` or `Model.from_dict`.
#[pyclass(name = "Model", module = "loop_model_core", frozen)]
pub struct PyModel {
    /// `None` after a panic.
    inner: Mutex<Option<Model>>,
    /// Shared with the update. It is read without the model lock.
    progress: Arc<Mutex<ProgressInfo>>,
    cancel: Arc<AtomicBool>,
}

/// Convert a JSON value to a Python object.
fn json_to_py<'py>(py: Python<'py>, value: &serde_json::Value) -> PyResult<Bound<'py, PyAny>> {
    let text = serde_json::to_string(value)
        .map_err(|e| PyValueError::new_err(format!("cannot write the JSON: {e}")))?;
    py.import("json")?.call_method1("loads", (text,))
}

/// Make flat points into rows of three.
fn rows3(flat: &[f64]) -> Vec<[f64; 3]> {
    flat.as_chunks::<3>().0.to_vec()
}

/// Make a numpy array of `n` rows and `columns` columns from flat values.
fn matrix<'py, T: Element>(
    py: Python<'py>,
    flat: Vec<T>,
    columns: usize,
) -> PyResult<Bound<'py, PyAny>> {
    let n = flat.len() / columns.max(1);
    let array = PyArray1::from_vec(py, flat);
    if columns > 1 {
        Ok(array.reshape([n, columns])?.into_any())
    } else {
        Ok(array.into_any())
    }
}

/// The name of a skip reason.
fn reason_name(reason: &SkipReason) -> &'static str {
    match reason {
        SkipReason::NoSurface => "no_surface",
        SkipReason::NoValues => "no_values",
        SkipReason::NoBoundary => "no_boundary",
        SkipReason::Blocked => "blocked",
        SkipReason::NotBuilt => "not_built",
    }
}

/// Make the list of the skipped surfaces.
fn skipped_list<'py>(py: Python<'py>, skipped: &[Skipped]) -> PyResult<Bound<'py, PyList>> {
    let list = PyList::empty(py);
    for s in skipped {
        let d = PyDict::new(py);
        d.set_item("feature", &s.feature)?;
        d.set_item("unit", &s.unit)?;
        d.set_item("value", s.value)?;
        d.set_item("reason", reason_name(&s.reason))?;
        list.append(d)?;
    }
    Ok(list)
}

/// Put the arrays of an object into the three dicts `data`, `association` and `value_maps`.
fn arrays_into<'py>(
    py: Python<'py>,
    arrays: &[DataArray],
    target: &Bound<'py, PyDict>,
) -> PyResult<()> {
    let data = PyDict::new(py);
    let association = PyDict::new(py);
    let maps = PyDict::new(py);
    for a in arrays {
        let c = a.components;
        let values: Bound<'py, PyAny> = match &a.values {
            Values::Float(v) => matrix(py, v.clone(), c)?,
            Values::Integer(v) => matrix(py, v.clone(), c)?,
            Values::Text(v) => PyList::new(py, v)?.into_any(),
        };
        data.set_item(&a.name, values)?;
        let kind = match a.association {
            Association::Vertex => "vertex",
            Association::Cell => "cell",
            Association::Object => "object",
        };
        association.set_item(&a.name, kind)?;
        if let Some(entries) = &a.value_map {
            let list = PyList::empty(py);
            for e in entries {
                let d = PyDict::new(py);
                d.set_item("id", e.id)?;
                d.set_item("name", &e.name)?;
                d.set_item("colour", e.colour.to_vec())?;
                list.append(d)?;
            }
            maps.set_item(&a.name, list)?;
        }
    }
    target.set_item("data", data)?;
    target.set_item("association", association)?;
    target.set_item("value_maps", maps)?;
    Ok(())
}

/// Make the surface dict from a surface result.
fn surface_dict<'py>(py: Python<'py>, result: &SurfaceResult) -> PyResult<Bound<'py, PyDict>> {
    let surfaces = PyList::empty(py);
    for s in &result.surfaces {
        let d = PyDict::new(py);
        d.set_item("name", &s.name)?;
        let vertices: Vec<f64> = s.vertices.iter().flatten().copied().collect();
        d.set_item("vertices", matrix(py, vertices, 3)?)?;
        let triangles: Vec<u32> = s.triangles.iter().flatten().copied().collect();
        d.set_item("triangles", matrix(py, triangles, 3)?)?;
        arrays_into(py, &s.data, &d)?;
        surfaces.append(d)?;
    }
    let out = PyDict::new(py);
    out.set_item("surfaces", surfaces)?;
    out.set_item("skipped", skipped_list(py, &result.skipped)?)?;
    out.set_item("stale", &result.stale)?;
    Ok(out)
}

impl PyModel {
    fn make(model: Model) -> Self {
        Self {
            inner: Mutex::new(Some(model)),
            progress: Arc::new(Mutex::new(ProgressInfo::default())),
            cancel: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Make a model without the Python lock.
    fn load(
        py: Python<'_>,
        work: impl FnOnce() -> Result<Model, ModelError> + Send,
    ) -> PyResult<Self> {
        let made = py.detach(|| guarded(work));
        match made {
            Ok(Ok(model)) => Ok(Self::make(model)),
            Ok(Err(e)) => Err(to_py(&e)),
            Err(text) => Err(EnginePanicError::new_err(text)),
        }
    }

    /// Run `f` on the model without the Python lock. The model lock is taken inside.
    /// A panic breaks the model: the next call gives `EnginePanicError`.
    fn call<T: Send>(
        &self,
        py: Python<'_>,
        f: impl FnOnce(&mut Model) -> Result<T, ModelError> + Send,
    ) -> PyResult<T> {
        // The update holds the model lock. A call from its progress function would wait
        // for ever. A call from another thread waits, as the lock gives.
        if IN_PROGRESS_FN.with(std::cell::Cell::get) {
            return Err(PyRuntimeError::new_err(
                "the model is in an update; only progress() and cancel() can be called from the progress function",
            ));
        }
        let done = py.detach(|| {
            let mut guard = lock(&self.inner);
            let Some(model) = guard.as_mut() else {
                return Err(PANIC_TEXT.to_string());
            };
            match guarded(|| f(model)) {
                Ok(result) => Ok(result),
                Err(text) => {
                    *guard = None;
                    Err(text)
                }
            }
        });
        match done {
            Ok(Ok(value)) => Ok(value),
            Ok(Err(e)) => Err(to_py(&e)),
            Err(text) => Err(EnginePanicError::new_err(text)),
        }
    }
}

#[pymethods]
impl PyModel {
    #[new]
    #[pyo3(signature = (*_args, **_kwargs))]
    fn new(
        _args: &Bound<'_, pyo3::types::PyTuple>,
        _kwargs: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<Self> {
        Err(PyTypeError::new_err(
            "use Model.from_file, Model.from_text or Model.from_dict",
        ))
    }

    /// Make a model from a recipe file.
    #[classmethod]
    #[pyo3(signature = (path, *, solved_fields=true, threads=1))]
    fn from_file(
        _cls: &Bound<'_, PyType>,
        py: Python<'_>,
        path: PathBuf,
        solved_fields: bool,
        threads: usize,
    ) -> PyResult<Self> {
        let opts = LoadOptions {
            solved_fields,
            threads,
        };
        Self::load(py, move || Model::from_recipe_file(&path, factory(), opts))
    }

    /// Make a model from recipe text.
    #[classmethod]
    #[pyo3(signature = (text, *, format="yaml", base=None, threads=1))]
    fn from_text(
        _cls: &Bound<'_, PyType>,
        py: Python<'_>,
        text: String,
        format: &str,
        base: Option<PathBuf>,
        threads: usize,
    ) -> PyResult<Self> {
        let json = match format {
            "yaml" => false,
            "json" => true,
            other => {
                return Err(PyValueError::new_err(format!(
                    "format must be 'yaml' or 'json'; got '{other}'"
                )));
            }
        };
        Self::from_str_in(py, &text, json, base, threads)
    }

    /// Make a model from a recipe mapping.
    #[classmethod]
    #[pyo3(signature = (recipe, *, base=None, threads=1))]
    fn from_dict(
        _cls: &Bound<'_, PyType>,
        py: Python<'_>,
        recipe: &Bound<'_, PyAny>,
        base: Option<PathBuf>,
        threads: usize,
    ) -> PyResult<Self> {
        let text = values::to_json_text(py, recipe)?;
        Self::from_str_in(py, &text, true, base, threads)
    }

    /// Build the stale features. `progress` is called with a dict for each event.
    #[pyo3(signature = (progress=None))]
    fn update<'py>(
        &self,
        py: Python<'py>,
        progress: Option<Py<PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let first_error: Mutex<Option<PyErr>> = Mutex::new(None);
        let info = &self.progress;
        let cancel = &*self.cancel;
        let on_event = |event: &ProgressEvent| {
            {
                let mut p = lock(info);
                p.feature = Some(event.feature.clone());
                match event.stage {
                    Stage::Start => p.started = event.index,
                    Stage::End => p.finished = event.index,
                }
            }
            let Some(function) = &progress else { return };
            if lock(&first_error).is_some() {
                return;
            }
            let called = Python::attach(|py| -> PyResult<()> {
                let d = PyDict::new(py);
                d.set_item("feature", &event.feature)?;
                let stage = match event.stage {
                    Stage::Start => "start",
                    Stage::End => "end",
                };
                d.set_item("stage", stage)?;
                d.set_item("index", event.index)?;
                d.set_item("seconds", event.seconds)?;
                let _in_function = ProgressFnGuard::enter();
                function.call1(py, (d,))?;
                Ok(())
            });
            if let Err(e) = called {
                lock(&first_error).get_or_insert(e);
                cancel.store(true, Ordering::SeqCst);
            }
        };
        let result = self.call(py, |model| {
            // Remove an old cancel. This is inside the model lock, so a second update does not
            // remove the cancel of the first. It is before `running` is true, so a caller
            // that sees `running` can cancel.
            cancel.store(false, Ordering::SeqCst);
            // The info is reset inside the model lock. A second update does not reset
            // the info of the first.
            *lock(info) = ProgressInfo {
                running: true,
                ..ProgressInfo::default()
            };
            // The flag is false after the call, also when the update panics.
            struct Running<'a>(&'a Mutex<ProgressInfo>);
            impl Drop for Running<'_> {
                fn drop(&mut self) {
                    lock(self.0).running = false;
                }
            }
            let _running = Running(info);
            // The update needs more stack than a Python thread can have: use 8 MiB.
            std::thread::scope(|scope| {
                let worker = std::thread::Builder::new()
                    .stack_size(8 << 20)
                    .spawn_scoped(scope, || {
                        let control = UpdateControl {
                            progress: Some(&on_event),
                            cancel: Some(cancel),
                        };
                        model.update_with(control)
                    })
                    .map_err(|e| ModelError::Edit {
                        reason: format!("cannot start the update thread: {e}"),
                    })?;
                match worker.join() {
                    Ok(result) => result,
                    Err(payload) => std::panic::resume_unwind(payload),
                }
            })
        });
        let raised = lock(&first_error).take();
        match (result, raised) {
            (Ok(result), None) => json_to_py(py, &report_json::update_report(&result)),
            (Ok(result), Some(e)) => {
                // The exception came at the end of the last solve. The update is committed.
                let text = e.value(py).str().map(|t| t.to_string()).unwrap_or_default();
                let kind = e
                    .get_type(py)
                    .name()
                    .map(|t| t.to_string())
                    .unwrap_or_default();
                let mut report = report_json::update_report(&result);
                let warning = format!(
                    "the progress function raised at the end of the last solve; the update is committed: {kind}: {text}"
                );
                match report.get_mut("warnings").and_then(|w| w.as_array_mut()) {
                    Some(list) => list.push(warning.into()),
                    None => report["warnings"] = serde_json::json!([warning]),
                }
                json_to_py(py, &report)
            }
            (Err(_), Some(e)) => Err(e),
            (Err(e), None) => Err(e),
        }
    }

    /// The state of the running update. It does not wait for the model lock.
    fn progress<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let p = lock(&self.progress).clone();
        let d = PyDict::new(py);
        d.set_item("running", p.running)?;
        d.set_item("feature", p.feature)?;
        d.set_item("started", p.started)?;
        d.set_item("finished", p.finished)?;
        Ok(d)
    }

    /// Ask the running update to stop. It also stops in the middle of a solve.
    fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    /// Edit the model. Returns the effect on each feature, in impact order.
    #[pyo3(signature = (kind, **args))]
    fn edit<'py>(
        &self,
        py: Python<'py>,
        kind: &str,
        args: Option<&Bound<'py, PyDict>>,
    ) -> PyResult<Bound<'py, PyDict>> {
        let json_args = PyDict::new(py);
        let mut rows: Option<RawTable> = None;
        if let Some(args) = args {
            for (key, value) in args.iter() {
                let name: String = key.extract()?;
                let is_table = match (kind, name.as_str()) {
                    // A table, or `True` when the rows come from nowhere else.
                    ("data", "add") => !value.is_instance_of::<pyo3::types::PyBool>(),
                    ("add_feature", "data") => !value.is_none(),
                    ("history", "data") => {
                        !value.is_none()
                            && args.get_item("op")?.is_some_and(|op| {
                                op.extract::<String>().is_ok_and(|o| o == "insert")
                            })
                    }
                    _ => false,
                };
                if is_table {
                    rows = Some(values::to_raw_table(py, &value)?);
                    if name == "add" {
                        json_args.set_item("add", true)?;
                    }
                } else {
                    json_args.set_item(key, value)?;
                }
            }
        }
        let text = values::to_json_text(py, &json_args)?;
        let json: serde_json::Value = serde_json::from_str(&text)
            .map_err(|e| PyValueError::new_err(format!("cannot read the arguments: {e}")))?;
        let edit = edit_json::edit_from_json(kind, &json, rows)
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        let impact = self.call(py, |model| model.edit(edit))?;
        let out = PyDict::new(py);
        for (name, effect) in report_json::impact(&impact)["features"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|pair| Some((pair.get(0)?.as_str()?, pair.get(1)?.as_str()?)))
        {
            out.set_item(name, effect)?;
        }
        Ok(out)
    }

    /// The values of a feature at the points.
    fn evaluate<'py>(
        &self,
        py: Python<'py>,
        feature: &str,
        points: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let pts = values::points(py, points)?;
        let out = self.call(py, |m| m.evaluate_feature(feature, &pts))?;
        Ok(PyArray1::from_vec(py, out).into_any())
    }

    /// The gradients of a feature at the points.
    fn gradients<'py>(
        &self,
        py: Python<'py>,
        feature: &str,
        points: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let pts = rows3(&values::points(py, points)?);
        let out = self.call(py, |m| m.evaluate_gradients(feature, &pts))?;
        matrix(py, out.into_iter().flatten().collect::<Vec<f64>>(), 3)
    }

    /// The unit ids at the points.
    fn unit_ids<'py>(
        &self,
        py: Python<'py>,
        points: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let pts = values::points(py, points)?;
        let out = self.call(py, |m| m.evaluate_ids(&pts))?;
        Ok(PyArray1::from_vec(py, out).into_any())
    }

    /// The displacement at the points: of all faults, or of the fault `fault`.
    #[pyo3(signature = (points, fault=None))]
    fn displacement<'py>(
        &self,
        py: Python<'py>,
        points: &Bound<'py, PyAny>,
        fault: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let pts = values::points(py, points)?;
        let out = self.call(py, |m| match &fault {
            Some(name) => m.evaluate_fault_displacement(name, &pts),
            None => m.evaluate_displacement(&pts),
        })?;
        Ok(PyArray1::from_vec(py, out).into_any())
    }

    /// Save the recipe, the data and, with `fields`, the solved fields.
    #[pyo3(signature = (path, *, fields=true))]
    fn save(&self, py: Python<'_>, path: PathBuf, fields: bool) -> PyResult<()> {
        self.call(py, |m| {
            let path: &Path = &path;
            if fields {
                m.save_with_fields(path)
            } else {
                m.save(path)
            }
        })
    }

    /// Import strike, dip, polarity and old vector columns of a table (FR-017).
    #[staticmethod]
    #[pyo3(signature = (table, *, vector_type="gradient"))]
    fn import_orientations<'py>(
        py: Python<'py>,
        table: &Bound<'py, PyAny>,
        vector_type: &str,
    ) -> PyResult<Bound<'py, PyDict>> {
        let raw = values::to_raw_table(py, table)?;
        let kind = VectorType::parse(vector_type).ok_or_else(|| {
            PyValueError::new_err(format!(
                "vector_type must be normal, gradient or tangent, not '{vector_type}'"
            ))
        })?;
        let report = orientation::import_orientations(&raw, kind, "imported table")
            .map_err(|e| to_py(&e))?;
        values::from_raw_table(py, &report.table)
    }

    /// Export a table of the model with strike and dip (FR-020).
    #[pyo3(signature = (*, feature=None, unit=None))]
    fn export_orientations<'py>(
        &self,
        py: Python<'py>,
        feature: Option<String>,
        unit: Option<String>,
    ) -> PyResult<Bound<'py, PyDict>> {
        let (target, text) = match (feature, unit) {
            (Some(_), Some(_)) => {
                return Err(PyValueError::new_err("give feature or unit, not both"));
            }
            (Some(name), None) => {
                let text = format!("the feature {name}");
                (DataTarget::Feature(name), text)
            }
            (None, Some(name)) => {
                let text = format!("the unit {name}");
                (DataTarget::Unit(name), text)
            }
            (None, None) => (DataTarget::Model, "the model".to_string()),
        };
        let exported = self.call(py, |m| {
            let table = m
                .definition()
                .raw_data(&target)
                .ok_or_else(|| ModelError::Recipe {
                    path: "export_orientations".into(),
                    reason: format!("the model has no data table for {text}"),
                })?;
            orientation::export_orientations(table, &format!("{text} table"))
        })?;
        if exported.tangent_rows > 0 {
            let warnings = py.import("warnings")?;
            warnings.call_method1(
                "warn",
                (
                    format!(
                        "{} tangent rows have no strike and dip",
                        exported.tangent_rows
                    ),
                    py.get_type::<pyo3::exceptions::PyUserWarning>(),
                ),
            )?;
        }
        values::from_raw_table(py, &exported.table)
    }

    /// The recipe of the model. Each read gives a new copy.
    #[getter]
    fn recipe<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let text = self.call(py, |m| {
            serde_json::to_string(m.source()).map_err(|e| ModelError::Recipe {
                path: String::new(),
                reason: e.to_string(),
            })
        })?;
        py.import("json")?.call_method1("loads", (text,))
    }

    /// The history of the model, in the form of the recipe.
    #[getter]
    fn history<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.recipe(py)?.get_item("model")?.get_item("history")
    }

    /// The names of the stale features.
    #[getter]
    fn stale(&self, py: Python<'_>) -> PyResult<Vec<String>> {
        self.call(py, |m| Ok(m.stale()))
    }

    /// The revision of a feature.
    fn revision(&self, py: Python<'_>, feature: &str) -> PyResult<u64> {
        let revision = self.call(py, |m| Ok(m.revision(feature)))?;
        revision.ok_or_else(|| {
            to_py(&ModelError::UnknownFeature {
                name: feature.to_string(),
            })
        })
    }

    /// The boundary values of a group.
    fn boundary_values(&self, py: Python<'_>, group: &str) -> PyResult<Vec<f64>> {
        self.call(py, |m| m.boundary_values(group))
    }

    /// The isosurfaces of a feature.
    #[pyo3(signature = (feature, values=None, *, nodes=None))]
    fn isosurfaces<'py>(
        &self,
        py: Python<'py>,
        feature: &str,
        values: Option<&Bound<'py, PyAny>>,
        nodes: Option<[usize; 3]>,
    ) -> PyResult<Bound<'py, PyDict>> {
        let choice = match values {
            None => Isovalues::Mean,
            Some(v) if v.hasattr("__index__")? && !v.hasattr("__len__")? => {
                Isovalues::Count(v.extract()?)
            }
            Some(v) => {
                let numpy = py.import("numpy")?;
                let array = numpy.call_method1("asarray", (v, "float64"))?;
                Isovalues::Values(array.call_method0("ravel")?.extract()?)
            }
        };
        let result = self.call(py, |m| m.isosurfaces(feature, &choice, nodes))?;
        surface_dict(py, &result)
    }

    /// The stratigraphic surfaces.
    #[pyo3(signature = (units=None, *, tops=false, nodes=None))]
    fn stratigraphic_surfaces<'py>(
        &self,
        py: Python<'py>,
        units: Option<Vec<String>>,
        tops: bool,
        nodes: Option<[usize; 3]>,
    ) -> PyResult<Bound<'py, PyDict>> {
        let result = self.call(py, |m| {
            m.stratigraphic_surfaces(units.as_deref(), tops, nodes)
        })?;
        surface_dict(py, &result)
    }

    /// The fault surfaces.
    #[pyo3(signature = (faults=None, *, nodes=None))]
    fn fault_surfaces<'py>(
        &self,
        py: Python<'py>,
        faults: Option<Vec<String>>,
        nodes: Option<[usize; 3]>,
    ) -> PyResult<Bound<'py, PyDict>> {
        let result = self.call(py, |m| m.fault_surfaces(faults.as_deref(), nodes))?;
        surface_dict(py, &result)
    }

    /// A block model.
    #[pyo3(signature = (*, cells=None, features=Vec::new(), displacement=false))]
    fn block_model<'py>(
        &self,
        py: Python<'py>,
        cells: Option<[usize; 3]>,
        features: Vec<String>,
        displacement: bool,
    ) -> PyResult<Bound<'py, PyDict>> {
        let request = BlockModelRequest {
            cells,
            features,
            displacement,
        };
        let result = self.call(py, |m| m.block_model(&request))?;
        let b = &result.block_model;
        let d = PyDict::new(py);
        d.set_item("name", &b.name)?;
        d.set_item("origin", b.origin.to_vec())?;
        d.set_item("cell_sizes", b.cell_sizes.to_vec())?;
        d.set_item("cells", b.cells.to_vec())?;
        match &b.frame {
            Some(frame) => {
                d.set_item("frame_origin", frame.origin.to_vec())?;
                let flat: Vec<f64> = frame.rotation.iter().flatten().copied().collect();
                d.set_item("rotation", matrix(py, flat, 3)?)?;
            }
            None => {
                d.set_item("frame_origin", py.None())?;
                d.set_item("rotation", py.None())?;
            }
        }
        arrays_into(py, &b.data, &d)?;
        d.set_item("skipped", skipped_list(py, &result.skipped)?)?;
        d.set_item("stale", &result.stale)?;
        Ok(d)
    }

    fn __copy__(&self) -> PyResult<()> {
        Err(PyTypeError::new_err(COPY_TEXT))
    }

    fn __deepcopy__(&self, _memo: &Bound<'_, PyAny>) -> PyResult<()> {
        Err(PyTypeError::new_err(COPY_TEXT))
    }

    fn __reduce__(&self) -> PyResult<()> {
        Err(PyTypeError::new_err(COPY_TEXT))
    }

    fn __reduce_ex__(&self, _protocol: &Bound<'_, PyAny>) -> PyResult<()> {
        Err(PyTypeError::new_err(COPY_TEXT))
    }
}

impl PyModel {
    /// Make a model from recipe text. `base` is the folder for relative paths.
    fn from_str_in(
        py: Python<'_>,
        text: &str,
        json: bool,
        base: Option<PathBuf>,
        threads: usize,
    ) -> PyResult<Self> {
        let base = base.or_else(|| std::env::current_dir().ok());
        let opts = LoadOptions {
            solved_fields: true,
            threads,
        };
        Self::load(py, move || {
            Model::from_recipe_str(text, json, base.as_deref(), factory(), opts)
        })
    }
}
