#![cfg(feature = "recipe")]
//! Tests of the unconformities that the model builds (specs 018 and 020).
//!
//! The `probe_` tests check that the Rust solve of the base `strati2` converges. The `us1_`
//! tests use flat foliations, where the value is `z - level`, and these rules:
//! - A cut with `keep: below` keeps a source value <= v. With `keep: above` it keeps >= v.
//! - An erosional base keeps values >= its value. An onlap base keeps values <= its value.
//! - Both sides keep a point on the value (`model_eval.rs` has the test of this rule).
//!
//! Thus the surface of a source at the value `v` is at `z = level + v`.
//!
//! A version 3 recipe has no `unconformities` list. A test with hand-written features gives
//! the restriction of a base as a cut of the feature by itself (`own`). A test with unit ids
//! writes a version 2 text and converts it (`converted`).
//!
//! The `us2_` tests edit a built model and check the update. The tests of the edits of the
//! history are in `history_edit.rs` and in this file (spec 020, T047).
//!
//! The `save_` tests save a built model with its solved fields and load it again.

pub mod common;

use common::recipe_text_raw;
use common::v3::v3_recipe;
use loop_common_core::error::CoreError;
use loop_common_core::factory::{MethodFactory, SupportSpec};
use loop_common_core::interpolator::Interpolator;
use loop_interpolation_core::StandardFactory;
use loop_model_core::data::{CellValue, DataTarget};
use loop_model_core::edit::HistoryEdit;
use loop_model_core::error::ModelError;
use loop_model_core::fault::Region;
use loop_model_core::history::HistoryEvent;
use loop_model_core::mesh::field::{FieldEval, SupportField};
use loop_model_core::recipe::{CutEntry, Feature, Keep};
use loop_model_core::{
    Edit, Effect, LoadOptions, Model, Relationship, RowEdit, SettingsBlock, UpdateReport,
};
use std::io::Read;
use std::path::Path;
use std::sync::Arc;

/// Load the golden case `case` as a version 3 model with the real methods.
fn load_case(case: &str) -> Model {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/model_golden/cases")
        .join(case)
        .join("recipe.yaml");
    let options = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    Model::from_recipe_file(&v3_recipe(&path), Arc::new(StandardFactory), options).unwrap()
}

/// Update the converted golden case and check the solve of each foliation.
fn probe(case: &str) {
    let mut engine = load_case(case);

    let report = engine.update().unwrap();

    let i = report.built.iter().position(|n| n == "strati2").unwrap();
    assert_eq!(report.reports.len(), report.built.len());
    assert!(report.reports.iter().all(|r| r.converged));
    // Use `--nocapture` to see these numbers.
    println!(
        "{case}: strati2 iterations={} nodes={} residual={:e}",
        report.reports[i].iterations,
        engine.instructions("strati2").unwrap().grid.n_nodes(),
        report.reports[i].residual,
    );
}

#[test]
fn probe_ex_basic_4() {
    probe("ex_basic_4_multiple_groups");
}

#[test]
fn probe_ex_basic_5() {
    probe("ex_basic_5_using_stratigraphic_column");
}

// ---------------------------------------------------------------- user story 1

/// The JSON text of a foliation with flat layers: the value is `z - level` and the normal
/// points up. The method is FDI. `extra` is the JSON text of more keys, each with a leading
/// comma.
fn flat(name: &str, level: f64, extra: &str) -> String {
    let mut data = Vec::new();
    for x in [100.0, 500.0, 900.0] {
        for y in [100.0, 500.0, 900.0] {
            for z in [200.0, 500.0, 800.0] {
                data.push(format!("[{x},{y},{z},{},null,null,null]", z - level));
                data.push(format!("[{x},{y},{z},null,0,0,1]"));
            }
        }
    }
    format!(
        concat!(
            r#"{{"kind":"foliation","name":"{}","settings":{{"nelements":1000}},"#,
            r#""data_source":{{"kind":"inline","dataframe":{{"#,
            r#""columns":["X","Y","Z","val","vx","vy","vz"],"data":[{}]}}}}{}}}"#
        ),
        name,
        data.join(","),
        extra
    )
}

/// The same foliation as `flat`, with a different method and number of elements.
fn flat_method(name: &str, level: f64, extra: &str, method: &str, nelements: u32) -> String {
    flat(name, level, extra).replacen(
        r#""nelements":1000"#,
        &format!(r#""interpolatortype":"{method}","nelements":{nelements}"#),
        1,
    )
}

/// A fault entry with data: 9 points on the plane x = 500, a normal row and a slip row.
/// `extra` is more JSON keys, with a comma at the start.
fn fault_with(name: &str, extra: &str) -> String {
    let mut rows = Vec::new();
    for y in [100.0, 500.0, 900.0] {
        for z in [200.0, 500.0, 800.0] {
            rows.push(format!("[500,{y},{z},0,null,null,null,0]"));
        }
    }
    rows.push("[500,500,500,null,1,0,0,0]".to_string());
    rows.push("[500,500,500,null,0,0,1,1]".to_string());
    format!(
        concat!(
            r#"{{"kind":"fault","name":"{}","displacement":50.0,"#,
            r#""data_source":{{"kind":"inline","dataframe":{{"#,
            r#""columns":["X","Y","Z","val","vx","vy","vz","coord"],"data":[{}]}}}}{}}}"#
        ),
        name,
        rows.join(","),
        extra
    )
}

/// A fault entry with data and no link.
fn fault(name: &str) -> String {
    fault_with(name, "")
}

/// The `cut_by` key of a feature, with a leading comma. Each cut is (source, keep, value).
fn cut_by(cuts: &[(&str, &str, f64)]) -> String {
    let entries: Vec<String> = cuts
        .iter()
        .map(|(source, keep, value)| {
            format!(r#"{{"feature":"{source}","keep":"{keep}","value":{value:?}}}"#)
        })
        .collect();
    format!(r#","cut_by":[{}]"#, entries.join(","))
}

/// Add the restriction of each base of `list` to the version 3 recipe text. Each entry is
/// (base, type, value). A version 3 recipe has no list of unconformities. The base gets a cut
/// by itself: an erosional base keeps values >= its value and an onlap base keeps values <=
/// its value.
fn with_unconformities(text: &str, list: &[(&str, &str, f64)]) -> String {
    let mut recipe: serde_json::Value = serde_json::from_str(text).expect("recipe text");
    let features = recipe["model"]["features"]
        .as_array_mut()
        .expect("features");
    for (base, kind, value) in list {
        let keep = match *kind {
            "erosional" => "above",
            "onlap" => "below",
            other => panic!("unknown type {other}"),
        };
        let feature = features
            .iter_mut()
            .find(|f| f["name"] == *base)
            .expect("the base is a feature");
        let cuts = feature
            .as_object_mut()
            .expect("a feature entry")
            .entry("cut_by")
            .or_insert_with(|| serde_json::json!([]));
        cuts.as_array_mut()
            .expect("cut_by")
            .push(serde_json::json!({"feature": base, "keep": keep, "value": value}));
    }
    recipe.to_string()
}

/// Set the history of the version 3 recipe text. `events` is the JSON text of the events.
fn with_history(text: &str, events: serde_json::Value) -> String {
    let mut recipe: serde_json::Value = serde_json::from_str(text).expect("recipe text");
    recipe["model"]["history"] = events;
    recipe.to_string()
}

/// The history event of a unit with a thickness and an id. `group` is the group block that
/// starts a group: the name of the group and its base value. The function of the group is a
/// feature with the name of the group.
fn unit_event(
    name: &str,
    id: i64,
    thickness: f64,
    group: Option<(&str, f64)>,
) -> serde_json::Value {
    let mut event = serde_json::json!({
        "kind": "unit", "name": name, "id": id, "thickness": thickness
    });
    if let Some((group, base_value)) = group {
        event["group"] = serde_json::json!({
            "name": group,
            "settings": {"nelements": 1000},
            "mode": "values",
            "base_value": base_value
        });
    }
    event
}

/// The rows of the table of the model for the unit `unit`, with flat layers: the value is
/// `z - level` and the normal points up. These are the data of `flat`, as `value` and
/// `orientation` rows.
fn flat_rows(unit: &str, level: f64) -> Vec<serde_json::Value> {
    let mut rows = Vec::new();
    for x in [100.0, 500.0, 900.0] {
        for y in [100.0, 500.0, 900.0] {
            for z in [200.0, 500.0, 800.0] {
                let value = z - level;
                rows.push(serde_json::json!([
                    unit, "value", x, y, z, value, null, null, null
                ]));
                rows.push(serde_json::json!([
                    unit,
                    "orientation",
                    x,
                    y,
                    z,
                    null,
                    0,
                    0,
                    1
                ]));
            }
        }
    }
    rows
}

/// Set the table of the model of the version 3 recipe text. `rows` has the rows of
/// `flat_rows`.
fn with_table(text: &str, rows: Vec<serde_json::Value>) -> String {
    let mut recipe: serde_json::Value = serde_json::from_str(text).expect("recipe text");
    recipe["model"]["data_source"] = serde_json::json!({
        "kind": "inline",
        "dataframe": {
            "columns": ["unit", "kind", "X", "Y", "Z", "val", "vx", "vy", "vz"],
            "data": rows
        }
    });
    recipe.to_string()
}

/// The history event of an unconformity.
fn unconformity_event(name: &str, kind: &str) -> serde_json::Value {
    serde_json::json!({"kind": "unconformity", "name": name, "type": kind})
}

/// The history that makes a fault event for each fault of `names`.
fn fault_events(names: &[&str]) -> serde_json::Value {
    names
        .iter()
        .map(|n| serde_json::json!({"kind": "fault", "feature": n}))
        .collect()
}

/// Make an engine with the real methods and no job source.
fn engine(text: &str) -> Model {
    let options = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    let text = common::v3::scalar_frames(text);
    Model::from_recipe_str(&text, true, None, Arc::new(StandardFactory), options).expect("engine")
}

/// Make an engine, run its first update and check that no foliation is blocked.
fn built(text: &str) -> (Model, UpdateReport) {
    let mut engine = engine(text);
    let report = engine.update().expect("update");
    assert!(report.blocked.is_empty(), "blocked: {:?}", report.blocked);
    (engine, report)
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

fn sorted(mut list: Vec<String>) -> Vec<String> {
    list.sort();
    list
}

/// Points on the vertical line through the middle of the box, as 3n values.
fn column_points(z: &[f64]) -> Vec<f64> {
    z.iter().flat_map(|&z| [450.0, 550.0, z]).collect()
}

/// Points at 9 places in x and y for each level, as 3n values.
fn lattice(z: &[f64]) -> Vec<f64> {
    let mut points = Vec::new();
    for x in [150.0, 450.0, 850.0] {
        for y in [150.0, 550.0, 850.0] {
            points.extend(z.iter().flat_map(|&z| [x, y, z]));
        }
    }
    points
}

/// The levels of the checks. Each one is 50 or more from each surface that a test uses.
const LEVELS: [f64; 6] = [100.0, 250.0, 420.0, 580.0, 750.0, 900.0];

/// Check a flat feature at the lattice of `LEVELS`. Where `keep(z)` is true, the value is
/// `z - level`. At each other point there is no value.
fn assert_extent(engine: &Model, feature: &str, level: f64, keep: impl Fn(f64) -> bool) {
    let points = lattice(&LEVELS);
    let values = engine.evaluate_feature(feature, &points).expect("values");
    assert_eq!(values.len(), points.len() / 3);
    for (p, v) in points.as_chunks::<3>().0.iter().zip(values) {
        if keep(p[2]) {
            assert!((v - (p[2] - level)).abs() < 1.0, "{feature} at {p:?}: {v}");
        } else {
            assert!(v.is_nan(), "{feature} at {p:?} must have no value: {v}");
        }
    }
}

#[test]
fn us1_an_onlap_base_keeps_below_and_its_cut_keeps_above_with_unit_ids() {
    // The value of each foliation is z. The surface is at z = 500: the top of the group of
    // "base" (300 + 200) and the base value of the group of "cover". The relations come from
    // the history.
    let rows = [flat_rows("b1", 0.0), flat_rows("c1", 0.0)].concat();
    let history = with_history(
        &with_table(&recipe_text_raw(&[]), rows),
        serde_json::json!([
            unit_event("b1", 1, 300.0, Some(("base", 0.0))),
            unit_event("b2", 2, 200.0, None),
            unconformity_event("unc", "onlap"),
            unit_event("c1", 3, 100.0, Some(("cover", 500.0))),
            unit_event("c2", 4, 100.0, None),
        ]),
    );
    let (engine, report) = built(&history);
    assert_eq!(sorted(report.built), names(&["base", "cover"]));
    assert!(report.not_built_events.is_empty());

    assert_extent(&engine, "base", 0.0, |z| z <= 500.0);
    assert_extent(&engine, "cover", 0.0, |z| z >= 500.0);
    // z = 150 and 400: "cover" has no value, so the base gives 1 and 2. z = 550 and 650:
    // the base has no value and "cover" gives 3 and 4. z = 850: the top unit is open above.
    // Spec 020: the version 2 column had gaps between its units. The units of a history have
    // none. Thus z = 550 gives 3 (it was -1) and z = 850 gives 4 (open above).
    let points = column_points(&[150.0, 400.0, 550.0, 650.0, 850.0]);
    let ids = engine.evaluate_ids(&points).expect("ids");
    assert_eq!(ids, vec![1, 2, 3, 4, 4]);
}

#[test]
fn us1_an_erosional_base_keeps_above_and_its_cut_keeps_below_with_unit_ids() {
    // The value of each foliation is z. The surface is at z = 500. The relations come from
    // the history.
    let rows = [flat_rows("o1", 0.0), flat_rows("b1", 0.0)].concat();
    let history = with_history(
        &with_table(&recipe_text_raw(&[]), rows),
        serde_json::json!([
            unit_event("o1", 1, 300.0, Some(("old", 0.0))),
            unit_event("o2", 2, 200.0, None),
            unconformity_event("unc", "erode"),
            unit_event("b1", 3, 100.0, Some(("base", 500.0))),
            unit_event("b2", 4, 100.0, None),
        ]),
    );
    let (engine, report) = built(&history);
    assert_eq!(sorted(report.built), names(&["base", "old"]));
    assert!(report.not_built_events.is_empty());

    assert_extent(&engine, "base", 0.0, |z| z >= 500.0);
    assert_extent(&engine, "old", 0.0, |z| z <= 500.0);
    // z = 150 and 400: the base has no value, so "old" gives 1 and 2. z = 550 and 650: "old"
    // has no value and the base gives 3 and 4. z = 850: the top unit is open above.
    // Spec 020: the units of a history have no gaps. Thus z = 550 gives 3 (it was -1) and
    // z = 850 gives 4 (open above).
    let points = column_points(&[150.0, 400.0, 550.0, 650.0, 850.0]);
    let ids = engine.evaluate_ids(&points).expect("ids");
    assert_eq!(ids, vec![1, 2, 3, 4, 4]);
}

#[test]
fn us1_a_list_entry_with_no_cut_restricts_only_the_base() {
    let features = [
        // Value z - 100: the value 200 is at z = 300.
        flat("eroding", 100.0, ""),
        // Value z - 500: the value 200 is at z = 700.
        flat("onlapping", 500.0, ""),
        flat("free", 0.0, ""),
    ];
    let list = [
        ("eroding", "erosional", 200.0),
        ("onlapping", "onlap", 200.0),
    ];
    let (engine, _) = built(&with_unconformities(&recipe_text_raw(&features), &list));

    assert_extent(&engine, "eroding", 100.0, |z| z >= 300.0);
    assert_extent(&engine, "onlapping", 500.0, |z| z <= 700.0);
    // No cut and no entry: the feature keeps each point.
    assert_extent(&engine, "free", 0.0, |_| true);
}

#[test]
fn us1_a_cut_with_no_list_entry_applies() {
    let features = [
        // Value z - 100: the value 200 is at z = 300.
        flat("source", 100.0, ""),
        flat("above", 0.0, &cut_by(&[("source", "above", 200.0)])),
        flat("below", 0.0, &cut_by(&[("source", "below", 200.0)])),
    ];
    let (engine, report) = built(&recipe_text_raw(&features));
    assert!(report.not_built_events.is_empty());

    assert_extent(&engine, "above", 0.0, |z| z >= 300.0);
    assert_extent(&engine, "below", 0.0, |z| z <= 300.0);
    // A cut does not restrict its source. Only a list entry does.
    assert_extent(&engine, "source", 100.0, |_| true);
}

#[test]
fn us1_a_feature_with_2_cuts_has_values_only_where_both_keep_it() {
    let cuts = cut_by(&[("lower", "above", 300.0), ("upper", "below", 700.0)]);
    let features = [
        flat("lower", 0.0, ""),
        flat("upper", 0.0, ""),
        flat("between", 0.0, &cuts),
    ];
    let (engine, _) = built(&recipe_text_raw(&features));

    assert_extent(&engine, "between", 0.0, |z| (300.0..=700.0).contains(&z));
}

#[test]
fn us1_a_cut_that_leaves_no_value_is_not_an_error() {
    // The value of the source is z. It is never 5000 or more in the box.
    let features = [
        flat("source", 0.0, ""),
        flat("empty", 0.0, &cut_by(&[("source", "above", 5000.0)])),
    ];
    let (engine, report) = built(&recipe_text_raw(&features));
    assert_eq!(sorted(report.built), names(&["empty", "source"]));

    assert_extent(&engine, "empty", 0.0, |_| false);
}

#[test]
fn us1_a_cut_reads_the_raw_field_of_its_source() {
    // "m" has no value above z = 500. "low" keeps "m" <= 700, which is z <= 700. Thus
    // "low" has values from 500 to 700, where "m" has none.
    let features = [
        flat("top", 0.0, ""),
        flat("m", 0.0, &cut_by(&[("top", "below", 500.0)])),
        flat("low", 0.0, &cut_by(&[("m", "below", 700.0)])),
    ];
    let (engine, _) = built(&recipe_text_raw(&features));
    assert_extent(&engine, "m", 0.0, |z| z <= 500.0);
    assert_extent(&engine, "low", 0.0, |z| z <= 700.0);

    // The same rule for a base restriction: "base" has no value below z = 500, and "old"
    // keeps "base" <= 700, also below z = 500.
    let features = [
        flat("base", 0.0, ""),
        flat("old", 0.0, &cut_by(&[("base", "below", 700.0)])),
    ];
    let text = with_unconformities(&recipe_text_raw(&features), &[("base", "erosional", 500.0)]);
    let (engine, _) = built(&text);
    assert_extent(&engine, "base", 0.0, |z| z >= 500.0);
    assert_extent(&engine, "old", 0.0, |z| z <= 700.0);
}

/// A gradient is NaN at each point where the value is NaN. At each other point the gradient
/// is (0, 0, 1).
#[test]
fn us1_a_gradient_is_nan_where_the_value_is_nan() {
    let features = [
        flat("base", 0.0, ""),
        flat("old", 0.0, &cut_by(&[("base", "below", 500.0)])),
    ];
    let text = with_unconformities(&recipe_text_raw(&features), &[("base", "erosional", 500.0)]);
    let (engine, _) = built(&text);

    // The values: "base" keeps z >= 500 and "old" keeps z <= 500.
    assert_extent(&engine, "base", 0.0, |z| z >= 500.0);
    assert_extent(&engine, "old", 0.0, |z| z <= 500.0);

    let points = lattice(&LEVELS);
    let points = points.as_chunks::<3>().0;
    for (feature, keeps_above) in [("base", true), ("old", false)] {
        let gradients = engine
            .evaluate_gradients(feature, points)
            .expect("gradients");
        assert_eq!(gradients.len(), points.len());
        for (p, g) in points.iter().zip(gradients) {
            if (p[2] > 500.0) == keeps_above {
                for (found, expected) in g.iter().zip([0.0, 0.0, 1.0]) {
                    assert!((found - expected).abs() < 0.01, "{feature} at {p:?}: {g:?}");
                }
            } else {
                assert!(g.iter().all(|c| c.is_nan()), "{feature} at {p:?}: {g:?}");
            }
        }
    }
}

/// Build an erosional base and a foliation that it cuts. Each argument is (method,
/// nelements). The value of the base is `z - 400`, so the unconformity value 100 is at
/// z = 500.
fn check_mesh_methods(base: (&str, u32), cut: (&str, u32)) {
    let cuts = cut_by(&[("base", "below", 100.0)]);
    let features = [
        flat_method("base", 400.0, "", base.0, base.1),
        flat_method("old", 0.0, &cuts, cut.0, cut.1),
    ];
    let text = with_unconformities(&recipe_text_raw(&features), &[("base", "erosional", 100.0)]);
    let (engine, report) = built(&text);
    assert_eq!(sorted(report.built), names(&["base", "old"]));
    assert!(report.not_built_events.is_empty());

    // The levels are 80 or more from the surface. The cut foliation has no value above it.
    assert_extent(&engine, "old", 0.0, |z| z < 500.0);
    assert_extent(&engine, "base", 400.0, |z| z > 500.0);
}

#[test]
fn us1_a_pli_base_cuts_a_p2_foliation() {
    check_mesh_methods(("PLI", 500), ("P2", 50));
}

#[test]
fn us1_a_p2_base_cuts_a_pli_foliation() {
    check_mesh_methods(("P2", 50), ("PLI", 500));
}

#[test]
fn us1_a_blocked_base_blocks_a_chain_of_2_cuts() {
    // The fault "f" has a link to the fold frame "g", so it is blocked. It blocks "base". "base" cuts "m",
    // and "m" cuts "n". "ok" has a cut from a foliation that is not blocked.
    let on_base = cut_by(&[("base", "below", 500.0)]);
    let on_m = cut_by(&[("m", "below", 500.0)]);
    let on_free = cut_by(&[("free", "below", 500.0)]);
    let features = [
        fault_with("f", r#","regions":[{"kind":"positive","feature":"g"}]"#),
        r#"{"kind":"fold_frame","name":"g","regions":[{"kind":"positive","feature":"free"}]}"#
            .to_string(),
        // The sources come last. Thus one pass of the blocked rule is not sufficient.
        flat("n", 0.0, &on_m),
        flat("m", 0.0, &on_base),
        flat("base", 0.0, r#","faults":["f"]"#),
        flat("free", 0.0, ""),
        flat("ok", 0.0, &on_free),
    ];
    let text = with_unconformities(&recipe_text_raw(&features), &[("base", "erosional", 500.0)]);
    let mut engine = engine(&with_history(&text, fault_events(&["f"])));

    let report = engine.update().expect("update");
    assert_eq!(sorted(report.blocked), names(&["base", "g", "m", "n"]));
    assert_eq!(sorted(report.built), names(&["free", "ok"]));
    assert_extent(&engine, "ok", 0.0, |z| z <= 500.0);
}

#[test]
fn us1_a_cut_by_a_fold_frame_is_blocked_and_a_folded_base_is_not() {
    // The coordinate of a fold frame is not a foliation: a cut by it is blocked. "folded" has
    // a fold with a frame that is not blocked, so it is not blocked as a base of a cut.
    // The fold frame has data: coordinate 0 is the value x - 500, with a gradient for each
    // coordinate. A fold frame with no data is an error.
    let mut rows = Vec::new();
    for x in [100.0, 300.0, 500.0, 700.0, 900.0] {
        for y in [100.0, 500.0, 900.0] {
            rows.push(format!("[{x},{y},500,{},null,null,null,0]", x - 500.0));
        }
    }
    for y in [100.0, 500.0, 900.0] {
        rows.push(format!("[500,{y},500,null,1,0,0,0]"));
        rows.push(format!("[500,{y},500,null,0,1,0,1]"));
    }
    let frame = format!(
        concat!(
            r#"{{"kind":"fold_frame","name":"fr","settings":{{"nelements":1000}},"#,
            r#""data_source":{{"kind":"inline","dataframe":{{"#,
            r#""columns":["X","Y","Z","val","vx","vy","vz","coord"],"data":[{}]}}}}}}"#
        ),
        rows.join(",")
    );
    let features = [
        frame,
        flat("by_frame", 0.0, &cut_by(&[("fr", "below", 0.0)])),
        flat("folded", 0.0, r#","fold":{"fold_frame":"fr"}"#),
        flat("on_folded", 0.0, &cut_by(&[("folded", "below", 500.0)])),
    ];
    let mut engine = engine(&recipe_text_raw(&features));

    let report = engine.update().expect("update");
    assert_eq!(report.blocked, names(&["by_frame"]));
    assert!(!report.blocked.contains(&"folded".to_string()));
    assert!(!report.blocked.contains(&"on_folded".to_string()));
}

#[test]
fn us1_a_cut_from_a_fault_blocks_the_foliation() {
    // "ok" has a cut from a foliation: it is not blocked.
    let features = [
        fault("f"),
        flat("a", 0.0, &cut_by(&[("f", "below", 0.0)])),
        flat("source", 0.0, ""),
        flat("ok", 0.0, &cut_by(&[("source", "below", 500.0)])),
    ];
    let text = with_history(&recipe_text_raw(&features), fault_events(&["f"]));
    let mut engine = engine(&text);

    let report = engine.update().expect("update");
    assert_eq!(report.blocked, names(&["a"]));
    // The fault "f" has no link, so the engine builds it.
    assert_eq!(sorted(report.built), names(&["f", "ok", "source"]));
    assert_extent(&engine, "ok", 0.0, |z| z <= 500.0);
    assert!(
        engine
            .evaluate_feature("a", &column_points(&[500.0]))
            .is_err(),
        "a blocked foliation has no values"
    );
}

#[test]
fn us1_a_cut_of_a_fault_stays_an_unsupported_event() {
    // The unconformity truncates the fault "f". Thus the history gives the fault a cut by
    // "cover". A fault with a cut is an event that the engine cannot build only if it is
    // blocked. So "f" has a link to "g" (spec 019).
    let rows = [flat_rows("b1", 0.0), flat_rows("c1", 0.0)].concat();
    let events = serde_json::json!([
        unit_event("b1", 1, 500.0, Some(("base", 0.0))),
        {"kind": "fault", "feature": "f", "acts_on": []},
        {"kind": "unconformity", "name": "unc", "type": "erode", "truncates": ["f"]},
        unit_event("c1", 2, 100.0, Some(("cover", 500.0))),
    ]);
    let features = [
        fault_with("f", r#","regions":[{"kind":"positive","feature":"g"}]"#),
        r#"{"kind":"fold_frame","name":"g","regions":[{"kind":"positive","feature":"base"}]}"#
            .to_string(),
    ];
    let text = with_table(&recipe_text_raw(&features), rows);
    let mut engine = engine(&with_history(&text, events));
    let report = engine.update().expect("update");
    // The fold frame "g" has a region, so it is blocked.
    assert_eq!(report.blocked, names(&["g"]));
    assert_eq!(sorted(report.built), names(&["base", "cover"]));
    // The unconformity of "base" is supported. The blocked fault and fold frame are not.
    assert_eq!(sorted(report.not_built_events), names(&["f", "g"]));

    match engine.evaluate_ids(&column_points(&[500.0])) {
        Err(ModelError::UnsupportedEvents { events }) => {
            assert_eq!(sorted(events), names(&["f", "g"]));
        }
        other => panic!("UnsupportedEvents is expected, found {other:?}"),
    }
    let dir = std::env::temp_dir().join(format!("loop_unconformity_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("folder");
    let saved = engine.save_with_fields(&dir.join("m.json"));
    std::fs::remove_dir_all(&dir).expect("remove");
    // The save gives `Blocked` for a blocked fault (spec 019): the blocked rule comes first.
    match saved {
        Err(ModelError::Blocked { features }) => {
            assert_eq!(sorted(features), names(&["f", "g"]));
        }
        other => panic!("Blocked is expected, found {other:?}"),
    }
}

#[test]
fn us1_a_blocked_base_stays_an_unsupported_event() {
    // The region of a fold frame blocks "base". A region is not an event. Thus only the
    // unconformity of "base" can be an unsupported event. The fold frame "fr" has a region,
    // so it is blocked too.
    let regions = r#","regions":[{"kind":"positive","feature":"fr"}]"#;
    let frame =
        r#"{"kind":"fold_frame","name":"fr","regions":[{"kind":"positive","feature":"free"}]}"#;
    let features = [
        flat("free", 0.0, ""),
        frame.to_string(),
        flat("base", 0.0, regions),
    ];
    let text = with_unconformities(&recipe_text_raw(&features), &[("base", "erosional", 500.0)]);
    let mut engine = engine(&text);

    let report = engine.update().expect("update");
    assert_eq!(sorted(report.blocked), names(&["base", "fr"]));
    assert_eq!(report.built, names(&["free"]));
    assert_eq!(sorted(report.not_built_events), names(&["base", "fr"]));
    match engine.evaluate_ids(&column_points(&[500.0])) {
        Err(ModelError::UnsupportedEvents { events }) => {
            assert_eq!(sorted(events), names(&["base", "fr"]))
        }
        other => panic!("UnsupportedEvents is expected, found {other:?}"),
    }
    // The save checks the blocked foliations before the events. It stops before it writes.
    let path = std::env::temp_dir().join("loop_unconformity_blocked_base.json");
    match engine.save_with_fields(&path) {
        Err(ModelError::Blocked { features }) => {
            assert_eq!(sorted(features), names(&["base", "fr"]))
        }
        other => panic!("Blocked is expected, found {other:?}"),
    }
}

/// The flat data gives a linear field with each method. Thus a failure of a different test
/// with PLI or P2 is not a failure of its data. This test has no cut.
#[test]
fn us1_flat_data_gives_a_flat_field_with_each_method() {
    let features = [
        flat("fdi", 100.0, ""),
        flat_method("pli", 400.0, "", "PLI", 500),
        flat_method("p2", 400.0, "", "P2", 50),
    ];
    let (engine, _) = built(&recipe_text_raw(&features));

    assert_extent(&engine, "fdi", 100.0, |_| true);
    assert_extent(&engine, "pli", 400.0, |_| true);
    assert_extent(&engine, "p2", 400.0, |_| true);
}

// ---------------------------------------------------------------- user story 2

/// The model of the edit tests. The value of "old" and of "base" is `z`. With `listed`, "base"
/// has an erosional restriction at 500: a cut of "base" by itself (keep above 500). With
/// `cut`, "base" cuts "old" (keep below 500). The unit ids are not checked here: a version 3
/// recipe has no column in a text with no history.
fn edit_model(listed: bool, cut: bool) -> String {
    let cuts = if cut {
        cut_by(&[("base", "below", 500.0)])
    } else {
        String::new()
    };
    let features = [flat("old", 0.0, &cuts), flat("base", 0.0, "")];
    let text = recipe_text_raw(&features);
    if listed {
        with_unconformities(&text, &[("base", "erosional", 500.0)])
    } else {
        text
    }
}

/// The expected state of the model of `edit_model`.
struct State {
    /// The level of "base": its value is `z - base_level`.
    base_level: f64,
    /// True at each `z` where "base" has a value.
    base: fn(f64) -> bool,
    /// True at each `z` where "old" has a value.
    old: fn(f64) -> bool,
}

/// "base" keeps z >= 500 and "old" keeps z <= 500.
const LISTED_AND_CUT: State = State {
    base_level: 0.0,
    base: |z| z >= 500.0,
    old: |z| z <= 500.0,
};

/// No cut: "old" keeps each point. "base" keeps z >= 500.
const LISTED_ONLY: State = State {
    base_level: 0.0,
    base: |z| z >= 500.0,
    old: |_| true,
};

fn assert_state(engine: &Model, state: &State) {
    assert_extent(engine, "base", state.base_level, state.base);
    assert_extent(engine, "old", 0.0, state.old);
}

/// The values of a feature at the lattice of `LEVELS`.
fn values(engine: &Model, feature: &str) -> Vec<f64> {
    engine
        .evaluate_feature(feature, &lattice(&LEVELS))
        .expect("values")
}

/// A point stays if it has a value before and after. Its value must have the same bits.
fn assert_stays(before: &[f64], after: &[f64]) {
    let mut stayed = 0;
    for (a, b) in before.iter().zip(after) {
        if !a.is_nan() && !b.is_nan() {
            assert_eq!(a.to_bits(), b.to_bits(), "{a} changed to {b}");
            stayed += 1;
        }
    }
    assert!(stayed > 0, "no point stays");
}

/// The values of the raw field of a feature at the lattice of `LEVELS`, as bits. The raw
/// field has no region. Thus an edit of extents must not change these values.
fn raw_bits(engine: &Model, feature: &str) -> Vec<u64> {
    let mut features = engine.snapshot().features.iter().flatten();
    let found = features
        .find(|f| f.name == feature)
        .expect("a built feature");
    // The field reads the point as it is only if no fault moves it.
    assert!(found.order.is_empty(), "{feature} has faults");
    let values: Vec<f64> = lattice(&LEVELS)
        .as_chunks::<3>()
        .0
        .iter()
        .map(|&p| found.field.value(p))
        .collect();
    assert!(
        values.iter().any(|v| v.is_finite()),
        "{feature}: no value to compare"
    );
    values.into_iter().map(f64::to_bits).collect()
}

/// Build the model, apply an edit of extents and update. The update must solve nothing.
fn check_extent_edit(text: &str, before: &State, edit: Edit, after: &State) {
    let (mut engine, _) = built(text);
    assert_state(&engine, before);
    let raw = |engine: &Model| ["base", "old"].map(|n| raw_bits(engine, n));
    let before_raw = raw(&engine);

    engine.edit(edit).expect("a valid edit");
    let report = engine.update().expect("update");

    assert!(report.built.is_empty(), "built: {:?}", report.built);
    assert!(report.reports.is_empty());
    assert!(report.blocked.is_empty(), "blocked: {:?}", report.blocked);
    assert_state(&engine, after);
    assert_eq!(raw(&engine), before_raw, "a raw field changed");
}

/// The cut of `edit_model`.
fn base_cut() -> Relationship {
    Relationship::Cut {
        target: "old".to_string(),
        entry: CutEntry {
            feature: "base".to_string(),
            keep: Keep::Below,
            value: 500.0,
        },
    }
}

/// The restriction of "base" in `edit_model(true, _)`, as the cut of "base" by itself.
fn base_restriction(keep: Keep, value: f64) -> Relationship {
    Relationship::Cut {
        target: "base".to_string(),
        entry: CutEntry {
            feature: "base".to_string(),
            keep,
            value,
        },
    }
}

#[test]
fn us2_an_added_cut_solves_nothing() {
    let edit = Edit::AddRelationship(base_cut());
    check_extent_edit(
        &edit_model(true, false),
        &LISTED_ONLY,
        edit,
        &LISTED_AND_CUT,
    );
}

#[test]
fn us2_a_removed_cut_solves_nothing() {
    let edit = Edit::RemoveRelationship(base_cut());
    check_extent_edit(&edit_model(true, true), &LISTED_AND_CUT, edit, &LISTED_ONLY);
}

#[test]
fn us2_a_data_edit_of_a_base_builds_the_base_and_moves_the_cut() {
    let (mut engine, _) = built(&edit_model(true, true));
    assert_state(&engine, &LISTED_AND_CUT);
    let old = values(&engine, "old");

    // The value rows of `flat` are the even rows. Their z has the sequence 200, 500, 800.
    // The new value is z - 200. Thus the value 500 moves to z = 700.
    for k in 0..27 {
        let z = [200.0, 500.0, 800.0][k % 3];
        let edit = Edit::Data {
            target: DataTarget::Feature("base".to_string()),
            rows: RowEdit::Set {
                row: 2 * k,
                column: "val".to_string(),
                value: CellValue::Float(z - 200.0),
            },
        };
        engine.edit(edit).expect("a valid edit");
    }
    let report = engine.update().expect("update");

    assert_eq!(report.built, names(&["base"]));
    assert_eq!(report.reports.len(), 1);
    let after = State {
        base_level: 200.0,
        base: |z| z >= 700.0,
        old: |z| z <= 700.0,
    };
    assert_state(&engine, &after);
    assert_stays(&old, &values(&engine, "old"));
}

#[test]
fn us2_a_failed_update_keeps_the_extents_from_before() {
    let (mut engine, _) = built(&edit_model(true, true));
    let definition = engine.definition().clone();
    let extents = |engine: &Model| ["base", "old"].map(|n| engine.extents(n).expect("extents"));
    let bits = |engine: &Model| {
        ["base", "old"].map(|n| values(engine, n).into_iter().map(f64::to_bits).collect())
    };
    let before_extents = extents(&engine);
    let before_bits: [Vec<u64>; 2] = bits(&engine);

    // The first edit moves the extents. The second one makes the solve of "base" fail.
    engine
        .edit(Edit::RemoveRelationship(base_restriction(
            Keep::Above,
            500.0,
        )))
        .expect("a valid edit");
    engine
        .edit(Edit::AddRelationship(base_restriction(Keep::Below, 700.0)))
        .expect("a valid edit");
    let setting = Edit::Setting {
        feature: "base".to_string(),
        block: SettingsBlock::Main,
        key: "solver_kwargs".to_string(),
        value: Some(serde_json::json!({"maxiter": 1})),
    };
    engine.edit(setting).expect("a valid edit");
    match engine.update() {
        Err(ModelError::NoConvergence { feature }) => assert_eq!(feature, "base"),
        other => panic!("NoConvergence is expected, found {other:?}"),
    }

    assert!(
        *engine.definition() == definition,
        "the edits are not undone"
    );
    assert_eq!(extents(&engine), before_extents);
    assert_eq!(bits(&engine), before_bits);
    assert_state(&engine, &LISTED_AND_CUT);

    // No edit is pending.
    let report = engine.update().expect("update after the failure");
    assert!(report.built.is_empty(), "built: {:?}", report.built);
    assert_eq!(extents(&engine), before_extents);
    assert_eq!(bits(&engine), before_bits);
}

// ---------------------------------------------------------------- history edits (spec 020)

/// The text of a recipe with two groups: "base" with the unit b1 (thickness 300) and "cover" with the unit
/// c1. The group "cover" has the base value 500, thus the cover starts at `z = 500`. The two
/// groups are in values mode and the contact `unc` has the type `kind`.
fn history_model(events: Vec<serde_json::Value>, features: &[String]) -> String {
    let rows = [flat_rows("b1", 0.0), flat_rows("c1", 0.0)].concat();
    let text = with_table(&recipe_text_raw(features), rows);
    with_history(&text, serde_json::Value::Array(events))
}

/// The events of `history_model` with no fault.
fn history_events(kind: &str) -> Vec<serde_json::Value> {
    vec![
        unit_event("b1", 1, 300.0, Some(("base", 0.0))),
        unconformity_event("unc", kind),
        unit_event("c1", 2, 100.0, Some(("cover", 500.0))),
    ]
}

/// The edit `Replace` of the contact `unc`, with the type `kind`.
fn history_contact(kind: &str) -> Edit {
    let event = serde_json::json!({"kind": "unconformity", "name": "unc", "type": kind});
    Edit::History(HistoryEdit::Replace {
        name: "unc".to_string(),
        event: serde_json::from_value::<HistoryEvent>(event).expect("an event"),
    })
}

/// Check "base" and "cover" at the lattice of `LEVELS`. Both fields are `z`.
fn assert_history_extents(engine: &Model, base: fn(f64) -> bool, cover: fn(f64) -> bool) {
    assert_extent(engine, "base", 0.0, base);
    assert_extent(engine, "cover", 0.0, cover);
}

#[test]
fn history_replace_of_a_contact_type_changes_the_extents_and_solves_nothing() {
    // An erosional contact is at the base of the cover: z = 500.
    let text = history_model(history_events("erode"), &[]);
    let (mut engine, _) = built(&text);
    assert_history_extents(&engine, |z| z <= 500.0, |z| z >= 500.0);
    let raw = |engine: &Model| ["base", "cover"].map(|n| raw_bits(engine, n));
    let before = raw(&engine);

    // An onlap contact is at the top of the group below: z = 300.
    let impact = engine.edit(history_contact("onlap")).expect("a valid edit");
    assert!(
        impact
            .features
            .iter()
            .all(|(_, effect)| *effect == Effect::ExtentOnly),
        "impact: {impact:?}"
    );
    let report = engine.update().expect("update");

    assert!(report.built.is_empty(), "built: {:?}", report.built);
    assert!(report.reports.is_empty());
    assert!(report.blocked.is_empty(), "blocked: {:?}", report.blocked);
    assert_history_extents(&engine, |z| z <= 300.0, |z| z >= 300.0);
    assert_eq!(raw(&engine), before, "a raw field changed");

    // The edit back to erode gives the first extents again.
    engine.edit(history_contact("erode")).expect("a valid edit");
    let report = engine.update().expect("update");
    assert!(report.built.is_empty(), "built: {:?}", report.built);
    assert_history_extents(&engine, |z| z <= 500.0, |z| z >= 500.0);
    assert_eq!(raw(&engine), before, "a raw field changed");
}

#[test]
fn history_move_of_a_contact_changes_the_cut_of_a_fault_and_solves_only_its_foliation() {
    // The erosional contact truncates each fault that is older than it. The fault f is
    // younger than `unc`, thus the contact does not cut it. The fault f acts on "base".
    // Spec 019 builds the fault and "base" with its fault.
    let mut events = history_events("erode");
    events.insert(2, serde_json::json!({"kind": "fault", "feature": "f"}));
    let text = history_model(events, &[fault("f")]);
    let mut engine = engine(&text);
    let report = engine.update().expect("update");
    assert!(report.blocked.is_empty(), "blocked: {:?}", report.blocked);
    assert_eq!(sorted(report.built), names(&["base", "cover", "f"]));
    let cuts_fault = |engine: &Model| {
        engine.definition().relationships().iter().any(|r| {
            matches!(r, Relationship::Cut { target, entry }
                if target == "f" && entry.feature == "cover")
        })
    };
    assert!(!cuts_fault(&engine));
    assert_extent(&engine, "cover", 0.0, |z| z >= 500.0);
    let raw = |engine: &Model| raw_bits(engine, "cover");
    let before = raw(&engine);

    // The contact moves after the fault. The list after the removal of `unc` is [b1, f, c1].
    let edit = Edit::History(HistoryEdit::Move {
        name: "unc".to_string(),
        index: 2,
    });
    let impact = engine.edit(edit).expect("a valid edit");
    assert!(
        impact
            .features
            .contains(&("f".to_string(), Effect::ExtentOnly)),
        "impact: {impact:?}"
    );
    let report = engine.update().expect("update");

    assert!(cuts_fault(&engine), "the contact does not cut the fault");
    // Spec 019: the new cut changes where the fault moves the points of "base", thus "base"
    // solves again. The fault and "cover" do not solve.
    assert_eq!(report.built, names(&["base"]), "built: {:?}", report.built);
    assert_extent(&engine, "cover", 0.0, |z| z >= 500.0);
    assert_eq!(raw(&engine), before, "a raw field changed");
}

// ---------------------------------------------------------------- golden cases

/// The grid of `GRID_CELLS` in `tests/model_golden/measures.py`.
const CELLS: [usize; 3] = [100, 100, 50];

/// Read the array `name` of an npz file. The array is in C order with the shape `CELLS`.
fn reference<T: npyz::Deserialize>(path: &Path, name: &str) -> Vec<T> {
    let file = std::fs::File::open(path).expect("npz file");
    let mut archive = zip::ZipArchive::new(file).expect("zip");
    let mut bytes = Vec::new();
    archive
        .by_name(&format!("{name}.npy"))
        .expect(name)
        .read_to_end(&mut bytes)
        .expect("bytes of the array");
    let npy = npyz::NpyFile::new(bytes.as_slice()).expect("npy");
    assert_eq!(npy.shape(), CELLS.map(|n| n as u64));
    assert_eq!(npy.order(), npyz::Order::C);
    npy.into_vec::<T>().expect("values")
}

/// Set `left_out` for each point that is at a distance of `margin` or less from the surface
/// `field = value`. The distance is `|v - value| / |grad v|`.
fn leave_out_near(
    left_out: &mut [bool],
    points: &[f64],
    field: &SupportField,
    value: f64,
    margin: f64,
) {
    for (out, &p) in left_out.iter_mut().zip(points.as_chunks::<3>().0) {
        let g = field.gradient(p);
        let norm = g.iter().map(|c| c * c).sum::<f64>().sqrt();
        *out |= (field.value(p) - value).abs() / norm <= margin;
    }
}

/// Check that the comparison has points and that no more than half of them are left out.
fn check_left_out(what: &str, left_out: &[bool]) {
    let out = left_out.iter().filter(|&&o| o).count();
    let compared = left_out.len() - out;
    println!("{what}: compared={compared} left_out={out}");
    assert!(compared > 0, "{what}: no point is compared");
    assert!(
        2 * out <= left_out.len(),
        "{what}: {out} of {} points are left out",
        left_out.len()
    );
}

/// A change of the reference unit ids of a golden case (spec 020). Where the reference has the
/// id -1, the version 3 model gives the id of the basement below the value 0 and the id of the
/// top unit above the top boundary of the group.
struct IdChange {
    /// The group function that gives the value.
    feature: &'static str,
    /// The id below the value 0.
    below: i64,
    /// The top boundary of the group and the id above it.
    above: (f64, i64),
}

/// SC-001 and SC-002: build a golden case. The points with no value of each foliation must be
/// those of the reference. With `ids`, the unit ids must also agree, except where `change`
/// gives another id.
fn golden(case: &str, ids: bool, change: Option<IdChange>) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/model_golden/cases")
        .join(case);
    let options = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    let mut engine = Model::from_recipe_file(
        &v3_recipe(&dir.join("recipe.yaml")),
        Arc::new(StandardFactory),
        options,
    )
    .expect("engine");
    let report = engine.update().expect("update");
    assert!(report.blocked.is_empty(), "blocked: {:?}", report.blocked);

    let model = &engine.recipe().model;
    let origin = model.bounding_box.origin;
    let side: [f64; 3] = std::array::from_fn(|a| model.bounding_box.maximum[a] - origin[a]);
    let margin = 1e-3 * side.into_iter().fold(0.0, f64::max);
    // The cell centres, x slowest.
    let centre = |a: usize, i: usize| origin[a] + (i as f64 + 0.5) * (side[a] / CELLS[a] as f64);
    let mut points = Vec::with_capacity(3 * CELLS.iter().product::<usize>());
    for i in 0..CELLS[0] {
        for j in 0..CELLS[1] {
            for k in 0..CELLS[2] {
                points.extend([centre(0, i), centre(1, j), centre(2, k)]);
            }
        }
    }
    let n = points.len() / 3;

    // Leave out the points near the surface of a region of any built foliation.
    let mut left_out = vec![false; n];
    for feature in engine.snapshot().features.iter().flatten() {
        for region in &feature.regions {
            let Region::Unconformity {
                field,
                faults,
                value,
                ..
            } = region
            else {
                panic!("{case}: {} has a region of a fault", feature.name);
            };
            // The field reads the point as it is only if no fault moves it.
            assert!(faults.is_empty(), "{case}: {} has faults", feature.name);
            leave_out_near(&mut left_out, &points, field, *value, margin);
        }
    }
    check_left_out(case, &left_out);

    let npz = dir.join("reference.npz");
    let (mut with_no_value, mut failures) = (0, Vec::new());
    for entry in model.features.iter().flatten() {
        let Feature::Foliation(foliation) = entry else {
            continue;
        };
        let name = foliation.name.as_str();
        let values = engine.evaluate_feature(name, &points).expect("values");
        let expected = reference::<bool>(&npz, &format!("nan::{name}"));
        assert_eq!(values.len(), n);
        assert_eq!(expected.len(), n);
        let mut different = 0;
        for ((v, &nan), &out) in values.iter().zip(&expected).zip(&left_out) {
            if !out {
                with_no_value += usize::from(nan);
                different += usize::from(v.is_nan() != nan);
            }
        }
        if different > 0 {
            failures.push(format!("{name}: {different} points with no value differ"));
        }
    }
    println!("{case}: compared with no value={with_no_value}");
    assert!(with_no_value > 0, "{case}: no point with no value");
    assert!(failures.is_empty(), "{case}: {failures:?}");

    if !ids {
        return;
    }
    // Also leave out the points near a unit boundary. The field of a group is the raw field:
    // it has no region.
    let snapshot = engine.snapshot();
    for group in snapshot.groups.iter() {
        let Some(index) = group.feature else { continue };
        let feature = snapshot.features[index].as_ref().expect("a group field");
        assert!(feature.order.is_empty(), "{case}: a group has faults");
        for &value in &group.boundaries {
            if value.is_finite() {
                leave_out_near(&mut left_out, &points, &feature.field, value, margin);
            }
        }
    }
    check_left_out(&format!("{case} ids"), &left_out);

    let found = engine.evaluate_ids(&points).expect("ids");
    let mut expected: Vec<i64> = reference::<i32>(&npz, "ids")
        .into_iter()
        .map(i64::from)
        .collect();
    assert_eq!(found.len(), n);
    assert_eq!(expected.len(), n);
    if let Some(change) = change {
        let index = snapshot
            .groups
            .iter()
            .find(|g| g.name == change.feature)
            .and_then(|g| g.feature)
            .expect("the group of the change");
        let field = &snapshot.features[index]
            .as_ref()
            .expect("a group field")
            .field;
        let (mut below, mut above) = (0, 0);
        for (id, &p) in expected.iter_mut().zip(points.as_chunks::<3>().0) {
            if *id != -1 {
                continue;
            }
            let value = field.value(p);
            if value < 0.0 {
                *id = change.below;
                below += 1;
            } else if value > change.above.0 {
                *id = change.above.1;
                above += 1;
            }
        }
        println!("{case}: changed ids below={below} above={above}");
        assert!(below > 0 && above > 0, "{case}: the change has no point");
    }
    let different = found
        .iter()
        .zip(&expected)
        .zip(&left_out)
        .filter(|((id, reference), out)| !**out && id != reference)
        .count();
    assert_eq!(different, 0, "{case}: {different} unit ids differ");
}

#[test]
fn golden_an_erosional_unconformity() {
    // Spec 020: the converted model has no basement unit: the group "lower" starts at the value
    // 0. Thus the ids of the reference stay.
    golden("an_erosional_unconformity", true, None);
}

/// The reference ids of this case are all -1. Thus the test does not compare them.
#[test]
fn golden_ex_basic_4_multiple_groups() {
    golden("ex_basic_4_multiple_groups", false, None);
}

/// The reference ids of this case are all -1. Thus the test does not compare them.
#[test]
fn golden_ex_basic_5_using_stratigraphic_column() {
    golden("ex_basic_5_using_stratigraphic_column", false, None);
}

#[test]
fn golden_ex_advanced_1_map_processor() {
    // Spec 020: "Pyradie_Formation" is the basement. Thus the reference id -1 below 0 is now
    // the id 0. The top unit "Turee_Creek_Group" is open above: the reference id -1 above
    // 3200.5 is now the id 11.
    let change = IdChange {
        feature: "supergroup_0",
        below: 0,
        above: (3200.5, 11),
    };
    golden("ex_advanced_1_map_processor", true, Some(change));
}

// ---------------------------------------------------------------- user story 3

/// A factory that panics. A load must not solve.
struct PanicFactory;

impl MethodFactory for PanicFactory {
    fn create(&self, method: &str, _: &SupportSpec) -> Result<Box<dyn Interpolator>, CoreError> {
        panic!("a solve called the method factory for {method}");
    }
}

/// Save the model with its solved fields and load it with a factory that panics. `test` makes
/// the name of the temporary folder, which this function removes.
fn save_and_load(engine: &Model, test: &str) -> Model {
    let name = format!("loop_unconformity_{test}_{}", std::process::id());
    let dir = std::env::temp_dir().join(name);
    std::fs::create_dir_all(&dir).expect("folder");
    let path = dir.join("m.json");
    let loaded = engine.save_with_fields(&path).and_then(|()| {
        Model::from_recipe_file(&path, Arc::new(PanicFactory), LoadOptions::default())
    });
    std::fs::remove_dir_all(&dir).expect("remove");
    loaded.expect("save and load")
}

/// The loaded model must give the values and the extents of the saved model. Each feature is
/// (name, has points with a value, has points with no value) at the lattice of `LEVELS`.
fn assert_same_features(saved: &Model, loaded: &Model, features: &[(&str, bool, bool)]) {
    let model = &saved.recipe().model;
    let side = (0..3)
        .map(|a| model.bounding_box.maximum[a] - model.bounding_box.origin[a])
        .fold(0.0, f64::max);
    for &(name, finite, nan) in features {
        let expected = values(saved, name);
        // These checks make sure that the comparison can fail.
        assert_eq!(expected.iter().any(|v| v.is_finite()), finite, "{name}");
        assert_eq!(expected.iter().any(|v| v.is_nan()), nan, "{name}");
        let found = values(loaded, name);
        assert_eq!(found.len(), expected.len());
        for (i, (a, b)) in expected.iter().zip(&found).enumerate() {
            assert_eq!(a.is_nan(), b.is_nan(), "{name} at point {i}: {a} and {b}");
            assert!(
                a.is_nan() || (a - b).abs() <= 1e-8 * side,
                "{name} at point {i}: {a} and {b}"
            );
        }
        assert_eq!(
            loaded.extents(name).expect("extents"),
            saved.extents(name).expect("extents"),
            "{name}"
        );
    }
}

/// The update of a loaded model must solve nothing.
fn assert_no_solve(loaded: &mut Model) {
    let report = loaded.update().expect("update");
    assert!(report.built.is_empty(), "built: {:?}", report.built);
    assert!(report.reports.is_empty());
    assert!(report.blocked.is_empty(), "blocked: {:?}", report.blocked);
}

/// SC-005: save and load the model of `edit_model` with the method `method`.
fn check_save_and_load(method: &str, nelements: u32, test: &str) {
    let settings = format!(r#""interpolatortype":"{method}","nelements":{nelements}"#);
    let text = edit_model(true, true).replace(r#""nelements":1000"#, &settings);
    assert_eq!(text.matches(&settings).count(), 2);
    let (engine, _) = built(&text);
    assert_state(&engine, &LISTED_AND_CUT);
    let mut loaded = save_and_load(&engine, test);

    assert!(loaded.stale().is_empty(), "stale: {:?}", loaded.stale());
    let features = [("base", true, true), ("old", true, true)];
    assert_same_features(&engine, &loaded, &features);
    assert_no_solve(&mut loaded);
    assert_same_features(&engine, &loaded, &features);
}

#[test]
fn save_and_load_of_an_fdi_model_with_an_unconformity() {
    check_save_and_load("FDI", 1000, "fdi");
}

#[test]
fn save_and_load_of_a_pli_model_with_an_unconformity() {
    check_save_and_load("PLI", 500, "pli");
}

#[test]
fn save_and_load_of_a_p2_model_with_an_unconformity() {
    check_save_and_load("P2", 50, "p2");
}

/// The base has no cut by another feature. Its restriction is only the cut by itself. The
/// check is before the first update of the loaded model.
#[test]
fn save_a_loaded_base_keeps_its_restriction_with_no_update() {
    // The surfaces: "eroding" at z = 300 and "onlapping" at z = 700.
    let features = [flat("eroding", 100.0, ""), flat("onlapping", 500.0, "")];
    let list = [
        ("eroding", "erosional", 200.0),
        ("onlapping", "onlap", 200.0),
    ];
    let (engine, _) = built(&with_unconformities(&recipe_text_raw(&features), &list));

    let loaded = save_and_load(&engine, "base");

    assert!(loaded.stale().is_empty(), "stale: {:?}", loaded.stale());
    assert_extent(&loaded, "eroding", 100.0, |z| z >= 300.0);
    assert_extent(&loaded, "onlapping", 500.0, |z| z <= 700.0);
    let expected = [("eroding", true, true), ("onlapping", true, true)];
    assert_same_features(&engine, &loaded, &expected);
}

#[test]
fn save_and_load_of_a_cut_foliation_with_no_value() {
    // The value of the source is z. It is never 5000 or more in the box.
    let features = [
        flat("source", 0.0, ""),
        flat("empty", 0.0, &cut_by(&[("source", "above", 5000.0)])),
    ];
    let (engine, _) = built(&recipe_text_raw(&features));
    assert_extent(&engine, "empty", 0.0, |_| false);

    let mut loaded = save_and_load(&engine, "empty");

    assert!(loaded.stale().is_empty(), "stale: {:?}", loaded.stale());
    let expected = [("source", true, false), ("empty", false, true)];
    assert_same_features(&engine, &loaded, &expected);
    assert_no_solve(&mut loaded);
    assert_same_features(&engine, &loaded, &expected);
}
