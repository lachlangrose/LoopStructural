//! The save of a model definition to files.
//!
//! A save first writes each file to a temporary file in its target folder. Then it copies each
//! existing target to a backup and renames the temporary files: the data files first, the recipe
//! last. If a step fails, the save restores the targets from the backups. A stop of the process
//! between two renames is not covered.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::hash::{BuildHasher, RandomState};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_yaml_ng::Value as Yaml;

use crate::data::{CellValue, DataTarget, RawColumn, RawTable};
use crate::definition::{Definition, resolve, row_count, source_of, source_of_mut};
use crate::error::ModelError;
use crate::history::{HistoryEvent, HistoryRecipe};
use crate::load::{Value, from_yaml, write_value};
use crate::recipe::DataSource;

/// The function that renames a file. A test gives one that fails.
type Rename<'a> = &'a dyn Fn(&Path, &Path) -> io::Result<()>;

/// The content of one file of a save.
enum Content<'a> {
    /// A data table, written as CSV.
    Table(&'a RawTable),
    /// The recipe text.
    Text(&'a str),
}

/// One file of a save and its helper files.
struct Staged {
    target: PathBuf,
    temp: PathBuf,
    backup: PathBuf,
    /// The target was there before the save.
    existed: bool,
    /// The restore failed, so the backup is the only copy of the old file.
    keep_backup: bool,
}

/// Make the error of a save.
fn save_error(path: &Path, reason: impl std::fmt::Display) -> ModelError {
    ModelError::Recipe {
        path: path.display().to_string(),
        reason: format!("the save failed: {reason}"),
    }
}

/// Write the version 3 source of `def` and its data tables. `path` is the recipe file.
///
/// The extension of `path` gives the format: `.yaml`, `.yml` or `.json`. A data reference does
/// not change. A relative reference starts at the folder of `path`. The save does not write a
/// table that did not change over the file that the load read. The last step removes the solved
/// fields file of `path`.
pub(crate) fn save(def: &Definition, path: &Path) -> Result<(), ModelError> {
    save_with(def, path, &|from, to| fs::rename(from, to))
}

/// As `save`, with the function that renames a file.
fn save_with(def: &Definition, path: &Path, rename: Rename) -> Result<(), ModelError> {
    // The text comes first: a recipe that cannot be written must change no file.
    let text = recipe_text(def, path)?;
    let folder = path.parent().unwrap_or(Path::new(""));

    let mut tables: BTreeMap<PathBuf, &Arc<RawTable>> = BTreeMap::new();
    for (target, table) in &def.tables {
        let Some(DataSource::Reference(reference)) = table_source(&def.source, target) else {
            continue;
        };
        let file = destination(&resolve(&reference.path, Some(folder))?)?;
        if tables
            .insert(file.clone(), table)
            .is_some_and(|other| other != table)
        {
            return Err(save_error(&file, "two different tables have this file"));
        }
    }
    let recipe = destination(path)?;
    if tables.contains_key(&recipe) {
        return Err(save_error(
            &recipe,
            "a data table has the file of the recipe",
        ));
    }
    tables.retain(|file, table| {
        let unchanged = def.read.get(file).is_some_and(|t| Arc::ptr_eq(t, table));
        !(unchanged && file.exists())
    });

    let files = tables
        .into_iter()
        .map(|(file, table)| (file, Content::Table(table.as_ref())))
        .chain([(recipe, Content::Text(&text))]);
    write_all(files, rename)?;

    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let fields = path.with_file_name(format!("{stem}.fields.npz"));
    match fs::remove_file(&fields) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(save_error(&fields, e)),
        _ => Ok(()),
    }
}

/// Return the data source of `target`.
fn table_source<'a>(source: &'a HistoryRecipe, target: &DataTarget) -> Option<&'a DataSource> {
    match target {
        DataTarget::Model => source.model.data_source.as_ref(),
        DataTarget::Feature(name) => {
            let mut features = source.model.features.iter().flatten();
            features.find(|f| f.name() == name).and_then(source_of)
        }
        DataTarget::Unit(name) => source
            .model
            .history
            .iter()
            .find_map(|event| match event {
                HistoryEvent::Unit(u) if u.name == *name => Some(u.data_source.as_ref()),
                HistoryEvent::Basement(b) if b.name.as_deref().unwrap_or("basement") == name => {
                    Some(b.data_source.as_ref())
                }
                _ => None,
            })
            .flatten(),
    }
}

/// Make the folder of `path`. Return the one name of the file that `path` means.
///
/// Two paths to one file give the same name. A save through a link keeps the link.
fn destination(path: &Path) -> Result<PathBuf, ModelError> {
    if let Ok(file) = fs::canonicalize(path) {
        return Ok(file);
    }
    let name = path
        .file_name()
        .ok_or_else(|| save_error(path, "the path has no file name"))?;
    let folder = match path.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        _ => Path::new("."),
    };
    fs::create_dir_all(folder)
        .and_then(|()| fs::canonicalize(folder))
        .map(|folder| folder.join(name))
        .map_err(|e| save_error(folder, e))
}

/// Replace all the files, or none of them.
fn write_all<'a>(
    files: impl Iterator<Item = (PathBuf, Content<'a>)>,
    rename: Rename,
) -> Result<(), ModelError> {
    // Each save has its own names for the helper files.
    let tag = RandomState::new().hash_one(std::process::id());
    let mut staged = Vec::new();
    let result = replace(files, tag, &mut staged, rename);
    for file in &staged {
        // A helper file that is not there is not an error.
        let _ = fs::remove_file(&file.temp);
        if !file.keep_backup {
            let _ = fs::remove_file(&file.backup);
        }
    }
    result
}

/// Do the steps of `write_all`. `staged` gets each file, so that the caller can clean.
fn replace<'a>(
    files: impl Iterator<Item = (PathBuf, Content<'a>)>,
    tag: u64,
    staged: &mut Vec<Staged>,
    rename: Rename,
) -> Result<(), ModelError> {
    for (target, content) in files {
        let helper = |kind: &str| {
            let mut name = std::ffi::OsString::from(".");
            name.push(target.file_name().unwrap_or_default());
            name.push(format!(".{tag:016x}.{kind}"));
            target.with_file_name(name)
        };
        let (temp, backup) = (helper("tmp"), helper("bak"));
        let written = write_temp(&temp, &target, content);
        let error = written.err().map(|e| save_error(&target, e));
        staged.push(Staged {
            target,
            temp,
            backup,
            existed: false,
            keep_backup: false,
        });
        if let Some(error) = error {
            return Err(error);
        }
    }
    for file in staged.iter_mut() {
        if file.target.exists() {
            fs::copy(&file.target, &file.backup).map_err(|e| save_error(&file.target, e))?;
            file.existed = true;
        }
    }
    for i in 0..staged.len() {
        let Err(e) = rename(&staged[i].temp, &staged[i].target) else {
            continue;
        };
        let mut reason = e.to_string();
        for file in &mut staged[..i] {
            let restored = if file.existed {
                fs::rename(&file.backup, &file.target)
            } else {
                fs::remove_file(&file.target)
            };
            if let Err(e) = restored {
                file.keep_backup = file.existed;
                reason += &format!("; {} was not restored: {e}", file.target.display());
                if file.keep_backup {
                    reason += &format!(" (the old file is {})", file.backup.display());
                }
            }
        }
        return Err(save_error(&staged[i].target, reason));
    }
    Ok(())
}

/// Write the temporary file of `target` and sync it. It gets the permissions of `target`.
fn write_temp(temp: &Path, target: &Path, content: Content) -> io::Result<()> {
    let mut file = File::create_new(temp)?;
    match content {
        Content::Table(table) => file = write_csv(file, table)?,
        Content::Text(text) => file.write_all(text.as_bytes())?,
    }
    if let Ok(old) = fs::metadata(target) {
        file.set_permissions(old.permissions())?;
    }
    file.sync_all()
}

/// Write a table as CSV. NaN and null are empty cells.
fn write_csv(file: File, table: &RawTable) -> io::Result<File> {
    // `{:?}` gives the shortest text that reads back to the same bits.
    let number = |v: f64| {
        if v.is_nan() {
            String::new()
        } else {
            format!("{v:?}")
        }
    };
    let mut writer = csv::Writer::from_writer(file);
    writer.write_record(&table.names)?;
    for row in 0..row_count(table) {
        for column in &table.columns {
            match column {
                RawColumn::Number(values) => writer.write_field(number(values[row]))?,
                RawColumn::Value(values) => match &values[row] {
                    CellValue::Null => writer.write_field("")?,
                    CellValue::Bool(v) => writer.write_field(if *v { "True" } else { "False" })?,
                    CellValue::Int(v) => writer.write_field(v.to_string())?,
                    CellValue::Float(v) => writer.write_field(number(*v))?,
                    CellValue::Text(v) => writer.write_field(v)?,
                },
            }
        }
        writer.write_record(None::<&[u8]>)?;
    }
    writer.into_inner().map_err(|e| e.into_error())
}

/// Make the text of the version 3 source in the format of the extension of `path`.
fn recipe_text(def: &Definition, path: &Path) -> Result<String, ModelError> {
    let value =
        |yaml| serde_yaml_ng::to_value(with_null_cells(def, yaml)).map_err(|e| save_error(path, e));
    let mut out = String::new();
    match path.extension().and_then(|e| e.to_str()) {
        Some("yaml" | "yml") => write_yaml(&mut out, &value(true)?, 0),
        Some("json") => {
            let json = from_yaml(&value(false)?)?;
            if !is_finite(&json) {
                return Err(save_error(path, "JSON cannot hold NaN or infinity"));
            }
            write_value(&mut out, &json);
        }
        _ => return Err(save_error(path, "the extension is not yaml, yml or json")),
    }
    Ok(out)
}

/// The columns that Python must read as numbers. A column with only null is not one there.
const NUMERIC: [&str; 4] = ["w", "strike", "dip", "polarity"];

/// Return the source with null for each missing number of an inline table.
///
/// A load and an edit hold a missing number as NaN, and JSON has no NaN. A source that wrote
/// NaN in its file keeps it. For `yaml`, a column of `NUMERIC` with no number keeps NaN.
fn with_null_cells(def: &Definition, yaml: bool) -> HistoryRecipe {
    let mut recipe = def.source.clone();
    let section = &mut recipe.model;
    let model = section.data_source.as_mut();
    let units = section
        .history
        .iter_mut()
        .filter_map(|event| match event {
            HistoryEvent::Unit(u) => u.data_source.as_mut().map(|s| (u.name.clone(), s)),
            HistoryEvent::Basement(b) => b.data_source.as_mut().map(|s| {
                let name = b.name.clone().unwrap_or_else(|| "basement".to_string());
                (name, s)
            }),
            _ => None,
        })
        .map(|(name, s)| (DataTarget::Unit(name), s));
    let features = section.features.iter_mut().flatten();
    let sources = model
        .map(|s| (DataTarget::Model, s))
        .into_iter()
        .chain(units)
        .chain(features.filter_map(|f| {
            let target = DataTarget::Feature(f.name().to_string());
            source_of_mut(f).map(|s| (target, s))
        }));
    for (target, source) in sources {
        let DataSource::Inline(inline) = source else {
            continue;
        };
        let Some(table) = def.tables.get(&target) else {
            continue;
        };
        if def.written_nan.contains(&target) {
            continue;
        }
        let keep: Vec<bool> = table
            .names
            .iter()
            .zip(&table.columns)
            .map(|(name, column)| {
                yaml && NUMERIC.contains(&name.as_str())
                    && matches!(column, RawColumn::Number(v) if v.iter().all(|v| v.is_nan()))
            })
            .collect();
        for row in &mut inline.dataframe.data {
            for ((cell, column), keep) in row.iter_mut().zip(&table.columns).zip(&keep) {
                if !keep
                    && matches!(column, RawColumn::Number(_))
                    && matches!(cell, CellValue::Float(v) if v.is_nan())
                {
                    *cell = CellValue::Null;
                }
            }
        }
    }
    recipe
}

/// Return `true` if each number of `value` is finite.
fn is_finite(value: &Value) -> bool {
    match value {
        Value::Float(x) => x.is_finite(),
        Value::List(items) => items.iter().all(is_finite),
        Value::Map(entries) => entries.iter().all(|(_, v)| is_finite(v)),
        _ => true,
    }
}

/// Return `true` if the value needs lines of its own: a map, or a list of lists or maps.
fn is_block(value: &Yaml) -> bool {
    match value {
        Yaml::Mapping(map) => !map.is_empty(),
        Yaml::Sequence(items) => items
            .iter()
            .any(|v| matches!(v, Yaml::Sequence(_) | Yaml::Mapping(_))),
        Yaml::Tagged(tagged) => is_block(&tagged.value),
        _ => false,
    }
}

/// Write a YAML value that is on one line.
fn write_flow(out: &mut String, value: &Yaml) {
    match value {
        Yaml::Null => out.push_str("null"),
        Yaml::Bool(v) => out.push_str(if *v { "true" } else { "false" }),
        // The text of NaN and infinity is `.nan` and `.inf`.
        Yaml::Number(v) => out.push_str(&v.to_string()),
        Yaml::String(v) => write_string(out, v),
        Yaml::Sequence(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                write_flow(out, item);
            }
            out.push(']');
        }
        // Only an empty map is on one line.
        Yaml::Mapping(_) => out.push_str("{}"),
        Yaml::Tagged(tagged) => write_flow(out, &tagged.value),
    }
}

/// Write a double-quoted YAML string in ASCII.
///
/// Each string has quotes, because the Python loader reads some plain strings as other types
/// (dates, `1_000`) or cannot read them (`<<`, `=`).
fn write_string(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            ' '..='~' => out.push(c),
            '\n' => out.push_str("\\n"),
            _ if u32::from(c) <= 0xffff => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            _ => out.push_str(&format!("\\U{:08x}", u32::from(c))),
        }
    }
    out.push('"');
}

/// Write a YAML value in block style, `indent` spaces from the left.
fn write_yaml(out: &mut String, value: &Yaml, indent: usize) {
    // The text after `key:` or `-`.
    let entry = |out: &mut String, item: &Yaml| {
        if is_block(item) {
            out.push('\n');
            write_yaml(out, item, indent + 2);
        } else {
            out.push(' ');
            write_flow(out, item);
            out.push('\n');
        }
    };
    match value {
        Yaml::Mapping(map) => {
            for (key, item) in map {
                out.push_str(&" ".repeat(indent));
                write_flow(out, key);
                out.push(':');
                entry(out, item);
            }
        }
        Yaml::Sequence(items) => {
            for item in items {
                out.push_str(&" ".repeat(indent));
                out.push('-');
                entry(out, item);
            }
        }
        Yaml::Tagged(tagged) => write_yaml(out, &tagged.value, indent),
        _ => write_flow(out, value),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    use crate::edit::{Edit, RowEdit, apply};
    use crate::history::{HistoryRecipe, parse_history};

    /// Make an empty folder for one test.
    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("loop_save_{}_{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("folder");
        dir
    }

    /// Return the name and the bytes of each file in `dir`.
    fn snapshot(dir: &Path) -> BTreeMap<String, Vec<u8>> {
        fs::read_dir(dir)
            .expect("read folder")
            .map(|entry| {
                let entry = entry.expect("entry");
                let name = entry.file_name().to_string_lossy().into_owned();
                (name, fs::read(entry.path()).expect("read"))
            })
            .collect()
    }

    /// A recipe with the model source `source` and the features `features`.
    fn recipe(source: &str, features: &str) -> HistoryRecipe {
        let text = format!(
            concat!(
                r#"{{"schema":"LoopStructural.GeologicalModelRecipe","version":3,"model":{{"#,
                r#""bounding_box":{{"origin":[0,0,0],"maximum":[1,1,1],"nsteps":[5,5,5]}},"#,
                r#""history":[],"data_source":{},"features":[{}]}}}}"#
            ),
            source, features
        );
        parse_history(&text, true).expect("recipe")
    }

    /// A definition with two data files, read from `dir`.
    fn two_tables(dir: &Path) -> Definition {
        let csv = "X,feature_name\n1.0,a\n";
        fs::write(dir.join("a.csv"), csv).expect("write");
        fs::write(dir.join("b.csv"), csv).expect("write");
        let recipe = recipe(
            r#"{"kind":"reference","path":"a.csv"}"#,
            r#"{"kind":"foliation","name":"b","data_source":{"kind":"reference","path":"b.csv"}}"#,
        );
        Definition::load(recipe, Some(dir)).expect("definition")
    }

    #[test]
    fn rename_error_after_the_first_rename_restores_all_files() {
        let input = folder("rename_in");
        let def = two_tables(&input);
        for (name, old) in [
            ("rename_all", ["a.csv", "b.csv", "r.yaml"].as_slice()),
            // The first file of the save is new, so the restore removes it.
            ("rename_new", ["b.csv", "r.yaml", "r.fields.npz"].as_slice()),
        ] {
            let out = folder(name);
            for file in old {
                fs::write(out.join(file), format!("old {file}")).expect("write");
            }
            let before = snapshot(&out);
            let calls = Cell::new(0);
            let result = save_with(&def, &out.join("r.yaml"), &|from, to| {
                calls.set(calls.get() + 1);
                if calls.get() == 2 {
                    Err(io::Error::other("injected"))
                } else {
                    fs::rename(from, to)
                }
            });
            let error = result.expect_err("error").to_string();
            assert!(error.contains("injected"), "{error}");
            assert_eq!(calls.get(), 2);
            assert_eq!(snapshot(&out), before, "{name}");
        }
    }

    #[test]
    fn save_leaves_no_helper_file() {
        let input = folder("clean_in");
        let def = two_tables(&input);
        let out = folder("clean_out");
        // The second save replaces files, so it makes backups.
        for _ in 0..2 {
            save(&def, &out.join("r.yaml")).expect("save");
            let names: Vec<String> = snapshot(&out).into_keys().collect();
            assert_eq!(names, ["a.csv", "b.csv", "r.yaml"]);
        }
        save(&def, &input.join("r.yaml")).expect("save");
        let names: Vec<String> = snapshot(&input).into_keys().collect();
        assert_eq!(names, ["a.csv", "b.csv", "r.yaml"]);
    }

    #[test]
    fn two_tables_for_one_file_are_an_error() {
        let input = folder("clash_in");
        let other = folder("clash_other");
        fs::write(other.join("a.csv"), "X,feature_name\n2.0,a\n").expect("write");
        fs::write(input.join("a.csv"), "X,feature_name\n1.0,a\n").expect("write");
        let path = serde_json::to_string(&other.join("a.csv")).expect("path");
        let feature = format!(
            r#"{{"kind":"foliation","name":"b","data_source":{{"kind":"reference","path":{path}}}}}"#
        );
        let recipe = recipe(r#"{"kind":"reference","path":"a.csv"}"#, &feature);
        let def = Definition::load(recipe, Some(&input)).expect("definition");
        let before = snapshot(&other);
        assert!(save(&def, &other.join("r.yaml")).is_err());
        assert_eq!(snapshot(&other), before);
    }

    #[test]
    fn yaml_strings_have_quotes_and_numbers_do_not() {
        let strings = [
            "1_000",
            "0x_1F",
            "1_0e3",
            "2020-01-01",
            "2020-01-01 12:30:00",
            "12:30:00",
            "<<",
            "=",
            "null",
            "true",
            "a\"b\\c\n\t\u{e9}\u{1f600}",
        ];
        let mut map = serde_yaml_ng::Mapping::new();
        for text in strings {
            map.insert(text.into(), vec![Yaml::from(text)].into());
        }
        let numbers = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300, 1.0];
        map.insert("n".into(), numbers.map(Yaml::from).to_vec().into());
        let value = Yaml::Mapping(map);
        let mut out = String::new();
        write_yaml(&mut out, &value, 0);
        for text in &strings[..10] {
            assert!(
                out.contains(&format!("\"{text}\": [\"{text}\"]\n")),
                "{out}"
            );
        }
        assert!(
            out.contains("\"n\": [.nan, .inf, -.inf, 1e300, 1.0]\n"),
            "{out}"
        );
        let read: Yaml = serde_yaml_ng::from_str(&out).expect("yaml");
        assert_eq!(read, value);
    }

    #[test]
    fn json_save_writes_null_for_a_missing_number_after_an_edit() {
        let source = concat!(
            r#"{"kind":"inline","dataframe":{"columns":["X","val","feature_name"],"#,
            r#""data":[[1.0,null,"a"]]}}"#
        );
        let mut def = Definition::load(recipe(source, ""), None).expect("definition");
        let edit = Edit::Data {
            target: DataTarget::Model,
            rows: RowEdit::Set {
                row: 0,
                column: "X".into(),
                value: CellValue::Float(2.0),
            },
        };
        apply(&mut def, edit).expect("edit");
        let path = folder("json_null").join("r.json");
        save(&def, &path).expect("save");
        let text = fs::read_to_string(&path).expect("read");
        assert!(text.contains(r#"[[2.0,null,"a"]]"#), "{text}");
        // The saved text must load again and give the same definition.
        let loaded = Definition::load(parse_history(&text, true).expect("source"), None);
        assert!(loaded.expect("load") == def);
    }

    #[test]
    fn save_then_parse_gives_the_same_source() {
        let input = folder("round_in");
        let def = two_tables(&input);
        for name in ["r.yaml", "r.json"] {
            let path = folder("round_out").join(name);
            save(&def, &path).expect("save");
            let text = fs::read_to_string(&path).expect("read");
            let json = name.ends_with("json");
            assert_eq!(parse_history(&text, json).expect("parse"), *def.source());
        }
    }
}
