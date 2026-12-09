//! Test: the converter from version 2 to version 3 (rules R1 to R8 and R10).
//!
//! The version 2 recipes are YAML text in this file. The golden cases of the
//! repository must all convert.

#![cfg(feature = "recipe")]

#[path = "../examples/convert_recipe/convert.rs"]
mod convert;

use convert::Converted;
use loop_model_core::history::{
    ContactType, FaultEvent, GroupBlock, HistoryEvent, UnconformityEvent, UnitEvent, parse_history,
};
use loop_model_core::recipe::{Feature, FoliationEntry, Keep};
use std::path::Path;

/// The head of a version 2 recipe, up to the `model` keys.
const HEAD: &str = "\
schema: LoopStructural.GeologicalModelRecipe
version: 2
model:
  bounding_box: {origin: [0.0, 0.0, 0.0], maximum: [1000.0, 1000.0, 1000.0], nsteps: [10, 10, 10]}
";

/// Convert the model keys in `body` after the head. The conversion must succeed.
fn convert_ok(body: &str) -> Converted {
    let text = format!("{HEAD}{body}");
    convert::convert(&text, false, None).expect("the conversion succeeds")
}

/// Convert the model keys in `body` after the head. The conversion must fail.
fn convert_err(body: &str) -> String {
    let text = format!("{HEAD}{body}");
    match convert::convert(&text, false, None) {
        Ok(_) => panic!("the conversion must fail"),
        Err(message) => {
            assert_ne!(message, "not implemented", "the converter is a stub");
            message
        }
    }
}

/// The events of the history.
fn events(c: &Converted) -> &[HistoryEvent] {
    &c.recipe.model.history
}

/// The unit events, in the order of the history.
fn units(c: &Converted) -> Vec<&UnitEvent> {
    events(c)
        .iter()
        .filter_map(|e| match e {
            HistoryEvent::Unit(u) => Some(u),
            _ => None,
        })
        .collect()
}

/// The names of the unit events, in the order of the history.
fn unit_names(c: &Converted) -> Vec<String> {
    units(c).iter().map(|u| u.name.clone()).collect()
}

/// The unit event of this name.
fn unit<'a>(c: &'a Converted, name: &str) -> &'a UnitEvent {
    units(c)
        .into_iter()
        .find(|u| u.name == name)
        .unwrap_or_else(|| panic!("no unit {name}"))
}

/// The group blocks, in the order of the history.
fn blocks(c: &Converted) -> Vec<&GroupBlock> {
    units(c).iter().filter_map(|u| u.group.as_ref()).collect()
}

/// The names of the group blocks, in the order of the history.
fn group_names(c: &Converted) -> Vec<String> {
    blocks(c)
        .iter()
        .map(|b| b.name.clone().expect("the block has a name"))
        .collect()
}

/// The group block that starts with the unit of this name.
fn block_of<'a>(c: &'a Converted, name: &str) -> &'a GroupBlock {
    unit(c, name)
        .group
        .as_ref()
        .unwrap_or_else(|| panic!("the unit {name} has no group block"))
}

/// The unconformity events, in the order of the history.
fn unconformities(c: &Converted) -> Vec<&UnconformityEvent> {
    events(c)
        .iter()
        .filter_map(|e| match e {
            HistoryEvent::Unconformity(u) => Some(u),
            _ => None,
        })
        .collect()
}

/// The fault event of this feature.
fn fault_event<'a>(c: &'a Converted, name: &str) -> &'a FaultEvent {
    events(c)
        .iter()
        .find_map(|e| match e {
            HistoryEvent::Fault(f) if f.feature == name => Some(f),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no fault event {name}"))
}

/// The index in the history of the unit event of this name.
fn unit_index(c: &Converted, name: &str) -> usize {
    events(c)
        .iter()
        .position(|e| matches!(e, HistoryEvent::Unit(u) if u.name == name))
        .unwrap_or_else(|| panic!("no unit {name}"))
}

/// The index in the history of the fault event of this feature.
fn fault_index(c: &Converted, name: &str) -> usize {
    events(c)
        .iter()
        .position(|e| matches!(e, HistoryEvent::Fault(f) if f.feature == name))
        .unwrap_or_else(|| panic!("no fault event {name}"))
}

/// The declared foliation of this name.
fn declared_foliation<'a>(c: &'a Converted, name: &str) -> &'a FoliationEntry {
    c.recipe
        .model
        .features
        .iter()
        .flatten()
        .find_map(|f| match f {
            Feature::Foliation(e) if e.name == name => Some(e.as_ref()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no declared foliation {name}"))
}

/// True if a note has all these texts.
fn has_note(c: &Converted, texts: &[&str]) -> bool {
    c.notes
        .iter()
        .any(|note| texts.iter().all(|t| note.contains(t)))
}

/// A column of two parts. The lower group is `old` (with `lo`), the upper group is
/// `young` (with `up`). The marker between them is an erode.
const TWO_GROUPS: &str = "\x20 stratigraphic_column:
    elements:
    - {name: lo, id: 1, min_value: 0.0, max_value: 10.0, thickness: 10.0}
    - {name: marker, unconformity_type: erode}
    - {name: up, id: 2, min_value: 0.0, max_value: 5.0, thickness: 5.0}
    group_mapping: {Group_0: young, Group_1: old}
  features:
  - {kind: foliation, name: young}
  - {kind: foliation, name: old}
";

#[test]
fn groups_two_parts_give_two_groups() {
    let body = format!(
        "{TWO_GROUPS}  unconformities:\n  - {{feature: young, type: erosional, value: 0.0}}\n"
    );
    let c = convert_ok(&body);
    assert_eq!(c.recipe.version, 3);
    assert_eq!(group_names(&c), ["old", "young"]);
    assert_eq!(unit_names(&c), ["lo", "up"]);
    // A group of a foliation has no declared feature. The group function is the block.
    assert!(
        c.recipe
            .model
            .features
            .iter()
            .flatten()
            .all(|f| !matches!(f, Feature::Foliation(_)))
    );
}

#[test]
fn groups_default_names_come_from_the_top() {
    let body = "\x20 stratigraphic_column:
    elements:
    - {name: lo, id: 1, min_value: 0.0, max_value: 10.0}
    - {name: marker, unconformity_type: erode}
    - {name: up, id: 2, min_value: 0.0, max_value: 5.0}
  features:
  - {kind: foliation, name: Group_0}
  - {kind: foliation, name: Group_1}
  unconformities:
  - {feature: Group_0, type: erosional, value: 0.0}
";
    let c = convert_ok(body);
    // `Group_0` is the top group.
    assert_eq!(group_names(&c), ["Group_1", "Group_0"]);
    assert_eq!(unit_names(&c), ["lo", "up"]);
}

#[test]
fn groups_free_feature_erosional_entry_gives_first_cut_by() {
    let body = format!(
        "{TWO_GROUPS}  - {{kind: foliation, name: sill, cut_by: [{{feature: old, keep: below, value: 1.0}}]}}\n  unconformities:\n  - {{feature: young, type: erosional, value: 0.0}}\n  - {{feature: sill, type: erosional, value: 0.5}}\n"
    );
    let c = convert_ok(&body);
    let sill = declared_foliation(&c, "sill");
    let cuts = sill.cut_by.as_ref().expect("the sill has cuts");
    assert_eq!(cuts[0].feature, "sill");
    assert_eq!(cuts[0].keep, Keep::Above);
    assert_eq!(cuts[0].value, 0.5);
    assert_eq!(cuts.len(), 2, "the other entry stays after the self entry");
    assert_eq!(cuts[1].feature, "old");
    assert!(!group_names(&c).contains(&"sill".to_string()));
}

#[test]
fn groups_free_feature_onlap_entry_keeps_below() {
    let body = format!(
        "{TWO_GROUPS}  - {{kind: foliation, name: sill}}\n  unconformities:\n  - {{feature: young, type: erosional, value: 0.0}}\n  - {{feature: sill, type: onlap, value: 2.0}}\n"
    );
    let c = convert_ok(&body);
    let cuts = declared_foliation(&c, "sill")
        .cut_by
        .as_ref()
        .expect("the sill has cuts");
    assert_eq!(cuts.len(), 1);
    assert_eq!(cuts[0].feature, "sill");
    assert_eq!(cuts[0].keep, Keep::Below);
    assert_eq!(cuts[0].value, 2.0);
}

#[test]
fn groups_age_order_follows_the_cuts() {
    // The column says that `b` is the top group, thus the youngest. But `a` cuts `b` and
    // `b` keeps the part below, so `b` is older. The history has `b` first.
    let body = "\x20 stratigraphic_column:
    elements:
    - {name: ua, id: 1, min_value: 0.0, max_value: 10.0}
    - {name: marker, unconformity_type: erode}
    - {name: ub, id: 2, min_value: 0.0, max_value: 5.0}
    group_mapping: {Group_0: b, Group_1: a}
  features:
  - {kind: foliation, name: a}
  - kind: foliation
    name: b
    cut_by: [{feature: a, keep: below, value: 0.0}]
  unconformities:
  - {feature: a, type: erosional, value: 0.0}
";
    let c = convert_ok(body);
    assert_eq!(group_names(&c), ["b", "a"]);
    assert_eq!(unit_names(&c), ["ub", "ua"]);
}

#[test]
fn groups_age_order_ties_use_the_column_order() {
    let body = format!(
        "{TWO_GROUPS}  unconformities:\n  - {{feature: young, type: erosional, value: 0.0}}\n"
    );
    let c = convert_ok(&body);
    assert_eq!(group_names(&c), ["old", "young"]);
}

#[test]
fn groups_erosional_entry_gives_an_erode() {
    let body = format!(
        "{TWO_GROUPS}  unconformities:\n  - {{feature: young, type: erosional, value: 0.0}}\n"
    );
    let c = convert_ok(&body);
    let list = unconformities(&c);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].kind, ContactType::Erode);
    // The unconformity is between the two groups.
    let at = events(&c)
        .iter()
        .position(|e| matches!(e, HistoryEvent::Unconformity(_)))
        .expect("an unconformity");
    assert!(unit_index(&c, "lo") < at && at < unit_index(&c, "up"));
}

#[test]
fn groups_onlap_entry_of_the_older_group_gives_an_onlap() {
    let body =
        format!("{TWO_GROUPS}  unconformities:\n  - {{feature: old, type: onlap, value: 0.0}}\n");
    let c = convert_ok(&body);
    let list = unconformities(&c);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].kind, ContactType::Onlap);
    assert_eq!(group_names(&c), ["old", "young"]);
}

#[test]
fn groups_no_unconformity_makes_a_free_feature() {
    let c = convert_ok(TWO_GROUPS);
    // The younger group is a free feature and its units are dropped.
    assert_eq!(group_names(&c), ["old"]);
    assert_eq!(unit_names(&c), ["lo"]);
    assert!(unconformities(&c).is_empty());
    let _ = declared_foliation(&c, "young");
    assert!(has_note(&c, &["young"]), "notes: {:?}", c.notes);
    assert!(has_note(&c, &["up"]), "notes: {:?}", c.notes);
}

#[test]
fn groups_base_value_comes_from_the_list_entry() {
    let body = "\x20 stratigraphic_column:
    elements:
    - {name: lo, id: 1, min_value: 0.0, max_value: 10.0}
    - {name: marker, unconformity_type: erode}
    - {name: a, id: 2, min_value: 2.0, max_value: 5.0}
    - {name: b, id: 3, min_value: 5.0, max_value: 9.0}
    - {name: top, id: 4, min_value: 9.0, max_value: .inf}
    group_mapping: {Group_0: young, Group_1: old}
  features:
  - {kind: foliation, name: young}
  - {kind: foliation, name: old}
  unconformities:
  - {feature: young, type: erosional, value: 3.0}
";
    let c = convert_ok(body);
    assert_eq!(block_of(&c, "a").base_value, Some(3.0));
    // The thickness is `max_value - max(min_value, base_value)`.
    assert_eq!(unit(&c, "a").thickness, Some(2.0));
    assert_eq!(unit(&c, "b").thickness, Some(4.0));
    // An open unit has no thickness.
    assert_eq!(unit(&c, "top").thickness, None);
}

#[test]
fn groups_base_value_defaults_to_the_lowest_min_value() {
    let body = "\x20 stratigraphic_column:
    elements:
    - {name: lo, id: 1, min_value: 0.0, max_value: 10.0}
    - {name: marker, unconformity_type: onlap}
    - {name: a, id: 2, min_value: 2.0, max_value: 5.0}
    group_mapping: {Group_0: young, Group_1: old}
  features:
  - {kind: foliation, name: young}
  - {kind: foliation, name: old}
  unconformities:
  - {feature: old, type: onlap, value: 0.0}
";
    let c = convert_ok(body);
    assert_eq!(block_of(&c, "a").base_value, Some(2.0));
    assert_eq!(unit(&c, "a").thickness, Some(3.0));
}

#[test]
fn groups_units_below_the_base_value_are_dropped() {
    let body = "\x20 stratigraphic_column:
    elements:
    - {name: lo, id: 1, min_value: 0.0, max_value: 10.0}
    - {name: marker, unconformity_type: erode}
    - {name: gone, id: 2, min_value: 0.0, max_value: 2.0}
    - {name: kept, id: 3, min_value: 2.0, max_value: 6.0}
    group_mapping: {Group_0: young, Group_1: old}
  features:
  - {kind: foliation, name: young}
  - {kind: foliation, name: old}
  unconformities:
  - {feature: young, type: erosional, value: 3.0}
";
    let c = convert_ok(body);
    assert_eq!(unit_names(&c), ["lo", "kept"]);
    assert_eq!(unit(&c, "kept").thickness, Some(3.0));
    assert!(has_note(&c, &["gone"]), "notes: {:?}", c.notes);
}

#[test]
fn groups_lowest_open_unit_becomes_the_basement() {
    let body = "\x20 stratigraphic_column:
    elements:
    - {name: Basement, id: 0, colour: grey, min_value: -.inf, max_value: 0.0}
    - {name: lo, id: 1, min_value: 0.0, max_value: 10.0}
    group_mapping: {Group_0: old}
  features:
  - {kind: foliation, name: old}
";
    let c = convert_ok(body);
    let basement = events(&c)
        .iter()
        .find_map(|e| match e {
            HistoryEvent::Basement(b) => Some(b),
            _ => None,
        })
        .expect("a basement event");
    assert_eq!(basement.name.as_deref(), Some("Basement"));
    assert_eq!(basement.id, Some(0));
    assert_eq!(unit_names(&c), ["lo"]);
}

#[test]
fn groups_lowest_group_erosional_entry_gives_an_erode_below_its_units() {
    let body = "  stratigraphic_column:
    elements:
    - {name: Basement, id: 0, colour: grey, min_value: -.inf, max_value: 0.0}
    - {name: lo, id: 1, min_value: 0.0, max_value: 10.0}
    group_mapping: {Group_0: old}
  features:
  - {kind: foliation, name: old}
  unconformities:
  - {feature: old, type: erosional, value: 0.0}
";
    let c = convert_ok(body);
    let list = events(&c);
    assert!(matches!(list[0], HistoryEvent::Basement(_)));
    match &list[1] {
        HistoryEvent::Unconformity(u) => assert_eq!(u.kind, ContactType::Erode),
        other => panic!("expected an unconformity event, got {other:?}"),
    }
    assert!(matches!(list[2], HistoryEvent::Unit(_)));
    let group = units(&c)[0].group.as_ref().expect("a group block");
    assert_eq!(group.base_value, Some(0.0));
}

#[test]
fn groups_no_basement_in_the_column_gives_no_basement_event() {
    let body = "\x20 stratigraphic_column:
    elements:
    - {name: lo, id: 1, min_value: 0.0, max_value: 10.0}
    group_mapping: {Group_0: old}
  features:
  - {kind: foliation, name: old}
";
    let c = convert_ok(body);
    assert!(
        events(&c)
            .iter()
            .all(|e| !matches!(e, HistoryEvent::Basement(_)))
    );
}

#[test]
fn groups_duplicate_unit_names_get_the_id() {
    let body = "\x20 stratigraphic_column:
    elements:
    - {name: s, id: 3, min_value: 0.0, max_value: 10.0}
    - {name: marker, unconformity_type: erode}
    - {name: s, id: 4, min_value: 0.0, max_value: 5.0}
    group_mapping: {Group_0: young, Group_1: old}
  features:
  - {kind: foliation, name: young}
  - {kind: foliation, name: old}
  unconformities:
  - {feature: young, type: erosional, value: 0.0}
";
    let c = convert_ok(body);
    let names = unit_names(&c);
    assert_eq!(names.len(), 2);
    assert_ne!(names[0], names[1]);
    assert!(names.iter().all(|n| n.starts_with('s')), "names: {names:?}");
    assert!(names.iter().any(|n| n.ends_with("_3") || n.ends_with("_4")));
    assert!(has_note(&c, &["s_"]), "notes: {:?}", c.notes);
}

#[test]
fn groups_notes_list_the_free_feature_and_the_dropped_units() {
    let c = convert_ok(TWO_GROUPS);
    assert!(has_note(&c, &["young"]), "notes: {:?}", c.notes);
    assert!(has_note(&c, &["up"]), "notes: {:?}", c.notes);
}

/// Two groups with an erode, and the faults of the lists `old_faults` and `young_faults`.
fn with_faults(old_faults: &str, young_faults: &str, faults: &str, extra: &str) -> String {
    format!(
        "\x20 stratigraphic_column:
    elements:
    - {{name: lo, id: 1, min_value: 0.0, max_value: 10.0}}
    - {{name: marker, unconformity_type: erode}}
    - {{name: up, id: 2, min_value: 0.0, max_value: 5.0}}
    group_mapping: {{Group_0: young, Group_1: old}}
  features:
  - {{kind: foliation, name: old, faults: {old_faults}}}
  - {{kind: foliation, name: young, faults: {young_faults}}}
{faults}  unconformities:
  - {{feature: young, type: erosional, value: 0.0}}
{extra}"
    )
}

#[test]
fn faults_go_after_the_youngest_user() {
    let faults = "  - {kind: fault, name: f1, displacement: 1.0}\n";
    let c = convert_ok(&with_faults("[f1]", "[]", faults, ""));
    let f1 = fault_index(&c, "f1");
    assert!(unit_index(&c, "lo") < f1);
    assert!(f1 < unit_index(&c, "up"));
}

#[test]
fn faults_without_a_user_go_after_the_last_group() {
    let faults = "  - {kind: fault, name: f1, displacement: 1.0}\n";
    let c = convert_ok(&with_faults("[]", "[]", faults, ""));
    assert!(unit_index(&c, "up") < fault_index(&c, "f1"));
}

#[test]
fn faults_in_one_place_keep_the_reverse_of_the_list() {
    let faults = "  - {kind: fault, name: fa, displacement: 1.0}\n  - {kind: fault, name: fb, displacement: 1.0}\n";
    let c = convert_ok(&with_faults("[]", "[fa, fb]", faults, ""));
    assert!(fault_index(&c, "fb") < fault_index(&c, "fa"));
    assert!(unit_index(&c, "up") < fault_index(&c, "fb"));
}

#[test]
fn faults_acts_on_is_written_only_for_a_difference() {
    // `f1` is after `young`. The derived set is both groups. Version 2 has `young` only.
    let faults = "  - {kind: fault, name: f1, displacement: 1.0}\n";
    let c = convert_ok(&with_faults("[]", "[f1]", faults, ""));
    assert_eq!(
        fault_event(&c, "f1").acts_on,
        Some(vec!["young".to_string()])
    );
    assert!(has_note(&c, &["f1"]), "notes: {:?}", c.notes);
}

#[test]
fn faults_acts_on_is_absent_when_the_sets_agree() {
    let faults = "  - {kind: fault, name: f1, displacement: 1.0}\n";
    let c = convert_ok(&with_faults("[f1]", "[f1]", faults, ""));
    assert_eq!(fault_event(&c, "f1").acts_on, None);
}

#[test]
fn faults_truncates_is_written_only_for_a_difference() {
    // `f1` and `f2` are before the erode. Version 2 cuts only `f1` by `young`.
    let faults = "  - {kind: fault, name: f1, displacement: 1.0, cut_by: [{feature: young, keep: below, value: 0.0}]}\n  - {kind: fault, name: f2, displacement: 1.0}\n";
    let c = convert_ok(&with_faults("[f1, f2]", "[]", faults, ""));
    let list = unconformities(&c);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].truncates, Some(vec!["f1".to_string()]));
}

#[test]
fn faults_truncates_is_absent_when_the_sets_agree() {
    let faults = "  - {kind: fault, name: f1, displacement: 1.0, cut_by: [{feature: young, keep: below, value: 0.0}]}\n";
    let c = convert_ok(&with_faults("[f1]", "[]", faults, ""));
    let list = unconformities(&c);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].truncates, None);
    // The cut is derived. The declared fault has no cut.
    let fault = c
        .recipe
        .model
        .features
        .iter()
        .flatten()
        .find_map(|f| match f {
            Feature::Fault(e) if e.name == "f1" => Some(e),
            _ => None,
        })
        .expect("the declared fault");
    assert!(fault.cut_by.as_ref().is_none_or(Vec::is_empty));
}

#[test]
fn faults_cut_that_no_erode_gives_is_an_error() {
    // `sill` is a free feature. No erode of the history can give this cut.
    let faults = "  - {kind: fault, name: f1, displacement: 1.0, cut_by: [{feature: sill, keep: below, value: 0.0}]}\n  - {kind: foliation, name: sill}\n";
    let message = convert_err(&with_faults("[f1]", "[]", faults, ""));
    assert!(!message.is_empty());
}

/// A model with one group `young` (units `a` 2 to 5, `b` 5 to 9, so `a` is the lowest) and
/// the inline table `rows` with these columns. The group has a lower group `old`.
fn with_rows(columns: &str, rows: &str) -> String {
    format!(
        "\x20 data_source:
    kind: inline
    dataframe:
      columns: [{columns}]
      data:
{rows}  stratigraphic_column:
    elements:
    - {{name: lo, id: 1, min_value: 0.0, max_value: 10.0}}
    - {{name: marker, unconformity_type: erode}}
    - {{name: a, id: 2, min_value: 2.0, max_value: 5.0}}
    - {{name: b, id: 3, min_value: 5.0, max_value: 9.0}}
    group_mapping: {{Group_0: young, Group_1: old}}
  features:
  - {{kind: foliation, name: young}}
  - {{kind: foliation, name: old}}
  unconformities:
  - {{feature: young, type: erosional, value: 2.0}}
"
    )
}

/// The rows of the table that has the columns `kind` and `unit`, as maps from the name of a
/// column to the text of the cell.
fn observation_rows(c: &Converted) -> Vec<Vec<(String, String)>> {
    let (_, table) = c
        .tables
        .iter()
        .find(|(_, rows)| {
            rows.first()
                .is_some_and(|h| h.iter().any(|n| n == "kind") && h.iter().any(|n| n == "unit"))
        })
        .expect("a table with the columns kind and unit");
    let header = &table[0];
    table[1..]
        .iter()
        .map(|row| {
            header
                .iter()
                .cloned()
                .zip(row.iter().cloned())
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The cell of this column in the row.
fn cell<'a>(row: &'a [(String, String)], column: &str) -> &'a str {
    row.iter()
        .find(|(n, _)| n == column)
        .map(|(_, v)| v.as_str())
        .unwrap_or_default()
}

/// The rows with this X coordinate, in order.
fn rows_at(c: &Converted, x: f64) -> Vec<Vec<(String, String)>> {
    observation_rows(c)
        .into_iter()
        .filter(|r| cell(r, "X").parse::<f64>().is_ok_and(|v| v == x))
        .collect()
}

const ROW_COLUMNS: &str = "X, Y, Z, val, feature_name, nx, ny, nz";

#[test]
fn observations_val_row_gives_a_value_row_with_the_unit_of_the_interval() {
    let rows = "      - [11.0, 1.0, 1.0, 6.5, young, null, null, null]\n";
    let c = convert_ok(&with_rows(ROW_COLUMNS, rows));
    let found = rows_at(&c, 11.0);
    assert_eq!(found.len(), 1);
    assert_eq!(cell(&found[0], "kind"), "value");
    assert_eq!(cell(&found[0], "unit"), "b");
}

#[test]
fn observations_val_outside_all_intervals_uses_the_lowest_unit() {
    let rows = "      - [12.0, 1.0, 1.0, 99.0, young, null, null, null]\n";
    let c = convert_ok(&with_rows(ROW_COLUMNS, rows));
    let found = rows_at(&c, 12.0);
    assert_eq!(found.len(), 1);
    assert_eq!(cell(&found[0], "kind"), "value");
    assert_eq!(cell(&found[0], "unit"), "a");
}

#[test]
fn observations_vector_row_gives_an_orientation_row_of_the_lowest_unit() {
    let rows = "      - [13.0, 1.0, 1.0, null, young, 0.0, 0.0, 1.0]\n";
    let c = convert_ok(&with_rows(ROW_COLUMNS, rows));
    let found = rows_at(&c, 13.0);
    assert_eq!(found.len(), 1);
    assert_eq!(cell(&found[0], "kind"), "orientation");
    assert_eq!(cell(&found[0], "unit"), "a");
}

#[test]
fn observations_row_with_both_gives_two_rows_value_first() {
    let rows = "      - [14.0, 1.0, 1.0, 6.5, young, 0.0, 0.0, 1.0]\n";
    let c = convert_ok(&with_rows(ROW_COLUMNS, rows));
    let all = observation_rows(&c);
    let found = rows_at(&c, 14.0);
    assert_eq!(found.len(), 2);
    assert_eq!(cell(&found[0], "kind"), "value");
    assert_eq!(cell(&found[1], "kind"), "orientation");
    // The two rows are next to each other.
    let first = all
        .iter()
        .position(|r| cell(r, "X").parse::<f64>().is_ok_and(|v| v == 14.0))
        .expect("the first row");
    assert_eq!(cell(&all[first + 1], "kind"), "orientation");
}

#[test]
fn observations_unsupported_columns_are_an_error() {
    for column in ["tangent", "interface", "l", "u", "pair_id"] {
        let columns = format!("X, Y, Z, val, feature_name, {column}");
        let rows = "      - [15.0, 1.0, 1.0, 6.5, young, 1.0]\n";
        let message = convert_err(&with_rows(&columns, rows));
        assert!(!message.is_empty(), "column {column}");
    }
}

#[test]
fn observations_unsupported_column_with_a_vector_row_is_an_error() {
    let columns = "X, Y, Z, feature_name, nx, ny, nz, pair_id";
    let rows = "      - [16.0, 1.0, 1.0, young, 0.0, 0.0, 1.0, 3]\n";
    let message = convert_err(&with_rows(columns, rows));
    assert!(!message.is_empty());
}

/// All the folders with a golden case recipe.
fn golden_cases() -> Vec<std::path::PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/model_golden/cases");
    let mut folders: Vec<_> = std::fs::read_dir(&root)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", root.display()))
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.join("recipe.yaml").is_file())
        .collect();
    folders.sort();
    folders
}

#[test]
fn golden_cases_convert_and_the_text_is_accepted() {
    let folders = golden_cases();
    assert!(!folders.is_empty(), "no golden case found");
    let mut failures = Vec::new();
    for folder in &folders {
        let name = folder
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let text = std::fs::read_to_string(folder.join("recipe.yaml")).expect("read the recipe");
        let converted = match convert::convert(&text, false, Some(folder)) {
            Ok(c) => c,
            Err(message) => {
                failures.push(format!("{name}: convert failed: {message}"));
                continue;
            }
        };
        let written = serde_yaml_ng::to_string(&converted.recipe).expect("write the recipe");
        if let Err(e) = parse_history(&written, false) {
            failures.push(format!("{name}: parse_history failed: {e}"));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} golden cases fail:\n{}",
        failures.len(),
        folders.len(),
        failures.join("\n")
    );
}

/// Write the converted recipe into a new folder of the target temporary folder.
fn write_case(case: &str, converted: &Converted) -> std::path::PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("convert_check_{case}"));
    std::fs::create_dir_all(&folder).expect("make the folder");
    let path = folder.join("recipe.yaml");
    convert::write(converted, &path).expect("write the converted recipe");
    path
}

/// The mutable fault event of this feature.
fn fault_event_mut<'a>(c: &'a mut Converted, name: &str) -> &'a mut FaultEvent {
    c.recipe
        .model
        .history
        .iter_mut()
        .find_map(|e| match e {
            HistoryEvent::Fault(f) if f.feature == name => Some(f),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no fault event {name}"))
}

#[test]
fn check_golden_case_with_faults_gives_no_difference() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/model_golden/cases/ex_basic_6_unconformities_and_faults");
    let text = std::fs::read_to_string(folder.join("recipe.yaml")).expect("read the recipe");
    let converted = convert::convert(&text, false, Some(&folder)).expect("convert");
    let path = write_case("golden", &converted);
    let differences = convert::check(&text, false, &path).expect("the check runs");
    assert!(differences.is_empty(), "differences: {differences:?}");
}

#[test]
fn check_acts_on_entry_removed_gives_one_difference() {
    let faults = "  - {kind: fault, name: f1, displacement: 1.0}\n";
    let text = format!("{HEAD}{}", with_faults("[f1]", "[f1]", faults, ""));
    let mut converted = convert::convert(&text, false, None).expect("convert");
    assert_eq!(fault_event(&converted, "f1").acts_on, None);
    // The version 2 recipe has both groups. The changed text has only one.
    fault_event_mut(&mut converted, "f1").acts_on = Some(vec!["young".to_string()]);
    let path = write_case("acts_on", &converted);
    let differences = convert::check(&text, false, &path).expect("the check runs");
    assert_eq!(differences.len(), 1, "differences: {differences:?}");
    assert!(
        differences[0].contains("f1"),
        "difference: {}",
        differences[0]
    );
}

#[test]
fn check_truncates_list_changed_gives_one_difference() {
    let faults = "  - {kind: fault, name: f1, displacement: 1.0, cut_by: [{feature: young, keep: below, value: 0.0}]}\n  - {kind: fault, name: f2, displacement: 1.0}\n";
    let text = format!("{HEAD}{}", with_faults("[f1, f2]", "[]", faults, ""));
    let mut converted = convert::convert(&text, false, None).expect("convert");
    // The version 2 recipe cuts only `f1`. The changed text cuts `f2` too.
    for event in &mut converted.recipe.model.history {
        if let HistoryEvent::Unconformity(u) = event {
            u.truncates = Some(vec!["f1".to_string(), "f2".to_string()]);
        }
    }
    let path = write_case("truncates", &converted);
    let differences = convert::check(&text, false, &path).expect("the check runs");
    assert_eq!(differences.len(), 1, "differences: {differences:?}");
    assert!(
        differences[0].contains("f2"),
        "difference: {}",
        differences[0]
    );
}
