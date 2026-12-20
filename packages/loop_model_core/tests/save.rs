#![cfg(feature = "recipe")]
//! The save of a definition: save, load and compare.

pub mod common;

use common::TestFactory;
use common::v3::v3_recipe;
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::history::{HistoryEvent, parse_history};
use loop_model_core::recipe::{CutEntry, DataSource, Feature, Keep};
use loop_model_core::{
    CellValue, DataTarget, Edit, RawColumn, RawTable, Relationship, RowEdit, SettingsBlock,
};
use serde_json::json;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A model CSV with formats that a writer does not make: `1.50`, `NA` and unnecessary quotes.
/// The column `comment` is not a known column.
const CSV: &str = concat!(
    "X,Y,Z,val,comment,feature_name,nx\n",
    "0.1,0.30000000000000004,1e-300,1.50,007,older,NA\n",
    "5e-324,-0.0,123456789.12345678,1.7976931348623157e308,\"a, \"\"b\"\"\",older,\n",
    "\"100.0\",200.0,300.0,0.0,NA,younger,1.0\n",
    "400.0,500.0,600.0,1.0,,younger,0.0\n",
);

/// Make an empty folder for one test.
fn folder(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("save")
        .join(name);
    if dir.exists() {
        fs::remove_dir_all(&dir).expect("remove old folder");
    }
    fs::create_dir_all(&dir).expect("folder");
    dir
}

/// Write a file and its parent folders.
fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().expect("parent")).expect("folder");
    fs::write(path, text).expect("write");
}

/// Load an engine from a recipe file, with no solved fields.
fn load(path: &Path) -> Model {
    let opts = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    Model::from_recipe_file(path, Arc::new(TestFactory), opts)
        .unwrap_or_else(|e| panic!("load {}: {e}", path.display()))
}

/// Save an engine and stop the test on an error.
fn save(engine: &Model, path: &Path) {
    engine
        .save(path)
        .unwrap_or_else(|e| panic!("save {}: {e}", path.display()));
}

/// Save to `path`, load it and compare the two definitions.
fn round_trip(engine: &Model, path: &Path) -> Model {
    save(engine, path);
    let loaded = load(path);
    assert!(
        loaded.definition() == engine.definition(),
        "{} gives a different definition:\n{:?}\nexpected:\n{:?}",
        path.display(),
        loaded.definition(),
        engine.definition()
    );
    loaded
}

/// Return the bytes of each file below `dir`.
fn snapshot(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    for entry in fs::read_dir(dir).expect("read folder") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            out.extend(snapshot(&path));
        } else {
            let bytes = fs::read(&path).expect("read");
            out.insert(path, bytes);
        }
    }
    out
}

/// Make the JSON text of a version 3 recipe with two foliations and one unit.
/// `source` is the model data source.
fn recipe_json(source: &str) -> String {
    format!(
        concat!(
            r#"{{"schema":"LoopStructural.GeologicalModelRecipe","version":3,"model":{{"#,
            r#""bounding_box":{{"origin":[0,0,0],"maximum":[1000,1000,1000],"nsteps":[5,5,5]}},"#,
            r#""data_source":{{"kind":"reference","path":{}}},"#,
            r#""history":[{{"kind":"unit","name":"unit_a","thickness":10.0,"#,
            r#""group":{{"name":"strata"}}}}],"#,
            r#""features":[{{"kind":"foliation","name":"older"}},"#,
            r#"{{"kind":"foliation","name":"younger"}}]}}}}"#
        ),
        json!(source)
    )
}

/// Write `recipe.json` and its `data.csv` in `dir`. Return the recipe path.
fn model_in(dir: &Path) -> PathBuf {
    write(&dir.join("data.csv"), CSV);
    let recipe = dir.join("recipe.json");
    write(&recipe, &recipe_json("data.csv"));
    recipe
}

/// A data edit of the first row of the model table.
fn set_val(value: f64) -> Edit {
    Edit::Data {
        target: DataTarget::Model,
        rows: RowEdit::Set {
            row: 0,
            column: "val".into(),
            value: CellValue::Float(value),
        },
    }
}

/// Return a column of the model table.
fn column<'a>(engine: &'a Model, name: &str) -> &'a RawColumn {
    let table = engine
        .definition()
        .raw_data(&DataTarget::Model)
        .expect("model table");
    let i = table.names.iter().position(|n| n == name).expect("column");
    &table.columns[i]
}

/// Return the header and the rows of a CSV file.
fn read_cells(path: &Path) -> (Vec<String>, Vec<Vec<String>>) {
    let mut reader = csv::Reader::from_path(path).expect("csv");
    let cells = |r: &csv::StringRecord| r.iter().map(str::to_string).collect::<Vec<_>>();
    let header = cells(reader.headers().expect("header"));
    let rows = reader.records().map(|r| cells(&r.expect("row"))).collect();
    (header, rows)
}

/// Return the version 3 recipe of each golden case. The converter makes it from version 2.
fn golden_cases() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/model_golden/cases");
    let mut cases: Vec<PathBuf> = fs::read_dir(root)
        .expect("cases")
        .map(|e| e.expect("entry").path())
        .map(|p| p.join("recipe.yaml"))
        .filter(|p| p.exists())
        .collect();
    cases.sort();
    assert!(!cases.is_empty(), "no golden case");
    cases.iter().map(|case| v3_recipe(case)).collect()
}

/// Return true if each number of a YAML value is finite.
fn all_finite(value: &serde_yaml_ng::Value) -> bool {
    use serde_yaml_ng::Value;
    match value {
        Value::Number(n) => n.as_f64().is_none_or(f64::is_finite),
        Value::Sequence(items) => items.iter().all(all_finite),
        Value::Mapping(map) => map.iter().all(|(k, v)| all_finite(k) && all_finite(v)),
        Value::Tagged(t) => all_finite(&t.value),
        _ => true,
    }
}

/// Return the name of the folder of a version 3 golden recipe.
fn case_name(recipe: &Path) -> &std::ffi::OsStr {
    recipe.parent().and_then(Path::file_name).expect("name")
}

#[test]
fn golden_cases_round_trip() {
    let out = folder("golden_yaml");
    for case in golden_cases() {
        let engine = load(&case);
        assert!(
            engine.definition().raw_data(&DataTarget::Model).is_some(),
            "{}: no model table",
            case.display()
        );
        let dir = out.join(case_name(&case));
        round_trip(&engine, &dir.join("recipe.yaml"));
        // The saved file is a version 3 recipe.
        let text = fs::read_to_string(dir.join("recipe.yaml")).expect("saved recipe");
        let saved = parse_history(&text, false).expect("version 3 text");
        assert_eq!(saved.version, 3);
        assert_eq!(saved, *engine.definition().source());
    }
}

#[test]
fn finite_golden_cases_round_trip_as_json() {
    let out = folder("golden_json");
    let mut saved = 0;
    for case in golden_cases() {
        let text = fs::read_to_string(&case).expect("recipe");
        if !all_finite(&serde_yaml_ng::from_str(&text).expect("yaml")) {
            continue;
        }
        let engine = load(&case);
        let dir = out.join(case_name(&case));
        round_trip(&engine, &dir.join("recipe.json"));
        saved += 1;
    }
    assert!(saved > 0, "no golden case has only finite values");
}

/// Apply one edit to the test model, save it to a new folder and load it again.
fn edit_round_trip(name: &str, edit: Edit) -> Model {
    let dir = folder(name);
    let mut engine = load(&model_in(&dir.join("in")));
    let before = engine.definition().clone();
    engine.edit(edit).expect("edit");
    assert!(
        *engine.definition() != before,
        "the edit changed no part of the definition"
    );
    round_trip(&engine, &dir.join("out/recipe.yaml"))
}

#[test]
fn data_edit_round_trips() {
    let loaded = edit_round_trip("edit_data", set_val(2.5));
    match column(&loaded, "val") {
        RawColumn::Number(v) => assert_eq!(v[0], 2.5),
        other => panic!("val is not a number column: {other:?}"),
    }
}

#[test]
fn setting_edit_round_trips() {
    edit_round_trip(
        "edit_setting",
        Edit::Setting {
            feature: "older".into(),
            block: SettingsBlock::Main,
            key: "nelements".into(),
            value: Some(json!(5000.0)),
        },
    );
}

#[test]
fn relationship_edit_round_trips() {
    let cut = Relationship::Cut {
        target: "younger".into(),
        entry: CutEntry {
            feature: "older".into(),
            keep: Keep::Below,
            value: 0.5,
        },
    };
    let loaded = edit_round_trip("edit_relationship", Edit::AddRelationship(cut.clone()));
    assert!(loaded.definition().relationships().contains(&cut));
}

#[test]
fn feature_edit_round_trips() {
    let entry: Feature =
        serde_json::from_value(json!({"kind": "foliation", "name": "extra"})).expect("feature");
    let data = RawTable {
        names: ["X", "Y", "Z", "val"].map(String::from).to_vec(),
        columns: vec![
            RawColumn::Number(vec![1.0, 2.0]),
            RawColumn::Number(vec![3.0, 4.0]),
            RawColumn::Number(vec![5.0, 6.0]),
            RawColumn::Number(vec![f64::NAN, 0.1]),
        ],
    };
    let loaded = edit_round_trip(
        "edit_feature",
        Edit::AddFeature {
            entry: Box::new(entry),
            data: Some(data.clone()),
        },
    );
    let target = DataTarget::Feature("extra".into());
    assert_eq!(loaded.definition().raw_data(&target), Some(&data));
}

/// A unit table of one `inside` row.
const UNIT_CSV: &str = "X,Y,Z
1.0,2.0,3.0
";

#[test]
fn unit_tables_are_written_and_round_trip() {
    let dir = folder("unit_tables");
    write(&dir.join("in/data.csv"), CSV);
    write(&dir.join("in/units/unit_b.csv"), UNIT_CSV);
    let recipe = dir.join("in/recipe.yaml");
    write(
        &recipe,
        concat!(
            "schema: LoopStructural.GeologicalModelRecipe
",
            "version: 3
",
            "model:
",
            "  bounding_box: {origin: [0, 0, 0], maximum: [1000, 1000, 1000], nsteps: [5, 5, 5]}
",
            "  data_source: {kind: reference, path: data.csv}
",
            "  history:
",
            "  - kind: unit
",
            "    name: unit_a
",
            "    thickness: 10.0
",
            "    group: {name: strata}
",
            "    data_source:
",
            "      kind: inline
",
            "      dataframe: {columns: [X, Y, Z], data: [[4.0, 5.0, 6.0]]}
",
            "  - kind: unit
",
            "    name: unit_b
",
            "    thickness: 20.0
",
            "    data_source: {kind: reference, path: units/unit_b.csv}
",
            "  features:
",
            "  - kind: foliation
",
            "    name: older
",
            "  - kind: foliation
",
            "    name: younger
",
        ),
    );
    let engine = load(&recipe);
    for name in ["unit_a", "unit_b"] {
        let target = DataTarget::Unit(name.into());
        assert!(engine.definition().raw_data(&target).is_some(), "{name}");
    }
    let loaded = round_trip(&engine, &dir.join("out/recipe.yaml"));

    // The reference of a unit is a reference again, and its file is written.
    let (header, rows) = read_cells(&dir.join("out/units/unit_b.csv"));
    assert_eq!(header, ["X", "Y", "Z"]);
    assert_eq!(
        rows,
        [["1.0", "2.0", "3.0"]].map(|r| r.map(String::from).to_vec())
    );
    // The inline table stays in the recipe, and its file does not exist.
    let source = loaded.definition().source();
    let kinds: Vec<bool> = source
        .model
        .history
        .iter()
        .filter_map(|event| match event {
            HistoryEvent::Unit(u) => Some(matches!(u.data_source, Some(DataSource::Inline(_)))),
            _ => None,
        })
        .collect();
    assert_eq!(kinds, [true, false]);
    let files: Vec<PathBuf> = snapshot(&dir.join("out")).into_keys().collect();
    assert_eq!(
        files,
        vec![
            dir.join("out/data.csv"),
            dir.join("out/recipe.yaml"),
            dir.join("out/units/unit_b.csv"),
        ]
    );
}

#[test]
fn reference_data_stays_a_reference_with_the_same_values() {
    let dir = folder("reference");
    let engine = load(&model_in(&dir.join("in")));
    let loaded = round_trip(&engine, &dir.join("out/recipe.yaml"));

    match &loaded.definition().recipe().model.data_source {
        Some(DataSource::Reference(r)) => assert_eq!(r.path, "data.csv"),
        other => panic!("not a reference: {other:?}"),
    }

    let (header, rows) = read_cells(&dir.join("out/data.csv"));
    let (old_header, old_rows) = read_cells(&dir.join("in/data.csv"));
    assert_eq!(header, old_header);
    assert_eq!(rows.len(), old_rows.len());
    let col = |name: &str| header.iter().position(|h| h == name).expect("column");

    // NaN is an empty cell.
    assert_eq!(rows[0][col("nx")], "");
    assert_eq!(rows[1][col("nx")], "");
    // An unknown column keeps its text.
    for (new, old) in rows.iter().zip(&old_rows) {
        assert_eq!(new[col("comment")], old[col("comment")]);
        assert_eq!(new[col("feature_name")], old[col("feature_name")]);
    }
    // A float reads back to the same bits.
    for name in ["X", "Y", "Z", "val"] {
        for (new, old) in rows.iter().zip(&old_rows) {
            let bits = |s: &str| s.parse::<f64>().expect("number").to_bits();
            assert_eq!(bits(&new[col(name)]), bits(&old[col(name)]), "{name}");
        }
    }
}

#[test]
fn inline_data_stays_inline() {
    let dir = folder("inline");
    let recipe = dir.join("in/recipe.yaml");
    write(
        &recipe,
        concat!(
            "schema: LoopStructural.GeologicalModelRecipe\n",
            "version: 3\n",
            "model:\n",
            "  bounding_box: {origin: [0, 0, 0], maximum: [1, 1, 1], nsteps: [5, 5, 5]}\n",
            "  history: []\n",
            "  features:\n",
            "  - kind: foliation\n",
            "    name: strati\n",
            "    data_source:\n",
            "      kind: inline\n",
            "      dataframe:\n",
            "        columns: [X, Y, Z, val, comment]\n",
            "        data:\n",
            "        - [0.1, 0.2, 0.3, .nan, text]\n",
            "        - [.inf, -.inf, 1.0, 2.0, null]\n",
        ),
    );
    let engine = load(&recipe);
    let loaded = round_trip(&engine, &dir.join("out/recipe.yaml"));
    match &loaded.definition().recipe().model.features {
        Some(features) => match &features[0] {
            Feature::Foliation(f) => {
                assert!(matches!(f.data_source, Some(DataSource::Inline(_))))
            }
            other => panic!("not a foliation: {other:?}"),
        },
        None => panic!("no features"),
    }
    let files: Vec<PathBuf> = snapshot(&dir.join("out")).into_keys().collect();
    assert_eq!(files, vec![dir.join("out/recipe.yaml")]);
}

#[test]
fn json_save_keeps_the_bits_of_each_float() {
    let dir = folder("json_floats");
    let recipe = dir.join("in/recipe.yaml");
    // The default JSON reader of `serde_json` reads each of these values 1 ulp wrong.
    write(
        &recipe,
        concat!(
            "schema: LoopStructural.GeologicalModelRecipe\n",
            "version: 3\n",
            "model:\n",
            "  bounding_box: {origin: [0, 0, 0], maximum: [1, 1, 1], nsteps: [5, 5, 5]}\n",
            "  history: []\n",
            "  data_source:\n",
            "    kind: inline\n",
            "    dataframe:\n",
            "      columns: [X, Y, Z, val, feature_name]\n",
            "      data:\n",
            "      - [3.9285714285714293, 7.8571428571428585, 9.585714285714285, ",
            "10.057142857142857, a]\n",
        ),
    );
    round_trip(&load(&recipe), &dir.join("out/recipe.json"));
}

#[test]
fn yaml_save_quotes_text_that_python_reads_as_another_type() {
    let dir = folder("quotes");
    let recipe = dir.join("in/recipe.json");
    let text = json!({
        "schema": "LoopStructural.GeologicalModelRecipe",
        "version": 3,
        "model": {
            "bounding_box": {"origin": [0, 0, 0], "maximum": [1, 1, 1], "nsteps": [5, 5, 5]},
            "history": [],
            "features": [
                {
                    "kind": "foliation",
                    "name": "1_000",
                    "data_source": {"kind": "inline", "dataframe": {
                        "columns": ["X", "Y", "Z", "val", "comment"],
                        "data": [[0.0, 0.0, 0.0, 0.0, "<<"]]
                    }}
                },
                {"kind": "foliation", "name": "2020-01-01"}
            ]
        }
    });
    write(&recipe, &text.to_string());
    let engine = load(&recipe);
    let out = dir.join("out/recipe.yaml");
    round_trip(&engine, &out);

    let saved = fs::read_to_string(&out).expect("saved recipe");
    for token in ["1_000", "2020-01-01", "<<"] {
        let all = saved.matches(token).count();
        let quoted = saved.matches(&format!("'{token}'")).count()
            + saved.matches(&format!("\"{token}\"")).count();
        assert!(all > 0, "{token} is not in the saved text:\n{saved}");
        assert_eq!(quoted, all, "{token} is not quoted:\n{saved}");
    }
}

#[test]
fn unchanged_table_is_not_written_over_the_file_that_was_read() {
    let dir = folder("unchanged");
    let recipe = model_in(&dir);
    let engine = load(&recipe);
    round_trip(&engine, &recipe);
    let after = fs::read_to_string(dir.join("data.csv")).expect("csv");
    assert_eq!(after, CSV);
}

#[test]
fn changed_table_is_written_over_the_file_that_was_read() {
    let dir = folder("changed");
    let recipe = model_in(&dir);
    let mut engine = load(&recipe);
    engine.edit(set_val(2.5)).expect("edit");
    round_trip(&engine, &recipe);
    let (header, rows) = read_cells(&dir.join("data.csv"));
    let val = header.iter().position(|h| h == "val").expect("val");
    assert_eq!(rows[0][val].parse::<f64>().expect("number"), 2.5);
}

#[test]
fn path_outside_the_recipe_folder_is_written_to_the_referenced_path() {
    let dir = folder("outside");
    write(&dir.join("in/shared/data.csv"), CSV);
    let recipe = dir.join("in/model/recipe.json");
    write(&recipe, &recipe_json("../shared/data.csv"));
    let engine = load(&recipe);

    let loaded = round_trip(&engine, &dir.join("out/model/recipe.json"));
    assert!(dir.join("out/shared/data.csv").exists());
    assert!(!dir.join("out/model/data.csv").exists());
    match &loaded.definition().recipe().model.data_source {
        Some(DataSource::Reference(r)) => assert_eq!(r.path, "../shared/data.csv"),
        other => panic!("not a reference: {other:?}"),
    }
}

#[test]
fn absolute_path_is_written_only_when_the_table_changed() {
    let dir = folder("absolute");
    let data = dir.join("shared/data.csv");
    write(&data, CSV);
    let recipe = dir.join("in/recipe.json");
    write(&recipe, &recipe_json(data.to_str().expect("path")));
    let mut engine = load(&recipe);

    round_trip(&engine, &dir.join("out/recipe.json"));
    assert_eq!(fs::read_to_string(&data).expect("csv"), CSV);
    assert!(!dir.join("out/data.csv").exists());

    engine.edit(set_val(2.5)).expect("edit");
    round_trip(&engine, &dir.join("out/recipe.json"));
    assert_ne!(fs::read_to_string(&data).expect("csv"), CSV);
    assert!(!dir.join("out/data.csv").exists());
}

#[test]
fn save_removes_the_fields_file_of_the_target_recipe() {
    let dir = folder("fields");
    let engine = load(&model_in(&dir.join("in")));
    let target = dir.join("out/model.yaml");
    write(&dir.join("out/model.fields.npz"), "old fields");
    write(&dir.join("out/other.fields.npz"), "other fields");
    save(&engine, &target);
    assert!(target.exists());
    assert!(!dir.join("out/model.fields.npz").exists());
    assert!(dir.join("out/other.fields.npz").exists());
}

#[test]
fn json_save_of_a_value_that_is_not_finite_changes_no_file() {
    let dir = folder("json_not_finite");
    let out = dir.join("out");
    let target = out.join("recipe.json");
    // A good save first, so that there are files to keep.
    save(&load(&model_in(&dir.join("good"))), &target);
    write(&out.join("recipe.fields.npz"), "old fields");
    let before = snapshot(&out);

    // Infinity in the recipe, and a different table.
    write(
        &dir.join("bad/data.csv"),
        "X,Y,Z,val,feature_name\n0.0,0.0,0.0,9.0,older\n",
    );
    let recipe = dir.join("bad/recipe.yaml");
    write(
        &recipe,
        &recipe_json("data.csv").replace(
            r#""name":"older""#,
            r#""name":"older","settings":{"buffer": .inf}"#,
        ),
    );
    let engine = load(&recipe);
    assert!(engine.save(&target).is_err(), "infinity in the recipe");
    assert!(snapshot(&out) == before, "a file changed");

    // NaN in an inline table.
    let recipe = dir.join("inline/recipe.yaml");
    write(
        &recipe,
        concat!(
            "schema: LoopStructural.GeologicalModelRecipe\n",
            "version: 3\n",
            "model:\n",
            "  bounding_box: {origin: [0, 0, 0], maximum: [1, 1, 1], nsteps: [5, 5, 5]}\n",
            "  history: []\n",
            "  data_source:\n",
            "    kind: inline\n",
            "    dataframe: {columns: [X, feature_name], data: [[.nan, a]]}\n",
        ),
    );
    let engine = load(&recipe);
    assert!(engine.save(&target).is_err(), "NaN in inline data");
    assert!(snapshot(&out) == before, "a file changed");
}

/// Write the recipe of two tables in `dir`: `data.csv` and `sub/other.csv` of `younger`.
fn two_tables_in(dir: &Path, val: &str) -> PathBuf {
    let csv = format!("X,Y,Z,val,feature_name\n0.0,0.0,0.0,{val},older\n");
    write(&dir.join("data.csv"), &csv);
    write(&dir.join("sub/other.csv"), &csv);
    let recipe = dir.join("recipe.json");
    let text = recipe_json("data.csv").replace(
        r#""name":"younger""#,
        r#""name":"younger","data_source":{"kind":"reference","path":"sub/other.csv"}"#,
    );
    write(&recipe, &text);
    recipe
}

#[test]
fn save_that_cannot_make_a_folder_keeps_the_earlier_files() {
    let dir = folder("no_folder");
    let out = dir.join("out");
    let target = out.join("recipe.json");
    save(&load(&two_tables_in(&dir.join("first"), "1.0")), &target);
    // A file is where the folder `sub` must be.
    fs::remove_dir_all(out.join("sub")).expect("remove sub");
    write(&out.join("sub"), "not a folder");
    write(&out.join("recipe.fields.npz"), "old fields");
    let before = snapshot(&out);

    let engine = load(&two_tables_in(&dir.join("second"), "2.0"));
    assert!(engine.save(&target).is_err());
    assert!(snapshot(&out) == before, "a file changed");
}

#[test]
fn added_reference_is_not_written_again() {
    let dir = folder("added_reference");
    let recipe = model_in(&dir);
    let text = "X,Y,Z,val\n1.50,0,0,NA\n";
    write(&dir.join("extra.csv"), text);
    let mut engine = load(&recipe);
    let entry: Feature = serde_json::from_value(json!({"kind": "foliation", "name": "extra",
        "data_source": {"kind": "reference", "path": "extra.csv"}}))
    .expect("feature");
    engine
        .edit(Edit::AddFeature {
            entry: Box::new(entry),
            data: None,
        })
        .expect("edit");
    save(&engine, &recipe);
    assert_eq!(
        fs::read_to_string(dir.join("extra.csv")).expect("csv"),
        text
    );
}

/// An `extra` foliation with an inline source of one row with no `val`.
fn inline_entry() -> Box<Feature> {
    let entry = json!({"kind": "foliation", "name": "extra",
        "data_source": {"kind": "inline", "dataframe": {
            "columns": ["X", "Y", "Z", "val"], "data": [[0.0, 0.0, 0.0, null]]}}});
    Box::new(serde_json::from_value(entry).expect("feature"))
}

#[test]
fn added_inline_entry_round_trips() {
    let entry = inline_entry();
    edit_round_trip("added_inline", Edit::AddFeature { entry, data: None });
}

#[test]
fn json_to_yaml_to_json_keeps_null() {
    let dir = folder("null_formats");
    let first = dir.join("in/r.json");
    write(
        &first,
        &json!({"schema": "LoopStructural.GeologicalModelRecipe", "version": 3,
        "model": {"bounding_box": {"origin": [0,0,0], "maximum": [1,1,1], "nsteps": [5,5,5]},
        "history": [],
        "data_source": {"kind": "inline", "dataframe": {
            "columns": ["X", "feature_name"], "data": [[null, "a"]]}}}})
        .to_string(),
    );
    let yaml = round_trip(&load(&first), &dir.join("out/r.yaml"));
    round_trip(&yaml, &dir.join("out/r.json"));
}

#[test]
fn yaml_save_writes_nan_for_a_column_that_python_needs_as_numbers() {
    let entry: Feature =
        serde_json::from_value(json!({"kind": "foliation", "name": "extra"})).expect("feature");
    let names = ["X", "Y", "Z", "val", "w", "strike", "dip", "polarity"];
    let data = RawTable {
        names: names.map(String::from).to_vec(),
        columns: (0..names.len())
            .map(|i| RawColumn::Number(vec![if i < 4 { 1.0 } else { f64::NAN }; 2]))
            .collect(),
    };
    let dir = folder("all_nan_columns");
    let mut engine = load(&model_in(&dir.join("in")));
    engine
        .edit(Edit::AddFeature {
            entry: Box::new(entry),
            data: Some(data),
        })
        .expect("edit");
    let out = dir.join("out/recipe.yaml");
    round_trip(&engine, &out);
    let saved = fs::read_to_string(&out).expect("saved recipe");
    assert!(!saved.contains("null"), "{saved}");
    let row = "[1.0, 1.0, 1.0, 1.0, .nan, .nan, .nan, .nan]";
    assert_eq!(saved.matches(row).count(), 2, "{saved}");
}

#[test]
fn removed_feature_does_not_keep_its_written_nan() {
    let dir = folder("removed_nan");
    let recipe = dir.join("in/r.yaml");
    write(
        &recipe,
        concat!(
            "schema: LoopStructural.GeologicalModelRecipe\n",
            "version: 3\n",
            "model:\n",
            "  bounding_box: {origin: [0, 0, 0], maximum: [1, 1, 1], nsteps: [5, 5, 5]}\n",
            "  history: []\n",
            "  features:\n",
            "  - kind: foliation\n",
            "    name: extra\n",
            "    data_source:\n",
            "      kind: inline\n",
            "      dataframe: {columns: [X, Y, Z, val], data: [[0.0, 0.0, 0.0, .nan]]}\n",
        ),
    );
    let mut engine = load(&recipe);
    let name = "extra".into();
    engine.edit(Edit::RemoveFeature { name }).expect("remove");
    // The new feature of the same name wrote no NaN.
    let entry = inline_entry();
    engine
        .edit(Edit::AddFeature { entry, data: None })
        .expect("add");
    round_trip(&engine, &dir.join("out/r.json"));
}

#[test]
fn save_that_cannot_write_the_recipe_keeps_the_earlier_files() {
    let dir = folder("no_recipe");
    let out = dir.join("out");
    let target = out.join("recipe.json");
    save(&load(&two_tables_in(&dir.join("first"), "1.0")), &target);
    // A folder is where the recipe file must be.
    fs::remove_file(&target).expect("remove recipe");
    write(&target.join("keep.txt"), "keep");
    let before = snapshot(&out);

    let engine = load(&two_tables_in(&dir.join("second"), "2.0"));
    assert!(engine.save(&target).is_err());
    assert!(snapshot(&out) == before, "a file changed");
}
