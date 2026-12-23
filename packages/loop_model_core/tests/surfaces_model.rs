//! Tests of the surface and block model requests on `Model` (spec 027, task T011).
//!
//! The box is 0..1000 on each axis. The recipes use `nsteps` = [20, 20, 10]. So the default
//! surface grid has 20 x 20 x 10 nodes and the default block model has 19 x 19 x 9 cells.
//! Each test states its expected result. No test solves again after `update`.
//!
//! Tolerances (SC-011):
//! - A fitted flat layer or plane: 1.0 model unit (1e-3 of the box size, as in spec 008).
//! - A fitted fault plane: 5.0 model units (the fault frame is not an exact plane).
//! - A value of an external feature (exact z): 1e-9.

#![cfg(feature = "recipe")]

pub mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use common::recipe_text_raw;
use loop_common_core::error::CoreError;
use loop_common_core::factory::{MethodFactory, SupportSpec};
use loop_common_core::interpolator::Interpolator;
use loop_interpolation_core::StandardFactory;
use loop_io_core::{
    Association, COLOUR, DISPLACEMENT, DataArray, FEATURE, Frame, NORMALS, Surface, UNIT, UNIT_ID,
    VALUE, ValueMapEntry, Values,
};
use loop_model_core::api::{FeatureCallback, LoadOptions, Model};
use loop_model_core::error::ModelError;
use loop_model_core::surfaces::{BlockModelRequest, Isovalues, SkipReason, Skipped, SurfaceResult};
use loop_model_core::{CellValue, DataTarget, Edit, RowEdit};
use serde_json::{Value, json};

/// The throw of each fault of this file.
const THROW: f64 = 100.0;

/// The cell sizes of the default block model: the box 1000 long, 19 x 19 x 9 cells.
const DEFAULT_CELLS: [usize; 3] = [19, 19, 9];

/// The grey of a unit with no colour (plan OP4).
const GREY: [u8; 4] = [128, 128, 128, 255];

// ---- the engine ----

fn options() -> LoadOptions {
    LoadOptions {
        solved_fields: false,
        threads: 1,
    }
}

/// Make an engine with the real methods and no job source. Each declared fault with no
/// history event gets an event that acts on no group.
fn engine(text: &str) -> Model {
    let text = common::with_fault_events(text);
    Model::from_recipe_str(&text, true, None, Arc::new(StandardFactory), options()).expect("engine")
}

/// Make an engine and do the first update.
fn built(text: &str) -> Model {
    let mut engine = engine(text);
    engine.update().expect("first update");
    engine
}

/// A method factory that counts the methods that it makes (SC-010).
struct CountingFactory {
    calls: Arc<AtomicUsize>,
}

impl MethodFactory for CountingFactory {
    fn create(
        &self,
        method: &str,
        support: &SupportSpec,
    ) -> Result<Box<dyn Interpolator>, CoreError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        StandardFactory.create(method, support)
    }
}

/// Make an engine with a counting factory and do the first update.
fn counted(text: &str) -> (Model, Arc<AtomicUsize>) {
    let calls = Arc::new(AtomicUsize::new(0));
    let factory = CountingFactory {
        calls: calls.clone(),
    };
    let text = common::with_fault_events(text);
    let mut engine =
        Model::from_recipe_str(&text, true, None, Arc::new(factory), options()).expect("engine");
    engine.update().expect("first update");
    (engine, calls)
}

/// The callback of the external features of this file. The feature "py" has the value z.
/// The feature "nan" has no finite value. It counts its calls.
struct Fields {
    calls: AtomicUsize,
}

impl FeatureCallback for Fields {
    fn evaluate(&self, feature: &str, points: &[f64]) -> Result<Vec<f64>, String> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        match feature {
            "py" => Ok(points.chunks(3).map(|p| p[2]).collect()),
            "nan" => Ok(vec![f64::NAN; points.len() / 3]),
            other => Err(format!("unknown external feature {other}")),
        }
    }
}

/// Make an engine with the external features "py" and "nan" (no dependency) and their
/// callback. Do the first update.
fn with_externals(text: &str) -> (Model, Arc<Fields>) {
    let mut engine = engine(text);
    let fields = Arc::new(Fields {
        calls: AtomicUsize::new(0),
    });
    engine.add_external_feature("py", &[]).expect("py");
    engine.add_external_feature("nan", &[]).expect("nan");
    engine.set_callback(fields.clone());
    engine.update().expect("first update");
    (engine, fields)
}

// ---- the recipes ----

/// The recipe text of `features` with the box nsteps [20, 20, 10], the history `events` and
/// the rows of the table of the model (the rows have 9 columns).
fn recipe(features: &[String], events: Vec<Value>, rows: Vec<Value>) -> String {
    let mut root: Value = serde_json::from_str(&recipe_text_raw(features)).expect("recipe text");
    root["model"]["bounding_box"]["nsteps"] = json!([20, 20, 10]);
    root["model"]["frame_model"] = json!("scalar");
    root["model"]["history"] = Value::Array(events);
    if !rows.is_empty() {
        root["model"]["data_source"] = json!({"kind": "inline", "dataframe": {
            "columns": ["unit", "kind", "X", "Y", "Z", "val", "vx", "vy", "vz"],
            "data": rows,
        }});
    }
    root.to_string()
}

/// The JSON text of a foliation with flat layers: the value is `z - level`.
fn flat_foliation(name: &str, level: f64) -> String {
    let mut rows = Vec::new();
    for x in [100.0, 500.0, 900.0] {
        for y in [100.0, 500.0, 900.0] {
            for z in [200.0, 500.0, 800.0] {
                rows.push(json!([x, y, z, z - level, null, null, null]));
                rows.push(json!([x, y, z, null, 0, 0, 1]));
            }
        }
    }
    json!({
        "kind": "foliation",
        "name": name,
        "settings": {"nelements": 1000, "interpolatortype": "FDI"},
        "data_source": {"kind": "inline", "dataframe": {
            "columns": ["X", "Y", "Z", "val", "vx", "vy", "vz"],
            "data": rows,
        }},
    })
    .to_string()
}

/// The JSON text of a foliation that a group can use as its function: it has no data.
fn declared(name: &str) -> String {
    json!({"kind": "foliation", "name": name, "settings": {"nelements": 1000}}).to_string()
}

/// The same, with a `frame` block: the feature is blocked. (A `regions` entry is not a
/// reason since spec 026.)
fn declared_blocked(name: &str) -> String {
    json!({
        "kind": "foliation",
        "name": name,
        "settings": {"nelements": 1000},
        "frame": {},
    })
    .to_string()
}

/// A unit event. `keys` is a JSON object with more keys.
fn unit(name: &str, id: i64, keys: Value) -> Value {
    let mut event = json!({"kind": "unit", "name": name, "id": id});
    for (key, item) in keys.as_object().expect("keys") {
        event[key] = item.clone();
    }
    event
}

/// The event of a fault that acts on no group.
fn fault_event(name: &str) -> Value {
    json!({"kind": "fault", "feature": name, "acts_on": []})
}

/// The event of an erosional unconformity.
fn erode() -> Value {
    json!({"kind": "unconformity", "name": "unc", "type": "erode"})
}

/// The rows of the table of the model for a flat unit: the value is `z`, the normal points up.
fn flat_rows(unit: &str) -> Vec<Value> {
    let mut rows = Vec::new();
    for x in [100.0, 500.0, 900.0] {
        for y in [100.0, 500.0, 900.0] {
            for z in [200.0, 500.0, 800.0] {
                rows.push(json!([unit, "value", x, y, z, z, null, null, null]));
                rows.push(json!([unit, "orientation", x, y, z, null, 0, 0, 1]));
            }
        }
    }
    rows
}

/// The rows of a unit with the value `x`: the layers are the planes x = constant.
fn x_rows(unit: &str) -> Vec<Value> {
    let mut rows = Vec::new();
    for x in [100.0, 500.0, 900.0] {
        for y in [100.0, 500.0, 900.0] {
            for z in [200.0, 500.0, 800.0] {
                rows.push(json!([unit, "value", x, y, z, x, null, null, null]));
                rows.push(json!([unit, "orientation", x, y, z, null, 1, 0, 0]));
            }
        }
    }
    rows
}

/// The JSON text of a fault on a plane through `center`. The side of the positive normal
/// moves by `THROW` along `slip`. `axes` are the major, intermediate and minor axis of the
/// fault ellipsoid. `extra` is a JSON object with more keys of the entry.
fn fault_entry(
    name: &str,
    center: [f64; 3],
    normal: [f64; 3],
    slip: [f64; 3],
    axes: [f64; 3],
    extra: Value,
) -> String {
    let across = [
        normal[1] * slip[2] - normal[2] * slip[1],
        normal[2] * slip[0] - normal[0] * slip[2],
        normal[0] * slip[1] - normal[1] * slip[0],
    ];
    let mut rows = Vec::new();
    for s in [-300.0, 0.0, 300.0] {
        for u in [-300.0, 0.0, 300.0] {
            let p: [f64; 3] = std::array::from_fn(|k| center[k] + s * slip[k] + u * across[k]);
            rows.push(json!([p[0], p[1], p[2], 0.0, null, null, null, 0.0]));
        }
    }
    rows.push(json!([
        center[0], center[1], center[2], null, normal[0], normal[1], normal[2], 0.0
    ]));
    let mut entry = json!({
        "kind": "fault",
        "name": name,
        "displacement": THROW,
        "steps": 10,
        "profile": {
            "type": "displacement",
            "scale": 1.0,
            "gx": {
                "type": "composite",
                "negative": {"type": "zeros"},
                "positive": {"type": "ones"},
            },
            "gy": {"type": "ones"},
            "gz": {"type": "ones"},
        },
        "settings": {
            "fault_buffer": 0.2,
            "fault_center": center,
            "fault_dip": 90,
            "fault_dip_anisotropy": 0.0,
            "fault_trace_anisotropy": 0.0,
            "fault_normal_vector": normal,
            "fault_slip_vector": slip,
            "force_mesh_geometry": false,
            "intermediate_axis": axes[1],
            "major_axis": axes[0],
            "minor_axis": axes[2],
            "interpolatortype": "FDI",
            "points": false,
            "nelements": 1000,
        },
        "data_source": {"kind": "inline", "dataframe": {
            "columns": ["X", "Y", "Z", "val", "vx", "vy", "vz", "coord"],
            "data": rows,
        }},
    });
    for (key, item) in extra.as_object().expect("extra") {
        entry[key] = item.clone();
    }
    entry.to_string()
}

/// The fault "f" on the plane x = 500 with the large axes of the default fault.
fn fault_f() -> String {
    fault_entry(
        "f",
        [500.0, 500.0, 500.0],
        [1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        [2000.0, 2000.0, 1000.0],
        json!({}),
    )
}

/// The layers model. The group "A" (function "A", base value 200) has the unit "lower"
/// (id 1, thickness `thickness`, colour [0.2, 0.4, 0.6]) and the unit "upper" (id 2, colour
/// "#ff8000"). The field of "A" is z. So the boundaries of "A" are 200, 200 + thickness and
/// NaN. The model has the flat foliation "clean" (value z) and the fault "f".
fn layers_with(thickness: f64) -> String {
    let events = vec![
        fault_event("f"),
        unit(
            "lower",
            1,
            json!({
                "thickness": thickness,
                "colour": [0.2, 0.4, 0.6],
                "group": {"feature": "A", "base_value": 200.0},
            }),
        ),
        unit("upper", 2, json!({"colour": "#ff8000"})),
    ];
    recipe(
        &[declared("A"), flat_foliation("clean", 0.0), fault_f()],
        events,
        flat_rows("lower"),
    )
}

/// The layers model with the thickness 300: the boundaries of "A" are 200, 500 and NaN.
fn layers() -> String {
    layers_with(300.0)
}

/// The unconformity model. The old group (function "old", base value 100) has the units "l1"
/// (thickness 200) and "l2". The boundaries of "old" are 100, 300 and NaN. The erode cuts
/// the group at the plane x = 500. The cover group (function "base", base value 500) has the
/// unit "cover" and the field x. "old" has values where x <= 500 only.
fn unconformity_model() -> String {
    let events = vec![
        unit(
            "l1",
            1,
            json!({"thickness": 200.0, "group": {"feature": "old", "base_value": 100.0}}),
        ),
        unit("l2", 2, json!({})),
        erode(),
        unit(
            "cover",
            3,
            json!({"group": {"feature": "base", "base_value": 500.0}}),
        ),
    ];
    let mut rows = flat_rows("l1");
    rows.extend(x_rows("cover"));
    recipe(&[declared("old"), declared("base")], events, rows)
}

/// Two faults with no link: "a" on the plane x = 500 and "c" on the plane y = 500. The axes
/// are small, so the support of each frame is smaller than the box.
fn two_faults() -> String {
    let axes = [600.0, 600.0, 300.0];
    let a = fault_entry(
        "a",
        [500.0, 500.0, 500.0],
        [1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        axes,
        json!({}),
    );
    let c = fault_entry(
        "c",
        [500.0, 500.0, 500.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
        axes,
        json!({}),
    );
    recipe(&[a, c], vec![fault_event("a"), fault_event("c")], vec![])
}

/// The level of the cut of the fault "f" by the group "S".
const CUT_LEVEL: f64 = 650.0;

/// The fault "f" with an erode after it. The group "S" (value z, base value `CUT_LEVEL`)
/// cuts "f": "f" has values where S <= `CUT_LEVEL` (z <= 650) only.
fn cut_fault_model() -> String {
    let events = vec![
        fault_event("f"),
        erode(),
        unit(
            "s1",
            1,
            json!({"thickness": 1000.0, "group": {
                "name": "S", "mode": "values", "base_value": CUT_LEVEL,
                "settings": {"nelements": 1000, "interpolatortype": "FDI"},
            }}),
        ),
    ];
    recipe(&[fault_f()], events, flat_rows("s1"))
}

/// A model with 2 independent foliations and no group.
fn two_foliations() -> String {
    recipe(
        &[flat_foliation("a", 0.0), flat_foliation("b", 500.0)],
        vec![],
        vec![],
    )
}

/// A model with a blocked group function: "A" has a `frame` block, so it is blocked.
fn blocked_group_model() -> String {
    let events = vec![
        unit(
            "lower",
            1,
            json!({"thickness": 300.0, "group": {"feature": "A", "base_value": 200.0}}),
        ),
        unit("upper", 2, json!({})),
    ];
    recipe(
        &[declared_blocked("A"), flat_foliation("clean", 0.0)],
        events,
        flat_rows("lower"),
    )
}

/// A model with blocked faults and a blocked foliation. The fault "g" is a splay of "f" and
/// has a region, so "g" is blocked; "f" is blocked because its splay is blocked; the
/// foliation "faulted" (it lists "f") is blocked. The foliation "clean" is built.
fn blocked_faults_model() -> String {
    let axes = [2000.0, 2000.0, 1000.0];
    let f = fault_entry(
        "f",
        [500.0, 500.0, 500.0],
        [1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        axes,
        json!({"splays": ["g"]}),
    );
    let g = fault_entry(
        "g",
        [500.0, 500.0, 500.0],
        [1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        axes,
        json!({"regions": [{"kind": "positive", "feature": "clean"}]}),
    );
    let mut faulted: Value = serde_json::from_str(&flat_foliation("faulted", 0.0)).expect("entry");
    faulted["faults"] = json!(["f"]);
    recipe(
        &[f, g, faulted.to_string(), flat_foliation("clean", 0.0)],
        vec![fault_event("f"), fault_event("g")],
        vec![],
    )
}

// ---- helpers for the results ----

fn texts(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

/// The names of the surfaces of a result, in order.
fn names(result: &SurfaceResult) -> Vec<String> {
    result.surfaces.iter().map(|s| s.name.clone()).collect()
}

/// Find an array of an object by its name.
fn array<'a>(arrays: &'a [DataArray], name: &str) -> &'a DataArray {
    arrays
        .iter()
        .find(|a| a.name == name)
        .unwrap_or_else(|| panic!("no array {name}"))
}

fn floats(array: &DataArray) -> &[f64] {
    match &array.values {
        Values::Float(v) => v,
        other => panic!("float values expected, found {other:?}"),
    }
}

fn integers(array: &DataArray) -> &[i64] {
    match &array.values {
        Values::Integer(v) => v,
        other => panic!("integer values expected, found {other:?}"),
    }
}

fn strings(array: &DataArray) -> &[String] {
    match &array.values {
        Values::Text(v) => v,
        other => panic!("text values expected, found {other:?}"),
    }
}

/// Check the object arrays of a surface of a feature: the name of the feature, the value, and
/// (with `unit`) the unit name and the colour. Check the normals.
fn assert_arrays(s: &Surface, feature: &str, value: f64, unit: Option<(&str, [i64; 4])>) {
    let n = s.vertices.len();
    let feature_array = array(&s.data, FEATURE);
    assert_eq!(feature_array.association, Association::Object);
    assert_eq!(strings(feature_array), [feature.to_string()], "{}", s.name);
    let value_array = array(&s.data, VALUE);
    assert_eq!(value_array.association, Association::Object);
    assert_eq!(value_array.components, 1);
    let found = floats(value_array);
    assert_eq!(found.len(), 1, "{}", s.name);
    assert!((found[0] - value).abs() < 1e-9, "{}: {found:?}", s.name);
    match unit {
        Some((name, colour)) => {
            assert_eq!(strings(array(&s.data, UNIT)), [name.to_string()]);
            let c = array(&s.data, COLOUR);
            assert_eq!(c.association, Association::Object);
            assert_eq!(c.components, 4);
            assert_eq!(integers(c), colour);
        }
        None => {
            assert!(s.data.iter().all(|a| a.name != UNIT && a.name != COLOUR));
        }
    }
    let normals = array(&s.data, NORMALS);
    assert_eq!(normals.association, Association::Vertex);
    assert_eq!(normals.components, 3);
    let v = floats(normals);
    assert_eq!(v.len(), 3 * n, "{}", s.name);
    for k in 0..n {
        let (x, y, z) = (v[3 * k], v[3 * k + 1], v[3 * k + 2]);
        let length = (x * x + y * y + z * z).sqrt();
        assert!(
            (length - 1.0).abs() < 1e-6,
            "{}: normal {k} has length {length}",
            s.name
        );
    }
}

/// Check that all vertices of a surface have the height `z` within `tolerance`.
fn assert_height(s: &Surface, z: f64, tolerance: f64) {
    assert!(!s.vertices.is_empty(), "{} has no vertex", s.name);
    for (k, v) in s.vertices.iter().enumerate() {
        assert!(
            (v[2] - z).abs() <= tolerance,
            "{}: vertex {k} is at z = {}, expected {z}",
            s.name,
            v[2]
        );
    }
}

/// Check that all vertices of a surface have x within `tolerance` of `x`.
fn assert_height_x(s: &Surface, x: f64, tolerance: f64) {
    for v in &s.vertices {
        assert!((v[0] - x).abs() <= tolerance, "{}: vertex {v:?}", s.name);
    }
}

/// Check that no 2 vertices of a surface are at the same place (distance below 1e-9).
fn assert_no_duplicate(s: &Surface) {
    for i in 0..s.vertices.len() {
        for j in 0..i {
            let d: f64 = (0..3)
                .map(|k| (s.vertices[i][k] - s.vertices[j][k]).powi(2))
                .sum();
            assert!(
                d.sqrt() > 1e-9,
                "{}: vertices {j} and {i} are equal",
                s.name
            );
        }
    }
}

/// Check the lengths of the arrays and the indices of all surfaces of a result.
fn assert_valid(result: &SurfaceResult) {
    for s in &result.surfaces {
        s.check().unwrap_or_else(|e| panic!("{}: {e}", s.name));
    }
}

/// A surface request with nothing skipped and nothing stale.
fn assert_clean(result: &SurfaceResult) {
    assert_eq!(result.skipped, vec![], "skipped");
    assert_eq!(result.stale, Vec::<String>::new(), "stale");
}

/// The cell centres of a box 0..1000 with `cells` cells, x fastest, as 3n values (plan D4).
/// The size of a cell is the box length divided by the cell count.
fn centres(cells: [usize; 3]) -> Vec<f64> {
    let size: [f64; 3] = std::array::from_fn(|a| 1000.0 / cells[a] as f64);
    let mut out = Vec::new();
    for k in 0..cells[2] {
        for j in 0..cells[1] {
            for i in 0..cells[0] {
                for (n, size) in [i, j, k].into_iter().zip(size) {
                    out.push((n as f64 + 0.5) * size);
                }
            }
        }
    }
    out
}

/// The values of two lists are equal, or both are NaN, at each place.
fn assert_same(found: &[f64], expected: &[f64], what: &str) {
    assert_eq!(found.len(), expected.len(), "{what}: length");
    for (k, (a, b)) in found.iter().zip(expected).enumerate() {
        assert!(
            a == b || (a.is_nan() && b.is_nan()),
            "{what}: value {k} is {a}, expected {b}"
        );
    }
}

fn skipped(feature: &str, unit: Option<&str>, value: Option<f64>, reason: SkipReason) -> Skipped {
    Skipped {
        feature: feature.to_string(),
        unit: unit.map(str::to_string),
        value,
        reason,
    }
}

const LOWER_COLOUR: [i64; 4] = [51, 102, 153, 255];
const UPPER_COLOUR: [i64; 4] = [255, 128, 0, 255];

// ---- US1: the stratigraphic surfaces ----

#[test]
fn us1_flat_layers_give_one_base_surface_for_each_unit() {
    // Expected: 2 surfaces, the lowest unit first (the order of Python). "upper" has its base at z = 500 and
    // "lower" at z = 200. Each plane crosses the 20 x 20 columns of the z edges one time:
    // 400 vertices and 2 x 19 x 19 = 722 triangles. Nothing is skipped or stale.
    let engine = built(&layers());
    let result = engine
        .stratigraphic_surfaces(None, false, None)
        .expect("surfaces");
    assert_eq!(names(&result), texts(&["lower", "upper"]));
    assert_clean(&result);
    assert_valid(&result);
    for (s, z, unit, colour) in [
        (&result.surfaces[0], 200.0, "lower", LOWER_COLOUR),
        (&result.surfaces[1], 500.0, "upper", UPPER_COLOUR),
    ] {
        assert_height(s, z, 1.0);
        assert_eq!(s.vertices.len(), 400, "{unit}");
        assert_eq!(s.triangles.len(), 722, "{unit}");
        assert_no_duplicate(s);
        assert_arrays(s, "A", z, Some((unit, colour)));
    }
}

#[test]
fn us1_tops_give_the_top_of_each_unit() {
    // Expected: the top of "lower" is the boundary 500, so 1 surface at z = 500. The top of
    // "upper" has no boundary value (NaN), so it is skipped with NoBoundary and the unit name.
    let engine = built(&layers());
    let result = engine
        .stratigraphic_surfaces(None, true, None)
        .expect("surfaces");
    assert_eq!(names(&result), texts(&["lower"]));
    assert_height(&result.surfaces[0], 500.0, 1.0);
    assert_arrays(
        &result.surfaces[0],
        "A",
        500.0,
        Some(("lower", LOWER_COLOUR)),
    );
    assert_eq!(
        result.skipped,
        vec![skipped("A", Some("upper"), None, SkipReason::NoBoundary)]
    );
    assert!(result.stale.is_empty());
}

#[test]
fn us1_a_unit_list_gives_the_surfaces_of_these_units_only() {
    // Expected: the list ["lower"] gives the surface "lower" at z = 200 only. An unknown
    // unit name gives UnknownFeature with this name.
    let engine = built(&layers());
    let list = texts(&["lower"]);
    let result = engine
        .stratigraphic_surfaces(Some(&list), false, None)
        .expect("surfaces");
    assert_eq!(names(&result), texts(&["lower"]));
    assert_height(&result.surfaces[0], 200.0, 1.0);
    assert_clean(&result);

    let list = texts(&["nothing"]);
    match engine.stratigraphic_surfaces(Some(&list), false, None) {
        Err(ModelError::UnknownFeature { name }) => assert_eq!(name, "nothing"),
        other => panic!("UnknownFeature is expected, found {other:?}"),
    }
}

#[test]
fn us1_a_group_cut_by_an_unconformity_ends_at_the_cut() {
    // The group "old" has values where x <= 500 only (the cover base is the plane x = 500).
    // Expected: the surfaces "l1" (z = 100) and "l2" (z = 300), in this order, have all vertices at x <= 500.5
    // and the largest x is at least 499.5. A surface that ends within one grid cell of the cut
    // (the x step is 52.6) would end at x = 473.7 and fail the second check.
    let engine = built(&unconformity_model());
    let list = texts(&["l1", "l2"]);
    let result = engine
        .stratigraphic_surfaces(Some(&list), false, None)
        .expect("surfaces");
    assert_eq!(names(&result), texts(&["l1", "l2"]));
    assert_valid(&result);
    for (s, z) in [(&result.surfaces[0], 100.0), (&result.surfaces[1], 300.0)] {
        assert_height(s, z, 1.0);
        let largest = s.vertices.iter().map(|v| v[0]).fold(f64::MIN, f64::max);
        assert!(largest <= 500.5, "{}: largest x is {largest}", s.name);
        assert!(largest >= 499.5, "{}: largest x is {largest}", s.name);
    }
}

#[test]
fn us1_a_base_surface_is_not_cut_by_the_region_that_it_defines() {
    // The group "base" (field x, base value 500) has its own region: the cut of the erode
    // keeps x >= 500, and the base surface "cover" is at x = 500. The value of "cover" is the
    // boundary of the region of its own feature. No cell must lose the surface because of it.
    // Expected: the surface "cover" is the plane x = 500 for the whole box. Each boundary edge
    // of the mesh (an edge of 1 triangle) has its 2 vertices on the same face of the box
    // (y = 0, y = 1000, z = 0 or z = 1000). A hole in the mesh gives a boundary edge inside
    // the box, and fails the check.
    let engine = built(&unconformity_model());
    let list = texts(&["cover"]);
    let result = engine
        .stratigraphic_surfaces(Some(&list), false, None)
        .expect("surfaces");
    assert_eq!(names(&result), texts(&["cover"]));
    assert_valid(&result);
    let s = &result.surfaces[0];
    assert_height_x(s, 500.0, 1.0);
    let mut uses: std::collections::HashMap<(u32, u32), usize> = std::collections::HashMap::new();
    for t in &s.triangles {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            *uses.entry((a.min(b), a.max(b))).or_insert(0) += 1;
        }
    }
    let on_face = |v: [f64; 3], axis: usize, at: f64| (v[axis] - at).abs() < 1e-6;
    for (&(a, b), &n) in &uses {
        if n != 1 {
            continue;
        }
        let (va, vb) = (s.vertices[a as usize], s.vertices[b as usize]);
        let on_box = [(1, 0.0), (1, 1000.0), (2, 0.0), (2, 1000.0)]
            .iter()
            .any(|&(axis, at)| on_face(va, axis, at) && on_face(vb, axis, at));
        assert!(on_box, "a boundary edge inside the box: {va:?} {vb:?}");
    }
}

#[test]
fn us1_and_sc010_no_request_solves_again() {
    // Expected: the factory makes some methods during `update` (more than 0), and 0 methods
    // during all the surface and block model requests after it. All requests succeed.
    let (engine, calls) = counted(&layers());
    let before = calls.load(Ordering::SeqCst);
    assert!(before > 0, "the update made no method");

    engine
        .stratigraphic_surfaces(None, false, None)
        .expect("bases");
    engine
        .stratigraphic_surfaces(None, true, None)
        .expect("tops");
    engine.fault_surfaces(None, None).expect("faults");
    engine
        .isosurfaces("clean", &Isovalues::Mean, None)
        .expect("isosurface");
    let request = BlockModelRequest {
        cells: None,
        features: texts(&["clean"]),
        displacement: true,
    };
    engine.block_model(&request).expect("block model");
    assert_eq!(calls.load(Ordering::SeqCst), before, "new methods");
}

// ---- US2: the fault surfaces ----

/// The vertex `v` has a finite value of fault coordinate 0, or a point within one grid cell of
/// it has one. The cell can be partly outside the support: the test looks at the 27 points
/// `v + d * step` with d in {-1, 0, 1} on each axis.
fn near_support(engine: &Model, fault: &str, v: [f64; 3], step: [f64; 3]) -> bool {
    let mut points = Vec::new();
    for dx in [-1.0, 0.0, 1.0] {
        for dy in [-1.0, 0.0, 1.0] {
            for dz in [-1.0, 0.0, 1.0] {
                points.extend([
                    v[0] + dx * step[0],
                    v[1] + dy * step[1],
                    v[2] + dz * step[2],
                ]);
            }
        }
    }
    engine
        .evaluate_fault_frame(fault, 0, &points)
        .expect("frame")
        .iter()
        .any(|x| x.is_finite())
}

#[test]
fn us2_one_surface_for_each_fault_with_the_name_of_the_fault() {
    // Expected: the surfaces "a" and "c", in the order of the faults of the recipe. "a" is
    // the plane x = 500 and "c" is the plane y = 500, within 5.0. Each has the feature name,
    // the value 0 and no unit. A list ["c"] gives "c" only. An unknown name gives
    // UnknownFeature.
    let engine = built(&two_faults());
    let result = engine.fault_surfaces(None, None).expect("surfaces");
    assert_eq!(names(&result), texts(&["a", "c"]));
    assert_clean(&result);
    assert_valid(&result);
    for (s, axis, name) in [(&result.surfaces[0], 0, "a"), (&result.surfaces[1], 1, "c")] {
        assert!(!s.vertices.is_empty(), "{name}");
        for v in &s.vertices {
            assert!((v[axis] - 500.0).abs() <= 5.0, "{name}: vertex {v:?}");
        }
        assert_arrays(s, name, 0.0, None);
    }

    let list = texts(&["c"]);
    let result = engine.fault_surfaces(Some(&list), None).expect("surfaces");
    assert_eq!(names(&result), texts(&["c"]));
    let list = texts(&["nothing"]);
    match engine.fault_surfaces(Some(&list), None) {
        Err(ModelError::UnknownFeature { name }) => assert_eq!(name, "nothing"),
        other => panic!("UnknownFeature is expected, found {other:?}"),
    }
}

#[test]
fn us2_the_fault_surfaces_follow_the_recipe_order_and_not_the_build_order() {
    // The fault "a" abuts the fault "c", so "c" is built first. The recipe order is "a", "c".
    // Expected: the update builds ["c", "a"] (the build order) and fault_surfaces(None) gives
    // "a" first. A result in build order would give "c" first and fail the last check.
    // Before the first update no fault is built: each recipe fault is skipped with NotBuilt.
    let axes = [600.0, 600.0, 300.0];
    let a = fault_entry(
        "a",
        [500.0, 500.0, 500.0],
        [1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        axes,
        json!({"abuts": [{"fault": "c", "side": 1}]}),
    );
    let c = fault_entry(
        "c",
        [500.0, 500.0, 500.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
        axes,
        json!({}),
    );
    let text = recipe(&[a, c], vec![fault_event("a"), fault_event("c")], vec![]);
    let mut engine = engine(&text);
    let before = engine
        .fault_surfaces(None, None)
        .expect("before the update");
    assert!(before.surfaces.is_empty());
    let found: Vec<(String, SkipReason)> = before
        .skipped
        .iter()
        .map(|s| (s.feature.clone(), s.reason.clone()))
        .collect();
    assert_eq!(
        found,
        vec![
            ("a".to_string(), SkipReason::NotBuilt),
            ("c".to_string(), SkipReason::NotBuilt)
        ]
    );
    let report = engine.update().expect("update");
    let faults: Vec<String> = report
        .built
        .iter()
        .filter(|n| *n == "a" || *n == "c")
        .cloned()
        .collect();
    assert_eq!(faults, texts(&["c", "a"]), "the build order");
    let result = engine.fault_surfaces(None, None).expect("surfaces");
    assert_eq!(names(&result), texts(&["a", "c"]));
}

#[test]
fn us2_a_fault_surface_ends_at_the_support_edge() {
    // Rule: each vertex of the surface has a finite value of fault coordinate 0, or it is
    // within one grid cell of a point with a finite value (`near_support`). Expected: this is
    // true for all vertices of "a" and "c".
    let engine = built(&two_faults());
    let step = [1000.0 / 19.0, 1000.0 / 19.0, 1000.0 / 9.0];
    let result = engine.fault_surfaces(None, None).expect("surfaces");
    assert_eq!(result.surfaces.len(), 2);
    for s in &result.surfaces {
        assert!(!s.vertices.is_empty(), "{}", s.name);
        for (k, v) in s.vertices.iter().enumerate() {
            assert!(
                near_support(&engine, &s.name, *v, step),
                "{}: vertex {k} {v:?} is far from the support",
                s.name
            );
        }
    }
}

#[test]
fn us2_a_fault_cut_by_an_unconformity_ends_at_the_cut() {
    // The group "S" has the value z. The fault "f" has values where z <= 650 only. Expected:
    // 1 surface "f" on the plane x = 500 (within 5.0). All its vertices have z <= 651 and the
    // largest z is at least 649. A surface that ends within one grid cell (the z step is
    // 111.1) would end at z = 555.6 and fail the second check.
    let engine = built(&cut_fault_model());
    let result = engine.fault_surfaces(None, None).expect("surfaces");
    assert_eq!(names(&result), texts(&["f"]));
    assert_valid(&result);
    let s = &result.surfaces[0];
    assert!(!s.vertices.is_empty());
    for v in &s.vertices {
        assert!((v[0] - 500.0).abs() <= 5.0, "vertex {v:?}");
        assert!(v[2] <= CUT_LEVEL + 1.0, "vertex {v:?} is above the cut");
    }
    let largest = s.vertices.iter().map(|v| v[2]).fold(f64::MIN, f64::max);
    assert!(largest >= CUT_LEVEL - 1.0, "largest z is {largest}");
}

// ---- US3: an isosurface of any feature ----

#[test]
fn us3_three_values_give_three_surfaces() {
    // Expected: the surfaces "a_250", "a_500" and "a_750", each a plane at the value (z within
    // 1.0), each with 400 vertices, the feature name "a" and the value in `value`.
    let engine = built(&two_foliations());
    let values = Isovalues::Values(vec![250.0, 500.0, 750.0]);
    let result = engine.isosurfaces("a", &values, None).expect("surfaces");
    assert_eq!(names(&result), texts(&["a_250", "a_500", "a_750"]));
    assert_clean(&result);
    assert_valid(&result);
    for (s, z) in result.surfaces.iter().zip([250.0, 500.0, 750.0]) {
        assert_height(s, z, 1.0);
        assert_eq!(s.vertices.len(), 400, "{}", s.name);
        assert_arrays(s, "a", z, None);
    }
}

#[test]
fn us3_mean_and_count_choose_the_values_as_python() {
    // The external feature "py" has the value z: the smallest node value is 0 and the largest
    // is 1000. Expected: Mean gives 1 surface "py" with the value 500 (the name of a request
    // with 1 value is the feature name). Count(3) gives 3 values from 5 % to 95 % of the
    // range: the surfaces "py_50", "py_500" and "py_950". The callback is called 1 time for
    // each request (FR-001).
    let (engine, fields) = with_externals(&two_foliations());
    let base = fields.calls.load(Ordering::SeqCst);

    let result = engine
        .isosurfaces("py", &Isovalues::Mean, None)
        .expect("mean");
    assert_eq!(names(&result), texts(&["py"]));
    assert_arrays(&result.surfaces[0], "py", 500.0, None);
    assert_height(&result.surfaces[0], 500.0, 1e-9);
    assert_eq!(fields.calls.load(Ordering::SeqCst), base + 1);

    let result = engine
        .isosurfaces("py", &Isovalues::Count(3), None)
        .expect("count");
    assert_eq!(names(&result), texts(&["py_50", "py_500", "py_950"]));
    for (s, z) in result.surfaces.iter().zip([50.0, 500.0, 950.0]) {
        assert_height(s, z, 1e-9);
        assert_arrays(s, "py", z, None);
    }
    assert_clean(&result);
    assert_eq!(fields.calls.load(Ordering::SeqCst), base + 2);
}

#[test]
fn us3_a_value_out_of_range_is_skipped_and_named() {
    // Expected: the value 2000 is outside the values 0 to 1000. The result has no surface and
    // 1 skipped entry: feature "py", no unit, value 2000, reason NoSurface. With the values
    // [450, 2000] the result has the surface "py_450" and the same skipped entry.
    let (engine, _) = with_externals(&two_foliations());
    let entry = skipped("py", None, Some(2000.0), SkipReason::NoSurface);

    let result = engine
        .isosurfaces("py", &Isovalues::Values(vec![2000.0]), None)
        .expect("surfaces");
    assert!(result.surfaces.is_empty());
    assert_eq!(result.skipped, vec![entry.clone()]);

    let result = engine
        .isosurfaces("py", &Isovalues::Values(vec![450.0, 2000.0]), None)
        .expect("surfaces");
    assert_eq!(names(&result), texts(&["py_450"]));
    assert_eq!(result.skipped, vec![entry]);
}

#[test]
fn us3_caller_nodes_change_the_surface_grid() {
    // The plane z = 450 crosses the z edges of 1 layer of cells, so it has one vertex for each
    // column of nodes and 2 triangles for each cell of a layer. Expected:
    // - default nodes (20 x 20 x 10): 400 vertices, 722 triangles;
    // - [11, 11, 11]: 121 vertices, 200 triangles;
    // - [6, 6, 6]: 36 vertices, 50 triangles.
    let (engine, _) = with_externals(&two_foliations());
    let values = Isovalues::Values(vec![450.0]);
    for (nodes, vertices, triangles) in [
        (None, 400, 722),
        (Some([11, 11, 11]), 121, 200),
        (Some([6, 6, 6]), 36, 50),
    ] {
        let result = engine.isosurfaces("py", &values, nodes).expect("surfaces");
        assert_eq!(result.surfaces.len(), 1, "{nodes:?}");
        let s = &result.surfaces[0];
        assert_eq!(s.vertices.len(), vertices, "{nodes:?}");
        assert_eq!(s.triangles.len(), triangles, "{nodes:?}");
        assert_height(s, 450.0, 1e-9);
    }
}

// ---- US4: the block model ----

/// The value map of the layers model: "lower", "upper", then the basement (id 0, no colour).
fn layers_value_map() -> Vec<ValueMapEntry> {
    vec![
        ValueMapEntry {
            id: 1,
            name: "lower".into(),
            colour: [51, 102, 153, 255],
        },
        ValueMapEntry {
            id: 2,
            name: "upper".into(),
            colour: [255, 128, 0, 255],
        },
        ValueMapEntry {
            id: 0,
            name: "basement".into(),
            colour: GREY,
        },
    ]
}

#[test]
fn us4_the_block_model_has_the_grid_the_unit_ids_and_the_value_map() {
    // Expected for the default request: origin [0, 0, 0]; 19 x 19 x 9 cells; cell sizes
    // 1000/19, 1000/19, 1000/9; no frame; the name "block model". The array `unit_id` (cell,
    // 1 component) has 3249 values, x fastest, equal to `evaluate_ids` at the cell centres
    // (the ids are 0 below z = 200, 1 from 200 to 500, 2 above). Its value map is lower (1),
    // upper (2), basement (0) with the colours of OP4. The object array `unit_group` has the
    // group name for "lower" and "upper".
    let engine = built(&layers());
    let result = engine
        .block_model(&BlockModelRequest::default())
        .expect("block model");
    assert!(result.skipped.is_empty());
    assert!(result.stale.is_empty());
    let b = &result.block_model;
    b.check().expect("a valid block model");
    assert_eq!(b.name, "block model");
    assert_eq!(b.origin, [0.0, 0.0, 0.0]);
    assert_eq!(b.cells, [19, 19, 9]);
    for (found, expected) in b
        .cell_sizes
        .iter()
        .zip([1000.0 / 19.0, 1000.0 / 19.0, 1000.0 / 9.0])
    {
        assert!((found - expected).abs() < 1e-9, "cell size {found}");
    }
    assert_eq!(b.frame, None);
    assert_eq!(b.cell_count(), 19 * 19 * 9);

    let unit_id = array(&b.data, UNIT_ID);
    assert_eq!(unit_id.association, Association::Cell);
    assert_eq!(unit_id.components, 1);
    let expected = engine.evaluate_ids(&centres(DEFAULT_CELLS)).expect("ids");
    assert_eq!(integers(unit_id), expected);
    assert_eq!(unit_id.value_map, Some(layers_value_map()));
    for id in [0, 1, 2] {
        assert!(
            expected.contains(&id),
            "the id {id} is not in the block model"
        );
    }

    let group = engine.history().groups[0].name.clone();
    let unit_group = array(&b.data, "unit_group");
    assert_eq!(unit_group.association, Association::Object);
    assert_eq!(strings(unit_group).len(), 3);
    assert_eq!(strings(unit_group)[..2], [group.clone(), group]);
}

#[test]
fn us4_caller_cells_give_the_cells_of_the_caller() {
    // Expected: cells [4, 3, 2] give the cell sizes 250, 1000/3, 500, 24 values of `unit_id`
    // equal to `evaluate_ids` at the centres of these cells.
    let engine = built(&layers());
    let request = BlockModelRequest {
        cells: Some([4, 3, 2]),
        ..BlockModelRequest::default()
    };
    let b = engine
        .block_model(&request)
        .expect("block model")
        .block_model;
    assert_eq!(b.cells, [4, 3, 2]);
    assert_eq!(b.origin, [0.0, 0.0, 0.0]);
    for (found, expected) in b.cell_sizes.iter().zip([250.0, 1000.0 / 3.0, 500.0]) {
        assert!((found - expected).abs() < 1e-9, "cell size {found}");
    }
    let expected = engine.evaluate_ids(&centres([4, 3, 2])).expect("ids");
    assert_eq!(expected.len(), 24);
    assert_eq!(integers(array(&b.data, UNIT_ID)), expected);
}

#[test]
fn us4_features_and_the_displacement_are_cell_arrays() {
    // Expected: the request with the feature "clean" and the displacement gives 2 more cell
    // arrays. "clean" (float) equals `evaluate_feature` at the centres of each cell.
    // "displacement" (float) equals `evaluate_displacement` at the centres. An unknown
    // feature gives UnknownFeature.
    let engine = built(&layers());
    let request = BlockModelRequest {
        cells: Some([6, 6, 3]),
        features: texts(&["clean"]),
        displacement: true,
    };
    let b = engine
        .block_model(&request)
        .expect("block model")
        .block_model;
    b.check().expect("a valid block model");
    let points = centres([6, 6, 3]);

    let clean = array(&b.data, "clean");
    assert_eq!(clean.association, Association::Cell);
    assert_eq!(clean.components, 1);
    let expected = engine.evaluate_feature("clean", &points).expect("values");
    assert_same(floats(clean), &expected, "clean");

    let displacement = array(&b.data, DISPLACEMENT);
    assert_eq!(displacement.association, Association::Cell);
    let expected = engine.evaluate_displacement(&points).expect("displacement");
    assert_same(floats(displacement), &expected, "displacement");
    assert!(
        floats(displacement).iter().any(|d| d.abs() > 1.0),
        "the displacement is 0 in all cells"
    );

    let request = BlockModelRequest {
        features: texts(&["nothing"]),
        ..BlockModelRequest::default()
    };
    match engine.block_model(&request) {
        Err(ModelError::UnknownFeature { name }) => assert_eq!(name, "nothing"),
        other => panic!("UnknownFeature is expected, found {other:?}"),
    }
}

// ---- US6: surfaces after an edit ----

fn edit_value(feature: &str, row: usize, value: f64) -> Edit {
    Edit::Data {
        target: DataTarget::Feature(feature.to_string()),
        rows: RowEdit::Set {
            row,
            column: "val".to_string(),
            value: CellValue::Float(value),
        },
    }
}

#[test]
fn us6_the_surfaces_of_the_built_features_evaluate_only_these_features() {
    // The model has the foliations "a" and "b" and the external feature "py". Edit "a" and
    // update: the report built is ["a"]. Expected: the request for the surfaces of the features
    // of `report.built` gives 1 surface "a_250" with no stale feature, and the callback of "py"
    // is called 0 times during the request.
    let (mut engine, fields) = with_externals(&two_foliations());
    engine.edit(edit_value("a", 0, 350.0)).expect("edit");
    let report = engine.update().expect("update");
    assert_eq!(report.built, texts(&["a"]));
    let before = fields.calls.load(Ordering::SeqCst);

    let values = Isovalues::Values(vec![250.0]);
    let mut surfaces = 0;
    for feature in &report.built {
        let result = engine
            .isosurfaces(feature, &values, None)
            .expect("surfaces");
        assert_eq!(names(&result), texts(&["a"]));
        assert!(result.stale.is_empty());
        surfaces += result.surfaces.len();
    }
    assert_eq!(surfaces, 1);
    assert_eq!(fields.calls.load(Ordering::SeqCst), before, "calls of py");
}

#[test]
fn us6_a_pending_edit_gives_the_last_good_surfaces_and_names_the_stale_feature() {
    // Expected: after an edit with no update, "a" is stale. The surfaces of "a" are equal to
    // the surfaces before the edit, and `stale` is ["a"]. The surfaces of "b" have `stale`
    // empty.
    let mut engine = built(&two_foliations());
    let values = Isovalues::Values(vec![250.0]);
    let before = engine.isosurfaces("a", &values, None).expect("before");
    assert!(before.stale.is_empty());

    engine.edit(edit_value("a", 0, 350.0)).expect("edit");
    assert_eq!(engine.stale(), texts(&["a"]));
    let after = engine.isosurfaces("a", &values, None).expect("after");
    assert_eq!(after.stale, texts(&["a"]));
    assert_eq!(after.surfaces, before.surfaces);
    assert_eq!(after.skipped, before.skipped);

    let other = engine
        .isosurfaces("b", &Isovalues::Values(vec![250.0]), None)
        .expect("b");
    assert_eq!(names(&other), texts(&["b"]));
    assert!(other.stale.is_empty());
}

// ---- edge cases ----

#[test]
fn edge_a_feature_with_no_finite_value_gives_no_values() {
    // Expected: no surface and 1 skipped entry: feature "nan", no unit, no value, NoValues.
    let (engine, _) = with_externals(&two_foliations());
    let result = engine
        .isosurfaces("nan", &Isovalues::Mean, None)
        .expect("surfaces");
    assert!(result.surfaces.is_empty());
    assert_eq!(
        result.skipped,
        vec![skipped("nan", None, None, SkipReason::NoValues)]
    );
}

#[test]
fn edge_a_value_equal_to_a_node_value_gives_no_duplicate_vertex() {
    // The grid [11, 11, 11] has the node planes z = 0, 100, 200, 300, ... The value 300 is a
    // node value of "py". Expected: 1 surface "py" with 121 vertices (1 for each column of
    // nodes), 200 triangles, all vertices at z = 300 (within 1e-9) and no 2 equal vertices.
    let (engine, _) = with_externals(&two_foliations());
    let result = engine
        .isosurfaces("py", &Isovalues::Values(vec![300.0]), Some([11, 11, 11]))
        .expect("surfaces");
    assert_eq!(names(&result), texts(&["py"]));
    let s = &result.surfaces[0];
    assert_eq!(s.vertices.len(), 121);
    assert_eq!(s.triangles.len(), 200);
    assert_height(s, 300.0, 1e-9);
    assert_no_duplicate(s);
}

#[test]
fn edge_a_boundary_with_no_value_names_the_unit() {
    // The top of the highest unit "upper" has no value (NaN). Expected: NoBoundary with the
    // unit "upper" and the feature "A" (checked in `us1_tops_give_the_top_of_each_unit` too).
    let engine = built(&layers());
    let list = texts(&["upper"]);
    let result = engine
        .stratigraphic_surfaces(Some(&list), true, None)
        .expect("surfaces");
    assert!(result.surfaces.is_empty());
    assert_eq!(
        result.skipped,
        vec![skipped("A", Some("upper"), None, SkipReason::NoBoundary)]
    );
}

#[test]
fn edge_a_boundary_outside_the_range_of_the_field_names_the_unit() {
    // With the thickness 1500, the boundaries of "A" are 200, 1700 and NaN. The field has the
    // values 0 to 1000 on the grid. Expected: the surface "lower" at z = 200, and 1 skipped
    // entry: feature "A", unit "upper", value 1700, NoSurface (plan D7: NoBoundary is for a
    // boundary with no value).
    let engine = built(&layers_with(1500.0));
    let result = engine
        .stratigraphic_surfaces(None, false, None)
        .expect("surfaces");
    assert_eq!(names(&result), texts(&["lower"]));
    assert_height(&result.surfaces[0], 200.0, 1.0);
    assert_eq!(
        result.skipped,
        vec![skipped(
            "A",
            Some("upper"),
            Some(1700.0),
            SkipReason::NoSurface
        )]
    );
}

#[test]
fn edge_a_grid_with_fewer_than_two_nodes_is_an_error() {
    // Expected: nodes [1, 10, 10] give Err(Recipe) with the path "nodes" for the 3 surface
    // requests.
    let engine = built(&layers());
    let nodes = Some([1, 10, 10]);
    let results = [
        engine
            .isosurfaces("clean", &Isovalues::Mean, nodes)
            .map(|_| ()),
        engine
            .stratigraphic_surfaces(None, false, nodes)
            .map(|_| ()),
        engine.fault_surfaces(None, nodes).map(|_| ()),
    ];
    for result in results {
        match result {
            Err(ModelError::Recipe { path, .. }) => assert_eq!(path, "nodes"),
            other => panic!("Recipe with the path nodes is expected, found {other:?}"),
        }
    }
}

#[test]
fn edge_a_blocked_feature_gives_an_error_for_a_named_request_and_skips_for_all() {
    // The foliation "faulted" and the faults "f" and "g" are blocked. Expected:
    // - isosurfaces("faulted") and fault_surfaces(["f"]) give Blocked with this name;
    // - fault_surfaces(all) gives no surface and 2 skipped entries, "f" and "g", with Blocked;
    // - the foliation "clean" still gives its surface "clean".
    let mut engine = engine(&blocked_faults_model());
    let report = engine.update().expect("update");
    assert_eq!(report.blocked, texts(&["faulted"]));

    match engine.isosurfaces("faulted", &Isovalues::Mean, None) {
        Err(ModelError::Blocked { features }) => assert_eq!(features, texts(&["faulted"])),
        other => panic!("Blocked is expected, found {other:?}"),
    }
    let list = texts(&["f"]);
    match engine.fault_surfaces(Some(&list), None) {
        Err(ModelError::Blocked { features }) => assert_eq!(features, texts(&["f"])),
        other => panic!("Blocked is expected, found {other:?}"),
    }
    let result = engine.fault_surfaces(None, None).expect("surfaces");
    assert!(result.surfaces.is_empty());
    let mut found: Vec<(String, SkipReason)> = result
        .skipped
        .iter()
        .map(|s| (s.feature.clone(), s.reason.clone()))
        .collect();
    found.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        found,
        vec![
            ("f".to_string(), SkipReason::Blocked),
            ("g".to_string(), SkipReason::Blocked)
        ]
    );
    let result = engine
        .isosurfaces("clean", &Isovalues::Values(vec![500.0]), None)
        .expect("clean");
    assert_eq!(names(&result), texts(&["clean"]));
}

#[test]
fn edge_a_blocked_group_skips_all_its_units_and_blocks_the_block_model() {
    // The group function "A" is blocked. Expected:
    // - stratigraphic_surfaces(all) gives no surface and 2 skipped entries, "lower" then
    //   "upper", feature "A", reason Blocked;
    // - isosurfaces("A") and block_model give Blocked with ["A"].
    let mut engine = engine(&blocked_group_model());
    let report = engine.update().expect("update");
    assert_eq!(report.blocked, texts(&["A"]));

    let result = engine
        .stratigraphic_surfaces(None, false, None)
        .expect("surfaces");
    assert!(result.surfaces.is_empty());
    let found: Vec<(String, Option<String>, SkipReason)> = result
        .skipped
        .iter()
        .map(|s| (s.feature.clone(), s.unit.clone(), s.reason.clone()))
        .collect();
    assert_eq!(
        found,
        vec![
            (
                "A".to_string(),
                Some("lower".to_string()),
                SkipReason::Blocked
            ),
            (
                "A".to_string(),
                Some("upper".to_string()),
                SkipReason::Blocked
            ),
        ]
    );
    match engine.isosurfaces("A", &Isovalues::Mean, None) {
        Err(ModelError::Blocked { features }) => assert_eq!(features, texts(&["A"])),
        other => panic!("Blocked is expected, found {other:?}"),
    }
    match engine.block_model(&BlockModelRequest::default()) {
        Err(ModelError::Blocked { features }) => assert_eq!(features, texts(&["A"])),
        other => panic!("Blocked is expected, found {other:?}"),
    }
}

#[test]
fn edge_a_model_with_no_group_has_no_stratigraphic_surface() {
    // Expected: the stratigraphic surfaces are empty, with nothing skipped and nothing stale.
    // The block model has the ids of `evaluate_ids` (all are the basement id) and the value
    // map with the basement only.
    let engine = built(&two_foliations());
    assert!(engine.history().groups.is_empty());
    let result = engine
        .stratigraphic_surfaces(None, false, None)
        .expect("surfaces");
    assert!(result.surfaces.is_empty());
    assert_clean(&result);

    let b = engine
        .block_model(&BlockModelRequest::default())
        .expect("block model")
        .block_model;
    let expected = engine.evaluate_ids(&centres(DEFAULT_CELLS)).expect("ids");
    let unit_id = array(&b.data, UNIT_ID);
    assert_eq!(integers(unit_id), expected);
    let basement = engine.history().basement.as_ref().expect("basement");
    assert_eq!(
        unit_id.value_map,
        Some(vec![ValueMapEntry {
            id: basement.id,
            name: "basement".into(),
            colour: GREY,
        }])
    );
    assert!(expected.iter().all(|&id| id == basement.id));
}

#[test]
fn edge_a_point_outside_the_box_has_the_id_minus_1() {
    // Expected: `evaluate_ids` gives -1 for a point outside the box. The block model has no
    // cell outside the box, so its `unit_id` has no -1.
    let engine = built(&layers());
    assert_eq!(
        engine.evaluate_ids(&[5000.0, 5000.0, 5000.0]).expect("ids"),
        vec![-1]
    );
    let b = engine
        .block_model(&BlockModelRequest::default())
        .expect("block model")
        .block_model;
    assert!(integers(array(&b.data, UNIT_ID)).iter().all(|&id| id >= 0));
}

#[test]
fn edge_an_external_feature_gives_a_surface_from_its_callback() {
    // Expected: the surface "py" at the value 450 on the grid [11, 11, 11]: z = 450 within
    // 1e-9 (the nodes 400 and 500 have the values 400 and 500), the feature name "py", and
    // 1 call of the callback.
    let (engine, fields) = with_externals(&two_foliations());
    let base = fields.calls.load(Ordering::SeqCst);
    let result = engine
        .isosurfaces("py", &Isovalues::Values(vec![450.0]), Some([11, 11, 11]))
        .expect("surfaces");
    assert_eq!(names(&result), texts(&["py"]));
    assert_clean(&result);
    assert_height(&result.surfaces[0], 450.0, 1e-9);
    assert_arrays(&result.surfaces[0], "py", 450.0, None);
    assert_eq!(fields.calls.load(Ordering::SeqCst), base + 1);
}

#[test]
fn edge_a_rotated_box_gives_a_frame_and_the_centres_of_python() {
    // The box has local_rotation = 90 degrees about z. Expected: the block model has
    // `frame` = Some(origin [0, 0, 0], this rotation); origin [0, 0, 0]; 19 x 19 x 9 cells;
    // the cell sizes 1000/19, 1000/19, 1000/9; `unit_id` equal to `evaluate_ids` at the
    // centres of plan D4: origin + (i + 0.5) * size, with the origin and the maximum of the
    // box. These centres are the same as for the box with no rotation.
    let rotation = [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
    let mut root: Value = serde_json::from_str(&layers()).expect("recipe");
    root["model"]["bounding_box"]["local_rotation"] = json!(rotation);
    let engine = built(&root.to_string());

    let b = engine
        .block_model(&BlockModelRequest::default())
        .expect("block model")
        .block_model;
    b.check().expect("a valid block model");
    assert_eq!(
        b.frame,
        Some(Frame {
            origin: [0.0, 0.0, 0.0],
            rotation
        })
    );
    assert_eq!(b.origin, [0.0, 0.0, 0.0]);
    assert_eq!(b.cells, [19, 19, 9]);
    for (found, expected) in b
        .cell_sizes
        .iter()
        .zip([1000.0 / 19.0, 1000.0 / 19.0, 1000.0 / 9.0])
    {
        assert!((found - expected).abs() < 1e-9, "cell size {found}");
    }
    let expected = engine.evaluate_ids(&centres(DEFAULT_CELLS)).expect("ids");
    assert_eq!(integers(array(&b.data, UNIT_ID)), expected);
}

/// The isosurface of a faulted feature of a golden case (spec 027, T032, FR-006). The feature
/// strati4 of ex_basic_6 has a fault and one region. At value 20 the kernel alone gives no
/// triangle. The clip must not add a strip along the fault where the feature has no value.
/// Each triangle centroid of the surface has a finite value of the feature, or there is no
/// surface.
#[test]
fn isosurface_of_a_faulted_feature_has_no_triangle_where_it_has_no_value() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/model_golden/cases/ex_basic_6_unconformities_and_faults");
    let recipe = common::v3::v3_recipe(&dir.join("recipe.yaml"));
    let load = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    let mut model = Model::from_recipe_file(&recipe, Arc::new(StandardFactory), load)
        .expect("engine of the golden recipe");
    model.update().expect("update");
    let result = model
        .isosurfaces("strati4", &Isovalues::Values(vec![20.0]), None)
        .expect("isosurfaces");
    for surface in &result.surfaces {
        let centroids: Vec<f64> = surface
            .triangles
            .iter()
            .flat_map(|t| {
                (0..3).map(move |a| {
                    t.iter()
                        .map(|&i| surface.vertices[i as usize][a])
                        .sum::<f64>()
                        / 3.0
                })
            })
            .collect();
        let values = model
            .evaluate_feature("strati4", &centroids)
            .expect("evaluate");
        let empty = values.iter().filter(|v| !v.is_finite()).count();
        assert_eq!(
            empty,
            0,
            "{empty} of {} triangle centroids have no strati4 value",
            surface.triangles.len()
        );
    }
}
