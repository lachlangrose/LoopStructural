#![cfg(feature = "recipe")]
//! Test: the engine reads CSV references and inline data (FR-004).

pub mod common;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use common::{TestFactory, recipe_text_raw};
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::data::{CellValue, DataTarget, RawColumn, RawTable};
use loop_model_core::error::ModelError;

/// The columns that the engine reads as numbers.
const KNOWN: [&str; 14] = [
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

/// The columns that a version 3 table does not store.
const OLD: [&str; 12] = [
    "nx", "ny", "nz", "gx", "gy", "gz", "tx", "ty", "tz", "strike", "dip", "polarity",
];

/// Return a new empty folder for one test.
fn folder(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("data_read")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temporary folder");
    dir
}

/// The JSON text of a data source that refers to a file.
fn reference(path: &str) -> String {
    format!(r#"{{"kind":"reference","path":"{path}"}}"#)
}

/// The JSON text of a foliation, with its own data source if `source` is given.
fn foliation(name: &str, source: Option<&str>) -> String {
    let source = source.map_or(String::new(), |s| format!(r#","data_source":{s}"#));
    format!(r#"{{"kind":"foliation","name":"{name}"{source}}}"#)
}

/// The JSON text of a recipe with a model data source and these features.
fn recipe(source: &str, features: &[String]) -> String {
    recipe_text_raw(features).replacen(
        r#""model":{"#,
        &format!(r#""model":{{"data_source":{source},"#),
        1,
    )
}

fn options() -> LoadOptions {
    LoadOptions {
        solved_fields: false,
        threads: 1,
    }
}

fn load_str(text: &str, json: bool, base: Option<&Path>) -> Result<Model, ModelError> {
    Model::from_recipe_str(text, json, base, Arc::new(TestFactory), options())
}

fn load_file(path: &Path) -> Result<Model, ModelError> {
    Model::from_recipe_file(path, Arc::new(TestFactory), options())
}

/// Write `csv` as `data.csv` and a recipe with one foliation "a" that uses it. Load the recipe.
fn load_csv(name: &str, csv: &str) -> Result<Model, ModelError> {
    let dir = folder(name);
    std::fs::write(dir.join("data.csv"), csv).expect("write CSV");
    let text = recipe(&reference("data.csv"), &[foliation("a", None)]);
    let path = dir.join("recipe.json");
    std::fs::write(&path, text).expect("write recipe");
    load_file(&path)
}

fn model_table(engine: &Model) -> &RawTable {
    engine
        .definition()
        .raw_data(&DataTarget::Model)
        .expect("model table")
}

fn column<'a>(table: &'a RawTable, name: &str) -> &'a RawColumn {
    let i = table
        .names
        .iter()
        .position(|n| n == name)
        .unwrap_or_else(|| panic!("no column {name}"));
    &table.columns[i]
}

fn texts(values: &[&str]) -> RawColumn {
    RawColumn::Value(
        values
            .iter()
            .map(|v| CellValue::Text(v.to_string()))
            .collect(),
    )
}

/// The file, line and column of a data error.
fn data_error(result: Result<Model, ModelError>) -> (String, u64, String) {
    match result {
        Err(ModelError::Data {
            file, line, column, ..
        }) => (file, line, column),
        Err(other) => panic!("not a data error: {other}"),
        Ok(_) => panic!("the load must fail"),
    }
}

#[test]
fn reference_is_relative_to_the_recipe_folder() {
    let dir = folder("relative");
    std::fs::create_dir(dir.join("sub")).expect("sub folder");
    std::fs::write(
        dir.join("sub/points.csv"),
        "X,Y,Z,val,feature_name\n1,2.5,-3e2,4,a\n",
    )
    .expect("write CSV");
    let text = recipe(&reference("sub/points.csv"), &[foliation("a", None)]);
    let path = dir.join("recipe.json");
    std::fs::write(&path, &text).expect("write recipe");
    // The working folder of the test is not the recipe folder.
    assert!(!Path::new("sub/points.csv").exists());

    let engine = load_file(&path).expect("load from file");
    let table = model_table(&engine);
    assert_eq!(table.names, ["X", "Y", "Z", "val", "feature_name"]);
    assert_eq!(column(table, "X"), &RawColumn::Number(vec![1.0]));
    assert_eq!(column(table, "Y"), &RawColumn::Number(vec![2.5]));
    assert_eq!(column(table, "Z"), &RawColumn::Number(vec![-300.0]));
    assert_eq!(column(table, "feature_name"), &texts(&["a"]));

    let from_str = load_str(&text, true, Some(&dir)).expect("load from text");
    assert_eq!(model_table(&from_str), table);
}

#[test]
fn relative_path_with_no_folder_is_an_error() {
    // The file exists from the working folder of the test. The engine must not use that folder.
    let path = "../../tests/model_golden/cases/an_flat_layers/data.csv";
    assert!(Path::new(path).exists());
    let text = recipe(&reference(path), &[foliation("strati", None)]);
    assert!(load_str(&text, true, None).is_err());
}

#[test]
fn every_known_column_is_numeric() {
    let header = KNOWN.join(",");
    let cells = vec!["1.5"; KNOWN.len()].join(",");
    let engine = load_csv("known", &format!("{header},feature_name\n{cells},a\n")).expect("load");
    let table = model_table(&engine);
    for name in KNOWN {
        assert_eq!(
            column(table, name),
            &RawColumn::Number(vec![1.5]),
            "column {name}"
        );
    }
}

#[test]
fn old_vector_columns_are_not_accepted() {
    for name in OLD {
        let csv = format!("X,{name},feature_name\n1,1.5,a\n");
        let (file, line, column) = data_error(load_csv(&format!("old_{name}"), &csv));
        assert!(file.ends_with("data.csv"), "file {file}");
        assert_eq!((line, column.as_str()), (1, name));
    }
}

#[test]
fn unknown_column_keeps_its_text() {
    let csv = "X,comment,feature_name\n1,007,a\n2, 1.50 ,a\n3,NA,a\n4,,a\n";
    let engine = load_csv("unknown", csv).expect("load");
    assert_eq!(
        column(model_table(&engine), "comment"),
        &texts(&["007", " 1.50 ", "NA", ""])
    );
}

#[test]
fn missing_tokens_give_nan() {
    let csv = "val,feature_name\n,a\nNA,a\nNaN,a\nnull,a\n#N/A,a\n2,a\n";
    let engine = load_csv("missing", csv).expect("load");
    let nan = f64::NAN;
    assert_eq!(
        column(model_table(&engine), "val"),
        &RawColumn::Number(vec![nan, nan, nan, nan, nan, 2.0])
    );
}

#[test]
fn inline_data_with_nan_and_infinity() {
    let text = r#"
schema: LoopStructural.GeologicalModelRecipe
version: 3
model:
  bounding_box: {origin: [0, 0, 0], maximum: [1, 1, 1], nsteps: [2, 2, 2]}
  history: []
  data_source:
    kind: inline
    dataframe:
      columns: [X, val, feature_name, extra]
      data:
        - [.nan, .inf, a, 7]
        - [1, -.inf, a, text]
        - [null, 2.5, a, null]
  features:
    - {kind: foliation, name: a}
"#;
    let engine = load_str(text, false, None).expect("load");
    let table = model_table(&engine);
    assert_eq!(table.names, ["X", "val", "feature_name", "extra"]);
    assert_eq!(
        column(table, "X"),
        &RawColumn::Number(vec![f64::NAN, 1.0, f64::NAN])
    );
    assert_eq!(
        column(table, "val"),
        &RawColumn::Number(vec![f64::INFINITY, f64::NEG_INFINITY, 2.5])
    );
    assert_eq!(column(table, "feature_name"), &texts(&["a", "a", "a"]));
    assert_eq!(
        column(table, "extra"),
        &RawColumn::Value(vec![
            CellValue::Int(7),
            CellValue::Text("text".into()),
            CellValue::Null,
        ])
    );
}

#[test]
fn absent_file_is_a_data_error() {
    let dir = folder("absent");
    let text = recipe(&reference("absent.csv"), &[foliation("a", None)]);
    let (file, _, _) = data_error(load_str(&text, true, Some(&dir)));
    assert!(file.ends_with("absent.csv"), "file {file}");
}

#[test]
fn bad_number_names_the_line_and_column() {
    let csv = "X,Y,feature_name\n1,2,a\n3,north,a\n";
    let (file, line, column) = data_error(load_csv("bad_number", csv));
    assert!(file.ends_with("data.csv"), "file {file}");
    assert_eq!((line, column.as_str()), (3, "Y"));
}

#[test]
fn wrong_cell_count_names_the_line() {
    for (name, row) in [("short_row", "3,a"), ("long_row", "3,4,a,5")] {
        let csv = format!("X,Y,feature_name\n1,2,a\n{row}\n");
        let (file, line, _) = data_error(load_csv(name, &csv));
        assert!(file.ends_with("data.csv"), "file {file}");
        assert_eq!(line, 3, "{name}");
    }
}

#[test]
fn model_table_needs_feature_name_or_type() {
    let (file, _, _) = data_error(load_csv("no_owner", "X,Y,Z,val\n1,2,3,4\n"));
    assert!(file.ends_with("data.csv"), "file {file}");
}

#[test]
fn row_with_unit_and_feature_name_is_a_data_error() {
    let csv = "X,unit,kind,feature_name
1,,value,a
2,u,value,a
";
    let (file, line, column) = data_error(load_csv("unit_and_owner", csv));
    assert!(file.ends_with("data.csv"), "file {file}");
    assert_eq!((line, column.as_str()), (3, "unit"));
}

#[test]
fn table_with_type_and_no_feature_name_loads() {
    let engine = load_csv("type_only", "X,Y,Z,val,type\n1,2,3,4,a\n").expect("load");
    assert_eq!(column(model_table(&engine), "type"), &texts(&["a"]));
}

#[test]
fn features_with_no_data_source_load() {
    let text = recipe_text_raw(&[foliation("a", None), foliation("b", None)]);
    let engine = load_str(&text, true, None).expect("load");
    assert!(engine.definition().raw_data(&DataTarget::Model).is_none());
}

#[test]
fn recipe_with_no_features_loads() {
    let engine = load_str(&recipe_text_raw(&[]), true, None).expect("load");
    assert!(engine.stale().is_empty());
}

#[test]
fn unknown_recipe_key_is_named() {
    let text = recipe_text_raw(&[r#"{"kind":"foliation","name":"a","colour_of_sky":1}"#.into()]);
    match load_str(&text, true, None) {
        Err(e) => assert!(e.to_string().contains("colour_of_sky"), "{e}"),
        Ok(_) => panic!("the load must fail"),
    }
}

#[test]
fn two_sources_of_one_file_give_the_same_table() {
    let dir = folder("shared");
    std::fs::write(dir.join("data.csv"), "X,Y,Z,val,feature_name\n1,2,3,4,a\n").expect("write CSV");
    let source = reference("data.csv");
    let text = recipe(
        &source,
        &[foliation("a", None), foliation("b", Some(&source))],
    );
    let engine = load_str(&text, true, Some(&dir)).expect("load");
    let model = model_table(&engine);
    let own = engine
        .definition()
        .raw_data(&DataTarget::Feature("b".into()))
        .expect("feature table");
    assert_eq!(model, own);
    // The engine reads the file one time and shares the table.
    assert!(std::ptr::eq(model, own));
}

#[test]
fn prepared_data_uses_the_rows_of_the_feature() {
    let dir = folder("rows");
    std::fs::write(dir.join("data.csv"), "X,type\n1,a\n2,other\n").expect("write CSV");
    std::fs::write(dir.join("own.csv"), "X,feature_name\n3,x\n4,y\n").expect("write CSV");
    let own = reference("own.csv");
    let text = recipe(
        &reference("data.csv"),
        &[foliation("a", None), foliation("b", Some(&own))],
    );
    let engine = load_str(&text, true, Some(&dir)).expect("load");

    // "a" uses its rows of the model table. "b" uses all rows of its own source.
    for (feature, expected) in [("a", vec![1.0]), ("b", vec![3.0, 4.0])] {
        let data = engine
            .definition()
            .prepared_data(feature)
            .expect("prepared data");
        assert_eq!(data.rows, expected.len(), "{feature}");
        let x = data.columns.iter().find(|(name, _)| *name == "X");
        assert_eq!(x.expect("column X").1, expected, "{feature}");
    }

    match engine.definition().prepared_data("missing") {
        Err(ModelError::UnknownFeature { name }) => assert_eq!(name, "missing"),
        other => panic!("not an unknown feature error: {other:?}"),
    }
}

#[test]
#[ignore = "writes and reads 1 000 000 rows"]
fn million_rows_bad_last_row() {
    let dir = folder("million");
    let file = std::fs::File::create(dir.join("data.csv")).expect("create CSV");
    let mut out = std::io::BufWriter::new(file);
    writeln!(out, "X,Y,Z,val,feature_name").expect("write");
    for i in 0..999_999 {
        writeln!(out, "{i},2,3,4,a").expect("write");
    }
    writeln!(out, "1,2,3,bad,a").expect("write");
    out.flush().expect("flush");
    let text = recipe(&reference("data.csv"), &[foliation("a", None)]);
    let (_, line, column) = data_error(load_str(&text, true, Some(&dir)));
    // Line 1 is the header, so row 1 000 000 is line 1 000 001.
    assert_eq!((line, column.as_str()), (1_000_001, "val"));
}
