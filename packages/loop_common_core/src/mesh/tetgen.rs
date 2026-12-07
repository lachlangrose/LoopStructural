//! Reader of TetGen `.node`, `.ele` and `.neigh` files.

use super::{MeshError, NO_NEIGHBOUR, Order, Orientation, TetraSupport};
use crate::transform::RigidTransform;
use std::path::Path;

/// The text of a TetGen file and its name for error messages.
#[derive(Debug, Clone, Copy)]
pub struct TetgenSource<'a> {
    /// The name of the file, used in error messages.
    pub name: &'a str,
    /// The text of the file.
    pub text: &'a str,
}

/// Sign of the signed volume of the elements in TetGen files.
///
/// The fixture set (T003) has V > 0 for all 2582 elements, with
/// V = det[v1-v0, v2-v0, v3-v0] / 6. So the sign is 1.0 and the reader does
/// not swap corners. If a set has V < 0, use -1.0: the reader then swaps
/// corners 0 and 1 of each element.
const TETGEN_SIGN: f64 = 1.0;

/// The non-empty lines of a file, with the line number and the fields.
struct Lines<'a> {
    name: &'a str,
    iter: std::iter::Enumerate<std::str::Lines<'a>>,
    last: usize,
}

impl<'a> Lines<'a> {
    fn new(src: TetgenSource<'a>) -> Self {
        Lines {
            name: src.name,
            iter: src.text.lines().enumerate(),
            last: 0,
        }
    }

    fn err(&self, line: usize, message: impl Into<String>) -> MeshError {
        MeshError::Read {
            file: self.name.to_string(),
            line,
            message: message.into(),
        }
    }

    /// The fields of the next line that is not empty and not a comment.
    fn next_fields(&mut self) -> Result<(usize, Vec<&'a str>), MeshError> {
        for (i, raw) in self.iter.by_ref() {
            self.last = i + 1;
            let text = raw.split('#').next().unwrap_or("");
            let fields: Vec<&str> = text.split_whitespace().collect();
            if !fields.is_empty() {
                return Ok((i + 1, fields));
            }
        }
        Err(self.err(self.last, "the file ends early"))
    }

    /// A line with at least `min` fields.
    fn next_min(&mut self, min: usize) -> Result<(usize, Vec<&'a str>), MeshError> {
        let (line, fields) = self.next_fields()?;
        if fields.len() < min {
            return Err(self.err(
                line,
                format!("expected at least {min} values, found {}", fields.len()),
            ));
        }
        Ok((line, fields))
    }

    fn int(&self, line: usize, field: &str) -> Result<i64, MeshError> {
        field
            .parse::<i64>()
            .map_err(|_| self.err(line, format!("`{field}` is not an integer")))
    }

    fn count(&self, line: usize, field: &str) -> Result<usize, MeshError> {
        usize::try_from(self.int(line, field)?)
            .map_err(|_| self.err(line, format!("`{field}` is not a valid count")))
    }
}

/// The index that line `k` must have: `base + k`. A value that overflows is a read error.
fn next_index(lines: &Lines, line: usize, base: i64, k: usize) -> Result<i64, MeshError> {
    i64::try_from(k)
        .ok()
        .and_then(|k| base.checked_add(k))
        .ok_or_else(|| lines.err(line, "index is too large"))
}

/// Read the node file. Returns the nodes and the node base (0 or 1).
fn read_nodes(src: TetgenSource) -> Result<(Vec<[f64; 3]>, i64), MeshError> {
    let mut lines = Lines::new(src);
    let (hl, head) = lines.next_min(2)?;
    let n = lines.count(hl, head[0])?;
    if lines.int(hl, head[1])? != 3 {
        return Err(lines.err(hl, "the node file must have 3 dimensions"));
    }
    let mut nodes = Vec::new();
    let mut base = 0;
    for k in 0..n {
        let (line, f) = lines.next_min(4)?;
        let index = lines.int(line, f[0])?;
        if k == 0 {
            base = index;
        } else if index != next_index(&lines, line, base, k)? {
            return Err(lines.err(line, format!("node index {index} is out of order")));
        }
        let mut p = [0.0; 3];
        for (c, value) in p.iter_mut().enumerate() {
            let v: f64 = f[c + 1]
                .parse()
                .map_err(|_| lines.err(line, format!("`{}` is not a number", f[c + 1])))?;
            if !v.is_finite() {
                return Err(lines.err(line, format!("`{}` is not finite", f[c + 1])));
            }
            *value = v;
        }
        nodes.push(p);
    }
    Ok((nodes, base))
}

/// Read the element file. Returns the element list (4 per element) and the element base.
fn read_elements(
    src: TetgenSource,
    n_nodes: usize,
    node_base: i64,
) -> Result<(Vec<u32>, i64), MeshError> {
    let mut lines = Lines::new(src);
    let (hl, head) = lines.next_min(2)?;
    let n = lines.count(hl, head[0])?;
    let per = lines.count(hl, head[1])?;
    if per != 4 {
        return Err(MeshError::UnsupportedNodeCount { found: per });
    }
    let mut out = Vec::with_capacity(n.saturating_mul(4).min(1 << 24));
    let mut base = 0;
    for k in 0..n {
        let (line, f) = lines.next_min(5)?;
        let index = lines.int(line, f[0])?;
        if k == 0 {
            base = index;
        } else if index != next_index(&lines, line, base, k)? {
            return Err(lines.err(line, format!("element index {index} is out of order")));
        }
        let mut row = [0u32; 4];
        for (c, slot) in row.iter_mut().enumerate() {
            let v = lines
                .int(line, f[c + 1])?
                .checked_sub(node_base)
                .ok_or_else(|| lines.err(line, "index is too large"))?;
            if v < 0 || v >= n_nodes as i64 {
                return Err(MeshError::NodeIndexOutOfRange {
                    element: k,
                    node: u32::try_from(v).unwrap_or(u32::MAX),
                });
            }
            *slot = v as u32;
        }
        if TETGEN_SIGN < 0.0 {
            row.swap(0, 1);
        }
        out.extend_from_slice(&row);
    }
    Ok((out, base))
}

/// Read the neighbour file into the table of the mesh.
fn read_neighbours(
    src: TetgenSource,
    n_elements: usize,
    element_base: i64,
) -> Result<Vec<u32>, MeshError> {
    let mut lines = Lines::new(src);
    let (hl, head) = lines.next_min(2)?;
    let n = lines.count(hl, head[0])?;
    if n != n_elements {
        return Err(lines.err(
            hl,
            format!("the file has {n} elements, the element file has {n_elements}"),
        ));
    }
    if lines.int(hl, head[1])? != 4 {
        return Err(lines.err(hl, "the neighbour file must have 4 values per element"));
    }
    let mut out = Vec::with_capacity(n * 4);
    for _ in 0..n {
        let (line, f) = lines.next_min(5)?;
        let mut row = [NO_NEIGHBOUR; 4];
        for (c, slot) in row.iter_mut().enumerate() {
            let v = lines.int(line, f[c + 1])?;
            if v == -1 {
                continue;
            }
            let e = v
                .checked_sub(element_base)
                .ok_or_else(|| lines.err(line, "index is too large"))?;
            if e < 0 || e >= n_elements as i64 {
                return Err(lines.err(line, format!("neighbour {v} is out of range")));
            }
            *slot = e as u32;
        }
        if TETGEN_SIGN < 0.0 {
            row.swap(0, 1);
        }
        out.extend_from_slice(&row);
    }
    Ok(out)
}

/// Make a mesh from the text of the TetGen files.
pub fn read_tetgen(
    nodes: TetgenSource,
    elements: TetgenSource,
    neighbours: Option<TetgenSource>,
    order: Order,
    frame: Option<RigidTransform>,
) -> Result<TetraSupport, MeshError> {
    let (nodes, node_base) = read_nodes(nodes)?;
    let (elements, element_base) = read_elements(elements, nodes.len(), node_base)?;
    let neighbours = match neighbours {
        Some(src) => Some(read_neighbours(src, elements.len() / 4, element_base)?),
        None => None,
    };
    match order {
        Order::P1 => TetraSupport::new(
            order,
            nodes,
            elements,
            neighbours,
            Orientation::Positive,
            frame,
        ),
        Order::P2 => {
            TetraSupport::new_p2_from_p1(nodes, elements, neighbours, Orientation::Positive, frame)
        }
    }
}

/// Make a mesh from TetGen files on disk.
pub fn read_tetgen_paths(
    nodes: &Path,
    elements: &Path,
    neighbours: Option<&Path>,
    order: Order,
    frame: Option<RigidTransform>,
) -> Result<TetraSupport, MeshError> {
    let load = |path: &Path| -> Result<(String, String), MeshError> {
        let name = path.display().to_string();
        match std::fs::read_to_string(path) {
            Ok(text) => Ok((name, text)),
            Err(e) => Err(MeshError::Read {
                file: name,
                line: 0,
                message: e.to_string(),
            }),
        }
    };
    let (nn, nt) = load(nodes)?;
    let (en, et) = load(elements)?;
    let neigh = match neighbours {
        Some(p) => Some(load(p)?),
        None => None,
    };
    read_tetgen(
        TetgenSource {
            name: &nn,
            text: &nt,
        },
        TetgenSource {
            name: &en,
            text: &et,
        },
        neigh
            .as_ref()
            .map(|(name, text)| TetgenSource { name, text }),
        order,
        frame,
    )
}
