//! The recipe digest equals the Python `recipe_digest` for all recipes of the test data.
#![cfg(feature = "recipe")]

pub mod common;

use loop_model_core::recipe_digest;
use std::path::PathBuf;

fn data() -> PathBuf {
    PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/native/data"
    ))
}

fn table() -> serde_json::Value {
    let text = std::fs::read_to_string(data().join("recipe_digests.json")).expect("digest file");
    serde_json::from_str(&text).expect("digest json")
}

#[test]
fn digests_equal_the_python_digests() {
    let table = table();
    let digests = table["digests"].as_object().expect("digests");
    assert_eq!(digests.len(), 26, "25 recipes and the example");
    for (name, expected) in digests {
        let text = std::fs::read_to_string(data().join(name)).expect("recipe file");
        let got = recipe_digest(&text, false).expect("digest");
        assert_eq!(Some(got.as_str()), expected.as_str(), "digest of {name}");
    }
}

#[test]
fn the_example_digest_equals_the_digest_in_its_fields_file() {
    let text = std::fs::read_to_string(data().join("example.recipe.yaml")).expect("example");
    let digest = recipe_digest(&text, false).expect("digest");
    assert!(digest.starts_with("b788f322"));
    assert!(digest.ends_with("c252"));
    loop_model_core::load_solved_fields(&data().join("example.recipe.fields.npz"), &digest)
        .expect("the fields file matches the digest");
}

#[test]
fn the_loaded_example_gives_the_values_of_the_python_model() {
    use loop_model_core::api::{LoadOptions, Model};
    use std::sync::Arc;
    struct NoMethod;
    impl loop_common_core::factory::MethodFactory for NoMethod {
        fn create(
            &self,
            _method: &str,
            _support: &loop_common_core::factory::SupportSpec,
        ) -> Result<
            Box<dyn loop_common_core::interpolator::Interpolator>,
            loop_common_core::error::CoreError,
        > {
            Err(loop_common_core::error::CoreError::UnsupportedSetting {
                setting: "method".into(),
                method: "none".into(),
            })
        }
    }
    let table = table();
    let example = &table["example_values"];
    let points: Vec<f64> = example["points"]
        .as_array()
        .expect("points")
        .iter()
        .flat_map(|p| {
            p.as_array()
                .expect("point")
                .iter()
                .map(|v| v.as_f64().expect("number"))
        })
        .collect();
    let expected: Vec<f64> = example["values"]
        .as_array()
        .expect("values")
        .iter()
        .map(|v| v.as_f64().expect("number"))
        .collect();
    // The shipped fields file holds the digest of the version 2 text. The test makes a fields
    // file with the digest of the version 3 text, next to the version 3 recipe.
    let v2_text = std::fs::read_to_string(data().join("example.recipe.yaml")).expect("example");
    let v2_digest = recipe_digest(&v2_text, false).expect("digest");
    let fields =
        loop_model_core::load_solved_fields(&data().join("example.recipe.fields.npz"), &v2_digest)
            .expect("the fields file of version 2");
    let v3_path = common::v3::v3_recipe(&data().join("example.recipe.yaml"));
    let v3_text = std::fs::read_to_string(&v3_path).expect("version 3 recipe");
    let v3_digest = recipe_digest(&v3_text, false).expect("digest");
    loop_model_core::write_solved_fields(
        &v3_path.with_file_name("recipe.fields.npz"),
        &v3_digest,
        &fields.fields,
        &std::collections::BTreeMap::new(),
    )
    .expect("fields file of version 3");
    let engine = Model::from_recipe_file(&v3_path, Arc::new(NoMethod), LoadOptions::default())
        .expect("engine");
    let feature = example["feature"].as_str().expect("feature");
    let got = engine.evaluate_feature(feature, &points).expect("values");
    assert_eq!(got.len(), expected.len());
    for (g, e) in got.iter().zip(&expected) {
        assert!((g - e).abs() < 1e-9, "got {got:?}, expected {expected:?}");
    }
}
