//! Tests of the export of surfaces and block models to VTK XML files (spec 027, task T016).
//!
//! SC-012: the recipe `an_erosional_unconformity` goes to files with the library calls only.
//! SC-009: for 3 cases the files read back to the same surfaces and block model. The
//! tolerance of a coordinate is 1e-9 times the largest side of the model box.

#![cfg(feature = "recipe")]

pub mod common;
#[allow(dead_code)]
#[path = "../../loop_io_core/tests/common/read.rs"]
mod read;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use loop_io_core::vtk::write_object;
use loop_io_core::{
    Association, BlockModel, DataArray, ModelObject, Surface, Values, WriteWarning,
};
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::surfaces::BlockModelRequest;

/// The folder of the golden cases.
fn case_recipe(case: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/model_golden/cases")
        .join(case)
        .join("recipe.yaml")
}

/// Load the version 3 recipe of a case and do the first update.
fn built(case: &str) -> Model {
    let recipe = common::v3::v3_recipe(&case_recipe(case));
    let opts = LoadOptions {
        solved_fields: false,
        ..LoadOptions::default()
    };
    let mut model = Model::from_recipe_file(
        &recipe,
        Arc::new(loop_interpolation_core::StandardFactory),
        opts,
    )
    .expect("load");
    model.update().expect("update");
    model
}

/// All surfaces of the model and its block model.
fn objects(model: &Model) -> (Vec<Surface>, BlockModel) {
    let mut surfaces = model
        .stratigraphic_surfaces(None, false, None)
        .expect("stratigraphic surfaces")
        .surfaces;
    surfaces.extend(model.fault_surfaces(None, None).expect("faults").surfaces);
    let block = model
        .block_model(&BlockModelRequest::default())
        .expect("block model")
        .block_model;
    (surfaces, block)
}

/// A folder in the target folder of the tests, empty at the start.
fn temp_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("export_{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("make the folder");
    dir
}

/// Write one object. The write must give exactly 1 warning.
fn write(object: &ModelObject, path: &Path) -> (PathBuf, WriteWarning) {
    let (path, warning) = write_object(object, path).expect("write");
    (path, warning.expect("a write gives 1 warning"))
}

/// The largest side of the model box.
fn largest_side(model: &Model) -> f64 {
    let bbox = &model.recipe().model.bounding_box;
    (0..3)
        .map(|a| bbox.maximum[a] - bbox.origin[a])
        .fold(0.0, f64::max)
}

/// The arrays that a file holds: not an object array and not text.
fn written(data: &[DataArray]) -> Vec<&DataArray> {
    data.iter()
        .filter(|a| a.association != Association::Object && !matches!(a.values, Values::Text(_)))
        .collect()
}

/// Check that read arrays equal the arrays that were written, within `tol`.
fn assert_arrays(label: &str, wrote: &[DataArray], read: &[DataArray], tol: f64) {
    let wrote = written(wrote);
    assert_eq!(wrote.len(), read.len(), "{label}: array count");
    for (a, b) in wrote.iter().zip(read) {
        assert_eq!(a.name, b.name, "{label}");
        assert_eq!(a.association, b.association, "{label}: {}", a.name);
        assert_eq!(a.components, b.components, "{label}: {}", a.name);
        match (&a.values, &b.values) {
            (Values::Float(x), Values::Float(y)) => {
                assert_eq!(x.len(), y.len(), "{label}: {}", a.name);
                for (p, q) in x.iter().zip(y) {
                    assert!(
                        (p.is_nan() && q.is_nan()) || (p - q).abs() <= tol,
                        "{label}: {} differs: {p} against {q}",
                        a.name
                    );
                }
            }
            (x, y) => assert_eq!(x, y, "{label}: {}", a.name),
        }
    }
}

/// The names in a warning must include the object name and the given parts.
fn assert_warning(warning: &WriteWarning, parts: &[&str]) {
    assert!(
        warning.left_out.iter().any(|p| p == "object name"),
        "{warning}"
    );
    for part in parts {
        assert!(warning.left_out.iter().any(|p| p == part), "{warning}");
    }
}

#[test]
fn sc012_an_erosional_unconformity_writes_files_with_library_calls() {
    let model = built("an_erosional_unconformity");
    let (surfaces, block) = objects(&model);
    assert!(!surfaces.is_empty(), "the case has surfaces");
    let dir = temp_dir("sc012");
    for (i, surface) in surfaces.into_iter().enumerate() {
        let (path, _) = write(&ModelObject::Surface(surface), &dir.join(format!("s{i}")));
        assert_eq!(path.extension().and_then(|e| e.to_str()), Some("vtp"));
        assert!(std::fs::metadata(&path).expect("file exists").len() > 0);
    }
    let (path, _) = write(&ModelObject::BlockModel(block), &dir.join("block_model"));
    assert_eq!(path.extension().and_then(|e| e.to_str()), Some("vti"));
    assert!(std::fs::metadata(&path).expect("file exists").len() > 0);
}

fn round_trip(case: &str) {
    let model = built(case);
    let tol = 1e-9 * largest_side(&model);
    let (surfaces, block) = objects(&model);
    assert!(!surfaces.is_empty(), "{case}: the case has surfaces");
    let dir = temp_dir(&format!("sc009_{case}"));
    for (i, surface) in surfaces.iter().enumerate() {
        let (path, warning) = write(
            &ModelObject::Surface(surface.clone()),
            &dir.join(format!("s{i}")),
        );
        // A fault surface has no colour array, so only a unit surface names `colour`.
        let has_colour = surface.data.iter().any(|a| a.name == loop_io_core::COLOUR);
        assert_warning(&warning, if has_colour { &["colour"] } else { &[] });
        let read = read::read_vtp(&std::fs::read_to_string(&path).expect("read"));
        let label = format!("{case} surface {}", surface.name);
        assert_eq!(read.vertices.len(), surface.vertices.len(), "{label}");
        for (a, b) in surface.vertices.iter().zip(&read.vertices) {
            for k in 0..3 {
                assert!((a[k] - b[k]).abs() <= tol, "{label}: vertex");
            }
        }
        assert_eq!(read.triangles, surface.triangles, "{label}: triangles");
        assert_arrays(&label, &surface.data, &read.arrays, tol);
    }
    let (path, warning) = write(&ModelObject::BlockModel(block.clone()), &dir.join("block"));
    assert_warning(&warning, &["value map"]);
    let read = read::read_vti(&std::fs::read_to_string(&path).expect("read"));
    let label = format!("{case} block model");
    let [nx, ny, nz] = block.cells.map(|c| c as i64);
    assert_eq!(read.extent, [0, nx, 0, ny, 0, nz], "{label}: extent");
    assert_eq!(read.piece_extent, read.extent, "{label}: piece extent");
    for k in 0..3 {
        assert!(
            (read.origin[k] - block.origin[k]).abs() <= tol,
            "{label}: origin"
        );
        assert!(
            (read.spacing[k] - block.cell_sizes[k]).abs() <= tol,
            "{label}: spacing"
        );
    }
    assert_arrays(&label, &block.data, &read.arrays, tol);
}

#[test]
fn sc009_an_flat_layers_reads_back() {
    round_trip("an_flat_layers");
}

#[test]
fn sc009_an_fault_throw_reads_back() {
    round_trip("an_fault_throw");
}

#[test]
fn sc009_an_erosional_unconformity_reads_back() {
    round_trip("an_erosional_unconformity");
}
