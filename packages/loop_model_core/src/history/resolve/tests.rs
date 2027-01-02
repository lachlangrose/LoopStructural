use super::folds::{empty_folded_settings, merge_fold_settings, merge_into_folded};
use super::*;
use crate::data::{CellValue, RawColumn};
use crate::recipe::Feature;

use super::super::HistoryEvent;

/// Fold settings from JSON text.
fn fold_settings(text: &str) -> FoldSettings {
    serde_json::from_str(text).expect("the test settings are valid")
}

#[test]
fn merge_fold_settings_copies_only_the_unset_keys() {
    let mut own = fold_settings(r#"{"limb_wl": 10.0}"#);
    let defaults = fold_settings(r#"{"limb_wl": 99.0, "axis_wl": 5.0, "svario": true}"#);
    merge_fold_settings(&mut own, &defaults);
    assert_eq!(own.limb_wl, Some(10.0));
    assert_eq!(own.axis_wl, Some(5.0));
    assert_eq!(own.svario, Some(true));
    assert_eq!(own.fold_norm, None);
}

#[test]
fn merge_into_folded_copies_only_the_unset_keys() {
    let mut own = empty_folded_settings();
    own.axis_wl = Some(1.0);
    own.tol = Some(0.5);
    let defaults = fold_settings(r#"{"axis_wl": 7.0, "limb_wl": 3.0, "fold_axis": [1,0,0]}"#);
    merge_into_folded(&mut own, &defaults);
    assert_eq!(own.axis_wl, Some(1.0));
    assert_eq!(own.limb_wl, Some(3.0));
    assert_eq!(own.fold_axis, Some([1.0, 0.0, 0.0]));
    assert_eq!(own.tol, Some(0.5));
}

type Tables = BTreeMap<DataTarget, Arc<RawTable>>;

/// A source with the given history events and declared features (JSON text).
fn source(history: &[String], features: &[&str]) -> HistoryRecipe {
    let text = format!(
        r#"{{"schema":"LoopStructural.GeologicalModelRecipe","version":3,"model":{{
            "bounding_box":{{"origin":[0,0,0],"maximum":[10,10,10],"nsteps":[5,5,5]}},
            "history":[{}],"features":[{}]}}}}"#,
        history.join(","),
        features.join(",")
    );
    serde_json::from_str::<HistoryRecipe>(&text).expect("the test recipe is valid")
}

/// A unit event with an optional thickness and extra keys (JSON text).
fn unit(name: &str, thickness: Option<f64>, extra: &str) -> String {
    let mut text = format!(r#"{{"kind":"unit","name":"{name}""#);
    if let Some(t) = thickness {
        text.push_str(&format!(r#","thickness":{t:?}"#));
    }
    if !extra.is_empty() {
        text.push(',');
        text.push_str(extra);
    }
    text.push('}');
    text
}

/// A unit event with a group block.
fn unit_group(name: &str, thickness: Option<f64>, block: &str) -> String {
    unit(name, thickness, &format!(r#""group":{block}"#))
}

fn unconformity(name: &str, kind: &str) -> String {
    format!(r#"{{"kind":"unconformity","name":"{name}","type":"{kind}"}}"#)
}

fn fault_event(feature: &str) -> String {
    format!(r#"{{"kind":"fault","feature":"{feature}"}}"#)
}

fn basement(extra: &str) -> String {
    format!(r#"{{"kind":"basement"{extra}}}"#)
}

fn fault_feature(name: &str, extra: &str) -> String {
    format!(r#"{{"kind":"fault","name":"{name}","displacement":1.0{extra}}}"#)
}

fn foliation_feature(name: &str, extra: &str) -> String {
    format!(r#"{{"kind":"foliation","name":"{name}"{extra}}}"#)
}

/// Tables with a model table of `(unit, kind, thickness)` rows.
fn tables(rows: &[(&str, &str, f64)]) -> Tables {
    let n = rows.len();
    let text = |f: fn(&(&str, &str, f64)) -> String| {
        RawColumn::Value(rows.iter().map(|r| CellValue::Text(f(r))).collect())
    };
    let number = |f: fn(&(&str, &str, f64)) -> f64| RawColumn::Number(rows.iter().map(f).collect());
    let normal = |r: &(&str, &str, f64)| if r.1 == "orientation" { 1.0 } else { f64::NAN };
    let columns = vec![
        text(|r| r.0.to_string()),
        text(|r| r.1.to_string()),
        RawColumn::Number((0..n).map(|i| i as f64).collect()),
        RawColumn::Number(vec![1.0; n]),
        RawColumn::Number(vec![1.0; n]),
        RawColumn::Number(rows.iter().map(|_| f64::NAN).collect()),
        RawColumn::Number(rows.iter().map(|_| f64::NAN).collect()),
        RawColumn::Number(rows.iter().map(normal).collect()),
        number(|r| r.2),
    ];
    let names = ["unit", "kind", "X", "Y", "Z", "vx", "vy", "vz", "thickness"];
    let table = RawTable {
        names: names.iter().map(|s| s.to_string()).collect(),
        columns,
    };
    BTreeMap::from([(DataTarget::Model, Arc::new(table))])
}

/// One `inside` row for each unit name.
fn inside(units: &[&str]) -> Tables {
    let rows: Vec<_> = units.iter().map(|u| (*u, "inside", f64::NAN)).collect();
    tables(&rows)
}

/// The resolved result, or a failure of the test.
fn ok(src: &HistoryRecipe, t: &Tables) -> Resolved {
    match resolve_history(src, t) {
        Ok(r) => r,
        Err(e) => panic!("resolve failed: {e}"),
    }
}

/// The `(path, reason)` of the error, or a failure of the test.
fn err(src: &HistoryRecipe, t: &Tables) -> (String, String) {
    match resolve_history(src, t) {
        Err(ModelError::Recipe { path, reason }) => (path, reason),
        Err(e) => panic!("wrong error: {e}"),
        Ok(_) => panic!("the history was accepted"),
    }
}

/// Check an error: the path and the names in the reason.
fn expect(src: &HistoryRecipe, t: &Tables, path: &str, names: &[&str]) {
    let (p, reason) = err(src, t);
    assert_eq!(p, path, "reason: {reason}");
    for name in names {
        assert!(reason.contains(name), "'{name}' is not in: {reason}");
    }
}

fn feature_names(r: &Resolved) -> Vec<String> {
    let features = r.recipe.model.features.as_deref().unwrap_or(&[]);
    features.iter().map(|f| f.name().to_string()).collect()
}

fn set_thickness(src: &mut HistoryRecipe, index: usize, value: f64) {
    match &mut src.model.history[index] {
        HistoryEvent::Unit(u) => u.thickness = Some(value),
        _ => panic!("the event is not a unit"),
    }
}

#[test]
fn resolve_two_groups_from_an_erode() {
    let src = source(
        &[
            unit("a", Some(10.0), ""),
            unit("b", Some(20.0), ""),
            unconformity("u", "erode"),
            unit("c", Some(30.0), ""),
            unit("d", None, ""),
        ],
        &[],
    );
    let r = ok(&src, &inside(&["a", "b", "c", "d"]));
    let groups = &r.history.groups;
    assert_eq!(groups.len(), 2);
    let names: Vec<_> = groups[0].units.iter().map(|u| u.name.as_str()).collect();
    assert_eq!(names, ["a", "b"]);
    let names: Vec<_> = groups[1].units.iter().map(|u| u.name.as_str()).collect();
    assert_eq!(names, ["c", "d"]);
    assert_eq!(groups[0].above, Some(("u".to_string(), ContactType::Erode)));
    assert_eq!(groups[1].below, Some(("u".to_string(), ContactType::Erode)));
    assert!(groups[0].below.is_none());
    assert!(groups[1].above.is_none());
    assert_eq!(r.history.positions["u"], 2);
}

#[test]
fn resolve_group_name_from_block() {
    let src = source(
        &[
            unit_group("a", Some(10.0), r#"{"name":"series"}"#),
            unit("b", None, ""),
        ],
        &[],
    );
    let r = ok(&src, &inside(&["a", "b"]));
    assert_eq!(r.history.groups[0].name, "series");
    assert_eq!(r.history.groups[0].function, "series");
}

#[test]
fn resolve_group_name_from_oldest_unit() {
    let src = source(&[unit("a", Some(10.0), ""), unit("b", None, "")], &[]);
    let r = ok(&src, &inside(&["a", "b"]));
    assert_eq!(r.history.groups[0].name, "a");
}

#[test]
fn resolve_group_without_feature_gets_new_foliation() {
    let src = source(&[unit_group("a", Some(10.0), r#"{"name":"series"}"#)], &[]);
    let r = ok(&src, &inside(&["a"]));
    let group = &r.history.groups[0];
    assert!(!group.declared);
    assert_eq!(group.function, "series");
    let features = r.recipe.model.features.as_deref().unwrap_or(&[]);
    let found = features.iter().find(|f| f.name() == "series");
    assert!(matches!(found, Some(Feature::Foliation(_))));
}

#[test]
fn resolve_group_block_uses_declared_folded_foliation() {
    let frame = r#"{"kind":"fold_frame","name":"frame"}"#;
    let folded = r#"{"kind":"folded_foliation","name":"folded","fold_frame":"frame"}"#;
    let src = source(
        &[unit_group("a", Some(10.0), r#"{"feature":"folded"}"#)],
        &[frame, folded],
    );
    let r = ok(&src, &inside(&["a"]));
    let group = &r.history.groups[0];
    assert!(group.declared);
    assert_eq!(group.function, "folded");
    let count = feature_names(&r).iter().filter(|n| *n == "folded").count();
    assert_eq!(count, 1);
}

#[test]
fn resolve_error_basement_not_first() {
    let src = source(&[unit("unit_alpha", Some(1.0), ""), basement("")], &[]);
    expect(
        &src,
        &inside(&["unit_alpha"]),
        "model.history[1]",
        &["basement"],
    );
}

#[test]
fn resolve_error_duplicate_unit_name() {
    let src = source(
        &[
            unit("unit_alpha", Some(1.0), ""),
            unit("unit_beta", Some(1.0), ""),
            unit("unit_alpha", Some(1.0), ""),
        ],
        &[],
    );
    expect(
        &src,
        &inside(&["unit_alpha", "unit_beta"]),
        "model.history[2]",
        &["unit_alpha"],
    );
}

#[test]
fn resolve_error_thickness_zero_negative_nan() {
    for value in [0.0, -1.0, f64::NAN] {
        let mut src = source(
            &[
                unit("unit_alpha", Some(1.0), ""),
                unit("bed", Some(1.0), ""),
            ],
            &[],
        );
        set_thickness(&mut src, 1, value);
        expect(
            &src,
            &inside(&["unit_alpha", "bed"]),
            "model.history[1]",
            &["bed"],
        );
    }
}

#[test]
fn resolve_error_equal_ids() {
    let src = source(
        &[
            unit("unit_alpha", Some(1.0), r#""id":4"#),
            unit("unit_beta", Some(1.0), r#""id":4"#),
        ],
        &[],
    );
    expect(
        &src,
        &inside(&["unit_alpha", "unit_beta"]),
        "model.history[1]",
        &["unit_beta"],
    );
}

#[test]
fn resolve_error_fault_between_units_of_one_group() {
    let src = source(
        &[
            unit("unit_alpha", Some(1.0), ""),
            fault_event("flt"),
            unit("unit_beta", Some(1.0), ""),
        ],
        &[&fault_feature("flt", "")],
    );
    expect(
        &src,
        &inside(&["unit_alpha", "unit_beta"]),
        "model.history[1]",
        &[
            "flt",
            "unit_alpha",
            "unit_beta",
            "add an unconformity between them",
            "move the event",
        ],
    );
}

#[test]
fn resolve_error_two_unconformities_without_unit() {
    let src = source(
        &[
            unit("unit_alpha", Some(1.0), ""),
            unconformity("u1", "erode"),
            unconformity("u2", "erode"),
            unit("unit_beta", Some(1.0), ""),
        ],
        &[],
    );
    expect(
        &src,
        &inside(&["unit_alpha", "unit_beta"]),
        "model.history[2]",
        &["u1", "u2"],
    );
}

#[test]
fn resolve_error_erode_without_group_above() {
    let src = source(
        &[
            unit("unit_alpha", Some(1.0), ""),
            unconformity("uncf_one", "erode"),
        ],
        &[],
    );
    expect(
        &src,
        &inside(&["unit_alpha"]),
        "model.history[1]",
        &["uncf_one"],
    );
}

#[test]
fn resolve_error_onlap_without_group_below() {
    let src = source(
        &[
            unconformity("uncf_one", "onlap"),
            unit("unit_alpha", Some(1.0), ""),
        ],
        &[],
    );
    expect(
        &src,
        &inside(&["unit_alpha"]),
        "model.history[0]",
        &["uncf_one"],
    );
}

#[test]
fn resolve_error_two_units_with_group() {
    let src = source(
        &[
            unit_group("unit_alpha", Some(1.0), "{}"),
            unit_group("unit_beta", Some(1.0), "{}"),
        ],
        &[],
    );
    expect(
        &src,
        &inside(&["unit_alpha", "unit_beta"]),
        "model.history[1]",
        &["unit_beta"],
    );
}

#[test]
fn resolve_error_two_groups_name_one_feature() {
    let src = source(
        &[
            unit_group("unit_alpha", Some(1.0), r#"{"feature":"fol"}"#),
            unconformity("uncf_one", "erode"),
            unit_group("unit_beta", Some(1.0), r#"{"feature":"fol"}"#),
        ],
        &[&foliation_feature("fol", "")],
    );
    expect(
        &src,
        &inside(&["unit_alpha", "unit_beta"]),
        "model.history[2]",
        &["fol"],
    );
}

#[test]
fn resolve_error_group_name_is_free_feature() {
    let src = source(
        &[unit("unit_alpha", Some(1.0), "")],
        &[&foliation_feature("unit_alpha", "")],
    );
    expect(
        &src,
        &inside(&["unit_alpha"]),
        "model.history[0]",
        &["unit_alpha"],
    );
}

#[test]
fn resolve_error_group_function_with_data_source() {
    let fol = foliation_feature(
        "fol",
        r#","data_source":{"kind":"reference","path":"x.csv"}"#,
    );
    let src = source(
        &[unit_group("unit_alpha", Some(1.0), r#"{"feature":"fol"}"#)],
        &[&fol],
    );
    expect(
        &src,
        &inside(&["unit_alpha"]),
        "model.history[0]",
        &["fol", "data_source"],
    );
}

#[test]
fn resolve_error_group_function_with_faults() {
    let fol = foliation_feature("fol", r#","faults":["flt"]"#);
    let src = source(
        &[
            unit_group("unit_alpha", Some(1.0), r#"{"feature":"fol"}"#),
            fault_event("flt"),
        ],
        &[&fault_feature("flt", ""), &fol],
    );
    expect(
        &src,
        &inside(&["unit_alpha"]),
        "model.history[0]",
        &["fol", "faults"],
    );
}

#[test]
fn resolve_error_group_function_with_cut_by() {
    let fol = foliation_feature(
        "fol",
        r#","cut_by":[{"feature":"flt","keep":"above","value":0.0}]"#,
    );
    let src = source(
        &[
            unit_group("unit_alpha", Some(1.0), r#"{"feature":"fol"}"#),
            fault_event("flt"),
        ],
        &[&fault_feature("flt", ""), &fol],
    );
    expect(
        &src,
        &inside(&["unit_alpha"]),
        "model.history[0]",
        &["fol", "cut_by"],
    );
}

#[test]
fn resolve_free_domain_fault_keeps_the_explicit_crops() {
    let domain = r#"{"kind":"domain_fault","name":"D"}"#;
    let crop = |keep: &str| format!(r#","cut_by":[{{"feature":"D","keep":"{keep}","value":0.0}}]"#);
    let (above, below) = (crop("above"), crop("below"));
    let (f1, f2) = (
        foliation_feature("fol1", &above),
        foliation_feature("fol2", &below),
    );
    let src = source(
        &[
            unit_group("a", Some(1.0), r#"{"feature":"fol1"}"#),
            unconformity("u", "erode"),
            unit_group("b", Some(1.0), r#"{"feature":"fol2"}"#),
        ],
        &[domain, &f1, &f2],
    );
    let r = ok(&src, &inside(&["a", "b"]));
    let find = |name: &str| {
        let features = r.recipe.model.features.as_deref().unwrap_or(&[]);
        let feature = features.iter().find(|f| f.name() == name);
        let cuts = feature.map(|f| f.cuts_and_regions().0.to_vec());
        cuts.unwrap_or_default()
    };
    let has = |name: &str, keep: Keep| {
        find(name)
            .iter()
            .any(|c| c.feature == "D" && c.keep == keep && c.value == 0.0)
    };
    assert!(has("fol1", Keep::Above));
    assert!(has("fol2", Keep::Below));
}

#[test]
fn resolve_error_declared_fault_with_cut_by() {
    let cut = r#","cut_by":[{"feature":"other","keep":"above","value":0.0}]"#;
    let src = source(
        &[
            unit("unit_alpha", Some(1.0), ""),
            fault_event("flt"),
            fault_event("other"),
        ],
        &[&fault_feature("flt", cut), &fault_feature("other", "")],
    );
    expect(
        &src,
        &inside(&["unit_alpha"]),
        "model.history[1]",
        &["flt", "cut_by"],
    );
}

#[test]
fn resolve_error_fault_event_for_unknown_fault() {
    let src = source(
        &[unit("unit_alpha", Some(1.0), ""), fault_event("nope")],
        &[],
    );
    expect(
        &src,
        &inside(&["unit_alpha"]),
        "model.history[1]",
        &["nope"],
    );
}

#[test]
fn resolve_error_declared_fault_without_event() {
    let src = source(
        &[unit("unit_alpha", Some(1.0), "")],
        &[&fault_feature("orphan", "")],
    );
    let (path, reason) = err(&src, &inside(&["unit_alpha"]));
    assert!(path.starts_with("model."), "path: {path}");
    assert!(reason.contains("orphan"), "reason: {reason}");
}

#[test]
fn resolve_ids_follow_the_maximum() {
    let src = source(
        &[
            basement(r#","id":0"#),
            unit("a", Some(1.0), r#""id":3"#),
            unit("b", Some(1.0), ""),
            unconformity("u", "erode"),
            unit("c", Some(1.0), r#""id":7"#),
            unit("d", Some(1.0), ""),
        ],
        &[],
    );
    let r = ok(&src, &inside(&["a", "b", "c", "d"]));
    let ids: Vec<i64> = r
        .history
        .groups
        .iter()
        .flat_map(|g| g.units.iter().map(|u| u.id))
        .collect();
    assert_eq!(ids, [3, 8, 7, 9]);
}

#[test]
fn resolve_ids_stay_when_a_unit_is_added_below() {
    let first = source(
        &[
            basement(r#","id":0"#),
            unit("a", Some(1.0), r#""id":1"#),
            unit("b", Some(1.0), r#""id":2"#),
        ],
        &[],
    );
    let t = inside(&["a", "b", "z"]);
    let r = ok(&first, &t);
    let ids: Vec<i64> = r.history.groups[0].units.iter().map(|u| u.id).collect();
    assert_eq!(ids, [1, 2]);
    let second = source(
        &[
            basement(r#","id":0"#),
            unit("z", Some(1.0), ""),
            unit("a", Some(1.0), r#""id":1"#),
            unit("b", Some(1.0), r#""id":2"#),
        ],
        &[],
    );
    let r = ok(&second, &t);
    let ids: Vec<i64> = r.history.groups[0].units.iter().map(|u| u.id).collect();
    assert_eq!(ids, [3, 1, 2]);
}

/// The used thickness of the first unit of a group with observed thicknesses.
fn observed(values: &[f64], history_value: Option<f64>) -> Option<f64> {
    let src = source(&[unit("a", history_value, ""), unit("b", None, "")], &[]);
    let mut rows: Vec<_> = values.iter().map(|v| ("a", "thickness", *v)).collect();
    rows.push(("b", "inside", f64::NAN));
    let r = ok(&src, &tables(&rows));
    r.history.groups[0].thicknesses[0]
}

#[test]
fn resolve_thickness_from_history() {
    assert_eq!(observed(&[1.0, 5.0, 3.0], Some(10.0)), Some(10.0));
}

#[test]
fn resolve_thickness_median_of_three() {
    assert_eq!(observed(&[1.0, 5.0, 3.0], None), Some(3.0));
}

#[test]
fn resolve_thickness_median_of_even_count() {
    assert_eq!(observed(&[2.0, 10.0, 4.0, 6.0], None), Some(5.0));
}

#[test]
fn resolve_thickness_median_skips_bad_values() {
    assert_eq!(observed(&[2.0, f64::NAN, -1.0, 0.0, 4.0], None), Some(3.0));
}

#[test]
fn resolve_mode_values_when_thicknesses_exist() {
    let src = source(&[unit("a", Some(10.0), ""), unit("b", None, "")], &[]);
    let r = ok(&src, &inside(&["a", "b"]));
    let group = &r.history.groups[0];
    assert_eq!(group.mode, GroupMode::Values);
    assert!(!group.forced);
    assert_eq!(group.thicknesses, [Some(10.0), None]);
    assert!(group.blocked.is_none());
}

#[test]
fn resolve_mode_interfaces_when_thickness_is_missing() {
    let src = source(&[unit("a", None, ""), unit("b", None, "")], &[]);
    let t = tables(&[("a", "inside", f64::NAN), ("b", "orientation", f64::NAN)]);
    let r = ok(&src, &t);
    let group = &r.history.groups[0];
    assert_eq!(group.mode, GroupMode::Interfaces);
    assert!(group.blocked.is_none());
}

#[test]
fn resolve_mode_onlap_needs_thickness_of_top_unit() {
    let t = tables(&[
        ("a", "inside", f64::NAN),
        ("b", "orientation", f64::NAN),
        ("c", "inside", f64::NAN),
    ]);
    let missing = source(
        &[
            unit("a", Some(10.0), ""),
            unit("b", None, ""),
            unconformity("u", "onlap"),
            unit("c", Some(1.0), ""),
        ],
        &[],
    );
    let r = ok(&missing, &t);
    assert_eq!(r.history.groups[0].mode, GroupMode::Interfaces);
    let given = source(
        &[
            unit("a", Some(10.0), ""),
            unit("b", Some(5.0), ""),
            unconformity("u", "onlap"),
            unit("c", Some(1.0), ""),
        ],
        &[],
    );
    let r = ok(&given, &t);
    assert_eq!(r.history.groups[0].mode, GroupMode::Values);
}

#[test]
fn resolve_blocked_forced_values_without_thickness() {
    let src = source(
        &[
            unit_group("lower", None, r#"{"mode":"values"}"#),
            unit("b", None, ""),
        ],
        &[],
    );
    let r = ok(&src, &inside(&["lower", "b"]));
    let group = &r.history.groups[0];
    assert_eq!(group.mode, GroupMode::Values);
    assert!(group.forced);
    let reason = group.blocked.as_deref().expect("the group is blocked");
    assert!(reason.contains("lower"), "reason: {reason}");
}

#[test]
fn resolve_blocked_without_observation() {
    let src = source(&[unit("a", Some(10.0), ""), unit("b", None, "")], &[]);
    let r = ok(&src, &tables(&[]));
    assert!(r.history.groups[0].blocked.is_some());
}

#[test]
fn resolve_blocked_interfaces_without_orientation() {
    let src = source(&[unit("a", None, ""), unit("b", None, "")], &[]);
    let r = ok(&src, &inside(&["a", "b"]));
    let group = &r.history.groups[0];
    assert_eq!(group.mode, GroupMode::Interfaces);
    assert!(group.blocked.is_some());
}

#[test]
fn resolve_boundaries_values_mode() {
    let src = source(
        &[
            unit("a", Some(10.0), ""),
            unit("b", Some(20.0), ""),
            unit("c", None, ""),
        ],
        &[],
    );
    let r = ok(&src, &inside(&["a", "b", "c"]));
    let b = &r.history.groups[0].boundaries;
    assert_eq!(b.len(), 4);
    assert_eq!(b[..3], [0.0, 10.0, 30.0]);
    assert!(b[3].is_nan());
}

#[test]
fn resolve_boundaries_use_base_value() {
    let src = source(
        &[
            unit_group("a", Some(10.0), r#"{"base_value":5.0}"#),
            unit("b", None, ""),
        ],
        &[],
    );
    let r = ok(&src, &inside(&["a", "b"]));
    let group = &r.history.groups[0];
    assert_eq!(group.base_value, 5.0);
    assert_eq!(group.boundaries[..2], [5.0, 15.0]);
    assert!(group.boundaries[2].is_nan());
}

#[test]
fn resolve_boundaries_interfaces_mode_all_nan() {
    let src = source(&[unit("a", None, ""), unit("b", None, "")], &[]);
    let t = tables(&[("a", "inside", f64::NAN), ("b", "orientation", f64::NAN)]);
    let r = ok(&src, &t);
    let b = &r.history.groups[0].boundaries;
    assert_eq!(b.len(), 3);
    assert!(b.iter().all(|v| v.is_nan()));
}

#[test]
fn resolve_basement_absent_event_is_on() {
    let src = source(&[unit("a", Some(1.0), "")], &[]);
    let r = ok(&src, &inside(&["a"]));
    let basement = r.history.basement.expect("the basement is on");
    assert_eq!(basement.name, "basement");
}

#[test]
fn resolve_basement_disabled_is_none() {
    let src = source(
        &[basement(r#","enabled":false"#), unit("a", Some(1.0), "")],
        &[],
    );
    let r = ok(&src, &inside(&["a"]));
    assert!(r.history.basement.is_none());
}

// Tests of the relations that the history gives (plan D4).

use crate::recipe::{CutEntry, Keep, UnconformityEntry, UnconformityType};

fn cut(feature: &str, keep: Keep, value: f64) -> CutEntry {
    CutEntry {
        feature: feature.to_string(),
        keep,
        value,
    }
}

fn fault_acts_on(feature: &str, groups: &[&str]) -> String {
    let list: Vec<String> = groups.iter().map(|g| format!("\"{g}\"")).collect();
    format!(
        r#"{{"kind":"fault","feature":"{feature}","acts_on":[{}]}}"#,
        list.join(",")
    )
}

/// An erode with an optional list of the faults that it truncates.
fn erode_truncating(name: &str, truncates: Option<&[&str]>) -> String {
    match truncates {
        None => unconformity(name, "erode"),
        Some(list) => {
            let list: Vec<String> = list.iter().map(|f| format!("\"{f}\"")).collect();
            format!(
                r#"{{"kind":"unconformity","name":"{name}","type":"erode","truncates":[{}]}}"#,
                list.join(",")
            )
        }
    }
}

/// The model of story 2. The history is:
/// 0 a, 1 b (group G0), 2 erode E1, 3 c, 4 d (group G1), 5 fault F1, 6 fault F2,
/// 7 onlap O1, 8 e (group G2), 9 fault F3.
/// The base values of the groups are 0, 100 and 200. The boundaries are
/// G0 `[0, 10, 30]`, G1 `[100, 130, 170]` and G2 `[200, 250]`.
/// `f1_event` is the fault event of F1.
fn story_events(f1_event: String) -> Vec<String> {
    vec![
        unit_group("a", Some(10.0), r#"{"name":"G0"}"#),
        unit("b", Some(20.0), ""),
        unconformity("E1", "erode"),
        unit_group("c", Some(30.0), r#"{"name":"G1","base_value":100.0}"#),
        unit("d", Some(40.0), ""),
        f1_event,
        fault_event("F2"),
        unconformity("O1", "onlap"),
        unit_group("e", Some(50.0), r#"{"name":"G2","base_value":200.0}"#),
        fault_event("F3"),
    ]
}

fn story_source(events: &[String], faults: [&str; 3], free: &[&str]) -> HistoryRecipe {
    let mut features = vec![
        fault_feature("F1", faults[0]),
        fault_feature("F2", faults[1]),
        fault_feature("F3", faults[2]),
    ];
    features.extend(free.iter().map(|f| f.to_string()));
    let refs: Vec<&str> = features.iter().map(String::as_str).collect();
    source(events, &refs)
}

fn story(faults: [&str; 3]) -> HistoryRecipe {
    story_source(&story_events(fault_event("F1")), faults, &[])
}

fn story_tables() -> Tables {
    inside(&["a", "b", "c", "d", "e"])
}

fn find<'a>(r: &'a Resolved, name: &str) -> &'a Feature {
    let features = r.recipe.model.features.as_deref().unwrap_or(&[]);
    match features.iter().find(|f| f.name() == name) {
        Some(f) => f,
        None => panic!("the resolved recipe has no feature '{name}'"),
    }
}

fn faults_of(r: &Resolved, name: &str) -> Vec<String> {
    find(r, name).faults_and_frame().0.to_vec()
}

fn cuts_of(r: &Resolved, name: &str) -> Vec<CutEntry> {
    find(r, name).cuts_and_regions().0.to_vec()
}

fn restricted(r: &Resolved) -> Vec<UnconformityEntry> {
    let mut list = r.recipe.model.unconformities.clone().unwrap_or_default();
    list.sort_by(|a, b| a.value.total_cmp(&b.value));
    list
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

#[test]
fn relations_levels_and_positions() {
    let r = ok(&story(["", "", ""]), &story_tables());
    assert_eq!(r.history.levels, [strings(&["F1", "F2"]), strings(&["F3"])]);
    let positions = &r.history.positions;
    assert_eq!(positions["E1"], 2);
    assert_eq!(positions["F1"], 5);
    assert_eq!(positions["F2"], 6);
    assert_eq!(positions["O1"], 7);
    assert_eq!(positions["F3"], 9);
}

#[test]
fn relations_fault_acts_on_the_groups_before_it() {
    let r = ok(&story(["", "", ""]), &story_tables());
    // The restore order with no stated relation: the larger position first.
    assert_eq!(faults_of(&r, "G0"), strings(&["F3", "F2", "F1"]));
    assert_eq!(faults_of(&r, "G1"), strings(&["F3", "F2", "F1"]));
    assert_eq!(faults_of(&r, "G2"), strings(&["F3"]));
}

#[test]
fn relations_two_faults_of_one_level_have_no_relation() {
    let r = ok(&story(["", "", ""]), &story_tables());
    for name in ["F1", "F2", "F3"] {
        assert!(faults_of(&r, name).is_empty(), "{name} has a faults list");
        assert!(cuts_of(&r, name).is_empty(), "{name} has a cut_by list");
    }
}

#[test]
fn relations_acts_on_replaces_the_position() {
    let events = story_events(fault_acts_on("F1", &["G1"]));
    let r = ok(&story_source(&events, ["", "", ""], &[]), &story_tables());
    assert_eq!(faults_of(&r, "G0"), strings(&["F3", "F2"]));
    assert_eq!(faults_of(&r, "G1"), strings(&["F3", "F2", "F1"]));
    assert_eq!(faults_of(&r, "G2"), strings(&["F3"]));
}

#[test]
fn relations_displaces_sets_the_restore_order() {
    // F1 is in F2.faults: F1 displaces F2, so the model restores F1 before F2.
    let r = ok(&story(["", r#","faults":["F1"]"#, ""]), &story_tables());
    assert_eq!(faults_of(&r, "G0"), strings(&["F3", "F1", "F2"]));
    assert_eq!(faults_of(&r, "G1"), strings(&["F3", "F1", "F2"]));
    assert_eq!(faults_of(&r, "G2"), strings(&["F3"]));
    assert_eq!(faults_of(&r, "F2"), strings(&["F1"]));
}

#[test]
fn relations_abuts_sets_the_restore_order() {
    let abuts = r#","abuts":[{"fault":"F2","side":1}]"#;
    let r = ok(&story([abuts, "", ""]), &story_tables());
    assert_eq!(faults_of(&r, "G0"), strings(&["F3", "F1", "F2"]));
    assert_eq!(faults_of(&r, "G1"), strings(&["F3", "F1", "F2"]));
}

#[test]
fn relations_splays_sets_the_restore_order() {
    let splays = r#","splays":["F2"]"#;
    let r = ok(&story([splays, "", ""]), &story_tables());
    assert_eq!(faults_of(&r, "G0"), strings(&["F3", "F1", "F2"]));
    assert_eq!(faults_of(&r, "G1"), strings(&["F3", "F1", "F2"]));
}

#[test]
fn relations_abuts_an_earlier_level_is_accepted() {
    let abuts = r#","abuts":[{"fault":"F1","side":-1}]"#;
    let r = ok(&story(["", "", abuts]), &story_tables());
    assert_eq!(faults_of(&r, "G0"), strings(&["F3", "F2", "F1"]));
}

#[test]
fn relations_error_cycle_of_faults() {
    let src = story([r#","faults":["F2"]"#, r#","faults":["F1"]"#, ""]);
    let (_, reason) = err(&src, &story_tables());
    assert!(reason.contains("cycle"), "reason: {reason}");
    assert!(reason.contains("F1") && reason.contains("F2"), "{reason}");
}

#[test]
fn relations_error_abuts_a_later_level() {
    let abuts = r#","abuts":[{"fault":"F3","side":1}]"#;
    let (_, reason) = err(&story([abuts, "", ""]), &story_tables());
    assert!(reason.contains("F1") && reason.contains("F3"), "{reason}");
}

#[test]
fn relations_error_splays_from_a_later_level() {
    let splays = r#","splays":["F3"]"#;
    let (_, reason) = err(&story(["", splays, ""]), &story_tables());
    assert!(reason.contains("F2") && reason.contains("F3"), "{reason}");
}

#[test]
fn relations_error_displaces_a_fault_of_a_later_level() {
    // F1 is in level 0 and F3 is in level 1: F1 displaces F3, which is in a later level.
    let faults = r#","faults":["F1"]"#;
    let (_, reason) = err(&story(["", "", faults]), &story_tables());
    assert!(reason.contains("F1") && reason.contains("F3"), "{reason}");
    assert!(reason.contains("later level"), "{reason}");
}

#[test]
fn relations_displaces_a_fault_of_the_same_level_is_accepted() {
    // F1 and F2 are in one level: no error.
    let faults = r#","faults":["F1"]"#;
    ok(&story(["", faults, ""]), &story_tables());
}

#[test]
fn relations_cuts_of_the_group_functions() {
    let r = ok(&story(["", "", ""]), &story_tables());
    // G0: the erode E1 adds a cut. The onlap O1 is not directly above G0,
    // so it adds the cut of the group below it, and the walk stops.
    assert_eq!(
        cuts_of(&r, "G0"),
        [cut("G1", Keep::Below, 100.0), cut("G1", Keep::Below, 170.0)]
    );
    // G1: the onlap O1 is directly above G1. Its own restriction covers it.
    assert!(cuts_of(&r, "G1").is_empty());
    // G2: the onlap O1 is directly below G2.
    assert_eq!(cuts_of(&r, "G2"), [cut("G1", Keep::Above, 170.0)]);
}

#[test]
fn relations_own_restrictions_of_the_unconformities() {
    let r = ok(&story(["", "", ""]), &story_tables());
    let entry = |value: f64, kind: UnconformityType| UnconformityEntry {
        feature: "G1".to_string(),
        kind,
        value,
    };
    assert_eq!(
        restricted(&r),
        [
            entry(100.0, UnconformityType::Erosional),
            entry(170.0, UnconformityType::Onlap)
        ]
    );
}

#[test]
fn relations_no_cut_slot_when_all_values_are_known() {
    let r = ok(&story(["", "", ""]), &story_tables());
    assert!(r.slots.is_empty());
}

/// The model of the truncation tests. The history is:
/// 0 a (group G0), 1 fault F1, 2 erode E1, 3 c (group G1), 4 fault F2,
/// 5 erode E2, 6 d (group G2). The base values are 0, 100 and 200.
fn truncation(e1: &str, e2: &str) -> HistoryRecipe {
    let events = [
        unit_group("a", Some(10.0), r#"{"name":"G0"}"#),
        fault_event("F1"),
        e1.to_string(),
        unit_group("c", Some(20.0), r#"{"name":"G1","base_value":100.0}"#),
        fault_event("F2"),
        e2.to_string(),
        unit_group("d", Some(30.0), r#"{"name":"G2","base_value":200.0}"#),
    ];
    let features = [fault_feature("F1", ""), fault_feature("F2", "")];
    let refs: Vec<&str> = features.iter().map(String::as_str).collect();
    source(&events, &refs)
}

fn truncation_tables() -> Tables {
    inside(&["a", "c", "d"])
}

#[test]
fn relations_erode_truncates_the_older_faults() {
    let src = truncation(&erode_truncating("E1", None), &erode_truncating("E2", None));
    let r = ok(&src, &truncation_tables());
    // The nearest erode is first.
    assert_eq!(
        cuts_of(&r, "F1"),
        [cut("G1", Keep::Below, 100.0), cut("G2", Keep::Below, 200.0)]
    );
    assert_eq!(cuts_of(&r, "F2"), [cut("G2", Keep::Below, 200.0)]);
    assert_eq!(faults_of(&r, "G0"), strings(&["F2", "F1"]));
    assert_eq!(faults_of(&r, "G1"), strings(&["F2"]));
    assert!(faults_of(&r, "G2").is_empty());
}

#[test]
fn relations_truncates_replaces_the_position() {
    let src = truncation(
        &erode_truncating("E1", Some(&[])),
        &erode_truncating("E2", Some(&["F2"])),
    );
    let r = ok(&src, &truncation_tables());
    assert!(cuts_of(&r, "F1").is_empty());
    assert_eq!(cuts_of(&r, "F2"), [cut("G2", Keep::Below, 200.0)]);
}

#[test]
fn relations_onlap_truncates_no_fault() {
    let src = truncation(&unconformity("E1", "onlap"), &unconformity("E2", "onlap"));
    let r = ok(&src, &truncation_tables());
    assert!(cuts_of(&r, "F1").is_empty());
    assert!(cuts_of(&r, "F2").is_empty());
}

#[test]
fn relations_onlap_with_truncates_is_an_error() {
    let onlap = r#"{"kind":"unconformity","name":"E1","type":"onlap","truncates":["F1"]}"#;
    let src = truncation(onlap, &unconformity("E2", "onlap"));
    let (_, reason) = err(&src, &truncation_tables());
    assert!(reason.contains("'E1' is an onlap"), "{reason}");
}

#[test]
fn relations_free_feature_keeps_its_own_lists() {
    let free = foliation_feature(
        "free",
        r#","faults":["F1"],"cut_by":[{"feature":"G0","keep":"below","value":1.0}]"#,
    );
    let src = story_source(&story_events(fault_event("F1")), ["", "", ""], &[&free]);
    let r = ok(&src, &story_tables());
    assert_eq!(faults_of(&r, "free"), strings(&["F1"]));
    assert_eq!(cuts_of(&r, "free"), [cut("G0", Keep::Below, 1.0)]);
    // The group functions do not list the free feature.
    assert!(!faults_of(&r, "G0").contains(&"free".to_string()));
}

#[test]
fn relations_nan_value_gives_a_cut_slot() {
    // G1 has no thickness for c, so its mode is interfaces and its boundaries are NaN.
    let events = [
        unit_group("a", Some(10.0), r#"{"name":"G0"}"#),
        fault_event("F1"),
        unconformity("E1", "erode"),
        unit_group("c", None, r#"{"name":"G1"}"#),
        unit("d", None, ""),
    ];
    let features = [fault_feature("F1", "")];
    let refs: Vec<&str> = features.iter().map(String::as_str).collect();
    let src = source(&events, &refs);
    let t = tables(&[
        ("a", "inside", f64::NAN),
        ("c", "inside", f64::NAN),
        ("d", "orientation", f64::NAN),
    ]);
    let r = ok(&src, &t);
    assert_eq!(r.history.groups[1].mode, GroupMode::Interfaces);
    let mut slots: Vec<(String, String, usize, String, usize)> = r
        .slots
        .iter()
        .map(|s| {
            let place = match s.place {
                CutPlace::CutBy(i) => ("cut_by".to_string(), i),
                CutPlace::Unconformity(i) => ("unconformity".to_string(), i),
            };
            (
                s.target.clone(),
                place.0,
                place.1,
                s.group.clone(),
                s.boundary,
            )
        })
        .collect();
    slots.sort();
    let expected = |target: &str, place: &str| {
        (
            target.to_string(),
            place.to_string(),
            0,
            "G1".to_string(),
            0,
        )
    };
    assert_eq!(
        slots,
        [
            expected("F1", "cut_by"),
            expected("G0", "cut_by"),
            expected("G1", "unconformity")
        ]
    );
    let cuts = cuts_of(&r, "F1");
    assert_eq!(cuts.len(), 1);
    assert_eq!(cuts[0].feature, "G1");
    assert!(cuts[0].value.is_nan());
}
