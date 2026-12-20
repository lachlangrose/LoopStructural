//! The prepared data of a feature is equal to the data that Python prepares (FR-011, SC-005).
//!
//! The Python script `tests/native/make_recipe_model_fixtures.py` writes one JSON file
//! for each golden case in `tests/data/recipe_model`.
#![cfg(feature = "recipe")]

pub mod common;

use std::path::PathBuf;
use std::sync::Arc;

use common::TestFactory;
use common::v3::v3_recipe;
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::data::{CellValue, PreparedData, RawColumn, RawTable, prepare_data};
use serde_json::Value;

/// The columns of the prepared data, in order.
const COLUMNS: [&str; 20] = [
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

const NAN: f64 = f64::NAN;

/// Make a raw table of number columns.
fn table(columns: &[(&str, &[f64])]) -> RawTable {
    RawTable {
        names: columns.iter().map(|(n, _)| n.to_string()).collect(),
        columns: columns
            .iter()
            .map(|(_, v)| RawColumn::Number(v.to_vec()))
            .collect(),
    }
}

/// Prepare all `n` rows of a table.
fn prepare(raw: &RawTable, n: usize) -> PreparedData {
    let rows: Vec<usize> = (0..n).collect();
    prepare_data(raw, &rows).expect("prepared data")
}

/// Return the values of one prepared column.
fn column<'a>(data: &'a PreparedData, name: &str) -> &'a [f64] {
    let found = data.columns.iter().find(|(n, _)| *n == name);
    &found.unwrap_or_else(|| panic!("no column {name}")).1
}

/// Compare numbers. NaN is equal to NaN. The tolerance is `1e-12 * max(1, |expected|)`.
fn close(actual: f64, expected: f64) -> bool {
    if expected.is_nan() {
        actual.is_nan()
    } else if expected.is_infinite() {
        actual == expected
    } else {
        (actual - expected).abs() <= 1e-12 * expected.abs().max(1.0)
    }
}

/// Check the values of one prepared column.
#[track_caller]
fn check(data: &PreparedData, name: &str, expected: &[f64]) {
    let actual = column(data, name);
    assert!(
        actual.len() == expected.len() && actual.iter().zip(expected).all(|(&a, &e)| close(a, e)),
        "column {name}: {actual:?} is not {expected:?}"
    );
}

/// The unit vector of a strike and a dip in degrees.
fn strike_dip(strike: f64, dip: f64) -> [f64; 3] {
    let (s, d) = (strike.to_radians(), dip.to_radians());
    let v = [d.sin() * s.cos(), -d.sin() * s.sin(), d.cos()];
    let length = v.iter().map(|c| c * c).sum::<f64>().sqrt();
    v.map(|c| c / length)
}

#[test]
fn columns_have_a_fixed_order_and_text_columns_are_not_in_the_result() {
    let mut raw = table(&[
        ("pair_id", &[7.0]),
        ("u", &[6.0]),
        ("Z", &[3.0]),
        ("Y", &[2.0]),
        ("X", &[1.0]),
        ("other", &[9.0]),
    ]);
    for name in ["feature_name", "type"] {
        raw.names.push(name.into());
        raw.columns
            .push(RawColumn::Value(vec![CellValue::Text("strati".into())]));
    }
    let data = prepare(&raw, 1);
    let names: Vec<&str> = data.columns.iter().map(|(n, _)| *n).collect();
    assert_eq!(names, COLUMNS);
    assert_eq!(data.rows, 1);
    check(&data, "X", &[1.0]);
    check(&data, "Y", &[2.0]);
    check(&data, "Z", &[3.0]);
    check(&data, "u", &[6.0]);
    check(&data, "pair_id", &[7.0]);
}

#[test]
fn only_the_selected_rows_are_in_the_result() {
    let raw = table(&[("X", &[10.0, 11.0, 12.0, 13.0])]);
    let data = prepare_data(&raw, &[1, 3]).expect("prepared data");
    assert_eq!(data.rows, 2);
    check(&data, "X", &[11.0, 13.0]);
    check(&data, "w", &[1.0, 1.0]);
}

#[test]
fn absent_columns_get_their_default() {
    let raw = table(&[("X", &[1.0, 2.0])]);
    let data = prepare(&raw, 2);
    for name in COLUMNS {
        let expected = match name {
            "X" => [1.0, 2.0],
            "w" | "polarity" => [1.0, 1.0],
            "coord" => [0.0, 0.0],
            _ => [NAN, NAN],
        };
        check(&data, name, &expected);
    }
}

#[test]
fn polarity_zero_and_nan_weight_are_replaced() {
    let raw = table(&[("polarity", &[0.0, 1.0, -1.0]), ("w", &[NAN, 0.0, 2.5])]);
    let data = prepare(&raw, 3);
    check(&data, "polarity", &[-1.0, 1.0, -1.0]);
    check(&data, "w", &[1.0, 0.0, 2.5]);
}

#[test]
fn strike_and_dip_become_a_gradient_vector() {
    let raw = table(&[
        ("strike", &[30.0, 120.0, 200.0, NAN, 45.0]),
        ("dip", &[60.0, 10.0, 85.0, 20.0, NAN]),
        ("polarity", &[1.0, 0.0, -1.0, 1.0, 1.0]),
        ("gx", &[9.0, 9.0, 9.0, 4.0, NAN]),
        ("gy", &[9.0, 9.0, 9.0, 5.0, NAN]),
        ("gz", &[9.0, 9.0, 9.0, 6.0, NAN]),
    ]);
    let before = raw.clone();
    let data = prepare(&raw, 5);

    let a = strike_dip(30.0, 60.0);
    let b = strike_dip(120.0, 10.0).map(|c| -c);
    let c = strike_dip(200.0, 85.0).map(|c| -c);
    // A row with a NaN strike or dip keeps its gradient.
    check(&data, "gx", &[a[0], b[0], c[0], 4.0, NAN]);
    check(&data, "gy", &[a[1], b[1], c[1], 5.0, NAN]);
    check(&data, "gz", &[a[2], b[2], c[2], 6.0, NAN]);
    assert!(
        data.columns
            .iter()
            .all(|(n, _)| *n != "strike" && *n != "dip")
    );
    assert_eq!(raw, before, "the raw table changed");
}

#[test]
fn strike_and_dip_make_the_gradient_columns_if_they_are_absent() {
    let raw = table(&[("strike", &[90.0]), ("dip", &[90.0])]);
    let data = prepare(&raw, 1);
    check(&data, "gx", &[0.0]);
    check(&data, "gy", &[-1.0]);
    check(&data, "gz", &[0.0]);
}

/// Change a number of a fixture into a float.
fn number(value: &Value) -> f64 {
    match value {
        Value::Null => NAN,
        Value::String(s) if s == "inf" => f64::INFINITY,
        Value::String(s) if s == "-inf" => f64::NEG_INFINITY,
        other => other.as_f64().expect("a number"),
    }
}

/// The families of rows of a group function. Each family has the columns that it compares.
///
/// The preparation of a group makes a value row and an orientation row from one observation,
/// so the families are compared, not the rows.
const FAMILIES: [(&str, &[&str]); 2] = [
    ("value", &["X", "Y", "Z", "val", "w"]),
    (
        "orientation",
        &[
            "X", "Y", "Z", "nx", "ny", "nz", "gx", "gy", "gz", "tx", "ty", "tz", "w", "polarity",
        ],
    ),
];

/// The sorted rows of one family. A row is a list of numbers; a NaN is a number that is equal to a
/// NaN. The rows of the value family are the rows with a `val`. The rows of the orientation
/// family are the rows with a normal, a gradient or a tangent.
fn family_rows(get: &dyn Fn(&str) -> Vec<f64>, names: &[&str]) -> Vec<Vec<String>> {
    let columns: Vec<Vec<f64>> = names.iter().map(|n| get(n)).collect();
    let rows = columns[0].len();
    let selector: &[&str] = if names.contains(&"val") {
        &["val"]
    } else {
        &["nx", "ny", "nz", "gx", "gy", "gz", "tx", "ty", "tz"]
    };
    let selected: Vec<Vec<f64>> = selector.iter().map(|n| get(n)).collect();
    let mut result: Vec<Vec<String>> = (0..rows)
        .filter(|&row| selected.iter().any(|c| !c[row].is_nan()))
        .map(|row| {
            columns
                .iter()
                .map(|c| {
                    // Round to remove the noise of the last digits.
                    if c[row].is_nan() {
                        "nan".to_string()
                    } else {
                        format!("{:.9e}", c[row])
                    }
                })
                .collect()
        })
        .collect();
    result.sort();
    result
}

#[test]
fn prepared_data_equals_python() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut files: Vec<PathBuf> = std::fs::read_dir(root.join("tests/data/recipe_model"))
        .expect("the fixture folder")
        .map(|entry| entry.expect("a fixture").path())
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "there is no fixture");

    for file in files {
        let case = file.file_stem().and_then(|s| s.to_str()).expect("a name");
        let text = std::fs::read_to_string(&file).expect("the fixture text");
        let fixture: Value = serde_json::from_str(&text).expect("valid JSON");
        let recipe = v3_recipe(
            &root
                .join("../../tests/model_golden/cases")
                .join(case)
                .join("recipe.yaml"),
        );
        let opts = LoadOptions {
            solved_fields: false,
            threads: 1,
        };
        let engine = Model::from_recipe_file(&recipe, Arc::new(TestFactory), opts)
            .unwrap_or_else(|e| panic!("{case}: {e}"));

        let features = fixture["prepared"].as_object().expect("prepared data");
        assert!(!features.is_empty(), "{case}: no feature");
        for (feature, expected) in features {
            let data = engine
                .definition()
                .prepared_data(feature)
                .unwrap_or_else(|e| panic!("{case}, {feature}: {e}"));
            let columns = expected["columns"].as_object().expect("columns");
            let is_group = engine
                .definition()
                .history()
                .groups
                .iter()
                .any(|g| g.function == *feature);
            if is_group {
                // The data of a group function comes from observations. Compare the families.
                let wanted = |name: &str| -> Vec<f64> {
                    let values = columns[name].as_array().expect("a column");
                    values.iter().map(number).collect()
                };
                let actual = |name: &str| column(&data, name).to_vec();
                for (family, names) in FAMILIES {
                    assert_eq!(
                        family_rows(&actual, names),
                        family_rows(&wanted, names),
                        "{case}, {feature}: family {family}"
                    );
                }
                continue;
            }
            let rows = expected["rows"].as_u64().expect("a row count");
            assert_eq!(data.rows as u64, rows, "{case}, {feature}: row count");
            assert_eq!(columns.len(), data.columns.len(), "{case}, {feature}");
            for (name, values) in &data.columns {
                let wanted = columns[*name].as_array().expect("a column");
                assert_eq!(values.len(), wanted.len(), "{case}, {feature}, {name}");
                for (row, (&actual, wanted)) in values.iter().zip(wanted).enumerate() {
                    let wanted = number(wanted);
                    assert!(
                        close(actual, wanted),
                        "{case}, {feature}, {name}, row {row}: {actual} is not {wanted}"
                    );
                }
            }
        }
    }
}
