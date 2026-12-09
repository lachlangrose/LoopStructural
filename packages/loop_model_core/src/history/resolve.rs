//! The derived view of a history: groups, units and levels.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::data::{DataTarget, RawTable};
use crate::error::ModelError;
use crate::recipe::{Colour, Recipe};

use super::{ContactType, GroupMode, HistoryRecipe};

/// The groups, units and levels that the history gives.
#[derive(Debug, Clone, PartialEq)]
pub struct History {
    /// The groups, oldest first.
    pub groups: Vec<HistoryGroup>,
    /// The basement. `None` when it is turned off.
    pub basement: Option<HistoryUnit>,
    /// The structural events of each level, oldest level first.
    pub levels: Vec<Vec<String>>,
    /// The index in `model.history` of each event name.
    pub positions: BTreeMap<String, usize>,
}

/// A derived group of units.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryGroup {
    /// The name of the group.
    pub name: String,
    /// The feature name of the group function.
    pub function: String,
    /// True when the group uses a declared feature.
    pub declared: bool,
    /// The units, oldest first.
    pub units: Vec<HistoryUnit>,
    /// The mode that the build uses.
    pub mode: GroupMode,
    /// True when the recipe forces the mode.
    pub forced: bool,
    /// The used thickness of each unit.
    pub thicknesses: Vec<Option<f64>>,
    /// The base value of the group.
    pub base_value: f64,
    /// The boundaries. The length is the unit count plus 1. NaN: not known before a solve.
    pub boundaries: Vec<f64>,
    /// The group below, and the contact type.
    pub below: Option<(String, ContactType)>,
    /// The group above, and the contact type.
    pub above: Option<(String, ContactType)>,
    /// The reason why the group cannot be built.
    pub blocked: Option<String>,
}

/// A unit of a group.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryUnit {
    /// The name of the unit.
    pub name: String,
    /// The unit id.
    pub id: i64,
    /// The colour.
    pub colour: Option<Colour>,
    /// The thickness. It comes from the history only.
    pub thickness: Option<f64>,
}

/// The result of `resolve_history`.
// The fields are read by later tasks.
#[allow(dead_code)]
pub(crate) struct Resolved {
    /// The resolved version 2 recipe.
    pub recipe: Recipe,
    /// The derived history.
    pub history: History,
    /// The cut slots that a solve fills.
    pub slots: Vec<CutSlot>,
}

/// A place in the recipe where a boundary cuts a feature.
// The fields are read by later tasks.
#[allow(dead_code)]
pub(crate) struct CutSlot {
    /// The name of the cut feature.
    pub target: String,
    /// The place of the entry.
    pub place: CutPlace,
    /// The name of the group.
    pub group: String,
    /// The index of the boundary.
    pub boundary: usize,
}

/// The list that holds a cut entry.
// The fields are read by later tasks.
#[allow(dead_code)]
pub(crate) enum CutPlace {
    /// An index in the `cut_by` list.
    CutBy(usize),
    /// An index in the unconformity list.
    Unconformity(usize),
}

/// Resolve a history into a recipe and a derived history.
// The body is a stub. A later task writes it.
#[allow(dead_code, unused_variables)]
pub(crate) fn resolve_history(
    source: &HistoryRecipe,
    tables: &BTreeMap<DataTarget, Arc<RawTable>>,
) -> Result<Resolved, ModelError> {
    Err(ModelError::Recipe {
        path: String::new(),
        reason: "not implemented".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{CellValue, RawColumn};
    use crate::recipe::Feature;

    use super::super::HistoryEvent;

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
        let number =
            |f: fn(&(&str, &str, f64)) -> f64| RawColumn::Number(rows.iter().map(f).collect());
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
        let names = ["unit", "kind", "X", "Y", "Z", "nx", "ny", "nz", "thickness"];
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
        let fol = foliation_feature("fol", r#","data_source":{"path":"x.csv"}"#);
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
}
