//! The data structure of the objects of the live link.

use std::fmt;

/// The name of the vertex normals array (vertex, 3 components, float).
pub const NORMALS: &str = "normals";
/// The name of the isovalue array (object, float).
pub const VALUE: &str = "value";
/// The name of the feature name array (object, text).
pub const FEATURE: &str = "feature";
/// The name of the unit name array (object, text).
pub const UNIT: &str = "unit";
/// The name of the colour array (object, 4 components, integer 0 to 255).
pub const COLOUR: &str = "colour";
/// The name of the unit id array (cell, integer, with the value map).
pub const UNIT_ID: &str = "unit_id";
/// The name of the displacement array (cell, float).
pub const DISPLACEMENT: &str = "displacement";

/// The part of an object that the values of an array belong to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Association {
    Vertex,
    Cell,
    Object,
}

/// The values of an array. `components` values make one item, item after item.
#[derive(Clone, Debug, PartialEq)]
pub enum Values {
    Float(Vec<f64>),
    Integer(Vec<i64>),
    Text(Vec<String>),
}

impl Values {
    fn len(&self) -> usize {
        match self {
            Values::Float(v) => v.len(),
            Values::Integer(v) => v.len(),
            Values::Text(v) => v.len(),
        }
    }
}

/// One entry of the value map of an integer array.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValueMapEntry {
    pub id: i64,
    pub name: String,
    pub colour: [u8; 4],
}

/// One named array of an object.
#[derive(Clone, Debug, PartialEq)]
pub struct DataArray {
    pub name: String,
    pub association: Association,
    /// The number of values for one vertex, cell or object (1 or more).
    pub components: usize,
    pub values: Values,
    /// Only for `Values::Integer`.
    pub value_map: Option<Vec<ValueMapEntry>>,
}

/// A triangulated surface.
#[derive(Clone, Debug, PartialEq)]
pub struct Surface {
    pub name: String,
    /// World coordinates.
    pub vertices: Vec<[f64; 3]>,
    pub triangles: Vec<[u32; 3]>,
    pub data: Vec<DataArray>,
}

/// The frame of a rotated block model: world = rotationᵀ · local + origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub origin: [f64; 3],
    pub rotation: [[f64; 3]; 3],
}

/// A regular grid of cells parallel to the axes of its frame.
#[derive(Clone, Debug, PartialEq)]
pub struct BlockModel {
    pub name: String,
    /// The corner with the lowest coordinates, in the frame of the block model.
    pub origin: [f64; 3],
    pub cell_sizes: [f64; 3],
    pub cells: [u64; 3],
    /// `None`: the frame is the world frame.
    pub frame: Option<Frame>,
    /// Cell arrays are x fastest.
    pub data: Vec<DataArray>,
}

/// One object of the live link.
#[derive(Clone, Debug, PartialEq)]
pub enum ModelObject {
    Surface(Surface),
    BlockModel(BlockModel),
}

/// The error of a failed check of an object.
///
/// Attributes
/// ----------
/// object : String
///     The name of the object.
/// reason : String
///     The reason of the failure.
#[derive(Clone, Debug, PartialEq)]
pub struct ObjectError {
    pub object: String,
    pub reason: String,
}

impl fmt::Display for ObjectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.object, self.reason)
    }
}

impl std::error::Error for ObjectError {}

fn error(object: &str, reason: String) -> ObjectError {
    ObjectError {
        object: object.to_string(),
        reason,
    }
}

impl DataArray {
    /// Check the length of the array.
    ///
    /// The length must be `count` times `components`. Also, `components` must be
    /// 1 or more, and only an integer array can have a value map.
    ///
    /// Parameters
    /// ----------
    /// count : usize
    ///     The vertex count, the cell count, or 1 for an object array.
    ///
    /// Returns
    /// -------
    /// Result<(), ObjectError>
    ///     An error that names the array if a rule fails.
    pub fn check(&self, count: usize) -> Result<(), ObjectError> {
        if self.components < 1 {
            return Err(error(
                &self.name,
                "components must be 1 or more".to_string(),
            ));
        }
        let expected = count * self.components;
        if self.values.len() != expected {
            return Err(error(
                &self.name,
                format!(
                    "array has {} values, expected {} ({} x {} components)",
                    self.values.len(),
                    expected,
                    count,
                    self.components
                ),
            ));
        }
        if self.value_map.is_some() && !matches!(self.values, Values::Integer(_)) {
            return Err(error(
                &self.name,
                "a value map is only for an integer array".to_string(),
            ));
        }
        Ok(())
    }
}

fn check_arrays(
    object: &str,
    data: &[DataArray],
    vertices: usize,
    cells: usize,
) -> Result<(), ObjectError> {
    for array in data {
        let count = match array.association {
            Association::Vertex => vertices,
            Association::Cell => cells,
            Association::Object => 1,
        };
        array.check(count).map_err(|e| ObjectError {
            object: object.to_string(),
            reason: format!("array '{}': {}", e.object, e.reason),
        })?;
    }
    Ok(())
}

impl Surface {
    /// Check the surface.
    ///
    /// Each triangle index must be less than the vertex count. Each array must
    /// have the right length.
    ///
    /// Returns
    /// -------
    /// Result<(), ObjectError>
    ///     An error that names the surface if a rule fails.
    pub fn check(&self) -> Result<(), ObjectError> {
        let n = self.vertices.len();
        for (i, tri) in self.triangles.iter().enumerate() {
            if tri.iter().any(|&v| v as usize >= n) {
                return Err(error(
                    &self.name,
                    format!("triangle {i} has an index that is not less than {n}"),
                ));
            }
        }
        check_arrays(&self.name, &self.data, n, self.triangles.len())
    }
}

impl BlockModel {
    /// The number of cells of the block model.
    ///
    /// Returns
    /// -------
    /// usize
    ///     The product of the three cell counts.
    pub fn cell_count(&self) -> usize {
        self.cells.iter().map(|&c| c as usize).product()
    }

    /// Check the block model.
    ///
    /// Each array must have the right length. Vertex arrays are not allowed:
    /// a block model has no vertices, so their count is 0.
    ///
    /// Returns
    /// -------
    /// Result<(), ObjectError>
    ///     An error that names the block model if a rule fails.
    pub fn check(&self) -> Result<(), ObjectError> {
        check_arrays(&self.name, &self.data, 0, self.cell_count())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn float_array(association: Association, components: usize, n: usize) -> DataArray {
        DataArray {
            name: "a".into(),
            association,
            components,
            values: Values::Float(vec![0.0; n]),
            value_map: None,
        }
    }

    fn surface() -> Surface {
        Surface {
            name: "s".into(),
            vertices: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            triangles: vec![[0, 1, 2]],
            data: vec![],
        }
    }

    #[test]
    fn array_length_is_count_times_components() {
        assert!(float_array(Association::Vertex, 3, 9).check(3).is_ok());
        assert!(float_array(Association::Vertex, 3, 8).check(3).is_err());
        assert!(float_array(Association::Object, 1, 1).check(1).is_ok());
    }

    #[test]
    fn components_must_be_one_or_more() {
        assert!(float_array(Association::Object, 0, 0).check(1).is_err());
    }

    #[test]
    fn value_map_only_on_integer() {
        let mut a = float_array(Association::Cell, 1, 2);
        a.value_map = Some(vec![]);
        assert!(a.check(2).is_err());
        a.values = Values::Integer(vec![0, 1]);
        assert!(a.check(2).is_ok());
    }

    #[test]
    fn surface_checks_indices_and_lengths() {
        let mut s = surface();
        assert!(s.check().is_ok());
        s.triangles.push([0, 1, 3]);
        assert!(s.check().is_err());
        s.triangles.pop();
        s.data.push(float_array(Association::Vertex, 1, 2));
        assert!(s.check().is_err());
        s.data[0] = float_array(Association::Cell, 1, 1);
        assert!(s.check().is_ok());
    }

    #[test]
    fn block_model_checks_cell_arrays() {
        let mut b = BlockModel {
            name: "b".into(),
            origin: [0.0; 3],
            cell_sizes: [1.0; 3],
            cells: [2, 3, 4],
            frame: None,
            data: vec![float_array(Association::Cell, 1, 24)],
        };
        assert_eq!(b.cell_count(), 24);
        assert!(b.check().is_ok());
        b.data[0] = float_array(Association::Cell, 1, 23);
        assert!(b.check().is_err());
    }
}
