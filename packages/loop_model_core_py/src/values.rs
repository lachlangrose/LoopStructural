//! The conversion of Python values: JSON text, raw tables and point arrays.

use ::loop_model_core::{CellValue, RawColumn, RawTable};
use numpy::{PyReadonlyArray1, PyReadonlyArray2, PyUntypedArrayMethods};
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFloat, PyInt, PyList, PyString, PyTuple};

/// The text of the error for a Python function in a recipe value.
const FUNCTION_TEXT: &str = "a Python function is not accepted as a feature, a profile or a region; this needs a later spec";

/// The `default` hook of `json.dumps`. It converts numpy values and refuses the rest.
#[pyfunction]
fn json_default(obj: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    if obj.is_callable() {
        return Err(PyTypeError::new_err(FUNCTION_TEXT));
    }
    if obj.hasattr("dtype")? && obj.hasattr("tolist")? {
        // `tolist` gives a list for an array and a Python number for a numpy scalar.
        return Ok(obj.call_method0("tolist")?.unbind());
    }
    let name = obj.get_type().name()?;
    Err(PyTypeError::new_err(format!(
        "cannot convert {name} to a recipe value"
    )))
}

/// Write a Python value as JSON text. A NaN or an infinite number is an error.
pub fn to_json_text(py: Python<'_>, obj: &Bound<'_, PyAny>) -> PyResult<String> {
    let json = py.import("json")?;
    let kwargs = PyDict::new(py);
    kwargs.set_item("default", wrap_pyfunction!(json_default, py)?)?;
    kwargs.set_item("allow_nan", false)?;
    match json.call_method("dumps", (obj,), Some(&kwargs)) {
        Ok(text) => text.extract(),
        // `json.dumps` raises ValueError for a NaN or an infinite number.
        Err(e) if e.is_instance_of::<PyValueError>(py) => Err(PyValueError::new_err(
            "a NaN or infinite number is not accepted in a recipe or an edit argument",
        )),
        Err(e) => Err(e),
    }
}

/// True when the item is a missing value: it is not equal to itself (for example
/// `pandas.NA`), or its comparison raises a `TypeError` and its type is `NAType`.
fn is_missing(item: &Bound<'_, PyAny>) -> PyResult<bool> {
    match item.ne(item) {
        Ok(true) => Ok(true),
        Ok(false) => Ok(false),
        Err(_) => {
            // `pandas.NA != pandas.NA` gives `NA`, and `bool(NA)` raises `TypeError`.
            let name = item.get_type().name()?;
            Ok(name.to_string_lossy() == "NAType")
        }
    }
}

/// Make a cell from a Python item.
fn cell(item: &Bound<'_, PyAny>) -> PyResult<CellValue> {
    if item.is_none() {
        Ok(CellValue::Null)
    } else if item.is_instance_of::<PyBool>() {
        Ok(CellValue::Bool(item.extract()?))
    } else if item.is_instance_of::<PyInt>() {
        Ok(CellValue::Int(item.extract()?))
    } else if item.is_instance_of::<PyFloat>() {
        let x: f64 = item.extract()?;
        Ok(if x.is_nan() {
            CellValue::Null
        } else {
            CellValue::Float(x)
        })
    } else if item.is_instance_of::<PyString>() {
        Ok(CellValue::Text(item.extract()?))
    } else if item.is_callable() {
        Err(PyTypeError::new_err(FUNCTION_TEXT))
    } else if is_missing(item)? {
        Ok(CellValue::Null)
    } else {
        let name = item.get_type().name()?;
        Err(PyTypeError::new_err(format!(
            "cannot convert {name} to a table value"
        )))
    }
}

/// Make a raw column from a sequence or an array.
fn column(py: Python<'_>, name: &str, value: &Bound<'_, PyAny>) -> PyResult<RawColumn> {
    if value.is_callable() {
        return Err(PyTypeError::new_err(FUNCTION_TEXT));
    }
    // A list or a tuple is read item by item, so a mixed list keeps the type of each item.
    if value.is_instance_of::<PyList>() || value.is_instance_of::<PyTuple>() {
        let cells = value
            .try_iter()?
            .map(|item| cell(&item?))
            .collect::<PyResult<Vec<_>>>()?;
        // A list of only numbers is a number column, as for an array.
        let numbers = cells
            .iter()
            .map(|c| match c {
                CellValue::Float(x) => Some(*x),
                CellValue::Int(i) => Some(*i as f64),
                CellValue::Bool(b) => Some(f64::from(u8::from(*b))),
                _ => None,
            })
            .collect::<Option<Vec<f64>>>();
        return Ok(match numbers {
            Some(v) => RawColumn::Number(v),
            None => RawColumn::Value(cells),
        });
    }
    let array = py.import("numpy")?.call_method1("asarray", (value,))?;
    if array.getattr("ndim")?.extract::<usize>()? != 1 {
        return Err(PyValueError::new_err(format!(
            "column '{name}' must be one dimensional"
        )));
    }
    let kind: String = array.getattr("dtype")?.getattr("kind")?.extract()?;
    if matches!(kind.as_str(), "f" | "i" | "u" | "b") {
        let floats = array.call_method1("astype", ("float64",))?;
        let floats: PyReadonlyArray1<'_, f64> = floats.extract()?;
        Ok(RawColumn::Number(floats.as_array().to_vec()))
    } else {
        let items = array.call_method0("tolist")?;
        let cells = items
            .try_iter()?
            .map(|item| cell(&item?))
            .collect::<PyResult<Vec<_>>>()?;
        Ok(RawColumn::Value(cells))
    }
}

fn len_of(c: &RawColumn) -> usize {
    match c {
        RawColumn::Number(v) => v.len(),
        RawColumn::Value(v) => v.len(),
    }
}

/// Make a raw table from a mapping of column names to sequences, or from an object that has
/// `columns` (a pandas table). This function never imports pandas.
pub fn to_raw_table(py: Python<'_>, obj: &Bound<'_, PyAny>) -> PyResult<RawTable> {
    let mut names = Vec::new();
    let mut columns = Vec::new();
    if obj.hasattr("columns")? {
        for name in obj.getattr("columns")?.try_iter()? {
            let name = name?;
            let text: String = name.str()?.extract()?;
            let values = obj.get_item(&name)?.call_method0("to_numpy")?;
            columns.push(column(py, &text, &values)?);
            names.push(text);
        }
    } else {
        let mapping = obj
            .cast::<pyo3::types::PyMapping>()
            .map_err(|_| PyTypeError::new_err("a table must be a mapping or have columns"))?;
        for item in mapping.items()?.try_iter()? {
            let (name, values): (Bound<'_, PyAny>, Bound<'_, PyAny>) = item?.extract()?;
            let text: String = name.str()?.extract()?;
            columns.push(column(py, &text, &values)?);
            names.push(text);
        }
    }
    if let Some(first) = columns.first() {
        let n = len_of(first);
        if let Some(i) = columns.iter().position(|c| len_of(c) != n) {
            return Err(PyValueError::new_err(format!(
                "column '{}' has {} rows, but column '{}' has {}",
                names[i],
                len_of(&columns[i]),
                names[0],
                n
            )));
        }
    }
    Ok(RawTable { names, columns })
}

/// Make a Python dictionary of a raw table: each column name gives a list. A `Number` column
/// gives floats (a NaN stays `float('nan')`). A `Value` column gives `None`, `bool`, `int`,
/// `float` or `str`.
pub fn from_raw_table<'py>(py: Python<'py>, table: &RawTable) -> PyResult<Bound<'py, PyDict>> {
    let out = PyDict::new(py);
    for (name, column) in table.names.iter().zip(&table.columns) {
        let list = PyList::empty(py);
        match column {
            RawColumn::Number(values) => {
                for value in values {
                    list.append(*value)?;
                }
            }
            RawColumn::Value(values) => {
                for value in values {
                    match value {
                        CellValue::Null => list.append(py.None())?,
                        CellValue::Bool(b) => list.append(*b)?,
                        CellValue::Int(i) => list.append(*i)?,
                        CellValue::Float(x) => list.append(*x)?,
                        CellValue::Text(t) => list.append(t)?,
                    }
                }
            }
        }
        out.set_item(name, list)?;
    }
    Ok(out)
}

/// Read points as a flat list of `N * 3` numbers (x, y, z for each point).
pub fn points(py: Python<'_>, obj: &Bound<'_, PyAny>) -> PyResult<Vec<f64>> {
    let numpy = py.import("numpy")?;
    let kwargs = PyDict::new(py);
    kwargs.set_item("dtype", "float64")?;
    let array = numpy.call_method("ascontiguousarray", (obj,), Some(&kwargs))?;
    let array: PyReadonlyArray2<'_, f64> = match array.extract::<PyReadonlyArray2<'_, f64>>() {
        Ok(a) if a.shape()[1] == 3 => a,
        _ => {
            let shape = array.getattr("shape")?.str()?;
            return Err(PyValueError::new_err(format!(
                "points must be an array of shape (N, 3); got shape {shape}"
            )));
        }
    };
    Ok(array.as_array().iter().copied().collect())
}
