//! Test: the prepared data of the golden cases (SC-001).
//!
//! The digests in `tests/data/vector_columns/prepared_digests.json` come from the base
//! commit. The test must pass again after a change of the engine.
//! To write the file, set `LOOP_WRITE_DIGESTS=1`.

#![cfg(feature = "recipe")]

pub mod common;

use common::TestFactory;
use loop_model_core::api::{LoadOptions, Model};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// All the folders with a golden case recipe.
fn golden_cases() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/model_golden/cases");
    let mut folders: Vec<_> = std::fs::read_dir(&root)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", root.display()))
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.join("recipe.yaml").is_file())
        .collect();
    folders.sort();
    folders
}

/// The path of the file with the digests.
fn digest_file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/vector_columns/prepared_digests.json")
}

/// Add bytes to an FNV-1a 64 hash.
fn fnv(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
}

/// The value as text with 13 significant digits. Each NaN is the same text and -0.0 is 0.0.
/// The last bits are left out: `sin` and `cos` (strike and dip) come from the system library
/// and differ by 1 ULP between Windows and Linux or macOS.
fn text(value: f64) -> String {
    // `+ 0.0` changes -0.0 to 0.0.
    format!("{:.12e};", value + 0.0)
}

/// The prepared columns that hold an observation. A row with no number in all of them gives
/// no constraint.
const OBSERVATIONS: [&str; 14] = [
    "nx",
    "ny",
    "nz",
    "tx",
    "ty",
    "tz",
    "gx",
    "gy",
    "gz",
    "val",
    "interface",
    "l",
    "u",
    "pair_id",
];

/// The digest of the prepared data of one feature, as 16 lower-case hex digits.
fn digest(rows: usize, columns: &[(&str, Vec<f64>)]) -> String {
    // Rows with no observation are left out. The version 2 converter before spec 033 counted
    // the `polarity` cell of a value row of a group as a vector cell, so it split the row and
    // wrote an empty row (no value, no vector) next to it. The converter of spec 033 does not
    // write these rows, and they give no constraint.
    let kept: Vec<usize> = (0..rows)
        .filter(|&row| {
            columns
                .iter()
                .filter(|(name, _)| OBSERVATIONS.contains(name))
                .any(|(_, values)| !values[row].is_nan())
        })
        .collect();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    fnv(&mut hash, &(kept.len() as u64).to_le_bytes());
    // The prepared `polarity` column is left out: since spec 033 it is always 1, because the
    // import puts the sign into the vector, and no engine code reads it as a value.
    for (name, values) in columns.iter().filter(|(name, _)| *name != "polarity") {
        fnv(&mut hash, name.as_bytes());
        for &row in &kept {
            fnv(&mut hash, text(values[row]).as_bytes());
        }
    }
    format!("{hash:016x}")
}

/// The digests of all the features of all the golden cases. The failures are in `failures`.
fn compute(failures: &mut Vec<String>) -> BTreeMap<String, String> {
    let mut digests = BTreeMap::new();
    for folder in golden_cases() {
        let case = folder
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let recipe = common::v3::v3_recipe(&folder.join("recipe.yaml"));
        let options = LoadOptions {
            solved_fields: false,
            threads: 1,
        };
        let model = match Model::from_recipe_file(&recipe, Arc::new(TestFactory), options) {
            Ok(model) => model,
            Err(e) => {
                failures.push(format!("{case}: the case does not load: {e}"));
                continue;
            }
        };
        let names: Vec<String> = model
            .definition()
            .recipe()
            .model
            .features
            .iter()
            .flatten()
            .map(|f| f.name().to_string())
            .collect();
        for feature in names {
            match model.definition().prepared_data(&feature) {
                Ok(data) => {
                    digests.insert(
                        format!("{case}/{feature}"),
                        digest(data.rows, &data.columns),
                    );
                }
                Err(e) => failures.push(format!("{case}/{feature}: no prepared data: {e}")),
            }
        }
    }
    digests
}

/// SC-001: the prepared data of each feature of each golden case is the same as on the base commit.
#[test]
fn sc001_prepared_data_is_unchanged() {
    let mut failures = Vec::new();
    let digests = compute(&mut failures);
    assert!(!digests.is_empty(), "no digest computed");
    if std::env::var_os("LOOP_WRITE_DIGESTS").is_some() {
        assert!(failures.is_empty(), "{}", failures.join("\n"));
        let mut text = serde_json::to_string_pretty(&digests).expect("write the digests");
        text.push('\n');
        std::fs::create_dir_all(digest_file().parent().expect("a folder"))
            .expect("make the folder");
        std::fs::write(digest_file(), text).expect("write the file");
        println!("{} digests written", digests.len());
        return;
    }
    let text = std::fs::read_to_string(digest_file())
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", digest_file().display()));
    let expected: BTreeMap<String, String> = serde_json::from_str(&text).expect("read the digests");
    for (key, old) in &expected {
        match digests.get(key) {
            Some(new) if new == old => {}
            Some(new) => failures.push(format!("{key}: changed from {old} to {new}")),
            None => failures.push(format!("{key}: not computed now")),
        }
    }
    for key in digests.keys().filter(|k| !expected.contains_key(*k)) {
        failures.push(format!("{key}: new key, not in the file"));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The names of the old columns. A file of version 3 must not use them.
const OLD_COLUMNS: [&str; 12] = [
    "nx", "ny", "nz", "gx", "gy", "gz", "tx", "ty", "tz", "strike", "dip", "polarity",
];

/// Only the version key of a recipe file.
#[derive(serde::Deserialize)]
struct VersionProbe {
    version: Option<serde_json::Value>,
}

/// Collect all the recipe files (`*.yaml`, `*.yml`, `*.json`) under a folder.
fn collect_files(folder: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for path in entries.filter_map(Result::ok).map(|e| e.path()) {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if path.is_dir() {
            if !matches!(name, "target" | ".venv" | "node_modules") {
                collect_files(&path, files);
            }
        } else if matches!(
            path.extension().and_then(|e| e.to_str()),
            Some("yaml" | "yml" | "json")
        ) {
            files.push(path);
        }
    }
}

/// Read a file as a document if it is a recipe of version 3. Other files give `None`.
fn read_version_3(path: &Path) -> Option<serde_json::Value> {
    let text = std::fs::read_to_string(path).ok()?;
    let is_json = path.extension().and_then(|e| e.to_str()) == Some("json");
    let probe: VersionProbe = if is_json {
        serde_json::from_str(&text).ok()?
    } else {
        serde_yaml_ng::from_str(&text).ok()?
    };
    if probe.version?.as_u64() != Some(3) {
        return None;
    }
    if is_json {
        serde_json::from_str(&text).ok()
    } else {
        serde_yaml_ng::from_str(&text).ok()
    }
}

/// Find each `data_source` mapping at any depth of a document.
fn data_sources<'a>(value: &'a serde_json::Value, found: &mut Vec<&'a serde_json::Value>) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, child) in map {
                if key == "data_source" {
                    found.push(child);
                }
                data_sources(child, found);
            }
        }
        serde_json::Value::Array(items) => items.iter().for_each(|i| data_sources(i, found)),
        _ => {}
    }
}

/// SC-004: no file of version 3 has an old column, inline or in a CSV file that it references.
#[test]
fn sc004_version_3_files_have_no_old_columns() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    collect_files(&root.join("packages"), &mut files);
    collect_files(&root.join("tests"), &mut files);
    files.sort();
    let (mut recipes, mut csvs) = (0usize, 0usize);
    let mut failures = Vec::new();
    for path in &files {
        let Some(document) = read_version_3(path) else {
            continue;
        };
        recipes += 1;
        let mut sources = Vec::new();
        data_sources(&document, &mut sources);
        for source in sources {
            let mut names: Vec<String> = Vec::new();
            let mut origin = path.display().to_string();
            match source.get("kind").and_then(|k| k.as_str()) {
                Some("inline") => {
                    if let Some(columns) = source
                        .pointer("/dataframe/columns")
                        .and_then(|c| c.as_array())
                    {
                        names.extend(columns.iter().filter_map(|c| c.as_str()).map(String::from));
                    }
                }
                Some("reference") => {
                    let Some(relative) = source.get("path").and_then(|p| p.as_str()) else {
                        continue;
                    };
                    let csv = path.parent().expect("a folder").join(relative);
                    let Ok(text) = std::fs::read_to_string(&csv) else {
                        continue;
                    };
                    csvs += 1;
                    origin = csv.display().to_string();
                    let header = text.lines().next().unwrap_or("");
                    names.extend(
                        header
                            .split(',')
                            .map(|n| n.trim().trim_matches('"').to_string()),
                    );
                }
                _ => continue,
            }
            for name in names.iter().filter(|n| OLD_COLUMNS.contains(&n.as_str())) {
                failures.push(format!(
                    "{origin}: old column `{name}` (from {})",
                    path.display()
                ));
            }
        }
    }
    println!("{recipes} files of version 3 and {csvs} CSV files checked");
    assert!(recipes > 0, "no file of version 3 found");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
