//! The file of solved fields.

use crate::error::ModelError;
use crate::frame_direction::FrameHeading;
use crate::region_frame::RegionFrame;
use npyz::WriterBuilder;
use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{Cursor, Read, Seek, Write};
use std::path::Path;

/// The grid geometry of one solved field, as the file stores it.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldGrid {
    /// The origin of the grid.
    pub origin: [f64; 3],
    /// The size of one cell on each axis.
    pub step_vector: [f64; 3],
    /// The number of nodes on each axis.
    pub nsteps: [usize; 3],
    /// The rotation of the grid in the xy plane (3 x 3 matrix, by rows).
    pub rotation_xy: [[f64; 3]; 3],
}

/// The support that the node values of one solved field belong to.
#[derive(Debug, Clone, PartialEq)]
pub enum FieldSupport {
    /// A structured grid (`StructuredGrid` in the file).
    Grid(FieldGrid),
    /// A tetrahedral mesh on a grid (`TetMesh` in the file).
    Tet(FieldGrid),
    /// A quadratic tetrahedral mesh (`P2UnstructuredTetMesh` in the file).
    P2 {
        /// The JSON text of the support, as the file stores it.
        support_json: String,
    },
}

/// The node values of one feature and the support that they belong to.
#[derive(Debug, Clone)]
pub struct SolvedField {
    /// The name of the feature.
    pub name: String,
    /// The support of the feature.
    pub support: FieldSupport,
    /// The value at each node.
    pub values: Vec<f64>,
}

/// One rotation profile in the `folds` metadata (the Python `_profile_state`).
#[derive(Debug, Clone, PartialEq)]
pub struct SavedProfile {
    /// The kind of the profile: `FourierSeriesFoldRotationAngleProfile` or
    /// `TrigoFoldRotationAngleProfile`.
    pub kind: String,
    /// The rotation angles of the data, in degrees.
    pub rotation_angle: Vec<f64>,
    /// The fold frame coordinate of each rotation angle.
    pub fold_frame_coordinate: Vec<f64>,
    /// The parameters of the profile by name. The file is a JSON object, so the reader
    /// returns them in the order of their names.
    pub params: Vec<(String, f64)>,
    /// The coordinates where the profile was evaluated at save.
    pub evaluation_points: Vec<f64>,
}

/// The fold state of one feature (the Python `_fold_state`).
#[derive(Debug, Clone, PartialEq)]
pub struct SavedFold {
    /// The constant fold axis, or `None` if the axis is not constant.
    pub fold_axis: Option<[f64; 3]>,
    /// `true` if the normal of the fold is inverted.
    pub invert_norm: bool,
    /// The profile of the fold axis rotation.
    pub fold_axis_rotation: Option<SavedProfile>,
    /// The profile of the fold limb rotation.
    pub fold_limb_rotation: Option<SavedProfile>,
}

/// The solved fields that a fields file holds.
#[derive(Debug, Clone)]
pub struct SolvedFields {
    /// The fields, ordered by feature name.
    pub fields: Vec<SolvedField>,
    /// The fold state of each folded feature, by the name of its field.
    pub folds: BTreeMap<String, SavedFold>,
    /// The frames of the `positive` and `negative` region entries, by feature name and entry
    /// index. A file with no `regions` key gives an empty map.
    pub regions: BTreeMap<String, BTreeMap<usize, RegionFrame>>,
    /// The restored heading of each fault and fold frame (spec 035), by name. Empty: the old
    /// model.
    pub frames: BTreeMap<String, FrameHeading>,
}

/// Make the error of a bad file.
fn bad(path: &Path, reason: impl Into<String>) -> ModelError {
    ModelError::Recipe {
        path: path.display().to_string(),
        reason: reason.into(),
    }
}

/// The largest size of a metadata entry that is not a text array, in bytes.
const METADATA_CAP: u64 = 1 << 20;
/// The largest size of a metadata entry that is a text array, in bytes. The text holds the
/// mesh of each P2 field: a mesh of 10 000 cells uses about 32 MiB.
const METADATA_TEXT_CAP: u64 = 1 << 27;
/// The largest number of nodes of one support. A structured model grid has far fewer nodes
/// (the largest grid of the recipes has about 50 000). 2^26 nodes are 512 MiB of f64.
const MAX_NODES: u64 = 1 << 26;
/// The space that an array entry can use for its header, in bytes.
const HEADER_SLACK: u64 = 4096;

/// Read all bytes of one entry of the archive. The entry must not be larger than `cap`.
fn entry_bytes(
    archive: &mut zip::ZipArchive<impl Read + Seek>,
    entry: &str,
    cap: u64,
    path: &Path,
) -> Result<Vec<u8>, ModelError> {
    let too_large = || bad(path, format!("entry {entry} is larger than {cap} bytes"));
    let file = archive
        .by_name(entry)
        .map_err(|e| bad(path, format!("entry {entry} cannot be read: {e}")))?;
    if file.size() > cap {
        return Err(too_large());
    }
    let mut bytes = Vec::new();
    // The header can state a wrong size, so the read has its own bound.
    file.take(cap.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|e| bad(path, format!("entry {entry} cannot be read: {e}")))?;
    if bytes.len() as u64 > cap {
        return Err(too_large());
    }
    Ok(bytes)
}

/// Read the `__metadata__` entry. Only a text array can be larger than [`METADATA_CAP`].
fn metadata_bytes(
    archive: &mut zip::ZipArchive<impl Read + Seek>,
    path: &Path,
) -> Result<Vec<u8>, ModelError> {
    const ENTRY: &str = "__metadata__.npy";
    let fail = |e: String| bad(path, format!("entry {ENTRY} cannot be read: {e}"));
    let mut head = Vec::new();
    archive
        .by_name(ENTRY)
        .map_err(|e| fail(e.to_string()))?
        .take(64)
        .read_to_end(&mut head)
        .map_err(|e| fail(e.to_string()))?;
    let is_text = head.starts_with(b"\x93NUMPY") && head.windows(3).any(|w| w == b"'<U");
    let cap = if is_text {
        METADATA_TEXT_CAP
    } else {
        METADATA_CAP
    };
    entry_bytes(archive, ENTRY, cap, path)
}

/// Read the text of the `__metadata__` array. It is a 0-d array of UTF-32 text.
fn metadata_text(npy: &[u8], path: &Path) -> Result<String, ModelError> {
    let fail = || bad(path, "the metadata array is not valid");
    if npy.len() < 10 || &npy[..6] != b"\x93NUMPY" {
        return Err(fail());
    }
    let (header_len, start): (usize, usize) = match npy[6] {
        1 => (usize::from(u16::from_le_bytes([npy[8], npy[9]])), 10),
        _ => {
            let b = npy.get(8..12).ok_or_else(fail)?;
            (u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize, 12)
        }
    };
    let data = npy
        .get(start.saturating_add(header_len)..)
        .ok_or_else(fail)?;
    if data.len() & 3 != 0 {
        return Err(fail());
    }
    data.chunks(4)
        .map(|c| char::from_u32(u32::from_le_bytes([c[0], c[1], c[2], c[3]])).ok_or_else(fail))
        .collect()
}

/// Read three numbers from a JSON array.
fn read_vec3(value: &Value, key: &str, path: &Path) -> Result<[f64; 3], ModelError> {
    let items = value
        .get(key)
        .and_then(Value::as_array)
        .filter(|a| a.len() == 3)
        .ok_or_else(|| bad(path, format!("{key} is missing or has no 3 numbers")))?;
    let mut out = [0.0; 3];
    for (o, v) in out.iter_mut().zip(items) {
        *o = v
            .as_f64()
            .ok_or_else(|| bad(path, format!("{key} has a value that is not a number")))?;
    }
    Ok(out)
}

/// Read the grid geometry of one field from its metadata.
fn read_grid(info: &Value, path: &Path) -> Result<FieldGrid, ModelError> {
    let nsteps_value = read_vec3(info, "nsteps", path)?;
    let mut nsteps = [0usize; 3];
    for (n, v) in nsteps.iter_mut().zip(nsteps_value) {
        if v < 1.0 || v.fract() != 0.0 || v > 1e9 {
            return Err(bad(path, "nsteps has a value that is not a count"));
        }
        *n = v as usize;
    }
    let rows = info
        .get("rotation_xy")
        .and_then(Value::as_array)
        .filter(|a| a.len() == 3)
        .ok_or_else(|| bad(path, "rotation_xy is missing or is not 3 x 3"))?;
    let mut rotation_xy = [[0.0; 3]; 3];
    for (out, row) in rotation_xy.iter_mut().zip(rows) {
        let wrapper = serde_json::json!({ "rotation_xy": row });
        *out = read_vec3(&wrapper, "rotation_xy", path)?;
    }
    Ok(FieldGrid {
        origin: read_vec3(info, "origin", path)?,
        step_vector: read_vec3(info, "step_vector", path)?,
        nsteps,
        rotation_xy,
    })
}

/// The part of the JSON text of a P2 support that gives the number of nodes. The parse
/// keeps no node, so it needs no memory for a large mesh.
#[derive(Deserialize)]
struct P2Nodes {
    nodes: Vec<IgnoredAny>,
}

/// The number of values that a support needs. `None` if this number is above [`MAX_NODES`]
/// or if the JSON text of a P2 support has no list of nodes.
fn node_count(support: &FieldSupport) -> Option<u64> {
    let count = match support {
        FieldSupport::Grid(grid) | FieldSupport::Tet(grid) => grid
            .nsteps
            .iter()
            .try_fold(1u64, |a, &n| a.checked_mul(n as u64)),
        FieldSupport::P2 { support_json } => serde_json::from_str::<P2Nodes>(support_json)
            .ok()
            .map(|s| s.nodes.len() as u64),
    };
    count.filter(|&n| n <= MAX_NODES)
}

/// Read a list of numbers from a JSON array.
fn read_numbers(value: &Value, key: &str, path: &Path) -> Result<Vec<f64>, ModelError> {
    value
        .get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| bad(path, format!("{key} is missing or is not a list")))?
        .iter()
        .map(|v| {
            v.as_f64()
                .ok_or_else(|| bad(path, format!("{key} has a value that is not a number")))
        })
        .collect()
}

/// Read one rotation profile of a fold. `null` gives `None`.
fn read_profile(value: &Value, path: &Path) -> Result<Option<SavedProfile>, ModelError> {
    if value.is_null() {
        return Ok(None);
    }
    let kind = value
        .get("type")
        .and_then(Value::as_str)
        .ok_or_else(|| bad(path, "a fold profile has no type"))?
        .to_string();
    let params = value
        .get("params")
        .and_then(Value::as_object)
        .ok_or_else(|| bad(path, "a fold profile has no params"))?
        .iter()
        .map(|(k, v)| {
            let number = v
                .as_f64()
                .ok_or_else(|| bad(path, format!("the parameter {k} is not a number")))?;
            Ok((k.clone(), number))
        })
        .collect::<Result<_, ModelError>>()?;
    Ok(Some(SavedProfile {
        kind,
        rotation_angle: read_numbers(value, "rotation_angle", path)?,
        fold_frame_coordinate: read_numbers(value, "fold_frame_coordinate", path)?,
        params,
        evaluation_points: read_numbers(value, "evaluation_points", path)?,
    }))
}

/// The keys of the parameters of the profile of one fold, in the order of the file.
#[derive(Default)]
struct ParamOrder {
    axis: Option<Vec<String>>,
    limb: Option<Vec<String>>,
}

/// The keys of a JSON map in the order of the file. A JSON map of this crate sorts its keys.
struct KeyOrder(Vec<String>);

impl<'de> Deserialize<'de> for KeyOrder {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Keys;
        impl<'de> serde::de::Visitor<'de> for Keys {
            type Value = KeyOrder;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a map")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<KeyOrder, A::Error> {
                let mut keys = Vec::new();
                while let Some((k, _)) = map.next_entry::<String, IgnoredAny>()? {
                    keys.push(k);
                }
                Ok(KeyOrder(keys))
            }
        }
        d.deserialize_map(Keys)
    }
}

#[derive(Deserialize)]
struct ProfileKeys {
    params: Option<KeyOrder>,
}

#[derive(Deserialize)]
struct FoldKeys {
    fold_axis_rotation: Option<ProfileKeys>,
    fold_limb_rotation: Option<ProfileKeys>,
}

#[derive(Deserialize)]
struct MetadataKeys {
    folds: Option<BTreeMap<String, FoldKeys>>,
}

/// Read the order of the parameter keys of each fold profile. Python loads the parameters by
/// position, so the order of the file is the order of the values. A file that this read cannot
/// follow gives no order, and the parameters stay in the order of the sorted map.
fn param_orders(text: &str) -> BTreeMap<String, ParamOrder> {
    let keys = |p: Option<ProfileKeys>| p.and_then(|p| p.params).map(|k| k.0);
    serde_json::from_str::<MetadataKeys>(text)
        .ok()
        .and_then(|m| m.folds)
        .unwrap_or_default()
        .into_iter()
        .map(|(name, fold)| {
            let order = ParamOrder {
                axis: keys(fold.fold_axis_rotation),
                limb: keys(fold.fold_limb_rotation),
            };
            (name, order)
        })
        .collect()
}

/// Put the parameters of a profile in the order `keys`.
fn keep_order(profile: &mut SavedProfile, keys: Option<&[String]>) {
    let Some(keys) = keys else { return };
    profile
        .params
        .sort_by_key(|(k, _)| keys.iter().position(|o| o == k).unwrap_or(usize::MAX));
}

/// Read the fold state of one feature.
fn read_fold(name: &str, info: &Value, path: &Path) -> Result<SavedFold, ModelError> {
    let in_fold = |e: ModelError| match e {
        ModelError::Recipe { reason, .. } => bad(path, format!("the fold of {name}: {reason}")),
        other => other,
    };
    let fold_axis = match info.get("fold_axis") {
        None | Some(Value::Null) => None,
        Some(_) => Some(read_vec3(info, "fold_axis", path).map_err(in_fold)?),
    };
    let invert_norm = info
        .get("invert_norm")
        .and_then(Value::as_bool)
        .ok_or_else(|| bad(path, format!("the fold of {name} has no invert_norm")))?;
    let profile =
        |key: &str| read_profile(info.get(key).unwrap_or(&Value::Null), path).map_err(in_fold);
    Ok(SavedFold {
        fold_axis,
        invert_norm,
        fold_axis_rotation: profile("fold_axis_rotation")?,
        fold_limb_rotation: profile("fold_limb_rotation")?,
    })
}

/// Make the text of the parameters of one profile, in the order of the profile. Python loads
/// the values by position, so the order must stay. A JSON map of this crate sorts its keys,
/// so the text is made by hand.
fn params_text(profile: &SavedProfile) -> String {
    let items: Vec<String> = profile
        .params
        .iter()
        .map(|(k, v)| format!("{}:{}", Value::String(k.clone()), json!(v)))
        .collect();
    format!("{{{}}}", items.join(","))
}

/// Make the metadata of one rotation profile. The parameters are the text of
/// [`params_text`] as a string; [`write_solved_fields`] puts the text in their place.
fn profile_info(profile: &SavedProfile) -> Value {
    json!({
        "type": profile.kind,
        "rotation_angle": profile.rotation_angle,
        "fold_frame_coordinate": profile.fold_frame_coordinate,
        "params": params_text(profile),
        "evaluation_points": profile.evaluation_points,
    })
}

/// Make the metadata of the fold state of one feature. The numbers must be finite, as JSON
/// has no other number.
fn fold_info(name: &str, fold: &SavedFold, path: &Path) -> Result<Value, ModelError> {
    let profiles = [&fold.fold_axis_rotation, &fold.fold_limb_rotation];
    let numbers = profiles.into_iter().flatten().flat_map(|p| {
        p.rotation_angle
            .iter()
            .chain(&p.fold_frame_coordinate)
            .chain(&p.evaluation_points)
            .chain(p.params.iter().map(|(_, v)| v))
    });
    let axis = fold.fold_axis.iter().flatten();
    if !axis.chain(numbers).all(|v| v.is_finite()) {
        return Err(bad(path, format!("the fold of {name} is not finite")));
    }
    Ok(json!({
        "fold_axis": fold.fold_axis,
        "invert_norm": fold.invert_norm,
        "fold_axis_rotation": fold.fold_axis_rotation.as_ref().map(profile_info),
        "fold_limb_rotation": fold.fold_limb_rotation.as_ref().map(profile_info),
    }))
}

/// Make the metadata of the region frames. The numbers must be finite, as JSON has no other
/// number.
fn regions_info(
    regions: &BTreeMap<String, BTreeMap<usize, RegionFrame>>,
    path: &Path,
) -> Result<Value, ModelError> {
    let mut features = serde_json::Map::new();
    for (name, entries) in regions {
        let mut frames = serde_json::Map::new();
        for (index, frame) in entries {
            if !frame
                .point
                .iter()
                .chain(&frame.vector)
                .all(|v| v.is_finite())
            {
                return Err(bad(
                    path,
                    format!("the region frame {index} of {name} is not finite"),
                ));
            }
            frames.insert(
                index.to_string(),
                json!({ "point": frame.point, "vector": frame.vector }),
            );
        }
        features.insert(name.clone(), Value::Object(frames));
    }
    Ok(Value::Object(features))
}

/// Read the metadata of the region frames. A missing key gives no frames.
fn read_regions(
    metadata: &Value,
    path: &Path,
) -> Result<BTreeMap<String, BTreeMap<usize, RegionFrame>>, ModelError> {
    let mut regions = BTreeMap::new();
    let features = match metadata.get("regions") {
        None | Some(Value::Null) => return Ok(regions),
        Some(Value::Object(features)) => features,
        Some(_) => return Err(bad(path, "regions is not an object")),
    };
    for (name, entries) in features {
        let entries = entries
            .as_object()
            .ok_or_else(|| bad(path, format!("the regions of {name} are not an object")))?;
        let mut frames = BTreeMap::new();
        for (index, frame) in entries {
            let wrong = || {
                bad(
                    path,
                    format!("the region frame {index} of {name} is not valid"),
                )
            };
            let triple = |key: &str| -> Option<[f64; 3]> {
                let list = frame.get(key)?.as_array()?;
                let [x, y, z] = list.as_slice() else {
                    return None;
                };
                Some([x.as_f64()?, y.as_f64()?, z.as_f64()?])
            };
            let index: usize = index.parse().map_err(|_| wrong())?;
            let (point, vector) = triple("point").zip(triple("vector")).ok_or_else(wrong)?;
            frames.insert(index, RegionFrame { point, vector });
        }
        regions.insert(name.clone(), frames);
    }
    Ok(regions)
}

/// `true` if the direction code can use the heading: a finite pitch and a unit axis.
/// `FrameDirection::direction` needs the unit length for its limit on the sine.
fn heading_is_valid(h: &FrameHeading) -> bool {
    let length: f64 = h.axis.iter().map(|v| v * v).sum();
    (length.sqrt() - 1.0).abs() < 1e-9 && h.pitch.is_finite()
}

/// Make the metadata of the frame headings.
fn frames_info(frames: &BTreeMap<String, FrameHeading>, path: &Path) -> Result<Value, ModelError> {
    let mut out = serde_json::Map::new();
    for (name, h) in frames {
        if !heading_is_valid(h) {
            return Err(bad(
                path,
                format!("the heading of {name} is not a unit axis and a finite pitch"),
            ));
        }
        out.insert(name.clone(), json!({ "axis": h.axis, "pitch": h.pitch }));
    }
    Ok(Value::Object(out))
}

/// Read the metadata of the frame headings. A missing key gives no headings.
fn read_frames(
    metadata: &Value,
    path: &Path,
) -> Result<BTreeMap<String, FrameHeading>, ModelError> {
    let entries = match metadata.get("frames") {
        None | Some(Value::Null) => return Ok(BTreeMap::new()),
        Some(Value::Object(entries)) => entries,
        Some(_) => return Err(bad(path, "frames is not an object")),
    };
    entries
        .iter()
        .map(|(name, info)| {
            let heading = read_vec3(info, "axis", path)
                .ok()
                .zip(info.get("pitch").and_then(Value::as_f64))
                .map(|(axis, pitch)| FrameHeading { axis, pitch })
                .filter(heading_is_valid)
                .ok_or_else(|| {
                    bad(
                        path,
                        format!("the heading of {name} is not a unit axis and a finite pitch"),
                    )
                })?;
            Ok((name.clone(), heading))
        })
        .collect()
}

/// Make the metadata of one field.
fn field_info(field: &SolvedField, path: &Path) -> Result<Value, ModelError> {
    let name = &field.name;
    if node_count(&field.support) != Some(field.values.len() as u64) {
        return Err(bad(
            path,
            format!("the values of {name} do not match its support"),
        ));
    }
    let (support_type, grid) = match &field.support {
        FieldSupport::Grid(grid) => ("StructuredGrid", grid),
        FieldSupport::Tet(grid) => ("TetMesh", grid),
        FieldSupport::P2 { support_json } => {
            return Ok(json!({
                "support_type": "P2UnstructuredTetMesh",
                "support_json": support_json,
                "dof": field.values.len(),
            }));
        }
    };
    // JSON has no number that is not finite, so the reader cannot read such a file.
    let numbers = grid.origin.iter().chain(&grid.step_vector);
    if !numbers
        .chain(grid.rotation_xy.as_flattened())
        .all(|v| v.is_finite())
    {
        return Err(bad(path, format!("the grid of {name} is not finite")));
    }
    Ok(json!({
        "support_type": support_type,
        "origin": grid.origin,
        "step_vector": grid.step_vector,
        "nsteps": grid.nsteps,
        "rotation_xy": grid.rotation_xy,
        "dof": field.values.len(),
    }))
}

/// Make the `__metadata__` array: a version 1 npy file with a 0-d array of UTF-32 text.
fn metadata_array(text: &str) -> Vec<u8> {
    let mut header = format!(
        "{{'descr': '<U{}', 'fortran_order': False, 'shape': (), }}",
        text.chars().count()
    );
    // The data starts at a multiple of 64 bytes. 10 bytes are before the header.
    let length = (10 + header.len() + 1).next_multiple_of(64) - 10;
    header.extend(std::iter::repeat_n(' ', length - 1 - header.len()));
    header.push('\n');
    let mut out = b"\x93NUMPY\x01\x00".to_vec();
    // The header has only fixed text and one count, so its length is small.
    out.extend((header.len() as u16).to_le_bytes());
    out.extend(header.bytes());
    out.extend(text.chars().flat_map(|c| u32::from(c).to_le_bytes()));
    out
}

/// Write a fields file. `digest` is the digest of the recipe of the fields.
///
/// The format is the format of the Python package. Data that [`load_solved_fields`] cannot
/// read is an error. `folds` is the fold state of each folded feature; it is empty where
/// no feature is folded. After an error of the file system the file at `path` can be incomplete.
pub fn write_solved_fields(
    path: &Path,
    digest: &str,
    fields: &[SolvedField],
    folds: &BTreeMap<String, SavedFold>,
) -> Result<(), ModelError> {
    let metadata = file_metadata(path, digest, fields, folds, None, &BTreeMap::new())?;
    write_archive(create(path)?, path, &metadata, fields)
}

/// Write a fields file with the region frames of `fields`. It is [`write_solved_fields`] with
/// the key `regions`, which holds the frames of the `positive` and `negative` region entries
/// by feature name and entry index. The frames must be finite. A `frames` map that is not
/// empty gives the key `frames`; each heading must have a finite pitch and a unit axis.
pub fn write_solved_fields_full(
    path: &Path,
    digest: &str,
    fields: &SolvedFields,
) -> Result<(), ModelError> {
    let metadata = full_metadata(path, digest, fields)?;
    write_archive(create(path)?, path, &metadata, &fields.fields)
}

/// Return the bytes of the file that [`write_solved_fields_full`] writes.
pub fn solved_fields_bytes(digest: &str, fields: &SolvedFields) -> Result<Vec<u8>, ModelError> {
    let path = Path::new(BYTES);
    let metadata = full_metadata(path, digest, fields)?;
    let mut out = Cursor::new(Vec::new());
    write_archive(&mut out, path, &metadata, &fields.fields)?;
    Ok(out.into_inner())
}

/// The name of fields that are not in a file, for the errors.
const BYTES: &str = "solved fields";

/// Make the file of a fields file.
fn create(path: &Path) -> Result<std::fs::File, ModelError> {
    std::fs::File::create(path).map_err(|e| bad(path, format!("the file cannot be written: {e}")))
}

/// Make the metadata of a fields file with the region frames and the frame headings.
fn full_metadata(path: &Path, digest: &str, fields: &SolvedFields) -> Result<Vec<u8>, ModelError> {
    let regions = Some(&fields.regions);
    file_metadata(
        path,
        digest,
        &fields.fields,
        &fields.folds,
        regions,
        &fields.frames,
    )
}

/// Check the fields and make the `__metadata__` array. `regions` is `None` where the file has
/// no `regions` key. An empty `frames` gives version 1 and no `frames` key, so a file of the old
/// model does not change.
fn file_metadata(
    path: &Path,
    digest: &str,
    fields: &[SolvedField],
    folds: &BTreeMap<String, SavedFold>,
    regions: Option<&BTreeMap<String, BTreeMap<usize, RegionFrame>>>,
    frames: &BTreeMap<String, FrameHeading>,
) -> Result<Vec<u8>, ModelError> {
    let mut infos = serde_json::Map::new();
    for field in fields {
        infos.insert(field.name.clone(), field_info(field, path)?);
    }
    let mut fold_infos = serde_json::Map::new();
    for (name, fold) in folds {
        fold_infos.insert(name.clone(), fold_info(name, fold, path)?);
    }
    let mut metadata = json!({
        "schema": "LoopStructural.SolvedFields",
        // Version 2 has distances (spec 035). An older engine refuses it.
        "version": if frames.is_empty() { 1 } else { 2 },
        "recipe_sha256": digest,
        "fields": infos,
        "folds": fold_infos,
    });
    if let Some(regions) = regions {
        metadata["regions"] = regions_info(regions, path)?;
    }
    if !frames.is_empty() {
        metadata["frames"] = frames_info(frames, path)?;
    }
    let mut text = metadata.to_string();
    // Put the parameters of each profile in their place, in their own order.
    for fold in folds.values() {
        for profile in [&fold.fold_axis_rotation, &fold.fold_limb_rotation]
            .into_iter()
            .flatten()
        {
            let params = params_text(profile);
            text = text.replace(&Value::String(params.clone()).to_string(), &params);
        }
    }
    let metadata = metadata_array(&text);
    if metadata.len() as u64 > METADATA_TEXT_CAP {
        return Err(bad(path, "the metadata of the fields is too large"));
    }
    Ok(metadata)
}

/// Write the archive of a fields file to `out`. `path` names the file in an error.
fn write_archive(
    out: impl Write + Seek,
    path: &Path,
    metadata: &[u8],
    fields: &[SolvedField],
) -> Result<(), ModelError> {
    let fail = |e: std::io::Error| bad(path, format!("the file cannot be written: {e}"));
    let mut zip = zip::ZipWriter::new(out);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    zip.start_file("__metadata__.npy", options)
        .map_err(|e| fail(e.into()))?;
    zip.write_all(metadata).map_err(fail)?;
    for field in fields {
        zip.start_file(format!("{}.npy", field.name), options)
            .map_err(|e| fail(e.into()))?;
        let mut array = npyz::WriteOptions::new()
            .default_dtype()
            .shape(&[field.values.len() as u64])
            .writer(&mut zip)
            .begin_nd()
            .map_err(fail)?;
        array.extend(field.values.iter().copied()).map_err(fail)?;
        array.finish().map_err(fail)?;
    }
    zip.finish().map_err(|e| fail(e.into()))?;
    Ok(())
}

/// Read a fields file. `recipe_digest` must equal the digest in the file.
pub fn load_solved_fields(path: &Path, recipe_digest: &str) -> Result<SolvedFields, ModelError> {
    let file = std::fs::File::open(path)
        .map_err(|e| bad(path, format!("the file cannot be opened: {e}")))?;
    read_archive(file, path, recipe_digest)
}

/// Read the bytes of a fields file. `recipe_digest` must equal the digest in the bytes.
pub fn load_solved_fields_bytes(
    bytes: &[u8],
    recipe_digest: &str,
) -> Result<SolvedFields, ModelError> {
    read_archive(Cursor::new(bytes), Path::new(BYTES), recipe_digest)
}

/// Read the archive of a fields file. `path` names the file in an error.
fn read_archive(
    file: impl Read + Seek,
    path: &Path,
    recipe_digest: &str,
) -> Result<SolvedFields, ModelError> {
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|e| bad(path, format!("the file is not a valid archive: {e}")))?;
    let metadata_npy = metadata_bytes(&mut archive, path)?;
    let text = metadata_text(&metadata_npy, path)?;
    let metadata: Value = serde_json::from_str(&text)
        .map_err(|e| bad(path, format!("the metadata is not valid JSON: {e}")))?;
    if metadata.get("schema").and_then(Value::as_str) != Some("LoopStructural.SolvedFields") {
        return Err(bad(path, "the file is not a solved-field file"));
    }
    if !matches!(metadata.get("version").and_then(Value::as_u64), Some(1 | 2)) {
        return Err(bad(
            path,
            "the version of the solved-field file is not 1 or 2",
        ));
    }
    if metadata.get("recipe_sha256").and_then(Value::as_str) != Some(recipe_digest) {
        return Err(bad(path, "solved fields do not match the recipe"));
    }
    let infos = metadata
        .get("fields")
        .and_then(Value::as_object)
        .ok_or_else(|| bad(path, "the metadata has no fields"))?;
    let mut fields = Vec::with_capacity(infos.len());
    for (name, info) in infos {
        let support = match info.get("support_type").and_then(Value::as_str) {
            Some("StructuredGrid") => FieldSupport::Grid(read_grid(info, path)?),
            Some("TetMesh") => FieldSupport::Tet(read_grid(info, path)?),
            Some("P2UnstructuredTetMesh") => {
                let support_json = info
                    .get("support_json")
                    .and_then(Value::as_str)
                    .ok_or_else(|| bad(path, format!("{name} has no support_json")))?
                    .to_string();
                FieldSupport::P2 { support_json }
            }
            other => {
                return Err(bad(
                    path,
                    format!(
                        "the support of {name} is {}, which is not supported",
                        other.unwrap_or("unknown")
                    ),
                ));
            }
        };
        // The support comes from the same untrusted file as the array, so it needs its own
        // bound.
        let nodes = node_count(&support);
        if nodes.is_none() && matches!(support, FieldSupport::P2 { .. }) {
            return Err(bad(path, format!("the mesh of {name} is not valid")));
        }
        let cap = nodes
            .and_then(|n| n.checked_mul(8))
            .and_then(|n| n.checked_add(HEADER_SLACK))
            .ok_or_else(|| bad(path, format!("the grid of {name} is too large")))?;
        let bytes = entry_bytes(&mut archive, &format!("{name}.npy"), cap, path)?;
        let npy = npyz::NpyFile::new(bytes.as_slice())
            .map_err(|e| bad(path, format!("the array {name} is not valid: {e}")))?;
        let values: Vec<f64> = npy
            .data::<f64>()
            .map_err(|e| bad(path, format!("the array {name} is not f64: {e}")))?
            .collect::<Result<_, _>>()
            .map_err(|e| bad(path, format!("the array {name} is not valid: {e}")))?;
        if nodes != Some(values.len() as u64) {
            return Err(bad(
                path,
                format!("the array {name} does not match the grid size"),
            ));
        }
        fields.push(SolvedField {
            name: name.clone(),
            support,
            values,
        });
    }
    let param_order = param_orders(&text);
    let mut folds = BTreeMap::new();
    match metadata.get("folds") {
        None | Some(Value::Null) => {}
        Some(Value::Object(entries)) => {
            for (name, info) in entries {
                let mut fold = read_fold(name, info, path)?;
                if let Some(order) = param_order.get(name) {
                    fold.fold_axis_rotation
                        .iter_mut()
                        .for_each(|p| keep_order(p, order.axis.as_deref()));
                    fold.fold_limb_rotation
                        .iter_mut()
                        .for_each(|p| keep_order(p, order.limb.as_deref()));
                }
                folds.insert(name.clone(), fold);
            }
        }
        Some(_) => return Err(bad(path, "folds is not an object")),
    }
    let regions = read_regions(&metadata, path)?;
    let frames = read_frames(&metadata, path)?;
    Ok(SolvedFields {
        fields,
        folds,
        regions,
        frames,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame_direction::FrameHeading;

    /// The file at `name` with the text `frames` as the metadata key `frames`, and its read.
    fn read_frames(name: &str, frames: &str) -> Result<SolvedFields, ModelError> {
        let text = format!(
            r#"{{"schema":"LoopStructural.SolvedFields","version":2,"recipe_sha256":"d","fields":{{}},"frames":{frames}}}"#
        );
        let path = temp(name);
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).expect("create"));
        zip.start_file("__metadata__.npy", zip::write::SimpleFileOptions::default())
            .expect("start");
        zip.write_all(&metadata_array(&text)).expect("write");
        zip.finish().expect("finish");
        let out = load_solved_fields(&path, "d");
        std::fs::remove_file(&path).expect("remove");
        out
    }

    fn temp(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("{name}_{}.fields.npz", std::process::id()))
    }

    fn with_frames(axis: [f64; 3], pitch: f64) -> SolvedFields {
        SolvedFields {
            fields: Vec::new(),
            folds: Default::default(),
            regions: Default::default(),
            frames: BTreeMap::from([("f".to_string(), FrameHeading { axis, pitch })]),
        }
    }

    #[test]
    fn headings_round_trip_with_all_bits() {
        let solved = with_frames([1.0 / 3.0, 2.0 / 3.0, -2.0 / 3.0], 0.1 + 0.2);
        let path = temp("headings");
        write_solved_fields_full(&path, "d", &solved).expect("write");
        let read = load_solved_fields(&path, "d").expect("read");
        std::fs::remove_file(&path).expect("remove");
        assert_eq!(read.frames, solved.frames);
    }

    #[test]
    fn a_bad_heading_is_an_error() {
        for (i, frames) in [
            "1",
            r#"{"f":1}"#,
            r#"{"f":{"pitch":0}}"#,
            r#"{"f":{"axis":[0,0,1]}}"#,
            r#"{"f":{"axis":[0,0],"pitch":0}}"#,
            r#"{"f":{"axis":[0,0,1,0],"pitch":0}}"#,
            r#"{"f":{"axis":[0,0,0],"pitch":0}}"#,
            r#"{"f":{"axis":[0,0,0.01],"pitch":0}}"#,
            r#"{"f":{"axis":[1e200,0,0],"pitch":0}}"#,
            r#"{"f":{"axis":[null,0,1],"pitch":0}}"#,
            r#"{"f":{"axis":[0,0,1],"pitch":null}}"#,
        ]
        .into_iter()
        .enumerate()
        {
            let out = read_frames(&format!("bad_heading_{i}"), frames);
            assert!(matches!(out, Err(ModelError::Recipe { .. })), "{frames}");
        }
        for (axis, pitch) in [
            ([0.0; 3], 0.0),
            ([f64::NAN, 0.0, 1.0], 0.0),
            ([0.0, 0.0, 1.0], f64::NAN),
        ] {
            let path = temp("bad_write");
            let out = write_solved_fields_full(&path, "d", &with_frames(axis, pitch));
            assert!(
                matches!(out, Err(ModelError::Recipe { .. })),
                "{axis:?} {pitch}"
            );
        }
    }
}
