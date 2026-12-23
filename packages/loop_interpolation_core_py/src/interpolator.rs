use std::sync::{Arc, Mutex};

use loop_common_core::evaluate::{RegionEvaluator, ScalarEvaluator, VectorEvaluator};
use loop_common_core::factory::{MethodFactory, SupportSpec};
use loop_common_core::interpolator::{Interpolator, SettingValue};
use loop_common_core::mesh::{Order, Orientation, TetraSupport};
use loop_common_core::observation::{Observation, ObservationKind};
use loop_common_core::support_constraint::{SupportConstraint, SupportConstraintKind};
use loop_interpolation_core::{CoreError, StandardFactory, StructuredGrid3D};
use numpy::ndarray::Array2;
use numpy::{PyArray1, PyArray2, PyReadonlyArray1, PyReadonlyArray2, PyReadonlyArrayDyn};
use pyo3::exceptions::{PyRuntimeError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::pyclass::{PyTraverseError, PyVisit};
use pyo3::types::{PyBool, PyDict, PyString};

use super::{map_err, report_dict};

type CallbackError = Arc<Mutex<Option<PyErr>>>;

struct Callback {
    function: Py<PyAny>,
    error: CallbackError,
}

impl Callback {
    fn evaluate<T>(
        &self,
        points: &[f64],
        read: impl FnOnce(Bound<'_, PyAny>) -> PyResult<Vec<T>>,
        expected: usize,
    ) -> Result<Vec<T>, CoreError> {
        Python::attach(|py| {
            let result = (|| {
                let points = xyz_array(py, points.to_vec());
                let values = read(self.function.bind(py).call1((points,))?)?;
                if values.len() != expected {
                    return Err(PyValueError::new_err(format!(
                        "support callback returned {} values, expected {expected}",
                        values.len()
                    )));
                }
                Ok(values)
            })();
            result.map_err(|error| {
                *self.error.lock().unwrap() = Some(error);
                CoreError::InvalidInput {
                    constraint: "support constraint".into(),
                    reason: "Python callback failed".into(),
                }
            })
        })
    }
}

impl ScalarEvaluator for Callback {
    fn values(&self, points: &[f64]) -> Vec<f64> {
        self.try_values(points).unwrap_or_default()
    }

    fn try_values(&self, points: &[f64]) -> Result<Vec<f64>, CoreError> {
        self.evaluate(points, |result| read_vector(&result), points.len() / 3)
    }
}

impl VectorEvaluator for Callback {
    fn vectors(&self, points: &[f64]) -> Vec<f64> {
        self.try_vectors(points).unwrap_or_default()
    }

    fn try_vectors(&self, points: &[f64]) -> Result<Vec<f64>, CoreError> {
        self.evaluate(
            points,
            |result| read_xyz("support callback output", result.extract()?),
            points.len(),
        )
    }
}

impl RegionEvaluator for Callback {
    fn contains(&self, points: &[f64]) -> Vec<bool> {
        self.try_contains(points).unwrap_or_default()
    }

    fn try_contains(&self, points: &[f64]) -> Result<Vec<bool>, CoreError> {
        self.evaluate(points, |result| read_vector(&result), points.len() / 3)
    }
}

fn read_vector<T: numpy::Element + Copy>(value: &Bound<'_, PyAny>) -> PyResult<Vec<T>> {
    let array = value.extract::<PyReadonlyArray1<'_, T>>()?;
    Ok(array.as_array().iter().copied().collect())
}

fn read_xyz(name: &str, array: PyReadonlyArrayDyn<'_, f64>) -> PyResult<Vec<f64>> {
    let array = array.as_array();
    match array.shape() {
        [n] if n.is_multiple_of(3) => {}
        [_, 3] => {}
        _ => {
            return Err(PyValueError::new_err(format!(
                "'{name}' must have shape (n, 3) or (3*n,)"
            )));
        }
    }
    Ok(array.iter().copied().collect())
}

fn xyz_array(py: Python<'_>, values: Vec<f64>) -> Bound<'_, PyArray2<f64>> {
    let shape = (values.len() / 3, 3);
    PyArray2::from_owned_array(py, Array2::from_shape_vec(shape, values).unwrap())
}

fn required<'py>(data: Option<&Bound<'py, PyDict>>, name: &str) -> PyResult<Bound<'py, PyAny>> {
    if let Some(data) = data
        && let Some(value) = data.get_item(name)?
    {
        return Ok(value);
    }
    Err(PyTypeError::new_err(format!("missing '{name}'")))
}

fn check_fields(data: Option<&Bound<'_, PyDict>>, expected: &[&str]) -> PyResult<()> {
    if let Some(data) = data {
        for key in data.keys().iter() {
            let name = key.extract::<String>()?;
            if !expected.contains(&name.as_str()) {
                return Err(PyTypeError::new_err(format!(
                    "unexpected argument '{name}'"
                )));
            }
        }
    }
    Ok(())
}

fn observation_kind_name(kind: ObservationKind) -> &'static str {
    match kind {
        ObservationKind::Value => "value",
        ObservationKind::Gradient => "gradient",
        ObservationKind::Normal => "normal",
        ObservationKind::Tangent => "tangent",
        ObservationKind::Interface => "interface",
        ObservationKind::ValueBound => "value_bound",
        ObservationKind::PairBound => "pair_bound",
    }
}

fn support_kind_name(kind: SupportConstraintKind) -> &'static str {
    match kind {
        SupportConstraintKind::FixedValues => "fixed_values",
        SupportConstraintKind::GradientOrthogonal => "gradient_orthogonal",
        SupportConstraintKind::GradientNorm => "gradient_norm",
        SupportConstraintKind::DirectionalRegularisation => "directional_regularisation",
    }
}

/// True for the kind "orthogonal" (frame rows), false for the kind "tangent" (data).
fn is_element_weighted(kind: &str) -> bool {
    kind == "orthogonal"
}

fn observation(kind: &str, data: Option<&Bound<'_, PyDict>>) -> PyResult<Observation> {
    let xyz = |name| read_xyz(name, required(data, name)?.extract()?);
    let vector = |name, n| {
        let values = read_vector(&required(data, name)?)?;
        check_length(name, n, values)
    };
    let observed = match kind {
        "value" => {
            check_fields(data, &["points", "values", "weights"])?;
            let points = xyz("points")?;
            let n = points.len() / 3;
            Observation::Value {
                points,
                values: vector("values", n)?,
                weights: vector("weights", n)?,
            }
        }
        "gradient" | "normal" | "tangent" | "orthogonal" => {
            check_fields(data, &["points", "vectors", "weights"])?;
            let points = xyz("points")?;
            let vectors = check_length("vectors", points.len(), xyz("vectors")?)?;
            let weights = vector("weights", points.len() / 3)?;
            match kind {
                "gradient" => Observation::Gradient {
                    points,
                    vectors,
                    weights,
                },
                "normal" => Observation::Normal {
                    points,
                    vectors,
                    weights,
                },
                _ => Observation::Tangent {
                    points,
                    vectors,
                    weights,
                    element_weighted: is_element_weighted(kind),
                },
            }
        }
        "interface" => {
            check_fields(data, &["points", "ids", "weight"])?;
            let points = xyz("points")?;
            let ids = vector("ids", points.len() / 3)?;
            Observation::Interface {
                points,
                ids,
                weight: required(data, "weight")?.extract()?,
            }
        }
        "value_bound" => {
            check_fields(data, &["points", "lower", "upper", "weights"])?;
            let points = xyz("points")?;
            let n = points.len() / 3;
            Observation::ValueBound {
                points,
                lower: vector("lower", n)?,
                upper: vector("upper", n)?,
                weights: vector("weights", n)?,
            }
        }
        "pair_bound" => {
            check_fields(data, &["points_a", "points_b", "lower", "upper", "weights"])?;
            let points_a = xyz("points_a")?;
            let points_b = check_length("points_b", points_a.len(), xyz("points_b")?)?;
            let n = points_a.len() / 3;
            Observation::PairBound {
                points_a,
                points_b,
                lower: vector("lower", n)?,
                upper: vector("upper", n)?,
                weights: vector("weights", n)?,
            }
        }
        _ => {
            return Err(PyValueError::new_err(format!(
                "unknown observation '{kind}'"
            )));
        }
    };
    Ok(observed)
}

fn check_length<T>(name: &str, expected: usize, values: Vec<T>) -> PyResult<Vec<T>> {
    if values.len() != expected {
        return Err(PyValueError::new_err(format!(
            "'{name}' has {} values, expected {expected}",
            values.len()
        )));
    }
    Ok(values)
}

/// A native finite-difference or tetrahedral mesh interpolator.
#[pyclass(name = "Interpolator", module = "loop_interpolation_core")]
pub(crate) struct PyInterpolator {
    // The trait is Send. PyO3's exclusive borrow lets us use get_mut without locking.
    inner: Option<Mutex<Box<dyn Interpolator>>>,
    callbacks: Vec<Arc<Callback>>,
    callback_error: CallbackError,
}

impl PyInterpolator {
    fn create(method: &str, support: SupportSpec) -> PyResult<Self> {
        let inner = StandardFactory.create(method, &support).map_err(map_err)?;
        Ok(Self {
            inner: Some(Mutex::new(inner)),
            callbacks: Vec::new(),
            callback_error: Arc::default(),
        })
    }

    fn get(&mut self) -> PyResult<&mut dyn Interpolator> {
        Ok(self
            .inner
            .as_mut()
            .ok_or_else(|| PyRuntimeError::new_err("interpolator state was cleared"))?
            .get_mut()
            .map_err(|_| PyRuntimeError::new_err("interpolator state is unavailable"))?
            .as_mut())
    }
}

#[pymethods]
impl PyInterpolator {
    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        for callback in &self.callbacks {
            visit.call(&callback.function)?;
        }
        Ok(())
    }

    fn __clear__(&mut self) {
        self.inner = None;
        self.callbacks.clear();
    }

    /// Create FDI on an axis-aligned grid. Counts give the number of nodes on each axis.
    #[staticmethod]
    fn from_grid(origin: [f64; 3], counts: [usize; 3], step: [f64; 3]) -> PyResult<Self> {
        Self::create(
            "fdi",
            SupportSpec::Grid {
                grid: StructuredGrid3D::new(origin, counts, step),
                frame: None,
            },
        )
    }

    /// Create PLI or P2 on tetrahedra with zero-based node indices.
    /// For P2, four corner indices generate edge nodes and ten indices use supplied edge nodes.
    #[staticmethod]
    fn from_mesh(
        method: &str,
        nodes: PyReadonlyArray2<'_, f64>,
        elements: Vec<Vec<u32>>,
    ) -> PyResult<Self> {
        let order = match method {
            "pli" => Order::P1,
            "p2" => Order::P2,
            _ => return Err(PyValueError::new_err("mesh method must be 'pli' or 'p2'")),
        };
        let nodes = nodes.as_array();
        if nodes.ncols() != 3 {
            return Err(PyValueError::new_err("'nodes' must have shape (n, 3)"));
        }
        let width = elements.first().map_or(0, Vec::len);
        if !(width == 4 || (width == 10 && order == Order::P2))
            || elements.iter().any(|row| row.len() != width)
        {
            return Err(PyValueError::new_err(match order {
                Order::P1 => "'elements' must contain rows of four node indices",
                Order::P2 => "'elements' must contain rows of either four or ten node indices",
            }));
        }
        let nodes = nodes
            .rows()
            .into_iter()
            .map(|r| [r[0], r[1], r[2]])
            .collect();
        let elements = elements.into_iter().flatten().collect();
        let mesh = if order == Order::P2 && width == 4 {
            TetraSupport::new_p2_from_p1(nodes, elements, None, Orientation::Any, None)
        } else {
            TetraSupport::new(order, nodes, elements, None, Orientation::Any, None)
        }
        .map_err(|err| PyValueError::new_err(err.to_string()))?;
        Self::create(method, SupportSpec::Tetra(Arc::new(mesh)))
    }

    /// Return the method name and the supported observation kinds, constraints and settings.
    fn capabilities<'py>(&mut self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let caps = self.get()?.capabilities();
        let result = PyDict::new(py);
        result.set_item("method", caps.method)?;
        let observations: Vec<_> = caps
            .observations
            .iter()
            .copied()
            .map(observation_kind_name)
            .collect();
        result.set_item("observations", observations)?;
        let constraints: Vec<_> = caps
            .support_constraints
            .iter()
            .copied()
            .map(support_kind_name)
            .collect();
        result.set_item("support_constraints", constraints)?;
        result.set_item("settings", &caps.settings)?;
        Ok(result)
    }

    /// Add a batch of point observations. See capabilities() for the accepted kinds.
    #[pyo3(signature = (kind, **data))]
    fn add_observation(&mut self, kind: &str, data: Option<&Bound<'_, PyDict>>) -> PyResult<()> {
        let observation = observation(kind, data)?;
        self.get()?.add_observation(observation).map_err(map_err)
    }

    /// Add a constraint evaluated at the interpolator's support locations during solve().
    #[pyo3(signature = (kind, *, weight, **data))]
    fn add_support_constraint(
        &mut self,
        kind: &str,
        weight: f64,
        data: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<()> {
        let mut callbacks = Vec::new();
        let mut callback = |name| {
            let function = required(data, name)?;
            if !function.is_callable() {
                return Err(PyTypeError::new_err(format!("'{name}' must be callable")));
            }
            let callback = Arc::new(Callback {
                function: function.unbind(),
                error: self.callback_error.clone(),
            });
            callbacks.push(callback.clone());
            Ok(callback)
        };
        let constraint = match kind {
            "fixed_values" => {
                check_fields(data, &["reference", "region", "scale"])?;
                let scale = data
                    .map(|d| d.get_item("scale"))
                    .transpose()?
                    .flatten()
                    .map(|v| v.extract::<f64>())
                    .transpose()?
                    .unwrap_or(1.0);
                SupportConstraint::FixedValues {
                    reference: callback("reference")?,
                    region: callback("region")?,
                    scale,
                    weight,
                }
            }
            "gradient_orthogonal" | "gradient_norm" => {
                check_fields(data, &["vectors"])?;
                let vectors = callback("vectors")?;
                if kind == "gradient_norm" {
                    SupportConstraint::GradientNorm { vectors, weight }
                } else {
                    SupportConstraint::GradientOrthogonal { vectors, weight }
                }
            }
            "directional_regularisation" => {
                check_fields(data, &["directions"])?;
                SupportConstraint::DirectionalRegularisation {
                    directions: callback("directions")?,
                    weight,
                }
            }
            _ => {
                return Err(PyValueError::new_err(format!(
                    "unknown support constraint '{kind}'"
                )));
            }
        };
        self.get()?
            .add_support_constraint(constraint)
            .map_err(map_err)?;
        self.callbacks.extend(callbacks);
        Ok(())
    }

    /// Set a method option. Integer settings include max_iter, inner_max_iter,
    /// budget_bytes and multigrid_levels.
    fn set_setting(&mut self, name: &str, value: &Bound<'_, PyAny>) -> PyResult<()> {
        let value = if value.is_instance_of::<PyBool>() {
            SettingValue::Bool(value.extract()?)
        } else if value.is_instance_of::<PyString>() {
            SettingValue::Text(value.extract()?)
        } else if matches!(
            name,
            "max_iter"
                | "inner_max_iter"
                | "budget_bytes"
                | "constant_norm_iterations"
                | "multigrid_levels"
        ) {
            SettingValue::Int(value.extract()?)
        } else {
            SettingValue::Float(value.extract()?)
        };
        self.get()?.set_setting(name, value).map_err(map_err)
    }

    /// Set one initial value per degree of freedom.
    fn set_start(&mut self, x0: PyReadonlyArray1<'_, f64>) -> PyResult<()> {
        let values: Vec<_> = x0.as_array().iter().copied().collect();
        self.get()?.set_start(&values).map_err(map_err)
    }

    /// Solve and return a report. The interpolator retains the field for evaluation and warm starts.
    fn solve<'py>(&mut self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let inner = self.get()?;
        let report = py.detach(|| inner.solve());
        if let Some(error) = self.callback_error.lock().unwrap().take() {
            return Err(error);
        }
        let report = report.map_err(map_err)?;
        let result = report_dict(py, &report)?;
        let dropped = PyDict::new(py);
        for entry in report.dropped {
            dropped.set_item(entry.constraint, entry.count)?;
        }
        result.set_item("dropped", dropped)?;
        Ok(result)
    }

    /// Return a copy of the solution, with one value per degree of freedom.
    fn values<'py>(&mut self, py: Python<'py>) -> PyResult<Bound<'py, PyArray1<f64>>> {
        Ok(PyArray1::from_slice(py, self.get()?.values()))
    }

    /// Evaluate the field at world points.
    /// Outside points raise ValueError for FDI and yield NaN for mesh methods.
    fn evaluate<'py>(
        &mut self,
        py: Python<'py>,
        points: PyReadonlyArrayDyn<'_, f64>,
    ) -> PyResult<Bound<'py, PyArray1<f64>>> {
        let points = read_xyz("points", points)?;
        let values = self.get()?.evaluate(&points).map_err(map_err)?;
        Ok(PyArray1::from_vec(py, values))
    }

    /// Evaluate the field gradient at world points and return an array of shape (n, 3).
    fn evaluate_gradient<'py>(
        &mut self,
        py: Python<'py>,
        points: PyReadonlyArrayDyn<'_, f64>,
    ) -> PyResult<Bound<'py, PyArray2<f64>>> {
        let points = read_xyz("points", points)?;
        let values = self.get()?.evaluate_gradient(&points).map_err(map_err)?;
        Ok(xyz_array(py, values))
    }
}

#[cfg(test)]
mod tests {
    use super::is_element_weighted;

    #[test]
    fn the_kinds_tangent_and_orthogonal_set_the_flag() {
        assert!(!is_element_weighted("tangent"));
        assert!(is_element_weighted("orthogonal"));
    }
}
