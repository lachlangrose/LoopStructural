//! Tests of the events, the relationships and the build order of a definition.
#![cfg(feature = "recipe")]

pub mod common;

use common::{TestFactory, make_engine, recipe_text_raw};
use loop_model_core::api::{Engine, LoadOptions};
use loop_model_core::recipe::{
    AbutEntry, CutEntry, Keep, RegionEntry, RegionKind, Side, UnconformityType,
};
use loop_model_core::{Definition, Event, EventKind, Relationship};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Arc;

/// Make an engine from the JSON text of each feature entry.
fn engine(entries: &[&str]) -> Engine {
    make_engine(&text(entries), 1)
}

/// Make the recipe text from the JSON text of each feature entry.
fn text(entries: &[&str]) -> String {
    let entries: Vec<String> = entries.iter().map(|e| e.to_string()).collect();
    recipe_text_raw(&entries)
}

/// Add an `unconformities` list to a recipe text.
fn with_unconformities(text: &str, list: &str) -> String {
    let key = r#""features":"#;
    assert!(text.contains(key));
    text.replacen(key, &format!(r#""unconformities":[{list}],{key}"#), 1)
}

/// Compare two lists as sets. The lists must also have the same length.
#[track_caller]
fn assert_same<T: PartialEq + std::fmt::Debug>(actual: &[T], expected: &[T], what: &str) {
    let missing: Vec<&T> = expected.iter().filter(|e| !actual.contains(e)).collect();
    let extra: Vec<&T> = actual.iter().filter(|a| !expected.contains(a)).collect();
    assert!(
        missing.is_empty() && extra.is_empty() && actual.len() == expected.len(),
        "{what}: missing {missing:?}, extra {extra:?}, {} found, {} expected",
        actual.len(),
        expected.len()
    );
}

/// Make the event of a feature.
fn feature(name: &str, kind: EventKind) -> Event {
    Event {
        name: name.into(),
        kind,
        value: None,
        contact: None,
        frame_block: false,
    }
}

/// Make the event of an unconformity.
fn unconformity(name: &str, value: f64, contact: Option<UnconformityType>) -> Event {
    Event {
        value: Some(value),
        contact,
        ..feature(name, EventKind::Unconformity)
    }
}

/// Assert that the build order has `first` before `second`.
#[track_caller]
fn assert_before(order: &[String], first: &str, second: &str) {
    let at = |name: &str| {
        order
            .iter()
            .position(|n| n == name)
            .unwrap_or_else(|| panic!("{name} is not in the build order {order:?}"))
    };
    assert!(
        at(first) < at(second),
        "{first} is not before {second} in {order:?}"
    );
}

/// Return the build order of a definition.
fn order(definition: &Definition) -> Vec<String> {
    definition.build_order().expect("build order")
}

const FAULT_F: &str = r#"{"kind":"fault","name":"f","displacement":1.0}"#;
const FRAME_G: &str = r#"{"kind":"fold_frame","name":"g"}"#;
const FOLIATION_A: &str = r#"{"kind":"foliation","name":"a"}"#;

#[test]
fn fault_acts() {
    let engine = engine(&[FAULT_F, r#"{"kind":"foliation","name":"a","faults":["f"]}"#]);
    assert_same(
        &engine.definition().relationships(),
        &[Relationship::FaultActs {
            target: "a".into(),
            fault: "f".into(),
        }],
        "relationships",
    );
    assert_same(
        &engine.definition().events(),
        &[
            feature("f", EventKind::Fault),
            feature("a", EventKind::Foliation),
        ],
        "events",
    );
}

#[test]
fn abut() {
    let engine = engine(&[
        FAULT_F,
        r#"{"kind":"fault","name":"h","displacement":1.0,"abuts":[{"fault":"f","side":-1}]}"#,
    ]);
    assert_same(
        &engine.definition().relationships(),
        &[Relationship::Abut {
            target: "h".into(),
            entry: AbutEntry {
                fault: "f".into(),
                side: Side::Negative,
            },
        }],
        "relationships",
    );
}

#[test]
fn splay() {
    let engine = engine(&[
        FAULT_F,
        r#"{"kind":"fault","name":"h","displacement":1.0,"splays":["f"]}"#,
    ]);
    assert_same(
        &engine.definition().relationships(),
        &[Relationship::Splay {
            target: "h".into(),
            host: "f".into(),
        }],
        "relationships",
    );
}

#[test]
fn folds() {
    // The three forms: a fold block, a folded foliation and a folded fold frame.
    let engine = engine(&[
        FRAME_G,
        r#"{"kind":"foliation","name":"a","fold":{"fold_frame":"g"}}"#,
        r#"{"kind":"folded_foliation","name":"b","fold_frame":"g"}"#,
        r#"{"kind":"folded_fold_frame","name":"c","fold_frame":"g"}"#,
    ]);
    let expected = ["a", "b", "c"].map(|target| Relationship::Folds {
        target: target.into(),
        frame: "g".into(),
    });
    assert_same(
        &engine.definition().relationships(),
        &expected,
        "relationships",
    );
    assert_same(
        &engine.definition().events(),
        &[
            feature("g", EventKind::FoldFrame),
            feature("a", EventKind::Foliation),
            feature("b", EventKind::FoldedFoliation),
            feature("c", EventKind::FoldedFoldFrame),
        ],
        "events",
    );
}

#[test]
fn cut() {
    let engine = engine(&[
        FOLIATION_A,
        r#"{"kind":"domain_fault","name":"d","cut_by":[{"feature":"a","keep":"above","value":2.5}]}"#,
    ]);
    assert_same(
        &engine.definition().relationships(),
        &[Relationship::Cut {
            target: "d".into(),
            entry: CutEntry {
                feature: "a".into(),
                keep: Keep::Above,
                value: 2.5,
            },
        }],
        "relationships",
    );
    assert_same(
        &engine.definition().events(),
        &[
            feature("a", EventKind::Foliation),
            feature("d", EventKind::DomainFault),
            unconformity("a", 2.5, None),
        ],
        "events",
    );
}

#[test]
fn region() {
    let engine = engine(&[
        FOLIATION_A,
        r#"{"kind":"foliation","name":"b","regions":[
            {"kind":"positive","feature":"a"},
            {"kind":"negative","point":[1.0,2.0,3.0],"vector":[0.0,0.0,1.0]}]}"#,
    ]);
    assert_same(
        &engine.definition().relationships(),
        &[
            Relationship::Region {
                target: "b".into(),
                entry: RegionEntry {
                    feature: Some("a".into()),
                    kind: RegionKind::Positive,
                    point: None,
                    vector: None,
                },
            },
            Relationship::Region {
                target: "b".into(),
                entry: RegionEntry {
                    feature: None,
                    kind: RegionKind::Negative,
                    point: Some([1.0, 2.0, 3.0]),
                    vector: Some([0.0, 0.0, 1.0]),
                },
            },
        ],
        "relationships",
    );
}

#[test]
fn region_everywhere_has_no_source_event() {
    let engine = engine(&[r#"{"kind":"foliation","name":"a","regions":[{"kind":"everywhere"}]}"#]);
    assert_same(
        &engine.definition().relationships(),
        &[Relationship::Region {
            target: "a".into(),
            entry: RegionEntry {
                feature: None,
                kind: RegionKind::Everywhere,
                point: None,
                vector: None,
            },
        }],
        "relationships",
    );
    assert_same(
        &engine.definition().events(),
        &[feature("a", EventKind::Foliation)],
        "events",
    );
    assert_eq!(order(engine.definition()), ["a"]);
}

#[test]
fn unconformity_base() {
    let text = with_unconformities(
        &text(&[FOLIATION_A]),
        r#"{"feature":"a","type":"onlap","value":3.0}"#,
    );
    let engine = make_engine(&text, 1);
    assert_same(
        &engine.definition().relationships(),
        &[Relationship::UnconformityBase {
            feature: "a".into(),
            value: 3.0,
            kind: UnconformityType::Onlap,
        }],
        "relationships",
    );
    assert_same(
        &engine.definition().events(),
        &[
            feature("a", EventKind::Foliation),
            unconformity("a", 3.0, Some(UnconformityType::Onlap)),
        ],
        "events",
    );
}

#[test]
fn one_unconformity_event_for_each_feature_and_value() {
    let text = with_unconformities(
        &text(&[
            FOLIATION_A,
            r#"{"kind":"foliation","name":"b","cut_by":[{"feature":"a","keep":"below","value":0.0}]}"#,
            r#"{"kind":"foliation","name":"c","cut_by":[
                {"feature":"a","keep":"above","value":0.0},
                {"feature":"a","keep":"below","value":1.0},
                {"feature":"b","keep":"below","value":0.0}]}"#,
            r#"{"kind":"foliation","name":"d","cut_by":[{"feature":"a","keep":"above","value":1.0}]}"#,
        ]),
        r#"{"feature":"a","type":"erosional","value":0.0}"#,
    );
    let engine = make_engine(&text, 1);
    let unconformities: Vec<Event> = engine
        .definition()
        .events()
        .into_iter()
        .filter(|e| e.kind == EventKind::Unconformity)
        .collect();
    assert_same(
        &unconformities,
        &[
            unconformity("a", 0.0, Some(UnconformityType::Erosional)),
            unconformity("a", 1.0, None),
            unconformity("b", 0.0, None),
        ],
        "unconformity events",
    );
}

#[test]
fn frame_block_sets_the_event_flag() {
    let engine = engine(&[
        r#"{"kind":"foliation","name":"a","frame":{}}"#,
        r#"{"kind":"foliation","name":"b"}"#,
    ]);
    assert_same(
        &engine.definition().events(),
        &[
            Event {
                frame_block: true,
                ..feature("a", EventKind::Foliation)
            },
            feature("b", EventKind::Foliation),
        ],
        "events",
    );
    assert_same(&engine.definition().relationships(), &[], "relationships");
}

#[test]
fn events_with_no_link_have_no_relationship() {
    let engine = engine(&[FOLIATION_A, FAULT_F]);
    assert_same(
        &engine.definition().events(),
        &[
            feature("a", EventKind::Foliation),
            feature("f", EventKind::Fault),
        ],
        "events",
    );
    assert_same(&engine.definition().relationships(), &[], "relationships");
}

#[test]
fn the_stratigraphic_column_makes_no_relationship() {
    let empty = r#""stratigraphic_column":{"elements":[],"group_mapping":{}}"#;
    let column = r#""stratigraphic_column":{"elements":[
        {"name":"old","thickness":1.0},
        {"name":"u","unconformity_type":"erode"},
        {"name":"young","thickness":1.0}],
        "group_mapping":{"Group_0":"a","Group_1":"b"}}"#;
    let text = text(&[FOLIATION_A, r#"{"kind":"foliation","name":"b"}"#]);
    assert!(text.contains(empty));
    let engine = make_engine(&text.replacen(empty, column, 1), 1);
    assert_same(
        &engine.definition().events(),
        &[
            feature("a", EventKind::Foliation),
            feature("b", EventKind::Foliation),
        ],
        "events",
    );
    assert_same(&engine.definition().relationships(), &[], "relationships");
}

/// Return the text of the load error of a recipe.
#[track_caller]
fn load_error(entries: &[&str]) -> String {
    let opts = LoadOptions {
        solved_fields: false,
        threads: 1,
    };
    match Engine::from_recipe_str(&text(entries), true, None, Arc::new(TestFactory), opts) {
        Err(e) => e.to_string(),
        Ok(_) => panic!("the recipe was accepted"),
    }
}

#[test]
fn load_error_names_an_unknown_name() {
    for entry in [
        r#"{"kind":"foliation","name":"a","faults":["missing"]}"#,
        r#"{"kind":"foliation","name":"a","cut_by":[{"feature":"missing","keep":"below","value":0.0}]}"#,
        r#"{"kind":"foliation","name":"a","regions":[{"kind":"positive","feature":"missing"}]}"#,
    ] {
        let message = load_error(&[entry]);
        assert!(message.contains("'missing'"), "{message}");
    }
}

#[test]
fn load_error_names_a_wrong_kind() {
    let message = load_error(&[
        r#"{"kind":"foliation","name":"other"}"#,
        r#"{"kind":"foliation","name":"b","faults":["other"]}"#,
    ]);
    assert!(
        message.contains("'other'") && message.contains("fault"),
        "{message}"
    );
}

#[test]
fn load_error_names_a_cycle() {
    let cycles: [[&str; 2]; 3] = [
        [
            r#"{"kind":"fault","name":"first","displacement":1.0,"abuts":[{"fault":"second","side":1}]}"#,
            r#"{"kind":"fault","name":"second","displacement":1.0,"splays":["first"]}"#,
        ],
        // A cycle through a cut.
        [
            r#"{"kind":"fault","name":"first","displacement":1.0,"cut_by":[{"feature":"second","keep":"below","value":0.0}]}"#,
            r#"{"kind":"foliation","name":"second","faults":["first"]}"#,
        ],
        // A cycle through a region.
        [
            r#"{"kind":"fault","name":"first","displacement":1.0,"regions":[{"kind":"positive","feature":"second"}]}"#,
            r#"{"kind":"foliation","name":"second","faults":["first"]}"#,
        ],
    ];
    for entries in cycles {
        let message = load_error(&entries);
        assert!(
            message.contains("cycle") && message.contains("first") && message.contains("second"),
            "{message}"
        );
    }
}

/// FR-003: a cut or region does not order the feature that has it.
#[test]
fn a_cut_does_not_order_its_feature() {
    let engine = engine(&[
        r#"{"kind":"foliation","name":"upper","cut_by":[{"feature":"base","keep":"below","value":0.0}]}"#,
        r#"{"kind":"foliation","name":"base"}"#,
    ]);
    assert_eq!(order(engine.definition()), ["upper", "base"]);
}

/// The extent of `d` depends on `s`, which is last in the file. Each user of `d`
/// must build after `s`.
#[track_caller]
fn assert_source_before_users(d: &str, users: &[(&str, &str)]) {
    let mut entries = vec![d];
    entries.extend(users.iter().map(|(_, entry)| *entry));
    entries.push(r#"{"kind":"foliation","name":"s"}"#);
    let engine = engine(&entries);
    let order = order(engine.definition());
    assert_eq!(order.len(), entries.len(), "{order:?}");
    for (user, _) in users {
        assert_before(&order, "s", user);
        assert_before(&order, "d", user);
    }
}

#[test]
fn order_cut_on_a_fault() {
    assert_source_before_users(
        r#"{"kind":"fault","name":"d","displacement":1.0,"cut_by":[{"feature":"s","keep":"below","value":0.0}]}"#,
        &[
            ("a", r#"{"kind":"foliation","name":"a","faults":["d"]}"#),
            (
                "h",
                r#"{"kind":"fault","name":"h","displacement":1.0,"abuts":[{"fault":"d","side":1}]}"#,
            ),
        ],
    );
}

#[test]
fn order_cut_on_a_splay_host() {
    assert_source_before_users(
        r#"{"kind":"fault","name":"d","displacement":1.0,"cut_by":[{"feature":"s","keep":"below","value":0.0}]}"#,
        &[(
            "h",
            r#"{"kind":"fault","name":"h","displacement":1.0,"splays":["d"]}"#,
        )],
    );
}

#[test]
fn order_region_on_a_fold_frame() {
    assert_source_before_users(
        r#"{"kind":"fold_frame","name":"d","regions":[{"kind":"positive","feature":"s"}]}"#,
        &[
            (
                "a",
                r#"{"kind":"foliation","name":"a","fold":{"fold_frame":"d"}}"#,
            ),
            (
                "b",
                r#"{"kind":"folded_foliation","name":"b","fold_frame":"d"}"#,
            ),
            (
                "c",
                r#"{"kind":"folded_fold_frame","name":"c","fold_frame":"d"}"#,
            ),
        ],
    );
}

/// The folder of the golden cases.
fn cases() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/model_golden/cases")
}

/// Return the text of a JSON string value.
fn string(value: &Value) -> String {
    value.as_str().expect("a string").to_string()
}

/// Read one value of the reference data.
fn read<T: serde::de::DeserializeOwned>(value: &Value) -> T {
    serde_json::from_value(value.clone()).unwrap_or_else(|e| panic!("{value}: {e}"))
}

/// Read one event of the reference data.
fn read_event(item: &Value) -> Event {
    let kind = match string(&item["kind"]).as_str() {
        "Foliation" => EventKind::Foliation,
        "Fault" => EventKind::Fault,
        "DomainFault" => EventKind::DomainFault,
        "FoldFrame" => EventKind::FoldFrame,
        "FoldedFoliation" => EventKind::FoldedFoliation,
        "FoldedFoldFrame" => EventKind::FoldedFoldFrame,
        "Unconformity" => EventKind::Unconformity,
        other => panic!("unknown event kind {other}"),
    };
    Event {
        name: string(&item["name"]),
        kind,
        value: read(&item["value"]),
        contact: read(&item["contact"]),
        frame_block: read(&item["frame_block"]),
    }
}

/// Read one relationship of the reference data.
fn read_relationship(item: &Value) -> Relationship {
    let target = || string(&item["target"]);
    match string(&item["type"]).as_str() {
        "FaultActs" => Relationship::FaultActs {
            target: target(),
            fault: string(&item["fault"]),
        },
        "Abut" => Relationship::Abut {
            target: target(),
            entry: read(&item["entry"]),
        },
        "Splay" => Relationship::Splay {
            target: target(),
            host: string(&item["host"]),
        },
        "Folds" => Relationship::Folds {
            target: target(),
            frame: string(&item["frame"]),
        },
        "Cut" => Relationship::Cut {
            target: target(),
            entry: read(&item["entry"]),
        },
        "Region" => Relationship::Region {
            target: target(),
            entry: read(&item["entry"]),
        },
        "UnconformityBase" => Relationship::UnconformityBase {
            feature: string(&item["feature"]),
            value: read(&item["value"]),
            kind: read(&item["kind"]),
        },
        other => panic!("unknown relationship {other}"),
    }
}

/// SC-001: the events and the relationships of each golden case are those of Python.
#[test]
fn golden_cases_match_python() {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/recipe_model");
    let mut count = 0;
    for entry in std::fs::read_dir(&folder).expect("the reference folder") {
        let path = entry.expect("a folder entry").path();
        let case = path
            .file_stem()
            .and_then(|s| s.to_str())
            .expect("a case name")
            .to_string();
        let reference: Value =
            serde_json::from_str(&std::fs::read_to_string(&path).expect("a readable file"))
                .expect("JSON");
        let list = |key: &str| reference[key].as_array().expect("a list").iter();

        let opts = LoadOptions {
            solved_fields: false,
            threads: 1,
        };
        let recipe = cases().join(&case).join("recipe.yaml");
        let engine = Engine::from_recipe_file(&recipe, Arc::new(TestFactory), opts)
            .unwrap_or_else(|e| panic!("{case}: {e}"));
        let definition = engine.definition();

        let events: Vec<Event> = list("events").map(read_event).collect();
        assert_same(&definition.events(), &events, &format!("{case}: events"));
        let relationships: Vec<Relationship> =
            list("relationships").map(read_relationship).collect();
        assert_same(
            &definition.relationships(),
            &relationships,
            &format!("{case}: relationships"),
        );

        let order = definition
            .build_order()
            .unwrap_or_else(|e| panic!("{case}: {e}"));
        let features = events
            .iter()
            .filter(|e| e.kind != EventKind::Unconformity)
            .count();
        assert_eq!(order.len(), features, "{case}: {order:?}");
        for relationship in &relationships {
            let (source, target) = match relationship {
                Relationship::FaultActs { target, fault } => (fault, target),
                Relationship::Abut { target, entry } => (&entry.fault, target),
                Relationship::Splay { target, host } => (host, target),
                Relationship::Folds { target, frame } => (frame, target),
                Relationship::Cut { .. }
                | Relationship::Region { .. }
                | Relationship::UnconformityBase { .. } => continue,
            };
            assert_before(&order, source, target);
        }
        count += 1;
    }
    assert!(count > 0, "no reference file in {}", folder.display());
}
