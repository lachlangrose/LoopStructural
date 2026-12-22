//! The data tables of a model: raw values, inline frames and prepared columns.

use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::ModelError;

/// One cell of a table.
#[derive(Debug, Clone, Serialize)]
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

/// The reader of a cell. An untagged enum makes a serde error for each variant that fails,
/// which is slow for a column of texts. This visitor makes no error.
struct CellVisitor;

impl serde::de::Visitor<'_> for CellVisitor {
    type Value = CellValue;

    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a null, a boolean, a number or a text")
    }

    fn visit_unit<E>(self) -> Result<CellValue, E> {
        Ok(CellValue::Null)
    }

    fn visit_none<E>(self) -> Result<CellValue, E> {
        Ok(CellValue::Null)
    }

    fn visit_bool<E>(self, v: bool) -> Result<CellValue, E> {
        Ok(CellValue::Bool(v))
    }

    fn visit_i64<E>(self, v: i64) -> Result<CellValue, E> {
        Ok(CellValue::Int(v))
    }

    fn visit_u64<E>(self, v: u64) -> Result<CellValue, E> {
        // A number above the range of `i64` is a float, as the untagged enum had it.
        Ok(i64::try_from(v).map_or(CellValue::Float(v as f64), CellValue::Int))
    }

    fn visit_f64<E>(self, v: f64) -> Result<CellValue, E> {
        Ok(CellValue::Float(v))
    }

    fn visit_str<E>(self, v: &str) -> Result<CellValue, E> {
        Ok(CellValue::Text(v.to_owned()))
    }

    fn visit_string<E>(self, v: String) -> Result<CellValue, E> {
        Ok(CellValue::Text(v))
    }

    // Bytes that are valid UTF-8 are a text. Other bytes are an error.
    // The old untagged enum did the same through the String visitor.
    fn visit_bytes<E: serde::de::Error>(self, v: &[u8]) -> Result<CellValue, E> {
        match std::str::from_utf8(v) {
            Ok(text) => Ok(CellValue::Text(text.to_owned())),
            Err(_) => Err(E::invalid_value(serde::de::Unexpected::Bytes(v), &self)),
        }
    }

    fn visit_byte_buf<E: serde::de::Error>(self, v: Vec<u8>) -> Result<CellValue, E> {
        match String::from_utf8(v) {
            Ok(text) => Ok(CellValue::Text(text)),
            Err(e) => Err(E::invalid_value(
                serde::de::Unexpected::Bytes(e.as_bytes()),
                &self,
            )),
        }
    }
}

impl<'de> Deserialize<'de> for CellValue {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(CellVisitor)
    }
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
    /// The table of the unit or basement event of this name.
    Unit(String),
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

/// The type of the vector of a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VectorType {
    /// The vector is the normal of the surface (`nx ny nz` before spec 033).
    Normal,
    /// The vector is parallel to the gradient (`gx gy gz` before spec 033).
    Gradient,
    /// The vector is in the surface (`tx ty tz` before spec 033).
    Tangent,
}

impl VectorType {
    /// The type of a text, in any letter case: `normal`, `gradient` or `tangent`.
    /// Other text gives `None`. No trim of spaces.
    pub fn parse(text: &str) -> Option<Self> {
        // `eq_ignore_ascii_case` makes no allocation. The names have only ASCII letters.
        if text.eq_ignore_ascii_case("normal") {
            Some(Self::Normal)
        } else if text.eq_ignore_ascii_case("gradient") {
            Some(Self::Gradient)
        } else if text.eq_ignore_ascii_case("tangent") {
            Some(Self::Tangent)
        } else {
            None
        }
    }

    /// The name in lower case.
    pub fn name(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Gradient => "gradient",
            Self::Tangent => "tangent",
        }
    }

    /// The three prepared columns of the type: `nx ny nz`, `gx gy gz` or `tx ty tz`.
    pub(crate) fn prepared_columns(self) -> [&'static str; 3] {
        match self {
            Self::Normal => ["nx", "ny", "nz"],
            Self::Gradient => ["gx", "gy", "gz"],
            Self::Tangent => ["tx", "ty", "tz"],
        }
    }
}

/// The old vector columns of a version 2 table, by type.
pub const OLD_VECTOR_COLUMNS: [(VectorType, [&str; 3]); 3] = [
    (VectorType::Normal, ["nx", "ny", "nz"]),
    (VectorType::Gradient, ["gx", "gy", "gz"]),
    (VectorType::Tangent, ["tx", "ty", "tz"]),
];
/// The vector columns of a version 3 table.
pub const VECTOR_COLUMNS: [&str; 3] = ["vx", "vy", "vz"];
/// The column of the vector type.
pub const VECTOR_TYPE: &str = "vector_type";
/// The orientation columns that a version 3 table does not store.
pub const ANGLE_COLUMNS: [&str; 3] = ["strike", "dip", "polarity"];

/// The number of rows of a table.
fn row_count(table: &RawTable) -> usize {
    table.columns.first().map_or(0, |column| match column {
        RawColumn::Number(values) => values.len(),
        RawColumn::Value(values) => values.len(),
    })
}

/// The `vector_type` column of a table. `None` if the table has no such column.
fn type_column(table: &RawTable) -> Option<&RawColumn> {
    table
        .names
        .iter()
        .zip(&table.columns)
        .find(|(n, _)| *n == VECTOR_TYPE)
        .map(|(_, column)| column)
}

/// The text of a cell as a CSV file has it.
fn cell_text(cell: &CellValue) -> String {
    match cell {
        CellValue::Null => String::new(),
        CellValue::Bool(v) => v.to_string(),
        CellValue::Int(v) => v.to_string(),
        CellValue::Float(v) => v.to_string(),
        CellValue::Text(v) => v.clone(),
    }
}

/// The type that the cell of `column` at `row` gives. `Ok(None)` if the cell has no type:
/// no column, no such row, a `Null` cell, a NaN number or an empty text. `Err` has the text
/// of an unknown value. The function borrows the cell: it makes no copy on the Ok path.
fn row_type(column: Option<&RawColumn>, row: usize) -> Result<Option<VectorType>, String> {
    match column {
        None => Ok(None),
        // A number is never a type name.
        Some(RawColumn::Number(values)) => match values.get(row) {
            Some(v) if !v.is_nan() => Err(v.to_string()),
            _ => Ok(None),
        },
        Some(RawColumn::Value(values)) => match values.get(row) {
            None | Some(CellValue::Null) => Ok(None),
            Some(CellValue::Text(text)) if text.is_empty() => Ok(None),
            Some(CellValue::Text(text)) => VectorType::parse(text)
                .map(Some)
                .ok_or_else(|| text.clone()),
            Some(other) => Err(cell_text(other)),
        },
    }
}

/// The error of an unknown vector type at `row`.
fn unknown_type_error(file: &str, row: usize, value: &str) -> ModelError {
    ModelError::Data {
        file: file.into(),
        line: row as u64 + 2,
        column: VECTOR_TYPE.into(),
        reason: format!(
            "the vector type \"{value}\" is not known: use normal, gradient or tangent"
        ),
    }
}

/// The type of the vector of each row of `rows`.
///
/// No `vector_type` column, a `Null` cell or an empty text gives `Normal`.
/// An unknown value is an error. The file of the error is "inline data", as in `from_inline`:
/// the load checks run before this function, so a checked table has no unknown value.
pub(crate) fn vector_types(raw: &RawTable, rows: &[usize]) -> Result<Vec<VectorType>, ModelError> {
    let column = type_column(raw);
    rows.iter()
        .map(|&row| {
            row_type(column, row)
                .map(|t| t.unwrap_or(VectorType::Normal))
                .map_err(|value| unknown_type_error("inline data", row, &value))
        })
        .collect()
}

/// Check the column names of a version 3 table.
///
/// The old vector columns (FR-007) and `strike`, `dip`, `polarity` (FR-005) give
/// `ModelError::Data` with `line` 1 and `column` = the first such name in table order.
pub fn check_column_names(names: &[String], file: &str) -> Result<(), ModelError> {
    let old: Vec<&str> = OLD_VECTOR_COLUMNS
        .iter()
        .flat_map(|(_, columns)| columns.iter().copied())
        .collect();
    let error = |found: Vec<&String>, reason: String| ModelError::Data {
        file: file.into(),
        line: 1,
        column: found[0].clone(),
        reason,
    };
    let found: Vec<&String> = names.iter().filter(|n| old.contains(&n.as_str())).collect();
    if !found.is_empty() {
        let list = found
            .iter()
            .map(|n| n.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let reason = format!(
            "the columns {list} are version 2 columns: give the vector as vx, vy, vz with a \
             vector_type column (normal, gradient or tangent), or convert the version 2 recipe \
             with loop-model convert"
        );
        return Err(error(found, reason));
    }
    let found: Vec<&String> = names
        .iter()
        .filter(|n| ANGLE_COLUMNS.contains(&n.as_str()))
        .collect();
    if !found.is_empty() {
        let list = found
            .iter()
            .map(|n| n.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let reason = format!(
            "the columns {list} are not stored in a version 3 table: the table stores each \
             orientation as vx, vy, vz and vector_type; import them with Model.import_orientations, \
             RecipeBuilder.import_orientations or loop-model convert --orientations import"
        );
        return Err(error(found, reason));
    }
    Ok(())
}

/// Check a version 3 table: `check_column_names`, then each row (FR-006).
///
/// A row has an unknown vector type, a vector with one or two components, or a vector type
/// and no vector: each gives `ModelError::Data`. The `line` of a row is `row + 2`.
pub fn check_vector_table(table: &RawTable, file: &str) -> Result<(), ModelError> {
    check_column_names(&table.names, file)?;
    let components: Vec<Option<&Vec<f64>>> = VECTOR_COLUMNS
        .iter()
        .map(|name| {
            table
                .names
                .iter()
                .zip(&table.columns)
                .find(|(n, _)| *n == name)
                .and_then(|(_, column)| match column {
                    RawColumn::Number(values) => Some(values),
                    RawColumn::Value(_) => None,
                })
        })
        .collect();
    let types = type_column(table);
    for row in 0..row_count(table) {
        let vector_type =
            row_type(types, row).map_err(|value| unknown_type_error(file, row, &value))?;
        let empty: [bool; 3] = std::array::from_fn(|i| {
            components[i]
                .and_then(|values| values.get(row))
                .is_none_or(|v| v.is_nan())
        });
        let any_empty = empty.contains(&true);
        let any_full = empty.contains(&false);
        // A full vector has no more check.
        if !any_empty {
            continue;
        }
        let error = |column: &str, reason: String| ModelError::Data {
            file: file.into(),
            line: row as u64 + 2,
            column: column.into(),
            reason,
        };
        if any_empty && any_full {
            let join = |want: bool| {
                VECTOR_COLUMNS
                    .iter()
                    .zip(&empty)
                    .filter(|(_, e)| **e == want)
                    .map(|(n, _)| *n)
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let first = VECTOR_COLUMNS[empty.iter().position(|e| *e).unwrap_or_default()];
            let reason = format!(
                "the row has {} but no {}: give all three of vx, vy, vz",
                join(false),
                join(true)
            );
            return Err(error(first, reason));
        }
        if let Some(vector_type) = vector_type
            && !any_full
        {
            // The text of the cell is the original text of the type.
            let text = match types {
                Some(RawColumn::Value(values)) => match values.get(row) {
                    Some(CellValue::Text(text)) => text.clone(),
                    _ => vector_type.name().into(),
                },
                _ => vector_type.name().into(),
            };
            let reason = format!("the row has the vector type \"{text}\" but no vx, vy, vz");
            return Err(error(VECTOR_TYPE, reason));
        }
    }
    Ok(())
}

/// The columns that are read as numbers.
const NUMERIC: [&str; 14] = [
    "X",
    "Y",
    "Z",
    "vx",
    "vy",
    "vz",
    "w",
    "val",
    "coord",
    "interface",
    "l",
    "u",
    "pair_id",
    "thickness",
];

/// The columns of the prepared data, in order. The nine vector columns are the
/// internal names of the three vector types (see `VectorType::prepared_columns`).
const PREPARED_COLUMNS: [&str; 20] = [
    "X",
    "Y",
    "Z",
    "nx",
    "ny",
    "nz",
    "tx",
    "ty",
    "tz",
    "gx",
    "gy",
    "gz",
    "w",
    "val",
    "coord",
    "interface",
    "polarity",
    "l",
    "u",
    "pair_id",
];

/// The texts that mean "no value" in a numeric column (as `pandas.read_csv`).
const MISSING: [&str; 19] = [
    "", "#N/A", "#N/A N/A", "#NA", "-1.#IND", "-1.#QNAN", "-NaN", "-nan", "1.#IND", "1.#QNAN",
    "<NA>", "N/A", "NA", "NULL", "NaN", "None", "n/a", "nan", "null",
];

/// The number that a text gives. A missing token gives NaN.
fn parse_number(text: &str) -> Option<f64> {
    if MISSING.contains(&text) {
        Some(f64::NAN)
    } else {
        text.parse().ok()
    }
}

/// An empty column of the type that the name `name` needs.
fn empty_column(name: &str) -> RawColumn {
    if NUMERIC.contains(&name) {
        RawColumn::Number(Vec::new())
    } else {
        RawColumn::Value(Vec::new())
    }
}

/// The line of the file on which the record at `position` starts.
///
/// The position of the `csv` crate is before the line ends that remain from the record before
/// (the LF of a CRLF, and blank lines). This function counts them. Only an error calls it.
fn line_of(path: &Path, position: &csv::Position) -> u64 {
    let mut line = position.line();
    let Ok(mut file) = File::open(path) else {
        return line;
    };
    if file.seek(SeekFrom::Start(position.byte())).is_err() {
        return line;
    }
    for byte in BufReader::new(file).bytes() {
        match byte {
            Ok(b'\n') => line += 1,
            Ok(b'\r') => {}
            _ => break,
        }
    }
    line
}

/// Reads a CSV file into a raw table.
///
/// The function reads one record at a time. The `line` of an error is the line in the file.
/// The header is line 1.
pub(crate) fn read_csv(path: &Path) -> Result<RawTable, ModelError> {
    let error = |line: u64, column: &str, reason: String| ModelError::Data {
        file: path.display().to_string(),
        line,
        column: column.to_string(),
        reason,
    };
    let csv_error = |e: csv::Error| {
        let line = e.position().map_or(0, |p| line_of(path, p));
        error(line, "", e.to_string())
    };
    let mut reader = csv::Reader::from_path(path).map_err(csv_error)?;
    let names: Vec<String> = reader
        .headers()
        .map_err(csv_error)?
        .iter()
        .map(String::from)
        .collect();
    let mut columns: Vec<RawColumn> = names.iter().map(|n| empty_column(n)).collect();
    let mut record = csv::StringRecord::new();
    // The reader gives an error for a record with a wrong number of cells.
    while reader.read_record(&mut record).map_err(csv_error)? {
        for ((cell, column), name) in record.iter().zip(&mut columns).zip(&names) {
            match column {
                RawColumn::Number(values) => values.push(parse_number(cell).ok_or_else(|| {
                    let line = record.position().map_or(0, |p| line_of(path, p));
                    error(line, name, format!("{cell:?} is not a number"))
                })?),
                RawColumn::Value(values) => values.push(CellValue::Text(cell.to_string())),
            }
        }
    }
    Ok(RawTable { names, columns })
}

/// Changes an inline frame into a raw table.
///
/// The file of an error is "inline data". Its `line` is the line that the row has in a CSV
/// file: the first row is line 2.
pub(crate) fn from_inline(frame: &InlineFrame) -> Result<RawTable, ModelError> {
    let error = |row: usize, column: &str, reason: String| ModelError::Data {
        file: "inline data".into(),
        line: row as u64 + 2,
        column: column.to_string(),
        reason,
    };
    let names = frame.columns.clone();
    let mut columns: Vec<RawColumn> = names.iter().map(|n| empty_column(n)).collect();
    for (row, cells) in frame.data.iter().enumerate() {
        if cells.len() != names.len() {
            let reason = format!("{} cells, but {} columns", cells.len(), names.len());
            return Err(error(row, "", reason));
        }
        for ((cell, column), name) in cells.iter().zip(&mut columns).zip(&names) {
            match column {
                RawColumn::Number(values) => {
                    let number = match cell {
                        CellValue::Null => Some(f64::NAN),
                        CellValue::Int(v) => Some(*v as f64),
                        CellValue::Float(v) => Some(*v),
                        CellValue::Text(v) => parse_number(v),
                        CellValue::Bool(_) => None,
                    };
                    values
                        .push(number.ok_or_else(|| {
                            error(row, name, format!("{cell:?} is not a number"))
                        })?);
                }
                RawColumn::Value(values) => values.push(cell.clone()),
            }
        }
    }
    Ok(RawTable { names, columns })
}

/// Changes a raw table into an inline frame. The row labels are `0..n-1`.
pub(crate) fn to_inline(table: &RawTable) -> InlineFrame {
    let rows = table.columns.first().map_or(0, |column| match column {
        RawColumn::Number(values) => values.len(),
        RawColumn::Value(values) => values.len(),
    });
    let data = (0..rows)
        .map(|row| {
            table
                .columns
                .iter()
                .map(|column| match column {
                    RawColumn::Number(values) => CellValue::Float(values[row]),
                    RawColumn::Value(values) => values[row].clone(),
                })
                .collect()
        })
        .collect();
    InlineFrame {
        columns: table.names.clone(),
        data,
        index: Some((0..rows).map(|i| CellValue::Int(i as i64)).collect()),
    }
}

/// The values of the rows `rows` of the column `name`. `None` if the table has no such column.
fn numbers(raw: &RawTable, name: &str, rows: &[usize]) -> Result<Option<Vec<f64>>, ModelError> {
    let Some((_, column)) = raw.names.iter().zip(&raw.columns).find(|(n, _)| *n == name) else {
        return Ok(None);
    };
    let error = |row: usize, reason: &str| ModelError::Data {
        file: "data table".into(),
        // As in `from_inline`: the first row is line 2.
        line: row as u64 + 2,
        column: name.to_string(),
        reason: reason.into(),
    };
    let RawColumn::Number(values) = column else {
        return Err(error(0, "the column is not a column of numbers"));
    };
    rows.iter()
        .map(|&row| {
            values
                .get(row)
                .copied()
                .ok_or_else(|| error(row, "the column has no such row"))
        })
        .collect::<Result<_, _>>()
        .map(Some)
}

/// Prepares the rows `rows` of the table `raw` for a build.
///
/// The columns are `X Y Z nx ny nz tx ty tz gx gy gz w val coord interface polarity l u pair_id`.
/// An absent column is NaN, but `w` is 1 and `coord` is 0. A NaN `w` becomes 1. `polarity` is
/// 1 in every row. The table stores a vector in `vx vy vz` and its type in `vector_type`: for
/// each row with a `vx`, `vy` or `vz` that is not NaN, the function copies the three values
/// into the three columns of the type (`nx ny nz`, `gx gy gz` or `tx ty tz`) with no
/// arithmetic. No `vector_type` column, a `Null` cell or an empty text gives `normal`. The
/// function does not change `raw`.
///
/// A column that is not a column of numbers, or a row that is not in a column, is an error.
pub fn prepare_data(raw: &RawTable, rows: &[usize]) -> Result<PreparedData, ModelError> {
    let mut columns = Vec::with_capacity(PREPARED_COLUMNS.len());
    for name in &PREPARED_COLUMNS {
        let default = match *name {
            "w" | "polarity" => 1.0,
            "coord" => 0.0,
            _ => f64::NAN,
        };
        let values = match *name {
            "nx" | "ny" | "nz" | "tx" | "ty" | "tz" | "gx" | "gy" | "gz" => {
                vec![f64::NAN; rows.len()]
            }
            "polarity" => vec![1.0; rows.len()],
            _ => {
                let mut values =
                    numbers(raw, name, rows)?.unwrap_or_else(|| vec![default; rows.len()]);
                if *name == "w" {
                    values
                        .iter_mut()
                        .filter(|v| v.is_nan())
                        .for_each(|v| *v = 1.0);
                }
                values
            }
        };
        columns.push((*name, values));
    }
    if VECTOR_COLUMNS
        .iter()
        .any(|name| raw.names.iter().any(|n| n == name))
    {
        let vectors: Vec<Vec<f64>> = VECTOR_COLUMNS
            .iter()
            .map(|name| Ok(numbers(raw, name, rows)?.unwrap_or_else(|| vec![f64::NAN; rows.len()])))
            .collect::<Result<_, ModelError>>()?;
        let types = vector_types(raw, rows)?;
        for (i, vector_type) in types.into_iter().enumerate() {
            if vectors.iter().all(|v| v[i].is_nan()) {
                continue;
            }
            for (name, vector) in vector_type.prepared_columns().into_iter().zip(&vectors) {
                if let Some((_, values)) = columns.iter_mut().find(|(n, _)| *n == name) {
                    values[i] = vector[i];
                }
            }
        }
    }
    Ok(PreparedData {
        rows: rows.len(),
        columns,
    })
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

    /// The missing tokens of `pandas.read_csv`.
    const TOKENS: [&str; 19] = [
        "", "#N/A", "#N/A N/A", "#NA", "-1.#IND", "-1.#QNAN", "-NaN", "-nan", "1.#IND", "1.#QNAN",
        "<NA>", "N/A", "NA", "NULL", "NaN", "None", "n/a", "nan", "null",
    ];

    /// Writes `text` to a temporary CSV file, reads it and removes it.
    fn read(name: &str, text: &str) -> Result<RawTable, ModelError> {
        let path =
            std::env::temp_dir().join(format!("loop_data_{}_{name}.csv", std::process::id()));
        std::fs::write(&path, text).expect("write CSV");
        let table = read_csv(&path);
        let _ = std::fs::remove_file(&path);
        table
    }

    #[test]
    fn thickness_column_is_read_as_number() {
        let table = read(
            "thickness",
            "X,thickness
1,2.5
",
        )
        .expect("read");
        assert_eq!(table.names, ["X", "thickness"]);
        assert_eq!(table.columns[1], RawColumn::Number(vec![2.5]));
    }

    /// The line and the column of a data error.
    fn place(result: Result<RawTable, ModelError>) -> (u64, String) {
        match result {
            Err(ModelError::Data { line, column, .. }) => (line, column),
            other => panic!("not a data error: {other:?}"),
        }
    }

    fn text(value: &str) -> CellValue {
        CellValue::Text(value.into())
    }

    #[test]
    fn read_csv_each_missing_token() {
        let rows: String = TOKENS.iter().map(|t| format!("{t},{t}\n")).collect();
        let table = read("tokens", &format!("val,note\n{rows}")).expect("read");
        assert_eq!(
            table.columns,
            [
                RawColumn::Number(vec![f64::NAN; TOKENS.len()]),
                RawColumn::Value(TOKENS.iter().map(|t| text(t)).collect()),
            ]
        );
    }

    #[test]
    fn read_csv_types_the_columns() {
        let csv = "X,feature_name,type\n-3e2,007,\" a,b \"\ninf,,t\n";
        let table = read("types", csv).expect("read");
        assert_eq!(table.names, ["X", "feature_name", "type"]);
        assert_eq!(
            table.columns,
            [
                RawColumn::Number(vec![-300.0, f64::INFINITY]),
                RawColumn::Value(vec![text("007"), text("")]),
                RawColumn::Value(vec![text(" a,b "), text("t")]),
            ]
        );
    }

    #[test]
    fn read_csv_errors_name_the_line() {
        for (name, end) in [("lf", "\n"), ("crlf", "\r\n")] {
            let csv = |last: &str| ["X,Y", "1,2", last, ""].join(end);
            let bad = read(&format!("bad_{name}"), &csv("3,north"));
            assert_eq!(place(bad), (3, "Y".into()), "{name}");
            let short = read(&format!("short_{name}"), &csv("3"));
            assert_eq!(place(short).0, 3, "{name}");
            let long = read(&format!("long_{name}"), &csv("3,4,5"));
            assert_eq!(place(long).0, 3, "{name}");
        }
        // Blank lines count as lines of the file. A byte order mark changes nothing.
        let blank = read("blank", "X,Y\n1,2\n\n\n3,north\n");
        assert_eq!(place(blank), (5, "Y".into()));
        let mark = read("mark", "\u{feff}X,Y\r\n1,2\r\n\r\n3,north\r\n");
        assert_eq!(place(mark), (4, "Y".into()));
        assert_eq!(place(read_csv(Path::new("no_folder/absent.csv"))).0, 0);
    }

    #[test]
    fn from_inline_types_the_columns() {
        let mut data: Vec<Vec<CellValue>> = TOKENS.iter().map(|t| vec![text(t); 2]).collect();
        data.push(vec![CellValue::Null; 2]);
        data.push(vec![CellValue::Int(7); 2]);
        data.push(vec![text("2.5"), CellValue::Bool(true)]);
        let frame = InlineFrame {
            columns: vec!["val".into(), "note".into()],
            data,
            index: None,
        };
        let table = from_inline(&frame).expect("table");
        let mut numbers = vec![f64::NAN; TOKENS.len() + 1];
        numbers.extend([7.0, 2.5]);
        let mut values: Vec<CellValue> = TOKENS.iter().map(|t| text(t)).collect();
        values.extend([CellValue::Null, CellValue::Int(7), CellValue::Bool(true)]);
        assert_eq!(
            table.columns,
            [RawColumn::Number(numbers), RawColumn::Value(values)]
        );
    }

    #[test]
    fn from_inline_errors_name_the_line() {
        let frame = |last: Vec<CellValue>| InlineFrame {
            columns: vec!["X".into()],
            data: vec![vec![CellValue::Int(1)], last],
            index: None,
        };
        for bad in [text("north"), CellValue::Bool(true)] {
            assert_eq!(place(from_inline(&frame(vec![bad]))), (3, "X".into()));
        }
        assert_eq!(place(from_inline(&frame(vec![]))).0, 3);
    }

    #[test]
    fn to_inline_writes_the_index() {
        let table = RawTable {
            names: vec!["X".into(), "note".into()],
            columns: vec![
                RawColumn::Number(vec![f64::NAN, 2.0]),
                RawColumn::Value(vec![text("a"), CellValue::Null]),
            ],
        };
        let frame = to_inline(&table);
        assert_eq!(frame.columns, table.names);
        assert_eq!(
            frame.data,
            [
                [CellValue::Float(f64::NAN), text("a")],
                [CellValue::Float(2.0), CellValue::Null],
            ]
        );
        assert_eq!(
            frame.index,
            Some(vec![CellValue::Int(0), CellValue::Int(1)])
        );
        assert_eq!(from_inline(&frame).expect("table"), table);
    }

    /// A table of `Number` columns and `Value` columns.
    fn table(numbers: &[(&str, Vec<f64>)], values: &[(&str, Vec<CellValue>)]) -> RawTable {
        let mut table = RawTable {
            names: vec![],
            columns: vec![],
        };
        for (name, column) in numbers {
            table.names.push(name.to_string());
            table.columns.push(RawColumn::Number(column.clone()));
        }
        for (name, column) in values {
            table.names.push(name.to_string());
            table.columns.push(RawColumn::Value(column.clone()));
        }
        table
    }

    /// The column `name` of prepared data.
    fn prepared<'a>(data: &'a PreparedData, name: &str) -> &'a [f64] {
        &data.columns.iter().find(|(n, _)| *n == name).expect(name).1
    }

    /// The `column`, the `line` and the `reason` of a data error.
    fn data_error(result: Result<(), ModelError>) -> (String, u64, String) {
        match result {
            Err(ModelError::Data {
                column,
                line,
                reason,
                ..
            }) => (column, line, reason),
            other => panic!("not a data error: {other:?}"),
        }
    }

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn vector_type_parse_any_letter_case_without_trim() {
        assert_eq!(VectorType::parse("normal"), Some(VectorType::Normal));
        assert_eq!(VectorType::parse("Gradient"), Some(VectorType::Gradient));
        assert_eq!(VectorType::parse("GRADIENT"), Some(VectorType::Gradient));
        assert_eq!(VectorType::parse("tangent"), Some(VectorType::Tangent));
        assert_eq!(VectorType::parse(" normal"), None);
        assert_eq!(VectorType::parse("x"), None);
    }

    #[test]
    fn vector_type_name_and_prepared_columns() {
        assert_eq!(VectorType::Normal.name(), "normal");
        assert_eq!(VectorType::Gradient.name(), "gradient");
        assert_eq!(VectorType::Tangent.name(), "tangent");
        assert_eq!(VectorType::Normal.prepared_columns(), ["nx", "ny", "nz"]);
        assert_eq!(VectorType::Gradient.prepared_columns(), ["gx", "gy", "gz"]);
        assert_eq!(VectorType::Tangent.prepared_columns(), ["tx", "ty", "tz"]);
    }

    #[test]
    fn check_column_names_old_vector_columns() {
        let result = check_column_names(&names(&["X", "gx", "Y", "nx"]), "a.csv");
        let reason = "the columns gx, nx are version 2 columns: give the vector as vx, vy, vz \
                      with a vector_type column (normal, gradient or tangent), or convert the \
                      version 2 recipe with loop-model convert";
        assert_eq!(data_error(result), ("gx".into(), 1, reason.into()));
    }

    #[test]
    fn check_column_names_angle_columns() {
        let result = check_column_names(&names(&["dip", "X", "strike"]), "a.csv");
        let reason = "the columns dip, strike are not stored in a version 3 table: the table \
                      stores each orientation as vx, vy, vz and vector_type; import them with \
                      Model.import_orientations, RecipeBuilder.import_orientations or \
                      loop-model convert --orientations import";
        assert_eq!(data_error(result), ("dip".into(), 1, reason.into()));
    }

    #[test]
    fn check_column_names_old_names_come_before_angle_names() {
        let result = check_column_names(&names(&["strike", "nx"]), "a.csv");
        let (column, line, reason) = data_error(result);
        assert_eq!((column.as_str(), line), ("nx", 1));
        assert!(reason.starts_with("the columns nx are version 2 columns"));
    }

    #[test]
    fn check_column_names_accepts_version_3_names() {
        let list = names(&["X", "Y", "Z", "vx", "vy", "vz", "vector_type"]);
        assert!(check_column_names(&list, "a.csv").is_ok());
    }

    #[test]
    fn check_vector_table_unknown_type() {
        let t = table(
            &[
                ("vx", vec![1.0, 1.0]),
                ("vy", vec![0.0, 0.0]),
                ("vz", vec![0.0, 0.0]),
            ],
            &[("vector_type", vec![text("normal"), text("up")])],
        );
        let reason = "the vector type \"up\" is not known: use normal, gradient or tangent";
        assert_eq!(
            data_error(check_vector_table(&t, "a.csv")),
            ("vector_type".into(), 3, reason.into())
        );
    }

    #[test]
    fn check_vector_table_unknown_type_of_a_number_cell() {
        let t = table(
            &[("vx", vec![1.0]), ("vy", vec![0.0]), ("vz", vec![0.0])],
            &[("vector_type", vec![CellValue::Int(3)])],
        );
        let reason = "the vector type \"3\" is not known: use normal, gradient or tangent";
        assert_eq!(
            data_error(check_vector_table(&t, "a.csv")),
            ("vector_type".into(), 2, reason.into())
        );
    }

    #[test]
    fn check_vector_table_partial_vector() {
        let t = table(
            &[
                ("vx", vec![1.0, 1.0]),
                ("vy", vec![0.0, f64::NAN]),
                ("vz", vec![0.0, 2.0]),
            ],
            &[],
        );
        let reason = "the row has vx, vz but no vy: give all three of vx, vy, vz";
        assert_eq!(
            data_error(check_vector_table(&t, "a.csv")),
            ("vy".into(), 3, reason.into())
        );
    }

    #[test]
    fn check_vector_table_partial_vector_with_an_absent_column() {
        let t = table(&[("vx", vec![1.0])], &[]);
        let (column, line, reason) = data_error(check_vector_table(&t, "a.csv"));
        assert_eq!((column.as_str(), line), ("vy", 2));
        assert_eq!(
            reason,
            "the row has vx but no vy, vz: give all three of vx, vy, vz"
        );
    }

    #[test]
    fn check_vector_table_type_without_vector() {
        let t = table(
            &[
                ("vx", vec![1.0, f64::NAN]),
                ("vy", vec![0.0, f64::NAN]),
                ("vz", vec![0.0, f64::NAN]),
            ],
            &[("vector_type", vec![text("normal"), text("tangent")])],
        );
        let reason = "the row has the vector type \"tangent\" but no vx, vy, vz";
        assert_eq!(
            data_error(check_vector_table(&t, "a.csv")),
            ("vector_type".into(), 3, reason.into())
        );
    }

    #[test]
    fn prepare_data_routes_each_type_with_the_same_bits() {
        let (a, b, c) = (0.1 + 0.2, -1.0 / 3.0, 1e-300);
        let t = table(
            &[
                ("vx", vec![a, b, c]),
                ("vy", vec![b, c, a]),
                ("vz", vec![c, a, b]),
            ],
            &[(
                "vector_type",
                vec![text("normal"), text("Gradient"), text("TANGENT")],
            )],
        );
        let data = prepare_data(&t, &[0, 1, 2]).expect("prepare");
        let bits = |name: &str| {
            prepared(&data, name)
                .iter()
                .map(|v| v.to_bits())
                .collect::<Vec<_>>()
        };
        let nan = f64::NAN.to_bits();
        assert_eq!(bits("nx"), [a.to_bits(), nan, nan]);
        assert_eq!(bits("ny"), [b.to_bits(), nan, nan]);
        assert_eq!(bits("nz"), [c.to_bits(), nan, nan]);
        assert_eq!(bits("gx"), [nan, b.to_bits(), nan]);
        assert_eq!(bits("gy"), [nan, c.to_bits(), nan]);
        assert_eq!(bits("gz"), [nan, a.to_bits(), nan]);
        assert_eq!(bits("tx"), [nan, nan, c.to_bits()]);
        assert_eq!(bits("ty"), [nan, nan, a.to_bits()]);
        assert_eq!(bits("tz"), [nan, nan, b.to_bits()]);
    }

    #[test]
    fn prepare_data_without_vector_type_column_gives_normal() {
        let t = table(
            &[("vx", vec![1.0]), ("vy", vec![2.0]), ("vz", vec![3.0])],
            &[],
        );
        let data = prepare_data(&t, &[0]).expect("prepare");
        assert_eq!(prepared(&data, "nx"), [1.0]);
        assert_eq!(prepared(&data, "ny"), [2.0]);
        assert_eq!(prepared(&data, "nz"), [3.0]);
        assert!(prepared(&data, "gx")[0].is_nan());
    }

    #[test]
    fn prepare_data_null_and_empty_type_give_normal() {
        let t = table(
            &[
                ("vx", vec![1.0, 4.0]),
                ("vy", vec![2.0, 5.0]),
                ("vz", vec![3.0, 6.0]),
            ],
            &[("vector_type", vec![CellValue::Null, text("")])],
        );
        let data = prepare_data(&t, &[0, 1]).expect("prepare");
        assert_eq!(prepared(&data, "nx"), [1.0, 4.0]);
        assert_eq!(prepared(&data, "nz"), [3.0, 6.0]);
        assert!(prepared(&data, "tx").iter().all(|v| v.is_nan()));
    }

    #[test]
    fn prepare_data_polarity_is_all_one() {
        let t = table(
            &[
                ("vx", vec![1.0, 1.0]),
                ("vy", vec![0.0, 0.0]),
                ("vz", vec![0.0, 0.0]),
            ],
            &[("vector_type", vec![text("gradient"), text("tangent")])],
        );
        let data = prepare_data(&t, &[0, 1]).expect("prepare");
        assert_eq!(prepared(&data, "polarity"), [1.0, 1.0]);
    }
}

/// Tests that the reader of a cell gives the same result as the old untagged enum.
#[cfg(test)]
mod cell_equivalence {
    use super::*;
    use std::path::{Path, PathBuf};

    /// A copy of the old `CellValue`, with the same variants in the same order.
    #[derive(Debug, Deserialize)]
    #[serde(untagged)]
    enum OldCell {
        Null,
        Bool(bool),
        Int(i64),
        Float(f64),
        Text(String),
    }

    /// True if the old cell and the new cell are equal. Floats are equal by their bits.
    fn same(old: &OldCell, new: &CellValue) -> bool {
        match (old, new) {
            (OldCell::Null, CellValue::Null) => true,
            (OldCell::Bool(a), CellValue::Bool(b)) => a == b,
            (OldCell::Int(a), CellValue::Int(b)) => a == b,
            (OldCell::Float(a), CellValue::Float(b)) => a.to_bits() == b.to_bits(),
            (OldCell::Text(a), CellValue::Text(b)) => a == b,
            _ => false,
        }
    }

    /// Compares two results: both Ok and equal, or both Err.
    fn check<T, U>(what: &str, old: Result<OldCell, T>, new: Result<CellValue, U>)
    where
        T: std::fmt::Display,
        U: std::fmt::Display,
    {
        match (old, new) {
            (Ok(o), Ok(n)) => assert!(same(&o, &n), "{what}: old {o:?}, new {n:?}"),
            (Err(_), Err(_)) => {}
            (Ok(o), Err(e)) => panic!("{what}: old {o:?}, new error {e}"),
            (Err(e), Ok(n)) => panic!("{what}: old error {e}, new {n:?}"),
        }
    }

    fn json_text(text: &str) {
        check(
            &format!("json {text}"),
            serde_json::from_str::<OldCell>(text),
            serde_json::from_str::<CellValue>(text),
        );
    }

    fn yaml_text(text: &str) {
        check(
            &format!("yaml {text}"),
            serde_yaml_ng::from_str::<OldCell>(text),
            serde_yaml_ng::from_str::<CellValue>(text),
        );
    }

    #[test]
    fn edge_cases_from_json_and_yaml_text() {
        let both = [
            "null",
            "true",
            "false",
            "0",
            "-0",
            "-0.0",
            "1",
            "+1",
            "1e5",
            "1E5",
            "1.5e-3",
            "9223372036854775807",
            "9223372036854775808",
            "18446744073709551616",
            "-9223372036854775808",
            "-9223372036854775809",
            "1.0",
            "\"\"",
            "\"gradient\"",
            "\"NaN\"",
            "\"1.5\"",
            "\"a,b\"",
            "\"say \\\"x\\\"\"",
            "\"\u{feff}text\"",
            "\"\\r\\n\"",
            "[1]",
            "{\"a\":1}",
            "[]",
            "{}",
            "",
        ];
        for text in both {
            json_text(text);
            yaml_text(text);
        }
        let yaml_only = [
            ".nan",
            ".NaN",
            ".inf",
            "-.inf",
            "+.inf",
            "~",
            "yes",
            "no",
            "0x1F",
            "0o17",
            "1_000",
            "'1.5'",
            "'a,b'",
            "\"\\r\\n\"",
            "[1]",
            "{a: 1}",
            "!!str 1",
            "!!int \"1\"",
        ];
        for text in yaml_only {
            yaml_text(text);
        }
        // A deserializer that calls `visit_bytes`: UTF-8 bytes are a text, other bytes are an error.
        for bytes in [&b"abc"[..], b"", b"\xff", b"a\xc3"] {
            use serde::de::value::{BytesDeserializer, Error};
            check(
                &format!("bytes {bytes:?}"),
                OldCell::deserialize(BytesDeserializer::<Error>::new(bytes)),
                CellValue::deserialize(BytesDeserializer::<Error>::new(bytes)),
            );
        }
        // The cases of the list must also hold in a sequence, as a row of a frame.
        json_text("[1]");
        let row = "[null, true, 1, 1.5, \"x\", 9223372036854775808]";
        let old: Vec<OldCell> = serde_json::from_str(row).expect("old row");
        let new: Vec<CellValue> = serde_json::from_str(row).expect("new row");
        assert_eq!(old.len(), new.len());
        assert!(old.iter().zip(&new).all(|(o, n)| same(o, n)));
    }

    /// The files with the extension `json`, `yaml` or `yml` below `dir`.
    fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        let mut entries: Vec<_> = entries.flatten().map(|e| e.path()).collect();
        entries.sort();
        for path in entries {
            if path.is_dir() {
                collect(&path, out);
            } else if matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("json" | "yaml" | "yml")
            ) {
                out.push(path);
            }
        }
    }

    /// Counts of what the walk found.
    #[derive(Default)]
    struct Counts {
        /// The canonical texts of the leaves that were compared. Each distinct leaf is compared once.
        seen: std::collections::HashSet<String>,
        frames: usize,
        frame_cells: usize,
    }

    fn check_json_leaf(file: &Path, leaf: &serde_json::Value, counts: &mut Counts) {
        if !counts.seen.insert(format!("json {leaf}")) {
            return;
        }
        let what = format!("{} json leaf {leaf}", file.display());
        check(
            &what,
            serde_json::from_value::<OldCell>(leaf.clone()),
            serde_json::from_value::<CellValue>(leaf.clone()),
        );
        if leaf.is_number() {
            let text = leaf.to_string();
            check(
                &format!("{what} as text"),
                serde_json::from_str::<OldCell>(&text),
                serde_json::from_str::<CellValue>(&text),
            );
        }
    }

    fn walk_json(file: &Path, value: &serde_json::Value, counts: &mut Counts) {
        match value {
            serde_json::Value::Array(items) => {
                for item in items {
                    walk_json(file, item, counts);
                }
            }
            serde_json::Value::Object(map) => {
                if let Some(data) = map
                    .get("dataframe")
                    .and_then(|d| d.get("data"))
                    .filter(|d| d.is_array())
                {
                    let text = data.to_string();
                    let old: Vec<Vec<OldCell>> = serde_json::from_str(&text).expect("old frame");
                    let new: Vec<Vec<CellValue>> = serde_json::from_str(&text).expect("new frame");
                    assert_eq!(old.len(), new.len());
                    for (o, n) in old.iter().zip(&new) {
                        assert_eq!(o.len(), n.len());
                        assert!(
                            o.iter().zip(n).all(|(a, b)| same(a, b)),
                            "{}",
                            file.display()
                        );
                        counts.frame_cells += n.len();
                    }
                    counts.frames += 1;
                }
                for item in map.values() {
                    walk_json(file, item, counts);
                }
            }
            leaf => check_json_leaf(file, leaf, counts),
        }
    }

    fn walk_yaml(file: &Path, value: &serde_yaml_ng::Value, counts: &mut Counts) {
        use serde_yaml_ng::Value;
        match value {
            Value::Sequence(items) => {
                for item in items {
                    walk_yaml(file, item, counts);
                }
            }
            Value::Mapping(map) => {
                if let Some(data) = map
                    .get("dataframe")
                    .and_then(|d| d.get("data"))
                    .filter(|d| d.is_sequence())
                {
                    let text = serde_yaml_ng::to_string(data).expect("yaml text");
                    let old: Vec<Vec<OldCell>> = serde_yaml_ng::from_str(&text).expect("old frame");
                    let new: Vec<Vec<CellValue>> =
                        serde_yaml_ng::from_str(&text).expect("new frame");
                    assert_eq!(old.len(), new.len());
                    for (o, n) in old.iter().zip(&new) {
                        assert_eq!(o.len(), n.len());
                        assert!(
                            o.iter().zip(n).all(|(a, b)| same(a, b)),
                            "{}",
                            file.display()
                        );
                        counts.frame_cells += n.len();
                    }
                    counts.frames += 1;
                }
                for item in map.values() {
                    walk_yaml(file, item, counts);
                }
            }
            Value::Tagged(tagged) => walk_yaml(file, &tagged.value, counts),
            leaf => {
                let key = serde_yaml_ng::to_string(leaf).expect("yaml text");
                if !counts.seen.insert(format!("yaml {key}")) {
                    return;
                }
                check(
                    &format!("{} yaml leaf {leaf:?}", file.display()),
                    serde_yaml_ng::from_value::<OldCell>(leaf.clone()),
                    serde_yaml_ng::from_value::<CellValue>(leaf.clone()),
                );
            }
        }
    }

    #[test]
    fn fixture_files_give_the_same_cells() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut files = Vec::new();
        collect(&root.join("tests/data"), &mut files);
        collect(&root.join("../../tests/model_golden"), &mut files);
        let mut counts = Counts::default();
        let mut parsed = 0;
        for file in &files {
            let text = std::fs::read_to_string(file).expect("read fixture");
            if file.extension().is_some_and(|e| e == "json") {
                // A file that is not one JSON value (for example, a line file) is skipped.
                if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) {
                    walk_json(file, &value, &mut counts);
                    parsed += 1;
                }
            } else if let Ok(value) = serde_yaml_ng::from_str::<serde_yaml_ng::Value>(&text) {
                walk_yaml(file, &value, &mut counts);
                parsed += 1;
            }
        }
        println!(
            "files {} parsed {parsed} distinct leaves {} frames {} frame cells {}",
            files.len(),
            counts.seen.len(),
            counts.frames,
            counts.frame_cells
        );
        assert!(parsed >= MIN_FILES, "files parsed: {parsed}");
        assert!(
            counts.seen.len() >= MIN_LEAVES,
            "leaves: {}",
            counts.seen.len()
        );
        assert!(
            counts.frame_cells >= MIN_FRAME_CELLS,
            "cells: {}",
            counts.frame_cells
        );
    }

    // These minimums are about half of the counts now (213 files, 79,404 distinct leaves,
    // 4,635 frame cells). They only guard against an empty walk. A fixture can be added or removed.
    const MIN_FILES: usize = 100;
    const MIN_LEAVES: usize = 39_000;
    const MIN_FRAME_CELLS: usize = 2_300;
}
