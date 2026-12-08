//! The load of a model from a recipe: the recipe digest and the model from solved fields.

use crate::error::ModelError;
use crate::fault::profile::{Profile, Profile1};
use crate::fault::{BlockSettings, Extension, Fault, FaultChain, GridField};
use crate::fields_file::{FieldSupport, SolvedField, SolvedFields};
use crate::mesh::field::SupportField;
use crate::model::{Feature, Model};
use crate::recipe::{self, FaultEntry, FunctionSpec, Recipe};
use loop_common_core::bbox::BoundingBox;
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::transform::RigidTransform;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fmt::Write;
use std::sync::Arc;

/// A recipe value. It can hold the values that JSON text cannot (NaN and infinity).
pub(crate) enum Value {
    Null,
    Bool(bool),
    Int(String),
    Float(f64),
    Text(String),
    List(Vec<Value>),
    Map(Vec<(String, Value)>),
}

/// Make the error for a recipe that has no digest.
fn bad(reason: impl Into<String>) -> ModelError {
    ModelError::Recipe {
        path: String::new(),
        reason: reason.into(),
    }
}

/// Write a float as the Python function `repr` does.
fn float_repr(x: f64) -> String {
    if x.is_nan() {
        return "NaN".to_string();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity" } else { "-Infinity" }.to_string();
    }
    if x == 0.0 {
        return if x.is_sign_negative() { "-0.0" } else { "0.0" }.to_string();
    }
    // The shortest digits that read back to the same float: "d.ddde<exp>".
    let text = format!("{:e}", x.abs());
    let (mantissa, exp) = text.split_once('e').unwrap_or((&text, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let sign = if x < 0.0 { "-" } else { "" };
    let n = digits.len() as i32;
    if (-4..16).contains(&exp) {
        if exp < 0 {
            format!("{sign}0.{}{digits}", "0".repeat((-exp - 1) as usize))
        } else if n > exp + 1 {
            let (a, b) = digits.split_at((exp + 1) as usize);
            format!("{sign}{a}.{b}")
        } else {
            format!("{sign}{digits}{}.0", "0".repeat((exp + 1 - n) as usize))
        }
    } else {
        let (first, rest) = digits.split_at(1);
        let point = if rest.is_empty() { "" } else { "." };
        let exp_sign = if exp < 0 { '-' } else { '+' };
        format!("{sign}{first}{point}{rest}e{exp_sign}{:02}", exp.abs())
    }
}

/// Write a string as Python `json.dumps` does with `ensure_ascii`.
fn write_text(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            ' '..='~' => out.push(c),
            _ => {
                let mut units = [0u16; 2];
                for u in c.encode_utf16(&mut units) {
                    let _ = write!(out, "\\u{u:04x}");
                }
            }
        }
    }
    out.push('"');
}

/// Write a value as Python `json.dumps(sort_keys=True, separators=(",", ":"))` does.
pub(crate) fn write_value(out: &mut String, v: &Value) {
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Int(s) => out.push_str(s),
        Value::Float(x) => out.push_str(&float_repr(*x)),
        Value::Text(s) => write_text(out, s),
        Value::List(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_value(out, item);
            }
            out.push(']');
        }
        Value::Map(entries) => {
            let mut sorted: Vec<&(String, Value)> = entries.iter().collect();
            sorted.sort_by(|a, b| a.0.cmp(&b.0));
            out.push('{');
            for (i, (k, item)) in sorted.into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_text(out, k);
                out.push(':');
                write_value(out, item);
            }
            out.push('}');
        }
    }
}

/// Make a recipe value from a number of a JSON or YAML text.
fn from_json(v: &serde_json::Value) -> Value {
    match v {
        serde_json::Value::Null => Value::Null,
        serde_json::Value::Bool(b) => Value::Bool(*b),
        serde_json::Value::Number(n) if n.is_f64() => Value::Float(n.as_f64().unwrap_or(f64::NAN)),
        serde_json::Value::Number(n) => Value::Int(n.to_string()),
        serde_json::Value::String(s) => Value::Text(s.clone()),
        serde_json::Value::Array(a) => Value::List(a.iter().map(from_json).collect()),
        serde_json::Value::Object(o) => {
            Value::Map(o.iter().map(|(k, v)| (k.clone(), from_json(v))).collect())
        }
    }
}

/// Make a recipe value from a YAML value. A scalar key becomes its text, as in JSON.
pub(crate) fn from_yaml(v: &serde_yaml_ng::Value) -> Result<Value, ModelError> {
    use serde_yaml_ng::Value as Y;
    Ok(match v {
        Y::Null => Value::Null,
        Y::Bool(b) => Value::Bool(*b),
        Y::Number(n) if n.is_f64() => Value::Float(n.as_f64().unwrap_or(f64::NAN)),
        Y::Number(n) => Value::Int(n.to_string()),
        Y::String(s) => Value::Text(s.clone()),
        Y::Sequence(a) => Value::List(a.iter().map(from_yaml).collect::<Result<_, _>>()?),
        Y::Mapping(m) => {
            let mut out = Vec::with_capacity(m.len());
            for (k, item) in m {
                let key = match from_yaml(k)? {
                    Value::Text(s) => s,
                    Value::Int(s) => s,
                    Value::Float(x) => float_repr(x),
                    Value::Bool(b) => b.to_string(),
                    Value::Null => "null".to_string(),
                    _ => return Err(bad("a key of the recipe is not a scalar")),
                };
                out.push((key, from_yaml(item)?));
            }
            Value::Map(out)
        }
        Y::Tagged(t) => from_yaml(&t.value)?,
    })
}

/// Return the digest of a recipe: the SHA-256 hex of its canonical JSON text.
///
/// The text is the one that the Python function `recipe_digest` makes: sorted keys, no spaces,
/// ASCII only. `json` is true for JSON text and false for YAML text.
pub fn recipe_digest(text: &str, json: bool) -> Result<String, ModelError> {
    let value = if json {
        let v: serde_json::Value = serde_json::from_str(text).map_err(|e| bad(e.to_string()))?;
        from_json(&v)
    } else {
        let v: serde_yaml_ng::Value =
            serde_yaml_ng::from_str(text).map_err(|e| bad(e.to_string()))?;
        from_yaml(&v)?
    };
    let mut out = String::new();
    write_value(&mut out, &value);
    let hash = Sha256::digest(out.as_bytes());
    Ok(hash.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    }))
}

/// The model that a load makes, and the features that it holds.
pub(crate) struct Loaded {
    /// The snapshot.
    pub model: Model,
    /// The index in `Model::features` of each built feature.
    pub indices: HashMap<String, usize>,
}

/// Make the model with no feature.
pub(crate) fn empty_model(recipe: &Recipe) -> Result<Model, ModelError> {
    let b = &recipe.model.bounding_box;
    Ok(Model {
        chain: FaultChain {
            faults: Vec::new(),
            block: BlockSettings {
                side_epsilon: 1e-9,
                extension: Extension::Smooth,
                exact: 0.25,
                limit: 0.5,
                step: 1e-3,
            },
        },
        features: Vec::new(),
        groups: Arc::new(Vec::new()),
        bounds: BoundingBox::new(b.origin, b.maximum)?,
    })
}

/// A cubic part of a built-in profile.
fn cubic(w: [f64; 4], lim: [f64; 2], min: f64, max: f64, points: [(f64, f64); 2]) -> Profile1 {
    Profile1::Cubic {
        w,
        lim,
        min,
        max,
        value_points: points.to_vec(),
    }
}

/// The profile `BaseFault` (`three` is false) or `BaseFault3D` (`three` is true) of the Python code.
fn base_profile(three: bool) -> Profile {
    let (a, b) = (
        [
            1.9999999999998892,
            -2.999999999999839,
            -2.8257447813134585e-16,
            0.9999999999999727,
        ],
        [
            1.9999999999998892,
            2.999999999999839,
            -2.8257447813134585e-16,
            -0.9999999999999727,
        ],
    );
    let (pos_lim, neg_lim) = if three {
        ([-1.0, 1.0], [-1.0, 1.0])
    } else {
        ([0.0, 1.0], [-1.0, 0.0])
    };
    let (pos_max, neg_min) = if three {
        (1.0, -1.0)
    } else {
        (999999.0, -99999.0)
    };
    let positive = cubic(a, pos_lim, -99999.0, pos_max, [(0.0, 1.0), (1.0, 0.0)]);
    let negative = cubic(b, neg_lim, neg_min, 999999.0, [(0.0, -1.0), (-1.0, 0.0)]);
    Profile {
        scale: 0.5,
        gx: Profile1::Composite {
            positive: Box::new(positive),
            negative: Box::new(negative),
        },
        gy: if three {
            Profile1::SmoothPeak
        } else {
            Profile1::Ones
        },
        gz: Profile1::SmoothPeak,
    }
}

/// Make a profile part from a function entry. A cubic with constraints is not supported.
fn part(f: &FunctionSpec) -> Option<Profile1> {
    Some(match f {
        FunctionSpec::Ones(_) => Profile1::Ones,
        FunctionSpec::Zeros(_) => Profile1::Zeros,
        FunctionSpec::SmoothPeak(_) => Profile1::SmoothPeak,
        FunctionSpec::Cubic(_) => return None,
        FunctionSpec::Composite(c) => Profile1::Composite {
            positive: Box::new(part(&c.positive)?),
            negative: Box::new(part(&c.negative)?),
        },
    })
}

/// Make the profile of a fault entry, or `None` if the load cannot make it.
fn profile_of(entry: &FaultEntry) -> Option<Profile> {
    match entry.profile.as_ref() {
        None | Some(recipe::Profile::BaseFault(_)) => Some(base_profile(false)),
        Some(recipe::Profile::BaseFault3D(_)) => Some(base_profile(true)),
        Some(recipe::Profile::Displacement(d)) => Some(Profile {
            scale: d.scale,
            gx: part(&d.gx)?,
            gy: part(&d.gy)?,
            gz: part(&d.gz)?,
        }),
    }
}

/// Make a field on a grid from the values of a solved field.
fn grid_field(f: &SolvedField, frame: Option<RigidTransform>) -> Option<GridField> {
    let FieldSupport::Grid(grid) = &f.support else {
        return None;
    };
    if grid.nsteps.iter().any(|&n| n < 2) {
        return None;
    }
    Some(GridField {
        grid: StructuredGrid3D::new(grid.origin, grid.nsteps, grid.step_vector),
        frame,
        values: f.values.clone(),
    })
}

/// True if the list has no entry.
fn none<T>(list: &Option<Vec<T>>) -> bool {
    list.as_ref().is_none_or(Vec::is_empty)
}

/// Make the model of the solved fields. `order` is the build order of the recipe.
///
/// The load makes a fault that has no cutter, region, abut or splay, with a profile that it
/// can make, and a foliation that has no fault, cut, region or fold. Any other feature is not
/// in the model: the caller keeps it stale. The load makes no stratigraphic group.
pub(crate) fn model_from_fields(
    recipe: &Recipe,
    order: &[String],
    fields: &SolvedFields,
) -> Result<Loaded, ModelError> {
    let mut model = empty_model(recipe)?;
    let b = &recipe.model.bounding_box;
    let frame = RigidTransform::from_optional(b.local_origin, b.local_rotation)?;
    let field = |name: &str| fields.fields.iter().find(|f| f.name == name);
    let entries: HashMap<&str, &recipe::Feature> = recipe
        .model
        .features
        .iter()
        .flatten()
        .map(|f| (f.name(), f))
        .collect();
    let mut indices = HashMap::new();
    model.features = vec![None; order.len()];
    for (index, name) in order.iter().enumerate() {
        let Some(entry) = entries.get(name.as_str()) else {
            continue;
        };
        let built = match entry {
            recipe::Feature::Fault(e) => {
                let members: Option<Vec<GridField>> = (0..3)
                    .map(|k| field(&format!("{name}__{k}")).and_then(|f| grid_field(f, frame)))
                    .collect();
                let simple = none(&e.cut_by)
                    && none(&e.regions)
                    && none(&e.faults)
                    && none(&e.abuts)
                    && none(&e.splays);
                match (simple, profile_of(e), members) {
                    (true, Some(profile), Some(m)) if m.len() == 3 => {
                        let mut it = m.into_iter();
                        let (Some(a), Some(b), Some(c)) = (it.next(), it.next(), it.next()) else {
                            continue;
                        };
                        let feature = Feature {
                            name: name.clone(),
                            field: SupportField::Grid(a.clone()),
                            order: Vec::new(),
                            regions: Vec::new(),
                        };
                        model.chain.faults.push(Arc::new(Fault {
                            frame: [a, b, c],
                            cutters: Vec::new(),
                            regions: [Vec::new(), Vec::new(), Vec::new()],
                            profile,
                            displacement: e.displacement,
                            steps: e
                                .steps
                                .and_then(|s| usize::try_from(s).ok())
                                .filter(|&s| s >= 1)
                                .unwrap_or(10),
                        }));
                        Some(feature)
                    }
                    _ => None,
                }
            }
            recipe::Feature::Foliation(e)
                if none(&e.cut_by) && none(&e.regions) && none(&e.faults) && e.fold.is_none() =>
            {
                field(name)
                    .and_then(|f| grid_field(f, frame))
                    .map(|g| Feature {
                        name: name.clone(),
                        field: SupportField::Grid(g),
                        order: Vec::new(),
                        regions: Vec::new(),
                    })
            }
            _ => None,
        };
        if let Some(feature) = built {
            model.features[index] = Some(Arc::new(feature));
            indices.insert(name.clone(), index);
        }
    }
    Ok(Loaded { model, indices })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn float_repr_matches_python() {
        let cases: [(f64, &str); 14] = [
            (1e-5, "1e-05"),
            (1e16, "1e+16"),
            (123456789012345680.0, "1.2345678901234568e+17"),
            (0.1, "0.1"),
            (5e-324, "5e-324"),
            (1.5e300, "1.5e+300"),
            (1.0, "1.0"),
            (-0.0, "-0.0"),
            (100.0, "100.0"),
            (0.0001, "0.0001"),
            (1e15, "1000000000000000.0"),
            (-2.5, "-2.5"),
            (123.456, "123.456"),
            (0.00015, "0.00015"),
        ];
        for (x, s) in cases {
            assert_eq!(float_repr(x), s, "{x:e}");
        }
        assert_eq!(float_repr(f64::NAN), "NaN");
        assert_eq!(float_repr(f64::INFINITY), "Infinity");
        assert_eq!(float_repr(f64::NEG_INFINITY), "-Infinity");
    }

    #[test]
    fn text_is_escaped_as_python_does() {
        let mut s = String::new();
        write_text(&mut s, "a\"b\\c\n\u{7f}\u{e9}\u{1f600}");
        assert_eq!(s, "\"a\\\"b\\\\c\\n\\u007f\\u00e9\\ud83d\\ude00\"");
    }

    #[test]
    fn keys_are_sorted_and_compact() {
        let d = recipe_digest("b: 1\na: [1.0, .nan, null, true]\n", false).unwrap();
        let mut s = String::new();
        let v = Value::Map(vec![
            ("b".into(), Value::Int("1".into())),
            (
                "a".into(),
                Value::List(vec![
                    Value::Float(1.0),
                    Value::Float(f64::NAN),
                    Value::Null,
                    Value::Bool(true),
                ]),
            ),
        ]);
        write_value(&mut s, &v);
        assert_eq!(s, "{\"a\":[1.0,NaN,null,true],\"b\":1}");
        assert_eq!(d.len(), 64);
    }
}
