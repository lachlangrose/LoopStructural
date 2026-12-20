//! Import and export of orientations: old vector sets, strike and dip, and polarity
//! become `vx vy vz` and `vector_type`, and the reverse for strike and dip.

use std::fs::{self, File};
use std::path::{Path, PathBuf};

use crate::data::{
    ANGLE_COLUMNS, CellValue, OLD_VECTOR_COLUMNS, RawColumn, RawTable, VECTOR_COLUMNS, VECTOR_TYPE,
    VectorType, check_vector_table, read_csv, vector_types,
};
use crate::error::ModelError;
use crate::save::write_csv;

/// The texts that mean "no value" in a number cell (the same as the table reader).
const MISSING: [&str; 19] = [
    "", "#N/A", "#N/A N/A", "#NA", "-1.#IND", "-1.#QNAN", "-NaN", "-nan", "1.#IND", "1.#QNAN",
    "<NA>", "N/A", "NA", "NULL", "NaN", "None", "n/a", "nan", "null",
];

/// The unit vector of a strike and a dip in degrees. The rule of `prepare_data` before
/// spec 033: `v = [sin d cos s, -sin d sin s, cos d]`, each component divided by |v|.
pub fn vector_from_strike_dip(strike: f64, dip: f64) -> [f64; 3] {
    let (s, d) = (strike.to_radians(), dip.to_radians());
    let vector = [d.sin() * s.cos(), -d.sin() * s.sin(), d.cos()];
    let length = vector.iter().map(|c| c * c).sum::<f64>().sqrt();
    vector.map(|component| component / length)
}

/// The strike and the dip in degrees of a vector: dip = acos(vz / |v|) (clamped to
/// [-1, 1]), strike = atan2(-vy, vx) in [0, 360). A zero or NaN vector gives (NaN, NaN).
/// It is the inverse of `vector_from_strike_dip` for dip in (0, 180).
pub fn strike_dip_from_vector(v: [f64; 3]) -> (f64, f64) {
    let length = v.iter().map(|c| c * c).sum::<f64>().sqrt();
    if length.is_nan() || length == 0.0 {
        return (f64::NAN, f64::NAN);
    }
    let dip = (v[2] / length).clamp(-1.0, 1.0).acos().to_degrees();
    let strike = (-v[1]).atan2(v[0]).to_degrees().rem_euclid(360.0);
    // A tiny negative angle can round to 360 in `rem_euclid`.
    (if strike >= 360.0 { 0.0 } else { strike }, dip)
}

/// The result of an import.
pub struct ImportReport {
    /// The table with `vx vy vz` and `vector_type`.
    pub table: RawTable,
    /// The number of input rows that had two or more vector sets.
    pub split_rows: usize,
    /// The number of output rows that the polarity flipped.
    pub flipped_rows: usize,
    /// The number of rows that had a strike and a dip.
    pub strike_dip_rows: usize,
}

/// The number of rows of a table.
fn row_count(table: &RawTable) -> usize {
    table.columns.first().map_or(0, |column| match column {
        RawColumn::Number(values) => values.len(),
        RawColumn::Value(values) => values.len(),
    })
}

/// The error of a cell of the row `row`.
fn cell_error(file: &str, row: usize, column: &str, reason: String) -> ModelError {
    ModelError::Data {
        file: file.into(),
        line: row as u64 + 2,
        column: column.into(),
        reason,
    }
}

/// The cell of a column at `row`.
fn cell_at(column: &RawColumn, row: usize) -> CellValue {
    match column {
        RawColumn::Number(values) => match values[row] {
            v if v.is_nan() => CellValue::Null,
            v => CellValue::Float(v),
        },
        RawColumn::Value(values) => values[row].clone(),
    }
}

/// The number of the column `name`, row by row. `None` if the table has no such column.
/// A text that is not a number is an error.
fn read_numbers(table: &RawTable, name: &str, file: &str) -> Result<Option<Vec<f64>>, ModelError> {
    let Some(index) = table.names.iter().position(|n| n == name) else {
        return Ok(None);
    };
    let values = match &table.columns[index] {
        RawColumn::Number(values) => values.clone(),
        RawColumn::Value(cells) => cells
            .iter()
            .enumerate()
            .map(|(row, cell)| match cell {
                CellValue::Null => Ok(f64::NAN),
                CellValue::Int(v) => Ok(*v as f64),
                CellValue::Float(v) => Ok(*v),
                CellValue::Text(text) if MISSING.contains(&text.as_str()) => Ok(f64::NAN),
                CellValue::Text(text) => text
                    .parse()
                    .map_err(|_| cell_error(file, row, name, format!("{text:?} is not a number"))),
                CellValue::Bool(v) => {
                    Err(cell_error(file, row, name, format!("{v} is not a number")))
                }
            })
            .collect::<Result<_, _>>()?,
    };
    Ok(Some(values))
}

/// The three components of a set, row by row. `None` if the table has none of the columns.
fn read_set(
    table: &RawTable,
    names: [&str; 3],
    file: &str,
) -> Result<Option<[Vec<f64>; 3]>, ModelError> {
    let mut parts = Vec::with_capacity(3);
    for name in names {
        parts.push(read_numbers(table, name, file)?);
    }
    if parts.iter().all(Option::is_none) {
        return Ok(None);
    }
    let rows = row_count(table);
    let [x, y, z]: [Vec<f64>; 3] = parts
        .into_iter()
        .map(|part| part.unwrap_or_else(|| vec![f64::NAN; rows]))
        .collect::<Vec<_>>()
        .try_into()
        .unwrap_or_default();
    Ok(Some([x, y, z]))
}

/// The vector of a row of a set. `None` if all components are NaN.
fn set_at(set: &Option<[Vec<f64>; 3]>, row: usize) -> Option<[f64; 3]> {
    let set = set.as_ref()?;
    let v = [set[0][row], set[1][row], set[2][row]];
    v.iter().any(|c| !c.is_nan()).then_some(v)
}

/// A cell that gives a vector type text: `None` for a null or an empty text.
fn given_type(cell: CellValue) -> Option<CellValue> {
    match cell {
        CellValue::Null => None,
        CellValue::Text(ref text) if text.is_empty() => None,
        other => Some(other),
    }
}

/// A row of the result of an import.
struct OutRow {
    /// The input row that the output row copies.
    source: usize,
    /// The vector, or NaN for a row with no vector.
    vector: [f64; 3],
    /// The `vector_type` cell.
    kind: CellValue,
}

/// Import a table: old vector sets, strike and dip, and polarity become `vx vy vz` and
/// `vector_type`. `file` names the table in errors.
pub fn import_orientations(
    table: &RawTable,
    vector_type: VectorType,
    file: &str,
) -> Result<ImportReport, ModelError> {
    let rows = row_count(table);
    let mut old = Vec::with_capacity(OLD_VECTOR_COLUMNS.len());
    for (_, names) in OLD_VECTOR_COLUMNS {
        old.push(read_set(table, names, file)?);
    }
    let given = read_set(table, VECTOR_COLUMNS, file)?;
    let strike = read_numbers(table, ANGLE_COLUMNS[0], file)?;
    let dip = read_numbers(table, ANGLE_COLUMNS[1], file)?;
    let polarity = read_numbers(table, ANGLE_COLUMNS[2], file)?;
    let type_column = table
        .names
        .iter()
        .position(|n| n == VECTOR_TYPE)
        .map(|i| &table.columns[i]);

    let mut out = Vec::with_capacity(rows);
    let mut split_rows = 0;
    let mut flipped_rows = 0;
    let mut strike_dip_rows = 0;
    for row in 0..rows {
        let sign = match polarity.as_ref().map_or(f64::NAN, |p| p[row]) {
            p if p.is_nan() || p == 1.0 => 1.0,
            p if p == 0.0 || p == -1.0 => -1.0,
            p => {
                return Err(cell_error(
                    file,
                    row,
                    ANGLE_COLUMNS[2],
                    format!("the polarity {p} is not 1, -1 or 0"),
                ));
            }
        };
        let angles = match (
            strike.as_ref().map_or(f64::NAN, |s| s[row]),
            dip.as_ref().map_or(f64::NAN, |d| d[row]),
        ) {
            (s, d) if s.is_nan() && d.is_nan() => None,
            (_, d) if d.is_nan() => {
                return Err(cell_error(
                    file,
                    row,
                    ANGLE_COLUMNS[1],
                    "the row has strike but no dip".into(),
                ));
            }
            (s, _) if s.is_nan() => {
                return Err(cell_error(
                    file,
                    row,
                    ANGLE_COLUMNS[0],
                    "the row has dip but no strike".into(),
                ));
            }
            (s, d) => Some((s, d)),
        };

        // The sets of the row, in the order of the import rule.
        let mut sets: Vec<([f64; 3], CellValue)> = Vec::new();
        for ((kind, _), set) in OLD_VECTOR_COLUMNS.iter().zip(&old) {
            if let Some(v) = set_at(set, row) {
                sets.push((v.map(|c| c * sign), CellValue::Text(kind.name().into())));
            }
        }
        let own_type = type_column.and_then(|column| given_type(cell_at(column, row)));
        if let Some(v) = set_at(&given, row) {
            let kind = own_type
                .clone()
                .unwrap_or_else(|| CellValue::Text(VectorType::Normal.name().into()));
            sets.push((v.map(|c| c * sign), kind));
        }
        if let Some((s, d)) = angles {
            if !sets.is_empty() {
                return Err(cell_error(
                    file,
                    row,
                    ANGLE_COLUMNS[0],
                    "the row has a vector and a strike and dip: give one orientation for each row"
                        .into(),
                ));
            }
            strike_dip_rows += 1;
            let v = vector_from_strike_dip(s, d);
            sets.push((
                v.map(|c| c * sign),
                CellValue::Text(vector_type.name().into()),
            ));
        }

        if sets.len() > 1 {
            split_rows += 1;
        }
        if sets.is_empty() {
            // A row with no set keeps a type cell that the input gave: the check reports it.
            out.push(OutRow {
                source: row,
                vector: [f64::NAN; 3],
                kind: own_type.unwrap_or(CellValue::Null),
            });
        }
        for (vector, kind) in sets {
            if sign < 0.0 {
                flipped_rows += 1;
            }
            out.push(OutRow {
                source: row,
                vector,
                kind,
            });
        }
    }

    let new_columns = |name: &str| -> RawColumn {
        match VECTOR_COLUMNS.iter().position(|n| *n == name) {
            Some(i) => RawColumn::Number(out.iter().map(|r| r.vector[i]).collect()),
            None => RawColumn::Value(out.iter().map(|r| r.kind.clone()).collect()),
        }
    };
    let added: Vec<&str> = VECTOR_COLUMNS.into_iter().chain([VECTOR_TYPE]).collect();
    let removed = |name: &String| {
        OLD_VECTOR_COLUMNS
            .iter()
            .any(|(_, names)| names.contains(&name.as_str()))
            || ANGLE_COLUMNS.contains(&name.as_str())
    };
    let mut names = Vec::new();
    let mut columns = Vec::new();
    for (name, column) in table.names.iter().zip(&table.columns) {
        if removed(name) {
            continue;
        }
        names.push(name.clone());
        if added.contains(&name.as_str()) {
            columns.push(new_columns(name));
        } else {
            columns.push(match column {
                RawColumn::Number(values) => {
                    RawColumn::Number(out.iter().map(|r| values[r.source]).collect())
                }
                RawColumn::Value(cells) => {
                    RawColumn::Value(out.iter().map(|r| cells[r.source].clone()).collect())
                }
            });
        }
    }
    for name in added {
        if !names.iter().any(|n| n == name) {
            names.push(name.to_string());
            columns.push(new_columns(name));
        }
    }
    let result = RawTable { names, columns };
    check_vector_table(&result, file)?;
    Ok(ImportReport {
        table: result,
        split_rows,
        flipped_rows,
        strike_dip_rows,
    })
}

/// The result of an export.
pub struct ExportedTable {
    /// The table with the columns `strike` and `dip` added at the end.
    pub table: RawTable,
    /// The number of tangent rows. Their strike and dip are empty.
    pub tangent_rows: usize,
}

/// Add `strike` and `dip` (degrees) from the vector of each `normal` and `gradient` row.
pub fn export_orientations(table: &RawTable, file: &str) -> Result<ExportedTable, ModelError> {
    check_vector_table(table, file)?;
    let rows = row_count(table);
    let set = read_set(table, VECTOR_COLUMNS, file)?;
    let all_rows: Vec<usize> = (0..rows).collect();
    let types = vector_types(table, &all_rows)?;
    let mut strike = Vec::with_capacity(rows);
    let mut dip = Vec::with_capacity(rows);
    let mut tangent_rows = 0;
    for (row, kind) in types.into_iter().enumerate() {
        let (s, d) = match (kind, set_at(&set, row)) {
            (VectorType::Tangent, Some(_)) => {
                tangent_rows += 1;
                (f64::NAN, f64::NAN)
            }
            (_, Some(v)) => strike_dip_from_vector(v),
            (_, None) => (f64::NAN, f64::NAN),
        };
        strike.push(s);
        dip.push(d);
    }
    let mut result = table.clone();
    result.names.push(ANGLE_COLUMNS[0].into());
    result.columns.push(RawColumn::Number(strike));
    result.names.push(ANGLE_COLUMNS[1].into());
    result.columns.push(RawColumn::Number(dip));
    Ok(ExportedTable {
        table: result,
        tangent_rows,
    })
}

/// Write `table` as CSV to `<output>.tmp-<pid>`, then rename it to `output`.
fn write_table(table: &RawTable, output: &Path) -> Result<(), ModelError> {
    let mut name = output.as_os_str().to_owned();
    name.push(format!(".tmp-{}", std::process::id()));
    let temp = PathBuf::from(name);
    let fail = |e: std::io::Error| ModelError::Recipe {
        path: output.display().to_string(),
        reason: format!("the write failed: {e}"),
    };
    let written = File::create(&temp)
        .and_then(|file| write_csv(file, table))
        .and_then(|file| file.sync_all())
        .and_then(|()| fs::rename(&temp, output));
    if let Err(e) = written {
        // A temporary file that is not there is not an error.
        let _ = fs::remove_file(&temp);
        return Err(fail(e));
    }
    Ok(())
}

/// Import the CSV table `input` and write the CSV table `output`. Returns the notes.
pub fn import_file(
    input: &Path,
    output: &Path,
    vector_type: VectorType,
) -> Result<Vec<String>, ModelError> {
    let table = read_csv(input)?;
    let report = import_orientations(&table, vector_type, &input.display().to_string())?;
    write_table(&report.table, output)?;
    let mut notes = Vec::new();
    if report.strike_dip_rows > 0 {
        notes.push(format!(
            "imported {} strike and dip rows as {}",
            report.strike_dip_rows,
            vector_type.name()
        ));
    }
    if report.split_rows > 0 {
        notes.push(format!(
            "split {} rows with two or more vector sets into one row for each set",
            report.split_rows
        ));
    }
    if report.flipped_rows > 0 {
        notes.push(format!(
            "applied a polarity of -1 to {} rows",
            report.flipped_rows
        ));
    }
    Ok(notes)
}

/// Export the CSV table `input` and write the CSV table `output`. Returns the notes.
pub fn export_file(input: &Path, output: &Path) -> Result<Vec<String>, ModelError> {
    let table = read_csv(input)?;
    let exported = export_orientations(&table, &input.display().to_string())?;
    write_table(&exported.table, output)?;
    let mut notes = Vec::new();
    if exported.tangent_rows > 0 {
        notes.push(format!(
            "{} tangent rows have no strike and dip",
            exported.tangent_rows
        ));
    }
    Ok(notes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{CellValue, RawColumn};

    fn nums(name: &str, values: &[f64]) -> (String, RawColumn) {
        (name.to_string(), RawColumn::Number(values.to_vec()))
    }

    fn texts(name: &str, values: &[&str]) -> (String, RawColumn) {
        let cells = values
            .iter()
            .map(|t| {
                if t.is_empty() {
                    CellValue::Null
                } else {
                    CellValue::Text((*t).to_string())
                }
            })
            .collect();
        (name.to_string(), RawColumn::Value(cells))
    }

    fn table(columns: Vec<(String, RawColumn)>) -> RawTable {
        let (names, columns) = columns.into_iter().unzip();
        RawTable { names, columns }
    }

    fn number<'a>(t: &'a RawTable, name: &str) -> &'a [f64] {
        let i = t.names.iter().position(|n| n == name).expect(name);
        match &t.columns[i] {
            RawColumn::Number(v) => v,
            RawColumn::Value(_) => panic!("column {name} is not a number column"),
        }
    }

    /// The `vector_type` cells as text; `Null` is an empty text.
    fn types(t: &RawTable) -> Vec<String> {
        let i = t.names.iter().position(|n| n == "vector_type").unwrap();
        match &t.columns[i] {
            RawColumn::Value(cells) => cells
                .iter()
                .map(|c| match c {
                    CellValue::Text(s) => s.clone(),
                    CellValue::Null => String::new(),
                    other => panic!("unexpected cell {other:?}"),
                })
                .collect(),
            RawColumn::Number(_) => panic!("vector_type is a number column"),
        }
    }

    fn same(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-12
    }

    fn data_error(r: Result<ImportReport, ModelError>) -> (String, u64, String, String) {
        match r {
            Err(ModelError::Data {
                file,
                line,
                column,
                reason,
            }) => (file, line, column, reason),
            Err(other) => panic!("wrong error: {other}"),
            Ok(_) => panic!("expected a data error"),
        }
    }

    // ---- each old set ----

    #[test]
    fn import_old_sets_become_vx_vy_vz_with_their_type() {
        for (names, kind) in [
            (["nx", "ny", "nz"], "normal"),
            (["gx", "gy", "gz"], "gradient"),
            (["tx", "ty", "tz"], "tangent"),
        ] {
            let t = table(vec![
                nums(names[0], &[1.0, f64::NAN]),
                nums(names[1], &[2.0, f64::NAN]),
                nums(names[2], &[3.0, f64::NAN]),
            ]);
            let r = import_orientations(&t, VectorType::Gradient, "t.csv").unwrap();
            assert_eq!(number(&r.table, "vx")[0], 1.0, "{kind}");
            assert_eq!(number(&r.table, "vy")[0], 2.0, "{kind}");
            assert_eq!(number(&r.table, "vz")[0], 3.0, "{kind}");
            assert!(number(&r.table, "vx")[1].is_nan(), "{kind}");
            assert_eq!(types(&r.table), vec![kind.to_string(), String::new()]);
            assert_eq!(r.split_rows, 0);
            assert_eq!(r.flipped_rows, 0);
            assert_eq!(r.strike_dip_rows, 0);
        }
    }

    #[test]
    fn import_vx_row_keeps_its_vector_type_text() {
        let t = table(vec![
            nums("vx", &[1.0, 0.0]),
            nums("vy", &[0.0, 1.0]),
            nums("vz", &[0.0, 0.0]),
            texts("vector_type", &["Tangent", ""]),
        ]);
        let r = import_orientations(&t, VectorType::Gradient, "t.csv").unwrap();
        assert_eq!(
            types(&r.table),
            vec!["Tangent".to_string(), "normal".into()]
        );
        assert_eq!(number(&r.table, "vx"), &[1.0, 0.0]);
    }

    // ---- split ----

    #[test]
    fn import_split_order_and_copied_cells() {
        let t = table(vec![
            texts("id", &["a", "b"]),
            nums("w", &[5.0, 6.0]),
            nums("nx", &[1.0, f64::NAN]),
            nums("ny", &[0.0, f64::NAN]),
            nums("nz", &[0.0, f64::NAN]),
            nums("gx", &[0.0, f64::NAN]),
            nums("gy", &[2.0, f64::NAN]),
            nums("gz", &[0.0, f64::NAN]),
            nums("tx", &[0.0, f64::NAN]),
            nums("ty", &[0.0, f64::NAN]),
            nums("tz", &[3.0, f64::NAN]),
            nums("vx", &[4.0, f64::NAN]),
            nums("vy", &[4.0, f64::NAN]),
            nums("vz", &[4.0, f64::NAN]),
            texts("vector_type", &["tangent", ""]),
        ]);
        let r = import_orientations(&t, VectorType::Gradient, "t.csv").unwrap();
        assert_eq!(r.split_rows, 1);
        // Four sets in row 0 and one row without a set.
        assert_eq!(number(&r.table, "w"), &[5.0, 5.0, 5.0, 5.0, 6.0]);
        assert_eq!(
            types(&r.table),
            vec!["normal", "gradient", "tangent", "tangent", ""]
        );
        assert_eq!(number(&r.table, "vx")[0], 1.0);
        assert_eq!(number(&r.table, "vy")[1], 2.0);
        assert_eq!(number(&r.table, "vz")[2], 3.0);
        assert_eq!(number(&r.table, "vx")[3], 4.0);
        assert!(number(&r.table, "vx")[4].is_nan());
        let id = r.table.names.iter().position(|n| n == "id").unwrap();
        match &r.table.columns[id] {
            RawColumn::Value(cells) => {
                assert_eq!(cells.len(), 5);
                assert_eq!(cells[3], CellValue::Text("a".into()));
                assert_eq!(cells[4], CellValue::Text("b".into()));
            }
            RawColumn::Number(_) => panic!("id is a number column"),
        }
    }

    #[test]
    fn import_split_with_strike_dip_set_is_not_possible_so_strike_dip_row_is_one_row() {
        let t = table(vec![nums("strike", &[0.0]), nums("dip", &[45.0])]);
        let r = import_orientations(&t, VectorType::Normal, "t.csv").unwrap();
        assert_eq!(r.split_rows, 0);
        assert_eq!(r.strike_dip_rows, 1);
        assert_eq!(types(&r.table), vec!["normal".to_string()]);
        let v = vector_from_strike_dip(0.0, 45.0);
        assert!(same(number(&r.table, "vx")[0], v[0]));
        assert!(same(number(&r.table, "vz")[0], v[2]));
    }

    // ---- polarity ----

    fn polarity_table(values: &[f64]) -> RawTable {
        let n = values.len();
        table(vec![
            nums("gx", &vec![1.0; n]),
            nums("gy", &vec![2.0; n]),
            nums("gz", &vec![3.0; n]),
            nums("polarity", values),
        ])
    }

    #[test]
    fn import_polarity_one_minus_one_zero_and_empty() {
        let t = polarity_table(&[1.0, -1.0, 0.0, f64::NAN]);
        let r = import_orientations(&t, VectorType::Gradient, "t.csv").unwrap();
        assert_eq!(number(&r.table, "vx"), &[1.0, -1.0, -1.0, 1.0]);
        assert_eq!(number(&r.table, "vy"), &[2.0, -2.0, -2.0, 2.0]);
        assert_eq!(number(&r.table, "vz"), &[3.0, -3.0, -3.0, 3.0]);
        assert_eq!(r.flipped_rows, 2);
        assert!(!r.table.names.iter().any(|n| n == "polarity"));
    }

    #[test]
    fn import_polarity_applies_to_each_set_of_a_row() {
        let t = table(vec![
            nums("nx", &[1.0]),
            nums("ny", &[0.0]),
            nums("nz", &[0.0]),
            nums("gx", &[0.0]),
            nums("gy", &[1.0]),
            nums("gz", &[0.0]),
            nums("polarity", &[-1.0]),
        ]);
        let r = import_orientations(&t, VectorType::Gradient, "t.csv").unwrap();
        assert_eq!(number(&r.table, "vx"), &[-1.0, -0.0]);
        assert_eq!(number(&r.table, "vy"), &[-0.0, -1.0]);
        assert_eq!(r.flipped_rows, 2);
        assert_eq!(r.split_rows, 1);
    }

    #[test]
    fn import_polarity_two_is_an_error() {
        let t = polarity_table(&[1.0, 2.0]);
        let (file, line, column, reason) =
            data_error(import_orientations(&t, VectorType::Gradient, "t.csv"));
        assert_eq!(file, "t.csv");
        assert_eq!(line, 3);
        assert_eq!(column, "polarity");
        assert_eq!(reason, "the polarity 2 is not 1, -1 or 0");
    }

    // ---- strike and dip ----

    #[test]
    fn import_strike_dip_uses_the_argument_type_and_polarity() {
        let t = table(vec![
            nums("strike", &[30.0, 30.0]),
            nums("dip", &[40.0, 40.0]),
            nums("polarity", &[1.0, -1.0]),
        ]);
        let r = import_orientations(&t, VectorType::Tangent, "t.csv").unwrap();
        let v = vector_from_strike_dip(30.0, 40.0);
        assert_eq!(types(&r.table), vec!["tangent", "tangent"]);
        assert_eq!(number(&r.table, "vx")[0], v[0]);
        assert_eq!(number(&r.table, "vx")[1], -v[0]);
        assert_eq!(number(&r.table, "vz")[1], -v[2]);
        assert_eq!(r.strike_dip_rows, 2);
        assert_eq!(r.flipped_rows, 1);
        assert!(!r.table.names.iter().any(|n| n == "strike" || n == "dip"));
    }

    #[test]
    fn import_strike_dip_and_a_vector_fails_fr019() {
        let t = table(vec![
            nums("strike", &[10.0, 10.0]),
            nums("dip", &[20.0, 20.0]),
            nums("gx", &[f64::NAN, 1.0]),
            nums("gy", &[f64::NAN, 0.0]),
            nums("gz", &[f64::NAN, 0.0]),
        ]);
        let (file, line, column, reason) =
            data_error(import_orientations(&t, VectorType::Gradient, "t.csv"));
        assert_eq!(file, "t.csv");
        assert_eq!(line, 3);
        assert_eq!(column, "strike");
        assert_eq!(
            reason,
            "the row has a vector and a strike and dip: give one orientation for each row"
        );
    }

    #[test]
    fn import_strike_without_dip_fails() {
        // The plan does not name the column. The test expects the first missing name: `dip`.
        let t = table(vec![nums("strike", &[10.0]), nums("dip", &[f64::NAN])]);
        let (_, line, column, reason) =
            data_error(import_orientations(&t, VectorType::Gradient, "t.csv"));
        assert_eq!(line, 2);
        assert_eq!(column, "dip");
        assert_eq!(reason, "the row has strike but no dip");
    }

    #[test]
    fn import_text_that_is_not_a_number_names_row_and_column() {
        let t = table(vec![
            texts("gx", &["1", "abc"]),
            texts("gy", &["2", "2"]),
            texts("gz", &["3", "3"]),
        ]);
        let (file, line, column, _) =
            data_error(import_orientations(&t, VectorType::Gradient, "t.csv"));
        assert_eq!(file, "t.csv");
        assert_eq!(line, 3);
        assert_eq!(column, "gx");
    }

    #[test]
    fn import_text_numbers_are_read() {
        let t = table(vec![
            texts("gx", &["1.5"]),
            texts("gy", &["2"]),
            texts("gz", &["3"]),
        ]);
        let r = import_orientations(&t, VectorType::Gradient, "t.csv").unwrap();
        assert_eq!(number(&r.table, "vx"), &[1.5]);
    }

    #[test]
    fn import_output_column_order() {
        let t = table(vec![
            texts("id", &["a"]),
            nums("X", &[1.0]),
            nums("nx", &[1.0]),
            nums("ny", &[0.0]),
            nums("nz", &[0.0]),
            nums("strike", &[f64::NAN]),
            nums("dip", &[f64::NAN]),
            nums("polarity", &[1.0]),
            nums("val", &[7.0]),
        ]);
        let r = import_orientations(&t, VectorType::Gradient, "t.csv").unwrap();
        assert_eq!(
            r.table.names,
            vec!["id", "X", "val", "vx", "vy", "vz", "vector_type"]
        );
        // The columns that the input has keep their place.
        let t = table(vec![
            nums("vx", &[1.0]),
            nums("X", &[1.0]),
            nums("vy", &[0.0]),
            nums("vz", &[0.0]),
            texts("vector_type", &["normal"]),
            nums("gx", &[f64::NAN]),
        ]);
        let r = import_orientations(&t, VectorType::Gradient, "t.csv").unwrap();
        assert_eq!(r.table.names, vec!["vx", "X", "vy", "vz", "vector_type"]);
    }

    // ---- export ----

    #[test]
    fn export_normal_gradient_tangent_and_zero_vector() {
        let t = table(vec![
            nums("vx", &[0.0, 1.0, 1.0, 0.0, f64::NAN]),
            nums("vy", &[0.0, 0.0, 1.0, 0.0, f64::NAN]),
            nums("vz", &[1.0, 1.0, 1.0, 0.0, f64::NAN]),
            texts(
                "vector_type",
                &["normal", "gradient", "tangent", "normal", ""],
            ),
        ]);
        let e = export_orientations(&t, "t.csv").unwrap();
        assert_eq!(e.tangent_rows, 1);
        let n = e.table.names.len();
        assert_eq!(e.table.names[n - 2], "strike");
        assert_eq!(e.table.names[n - 1], "dip");
        let strike = number(&e.table, "strike");
        let dip = number(&e.table, "dip");
        assert!(same(dip[0], 0.0));
        assert!(same(dip[1], 45.0));
        assert!(same(strike[1], 0.0));
        assert!(strike[2].is_nan() && dip[2].is_nan(), "tangent is NaN");
        assert!(strike[3].is_nan() && dip[3].is_nan(), "zero vector is NaN");
        assert!(strike[4].is_nan() && dip[4].is_nan(), "no vector is NaN");
    }

    #[test]
    fn export_gives_angles_only_for_a_long_normal() {
        let t = table(vec![
            nums("vx", &[0.0, 0.0]),
            nums("vy", &[0.0, 0.0]),
            nums("vz", &[1.0, 5.0]),
            texts("vector_type", &["normal", "normal"]),
        ]);
        let e = export_orientations(&t, "t.csv").unwrap();
        assert!(same(number(&e.table, "dip")[0], number(&e.table, "dip")[1]));
    }

    // ---- files ----

    struct TempFolder(std::path::PathBuf);

    impl TempFolder {
        fn new(name: &str) -> Self {
            let p = std::env::temp_dir().join(format!(
                "loop_orientation_{}_{}",
                std::process::id(),
                name
            ));
            let _ = std::fs::remove_dir_all(&p);
            std::fs::create_dir_all(&p).unwrap();
            Self(p)
        }
    }

    impl Drop for TempFolder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn import_file_notes_and_output() {
        let dir = TempFolder::new("import_file_notes");
        let input = dir.0.join("in.csv");
        let output = dir.0.join("out.csv");
        std::fs::write(
            &input,
            "X,strike,dip,polarity,nx,ny,nz,gx,gy,gz\n\
             1,10,20,-1,,,,,,\n\
             2,,,,1,0,0,0,1,0\n",
        )
        .unwrap();
        let notes = import_file(&input, &output, VectorType::Gradient).unwrap();
        assert_eq!(
            notes,
            vec![
                "imported 1 strike and dip rows as gradient".to_string(),
                "split 1 rows with two or more vector sets into one row for each set".into(),
                "applied a polarity of -1 to 1 rows".into(),
            ]
        );
        let text = std::fs::read_to_string(&output).unwrap();
        assert!(text.starts_with("X,vx,vy,vz,vector_type\n"), "{text}");
        assert_eq!(text.lines().count(), 4);
        let leftovers: Vec<_> = std::fs::read_dir(&dir.0)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .filter(|n| n.contains("tmp"))
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
    }

    #[test]
    fn import_file_without_changes_has_no_notes() {
        let dir = TempFolder::new("import_file_no_notes");
        let input = dir.0.join("in.csv");
        let output = dir.0.join("out.csv");
        std::fs::write(&input, "X,vx,vy,vz,vector_type\n1,1,0,0,normal\n").unwrap();
        let notes = import_file(&input, &output, VectorType::Gradient).unwrap();
        assert!(notes.is_empty(), "{notes:?}");
        assert!(output.exists());
    }

    #[test]
    fn export_file_notes_and_output() {
        let dir = TempFolder::new("export_file_notes");
        let input = dir.0.join("in.csv");
        let output = dir.0.join("out.csv");
        std::fs::write(
            &input,
            "vx,vy,vz,vector_type\n0,0,1,normal\n1,0,0,tangent\n",
        )
        .unwrap();
        let notes = export_file(&input, &output).unwrap();
        assert_eq!(
            notes,
            vec!["1 tangent rows have no strike and dip".to_string()]
        );
        let text = std::fs::read_to_string(&output).unwrap();
        assert!(
            text.starts_with("vx,vy,vz,vector_type,strike,dip\n"),
            "{text}"
        );
    }

    // ---- SC-006 ----

    /// A small linear congruential generator. It gives a number in [0, 1).
    struct Lcg(u64);

    impl Lcg {
        fn next(&mut self) -> f64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (self.0 >> 11) as f64 / (1u64 << 53) as f64
        }
    }

    #[test]
    fn sc006_import_export_round_trip() {
        let mut rng = Lcg(20261220);
        let n = 10_000;
        let mut strikes = Vec::with_capacity(n);
        let mut dips = Vec::with_capacity(n);
        for _ in 0..n {
            strikes.push(rng.next() * 360.0);
            dips.push(0.01 + rng.next() * (90.0 - 0.01));
        }
        let t = table(vec![
            nums("strike", &strikes),
            nums("dip", &dips),
            nums("polarity", &vec![1.0; n]),
        ]);
        let imported = import_orientations(&t, VectorType::Normal, "t.csv").unwrap();
        assert_eq!(imported.strike_dip_rows, n);
        let exported = export_orientations(&imported.table, "t.csv").unwrap();
        let strike = number(&exported.table, "strike");
        let dip = number(&exported.table, "dip");
        assert_eq!(strike.len(), n);
        for i in 0..n {
            let d = (strike[i] - strikes[i]).abs() % 360.0;
            let on_circle = d.min(360.0 - d);
            assert!(
                on_circle <= 1e-9,
                "row {i}: strike {} {}",
                strike[i],
                strikes[i]
            );
            assert!(
                (dip[i] - dips[i]).abs() <= 1e-9,
                "row {i}: dip {} {}",
                dip[i],
                dips[i]
            );
        }
    }
}
