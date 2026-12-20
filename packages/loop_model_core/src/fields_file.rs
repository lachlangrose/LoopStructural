//! The file of solved fields.

use crate::error::ModelError;
use npyz::WriterBuilder;
use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::{Value, json};
use std::io::{Read, Write};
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

/// The solved fields that a fields file holds.
#[derive(Debug, Clone)]
pub struct SolvedFields {
    /// The fields, ordered by feature name.
    pub fields: Vec<SolvedField>,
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
    archive: &mut zip::ZipArchive<std::fs::File>,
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
    archive: &mut zip::ZipArchive<std::fs::File>,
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
/// read is an error. After an error of the file system the file at `path` can be incomplete.
pub fn write_solved_fields(
    path: &Path,
    digest: &str,
    fields: &[SolvedField],
) -> Result<(), ModelError> {
    let mut infos = serde_json::Map::new();
    for field in fields {
        infos.insert(field.name.clone(), field_info(field, path)?);
    }
    let metadata = json!({
        "schema": "LoopStructural.SolvedFields",
        "version": 1,
        "recipe_sha256": digest,
        "fields": infos,
        "folds": {},
    });
    let metadata = metadata_array(&metadata.to_string());
    if metadata.len() as u64 > METADATA_TEXT_CAP {
        return Err(bad(path, "the metadata of the fields is too large"));
    }

    let fail = |e: std::io::Error| bad(path, format!("the file cannot be written: {e}"));
    let file = std::fs::File::create(path).map_err(fail)?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    zip.start_file("__metadata__.npy", options)
        .map_err(|e| fail(e.into()))?;
    zip.write_all(&metadata).map_err(fail)?;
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
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|e| bad(path, format!("the file is not a valid archive: {e}")))?;
    let metadata_npy = metadata_bytes(&mut archive, path)?;
    let text = metadata_text(&metadata_npy, path)?;
    let metadata: Value = serde_json::from_str(&text)
        .map_err(|e| bad(path, format!("the metadata is not valid JSON: {e}")))?;
    if metadata.get("schema").and_then(Value::as_str) != Some("LoopStructural.SolvedFields") {
        return Err(bad(path, "the file is not a solved-field file"));
    }
    if metadata.get("version").and_then(Value::as_u64) != Some(1) {
        return Err(bad(path, "the version of the solved-field file is not 1"));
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
    Ok(SolvedFields { fields })
}
