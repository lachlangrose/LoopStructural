//! The file of solved fields.

use crate::error::ModelError;
use serde_json::Value;
use std::io::Read;
use std::path::Path;

/// The grid geometry of one solved field, as the file stores it.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldGrid {
    /// The origin of the grid.
    pub origin: [f64; 3],
    /// The size of one cell on each axis.
    pub step_vector: [f64; 3],
    /// The number of cells on each axis.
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

/// The largest size of the metadata entry, in bytes.
const METADATA_CAP: u64 = 1 << 20;
/// The largest number of nodes of one grid. A structured model grid has far fewer nodes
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

/// Write a fields file. `digest` is the digest of the recipe of the fields.
///
/// This function is a stub: it always returns an error and writes no file.
pub fn write_solved_fields(
    path: &Path,
    digest: &str,
    fields: &[SolvedField],
) -> Result<(), ModelError> {
    let _ = (digest, fields);
    Err(bad(path, "the write of solved fields is not available"))
}

/// Read a fields file. `recipe_digest` must equal the digest in the file.
pub fn load_solved_fields(path: &Path, recipe_digest: &str) -> Result<SolvedFields, ModelError> {
    let file = std::fs::File::open(path)
        .map_err(|e| bad(path, format!("the file cannot be opened: {e}")))?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|e| bad(path, format!("the file is not a valid archive: {e}")))?;
    let metadata_npy = entry_bytes(&mut archive, "__metadata__.npy", METADATA_CAP, path)?;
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
        let support = info.get("support_type").and_then(Value::as_str);
        if support != Some("StructuredGrid") {
            return Err(bad(
                path,
                format!(
                    "the support of {name} is {}, and only a structured grid is supported",
                    support.unwrap_or("unknown")
                ),
            ));
        }
        let grid = read_grid(info, path)?;
        let nodes = grid
            .nsteps
            .iter()
            .try_fold(1u64, |a, &n| a.checked_mul(n as u64));
        // The grid comes from the same untrusted file as the array, so it needs its own bound.
        let nodes = nodes.filter(|&n| n <= MAX_NODES);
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
            support: FieldSupport::Grid(grid),
            values,
        });
    }
    Ok(SolvedFields { fields })
}
