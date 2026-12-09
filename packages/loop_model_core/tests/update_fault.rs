//! Tests of the update that builds independent faults and the foliations that they act on,
//! with no `JobSource` (spec 019, stage S3).

#![cfg(feature = "recipe")]

pub mod common;

use std::path::Path;
use std::sync::Arc;

use common::recipe_text_raw;
use loop_interpolation_core::StandardFactory;
use loop_model_core::api::{Engine, LoadOptions};
use loop_model_core::error::ModelError;
use loop_model_core::fault::Side;
use loop_model_core::{CellValue, DataTarget, Edit, Relationship, RowEdit};
use serde_json::json;

/// The throw of each fault of this file, in model units.
const THROW: f64 = 100.0;

fn options() -> LoadOptions {
    LoadOptions {
        solved_fields: false,
        threads: 1,
    }
}

/// Make an engine with the real methods and no job source.
fn engine(text: &str) -> Engine {
    Engine::from_recipe_str(text, true, None, Arc::new(StandardFactory), options()).expect("engine")
}

/// Make an engine and do the first update.
fn built(text: &str) -> Engine {
    let mut engine = engine(text);
    engine.update().expect("first update");
    engine
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

fn sorted(mut list: Vec<String>) -> Vec<String> {
    list.sort();
    list
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// The JSON text of a fault with a plane through (500, 500, 500). `normal` and `slip` are
/// unit vectors at right angles. The data has 9 value rows on the plane and 1 normal row.
/// The profile moves the side of the positive normal by `THROW` along the slip vector.
fn fault(name: &str, normal: [f64; 3], slip: [f64; 3]) -> String {
    let center = [500.0, 500.0, 500.0];
    let across = cross(normal, slip);
    let mut rows = Vec::new();
    for s in [-300.0, 0.0, 300.0] {
        for u in [-300.0, 0.0, 300.0] {
            let p: [f64; 3] = std::array::from_fn(|k| center[k] + s * slip[k] + u * across[k]);
            rows.push(json!([p[0], p[1], p[2], 0.0, null, null, null, 0.0]));
        }
    }
    rows.push(json!([
        500.0, 500.0, 500.0, null, normal[0], normal[1], normal[2], 0.0
    ]));
    let entry = json!({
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
            "intermediate_axis": 2000.0,
            "major_axis": 2000.0,
            "minor_axis": 1000.0,
            "interpolatortype": "FDI",
            "points": false,
            "nelements": 1000,
        },
        "data_source": {
            "kind": "inline",
            "dataframe": {
                "columns": ["X", "Y", "Z", "val", "nx", "ny", "nz", "coord"],
                "data": rows,
            },
        },
    });
    entry.to_string()
}

/// A vertical fault on the plane x = 500. Its slip is vertical.
fn fault_a() -> String {
    fault("a", [1.0, 0.0, 0.0], [0.0, 0.0, 1.0])
}

/// A fault on a tilted plane. Its zone crosses the zone of `fault_a`.
fn fault_b() -> String {
    fault("b", [0.0, 0.6, 0.8], [0.0, 0.8, -0.6])
}

/// The data points of a foliation. None is on a plane of a fault of this file.
fn data_points() -> Vec<[f64; 3]> {
    let mut points = Vec::new();
    for x in [100.0, 300.0, 700.0, 900.0] {
        for y in [150.0, 350.0, 650.0, 850.0] {
            for z in [200.0, 500.0, 800.0] {
                points.push([x, y, z]);
            }
        }
    }
    points
}

/// The JSON text of a foliation with the faults `faults` and the method `method`. The value
/// of a row is `value(p)`. The normal rows point up.
fn layered(name: &str, method: &str, faults: &[&str], value: impl Fn([f64; 3]) -> f64) -> String {
    let mut rows = Vec::new();
    for p in data_points() {
        rows.push(json!([p[0], p[1], p[2], value(p), null, null, null]));
        rows.push(json!([p[0], p[1], p[2], null, 0, 0, 1]));
    }
    json!({
        "kind": "foliation",
        "name": name,
        "faults": faults,
        "settings": {"nelements": 1000, "interpolatortype": method},
        "data_source": {
            "kind": "inline",
            "dataframe": {
                "columns": ["X", "Y", "Z", "val", "nx", "ny", "nz"],
                "data": rows,
            },
        },
    })
    .to_string()
}

/// A foliation with the value `z`, the method FDI and the faults `faults`.
fn plain(name: &str, faults: &[&str]) -> String {
    layered(name, "FDI", faults, |p| p[2])
}

fn set_cell(feature: &str, row: usize, column: &str, value: f64) -> Edit {
    Edit::Data {
        target: DataTarget::Feature(feature.to_string()),
        rows: RowEdit::Set {
            row,
            column: column.to_string(),
            value: CellValue::Float(value),
        },
    }
}

fn fault_acts(target: &str, fault: &str) -> Relationship {
    Relationship::FaultActs {
        target: target.to_string(),
        fault: fault.to_string(),
    }
}

/// Move a point through the faults of the model of `engine`, in the order `order`
/// (indices of the chain). This is the restore of the data of a faulted foliation.
fn restore(engine: &Engine, order: &[usize], p: [f64; 3]) -> [f64; 3] {
    let chain = &engine.model().chain;
    let n = chain.faults.len();
    assert!(
        order.iter().all(|&i| i < n),
        "the model has {n} faults, but the order is {order:?}: the update did not build the faults"
    );
    chain.restore(order, p, false, &vec![Side::Free; n], &vec![false; n])
}

/// Build the faults alone. They are the first features of each model of the tests below, so
/// the chain index of a fault is its place in `faults`.
fn solved_faults(faults: &[String]) -> Engine {
    let mut engine = engine(&recipe_text_raw(faults));
    let report = engine.update().expect("update of the faults");
    assert_eq!(
        report.built.len(),
        faults.len(),
        "the update builds each fault: {:?}",
        report.built
    );
    assert_eq!(report.reports.len(), 3 * faults.len());
    engine
}

/// Evaluate a feature at world points.
fn values(engine: &Engine, feature: &str, points: &[[f64; 3]]) -> Vec<f64> {
    let flat: Vec<f64> = points.iter().flatten().copied().collect();
    engine.evaluate_feature(feature, &flat).expect("values")
}

/// A model with the faults of `faults` and one foliation "A" with the data of the unfaulted
/// field at the restored point (value `z` of the restored data point). `order` is the order
/// of the chain, `list` is the list of faults in the recipe of "A".
fn restored_model(
    chain: &Engine,
    faults: &[String],
    list: &[&str],
    order: &[usize],
    method: &str,
) -> Engine {
    let foliation = layered("A", method, list, |p| restore(chain, order, p)[2]);
    let mut features = faults.to_vec();
    features.push(foliation);
    built(&recipe_text_raw(&features))
}

// ---- the first update ----

#[test]
fn s3_first_update_builds_each_fault_once_before_its_foliations() {
    let features = [fault_a(), plain("A", &["a"]), plain("B", &[])];
    let mut engine = engine(&recipe_text_raw(&features));

    let report = engine.update().expect("first update");
    assert_eq!(
        report.built.iter().filter(|n| *n == "a").count(),
        1,
        "the fault is built one time: {:?}",
        report.built
    );
    assert_eq!(sorted(report.built.clone()), names(&["A", "B", "a"]));
    let place = |name: &str| report.built.iter().position(|n| n == name);
    assert!(place("a") < place("A"), "built: {:?}", report.built);
    // 3 reports for the fault, 1 for each foliation.
    assert_eq!(report.reports.len(), 5);
    assert!(report.reports.iter().all(|r| r.converged));
    assert!(report.blocked.is_empty());
    assert!(report.not_built_events.is_empty());
    assert!(engine.stale().is_empty());

    let again = engine.update().expect("second update");
    assert!(again.built.is_empty(), "built again: {:?}", again.built);
    assert!(again.reports.is_empty());
}

#[test]
fn s3_unit_ids_work_with_a_fault() {
    let elements = [
        r#"{"name":"lower","uuid":"u1","id":1,"max_value":300}"#,
        r#"{"name":"upper","uuid":"u2","id":2,"min_value":300}"#,
    ];
    let features = [fault_a(), plain("A", &["a"])];
    let column = format!(
        r#""stratigraphic_column":{{"elements":[{}],"group_mapping":{{"Group_0":"A"}}}}"#,
        elements.join(",")
    );
    let text = recipe_text_raw(&features).replacen(
        r#""stratigraphic_column":{"elements":[],"group_mapping":{}}"#,
        &column,
        1,
    );
    let engine = built(&text);

    let points = [
        [300.0, 500.0, 150.0],
        [300.0, 500.0, 700.0],
        [700.0, 500.0, 150.0],
        [700.0, 500.0, 700.0],
    ];
    let flat: Vec<f64> = points.iter().flatten().copied().collect();
    let ids = engine
        .evaluate_ids(&flat)
        .expect("a fault that the engine builds is no unsupported event");
    assert_eq!(ids.len(), points.len());
    assert!(ids.iter().all(|&id| id == 1 || id == 2), "ids: {ids:?}");
}

// ---- SC-003: what an edit builds ----

#[test]
fn s3_an_edit_builds_the_fault_and_the_foliation_that_it_acts_on() {
    let features = [fault_a(), plain("A", &["a"]), plain("B", &[])];
    let mut engine = built(&recipe_text_raw(&features));

    // An edit of the data of the fault: the fault and "A". "B" has no fault.
    engine.edit(set_cell("a", 0, "Z", 210.0)).expect("edit");
    let report = engine.update().expect("update");
    assert_eq!(sorted(report.built.clone()), names(&["A", "a"]));
    assert_eq!(
        report.reports.len(),
        4,
        "3 for the fault, 1 for the foliation"
    );
    assert!(engine.stale().is_empty());

    // An edit of the data of the unfaulted foliation: only this foliation.
    engine.edit(set_cell("B", 0, "val", 350.0)).expect("edit");
    let report = engine.update().expect("update");
    assert_eq!(report.built, names(&["B"]));
    assert_eq!(report.reports.len(), 1);
}

#[test]
fn s3_an_edit_of_the_data_of_a_faulted_foliation_builds_only_this_foliation() {
    let features = [fault_a(), plain("A", &["a"]), plain("B", &[])];
    let mut engine = built(&recipe_text_raw(&features));

    engine.edit(set_cell("A", 0, "val", 350.0)).expect("edit");
    let report = engine.update().expect("update");
    assert_eq!(report.built, names(&["A"]));
    assert_eq!(report.reports.len(), 1);
}

#[test]
fn s3_a_fault_added_to_or_removed_from_a_foliation_builds_this_foliation_only() {
    let features = [fault_a(), plain("A", &[]), plain("B", &["a"])];
    let mut engine = built(&recipe_text_raw(&features));
    let before = engine
        .evaluate_feature("A", &[300.0, 500.0, 500.0, 700.0, 500.0, 500.0])
        .expect("values");

    engine
        .edit(Edit::AddRelationship(fault_acts("A", "a")))
        .expect("add");
    let report = engine.update().expect("update");
    assert_eq!(report.built, names(&["A"]), "the fault is not solved again");
    assert_eq!(report.reports.len(), 1);
    let order = engine.instructions("A").expect("instructions").order;
    assert_eq!(order.len(), 1, "the fault acts on A now");
    let after = engine
        .evaluate_feature("A", &[300.0, 500.0, 500.0, 700.0, 500.0, 500.0])
        .expect("values");
    assert_ne!(before, after, "the fault changes the field of A");

    engine
        .edit(Edit::RemoveRelationship(fault_acts("A", "a")))
        .expect("remove");
    let report = engine.update().expect("update");
    assert_eq!(report.built, names(&["A"]));
    assert!(
        engine
            .instructions("A")
            .expect("instructions")
            .order
            .is_empty()
    );
}

// ---- instructions of a faulted foliation ----

#[track_caller]
fn assert_not_built(result: Result<loop_model_core::model::build::Job, ModelError>, fault: &str) {
    match result {
        Err(ModelError::Instructions { reason, .. }) => assert!(
            reason.contains(&format!("fault {fault} is not built; call update")),
            "reason: {reason}"
        ),
        other => panic!("an error is expected, found {:?}", other.map(|_| ())),
    }
}

#[test]
fn s3_instructions_of_a_foliation_need_built_faults() {
    let features = [fault_a(), plain("A", &["a"])];
    let mut engine = engine(&recipe_text_raw(&features));

    // No update yet: the fault has no field.
    assert_not_built(engine.instructions("A"), "a");

    engine.update().expect("update");
    let job = engine.instructions("A").expect("instructions");
    assert_eq!(job.order.len(), 1);
    assert_eq!(job.vector_order, job.order);

    // An edit of the fault makes it stale until the next update.
    engine.edit(set_cell("a", 0, "Z", 210.0)).expect("edit");
    assert!(engine.stale().contains(&"a".to_string()));
    assert_not_built(engine.instructions("A"), "a");

    engine.update().expect("update");
    engine.instructions("A").expect("instructions");
}

// ---- SC-006: the throw of a faulted PLI or P2 foliation ----

#[test]
fn s3_a_faulted_foliation_differs_by_the_throw_across_the_fault() {
    for method in ["PLI", "P2"] {
        let faults = [fault_a()];
        let chain = solved_faults(&faults);
        let engine = restored_model(&chain, &faults, &["a"], &[0], method);

        for z in [300.0, 500.0, 650.0] {
            let v = values(&engine, "A", &[[300.0, 500.0, z], [700.0, 500.0, z]]);
            let jump = (v[1] - v[0]).abs();
            assert!(
                (jump - THROW).abs() < 1e-2,
                "{method} at z = {z}: the 2 sides differ by {jump}, the throw is {THROW}"
            );
        }
    }
}

// ---- SC-007: the order of 2 faults ----

#[test]
fn s3_the_order_of_the_faults_of_a_foliation_is_the_order_of_its_list() {
    let faults = [fault_a(), fault_b()];
    let chain = solved_faults(&faults);
    // The fault "a" moves the points with x > 500 by the throw along z. It moves the
    // points of each probe to the other side of the plane of "b" in 1 of the 2 orders.
    let probes = [[700.0, 540.0, 500.0], [700.0, 460.0, 500.0]];

    let mut expected = Vec::new();
    let mut found = Vec::new();
    for (list, order) in [(["a", "b"], [0, 1]), (["b", "a"], [1, 0])] {
        let engine = restored_model(&chain, &faults, &list, &order, "PLI");
        assert_eq!(
            engine.instructions("A").expect("instructions").order,
            order,
            "the order follows the list {list:?}"
        );
        // The unfaulted field is `z`: its value is the height of the restored point.
        let wanted: Vec<f64> = probes
            .iter()
            .map(|&p| restore(&chain, &order, p)[2])
            .collect();
        let actual = values(&engine, "A", &probes);
        for (i, (a, w)) in actual.iter().zip(&wanted).enumerate() {
            assert!(
                (a - w).abs() < 1e-2,
                "{list:?}, probe {i}: the value is {a}, the restored point gives {w}"
            );
        }
        expected.push(wanted);
        found.push(actual);
    }
    // The 2 orders give a different value at 1 probe at least.
    let differ = (0..probes.len()).any(|i| (found[0][i] - found[1][i]).abs() > 1.0);
    assert!(differ, "the 2 orders give the same values: {found:?}");
    let differ = (0..probes.len()).any(|i| (expected[0][i] - expected[1][i]).abs() > 1.0);
    assert!(differ, "the restore gives the same points: {expected:?}");
}

// ---- SC-008: the golden case `an_fault_throw` ----

#[test]
fn s3_an_fault_throw_builds_from_the_recipe_to_values() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/model_golden/cases/an_fault_throw/recipe.yaml");
    let mut engine = Engine::from_recipe_file(&path, Arc::new(StandardFactory), options())
        .expect("engine of the golden recipe");

    let report = engine.update().expect("update");
    assert_eq!(sorted(report.built.clone()), names(&["fault", "strati"]));
    assert_eq!(report.reports.len(), 4);
    assert!(report.blocked.is_empty());

    // The layers are `z` in the restored space. The fault moves the right side by 100 along
    // the slip vector (0.5, 0, -0.866), so the vertical throw is 86.6.
    let throw = THROW * 0.75_f64.sqrt();
    for z in [200.0, 250.0, 300.0] {
        let v = values(&engine, "strati", &[[300.0, 500.0, z], [700.0, 500.0, z]]);
        let jump = (v[1] - v[0]).abs();
        assert!(
            (jump - throw).abs() < 5.0,
            "at z = {z}: the 2 sides differ by {jump}, the throw is {throw}"
        );
    }
}
