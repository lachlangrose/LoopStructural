//! Tests of the solved-field file reader. The fixture comes from
//! `tests/native/make_fields_fixture.py`; the literals are its output.
#![cfg(feature = "recipe")]

use loop_model_core::{
    FieldGrid, FieldSupport, ModelError, SavedFold, SavedProfile, SolvedField, SolvedFields,
    load_solved_fields, write_solved_fields,
};
use std::collections::BTreeMap;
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
        let FieldSupport::Grid(grid) = &f.support else {
            panic!("expected a structured grid, got {:?}", f.support);
        };
        assert_eq!(grid.nsteps, [27, 20, 21]);
        assert_eq!(
            grid.origin,
            [-2852.7714, 1400.9693204464277, -76.58379527603847]
        );
        assert_eq!(
            grid.step_vector,
            [430.7692307692308, 442.10526315789474, 450.0]
        );
        assert_eq!(
            grid.rotation_xy,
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

/// Make a v1 npy file from a header dictionary and its data.
fn npy(dict: &str, data: &[u8]) -> Vec<u8> {
    let mut header = dict.as_bytes().to_vec();
    while (10 + header.len() + 1) & 63 != 0 {
        header.push(b' ');
    }
    header.push(b'\n');
    let mut out = b"\x93NUMPY\x01\x00".to_vec();
    out.extend((header.len() as u16).to_le_bytes());
    out.extend(header);
    out.extend(data);
    out
}

/// Make the npy file of the metadata: a 0-d array of UTF-32 text.
fn metadata_npy(text: &str) -> Vec<u8> {
    let data: Vec<u8> = text
        .chars()
        .flat_map(|c| (c as u32).to_le_bytes())
        .collect();
    let dict = format!(
        "{{'descr': '<U{}', 'fortran_order': False, 'shape': (), }}",
        text.chars().count()
    );
    npy(&dict, &data)
}

/// Make the npy file of `n` f64 values.
fn f64_npy(n: usize) -> Vec<u8> {
    let data: Vec<u8> = (0..n).flat_map(|i| (i as f64).to_le_bytes()).collect();
    npy(
        &format!("{{'descr': '<f8', 'fortran_order': False, 'shape': ({n},), }}"),
        &data,
    )
}

/// The metadata JSON of one field `f` with the grid `nsteps`.
fn metadata_json(version: u64, schema: &str, support: &str, nsteps: [usize; 3]) -> String {
    format!(
        r#"{{"schema": "{schema}", "version": {version}, "recipe_sha256": "{DIGEST}", "fields": {{"f": {{"support_type": "{support}", "origin": [0.0, 0.0, 0.0], "step_vector": [1.0, 1.0, 1.0], "nsteps": [{}, {}, {}], "rotation_xy": [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]}}}}}}"#,
        nsteps[0], nsteps[1], nsteps[2]
    )
}

/// Write a deflated zip file with the given entries.
fn write_zip(tag: &str, entries: &[(&str, Vec<u8>)]) -> (PathBuf, PathBuf) {
    use std::io::Write;
    let dir = temp_dir(tag);
    let path = dir.join("x.fields.npz");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (name, bytes) in entries {
        zip.start_file(*name, options).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap();
    (dir, path)
}

/// Load a zip with the metadata and `n` array values; return the reason of the error.
fn failure(tag: &str, metadata: &str, n: usize) -> String {
    let (dir, path) = write_zip(
        tag,
        &[
            ("__metadata__.npy", metadata_npy(metadata)),
            ("f.npy", f64_npy(n)),
        ],
    );
    let reason = recipe_error_reason(load_solved_fields(&path, DIGEST));
    std::fs::remove_dir_all(&dir).unwrap();
    reason
}

const SCHEMA: &str = "LoopStructural.SolvedFields";

#[test]
fn small_valid_file_loads() {
    let (dir, path) = write_zip(
        "valid",
        &[
            (
                "__metadata__.npy",
                metadata_npy(&metadata_json(1, SCHEMA, "StructuredGrid", [2, 2, 2])),
            ),
            ("f.npy", f64_npy(8)),
        ],
    );
    let fields = load_solved_fields(&path, DIGEST).unwrap();
    assert_eq!(fields.fields[0].values.len(), 8);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn wrong_version_is_an_error() {
    let reason = failure(
        "version",
        &metadata_json(3, SCHEMA, "StructuredGrid", [2, 2, 2]),
        8,
    );
    assert!(reason.contains("version"), "{reason}");
}

#[test]
fn wrong_schema_is_an_error() {
    let reason = failure(
        "schema",
        &metadata_json(1, "Other.Schema", "StructuredGrid", [2, 2, 2]),
        8,
    );
    assert!(reason.contains("not a solved-field file"), "{reason}");
}

#[test]
fn other_support_type_is_an_error() {
    let reason = failure("support", &metadata_json(1, SCHEMA, "P2", [2, 2, 2]), 8);
    assert!(reason.contains("the support of f is P2"), "{reason}");
}

#[test]
fn array_length_must_match_nsteps() {
    let reason = failure(
        "length",
        &metadata_json(1, SCHEMA, "StructuredGrid", [2, 2, 2]),
        7,
    );
    assert!(reason.contains("does not match the grid size"), "{reason}");
}

#[test]
fn malformed_metadata_header_is_an_error() {
    let (dir, path) = write_zip(
        "badmeta",
        &[("__metadata__.npy", b"\x93NUMPY\x01\x00\xff\xff".to_vec())],
    );
    let reason = recipe_error_reason(load_solved_fields(&path, DIGEST));
    assert!(reason.contains("metadata array is not valid"), "{reason}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn large_field_entry_is_an_error() {
    // The grid has 1 node, so the cap is 4104 bytes. The entry has 1 MiB of zeros.
    let (dir, path) = write_zip(
        "bigfield",
        &[
            (
                "__metadata__.npy",
                metadata_npy(&metadata_json(1, SCHEMA, "StructuredGrid", [1, 1, 1])),
            ),
            ("f.npy", vec![0u8; 1 << 20]),
        ],
    );
    let reason = recipe_error_reason(load_solved_fields(&path, DIGEST));
    assert!(reason.contains("is larger than 4104 bytes"), "{reason}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn large_metadata_entry_is_an_error() {
    let (dir, path) = write_zip("bigmeta", &[("__metadata__.npy", vec![0u8; (1 << 20) + 1])]);
    let reason = recipe_error_reason(load_solved_fields(&path, DIGEST));
    assert!(reason.contains("is larger than 1048576 bytes"), "{reason}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The size cap of the metadata entry: 1 MiB. The reader keeps it private.
const METADATA_CAP: usize = 1 << 20;

#[test]
fn metadata_entry_of_exactly_the_cap_passes_the_size_check() {
    // The entry has the npy magic and zeros, so the parse fails after the size check.
    let mut entry = b"\x93NUMPY".to_vec();
    entry.resize(METADATA_CAP, 0);
    let (dir, path) = write_zip("capmeta", &[("__metadata__.npy", entry)]);
    let reason = recipe_error_reason(load_solved_fields(&path, DIGEST));
    assert!(!reason.contains("larger than"), "{reason}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn metadata_entry_with_a_false_small_size_is_an_error() {
    // Patch the size of the entry in the central directory: 10 bytes instead of 2 MiB.
    let (dir, path) = write_zip("lie", &[("__metadata__.npy", vec![0u8; 2 * METADATA_CAP])]);
    let mut bytes = std::fs::read(&path).unwrap();
    let at = bytes
        .windows(4)
        .rposition(|w| w == b"PK\x01\x02")
        .expect("central directory entry");
    bytes[at + 24..at + 28].copy_from_slice(&10u32.to_le_bytes());
    std::fs::write(&path, bytes).unwrap();
    let reason = recipe_error_reason(load_solved_fields(&path, DIGEST));
    assert!(reason.contains("larger than"), "{reason}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn grid_above_the_node_cap_is_an_error_without_reading_the_array() {
    // The zip has no array entry: a read of it would give "cannot be read".
    let (dir, path) = write_zip(
        "bignodes",
        &[(
            "__metadata__.npy",
            metadata_npy(&metadata_json(
                1,
                SCHEMA,
                "StructuredGrid",
                [100_000, 100_000, 100_000],
            )),
        )],
    );
    let reason = recipe_error_reason(load_solved_fields(&path, DIGEST));
    assert_eq!(reason, "the grid of f is too large");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A profile with every field set.
fn saved_profile(kind: &str, shift: f64) -> SavedProfile {
    SavedProfile {
        kind: kind.to_string(),
        rotation_angle: vec![10.5 + shift, -20.25, 30.0],
        fold_frame_coordinate: vec![-1.5, 0.0 + shift, 2.5],
        params: vec![
            ("c0".to_string(), 0.1 + shift),
            ("c1".to_string(), -0.2),
            ("c2".to_string(), 0.3),
            ("w".to_string(), 1.0 / 3.0),
        ],
        evaluation_points: vec![-1.5, 0.5, 2.5],
    }
}

#[test]
fn a_fold_state_round_trips() {
    let grid = FieldGrid {
        origin: [0.0; 3],
        step_vector: [1.0; 3],
        nsteps: [2, 2, 2],
        rotation_xy: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    };
    let fields = [SolvedField {
        name: "s1".to_string(),
        support: FieldSupport::Grid(grid),
        values: (0..8).map(f64::from).collect(),
    }];
    let mut folds = BTreeMap::new();
    folds.insert(
        "s1".to_string(),
        SavedFold {
            fold_axis: Some([0.0, 1.0, 0.5]),
            invert_norm: true,
            fold_axis_rotation: Some(saved_profile("FourierSeriesFoldRotationAngleProfile", 0.0)),
            fold_limb_rotation: None,
        },
    );
    folds.insert(
        "s2__0".to_string(),
        SavedFold {
            fold_axis: None,
            invert_norm: false,
            fold_axis_rotation: None,
            fold_limb_rotation: Some(saved_profile("TrigoFoldRotationAngleProfile", 0.5)),
        },
    );
    let dir = temp_dir("fold_round_trip");
    let path = dir.join("fold.fields.npz");
    write_solved_fields(&path, DIGEST, &fields, &folds).unwrap();
    let read = load_solved_fields(&path, DIGEST).unwrap();
    assert_eq!(read.fields.len(), 1);
    assert_eq!(read.folds, folds);
    std::fs::remove_dir_all(dir).unwrap();
}

/// A trigonometric profile keeps the Python names and the Python order of its parameters in
/// a file. Python loads the values by position, so a sorted order would give wrong values.
#[test]
fn a_trigonometric_profile_keeps_the_python_order_of_its_parameters() {
    let names = [
        "origin",
        "wavelength",
        "inflectionpointangle_min",
        "inflectionpointangle_max",
    ];
    let profile = SavedProfile {
        kind: "TrigoFoldRotationAngleProfile".to_string(),
        rotation_angle: vec![10.0, 20.0],
        fold_frame_coordinate: vec![0.0, 5.0],
        params: names
            .iter()
            .zip([1.5, 2.5, -0.25, 0.75])
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
        evaluation_points: vec![0.0, 5.0],
    };
    let mut folds = BTreeMap::new();
    folds.insert(
        "s0".to_string(),
        SavedFold {
            fold_axis: Some([0.0, 1.0, 0.0]),
            invert_norm: false,
            fold_axis_rotation: None,
            fold_limb_rotation: Some(profile),
        },
    );
    let dir = temp_dir("trigo_order");
    let path = dir.join("trigo.fields.npz");
    write_solved_fields(&path, DIGEST, &[], &folds).unwrap();
    let read = load_solved_fields(&path, DIGEST).unwrap();
    let params = &read.folds["s0"].fold_limb_rotation.as_ref().unwrap().params;
    let keys: Vec<&str> = params.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(keys, names);
    assert_eq!(read.folds, folds);
    std::fs::remove_dir_all(dir).unwrap();
}
