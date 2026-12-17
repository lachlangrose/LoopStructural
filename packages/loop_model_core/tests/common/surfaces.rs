//! Helpers for the golden tests of the surfaces (spec 027, task T015).
//!
//! - `Reference` reads `surfaces.npz` of a golden case.
//! - `MeshIndex` gives the distance of a point to a triangle mesh with a uniform bucket grid.
//! - `Lattice` gives the cell of a point and the trilinear value and gradient in a cell.
//! - `weld` joins the vertices that have the same position.

use std::collections::HashMap;
use std::io::Read;
use std::path::Path;

/// The arrays of `surfaces.npz` of one golden case.
pub struct Reference {
    arrays: HashMap<String, Vec<u8>>,
    /// The names of the Python surfaces, in Python order.
    pub names: Vec<String>,
    /// The node counts of the surface grid.
    pub nsteps: [usize; 3],
    /// The corner of the box with the lowest coordinates.
    pub origin: [f64; 3],
    /// The corner of the box with the highest coordinates.
    pub maximum: [f64; 3],
}

impl Reference {
    /// Read all arrays of `surfaces.npz` in `case_dir`.
    pub fn load(case_dir: &Path) -> Reference {
        let path = case_dir.join("surfaces.npz");
        let file = std::fs::File::open(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
        let mut archive = zip::ZipArchive::new(file).expect("zip");
        let mut arrays = HashMap::new();
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).expect("entry");
            let name = entry.name().trim_end_matches(".npy").to_string();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).expect("bytes");
            arrays.insert(name, bytes);
        }
        let mut reference = Reference {
            arrays,
            names: Vec::new(),
            nsteps: [0; 3],
            origin: [0.0; 3],
            maximum: [0.0; 3],
        };
        reference.names = npy_strings(reference.bytes("surface_names"));
        let nsteps: Vec<i64> = reference.numbers("nsteps");
        reference.nsteps = std::array::from_fn(|a| nsteps[a] as usize);
        let origin: Vec<f64> = reference.numbers("origin");
        reference.origin = std::array::from_fn(|a| origin[a]);
        let maximum: Vec<f64> = reference.numbers("maximum");
        reference.maximum = std::array::from_fn(|a| maximum[a]);
        reference
    }

    fn bytes(&self, name: &str) -> &[u8] {
        self.arrays
            .get(name)
            .unwrap_or_else(|| panic!("array {name} in surfaces.npz"))
    }

    fn numbers<T: npyz::Deserialize>(&self, name: &str) -> Vec<T> {
        npyz::NpyFile::new(self.bytes(name))
            .expect("npy")
            .into_vec::<T>()
            .unwrap_or_else(|e| panic!("array {name}: {e}"))
    }

    /// The vertices of Python surface `i`.
    pub fn vertices(&self, i: usize) -> Vec<[f64; 3]> {
        let flat: Vec<f64> = self.numbers(&format!("v{i}"));
        flat.as_chunks::<3>().0.to_vec()
    }

    /// The triangles of Python surface `i`.
    pub fn triangles(&self, i: usize) -> Vec<[u32; 3]> {
        let flat: Vec<i32> = self.numbers(&format!("t{i}"));
        flat.as_chunks::<3>()
            .0
            .iter()
            .map(|c| [c[0] as u32, c[1] as u32, c[2] as u32])
            .collect()
    }

    /// The isovalue of Python surface `i`.
    pub fn value(&self, i: usize) -> f64 {
        self.numbers::<f64>(&format!("value{i}"))[0]
    }

    /// The feature name of Python surface `i`.
    pub fn feature(&self, i: usize) -> String {
        npy_strings(self.bytes(&format!("feature{i}")))
            .pop()
            .expect("one feature name")
    }

    /// The Python values of a feature at the surface grid nodes, x fastest.
    pub fn nodes(&self, feature: &str) -> Vec<f64> {
        let values: Vec<f32> = self.numbers(&format!("nodes__{feature}"));
        values.into_iter().map(f64::from).collect()
    }

    /// The Python unit ids at the cell centres of the 100 x 100 x 50 block, x fastest.
    pub fn block_ids(&self) -> Vec<i64> {
        let ids: Vec<i16> = self.numbers("block_ids");
        ids.into_iter().map(i64::from).collect()
    }

    /// The length of the longest side of the box.
    pub fn longest_side(&self) -> f64 {
        (0..3)
            .map(|a| self.maximum[a] - self.origin[a])
            .fold(0.0, f64::max)
    }

    /// The distance between two nodes of the surface grid on each axis.
    pub fn steps(&self) -> [f64; 3] {
        std::array::from_fn(|a| (self.maximum[a] - self.origin[a]) / (self.nsteps[a] - 1) as f64)
    }
}

/// Read the strings of a numpy unicode array (`<U..`), one string for each item.
///
/// The writer of numpy stores each character as 4 bytes (UTF-32, little endian).
pub fn npy_strings(bytes: &[u8]) -> Vec<String> {
    assert_eq!(&bytes[..6], b"\x93NUMPY", "npy magic");
    let (header_len, start) = if bytes[6] == 1 {
        (u16::from_le_bytes([bytes[8], bytes[9]]) as usize, 10)
    } else {
        (
            u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize,
            12,
        )
    };
    let header = std::str::from_utf8(&bytes[start..start + header_len]).expect("header text");
    let after = header.split("'descr':").nth(1).expect("descr");
    let descr = after.split('\'').nth(1).expect("descr text");
    let width: usize = descr
        .trim_start_matches(['<', '|', '='])
        .trim_start_matches('U')
        .parse()
        .unwrap_or_else(|_| panic!("unicode descr {descr}"));
    let data = &bytes[start + header_len..];
    let item = 4 * width;
    data.chunks_exact(item)
        .map(|chunk| {
            chunk
                .as_chunks::<4>()
                .0
                .iter()
                .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                .take_while(|&c| c != 0)
                .map(|c| char::from_u32(c).expect("character"))
                .collect()
        })
        .collect()
}

/// The distance of a point to a triangle (closest point of the triangle).
pub fn point_triangle(p: [f64; 3], tri: &[[f64; 3]; 3]) -> f64 {
    let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let [a, b, c] = *tri;
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    let closest = if d1 <= 0.0 && d2 <= 0.0 {
        a
    } else {
        let bp = sub(p, b);
        let (d3, d4) = (dot(ab, bp), dot(ac, bp));
        if d3 >= 0.0 && d4 <= d3 {
            b
        } else {
            let vc = d1 * d4 - d3 * d2;
            if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
                let v = d1 / (d1 - d3);
                std::array::from_fn(|k| a[k] + v * ab[k])
            } else {
                let cp = sub(p, c);
                let (d5, d6) = (dot(ab, cp), dot(ac, cp));
                if d6 >= 0.0 && d5 <= d6 {
                    c
                } else {
                    let vb = d5 * d2 - d1 * d6;
                    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
                        let w = d2 / (d2 - d6);
                        std::array::from_fn(|k| a[k] + w * ac[k])
                    } else {
                        let va = d3 * d6 - d5 * d4;
                        if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
                            let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
                            std::array::from_fn(|k| b[k] + w * (c[k] - b[k]))
                        } else {
                            let denom = 1.0 / (va + vb + vc);
                            let (v, w) = (vb * denom, vc * denom);
                            std::array::from_fn(|k| a[k] + ab[k] * v + ac[k] * w)
                        }
                    }
                }
            }
        }
    };
    let d = sub(p, closest);
    dot(d, d).sqrt()
}

/// A triangle mesh with a uniform bucket grid, for the distance of a point to the mesh.
pub struct MeshIndex {
    origin: [f64; 3],
    cell: f64,
    dims: [usize; 3],
    buckets: Vec<Vec<u32>>,
    triangles: Vec<[[f64; 3]; 3]>,
}

impl MeshIndex {
    /// Make the index of the triangles `triangles` of the vertices `vertices`.
    pub fn new(vertices: &[[f64; 3]], triangles: &[[u32; 3]]) -> MeshIndex {
        let tris: Vec<[[f64; 3]; 3]> = triangles
            .iter()
            .map(|t| t.map(|i| vertices[i as usize]))
            .collect();
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for v in tris.iter().flatten() {
            for a in 0..3 {
                lo[a] = lo[a].min(v[a]);
                hi[a] = hi[a].max(v[a]);
            }
        }
        if tris.is_empty() {
            return MeshIndex {
                origin: [0.0; 3],
                cell: 1.0,
                dims: [0; 3],
                buckets: Vec::new(),
                triangles: tris,
            };
        }
        let extent = (0..3).map(|a| hi[a] - lo[a]).fold(0.0, f64::max).max(1e-9);
        // About 40 buckets on the longest axis. A mesh with many triangles gets more.
        let per_axis = ((tris.len() as f64).cbrt() * 2.0).clamp(8.0, 64.0);
        let cell = extent / per_axis;
        let dims: [usize; 3] = std::array::from_fn(|a| ((hi[a] - lo[a]) / cell) as usize + 1);
        let mut index = MeshIndex {
            origin: lo,
            cell,
            dims,
            buckets: vec![Vec::new(); dims[0] * dims[1] * dims[2]],
            triangles: tris,
        };
        for t in 0..index.triangles.len() {
            let tri = index.triangles[t];
            let mut from = [0usize; 3];
            let mut to = [0usize; 3];
            for a in 0..3 {
                let lo_a = tri.iter().map(|v| v[a]).fold(f64::INFINITY, f64::min);
                let hi_a = tri.iter().map(|v| v[a]).fold(f64::NEG_INFINITY, f64::max);
                from[a] = (((lo_a - index.origin[a]) / cell) as usize).min(dims[a] - 1);
                to[a] = (((hi_a - index.origin[a]) / cell) as usize).min(dims[a] - 1);
            }
            for k in from[2]..=to[2] {
                for j in from[1]..=to[1] {
                    for i in from[0]..=to[0] {
                        index.buckets[i + dims[0] * (j + dims[1] * k)].push(t as u32);
                    }
                }
            }
        }
        index
    }

    /// Return the distance of `p` to the mesh if it is at most `limit`. Else return a value
    /// above `limit` (the mesh can be farther). An empty mesh gives infinity.
    pub fn distance(&self, p: [f64; 3], limit: f64) -> f64 {
        if self.triangles.is_empty() {
            return f64::INFINITY;
        }
        let centre: [i64; 3] =
            std::array::from_fn(|a| ((p[a] - self.origin[a]) / self.cell).floor() as i64);
        let dims = self.dims.map(|d| d as i64);
        let last: i64 = (0..3)
            .map(|a| centre[a].abs().max((dims[a] - 1 - centre[a]).abs()))
            .max()
            .unwrap_or(0);
        let mut best = f64::INFINITY;
        for r in 0..=last {
            // Any triangle in a shell above r is at least r * cell away.
            if best <= (r - 1).max(0) as f64 * self.cell || (r as f64 - 1.0) * self.cell > limit {
                break;
            }
            for k in (centre[2] - r).max(0)..=(centre[2] + r).min(dims[2] - 1) {
                for j in (centre[1] - r).max(0)..=(centre[1] + r).min(dims[1] - 1) {
                    for i in (centre[0] - r).max(0)..=(centre[0] + r).min(dims[0] - 1) {
                        let shell = (i - centre[0])
                            .abs()
                            .max((j - centre[1]).abs())
                            .max((k - centre[2]).abs());
                        if shell != r {
                            continue;
                        }
                        let b = (i + dims[0] * (j + dims[1] * k)) as usize;
                        for &t in &self.buckets[b] {
                            best = best.min(point_triangle(p, &self.triangles[t as usize]));
                        }
                    }
                }
            }
        }
        best
    }
}

/// A regular lattice of nodes, with the trilinear value and gradient in a cell.
#[derive(Clone, Copy)]
pub struct Lattice {
    pub origin: [f64; 3],
    pub step: [f64; 3],
    pub nodes: [usize; 3],
}

impl Lattice {
    /// The cell base node of `p`, inside the lattice.
    pub fn cell_of(&self, p: [f64; 3]) -> [usize; 3] {
        std::array::from_fn(|a| {
            let t = ((p[a] - self.origin[a]) / self.step[a]).floor();
            (t.max(0.0) as usize).min(self.nodes[a] - 2)
        })
    }

    /// The world point of corner `c` of the cell with base node `base`.
    pub fn corner(&self, base: [usize; 3], c: usize) -> [f64; 3] {
        let bit = [c & 1, (c >> 1) & 1, (c >> 2) & 1];
        std::array::from_fn(|a| self.origin[a] + (base[a] + bit[a]) as f64 * self.step[a])
    }

    /// The local coordinates (0 to 1, a little outside is allowed) of `p` in the cell.
    pub fn local(&self, base: [usize; 3], p: [f64; 3]) -> [f64; 3] {
        std::array::from_fn(|a| (p[a] - self.origin[a]) / self.step[a] - base[a] as f64)
    }

    /// The trilinear value of the 8 corner values at local coordinates `t`.
    pub fn value(values: &[f64; 8], t: [f64; 3]) -> f64 {
        (0..8)
            .map(|c| {
                let w: f64 = (0..3)
                    .map(|a| if (c >> a) & 1 == 1 { t[a] } else { 1.0 - t[a] })
                    .product();
                w * values[c]
            })
            .sum()
    }

    /// The world gradient of the trilinear interpolation at local coordinates `t`.
    pub fn gradient(&self, values: &[f64; 8], t: [f64; 3]) -> [f64; 3] {
        std::array::from_fn(|a| {
            let sum: f64 = (0..8)
                .map(|c| {
                    let w: f64 = (0..3)
                        .filter(|&b| b != a)
                        .map(|b| if (c >> b) & 1 == 1 { t[b] } else { 1.0 - t[b] })
                        .product();
                    let sign = if (c >> a) & 1 == 1 { 1.0 } else { -1.0 };
                    sign * w * values[c]
                })
                .sum();
            sum / self.step[a]
        })
    }
}

/// Give each vertex the index of the first vertex that is within `eps` of it (the
/// representative). The vertices of one position get one index.
pub fn weld(vertices: &[[f64; 3]], eps: f64) -> Vec<usize> {
    let key = |p: &[f64; 3]| -> [i64; 3] { std::array::from_fn(|a| (p[a] / eps).floor() as i64) };
    let mut grid: HashMap<[i64; 3], Vec<usize>> = HashMap::new();
    let mut out = Vec::with_capacity(vertices.len());
    for (i, p) in vertices.iter().enumerate() {
        let k = key(p);
        let mut found = None;
        'search: for dz in -1..=1 {
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let Some(list) = grid.get(&[k[0] + dx, k[1] + dy, k[2] + dz]) else {
                        continue;
                    };
                    for &j in list {
                        let q = vertices[j];
                        if (0..3).all(|a| (p[a] - q[a]).abs() <= eps) {
                            found = Some(j);
                            break 'search;
                        }
                    }
                }
            }
        }
        match found {
            Some(j) => out.push(j),
            None => {
                grid.entry(k).or_default().push(i);
                out.push(i);
            }
        }
    }
    out
}
