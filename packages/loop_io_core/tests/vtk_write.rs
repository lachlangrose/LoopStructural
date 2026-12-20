//! Tests of the VTK XML writer, with a test-only reader (FR-019, SC-014).

#[path = "common/read.rs"]
mod read;

use loop_io_core::{
    Association, BlockModel, COLOUR, DataArray, Frame, ModelObject, NORMALS, Surface, UNIT_ID,
    ValueMapEntry, Values, WriteWarning, write_object, write_vti, write_vtp,
};
use read::{read_vti, read_vtp, same_values};

fn array(name: &str, association: Association, components: usize, values: Values) -> DataArray {
    DataArray {
        name: name.into(),
        association,
        components,
        values,
        value_map: None,
    }
}

/// A square of 4 vertices and 2 triangles.
fn surface() -> Surface {
    Surface {
        name: "top".into(),
        vertices: vec![
            [0.0, 0.0, 0.1 + 0.2],
            [1.0 / 3.0, 0.0, 1e-300],
            [1.0, 1.5e10, -0.0],
            [0.0, 1.0, 123456.789012345],
        ],
        triangles: vec![[0, 1, 2], [0, 2, 3]],
        data: vec![
            array(
                NORMALS,
                Association::Vertex,
                3,
                Values::Float(vec![
                    0.0, 0.0, 1.0, 0.0, 0.6, 0.8, 0.6, 0.0, 0.8, 0.0, 0.0, -1.0,
                ]),
            ),
            array(
                "value",
                Association::Vertex,
                1,
                Values::Float(vec![0.25, 1.0 / 7.0, -3.5, 1e-9]),
            ),
            array("unit", Association::Cell, 1, Values::Integer(vec![4, -7])),
        ],
    }
}

/// A block model of 3 x 2 x 2 cells.
fn block() -> BlockModel {
    BlockModel {
        name: "block".into(),
        origin: [10.0, -20.5, 0.25],
        cell_sizes: [2.0, 0.5, 1.0 / 3.0],
        cells: [3, 2, 2],
        frame: None,
        data: vec![
            array(
                UNIT_ID,
                Association::Cell,
                1,
                Values::Integer((0..12).map(|i| i % 4 - 1).collect()),
            ),
            array(
                "value",
                Association::Cell,
                1,
                Values::Float((0..12).map(|i| f64::from(i) * 0.1).collect()),
            ),
        ],
    }
}

fn write_surface(s: &Surface) -> (String, Option<WriteWarning>) {
    let mut out = Vec::new();
    let warning = write_vtp(s, &mut out).expect("the surface does not write");
    (
        String::from_utf8(out).expect("the file is not UTF-8"),
        warning,
    )
}

fn write_block(b: &BlockModel) -> (String, Option<WriteWarning>) {
    let mut out = Vec::new();
    let warning = write_vti(b, &mut out).expect("the block model does not write");
    (
        String::from_utf8(out).expect("the file is not UTF-8"),
        warning,
    )
}

fn left_out(warning: Option<WriteWarning>) -> Vec<String> {
    warning.expect("no warning").left_out
}

#[test]
fn surface_round_trip() {
    let s = surface();
    let (xml, _) = write_surface(&s);
    let read = read_vtp(&xml);
    assert_eq!(read.vertices, s.vertices);
    assert_eq!(read.triangles, s.triangles);
    assert_eq!(read.point_count, 4);
    assert_eq!(read.cell_count, 2);
    assert_eq!(read.normals_name.as_deref(), Some(NORMALS));
    assert_eq!(read.arrays.len(), s.data.len());
    for (got, want) in read.arrays.iter().zip(&s.data) {
        assert_eq!(got.name, want.name);
        assert_eq!(got.association, want.association);
        assert_eq!(got.components, want.components);
        assert!(same_values(&got.values, &want.values), "{}", want.name);
    }
}

#[test]
fn negative_zero_and_exact_digits_survive() {
    let (xml, _) = write_surface(&surface());
    let read = read_vtp(&xml);
    assert!(read.vertices[2][2].is_sign_negative());
    assert_eq!(read.vertices[0][2].to_bits(), (0.1f64 + 0.2).to_bits());
    assert_eq!(read.vertices[1][0].to_bits(), (1.0f64 / 3.0).to_bits());
}

#[test]
fn nan_stays_nan() {
    let mut s = surface();
    s.vertices[1][1] = f64::NAN;
    s.data[1].values = Values::Float(vec![f64::NAN, 1.0, f64::NAN, 2.0]);
    let (xml, _) = write_surface(&s);
    let read = read_vtp(&xml);
    assert!(read.vertices[1][1].is_nan());
    let Values::Float(v) = &read.arrays[1].values else {
        panic!("the array is not float")
    };
    assert!(v[0].is_nan() && v[2].is_nan());
    assert_eq!((v[1], v[3]), (1.0, 2.0));
}

#[test]
fn the_same_write_gives_the_same_bytes() {
    assert_eq!(write_surface(&surface()).0, write_surface(&surface()).0);
    assert_eq!(write_block(&block()).0, write_block(&block()).0);
}

#[test]
fn array_names_are_escaped() {
    let mut s = surface();
    s.data[1].name = "a<b>&\"c\"".into();
    let (xml, _) = write_surface(&s);
    assert!(!xml.contains("a<b>"));
    assert_eq!(read_vtp(&xml).arrays[1].name, "a<b>&\"c\"");
}

#[test]
fn block_model_round_trip() {
    let b = block();
    let (xml, _) = write_block(&b);
    let read = read_vti(&xml);
    assert_eq!(read.extent, [0, 3, 0, 2, 0, 2]);
    assert_eq!(read.piece_extent, read.extent);
    assert_eq!(read.origin, b.origin);
    assert_eq!(read.spacing, b.cell_sizes);
    assert_eq!(read.arrays.len(), 2);
    for (got, want) in read.arrays.iter().zip(&b.data) {
        assert_eq!(got.name, want.name);
        assert_eq!(got.association, Association::Cell);
        assert_eq!(got.components, 1);
        // The values keep the order of the block model: x fastest.
        assert!(same_values(&got.values, &want.values), "{}", want.name);
    }
}

#[test]
fn block_model_values_are_x_fastest() {
    let mut b = block();
    b.data = vec![array(
        "index",
        Association::Cell,
        1,
        Values::Integer((0..12).collect()),
    )];
    let (xml, _) = write_block(&b);
    let read = read_vti(&xml);
    assert_eq!(read.arrays[0].values, Values::Integer((0..12).collect()));
}

#[test]
fn a_plain_surface_leaves_out_only_the_object_name() {
    let (_, warning) = write_surface(&surface());
    let warning = warning.expect("no warning");
    assert_eq!(warning.object, "top");
    assert_eq!(warning.left_out, vec!["object name".to_string()]);
    assert_eq!(
        warning.to_string(),
        "top: the VTK XML file does not hold object name; they are left out"
    );
}

#[test]
fn the_warning_names_the_value_map() {
    let mut b = block();
    b.data[0].value_map = Some(vec![ValueMapEntry {
        id: 1,
        name: "granite".into(),
        colour: [1, 2, 3, 255],
    }]);
    let (xml, warning) = write_block(&b);
    assert_eq!(left_out(warning), ["value map", "object name"]);
    assert!(!xml.contains("granite"));
    // The ids are still written.
    let read = read_vti(&xml);
    assert_eq!(read.arrays[0].values, b.data[0].values);
}

#[test]
fn the_warning_names_colour_and_text_arrays_in_order() {
    let mut s = surface();
    s.data[2].value_map = Some(vec![]);
    s.data.push(array(
        COLOUR,
        Association::Object,
        4,
        Values::Integer(vec![10, 20, 30, 255]),
    ));
    s.data.push(array(
        "label",
        Association::Cell,
        1,
        Values::Text(vec!["a".into(), "b".into()]),
    ));
    let (xml, warning) = write_surface(&s);
    assert_eq!(
        left_out(warning),
        ["value map", "colour", "text arrays", "object name"]
    );
    let read = read_vtp(&xml);
    let names: Vec<&str> = read.arrays.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, [NORMALS, "value", "unit"]);
}

#[test]
fn the_warning_names_the_frame() {
    let mut b = block();
    b.frame = Some(Frame {
        origin: [1.0, 2.0, 3.0],
        rotation: [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
    });
    let (_, warning) = write_block(&b);
    assert_eq!(left_out(warning), ["object name", "frame"]);
    let (_, warning) = write_block(&block());
    assert_eq!(left_out(warning), ["object name"]);
}

#[test]
fn a_bad_surface_is_an_error_and_writes_nothing() {
    let mut s = surface();
    s.name = "broken".into();
    s.triangles.push([0, 1, 9]);
    let mut out = Vec::new();
    let error = write_vtp(&s, &mut out).expect_err("a bad surface wrote");
    assert!(error.to_string().contains("broken"), "{error}");
    assert!(out.is_empty());
}

#[test]
fn a_bad_block_model_is_an_error_and_writes_nothing() {
    let mut b = block();
    b.name = "broken".into();
    b.data[1].values = Values::Float(vec![0.0; 11]);
    let mut out = Vec::new();
    let error = write_vti(&b, &mut out).expect_err("a bad block model wrote");
    assert!(error.to_string().contains("broken"), "{error}");
    assert!(out.is_empty());
}

fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("vtk_write_{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("no temporary directory");
    dir
}

#[test]
fn write_object_adds_the_suffix() {
    let dir = temp_dir("suffix");
    let (path, warning) =
        write_object(&ModelObject::Surface(surface()), &dir.join("top")).expect("surface");
    assert_eq!(path, dir.join("top.vtp"));
    assert!(warning.is_some());
    let read = read_vtp(&std::fs::read_to_string(&path).unwrap());
    assert_eq!(read.triangles.len(), 2);

    let (path, _) =
        write_object(&ModelObject::BlockModel(block()), &dir.join("block")).expect("block");
    assert_eq!(path, dir.join("block.vti"));
    assert_eq!(
        read_vti(&std::fs::read_to_string(&path).unwrap()).extent[1],
        3
    );

    // A path with the right suffix stays as it is.
    let (path, _) =
        write_object(&ModelObject::Surface(surface()), &dir.join("again.vtp")).expect("again");
    assert_eq!(path, dir.join("again.vtp"));

    // A path with another suffix gets the right one.
    let (path, _) =
        write_object(&ModelObject::BlockModel(block()), &dir.join("other.txt")).expect("other");
    assert_eq!(path.extension().and_then(|e| e.to_str()), Some("vti"));
    assert!(path.is_file());
}

#[test]
fn write_object_keeps_the_file_out_for_a_bad_object() {
    let dir = temp_dir("bad");
    let mut s = surface();
    s.triangles.push([0, 1, 9]);
    let result = write_object(&ModelObject::Surface(s), &dir.join("bad"));
    assert!(result.is_err());
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
}

/// SC-014: the package has no dependency.
#[test]
fn the_package_has_no_dependency() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let text = std::fs::read_to_string(path).expect("Cargo.toml is not readable");
    let mut in_dependencies = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_dependencies = line == "[dependencies]";
        } else if in_dependencies && !line.is_empty() && !line.starts_with('#') {
            panic!("a dependency is listed: {line}");
        }
    }
}

#[test]
fn write_object_keeps_a_dot_in_the_name() {
    let dir = temp_dir("dot");
    let (path, _) =
        write_object(&ModelObject::Surface(surface()), &dir.join("a_0.25")).expect("surface");
    assert_eq!(path, dir.join("a_0.25.vtp"));
    assert!(path.is_file());
}
