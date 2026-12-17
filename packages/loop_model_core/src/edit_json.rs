//! Read an edit from a kind name and a JSON value.

use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::data::{CellValue, DataTarget, RawTable};
use crate::edit::{Edit, RowEdit, SettingsBlock};
use crate::history_edit::HistoryEdit;
use crate::recipe::UnconformityType;
use crate::relations::Relationship;

/// The arguments of one edit kind. It reads each key one time and it names the kind in each error.
struct Args<'a> {
    kind: &'a str,
    map: &'a Map<String, Value>,
}

impl<'a> Args<'a> {
    /// Check that `value` is an object that has only the `allowed` keys.
    fn new(kind: &'a str, value: &'a Value, allowed: &[&str]) -> Result<Self, String> {
        let map = value
            .as_object()
            .ok_or_else(|| format!("{kind}: the arguments must be an object"))?;
        if let Some(key) = map.keys().find(|k| !allowed.contains(&k.as_str())) {
            return Err(format!("{kind}: unknown key '{key}'"));
        }
        Ok(Self { kind, map })
    }

    /// Read a key that must be present. A `null` value is a value.
    fn get<T: DeserializeOwned>(&self, key: &str) -> Result<T, String> {
        let value = self
            .map
            .get(key)
            .ok_or_else(|| format!("{}: missing key '{key}'", self.kind))?;
        self.parse(key, value)
    }

    /// Read a key that can be absent. A `null` value is the same as no value.
    fn opt<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>, String> {
        match self.map.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(value) => self.parse(key, value).map(Some),
        }
    }

    fn parse<T: DeserializeOwned>(&self, key: &str, value: &Value) -> Result<T, String> {
        serde_json::from_value(value.clone()).map_err(|e| format!("{}: '{key}': {e}", self.kind))
    }
}

/// Make an edit from its kind and its JSON arguments.
///
/// Parameters
/// ----------
/// kind : &str
///     The name of the edit kind.
/// args : &serde_json::Value
///     The arguments of the edit.
/// rows : Option<RawTable>
///     The rows of a table edit, if the edit has them.
///
/// Returns
/// -------
/// Result<Edit, String>
///     The edit, or the reason that it cannot be made.
pub fn edit_from_json(
    kind: &str,
    args: &serde_json::Value,
    rows: Option<RawTable>,
) -> Result<Edit, String> {
    match kind {
        "data" => data(kind, args, rows),
        "setting" => {
            let a = Args::new(kind, args, &["feature", "key", "value", "block"])?;
            let block = match a.opt::<String>("block")?.as_deref() {
                None | Some("main") => SettingsBlock::Main,
                Some("fold") => SettingsBlock::Fold,
                Some("frame") => SettingsBlock::Frame,
                Some(other) => return Err(format!("{kind}: 'block': unknown block '{other}'")),
            };
            Ok(Edit::Setting {
                feature: a.get("feature")?,
                block,
                key: a.get("key")?,
                value: a.get("value")?,
            })
        }
        "bounding_box" => {
            let keys = [
                "origin",
                "maximum",
                "nsteps",
                "local_origin",
                "local_rotation",
            ];
            Args::new(kind, args, &keys)?;
            // The entry has the same keys as the arguments.
            serde_json::from_value(args.clone())
                .map(Edit::BoundingBox)
                .map_err(|e| format!("{kind}: {e}"))
        }
        "add_feature" => {
            no_data_key(kind, args)?;
            let a = Args::new(kind, args, &["entry", "data"])?;
            Ok(Edit::AddFeature {
                entry: Box::new(a.get("entry")?),
                data: rows,
            })
        }
        "remove_feature" => {
            let a = Args::new(kind, args, &["name"])?;
            Ok(Edit::RemoveFeature {
                name: a.get("name")?,
            })
        }
        "add_relationship" | "remove_relationship" => {
            let a = Args::new(kind, args, &["relationship"])?;
            let relationship = relationship(&a)?;
            Ok(if kind == "add_relationship" {
                Edit::AddRelationship(relationship)
            } else {
                Edit::RemoveRelationship(relationship)
            })
        }
        "history" => history(kind, args, rows),
        "fault_displacement" => {
            let a = Args::new(kind, args, &["fault", "value"])?;
            Ok(Edit::FaultDisplacement {
                fault: a.get("fault")?,
                value: a.get("value")?,
            })
        }
        "fault_profile" => {
            let a = Args::new(kind, args, &["fault", "profile"])?;
            Ok(Edit::FaultProfile {
                fault: a.get("fault")?,
                profile: a.get("profile")?,
            })
        }
        "fault_steps" => {
            let a = Args::new(kind, args, &["fault", "steps"])?;
            Ok(Edit::FaultSteps {
                fault: a.get("fault")?,
                steps: a.get("steps")?,
            })
        }
        "geometry_updates" => {
            let a = Args::new(kind, args, &["fault", "updates"])?;
            Ok(Edit::GeometryUpdates {
                fault: a.get("fault")?,
                updates: a.get("updates")?,
            })
        }
        other => Err(format!("unknown edit kind '{other}'")),
    }
}

/// Make a `data` edit.
fn data(kind: &str, args: &Value, rows: Option<RawTable>) -> Result<Edit, String> {
    let keys = ["feature", "unit", "add", "remove", "set"];
    let a = Args::new(kind, args, &keys)?;
    let target = match (a.opt::<String>("feature")?, a.opt::<String>("unit")?) {
        (None, None) => DataTarget::Model,
        (Some(feature), None) => DataTarget::Feature(feature),
        (None, Some(unit)) => DataTarget::Unit(unit),
        (Some(_), Some(_)) => return Err(format!("{kind}: use only one of 'feature' and 'unit'")),
    };
    let present: Vec<&str> = ["add", "remove", "set"]
        .into_iter()
        .filter(|k| a.map.contains_key(*k))
        .collect();
    let rows = match present.as_slice() {
        ["add"] => {
            if a.get::<bool>("add")? {
                RowEdit::Add(rows.ok_or_else(|| format!("{kind}: missing key 'rows'"))?)
            } else {
                return Err(format!("{kind}: 'add': the value must be true"));
            }
        }
        ["remove"] => RowEdit::Remove(a.get("remove")?),
        ["set"] => {
            let value: Value = a.get("set")?;
            let s = Args::new(kind, &value, &["row", "column", "value"])?;
            RowEdit::Set {
                row: s.get("row")?,
                column: s.get("column")?,
                value: s.get::<CellValue>("value")?,
            }
        }
        [] => return Err(format!("{kind}: missing key 'add', 'remove' or 'set'")),
        _ => return Err(format!("{kind}: use only one of 'add', 'remove' and 'set'")),
    };
    Ok(Edit::Data { target, rows })
}

/// Refuse a `data` key that has a value. `add_feature` and a history `insert` take their
/// table from `rows`, so a value in `data` would be lost. A `null` value is the same as no key.
fn no_data_key(kind: &str, args: &Value) -> Result<(), String> {
    match args.get("data") {
        None | Some(Value::Null) => Ok(()),
        Some(_) => Err(format!(
            "{kind}: the key 'data' is not read; give the table as `rows`"
        )),
    }
}

/// Make a `history` edit.
fn history(kind: &str, args: &Value, rows: Option<RawTable>) -> Result<Edit, String> {
    let keys = [
        "op", "index", "event", "feature", "data", "name", "new_name",
    ];
    let a = Args::new(kind, args, &keys)?;
    let op: String = a.get("op")?;
    // Each op has its own keys.
    let allowed: &[&str] = match op.as_str() {
        "insert" => &["op", "index", "event", "feature", "data"],
        "remove" => &["op", "name"],
        "move" => &["op", "name", "index"],
        "replace" => &["op", "name", "event"],
        "rename_unit" => &["op", "name", "new_name"],
        other => return Err(format!("{kind}: 'op': unknown op '{other}'")),
    };
    let a = Args::new(kind, args, allowed)?;
    if op == "insert" {
        no_data_key(kind, args)?;
    }
    let edit = match op.as_str() {
        "insert" => HistoryEdit::Insert {
            index: a.get("index")?,
            event: a.get("event")?,
            feature: a.opt("feature")?.map(Box::new),
            data: rows,
        },
        "remove" => HistoryEdit::Remove {
            name: a.get("name")?,
        },
        "move" => HistoryEdit::Move {
            name: a.get("name")?,
            index: a.get("index")?,
        },
        "replace" => HistoryEdit::Replace {
            name: a.get("name")?,
            event: a.get("event")?,
        },
        _ => HistoryEdit::RenameUnit {
            name: a.get("name")?,
            new_name: a.get("new_name")?,
        },
    };
    Ok(Edit::History(edit))
}

/// Read the `relationship` key of an edit.
fn relationship(a: &Args) -> Result<Relationship, String> {
    let value: Value = a.get("relationship")?;
    let kind = format!("{}: 'relationship'", a.kind);
    let name = value
        .get("kind")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{kind}: missing key 'kind'"))?;
    let (keys, target): (&[&str], _) = match name {
        "fault_acts" => (&["kind", "target", "fault"], "target"),
        "abut" => (&["kind", "target", "entry"], "target"),
        "splay" => (&["kind", "target", "host"], "target"),
        "folds" => (&["kind", "target", "frame"], "target"),
        "cut" => (&["kind", "target", "entry"], "target"),
        "region" => (&["kind", "target", "entry"], "target"),
        "unconformity_base" => (&["kind", "feature", "value", "type"], "feature"),
        other => return Err(format!("{kind}: unknown relationship kind '{other}'")),
    };
    let r = Args::new(&kind, &value, keys)?;
    let target: String = r.get(target)?;
    Ok(match name {
        "fault_acts" => Relationship::FaultActs {
            target,
            fault: r.get("fault")?,
        },
        "abut" => {
            // The side is 1 or -1 in the recipe. The words "positive" and "negative" also work.
            let mut entry: Value = r.get("entry")?;
            if let Some(side) = entry.get_mut("side") {
                match side.as_str() {
                    Some("positive") => *side = Value::from(1),
                    Some("negative") => *side = Value::from(-1),
                    _ => {}
                }
            }
            Relationship::Abut {
                target,
                entry: r.parse("entry", &entry)?,
            }
        }
        "splay" => Relationship::Splay {
            target,
            host: r.get("host")?,
        },
        "folds" => Relationship::Folds {
            target,
            frame: r.get("frame")?,
        },
        "cut" => Relationship::Cut {
            target,
            entry: r.get("entry")?,
        },
        "region" => Relationship::Region {
            target,
            entry: r.get("entry")?,
        },
        _ => Relationship::UnconformityBase {
            feature: target,
            value: r.get("value")?,
            kind: r.get::<UnconformityType>("type")?,
        },
    })
}
