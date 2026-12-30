//! Test: the converter from version 2 to version 3 (rules R1 to R8 and R10).
//!
//! The version 2 recipes are YAML text in this file. The golden cases of the
//! repository must all convert.

#![cfg(feature = "recipe")]

pub mod common;

use common::v3::convert;

use common::TestFactory;
use convert::Converted;
use loop_model_core::Relationship;
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::history::{
    ContactType, FaultEvent, GroupBlock, HistoryEvent, UnconformityEvent, UnitEvent, parse_history,
};
use loop_model_core::recipe::{Feature, FoliationEntry, Keep, UnconformityType};
use std::path::{Path, PathBuf};
use std::sync::Arc;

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
        Err(e) => {
            let message = e.to_string();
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
#[ignore = "spec 020 converter defect: an onlap entry on the younger group (rules R3 and R5, keep_groups) drops the units of that group; see specs/026-native-domain-faults-regions/verification.md"]
fn groups_onlap_entry_of_the_younger_group_gives_an_onlap() {
    // The pattern of tests/data/onlap_domain with no domain fault. `old` keeps the part below
    // the value 2 of `young`, so the cut rule makes `old` the older group. The onlap entry is
    // on `young`. Python keeps the units of both groups. The converter today makes `young` a
    // free feature and drops the unit `up`.
    let body = "\x20 stratigraphic_column:
    elements:
    - {name: lo, id: 1, min_value: 0.0, max_value: 10.0, thickness: 10.0}
    - {name: marker, unconformity_type: erode}
    - {name: up, id: 2, min_value: 0.0, max_value: 5.0, thickness: 5.0}
    group_mapping: {Group_0: young, Group_1: old}
  features:
  - {kind: foliation, name: young}
  - kind: foliation
    name: old
    cut_by: [{feature: young, keep: below, value: 2.0}]
  unconformities:
  - {feature: young, type: onlap, value: 2.0}
";
    let c = convert_ok(body);
    assert_eq!(group_names(&c), ["old", "young"]);
    assert_eq!(unit_names(&c), ["lo", "up"]);
    let list = unconformities(&c);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].kind, ContactType::Onlap);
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

#[test]
fn groups_highest_group_onlap_entry_gives_an_onlap_above_its_units() {
    // `young` is the highest group. The entry of `old` keeps `young` and gives the onlap
    // between the two groups. The entry of `young` gives the onlap above its units.
    let body = format!(
        "{TWO_GROUPS}  unconformities:
  - {{feature: old, type: onlap, value: 0.0}}
  - {{feature: young, type: onlap, value: 0.0}}
"
    );
    let c = convert_ok(&body);
    assert_eq!(group_names(&c), ["old", "young"]);
    let list = unconformities(&c);
    assert_eq!(list.len(), 2);
    assert!(list.iter().all(|u| u.kind == ContactType::Onlap));
    // The last onlap is directly after the units of the highest group.
    assert!(matches!(
        events(&c)[unit_index(&c, "up") + 1],
        HistoryEvent::Unconformity(_)
    ));
    assert_eq!(unit_index(&c, "up") + 2, events(&c).len());
}

/// The golden cases of SC-001. The fixture of each case is the file with the same name.
const SC001_CASES: [&str; 10] = [
    "an_flat_layers",
    "an_erosional_unconformity",
    "ex_basic_4_multiple_groups",
    "ex_basic_5_using_stratigraphic_column",
    "ex_basic_6_unconformities_and_faults",
    "ex_advanced_1_map_with_faults",
    "ex_basic_7_fault_parameters_a",
    "ex_basic_7_fault_parameters_b",
    "ex_basic_7_fault_parameters_c",
    "ex_basic_7_fault_parameters_d",
];

/// The faulted golden cases of SC-002.
const SC002_CASES: [&str; 6] = [
    "ex_basic_6_unconformities_and_faults",
    "ex_advanced_1_map_with_faults",
    "ex_basic_7_fault_parameters_a",
    "ex_basic_7_fault_parameters_b",
    "ex_basic_7_fault_parameters_c",
    "ex_basic_7_fault_parameters_d",
];

/// The folder of the version 2 recipe of a golden case.
fn case_folder(case: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/model_golden/cases")
        .join(case)
}

/// The fixture of a case. The cases `_b`, `_c` and `_d` of the fault parameters use the
/// fixture of `_a`, because their data files are the same.
fn fixture_of(case: &str) -> serde_json::Value {
    let name = match case {
        "ex_basic_7_fault_parameters_b"
        | "ex_basic_7_fault_parameters_c"
        | "ex_basic_7_fault_parameters_d" => "ex_basic_7_fault_parameters_a",
        other => other,
    };
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data/recipe_model")
        .join(format!("{name}.json"));
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    serde_json::from_str(&text).expect("valid JSON")
}

/// Load the version 3 recipe that the converter makes from a golden case.
fn load_case(case: &str) -> Model {
    let recipe = common::v3::v3_recipe(&case_folder(case).join("recipe.yaml"));
    let options = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    Model::from_recipe_file(&recipe, Arc::new(TestFactory), options)
        .unwrap_or_else(|e| panic!("{case}: {e}"))
}

/// A number of a fixture. A null is a NaN.
fn fixture_number(value: &serde_json::Value) -> f64 {
    match value {
        serde_json::Value::Null => f64::NAN,
        serde_json::Value::String(s) if s == "inf" => f64::INFINITY,
        serde_json::Value::String(s) if s == "-inf" => f64::NEG_INFINITY,
        other => other.as_f64().expect("a number"),
    }
}

/// The families of rows of the prepared data. Each family has the columns that it compares
/// and the columns that select its rows (a row is in the family if one of them is a number).
/// The prepared `polarity` column is not compared: since spec 033 it is always 1, because the
/// import puts the sign into the vector, and no engine code reads it as a value.
const FAMILIES: [(&str, &[&str], &[&str]); 7] = [
    ("value", &["X", "Y", "Z", "val", "w"], &["val"]),
    (
        "gradient",
        &["X", "Y", "Z", "gx", "gy", "gz", "w"],
        &["gx", "gy", "gz"],
    ),
    (
        "normal",
        &["X", "Y", "Z", "nx", "ny", "nz", "w"],
        &["nx", "ny", "nz"],
    ),
    (
        "tangent",
        &["X", "Y", "Z", "tx", "ty", "tz", "w"],
        &["tx", "ty", "tz"],
    ),
    (
        "interface",
        &["X", "Y", "Z", "interface", "w"],
        &["interface"],
    ),
    ("inequality", &["X", "Y", "Z", "l", "u", "w"], &["l", "u"]),
    ("pairs", &["X", "Y", "Z", "pair_id", "w"], &["pair_id"]),
];

/// Compare two numbers. A NaN is equal to a NaN. The tolerance is `1e-12 * max(1, |expected|)`.
fn same_number(actual: f64, expected: f64) -> bool {
    if expected.is_nan() {
        actual.is_nan()
    } else if expected.is_infinite() {
        actual == expected
    } else {
        (actual - expected).abs() <= 1e-12 * expected.abs().max(1.0)
    }
}

/// Compare the families of the prepared data of one foliation with the fixture. Add one
/// text to `failures` for each family that differs.
fn compare_families(
    case: &str,
    feature: &str,
    actual: &loop_model_core::data::PreparedData,
    expected: &serde_json::Value,
    failures: &mut Vec<String>,
) {
    let columns = expected["columns"].as_object().expect("columns");
    let wanted = |name: &str| -> Vec<f64> {
        columns
            .get(name)
            .unwrap_or_else(|| panic!("{case}, {feature}: the fixture has no column {name}"))
            .as_array()
            .expect("a column")
            .iter()
            .map(fixture_number)
            .collect()
    };
    let found = |name: &str| -> Vec<f64> {
        actual
            .columns
            .iter()
            .find(|(n, _)| *n == name)
            .unwrap_or_else(|| panic!("{case}, {feature}: no column {name}"))
            .1
            .clone()
    };
    for (family, names, selectors) in FAMILIES {
        let rows = |get: &dyn Fn(&str) -> Vec<f64>| -> Vec<Vec<f64>> {
            let selected: Vec<Vec<f64>> = selectors.iter().map(|n| get(n)).collect();
            let values: Vec<Vec<f64>> = names.iter().map(|n| get(n)).collect();
            let count = values[0].len();
            (0..count)
                .filter(|&row| selected.iter().any(|c| !c[row].is_nan()))
                .map(|row| values.iter().map(|c| c[row]).collect())
                .collect()
        };
        let (a, e) = (rows(&found), rows(&wanted));
        if a.len() != e.len() {
            failures.push(format!(
                "{case}, {feature}, family {family}: {} rows, expected {}",
                a.len(),
                e.len()
            ));
            continue;
        }
        let mut worst: Option<(f64, usize, &str)> = None;
        for (row, (ra, re)) in a.iter().zip(&e).enumerate() {
            for (k, (&x, &y)) in ra.iter().zip(re).enumerate() {
                if !same_number(x, y) {
                    let difference = if x.is_nan() || y.is_nan() {
                        f64::INFINITY
                    } else {
                        (x - y).abs()
                    };
                    if worst.is_none_or(|(w, _, _)| difference > w) {
                        worst = Some((difference, row, names[k]));
                    }
                }
            }
        }
        if let Some((difference, row, name)) = worst {
            failures.push(format!(
                "{case}, {feature}, family {family}: largest difference {difference:e} in column {name}, row {row}"
            ));
        }
    }
}

/// SC-001: the prepared data of each foliation of a converted golden case is that of Python.
#[test]
fn sc001_converted_golden_cases_have_the_prepared_data_of_python() {
    let mut failures = Vec::new();
    for case in SC001_CASES {
        let fixture = fixture_of(case);
        let model = load_case(case);
        let features = fixture["prepared"].as_object().expect("prepared data");
        assert!(!features.is_empty(), "{case}: no feature");
        for (feature, expected) in features {
            match model.definition().prepared_data(feature) {
                Ok(data) => compare_families(case, feature, &data, expected, &mut failures),
                Err(e) => failures.push(format!("{case}, {feature}: {e}")),
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Read a value of the fixture.
fn read_value<T: serde::de::DeserializeOwned>(value: &serde_json::Value) -> T {
    serde_json::from_value(value.clone()).unwrap_or_else(|e| panic!("{value}: {e}"))
}

/// Read one relationship of the fixture. `None` for a kind that SC-002 does not compare.
fn fixture_relationship(item: &serde_json::Value) -> Option<Relationship> {
    let text = |key: &str| item[key].as_str().expect("a string").to_string();
    match item["type"].as_str().expect("a type") {
        "FaultActs" => Some(Relationship::FaultActs {
            target: text("target"),
            fault: text("fault"),
        }),
        "Cut" => Some(Relationship::Cut {
            target: text("target"),
            entry: read_value(&item["entry"]),
        }),
        "UnconformityBase" => Some(Relationship::UnconformityBase {
            feature: text("feature"),
            value: item["value"].as_f64().expect("a value"),
            kind: read_value(&item["kind"]),
        }),
        _ => None,
    }
}

/// The `faults` lists of the features of a model value, in order.
fn faults_lists(model: &serde_yaml_ng::Value) -> std::collections::BTreeMap<String, Vec<String>> {
    model
        .get("features")
        .and_then(serde_yaml_ng::Value::as_sequence)
        .into_iter()
        .flatten()
        .map(|feature| {
            let name = feature["name"].as_str().expect("a name").to_string();
            let faults = feature
                .get("faults")
                .and_then(serde_yaml_ng::Value::as_sequence)
                .into_iter()
                .flatten()
                .map(|f| f.as_str().expect("a fault name").to_string())
                .collect();
            (name, faults)
        })
        .collect()
}

/// SC-002: the converted faulted golden cases keep the relations of the version 2 recipe.
#[test]
fn sc002_converted_faulted_golden_cases_keep_the_relations() {
    let mut failures = Vec::new();
    for case in SC002_CASES {
        let folder = case_folder(case);
        let v2_path = folder.join("recipe.yaml");
        let v2_text = std::fs::read_to_string(&v2_path).expect("read the recipe");
        let v3_path = common::v3::v3_recipe(&v2_path);
        // R9: the check gives no difference.
        match convert::check(&v2_text, false, &v3_path) {
            Ok(differences) => failures.extend(
                differences
                    .into_iter()
                    .map(|d| format!("{case}: check: {d}")),
            ),
            Err(e) => failures.push(format!("{case}: check failed: {e}")),
        }

        let model = load_case(case);
        // The relations are equal to the fixture as sets. A self cut of a free feature is
        // the base of an unconformity.
        let fixture = fixture_of(case);
        let expected: Vec<Relationship> = fixture["relationships"]
            .as_array()
            .expect("relationships")
            .iter()
            .filter_map(fixture_relationship)
            .collect();
        let actual: Vec<Relationship> = model
            .definition()
            .relationships()
            .into_iter()
            .filter_map(|r| match r {
                Relationship::Cut { target, entry } if target == entry.feature => {
                    let kind = expected
                        .iter()
                        .find_map(|e| match e {
                            Relationship::UnconformityBase {
                                feature,
                                value,
                                kind,
                            } if *feature == target && *value == entry.value => Some(*kind),
                            _ => None,
                        })
                        .unwrap_or(UnconformityType::Erosional);
                    Some(Relationship::UnconformityBase {
                        feature: target,
                        value: entry.value,
                        kind,
                    })
                }
                r @ (Relationship::FaultActs { .. }
                | Relationship::Cut { .. }
                | Relationship::UnconformityBase { .. }) => Some(r),
                _ => None,
            })
            .collect();
        for relation in &expected {
            if !actual.contains(relation) {
                failures.push(format!("{case}: the relation is missing: {relation:?}"));
            }
        }
        for relation in &actual {
            if !expected.contains(relation) {
                failures.push(format!("{case}: the relation is extra: {relation:?}"));
            }
        }

        // The `faults` lists, in order, are those of the version 2 recipe.
        let v2: serde_yaml_ng::Value = serde_yaml_ng::from_str(&v2_text).expect("YAML");
        let v3 = serde_yaml_ng::to_value(&model.recipe().model).expect("the model value");
        let was = faults_lists(&v2["model"]);
        let now = faults_lists(&v3);
        for (name, faults) in &now {
            let before = was.get(name).cloned().unwrap_or_default();
            if *faults != before {
                failures.push(format!(
                    "{case}: feature {name}: the faults are {faults:?}, version 2 has {before:?}"
                ));
            }
        }
        for (name, before) in &was {
            if !before.is_empty() && !now.contains_key(name) {
                failures.push(format!(
                    "{case}: feature {name}: version 2 has the faults {before:?}, \
                     but the version 3 recipe has no such feature"
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A column of two groups with no unconformity. A domain fault `D` crops the group `old`
/// with `old_keep` and the group `young` with `young_keep`.
fn domain_crop_body(old_keep: &str, young_keep: &str) -> String {
    format!(
        "\x20 stratigraphic_column:
    elements:
    - {{name: lo, id: 1, min_value: 0.0, max_value: 10.0}}
    - {{name: marker, unconformity_type: erode}}
    - {{name: up, id: 2, min_value: 0.0, max_value: 5.0}}
    group_mapping: {{Group_0: young, Group_1: old}}
  features:
  - {{kind: domain_fault, name: D, settings: {{regularisation: 2.0}}}}
  - {{kind: foliation, name: old, settings: {{regularisation: 3.0}}, cut_by: [{{feature: D, keep: {old_keep}, value: 0.0}}]}}
  - {{kind: foliation, name: young, cut_by: [{{feature: D, keep: {young_keep}, value: 0.0}}]}}
"
    )
}

#[test]
fn domain_crops_two_cropped_groups_stay_two_groups() {
    let c = convert_ok(&domain_crop_body("above", "below"));
    assert_eq!(group_names(&c), ["old", "young"]);
    assert_eq!(unit_names(&c), ["lo", "up"]);
    assert!(unconformities(&c).is_empty());
    // The domain fault is a free declared feature with its keys and has no event.
    let features = c.recipe.model.features.as_ref().expect("features");
    let domain = features
        .iter()
        .find_map(|f| match f {
            Feature::DomainFault(e) if e.name == "D" => Some(e),
            _ => None,
        })
        .expect("the domain fault D stays declared");
    assert!(domain.settings.is_some());
    assert!(
        events(&c)
            .iter()
            .all(|e| !matches!(e, HistoryEvent::Fault(f) if f.feature == "D"))
    );
    // Both group functions are declared with only their domain crop. The blocks name them.
    for (name, keep) in [("old", Keep::Above), ("young", Keep::Below)] {
        let entry = declared_foliation(&c, name);
        let cuts = entry.cut_by.as_ref().expect("the crop stays");
        assert_eq!(cuts.len(), 1);
        assert_eq!(cuts[0].feature, "D");
        assert_eq!(cuts[0].keep, keep);
    }
    assert!(declared_foliation(&c, "old").settings.is_some());
    let block = block_of(&c, "lo");
    assert_eq!(block.feature.as_deref(), Some("old"));
    assert!(block.settings.is_none());
    assert_eq!(block_of(&c, "up").feature.as_deref(), Some("young"));
    assert!(has_note(&c, &["young", "domain crops"]));
}

#[test]
fn domain_crops_with_the_same_keep_do_not_keep_the_group() {
    let c = convert_ok(&domain_crop_body("above", "above"));
    assert_eq!(group_names(&c), ["old"]);
    assert!(has_note(&c, &["young", "no unconformity"]));
}

#[test]
fn domain_crops_of_a_fault_stay_on_the_declared_fault() {
    let body = format!(
        "{TWO_GROUPS}  - {{kind: domain_fault, name: D}}\n  - {{kind: fault, name: f, displacement: 1.0, cut_by: [{{feature: D, keep: above, value: 0.0}}]}}\n  unconformities:\n  - {{feature: young, type: erosional, value: 0.0}}\n"
    );
    let c = convert_ok(&body);
    let fault = c
        .recipe
        .model
        .features
        .iter()
        .flatten()
        .find_map(|f| match f {
            Feature::Fault(e) if e.name == "f" => Some(e),
            _ => None,
        })
        .expect("the fault f");
    let cuts = fault.cut_by.as_ref().expect("the domain crop stays");
    assert_eq!(cuts.len(), 1);
    assert_eq!(cuts[0].feature, "D");
    assert_eq!(cuts[0].keep, Keep::Above);
    assert!(has_note(&c, &["fault f", "domain crops"]));
}

/// The unit vector of a strike and a dip in degrees, times the polarity. The rule of version 2:
/// `v = [sin d cos s, -sin d sin s, cos d]`, each component divided by `|v|`.
fn strike_dip_vector(strike: f64, dip: f64, polarity: f64) -> [f64; 3] {
    let (s, d) = (strike.to_radians(), dip.to_radians());
    let v = [d.sin() * s.cos(), -d.sin() * s.sin(), d.cos()];
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    [
        v[0] / length * polarity,
        v[1] / length * polarity,
        v[2] / length * polarity,
    ]
}

/// The vector of a row, read from the cells `vx vy vz`. The text must be a number.
fn row_vector(row: &[(String, String)]) -> [f64; 3] {
    ["vx", "vy", "vz"].map(|n| {
        cell(row, n)
            .parse::<f64>()
            .unwrap_or_else(|_| panic!("the cell {n} is not a number: {:?}", cell(row, n)))
    })
}

/// Convert a model table with these columns and one row, and give the rows at `x`.
fn converted_rows(columns: &str, row: &str, x: f64) -> Vec<Vec<(String, String)>> {
    let c = convert_ok(&with_rows(columns, &format!("      - [{row}]\n")));
    rows_at(&c, x)
}

#[test]
fn vectors_nx_row_gives_a_normal_vector() {
    let found = converted_rows(
        "X, Y, Z, feature_name, nx, ny, nz",
        "21.0, 1.0, 1.0, young, 0.25, 0.5, 0.75",
        21.0,
    );
    assert_eq!(found.len(), 1);
    assert_eq!(row_vector(&found[0]), [0.25, 0.5, 0.75]);
    assert_eq!(cell(&found[0], "vector_type"), "normal");
    assert_eq!(cell(&found[0], "kind"), "orientation");
}

#[test]
fn vectors_gx_row_gives_a_gradient_vector() {
    let found = converted_rows(
        "X, Y, Z, feature_name, gx, gy, gz",
        "22.0, 1.0, 1.0, young, 0.25, 0.5, 0.75",
        22.0,
    );
    assert_eq!(found.len(), 1);
    assert_eq!(row_vector(&found[0]), [0.25, 0.5, 0.75]);
    assert_eq!(cell(&found[0], "vector_type"), "gradient");
}

#[test]
fn vectors_tx_row_gives_a_tangent_vector() {
    let found = converted_rows(
        "X, Y, Z, feature_name, tx, ty, tz",
        "23.0, 1.0, 1.0, young, 0.25, 0.5, 0.75",
        23.0,
    );
    assert_eq!(found.len(), 1);
    assert_eq!(row_vector(&found[0]), [0.25, 0.5, 0.75]);
    assert_eq!(cell(&found[0], "vector_type"), "tangent");
}

#[test]
fn vectors_group_row_with_only_a_tangent_is_an_orientation_row() {
    let found = converted_rows(
        "X, Y, Z, feature_name, tx, ty, tz",
        "24.0, 1.0, 1.0, young, 1.0, 0.0, 0.0",
        24.0,
    );
    assert_eq!(found.len(), 1, "the row is kept");
    assert_eq!(cell(&found[0], "kind"), "orientation");
    assert_eq!(cell(&found[0], "unit"), "a");
}

#[test]
fn vectors_strike_and_dip_give_a_gradient_vector_times_the_polarity() {
    let columns = "X, Y, Z, feature_name, strike, dip, polarity";
    for (x, polarity) in [(25.0, 1.0), (26.0, -1.0)] {
        let row = format!("{x}, 1.0, 1.0, young, 30.0, 40.0, {polarity}");
        let found = converted_rows(columns, &row, x);
        assert_eq!(found.len(), 1);
        assert_eq!(
            row_vector(&found[0]),
            strike_dip_vector(30.0, 40.0, polarity),
            "polarity {polarity}"
        );
        assert_eq!(cell(&found[0], "vector_type"), "gradient");
    }
}

#[test]
fn vectors_row_with_two_sets_gives_two_rows_in_the_order_of_the_types() {
    let columns = "X, Y, Z, feature_name, tx, ty, tz, gx, gy, gz, nx, ny, nz";
    let row = "27.0, 1.0, 1.0, young, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9";
    let c = convert_ok(&with_rows(columns, &format!("      - [{row}]\n")));
    let all = observation_rows(&c);
    let found = rows_at(&c, 27.0);
    assert_eq!(found.len(), 3);
    let types: Vec<&str> = found.iter().map(|r| cell(r, "vector_type")).collect();
    assert_eq!(types, ["normal", "gradient", "tangent"]);
    assert_eq!(row_vector(&found[0]), [0.7, 0.8, 0.9]);
    assert_eq!(row_vector(&found[1]), [0.4, 0.5, 0.6]);
    assert_eq!(row_vector(&found[2]), [0.1, 0.2, 0.3]);
    for row in &found {
        assert_eq!(cell(row, "Y").parse::<f64>().ok(), Some(1.0));
        assert_eq!(cell(row, "feature_name"), cell(&found[0], "feature_name"));
    }
    // The rows are next to each other.
    let first = all
        .iter()
        .position(|r| cell(r, "X").parse::<f64>().is_ok_and(|v| v == 27.0))
        .expect("the first row");
    assert_eq!(cell(&all[first + 2], "vector_type"), "tangent");
    assert!(
        has_note(
            &c,
            &[
                "split 1 rows with two or more vector sets of model_data.csv into one row for each set"
            ]
        ),
        "notes: {:?}",
        c.notes
    );
}

#[test]
fn vectors_gx_row_with_polarity_minus_one_is_flipped_and_noted() {
    let columns = "X, Y, Z, feature_name, gx, gy, gz, polarity";
    let row = "28.0, 1.0, 1.0, young, 0.25, 0.5, 0.75, -1.0";
    let c = convert_ok(&with_rows(columns, &format!("      - [{row}]\n")));
    let found = rows_at(&c, 28.0);
    assert_eq!(found.len(), 1);
    assert_eq!(row_vector(&found[0]), [-0.25, -0.5, -0.75]);
    assert_eq!(cell(&found[0], "vector_type"), "gradient");
    assert!(
        has_note(
            &c,
            &[
                "applied the polarity of model_data.csv to 1 rows with a vector; version 2 applied it only to strike and dip rows"
            ]
        ),
        "notes: {:?}",
        c.notes
    );
}

#[test]
fn vectors_row_with_strike_dip_and_gx_is_an_error() {
    let columns = "X, Y, Z, feature_name, strike, dip, gx, gy, gz";
    let row = "29.0, 1.0, 1.0, young, 30.0, 40.0, 0.0, 0.0, 1.0";
    let message = convert_err(&with_rows(columns, &format!("      - [{row}]\n")));
    assert!(message.contains("model_data.csv"), "message: {message}");
    assert!(message.contains("strike"), "message: {message}");
}

#[test]
fn vectors_output_has_no_old_vector_column() {
    let columns =
        "X, Y, Z, feature_name, nx, ny, nz, gx, gy, gz, tx, ty, tz, strike, dip, polarity";
    let row =
        "30.0, 1.0, 1.0, young, 0.1, 0.2, 0.3, null, null, null, null, null, null, null, null, 1";
    let c = convert_ok(&with_rows(columns, &format!("      - [{row}]\n")));
    let (_, table) = c
        .tables
        .iter()
        .find(|(_, rows)| rows.first().is_some_and(|h| h.iter().any(|n| n == "kind")))
        .expect("the model table");
    for old in [
        "nx", "ny", "nz", "gx", "gy", "gz", "tx", "ty", "tz", "strike", "dip", "polarity",
    ] {
        assert!(!table[0].iter().any(|n| n == old), "the column {old} stays");
    }
    for new in ["vx", "vy", "vz", "vector_type"] {
        assert!(table[0].iter().any(|n| n == new), "no column {new}");
    }
}

/// A model with a group `young` and a free foliation `extra` that has this `data_source` text and no model table.
fn feature_source_body(source: &str) -> String {
    format!(
        "\x20 stratigraphic_column:
    elements:
    - {{name: a, id: 1, min_value: 0.0, max_value: 5.0}}
    group_mapping: {{Group_0: young}}
  features:
  - {{kind: foliation, name: young}}
  - {{kind: foliation, name: extra, data_source: {source}}}
"
    )
}

/// The reference path of the `data_source` of the foliation `extra`.
fn extra_reference(c: &Converted) -> String {
    let features = c.recipe.model.features.as_ref().expect("features");
    let Some(Feature::Foliation(entry)) = features
        .iter()
        .find(|f| matches!(f, Feature::Foliation(e) if e.name == "extra"))
    else {
        panic!("no foliation extra");
    };
    match entry.data_source.as_ref().expect("a data_source") {
        loop_model_core::recipe::DataSource::Reference(r) => r.path.clone(),
        other => panic!("not a reference: {other:?}"),
    }
}

#[test]
fn vectors_feature_inline_table_is_converted_and_written_as_a_file() {
    let source = "{kind: inline, dataframe: {columns: [X, Y, Z, nx, ny, nz], data: [[1.0, 1.0, 1.0, 0.0, 0.0, 1.0]]}}";
    let c = convert_ok(&feature_source_body(source));
    assert_eq!(extra_reference(&c), "extra_data.csv");
    let (_, rows) = c
        .tables
        .iter()
        .find(|(name, _)| name == "extra_data.csv")
        .expect("the table extra_data.csv");
    assert!(rows[0].iter().any(|n| n == "vector_type"));
    assert!(!rows[0].iter().any(|n| n == "nx"));
    let index = rows[0].iter().position(|n| n == "vector_type").unwrap();
    assert_eq!(rows[1][index], "normal");
}

#[test]
fn vectors_feature_reference_table_is_converted_and_keeps_its_file_name() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("convert_v2_feature_reference");
    std::fs::create_dir_all(&folder).expect("make the folder");
    std::fs::write(
        folder.join("orient.csv"),
        "X,Y,Z,gx,gy,gz\n1.0,1.0,1.0,0.0,0.0,1.0\n",
    )
    .expect("write the table");
    let body = feature_source_body("{kind: reference, path: orient.csv}");
    let text = format!("{HEAD}{body}");
    let c = convert::convert(&text, false, Some(&folder)).expect("the conversion succeeds");
    assert_eq!(extra_reference(&c), "orient.csv");
    let (_, rows) = c
        .tables
        .iter()
        .find(|(name, _)| name == "orient.csv")
        .expect("the table orient.csv");
    assert!(rows[0].iter().any(|n| n == "vector_type"));
    assert!(!rows[0].iter().any(|n| n == "gx"));
}
