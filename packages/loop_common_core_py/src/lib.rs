//! Python bindings (PyO3) for the common types.
//!
//! The module `loop_common_core` has three classes: `BoundingBox`, `RigidTransform`
//! and `StructuredGrid3D`. A `CoreError` becomes a `ValueError` with the same text.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use ::loop_common_core::bbox::BoundingBox;
use ::loop_common_core::error::CoreError;
use ::loop_common_core::grid::StructuredGrid3D;
use ::loop_common_core::transform::RigidTransform;

/// Make a `ValueError` with the text of a core error.
fn map_err(e: CoreError) -> PyErr {
    PyValueError::new_err(e.to_string())
}

/// An axis aligned box in world coordinates.
#[pyclass(name = "BoundingBox", frozen)]
struct PyBoundingBox {
    inner: BoundingBox,
}

#[pymethods]
impl PyBoundingBox {
    /// Make a box. Raise `ValueError` if the box is not valid.
    #[new]
    fn new(origin: [f64; 3], maximum: [f64; 3]) -> PyResult<Self> {
        let inner = BoundingBox::new(origin, maximum).map_err(map_err)?;
        Ok(Self { inner })
    }

    /// The minimum corner.
    #[getter]
    fn origin(&self) -> [f64; 3] {
        self.inner.origin
    }

    /// The maximum corner.
    #[getter]
    fn maximum(&self) -> [f64; 3] {
        self.inner.maximum
    }

    /// Return `True` if the point is in the box.
    fn contains(&self, point: [f64; 3]) -> bool {
        self.inner.contains(point)
    }
}

/// A rigid transform between world and local coordinates.
#[pyclass(name = "RigidTransform", frozen)]
struct PyRigidTransform {
    inner: RigidTransform,
}

#[pymethods]
impl PyRigidTransform {
    /// Make a transform. Raise `ValueError` if the rotation is not a rotation.
    #[new]
    fn new(origin: [f64; 3], rotation: [[f64; 3]; 3]) -> PyResult<Self> {
        let inner = RigidTransform::new(origin, rotation).map_err(map_err)?;
        Ok(Self { inner })
    }

    /// Change a point from world to local coordinates.
    fn to_local(&self, point: [f64; 3]) -> [f64; 3] {
        self.inner.to_local(point)
    }

    /// Change a point from local to world coordinates.
    fn to_world(&self, point: [f64; 3]) -> [f64; 3] {
        self.inner.to_world(point)
    }

    /// Rotate a vector from world to local coordinates.
    fn vector_to_local(&self, vector: [f64; 3]) -> [f64; 3] {
        self.inner.vector_to_local(vector)
    }

    /// Rotate a vector from local to world coordinates.
    fn vector_to_world(&self, vector: [f64; 3]) -> [f64; 3] {
        self.inner.vector_to_world(vector)
    }
}

/// A regular grid of nodes.
#[pyclass(name = "StructuredGrid3D", frozen)]
struct PyStructuredGrid3D {
    inner: StructuredGrid3D,
}

#[pymethods]
impl PyStructuredGrid3D {
    /// Make a grid from its origin, node counts and step vector.
    #[new]
    fn new(origin: [f64; 3], nsteps: [usize; 3], step_vector: [f64; 3]) -> Self {
        Self {
            inner: StructuredGrid3D::new(origin, nsteps, step_vector),
        }
    }

    /// Return the 8 node indices and 8 weights of a point, or `None` if the point is outside.
    fn trilinear_coeffs(&self, point: [f64; 3]) -> Option<(Vec<usize>, Vec<f64>)> {
        self.inner
            .trilinear_coeffs(point)
            .map(|(idx, w)| (idx.to_vec(), w.to_vec()))
    }
}

/// The Python module `loop_common_core`.
#[pymodule]
fn loop_common_core(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyBoundingBox>()?;
    m.add_class::<PyRigidTransform>()?;
    m.add_class::<PyStructuredGrid3D>()?;
    Ok(())
}
