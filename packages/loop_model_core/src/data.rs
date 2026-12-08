//! The data tables of a model: raw values, inline frames and prepared columns.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::ModelError;

/// One cell of a table.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum CellValue {
    /// No value.
    Null,
    /// A boolean.
    Bool(bool),
    /// A whole number.
    Int(i64),
    /// A floating point number.
    Float(f64),
    /// A text.
    Text(String),
}

/// NaN is equal to NaN.
fn same_number(a: f64, b: f64) -> bool {
    a == b || (a.is_nan() && b.is_nan())
}

impl PartialEq for CellValue {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (CellValue::Null, CellValue::Null) => true,
            (CellValue::Bool(a), CellValue::Bool(b)) => a == b,
            (CellValue::Int(a), CellValue::Int(b)) => a == b,
            (CellValue::Float(a), CellValue::Float(b)) => same_number(*a, *b),
            (CellValue::Text(a), CellValue::Text(b)) => a == b,
            _ => false,
        }
    }
}

/// One column of a raw table.
#[derive(Debug, Clone)]
pub enum RawColumn {
    /// A column of numbers. A missing value is NaN.
    Number(Vec<f64>),
    /// A column of other values.
    Value(Vec<CellValue>),
}

impl PartialEq for RawColumn {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (RawColumn::Number(a), RawColumn::Number(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same_number(*a, *b))
            }
            (RawColumn::Value(a), RawColumn::Value(b)) => a == b,
            _ => false,
        }
    }
}

/// A table as it was read, column by column.
#[derive(Debug, Clone, PartialEq)]
pub struct RawTable {
    /// The names of the columns.
    pub names: Vec<String>,
    /// The columns, in the order of `names`.
    pub columns: Vec<RawColumn>,
}

/// The owner of a data table.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum DataTarget {
    /// The table of the model.
    Model,
    /// The table of the feature of this name.
    Feature(String),
}

/// A table that is written in the recipe (a pandas `split` dict).
///
/// Equality ignores `index`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InlineFrame {
    /// The names of the columns.
    pub columns: Vec<String>,
    /// The rows. Each row has one cell for each column.
    pub data: Vec<Vec<CellValue>>,
    /// The row labels.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub index: Option<Vec<CellValue>>,
}

impl PartialEq for InlineFrame {
    fn eq(&self, other: &Self) -> bool {
        self.columns == other.columns && self.data == other.data
    }
}

/// The numeric columns that a build uses.
#[derive(Debug, Clone)]
pub struct PreparedData {
    /// The number of rows.
    pub rows: usize,
    /// The name and the values of each column.
    pub columns: Vec<(&'static str, Vec<f64>)>,
}

/// The error of a function that is not written.
fn not_implemented(file: String) -> ModelError {
    ModelError::Data {
        file,
        line: 0,
        column: String::new(),
        reason: "not implemented".into(),
    }
}

/// Prepares the rows `rows` of the table `raw` for a build.
pub fn prepare_data(raw: &RawTable, rows: &[usize]) -> Result<PreparedData, ModelError> {
    let _ = (raw, rows);
    Err(not_implemented(String::new()))
}

/// Reads a CSV file into a raw table.
pub(crate) fn read_csv(path: &Path) -> Result<RawTable, ModelError> {
    Err(not_implemented(path.display().to_string()))
}

/// Changes an inline frame into a raw table.
pub(crate) fn from_inline(frame: &InlineFrame) -> Result<RawTable, ModelError> {
    let _ = frame;
    Err(not_implemented(String::new()))
}

/// Changes a raw table into an inline frame.
pub(crate) fn to_inline(table: &RawTable) -> InlineFrame {
    let _ = table;
    InlineFrame {
        columns: Vec::new(),
        data: Vec::new(),
        index: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nan_equals_nan_and_index_is_ignored() {
        assert_eq!(CellValue::Float(f64::NAN), CellValue::Float(f64::NAN));
        assert_ne!(CellValue::Float(f64::NAN), CellValue::Float(1.0));
        assert_ne!(CellValue::Float(1.0), CellValue::Int(1));
        assert_eq!(
            RawColumn::Number(vec![f64::NAN, 2.0]),
            RawColumn::Number(vec![f64::NAN, 2.0])
        );
        assert_ne!(
            RawColumn::Number(vec![f64::NAN]),
            RawColumn::Number(vec![f64::NAN, 2.0])
        );
        let frame = |index| InlineFrame {
            columns: vec!["X".into()],
            data: vec![vec![CellValue::Float(f64::NAN)]],
            index,
        };
        assert_eq!(frame(None), frame(Some(vec![CellValue::Int(7)])));
    }
}
