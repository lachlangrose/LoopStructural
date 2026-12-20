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

/// The value as bits. Each NaN is the same bits and -0.0 is 0.0.
fn bits(value: f64) -> u64 {
    if value.is_nan() {
        f64::NAN.to_bits()
    } else if value == 0.0 {
        0.0_f64.to_bits()
    } else {
        value.to_bits()
    }
}

/// The digest of the prepared data of one feature, as 16 lower-case hex digits.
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
            fnv(&mut hash, &bits(values[row]).to_le_bytes());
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
