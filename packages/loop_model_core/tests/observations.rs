//! Tests of the update with observations, the report and the boundary values of the `Model`.
//!
//! The recipes are version 3 JSON text with inline tables (spec 020, story 1).

#![cfg(feature = "recipe")]

pub mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use loop_common_core::error::CoreError;
use loop_common_core::factory::{MethodFactory, SupportSpec};
use loop_common_core::interpolator::Interpolator;
use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::error::ModelError;
use loop_model_core::{DataTarget, GroupMode, GroupReport, PreparedData};
use serde_json::{Value, json};

/// One observation row of a table.
#[derive(Clone)]
struct Obs {
    unit: &'static str,
    kind: &'static str,
    at: [f64; 3],
    normal: Option<[f64; 3]>,
    thickness: Option<f64>,
}

/// An observation row with a position.
fn obs(unit: &'static str, kind: &'static str, at: [f64; 3]) -> Obs {
    Obs {
        unit,
        kind,
        at,
        normal: None,
        thickness: None,
    }
}

impl Obs {
    /// The same row with a normal vector.
    fn normal(mut self, n: [f64; 3]) -> Obs {
        self.normal = Some(n);
        self
    }

    /// The same row with a thickness.
    fn thick(mut self, t: f64) -> Obs {
        self.thickness = Some(t);
        self
    }
}

/// The JSON value of a number, or null.
fn cell(v: Option<f64>) -> Value {
    v.map_or(Value::Null, |v| json!(v))
}

/// The inline data source of the rows. A table of a unit has no `unit` column.
fn source(rows: &[Obs], with_unit: bool) -> Value {
    let mut columns = vec!["kind", "X", "Y", "Z", "vx", "vy", "vz", "thickness"];
    if with_unit {
        columns.insert(0, "unit");
    }
    let data: Vec<Value> = rows
        .iter()
        .map(|r| {
            let n = |i: usize| cell(r.normal.map(|n| n[i]));
            let mut row = vec![
                json!(r.kind),
                json!(r.at[0]),
                json!(r.at[1]),
                json!(r.at[2]),
                n(0),
                n(1),
                n(2),
                cell(r.thickness),
            ];
            if with_unit {
                row.insert(0, json!(r.unit));
            }
            Value::Array(row)
        })
        .collect();
    json!({"kind": "inline", "dataframe": {"columns": columns, "data": data}})
}

/// A unit event. `group` is the group block, `table` the rows of the table of the unit.
fn unit(name: &str, thickness: Option<f64>, group: Option<Value>, table: &[Obs]) -> Value {
    let mut event = json!({"kind": "unit", "name": name});
    if let Some(t) = thickness {
        event["thickness"] = json!(t);
    }
    if let Some(g) = group {
        event["group"] = g;
    }
    if !table.is_empty() {
        event["data_source"] = source(table, false);
    }
    event
}

/// An erode unconformity event.
fn erode() -> Value {
    json!({"kind": "unconformity", "name": "u", "type": "erode"})
}

/// A group block with the name and the settings of the tests.
fn block(name: &str) -> Value {
    json!({"name": name, "settings": {"nelements": 1000}})
}

/// The text of a version 3 recipe.
fn recipe(history: Vec<Value>, model: &[Obs], features: Vec<Value>) -> String {
    let mut section = json!({
        "bounding_box": {"origin": [0, 0, 0], "maximum": [1000, 1000, 1000], "nsteps": [5, 5, 5]},
        "history": history,
    });
    if !model.is_empty() {
        section["data_source"] = source(model, true);
    }
    if !features.is_empty() {
        section["features"] = Value::Array(features);
    }
    json!({
        "schema": "LoopStructural.GeologicalModelRecipe",
        "version": 3,
        "model": section,
    })
    .to_string()
}

fn options() -> LoadOptions {
    LoadOptions {
        solved_fields: false,
        threads: 1,
    }
}

/// Make a model with the real methods and no job source.
fn model(text: &str) -> Model {
    Model::from_recipe_str(text, true, None, Arc::new(StandardFactory), options()).expect("model")
}

/// The column `name` of the prepared data.
fn col<'a>(data: &'a PreparedData, name: &str) -> &'a [f64] {
    data.columns
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, v)| v.as_slice())
        .unwrap_or_else(|| panic!("the prepared data has the column {name}"))
}

/// NaN is equal to NaN.
fn same(a: f64, b: f64) -> bool {
    a == b || (a.is_nan() && b.is_nan())
}

/// Check that the column has these values.
fn assert_col(data: &PreparedData, name: &str, expected: &[f64]) {
    let got = col(data, name);
    assert_eq!(got.len(), expected.len(), "the length of {name}");
    for (row, (a, e)) in got.iter().zip(expected).enumerate() {
        assert!(same(*a, *e), "column {name}, row {row}: {a} is not {e}");
    }
}

/// Check that the two lists of numbers are equal. NaN is equal to NaN.
fn assert_list(got: &[f64], expected: &[f64]) {
    assert_eq!(got.len(), expected.len(), "{got:?} and {expected:?}");
    for (a, e) in got.iter().zip(expected) {
        assert!(same(*a, *e), "{got:?} is not {expected:?}");
    }
}

const NAN: f64 = f64::NAN;

/// The 9 positions of a 3 by 3 net at the height `z`.
fn net(z: f64) -> Vec<[f64; 3]> {
    let mut points = Vec::new();
    for x in [100.0, 500.0, 900.0] {
        for y in [100.0, 500.0, 900.0] {
            points.push([x, y, z]);
        }
    }
    points
}

/// The orientation rows of a unit on a 3 by 3 by 3 net. The normal points up.
fn normals(unit: &'static str) -> Vec<Obs> {
    [200.0, 500.0, 800.0]
        .into_iter()
        .flat_map(net)
        .map(|p| obs(unit, "orientation", p).normal([0.0, 0.0, 1.0]))
        .collect()
}

/// The rows of a unit at a height with one kind.
fn plane(unit: &'static str, kind: &'static str, z: f64) -> Vec<Obs> {
    net(z).into_iter().map(|p| obs(unit, kind, p)).collect()
}

/// The groups `g0` (units `a` 10 and `b` 20) and `g1` (units `c1` 5 and `d1`) with an erode
/// between them. `block0` and `block1` are the group blocks.
fn two_groups(block0: Value, block1: Value, model: &[Obs]) -> String {
    recipe(
        vec![
            unit("a", Some(10.0), Some(block0), &[]),
            unit("b", Some(20.0), None, &[]),
            erode(),
            unit("c1", Some(5.0), Some(block1), &[]),
            unit("d1", None, None, &[]),
        ],
        model,
        vec![],
    )
}

/// The group `m` with the units `p` and `q`, and no thickness. `block` is its group block.
fn one_group(block: Value, model: &[Obs]) -> String {
    recipe(
        vec![
            unit("p", None, Some(block), &[]),
            unit("q", None, None, &[]),
        ],
        model,
        vec![],
    )
}

/// The flat rows of the group `m` in interfaces mode: two contacts and the orientations.
fn interface_rows() -> Vec<Obs> {
    let mut rows = plane("p", "base", 300.0);
    rows.extend(plane("p", "top", 500.0));
    rows.extend(normals("p"));
    rows
}

/// The recipe of the group `m` in interfaces mode, with more events at the end.
fn flat_interfaces(extra: Vec<Value>) -> String {
    let mut history = vec![
        unit("p", None, Some(block("m")), &[]),
        unit("q", None, None, &[]),
    ];
    history.extend(extra);
    recipe(history, &interface_rows(), vec![])
}

/// The report of the group in a list of reports.
fn report_of<'a>(groups: &'a [GroupReport], name: &str) -> &'a GroupReport {
    groups
        .iter()
        .find(|g| g.group == name)
        .unwrap_or_else(|| panic!("the update reports the group {name}"))
}

/// A factory that panics on a new solve when it is armed.
struct ArmedFactory {
    armed: Arc<AtomicBool>,
}

impl MethodFactory for ArmedFactory {
    fn create(
        &self,
        method: &str,
        support: &SupportSpec,
    ) -> Result<Box<dyn Interpolator>, CoreError> {
        assert!(
            !self.armed.load(Ordering::SeqCst),
            "a new solve is not allowed"
        );
        StandardFactory.create(method, support)
    }
}

#[test]
fn us1_values_mode_rows_of_each_kind() {
    let rows = vec![
        obs("a", "top", [100.0, 100.0, 100.0]),
        obs("a", "base", [200.0, 100.0, 100.0]),
        obs("b", "top", [300.0, 100.0, 100.0]),
        obs("a", "inside", [400.0, 100.0, 100.0]),
        obs("a", "orientation", [500.0, 100.0, 100.0]).normal([0.0, 0.0, 1.0]),
        obs("c1", "base", [600.0, 100.0, 100.0]),
    ];
    let engine = model(&two_groups(block("g0"), block("g1"), &rows));
    let (data, report) = engine.constraints("g0").expect("constraints");
    assert_eq!(report.group, "g0");
    assert_eq!(report.mode, GroupMode::Values);
    assert!(!report.forced);
    assert!(report.blocked.is_none(), "{:?}", report.blocked);
    assert_eq!(data.rows, 5);
    assert_col(&data, "X", &[100.0, 200.0, 300.0, 400.0, 500.0]);
    assert_col(&data, "val", &[10.0, 0.0, 30.0, NAN, NAN]);
    assert_col(&data, "l", &[NAN, NAN, NAN, 0.0, NAN]);
    assert_col(&data, "u", &[NAN, NAN, NAN, 10.0, NAN]);
    assert_col(&data, "nz", &[NAN, NAN, NAN, NAN, 1.0]);
    assert_col(&data, "interface", &[NAN; 5]);
    assert_col(&data, "pair_id", &[NAN; 5]);
    assert_eq!(col(&data, "polarity")[4], 1.0);
    let values: Vec<f64> = report.boundaries.iter().map(|b| b.value).collect();
    assert_list(&values, &[0.0, 10.0, 30.0]);
    assert_eq!(report.boundaries[1].below.as_deref(), Some("a"));
    assert_eq!(report.boundaries[1].above.as_deref(), Some("b"));
    // The row of the unit `c1` belongs to the other group.
    assert_eq!(report.excluded.len(), 1);
    assert_eq!(report.excluded[0].row, 5);
    assert_eq!(report.excluded[0].unit.as_deref(), Some("c1"));
}

#[test]
fn us1_the_boundary_values_use_the_median_of_three_thicknesses() {
    let mut rows = vec![
        obs("p", "thickness", [100.0, 100.0, 100.0]).thick(8.0),
        obs("p", "thickness", [200.0, 100.0, 100.0]).thick(14.0),
        obs("p", "thickness", [300.0, 100.0, 100.0]).thick(10.0),
    ];
    rows.extend(plane("p", "base", 400.0));
    rows.extend(plane("p", "top", 410.0));
    rows.extend(normals("p"));
    let mut engine = model(&one_group(block("m"), &rows));
    let (_, report) = engine.constraints("m").expect("constraints");
    assert_eq!(report.mode, GroupMode::Values);
    assert!(report.blocked.is_none(), "{:?}", report.blocked);
    assert_eq!(report.thicknesses.len(), 1);
    let thickness = &report.thicknesses[0];
    assert_eq!(thickness.unit, "p");
    assert_eq!(thickness.count, 3);
    assert_eq!(thickness.median, 10.0);
    assert_eq!(thickness.spread, 6.0);
    assert!(thickness.used);
    let update = engine.update().expect("update");
    assert_eq!(update.built, vec!["m".to_string()]);
    let values = engine.boundary_values("m").expect("boundary values");
    assert_list(&values, &[0.0, 10.0, NAN]);
}

#[test]
fn us1_interfaces_mode_rows_and_the_mode_of_the_report() {
    let rows = vec![
        obs("p", "top", [100.0, 100.0, 100.0]),
        obs("p", "base", [200.0, 100.0, 100.0]),
        obs("q", "base", [300.0, 100.0, 100.0]),
        obs("q", "inside", [400.0, 100.0, 100.0]),
        obs("p", "orientation", [500.0, 100.0, 100.0]).normal([0.0, 0.0, 1.0]),
        obs("q", "top", [600.0, 100.0, 100.0]),
    ];
    let engine = model(&one_group(block("m"), &rows));
    let (data, report) = engine.constraints("m").expect("constraints");
    assert_eq!(report.mode, GroupMode::Interfaces);
    assert!(!report.forced);
    assert!(report.blocked.is_none(), "{:?}", report.blocked);
    assert_eq!(data.rows, 5);
    assert_col(&data, "val", &[NAN; 5]);
    assert_col(&data, "interface", &[1.0, 0.0, 1.0, NAN, NAN]);
    assert_col(&data, "pair_id", &[1.0, 0.0, 1.0, 1.5, NAN]);
    assert_col(&data, "chain", &[1.0, 1.0, 1.0, 1.0, 0.0]);
    assert_col(&data, "nz", &[NAN, NAN, NAN, NAN, 1.0]);
    let contacts: Vec<usize> = report.boundaries.iter().map(|b| b.contacts).collect();
    assert_eq!(contacts, vec![1, 2, 0]);
    // The top of the top unit is open above.
    assert_eq!(report.excluded.len(), 1);
    assert_eq!(report.excluded[0].row, 5);
    assert!(report.excluded[0].reason.contains("open above"));
}

#[test]
fn us1_the_boundary_value_of_an_interfaces_group_is_the_median_of_the_field() {
    let mut engine = model(&flat_interfaces(vec![]));
    let update = engine.update().expect("update");
    assert_eq!(update.built, vec!["m".to_string()]);
    let group = report_of(&update.groups, "m");
    assert_eq!(group.mode, GroupMode::Interfaces);
    assert!(group.blocked.is_none());
    assert_eq!(group.boundaries.len(), 3);
    let mut expected = Vec::new();
    for (boundary, z) in [(0, 300.0), (1, 500.0)] {
        let points: Vec<f64> = net(z).into_iter().flatten().collect();
        let mut values = engine.evaluate_feature("m", &points).expect("field");
        values.sort_by(f64::total_cmp);
        let (low, median, high) = (values[0], values[4], values[8]);
        let report = &group.boundaries[boundary];
        assert_eq!(report.contacts, 9);
        assert!((report.value - median).abs() < 1e-6, "{report:?}");
        assert!((report.spread - (high - low)).abs() < 1e-6, "{report:?}");
        expected.push(median);
    }
    // The normals have the length 1, so the field rises with the height.
    assert!(
        (expected[1] - expected[0] - 200.0).abs() < 20.0,
        "{expected:?}"
    );
    let values = engine.boundary_values("m").expect("boundary values");
    assert_list(&values, &[expected[0], expected[1], NAN]);
    // The top boundary has no contact. The report names the units next to it.
    let top = &group.boundaries[2];
    assert!(top.value.is_nan());
    assert_eq!(top.contacts, 0);
    assert_eq!(top.below.as_deref(), Some("q"));
    assert_eq!(top.above, None);
}

#[test]
fn us1_forced_values_with_a_missing_thickness_block_the_group() {
    let rows = vec![
        obs("p", "top", [100.0, 100.0, 100.0]),
        obs("p", "orientation", [500.0, 100.0, 100.0]).normal([0.0, 0.0, 1.0]),
    ];
    let forced = json!({"name": "m", "mode": "values"});
    let mut engine = model(&one_group(forced, &rows));
    let (_, report) = engine.constraints("m").expect("constraints");
    assert_eq!(report.mode, GroupMode::Values);
    assert!(report.forced);
    let reason = report.blocked.as_deref().expect("the group is blocked");
    assert!(reason.contains("'p'"), "{reason}");
    let update = engine.update().expect("update");
    assert!(update.built.is_empty());
    assert_eq!(update.blocked, vec!["m".to_string()]);
    // A blocked group function has no field, so the lookup of ids is blocked.
    match engine.evaluate_ids(&[500.0, 500.0, 500.0]) {
        Err(ModelError::Blocked { features }) => assert!(features.contains(&"m".to_string())),
        other => panic!("expected a Blocked error, got {other:?}"),
    }
}

#[test]
fn us1_boundary_values_after_the_update_need_no_solve() {
    let armed = Arc::new(AtomicBool::new(false));
    let factory = ArmedFactory {
        armed: armed.clone(),
    };
    let text = flat_interfaces(vec![]);
    let mut engine =
        Model::from_recipe_str(&text, true, None, Arc::new(factory), options()).expect("model");
    engine.update().expect("update");
    let before = engine.boundary_values("m").expect("boundary values");
    armed.store(true, Ordering::SeqCst);
    let after = engine.boundary_values("m").expect("boundary values");
    assert_list(&after, &before);
    // An update that has nothing to build solves nothing.
    let again = engine.update().expect("second update");
    assert!(again.built.is_empty());
    assert_list(&engine.boundary_values("m").expect("values"), &before);
}

#[test]
fn us1_an_observation_with_an_unknown_unit_is_in_the_report() {
    let rows = vec![
        obs("a", "top", [100.0, 100.0, 100.0]),
        obs("zz", "top", [200.0, 100.0, 100.0]),
        obs("a", "base", [300.0, 100.0, 100.0]),
    ];
    let engine = model(&two_groups(block("g0"), block("g1"), &rows));
    let (data, report) = engine.constraints("g0").expect("constraints");
    assert_eq!(data.rows, 2);
    assert_eq!(report.excluded.len(), 1);
    let excluded = &report.excluded[0];
    assert_eq!(excluded.table, DataTarget::Model);
    assert_eq!(excluded.row, 1);
    assert_eq!(excluded.unit.as_deref(), Some("zz"));
    assert!(excluded.reason.contains("zz"), "{}", excluded.reason);
    assert!(excluded.reason.contains("not in the history"));
}

#[test]
fn us1_the_filter_removes_one_kind_one_unit_and_one_row() {
    let rows = vec![
        obs("a", "top", [100.0, 100.0, 100.0]),
        obs("a", "inside", [200.0, 100.0, 100.0]),
        obs("b", "top", [300.0, 100.0, 100.0]),
        obs("a", "base", [400.0, 100.0, 100.0]),
        obs("a", "base", [500.0, 100.0, 100.0]),
    ];
    let filter = json!({
        "name": "g0",
        "exclude": {"kinds": ["inside"], "units": ["b"], "rows": [{"row": 3}]},
    });
    let engine = model(&two_groups(filter, block("g1"), &rows));
    let (data, report) = engine.constraints("g0").expect("constraints");
    assert_col(&data, "X", &[100.0, 500.0]);
    assert_eq!(report.excluded.len(), 3);
    let reason = |row: usize| {
        let found: Vec<_> = report.excluded.iter().filter(|e| e.row == row).collect();
        assert_eq!(found.len(), 1, "one entry for the row {row}");
        found[0].reason.clone()
    };
    assert!(reason(1).contains("inside"), "{}", reason(1));
    assert!(reason(2).contains("'b'"), "{}", reason(2));
    assert!(reason(3).contains("row 3"), "{}", reason(3));
}

#[test]
fn us1_the_rows_of_the_model_table_and_of_a_unit_table_are_both_used() {
    let unit_table = vec![
        obs("a", "top", [100.0, 100.0, 100.0]),
        obs("a", "base", [200.0, 100.0, 100.0]),
    ];
    let model_rows = vec![obs("b", "base", [300.0, 100.0, 100.0])];
    let text = recipe(
        vec![
            unit("a", Some(10.0), Some(block("g0")), &unit_table),
            unit("b", Some(20.0), None, &[]),
        ],
        &model_rows,
        vec![],
    );
    let engine = model(&text);
    let (data, report) = engine.constraints("g0").expect("constraints");
    // The rows of the model table come first, then the rows of each unit table.
    assert_col(&data, "X", &[300.0, 100.0, 200.0]);
    assert_col(&data, "val", &[10.0, 10.0, 0.0]);
    assert!(report.excluded.is_empty(), "{:?}", report.excluded);
}

#[test]
fn us1_a_group_with_no_observation_is_blocked() {
    let rows = vec![obs("a", "top", [100.0, 100.0, 100.0])];
    let engine = model(&two_groups(block("g0"), block("g1"), &rows));
    let (data, report) = engine.constraints("g1").expect("constraints");
    assert_eq!(data.rows, 0);
    let reason = report.blocked.as_deref().expect("the group is blocked");
    assert!(reason.contains("g1"), "{reason}");
}

/// A contact point outside the grid adds nothing, also when it is the first row, and the
/// report counts it.
#[test]
fn a_contact_point_outside_the_grid_does_not_remove_the_contact() {
    let mut rows = normals("p");
    for i in 0..64 {
        let (x, y) = (60.0 + 125.0 * (i % 8) as f64, 60.0 + 125.0 * (i / 8) as f64);
        let z = 500.0 + 60.0 * (x / 150.0).sin() * (y / 200.0).cos();
        rows.push(obs("p", "top", [x, y, z]));
    }
    let outside = obs("p", "top", [5000.0, 500.0, 500.0]);
    let mut first = rows.clone();
    first.insert(0, outside.clone());
    let mut last = rows.clone();
    last.push(outside);
    let points: Vec<f64> = net(450.0).into_iter().flatten().collect();
    let [none, first, last] = [rows, first, last].map(|rows| {
        let mut engine = model(&one_group(block("m"), &rows));
        let report = engine.update().expect("update").reports.remove(0);
        let dropped: usize = report.dropped.iter().map(|d| d.count).sum();
        (
            dropped,
            engine.evaluate_feature("m", &points).expect("values"),
        )
    });
    assert_eq!((none.0, first.0, last.0), (0, 1, 1));
    assert_eq!(first.1, last.1);
    assert_eq!(first.1, none.1);
}

#[test]
fn us1_interfaces_mode_with_no_orientation_is_blocked() {
    let mut rows = plane("p", "base", 300.0);
    rows.extend(plane("p", "top", 500.0));
    let mut engine = model(&one_group(block("m"), &rows));
    let (_, report) = engine.constraints("m").expect("constraints");
    assert_eq!(report.mode, GroupMode::Interfaces);
    let reason = report.blocked.as_deref().expect("the group is blocked");
    assert!(reason.contains("orientation"), "{reason}");
    let update = engine.update().expect("update");
    assert_eq!(update.blocked, vec!["m".to_string()]);
}

#[test]
fn us1_a_filter_that_removes_each_orientation_blocks_an_interfaces_group() {
    let filtered = json!({
        "name": "m",
        "mode": "interfaces",
        "exclude": {"kinds": ["orientation"]},
    });
    let mut engine = model(&one_group(filtered, &interface_rows()));
    let (data, report) = engine.constraints("m").expect("constraints");
    assert_eq!(report.mode, GroupMode::Interfaces);
    assert!(col(&data, "gx").iter().all(|v| v.is_nan()));
    let reason = report.blocked.as_deref().expect("the group is blocked");
    assert!(reason.contains("orientation"), "{reason}");
    let update = engine.update().expect("update");
    assert_eq!(update.blocked, vec!["m".to_string()]);
}

#[test]
fn us1_a_filter_that_removes_thickness_rows_changes_the_median() {
    let mut rows = vec![
        obs("p", "thickness", [100.0, 100.0, 100.0]).thick(8.0),
        obs("p", "thickness", [200.0, 100.0, 100.0]).thick(14.0),
        obs("p", "thickness", [300.0, 100.0, 100.0]).thick(10.0),
        obs("p", "thickness", [400.0, 100.0, 100.0]).thick(100.0),
        obs("p", "thickness", [500.0, 100.0, 100.0]).thick(200.0),
    ];
    rows.extend(plane("p", "base", 400.0));
    rows.extend(plane("p", "top", 410.0));
    rows.extend(normals("p"));
    let medians = |block: Value| {
        let mut engine = model(&one_group(block, &rows));
        engine.update().expect("update");
        engine.boundary_values("m").expect("boundary values")
    };
    assert_list(&medians(block("m")), &[0.0, 14.0, NAN]);
    let filtered = json!({
        "name": "m",
        "settings": {"nelements": 1000},
        "exclude": {"rows": [{"row": 3}, {"row": 4}]},
    });
    assert_list(&medians(filtered), &[0.0, 10.0, NAN]);
}

#[test]
fn us1_the_top_of_the_top_unit_of_a_group_under_an_erode_is_excluded_in_interfaces_mode() {
    let rows = vec![
        obs("a", "top", [100.0, 100.0, 100.0]),
        obs("b", "top", [200.0, 100.0, 100.0]),
    ];
    let forced = json!({"name": "g0", "mode": "interfaces"});
    let engine = model(&two_groups(forced, block("g1"), &rows));
    let (data, report) = engine.constraints("g0").expect("constraints");
    assert_eq!(report.mode, GroupMode::Interfaces);
    assert_col(&data, "X", &[100.0]);
    assert_eq!(report.excluded.len(), 1);
    assert_eq!(report.excluded[0].row, 1);
    let reason = &report.excluded[0].reason;
    assert!(reason.contains("no top boundary"), "{reason}");
}

#[test]
fn us1_an_unknown_group_gives_an_error() {
    let engine = model(&flat_interfaces(vec![]));
    assert!(engine.constraints("nothing").is_err());
    assert!(engine.boundary_values("nothing").is_err());
}

#[test]
fn us1_a_group_function_with_its_own_data_table_is_a_load_error() {
    let own = obs("p", "top", [100.0, 100.0, 100.0]);
    let function = json!({
        "kind": "foliation",
        "name": "fn1",
        "data_source": source(&[own], true),
    });
    let text = recipe(
        vec![
            unit("p", None, Some(json!({"name": "m", "feature": "fn1"})), &[]),
            unit("q", None, None, &[]),
        ],
        &[],
        vec![function],
    );
    match Model::from_recipe_str(&text, true, None, Arc::new(StandardFactory), options()) {
        Err(ModelError::Recipe { reason, .. }) => assert!(reason.contains("fn1"), "{reason}"),
        Err(other) => panic!("expected a Recipe error, got {other:?}"),
        Ok(_) => panic!("the load must fail"),
    }
}

#[test]
fn us1_a_placeholder_does_not_make_the_lookup_of_ids_fail() {
    let placeholders = vec![
        json!({"kind": "fold", "name": "fold_1"}),
        json!({"kind": "intrusion", "name": "intrusion_1"}),
    ];
    let mut with = model(&flat_interfaces(placeholders));
    let mut without = model(&flat_interfaces(vec![]));
    let update = with.update().expect("update");
    without.update().expect("update");
    // A fold placeholder with no frame is supported (spec 025, FR-017).
    assert!(!update.not_built_events.contains(&"fold_1".to_string()));
    assert!(update.not_built_events.contains(&"intrusion_1".to_string()));
    let points = [
        500.0, 500.0, 100.0, 500.0, 500.0, 400.0, 500.0, 500.0, 900.0,
    ];
    let ids = with.evaluate_ids(&points).expect("ids");
    assert_eq!(ids.len(), 3);
    assert_eq!(ids, without.evaluate_ids(&points).expect("ids"));
}

/// SC-006: the constraints of a group from one million observation rows. The time is printed.
/// The time is a limit only when the variable `LOOP_TIMING_ASSERT` is set.
#[test]
#[ignore = "timed test: run with --release and --include-ignored"]
fn sc006_constraints_of_a_million_observations() {
    use std::fmt::Write as _;

    const ROWS: usize = 1_000_000;
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("observations_sc006");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");

    let units = ["a", "b", "c1", "d1"];
    let kinds = ["top", "base", "inside"];
    let mut csv = String::from("unit,kind,X,Y,Z,vx,vy,vz,thickness\n");
    csv.reserve(ROWS * 40);
    for i in 0..ROWS {
        let x = 1.0 + (i % 997) as f64;
        let y = 1.0 + ((i / 997) % 991) as f64;
        let z = 1.0 + (i % 983) as f64;
        writeln!(csv, "{},{},{x},{y},{z},,,,", units[i % 4], kinds[i % 3]).expect("row");
    }
    std::fs::write(folder.join("data.csv"), csv).expect("write CSV");

    let mut recipe: Value = serde_json::from_str(&two_groups(block("g0"), block("g1"), &[]))
        .expect("recipe text is JSON");
    recipe["model"]["data_source"] = json!({"kind": "reference", "path": "data.csv"});
    let engine = Model::from_recipe_str(
        &recipe.to_string(),
        true,
        Some(&folder),
        Arc::new(StandardFactory),
        options(),
    )
    .expect("model");

    let start = std::time::Instant::now();
    let (data, report) = engine.constraints("g0").expect("constraints");
    let elapsed = start.elapsed();
    println!("sc006 constraints of {ROWS} observations: {elapsed:?}");
    assert_eq!(report.group, "g0");
    assert!(!data.columns.is_empty());
    if std::env::var_os("LOOP_TIMING_ASSERT").is_some() {
        assert!(
            elapsed < std::time::Duration::from_secs(1),
            "the constraints took {elapsed:?}"
        );
    }
}

#[test]
fn us1_a_values_group_with_only_open_top_rows_is_blocked() {
    let mut rows = plane("b", "top", 300.0);
    rows.extend(plane("c1", "base", 600.0));
    rows.extend(normals("c1"));
    let text = recipe(
        vec![
            unit("a", Some(10.0), Some(block("g0")), &[]),
            unit("b", None, None, &[]),
            erode(),
            unit("c1", Some(5.0), Some(block("g1")), &[]),
            unit("d1", None, None, &[]),
        ],
        &rows,
        vec![],
    );
    let mut engine = model(&text);
    let (data, report) = engine.constraints("g0").expect("constraints");
    assert_eq!(report.mode, GroupMode::Values);
    assert_eq!(col(&data, "X").len(), 0, "rows kept");
    assert!(report.blocked.is_some(), "the group is not blocked");
    let update = engine.update().expect("update");
    assert!(update.blocked.contains(&"g0".to_string()));
}

#[test]
fn us1_a_mesh_group_with_only_inside_rows_is_blocked() {
    let rows = plane("a", "inside", 5.0);
    let mesh = json!({
        "name": "g0",
        "settings": {"nelements": 1000, "interpolatortype": "PLI"},
    });
    let text = recipe(
        vec![
            unit("a", Some(10.0), Some(mesh), &[]),
            unit("b", Some(20.0), None, &[]),
        ],
        &rows,
        vec![],
    );
    let mut engine = model(&text);
    let (data, report) = engine.constraints("g0").expect("constraints");
    assert_eq!(report.mode, GroupMode::Values);
    assert_eq!(col(&data, "X").len(), 0, "rows kept");
    assert!(report.blocked.is_some(), "the group is not blocked");
    let update = engine.update().expect("update");
    assert!(update.blocked.contains(&"g0".to_string()));
}
