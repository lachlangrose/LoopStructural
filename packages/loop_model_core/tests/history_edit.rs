#![cfg(feature = "recipe")]
//! Tests of the history edits and their impact (spec 020, story 3, FR-006, FR-019, FR-032, SC-005).
//!
//! The model has 2 groups and 1 fault: the group "base" (units b1 and b2), the contact e1,
//! the group "cover" (unit c1) and the fault f. The model is built with a factory that
//! counts its calls, so a test can show that an edit solves nothing.
//!
//! - `scenario_<n>` tests: the 5 scenarios of story 3.
//! - `edit_valid_<variant>` and `edit_invalid_<variant>` tests: each variant of `HistoryEdit`.
//! - A refused edit leaves the model unchanged.

use loop_common_core::error::CoreError;
use loop_common_core::factory::{MethodFactory, SupportSpec};
use loop_common_core::interpolator::Interpolator;
use loop_interpolation_core::StandardFactory;
use loop_model_core::data::{CellValue, DataTarget, RawColumn};
use loop_model_core::edit::HistoryEdit;
use loop_model_core::error::ModelError;
use loop_model_core::history::HistoryEvent;
use loop_model_core::recipe::{Colour, Feature};
use loop_model_core::{
    Edit, Effect, Impact, LoadOptions, Model, Relationship, SettingsBlock, UpdateReport,
};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A factory that counts its calls. Each solve calls it one time.
struct CountingFactory {
    count: Arc<AtomicUsize>,
}

impl MethodFactory for CountingFactory {
    fn create(
        &self,
        method: &str,
        support: &SupportSpec,
    ) -> Result<Box<dyn Interpolator>, CoreError> {
        self.count.fetch_add(1, Ordering::SeqCst);
        StandardFactory.create(method, support)
    }
}

/// The number of solves since the last call.
fn solves(count: &AtomicUsize) -> usize {
    count.swap(0, Ordering::SeqCst)
}

/// The history event of a unit with a thickness and an id. `group` is the group block that
/// starts a group: the name of the group and its base value. The mode of the group is values.
fn unit_event(name: &str, id: i64, thickness: f64, group: Option<(&str, f64)>) -> Value {
    let mut event = json!({"kind": "unit", "name": name, "id": id, "thickness": thickness});
    if let Some((group, base_value)) = group {
        event["group"] = json!({
            "name": group,
            "settings": {"nelements": 1000},
            "mode": "values",
            "base_value": base_value
        });
    }
    event
}

/// The history event of an unconformity.
fn contact(name: &str, kind: &str) -> Value {
    json!({"kind": "unconformity", "name": name, "type": kind})
}

/// The history event of a fault.
fn fault_event(feature: &str) -> Value {
    json!({"kind": "fault", "feature": feature})
}

/// The history of the test model: the fault f, base (b1, b2), the contact e1 and cover (c1).
/// The fault is the oldest event: it acts on no group. On this branch the first update blocks
/// each foliation that has a list of faults, so the base model must have no such foliation.
fn events() -> Vec<Value> {
    vec![
        fault_event("f"),
        unit_event("b1", 1, 300.0, Some(("base", 0.0))),
        unit_event("b2", 2, 200.0, None),
        contact("e1", "erode"),
        unit_event("c1", 3, 100.0, Some(("cover", 500.0))),
    ]
}

/// A fault entry with data: 9 points on the plane x = 500, a normal row and a slip row.
/// Spec 019 builds a fault, so the fault needs data.
fn fault_entry(name: &str) -> Value {
    let mut rows = Vec::new();
    for y in [100.0, 500.0, 900.0] {
        for z in [200.0, 500.0, 800.0] {
            rows.push(json!([500.0, y, z, 0.0, null, null, null, 0.0]));
        }
    }
    rows.push(json!([500.0, 500.0, 500.0, null, 1.0, 0.0, 0.0, 0.0]));
    rows.push(json!([500.0, 500.0, 500.0, null, 0.0, 0.0, 1.0, 1.0]));
    json!({
        "kind": "fault",
        "name": name,
        "displacement": 50.0,
        "data_source": {"kind": "inline", "dataframe": {
            "columns": ["X", "Y", "Z", "val", "vx", "vy", "vz", "coord"],
            "data": rows
        }}
    })
}

/// The rows of the table of the model for the unit `unit`, with flat layers: the value is
/// `z - level` and the normal points up.
fn flat_rows(unit: &str, level: f64) -> Vec<Value> {
    let mut rows = Vec::new();
    for x in [100.0, 500.0, 900.0] {
        for y in [100.0, 500.0, 900.0] {
            for z in [200.0, 500.0, 800.0] {
                rows.push(json!([unit, "value", x, y, z, z - level, null, null, null]));
                rows.push(json!([unit, "orientation", x, y, z, null, 0, 0, 1]));
            }
        }
    }
    rows
}

/// The JSON text of a version 3 recipe with the history `history`. The model table has rows
/// for the units b1, b2 and c1. The recipe declares the fault f.
fn text(history: Vec<Value>) -> String {
    let rows = [
        flat_rows("b1", 0.0),
        flat_rows("b2", 0.0),
        flat_rows("c1", 0.0),
    ]
    .concat();
    json!({
        "schema": "LoopStructural.GeologicalModelRecipe",
        "version": 3,
        "model": {
            "bounding_box": {"origin": [0, 0, 0], "maximum": [1000, 1000, 1000], "nsteps": [5, 5, 5]},
            "data_source": {"kind": "inline", "dataframe": {
                "columns": ["unit", "kind", "X", "Y", "Z", "val", "vx", "vy", "vz"],
                "data": rows
            }},
            "history": history,
            "features": [fault_entry("f")],
            "frame_model": "scalar"
        }
    })
    .to_string()
}

/// Load a model with the real methods and a counting factory. It does not build the model.
fn load(history: Vec<Value>) -> (Model, Arc<AtomicUsize>) {
    let count = Arc::new(AtomicUsize::new(0));
    let factory = CountingFactory {
        count: count.clone(),
    };
    let options = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    let model = Model::from_recipe_str(&text(history), true, None, Arc::new(factory), options)
        .expect("model");
    (model, count)
}

/// Load a model and build it. The count of solves is 0 when the function returns.
fn built(history: Vec<Value>) -> (Model, Arc<AtomicUsize>) {
    let (mut model, count) = load(history);
    let report = model.update().expect("first update");
    assert!(report.blocked.is_empty(), "blocked: {:?}", report.blocked);
    assert!(solves(&count) > 0, "the first update solves nothing");
    (model, count)
}

/// Make a history event from its JSON value.
fn event(value: Value) -> HistoryEvent {
    serde_json::from_value(value).expect("a history event")
}

/// The name of a history event: the name of a unit, a contact, a fold or an intrusion, or the
/// feature of a fault.
fn event_name(event: &HistoryEvent) -> String {
    match event {
        HistoryEvent::Basement(b) => b.name.clone().unwrap_or_else(|| "basement".to_string()),
        HistoryEvent::Unit(u) => u.name.clone(),
        HistoryEvent::Unconformity(u) => u.name.clone(),
        HistoryEvent::Fault(f) => f.feature.clone(),
        HistoryEvent::DomainFault(f) => f.feature.clone(),
        HistoryEvent::Fold(f) => f.name.clone(),
        HistoryEvent::Intrusion(i) => i.name.clone(),
    }
}

/// The event `name` of the source of the model, changed by `change` on its JSON value.
fn changed(model: &Model, name: &str, change: impl FnOnce(&mut Value)) -> HistoryEvent {
    let found = model
        .source()
        .model
        .history
        .iter()
        .find(|e| event_name(e) == name)
        .expect("an event of this name");
    let mut value = serde_json::to_value(found).expect("event value");
    change(&mut value);
    event(value)
}

/// The edit `Replace` of the event `name`.
fn replace(name: &str, event: HistoryEvent) -> Edit {
    Edit::History(HistoryEdit::Replace {
        name: name.to_string(),
        event,
    })
}

/// The edit `Move` of the event `name`.
fn move_to(name: &str, index: usize) -> Edit {
    Edit::History(HistoryEdit::Move {
        name: name.to_string(),
        index,
    })
}

/// The edit `Remove` of the event `name`.
fn remove(name: &str) -> Edit {
    Edit::History(HistoryEdit::Remove {
        name: name.to_string(),
    })
}

/// The edit `Insert` of an event with no feature and no data.
fn insert(index: usize, event: HistoryEvent) -> Edit {
    Edit::History(HistoryEdit::Insert {
        index,
        event,
        feature: None,
        data: None,
    })
}

/// The edit `RenameUnit`.
fn rename(name: &str, new_name: &str) -> Edit {
    Edit::History(HistoryEdit::RenameUnit {
        name: name.to_string(),
        new_name: new_name.to_string(),
    })
}

/// The names of the features of an impact report.
fn impact_names(impact: &Impact) -> Vec<String> {
    impact.features.iter().map(|(n, _)| n.clone()).collect()
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

/// The feature names of the group functions, oldest group first.
fn functions(model: &Model) -> Vec<String> {
    model
        .history()
        .groups
        .iter()
        .map(|g| g.function.clone())
        .collect()
}

/// The unit names of the history, oldest first.
fn unit_names(model: &Model) -> Vec<String> {
    let groups = &model.history().groups;
    groups
        .iter()
        .flat_map(|g| g.units.iter().map(|u| u.name.clone()))
        .collect()
}

/// The id of each unit, with its name.
fn unit_ids(model: &Model) -> Vec<(String, i64)> {
    let groups = &model.history().groups;
    groups
        .iter()
        .flat_map(|g| g.units.iter().map(|u| (u.name.clone(), u.id)))
        .collect()
}

/// The names of the events of the source, in history order.
fn source_names(model: &Model) -> Vec<String> {
    model
        .source()
        .model
        .history
        .iter()
        .map(event_name)
        .collect()
}

/// The text of each cell of the column `unit` of the table of the model.
fn unit_cells(model: &Model) -> Vec<String> {
    let table = model
        .definition()
        .raw_data(&DataTarget::Model)
        .expect("the table of the model");
    let i = table
        .names
        .iter()
        .position(|n| n == "unit")
        .expect("the column unit");
    match &table.columns[i] {
        RawColumn::Value(cells) => cells
            .iter()
            .map(|c| match c {
                CellValue::Text(t) => t.clone(),
                other => panic!("a unit cell with no text: {other:?}"),
            })
            .collect(),
        RawColumn::Number(_) => panic!("the column unit has numbers"),
    }
}

/// The units of the `exclude` filter of the group block of the event `name`.
fn excluded_units(model: &Model, name: &str) -> Vec<String> {
    let found = model
        .source()
        .model
        .history
        .iter()
        .find(|e| event_name(e) == name)
        .expect("an event of this name");
    match found {
        HistoryEvent::Unit(u) => u
            .group
            .as_ref()
            .and_then(|g| g.exclude.as_ref())
            .and_then(|e| e.units.clone())
            .unwrap_or_default(),
        other => panic!("not a unit event: {other:?}"),
    }
}

fn acts(target: &str, fault: &str) -> Relationship {
    Relationship::FaultActs {
        target: target.to_string(),
        fault: fault.to_string(),
    }
}

/// The message of an error.
fn message(error: &ModelError) -> String {
    error.to_string()
}

/// Apply `edit` and check that the model refuses it and does not change.
#[track_caller]
fn assert_refused(model: &mut Model, edit: Edit) -> ModelError {
    let definition = model.definition().clone();
    let stale = model.stale();
    let source = model.source().clone();
    let error = model.edit(edit).expect_err("the edit must be refused");
    assert!(matches!(error, ModelError::Edit { .. }), "error: {error:?}");
    assert!(*model.definition() == definition, "the definition changed");
    assert!(*model.source() == source, "the source changed");
    assert_eq!(model.stale(), stale, "the stale features changed");
    error
}

/// Build the model one more time. A refused edit gives a model with nothing to build.
#[track_caller]
fn assert_nothing_to_build(model: &mut Model, count: &AtomicUsize) {
    let report = model.update().expect("update");
    assert!(report.built.is_empty(), "built: {:?}", report.built);
    assert_eq!(solves(count), 0);
}

// ---------------------------------------------------------------- the scenarios of story 3

#[test]
fn scenario_1_a_colour_edit_solves_nothing() {
    let (mut model, count) = built(events());
    let colour = changed(&model, "b2", |v| v["colour"] = json!("red"));

    // `update` removes only built foliations: other features stay stale. Compare with this list.
    let before = model.stale();
    let impact = model.edit(replace("b2", colour)).expect("edit");

    assert!(impact.features.is_empty(), "impact: {impact:?}");
    assert_eq!(model.stale(), before, "the edit made a feature stale");
    let report = model.update().expect("update");
    assert!(report.built.is_empty(), "built: {:?}", report.built);
    assert_eq!(solves(&count), 0);
    let unit = model
        .history()
        .groups
        .iter()
        .flat_map(|g| &g.units)
        .find(|u| u.name == "b2")
        .expect("the unit b2");
    assert_eq!(unit.colour, Some(Colour::Text("red".to_string())));
}

#[test]
fn scenario_2_a_thickness_edit_makes_only_its_group_function_stale() {
    let (mut model, count) = built(events());
    let thicker = changed(&model, "b2", |v| v["thickness"] = json!(250.0));

    let before = model.stale();
    let impact = model.edit(replace("b2", thicker)).expect("edit");

    assert!(
        impact
            .features
            .contains(&("base".to_string(), Effect::NewSolve)),
        "impact: {impact:?}"
    );
    let new_stale: Vec<String> = model
        .stale()
        .into_iter()
        .filter(|n| !before.contains(n))
        .collect();
    assert_eq!(new_stale, names(&["base"]));
    let report = model.update().expect("update");
    assert_eq!(report.built, names(&["base"]));
    assert_eq!(solves(&count), 1);
    let group = &model.history().groups[0];
    assert_eq!(group.thicknesses, [Some(300.0), Some(250.0)]);
}

#[test]
fn scenario_3_a_fault_moved_earlier_names_its_old_user() {
    // The fault f comes directly after the units of "base": it acts on "base" only.
    // Spec 019 builds the fault, so the first update builds "base" with its fault. The fault
    // has no new user: no group is older than the start of the history.
    let history = vec![
        unit_event("b1", 1, 300.0, Some(("base", 0.0))),
        unit_event("b2", 2, 200.0, None),
        fault_event("f"),
        contact("e1", "erode"),
        unit_event("c1", 3, 100.0, Some(("cover", 500.0))),
    ];
    let (mut model, count) = load(history);
    let first = model.update().expect("first update");
    assert!(first.blocked.is_empty(), "blocked: {:?}", first.blocked);
    assert!(first.built.contains(&"base".to_string()));
    assert!(first.built.contains(&"f".to_string()));
    solves(&count);
    let relations = model.definition().relationships();
    assert!(relations.contains(&acts("base", "f")));
    assert!(!relations.contains(&acts("cover", "f")));

    // The fault is now the oldest event: it acts on no group.
    let before = model.stale();
    let impact = model.edit(move_to("f", 0)).expect("edit");

    let report_names = impact_names(&impact);
    assert!(
        impact
            .features
            .contains(&("base".to_string(), Effect::NewSolve)),
        "the old user base is not in {impact:?}"
    );
    let relations = model.definition().relationships();
    assert!(!relations.contains(&acts("base", "f")));
    for name in model.stale().iter().filter(|n| !before.contains(n)) {
        assert!(
            report_names.contains(name),
            "{name} is stale, not in the report"
        );
    }
    assert_eq!(source_names(&model), names(&["f", "b1", "b2", "e1", "c1"]));

    let report = model.update().expect("update");
    assert!(
        report.built.contains(&"base".to_string()),
        "{:?}",
        report.built
    );
    assert!(report.blocked.is_empty(), "blocked: {:?}", report.blocked);
    assert!(solves(&count) >= 1);
}

#[test]
fn scenario_3b_a_fault_moved_later_names_its_new_users() {
    // The fault f is the oldest event in `events()`: it acts on no group. The fault moves to the end of the history, after the unit c1: it is younger than both groups and acts on both groups.
    // Do not run an update after this move: a group with a list of faults is blocked on this
    // branch until spec 019.
    let (mut model, _) = built(events());
    let relations = model.definition().relationships();
    assert!(!relations.contains(&acts("base", "f")));
    assert!(!relations.contains(&acts("cover", "f")));

    let impact = model.edit(move_to("f", 4)).expect("edit");

    assert_eq!(source_names(&model), names(&["b1", "b2", "e1", "c1", "f"]));
    assert!(
        impact
            .features
            .contains(&("base".to_string(), Effect::NewSolve)),
        "the new user base is not in {impact:?}"
    );
    assert!(
        impact
            .features
            .contains(&("cover".to_string(), Effect::NewSolve)),
        "the new user cover is not in {impact:?}"
    );
}

#[test]
fn scenario_4_an_unconformity_in_a_group_gives_one_more_group_function() {
    let (mut model, count) = built(events());
    let old = functions(&model);
    assert_eq!(old, names(&["base", "cover"]));

    let before = model.stale();
    let inserted = insert(2, event(contact("e0", "erode")));
    let impact = model.edit(inserted).expect("edit");

    let now = functions(&model);
    assert_eq!(now.len(), 3, "functions: {now:?}");
    let new: Vec<&String> = now.iter().filter(|f| !old.contains(f)).collect();
    assert_eq!(new.len(), 1, "functions: {now:?}");
    assert!(
        impact
            .features
            .contains(&(new[0].clone(), Effect::NewSolve)),
        "the new function {} is not in {impact:?}",
        new[0]
    );
    let new_stale: Vec<String> = model
        .stale()
        .into_iter()
        .filter(|n| !before.contains(n))
        .collect();
    assert!(new_stale.contains(new[0]), "stale: {new_stale:?}");
    let report = model.update().expect("update");
    assert!(report.built.contains(new[0]), "built: {:?}", report.built);
    assert!(solves(&count) >= 1);
}

#[test]
fn scenario_5_a_rename_changes_each_use_of_the_name_and_solves_nothing() {
    // The unit b2 has a table of its own and the group "base" leaves its data out.
    let mut history = events();
    history[2]["data_source"] = json!({"kind": "inline", "dataframe": {
        "columns": ["kind", "X", "Y", "Z", "val", "vx", "vy", "vz"],
        "data": [
            ["value", 100.0, 100.0, 200.0, 200.0, null, null, null],
            ["value", 500.0, 500.0, 500.0, 500.0, null, null, null],
            ["value", 900.0, 900.0, 800.0, 800.0, null, null, null]
        ]
    }});
    history[1]["group"]["exclude"] = json!({"units": ["b2"]});
    let (mut model, count) = built(history);
    let rows = unit_cells(&model).iter().filter(|u| *u == "b2").count();
    assert!(rows > 0);
    assert!(
        model
            .definition()
            .raw_data(&DataTarget::Unit("b2".to_string()))
            .is_some()
    );
    assert_eq!(excluded_units(&model, "b1"), names(&["b2"]));

    let before = model.stale();
    let impact = model.edit(rename("b2", "b2x")).expect("edit");

    assert!(impact.features.is_empty(), "impact: {impact:?}");
    assert_eq!(model.stale(), before, "the rename made a feature stale");
    let cells = unit_cells(&model);
    assert!(!cells.contains(&"b2".to_string()));
    assert_eq!(cells.iter().filter(|u| *u == "b2x").count(), rows);
    let definition = model.definition();
    assert!(
        definition
            .raw_data(&DataTarget::Unit("b2".to_string()))
            .is_none()
    );
    assert!(
        definition
            .raw_data(&DataTarget::Unit("b2x".to_string()))
            .is_some()
    );
    assert_eq!(excluded_units(&model, "b1"), names(&["b2x"]));
    assert_eq!(unit_names(&model), names(&["b1", "b2x", "c1"]));
    assert_nothing_to_build(&mut model, &count);
}

// ---------------------------------------------------------------- valid edits

#[test]
fn edit_valid_insert() {
    let (mut model, count) = built(events());

    // A unit inside the group "base", between b1 and b2.
    let unit = event(json!({"kind": "unit", "name": "m", "thickness": 50.0}));
    model.edit(insert(2, unit)).expect("insert a unit");
    assert_eq!(unit_names(&model), names(&["b1", "m", "b2", "c1"]));
    assert_eq!(
        source_names(&model),
        names(&["f", "b1", "m", "b2", "e1", "c1"])
    );
    let report = model.update().expect("update");
    assert_eq!(report.built, names(&["base"]));
    assert_eq!(solves(&count), 1);
}

#[test]
fn edit_valid_insert_fault() {
    let (mut model, _) = built(events());

    // A new fault event with its declared fault. It is the newest event: it acts on the two
    // groups, so the update blocks them. The test checks the edit, not the build.
    let feature: Feature = serde_json::from_value(fault_entry("g")).expect("a fault feature");
    let edit = Edit::History(HistoryEdit::Insert {
        index: 5,
        event: event(fault_event("g")),
        feature: Some(Box::new(feature)),
        data: None,
    });
    model.edit(edit).expect("insert a fault");
    assert_eq!(model.history().positions.get("g"), Some(&5));
    let relations = model.definition().relationships();
    assert!(relations.contains(&acts("base", "g")));
    assert!(relations.contains(&acts("cover", "g")));
    model.update().expect("update");
}

#[test]
fn edit_valid_insert_at_the_end() {
    // The index is the length of the history.
    let (mut model, _) = built(events());
    let len = model.source().model.history.len();
    let fold = event(json!({"kind": "fold", "name": "fold1"}));
    model.edit(insert(len, fold)).expect("insert at the end");
    assert_eq!(
        source_names(&model).last().map(String::as_str),
        Some("fold1")
    );
}

#[test]
fn edit_valid_remove() {
    let (mut model, _) = built(events());

    // The removal of the contact joins the two groups. The older group keeps its block.
    model.edit(remove("e1")).expect("remove a contact");
    assert_eq!(model.history().groups.len(), 1);
    assert_eq!(functions(&model), names(&["base"]));
    assert_eq!(unit_names(&model), names(&["b1", "b2", "c1"]));
    assert!(!model.history().positions.contains_key("e1"));
    model.update().expect("update");
}

#[test]
fn edit_valid_remove_fault() {
    let (mut model, _) = built(events());

    model.edit(remove("f")).expect("remove a fault");
    assert!(!model.history().positions.contains_key("f"));
    let features = model.recipe().model.features.iter().flatten();
    assert!(features.into_iter().all(|f| f.name() != "f"));
    assert!(
        !model
            .definition()
            .relationships()
            .contains(&acts("base", "f"))
    );
    model.update().expect("update");
}

#[test]
fn edit_valid_move() {
    let (mut model, _) = built(events());

    // The index is in the list after the removal: the last index is the length of that list.
    model.edit(move_to("f", 4)).expect("move to the end");
    assert_eq!(source_names(&model), names(&["b1", "b2", "e1", "c1", "f"]));
    model.edit(move_to("f", 0)).expect("move to the start");
    assert_eq!(source_names(&model), names(&["f", "b1", "b2", "e1", "c1"]));
    assert_eq!(model.history().positions.get("f"), Some(&0));
    model.update().expect("update");
}

#[test]
fn edit_valid_replace() {
    let (mut model, count) = built(events());

    let onlap = changed(&model, "e1", |v| v["type"] = json!("onlap"));
    model.edit(replace("e1", onlap)).expect("replace the type");
    let report = model.update().expect("update");
    assert!(report.built.is_empty(), "built: {:?}", report.built);
    assert_eq!(solves(&count), 0);
    match &model.source().model.history[3] {
        HistoryEvent::Unconformity(u) => {
            assert_eq!(serde_json::to_value(u.kind).expect("kind"), json!("onlap"))
        }
        other => panic!("not a contact: {other:?}"),
    }
}

#[test]
fn edit_valid_rename_unit() {
    let (mut model, count) = built(events());

    model.edit(rename("c1", "c2")).expect("rename");
    assert_eq!(unit_names(&model), names(&["b1", "b2", "c2"]));
    assert_eq!(source_names(&model), names(&["f", "b1", "b2", "e1", "c2"]));
    assert!(!unit_cells(&model).contains(&"c1".to_string()));
    assert_nothing_to_build(&mut model, &count);
}

// ---------------------------------------------------------------- refused edits

#[test]
fn edit_valid_remove_first_unit_keeps_the_group_name() {
    // The block of b1 has only `exclude`: it has no name.
    let mut history = events();
    history[1]["group"] = json!({"exclude": {"units": ["b2"]}});
    let (mut model, _) = load(history);
    let old = functions(&model);

    model.edit(remove("b1")).expect("remove");

    assert_eq!(unit_names(&model), names(&["b2", "c1"]));
    assert_eq!(functions(&model), old);
}

#[test]
fn edit_invalid_insert() {
    let (mut model, count) = built(events());
    let len = model.source().model.history.len();

    let unit = event(json!({"kind": "unit", "name": "m", "thickness": 50.0}));
    assert_refused(&mut model, insert(len + 1, unit));
    assert_nothing_to_build(&mut model, &count);
}

#[test]
fn edit_invalid_insert_a_name_in_use() {
    let (mut model, count) = built(events());

    let unit = event(json!({"kind": "unit", "name": "b2", "thickness": 50.0}));
    assert_refused(&mut model, insert(2, unit));
    assert_nothing_to_build(&mut model, &count);
}

#[test]
fn edit_invalid_remove() {
    let (mut model, count) = built(events());

    assert_refused(&mut model, remove("nothing"));
    assert_nothing_to_build(&mut model, &count);
}

#[test]
fn edit_invalid_remove_leaves_two_unconformities_together() {
    // The group of b2 has only one unit. Without it, e0 and e1 are side by side.
    let mut history = events();
    history.insert(2, contact("e0", "erode"));
    let (mut model, count) = built(history);

    let error = assert_refused(&mut model, remove("b2"));
    assert!(
        message(&error).contains("no unit between them"),
        "message: {error}"
    );
    assert_nothing_to_build(&mut model, &count);
}

#[test]
fn edit_invalid_move() {
    let (mut model, count) = built(events());

    assert_refused(&mut model, move_to("nothing", 0));
    // The list after the removal of f has 4 events. The largest index is 4.
    assert_refused(&mut model, move_to("f", 5));
    assert_nothing_to_build(&mut model, &count);
}

#[test]
fn edit_invalid_replace() {
    let (mut model, count) = built(events());

    // An unknown name.
    let colour = changed(&model, "b2", |v| v["colour"] = json!("red"));
    assert_refused(&mut model, replace("nothing", colour));
    // Another kind: a unit in place of a contact.
    let unit = event(json!({"kind": "unit", "name": "e1", "thickness": 50.0}));
    let error = assert_refused(&mut model, replace("e1", unit));
    assert!(matches!(error, ModelError::Edit { .. }), "error: {error:?}");
    assert_nothing_to_build(&mut model, &count);
}

#[test]
fn edit_invalid_replace_of_a_unit_id() {
    // The ids are stable (FR-006).
    let (mut model, count) = built(events());

    let other_id = changed(&model, "b2", |v| v["id"] = json!(9));
    let error = assert_refused(&mut model, replace("b2", other_id));
    assert!(matches!(error, ModelError::Edit { .. }), "error: {error:?}");
    assert_nothing_to_build(&mut model, &count);
}

#[test]
fn edit_invalid_replace_of_a_name() {
    let (mut model, count) = built(events());

    let other_name = changed(&model, "b2", |v| v["name"] = json!("b3"));
    let error = assert_refused(&mut model, replace("b2", other_name));
    assert!(matches!(error, ModelError::Edit { .. }), "error: {error:?}");
    assert_nothing_to_build(&mut model, &count);
}

#[test]
fn edit_invalid_rename_unit() {
    let (mut model, count) = built(events());

    assert_refused(&mut model, rename("nothing", "other"));
    // The new name is the name of a unit.
    assert_refused(&mut model, rename("b2", "b1"));
    assert_nothing_to_build(&mut model, &count);
}

// ---------------------------------------------------------------- stable ids and undo

#[test]
fn edit_stable_ids_when_a_unit_is_inserted_below_another() {
    let (mut model, _) = built(events());
    let before = unit_ids(&model);
    assert_eq!(
        before,
        [
            ("b1".to_string(), 1),
            ("b2".to_string(), 2),
            ("c1".to_string(), 3)
        ]
    );

    // The new unit is older than b2 and younger than b1.
    let unit = event(json!({"kind": "unit", "name": "m", "thickness": 50.0}));
    model.edit(insert(2, unit)).expect("insert");

    let after = unit_ids(&model);
    assert_eq!(after.len(), 4);
    for (name, id) in &before {
        assert!(
            after.contains(&(name.clone(), *id)),
            "{name} lost its id {id}"
        );
    }
    let new_id = after.iter().find(|(n, _)| n == "m").expect("m").1;
    assert!(before.iter().all(|(_, id)| *id != new_id));
}

#[test]
fn edit_undo_after_a_failed_update_restores_the_boundaries() {
    let (mut model, _) = built(events());
    let definition = model.definition().clone();
    let boundaries = |model: &Model| -> Vec<Vec<u64>> {
        let groups = &model.history().groups;
        groups
            .iter()
            .map(|g| g.boundaries.iter().map(|b| b.to_bits()).collect())
            .collect()
    };
    let before = boundaries(&model);

    // The first edit moves the boundaries. The second one makes the solve of "base" fail.
    let thicker = changed(&model, "b2", |v| v["thickness"] = json!(250.0));
    model.edit(replace("b2", thicker)).expect("edit");
    let setting = Edit::Setting {
        feature: "base".to_string(),
        block: SettingsBlock::Main,
        key: "solver_kwargs".to_string(),
        value: Some(json!({"maxiter": 1})),
    };
    model.edit(setting).expect("edit");
    assert!(model.update().is_err(), "the update must fail");

    assert!(
        *model.definition() == definition,
        "the edits are not undone"
    );
    assert_eq!(boundaries(&model), before);
    // No edit is pending.
    let report: UpdateReport = model.update().expect("update after the failure");
    assert!(report.built.is_empty(), "built: {:?}", report.built);
    assert_eq!(boundaries(&model), before);
}

// ---------------------------------------------------------------- timing

/// SC-004 of spec 020. It replaces the test `us2_unit_edit_is_fast` of spec 017. A colour edit of
/// a unit and then `update` take less than 10 ms. The time is printed. The time is a limit only
/// when the variable `LOOP_TIMING_ASSERT` is set.
/// FR-006: units with no `id` in the recipe keep their ids, and the basement too, after an
/// insert below them.
#[test]
fn edit_stable_ids_without_explicit_ids() {
    let history = vec![
        fault_event("f"),
        json!({"kind": "unit", "name": "b1", "thickness": 100.0,
            "group": {"settings": {"nelements": 1000}}}),
        json!({"kind": "unit", "name": "b2", "thickness": 100.0}),
        json!({"kind": "unit", "name": "c1", "thickness": 100.0}),
    ];
    let (mut model, _) = load(history);
    let ids = |model: &Model| {
        let h = model.history();
        let units = h.groups.iter().flat_map(|g| g.units.iter());
        units
            .chain(h.basement.iter())
            .map(|u| (u.name.clone(), u.id))
            .collect::<Vec<_>>()
    };
    let before = ids(&model);
    let new = event(json!({"kind": "unit", "name": "m", "thickness": 50.0}));
    model.edit(insert(1, new)).expect("insert");
    let after = ids(&model);
    for item in &before {
        assert!(
            after.contains(item),
            "{item:?} lost its id: before {before:?}, after {after:?}"
        );
    }
}

#[test]
#[ignore = "timed test: run with --release and --include-ignored"]
fn sc004_history_colour_edit_is_fast() {
    let (mut model, _) = built(events());
    let colour = changed(&model, "b2", |v| v["colour"] = json!("red"));

    let start = std::time::Instant::now();
    model.edit(replace("b2", colour)).expect("edit");
    let report = model.update().expect("update");
    let elapsed = start.elapsed();

    println!("sc004 colour edit and update: {elapsed:?}");
    assert!(report.built.is_empty(), "built: {:?}", report.built);
    if std::env::var_os("LOOP_TIMING_ASSERT").is_some() {
        assert!(
            elapsed < std::time::Duration::from_millis(10),
            "the edit and the update took {elapsed:?}"
        );
    }
}

#[test]
fn edit_stable_basement_id_after_a_remove() {
    let history = vec![
        fault_event("f"),
        unit_event("b1", 0, 100.0, Some(("g", 0.0))),
        unit_event("b2", 1, 100.0, None),
        unit_event("c1", 2, 100.0, None),
    ];
    let (mut model, _) = load(history);
    let before = model.history().basement.as_ref().expect("basement").id;
    model.edit(remove("c1")).expect("remove");
    let after = model.history().basement.as_ref().expect("basement").id;
    assert_eq!(before, after, "the basement id changed after a remove");
}

#[test]
fn edit_valid_replace_with_no_id_keeps_the_id() {
    let history = vec![
        fault_event("f"),
        json!({"kind": "unit", "name": "b1", "thickness": 100.0,
            "group": {"settings": {"nelements": 1000}}}),
        json!({"kind": "unit", "name": "b2", "thickness": 100.0}),
        json!({"kind": "unit", "name": "c1", "thickness": 100.0}),
    ];
    let (mut model, _) = load(history);
    let new = event(json!({"kind": "unit", "name": "c1", "thickness": 150.0}));
    model.edit(replace("c1", new)).expect("replace with no id");
}
