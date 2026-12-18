//! A test helper: a version 3 source from a version 2 text of the fault tests.

use crate::history::HistoryRecipe;
use serde_yaml_ng::{Mapping, Value};

/// Make a version 3 source from a version 2 recipe text (YAML or JSON).
///
/// The column and the unconformity list are removed, so each foliation is a free feature.
/// Each fault gets a fault event that acts on no group, in the order of the features. A
/// fault loses its `cut_by` list, because a version 3 fault gets its cuts from the history.
/// Use it only for a test that needs the fault entries and their data.
pub(crate) fn fault_source(v2_text: &str) -> HistoryRecipe {
    let mut root: Value = serde_yaml_ng::from_str(v2_text).expect("a version 2 text");
    root["version"] = Value::from(3);
    let model = root["model"].as_mapping_mut().expect("a model section");
    model.remove("stratigraphic_column");
    model.remove("unconformities");
    let mut events = Vec::new();
    if let Some(features) = model.get_mut("features").and_then(Value::as_sequence_mut) {
        for feature in features.iter_mut().filter(|f| f["kind"] == "fault") {
            let entry = feature.as_mapping_mut().expect("a fault entry");
            entry.remove("cut_by");
            let mut event = Mapping::new();
            event.insert("kind".into(), "fault".into());
            event.insert("feature".into(), entry["name"].clone());
            event.insert("acts_on".into(), Value::Sequence(Vec::new()));
            events.push(Value::Mapping(event));
        }
    }
    model.insert("history".into(), Value::Sequence(events));
    serde_yaml_ng::from_value(root).expect("a version 3 source")
}
