//! A test helper: a version 3 source from a version 2 text of the fault tests.

use crate::data::{InlineFrame, VectorType, from_inline, to_inline};
use crate::history::HistoryRecipe;
use crate::orientation::{import_file, import_orientations};
use serde_yaml_ng::{Mapping, Value};
use std::path::{Path, PathBuf};

/// A temporary folder with the CSV tables of a folder, written with the new columns.
///
/// The folder is removed when the value is dropped.
pub(crate) struct TempFolder(PathBuf);

impl TempFolder {
    /// The path of the folder.
    pub(crate) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        // A folder that is not there is not an error.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Import each CSV table of `folder` into a new temporary folder.
///
/// A strike and dip row becomes a gradient row, as in the version 2 converter.
pub(crate) fn imported_folder(folder: &Path) -> TempFolder {
    // No static counter: the model crate holds no global state (layer rule 5).
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let thread = format!("{:?}", std::thread::current().id());
    let thread: String = thread.chars().filter(char::is_ascii_digit).collect();
    let target = std::env::temp_dir().join(format!(
        "loop-test-v3-{}-{thread}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&target).expect("a temporary folder");
    let result = TempFolder(target);
    for entry in std::fs::read_dir(folder).expect("a folder").flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "csv") {
            let output = result.path().join(entry.file_name());
            import_file(&path, &output, VectorType::Gradient).expect("an import");
        }
    }
    result
}

/// Import each inline table of a version 2 text, at any depth.
fn import_inline(value: &mut Value) {
    match value {
        Value::Mapping(map) => {
            if map.get("kind").is_some_and(|k| k == "inline")
                && let Some(frame) = map.get_mut("dataframe")
            {
                let parsed: InlineFrame =
                    serde_yaml_ng::from_value(frame.clone()).expect("an inline table");
                let table = from_inline(&parsed).expect("a table");
                let report = import_orientations(&table, VectorType::Gradient, "inline data")
                    .expect("an import");
                *frame = serde_yaml_ng::to_value(to_inline(&report.table)).expect("a table");
            }
            for (_, child) in map.iter_mut() {
                import_inline(child);
            }
        }
        Value::Sequence(items) => items.iter_mut().for_each(import_inline),
        _ => {}
    }
}

/// Make a version 3 source from a version 2 recipe text (YAML or JSON).
///
/// The column and the unconformity list are removed, so each foliation is a free feature.
/// Each fault gets a fault event that acts on no group, in the order of the features. A
/// fault loses its `cut_by` list, because a version 3 fault gets its cuts from the history.
/// An inline table is imported with `import_orientations`: its old columns become `vx vy vz`
/// and `vector_type`. A table that has the new columns does not change. Use it only for a test
/// that needs the fault entries and their data.
pub(crate) fn fault_source(v2_text: &str) -> HistoryRecipe {
    let mut root: Value = serde_yaml_ng::from_str(v2_text).expect("a version 2 text");
    root["version"] = Value::from(3);
    import_inline(&mut root);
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
