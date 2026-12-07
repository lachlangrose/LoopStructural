//! Tests of the solved-field file reader. The fixture comes from
//! `tests/native/make_fields_fixture.py`; the literals are its output.
#![cfg(feature = "recipe")]

use loop_model_core::{ModelError, SolvedFields, load_solved_fields};
use std::path::{Path, PathBuf};

const DIGEST: &str = "b788f32211a2c76ddcc2c739896c2fe9b75ffbadbb0e5076f14c96fa4ed8c252";

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/native/data/example.recipe.fields.npz")
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fields_file_{tag}_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn recipe_error_reason(r: Result<SolvedFields, ModelError>) -> String {
    match r {
        Err(ModelError::Recipe { reason, .. }) => reason,
        other => panic!("expected ModelError::Recipe, got {other:?}"),
    }
}

#[test]
fn loads_with_the_right_digest() {
    let fields = load_solved_fields(&fixture(), DIGEST).unwrap();
    let names: Vec<&str> = fields.fields.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["fault__0", "fault__1", "fault__2"]);
    for f in &fields.fields {
        assert_eq!(f.values.len(), 11340);
        assert_eq!(f.grid.nsteps, [27, 20, 21]);
        assert_eq!(
            f.grid.origin,
            [-2852.7714, 1400.9693204464277, -76.58379527603847]
        );
        assert_eq!(
            f.grid.step_vector,
            [430.7692307692308, 442.10526315789474, 450.0]
        );
        assert_eq!(
            f.grid.rotation_xy,
            [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
        );
    }
    let expected = [
        (
            [0.29372980947057564, 0.29372995390821344, 0.2937301093282662],
            -0.6687633646706029,
            -2126.4449465119087,
        ),
        (
            [-1.861549922447473, -3.4322822914319997, -5.014678188825381],
            12.566410872312533,
            25443.423450598108,
        ),
        (
            [
                -0.26485890515493843,
                -0.25229541320840787,
                -0.2396899448047872,
            ],
            2.515827864636689,
            8718.319294824803,
        ),
    ];
    for (f, (first, last, sum)) in fields.fields.iter().zip(expected) {
        assert_eq!(f.values[..3], first);
        assert_eq!(*f.values.last().unwrap(), last);
        let total: f64 = f.values.iter().sum();
        assert!((total - sum).abs() < 1e-6 * sum.abs(), "{total} vs {sum}");
    }
}

#[test]
fn wrong_digest_is_an_error() {
    let reason = recipe_error_reason(load_solved_fields(&fixture(), "0000"));
    assert_eq!(reason, "solved fields do not match the recipe");
}

#[test]
fn truncated_file_is_an_error() {
    let bytes = std::fs::read(fixture()).unwrap();
    let dir = temp_dir("trunc");
    for cut in [bytes.len() / 2, 10, 0] {
        let path = dir.join("cut.fields.npz");
        std::fs::write(&path, &bytes[..cut]).unwrap();
        recipe_error_reason(load_solved_fields(&path, DIGEST));
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn missing_file_is_an_error() {
    let dir = temp_dir("missing");
    recipe_error_reason(load_solved_fields(&dir.join("none.fields.npz"), DIGEST));
    std::fs::remove_dir_all(&dir).unwrap();
}
