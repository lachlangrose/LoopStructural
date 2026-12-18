//! The exact end of a surface at a cut or a fault.

use std::collections::HashMap;

use super::grid::NodeGrid;
use super::kernel::{Mesh, cut_t, edge_vertex, isosurface};
use super::table::{CaseTable, EDGE_CORNERS};
use crate::fault::Side;

/// A function that gives the margin of region r at a point with forced sides.
pub type MarginFn<'a> = dyn Fn(usize, [f64; 3], &[Side]) -> f64 + Sync + 'a;

/// The field of one surface request, as the clip sees it.
pub struct ClipSource<'a> {
    /// The faults that split the surface (`Feature::order`, or the `cutters` of a fault).
    pub faults: Vec<usize>,
    /// Coordinate 0 of each fault of `faults` at each grid node (free sides), x fastest.
    pub fault_values: Vec<Vec<f64>>,
    /// True if, at a node with all sides free, `uncut` gives the node value of `values` where
    /// that value is finite (the same formula, the same bits). Then the clip uses the node
    /// value and does not evaluate `uncut` again.
    pub free_is_value: bool,
    /// The number of regions (cuts) of the feature.
    pub regions: usize,
    /// The uncut value at a point with forced sides.
    pub uncut: &'a (dyn Fn([f64; 3], &[Side]) -> f64 + Sync),
    /// The margin of region r at a point with forced sides.
    pub margin: &'a MarginFn<'a>,
    /// The number of faults of the chain (the length of a side vector).
    pub chain_len: usize,
    /// The side epsilon of the chain.
    pub epsilon: f64,
}

/// The uncut values that earlier clips made, for one `ClipSource::uncut`. The key is the node
/// index and the side vector. Clips of the same grid and the same `uncut` can share it: then a
/// node with one side vector is evaluated 1 time for all clips.
#[derive(Default)]
pub struct UncutCache {
    known: HashMap<(usize, Vec<u8>), f64>,
}

/// A cell that a fault or a cut crosses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrossedCell {
    /// The cell index, x fastest.
    pub cell: usize,
    /// The faults of the source that cross the cell.
    pub faults: Vec<usize>,
    /// The regions that cross the cell.
    pub regions: Vec<usize>,
}

/// The 8 corner node indices of a cell, corner c = (c & 1, (c >> 1) & 1, (c >> 2) & 1).
fn corner_nodes(grid: &NodeGrid, base: [usize; 3]) -> [usize; 8] {
    std::array::from_fn(|c| {
        grid.index(
            base[0] + (c & 1),
            base[1] + ((c >> 1) & 1),
            base[2] + ((c >> 2) & 1),
        )
    })
}

/// Return the base node (i, j, k) of a cell.
fn cell_base(grid: &NodeGrid, cell: usize) -> [usize; 3] {
    let n = grid.cell_count();
    [cell % n[0], (cell / n[0]) % n[1], cell / (n[0] * n[1])]
}

/// Return the world point of corner c of the cell with base node `base`.
fn corner_point(grid: &NodeGrid, base: [usize; 3], c: usize) -> [f64; 3] {
    grid.point(
        base[0] + (c & 1),
        base[1] + ((c >> 1) & 1),
        base[2] + ((c >> 2) & 1),
    )
}

/// Find the cells that a fault or a cut crosses, in index order, with the faults and regions
/// of each.
///
/// Parameters
/// ----------
/// grid : the node grid.
/// values : the feature value at each node (NaN where the feature has no value).
/// src : the fault values, the margins and the side epsilon.
///
/// Returns
/// -------
/// The crossed cells. A fault crosses a cell when its 8 corner values are finite and have
/// both signs (more than epsilon from zero). A region crosses a candidate cell (a cell with
/// NaN and finite values) when its 8 margins at free sides are finite and have both signs. If
/// a fault crosses a cell with a NaN corner, all regions cross it (the clip tests the margins with the
/// sides of each block).
pub fn crossed_cells(grid: &NodeGrid, values: &[f64], src: &ClipSource) -> Vec<CrossedCell> {
    let n = grid.cell_count();
    let mut out = Vec::new();
    if n.contains(&0) || values.len() != grid.nodes.iter().product::<usize>() {
        return out;
    }
    let free = vec![Side::Free; src.chain_len];
    // The margin of region r at node k with free sides, made at the first use. A node is a
    // corner of up to 8 cells, so the margin is made 1 time.
    let mut margins: Vec<Vec<Option<f64>>> = vec![Vec::new(); src.regions];
    for cell in 0..n[0] * n[1] * n[2] {
        let base = cell_base(grid, cell);
        let nodes = corner_nodes(grid, base);
        let faults: Vec<usize> = src
            .faults
            .iter()
            .zip(&src.fault_values)
            .filter(|(_, fv)| {
                let v: [f64; 8] = nodes.map(|k| fv[k]);
                v.iter().all(|x| x.is_finite())
                    && v.iter().any(|&x| x > src.epsilon)
                    && v.iter().any(|&x| x < -src.epsilon)
            })
            .map(|(&f, _)| f)
            .collect();
        let feature: [f64; 8] = nodes.map(|k| values[k]);
        let candidate = feature.iter().any(|v| v.is_nan()) && feature.iter().any(|v| v.is_finite());
        let has_nan = feature.iter().any(|v| v.is_nan());
        let regions: Vec<usize> = if has_nan && !faults.is_empty() {
            // A fault crosses a cell where the feature has no value at a corner. The clip uses
            // the block sides there, so the margins at free sides cannot tell which region
            // limits the feature. List all regions: the clip evaluates their margins with the
            // block sides and drops a block with a NaN margin.
            (0..src.regions).collect()
        } else if candidate {
            (0..src.regions)
                .filter(|&r| {
                    if margins[r].is_empty() {
                        margins[r] = vec![None; values.len()];
                    }
                    let m: [f64; 8] = std::array::from_fn(|c| {
                        *margins[r][nodes[c]].get_or_insert_with(|| {
                            (src.margin)(r, corner_point(grid, base, c), &free)
                        })
                    });
                    m.iter().all(|x| x.is_finite())
                        && m.iter().any(|&x| x > 0.0)
                        && m.iter().any(|&x| x < 0.0)
                })
                .collect()
        } else {
            Vec::new()
        };
        if !faults.is_empty() || !regions.is_empty() {
            out.push(CrossedCell {
                cell,
                faults,
                regions,
            });
        }
    }
    out
}

/// One clipped triangle: 3 positions and 3 normals.
type ClipTri = ([[f64; 3]; 3], [[f64; 3]; 3]);

/// Return the trilinear interpolation of the 8 corner values at the local point `s`.
fn trilinear(v: &[f64; 8], s: [f64; 3]) -> f64 {
    (0..8)
        .map(|c| {
            let w: f64 = (0..3)
                .map(|a| if (c >> a) & 1 == 1 { s[a] } else { 1.0 - s[a] })
                .product();
            v[c] * w
        })
        .sum()
}

/// Return the gradient (per world unit) of the trilinear interpolation at the local point.
fn trilinear_gradient(v: &[f64; 8], s: [f64; 3], step: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|a| {
        (0..8)
            .map(|c| {
                let w: f64 = (0..3)
                    .map(|b| {
                        let hi = (c >> b) & 1 == 1;
                        if b == a {
                            if hi { 1.0 } else { -1.0 }
                        } else if hi {
                            s[b]
                        } else {
                            1.0 - s[b]
                        }
                    })
                    .product();
                v[c] * w
            })
            .sum::<f64>()
            / step[a]
    })
}

/// Clip a polygon with `g >= 0`. A cut edge gets the root of `g` by 60 bisection steps from
/// the inside end, so two polygons that share an edge find the same point.
fn clip_polygon(poly: &[[f64; 3]], g: &dyn Fn([f64; 3]) -> f64) -> Vec<[f64; 3]> {
    let values: Vec<f64> = poly.iter().map(|&p| g(p)).collect();
    let mut out = Vec::new();
    for i in 0..poly.len() {
        let j = (i + 1) % poly.len();
        let (inside_i, inside_j) = (values[i] >= 0.0, values[j] >= 0.0);
        if inside_i {
            out.push(poly[i]);
        }
        if inside_i != inside_j {
            let (inner, outer) = if inside_i {
                (poly[i], poly[j])
            } else {
                (poly[j], poly[i])
            };
            let at = |t: f64| -> [f64; 3] {
                std::array::from_fn(|a| inner[a] + t * (outer[a] - inner[a]))
            };
            let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
            for _ in 0..60 {
                let mid = 0.5 * (lo + hi);
                if g(at(mid)) >= 0.0 {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            out.push(at(lo));
        }
    }
    out
}

/// The data of a crossed cell that the clip makes before the triangles.
struct Prepared {
    /// The place of the cell in the list of crossed cells.
    cell: usize,
    /// The crossing faults: the place in `src.faults` and the corner values.
    crossing: Vec<(usize, [f64; 8])>,
    /// The blocks: the distinct side vectors of the corners, in first-corner order.
    blocks: Vec<Vec<Side>>,
    /// For each block, the place of the uncut value of each corner in the list of uncut values.
    uncut: Vec<[usize; 8]>,
}

/// Return a code of a side vector that can be a key.
fn side_code(sides: &[Side]) -> Vec<u8> {
    sides
        .iter()
        .map(|s| match s {
            Side::Free => 0,
            Side::Absent => 1,
            Side::Hanging => 2,
            Side::Foot => 3,
        })
        .collect()
}

/// Find the crossing faults and the blocks of each crossed cell, and make the uncut values of
/// all block corners.
///
/// A node is a corner of up to 8 cells. Cells that cross the same faults give the same side
/// vector for the node, so the uncut value of a node with one side vector is made 1 time. A
/// corner with all sides free and a finite node value takes the node value (`free_is_value`).
fn prepare(
    grid: &NodeGrid,
    values: &[f64],
    cells: &[CrossedCell],
    src: &ClipSource,
    threads: usize,
    cache: &mut UncutCache,
) -> (Vec<Prepared>, Vec<f64>) {
    let mut codes: HashMap<Vec<u8>, usize> = HashMap::new();
    let mut side_table: Vec<Vec<Side>> = Vec::new();
    let mut slots: HashMap<(usize, usize), usize> = HashMap::new();
    // The jobs: the point, the place of the side vector in `side_table`, and the node value to
    // use (NaN: evaluate).
    let mut jobs: Vec<([f64; 3], usize, f64)> = Vec::new();
    // The node of each job.
    let mut job_nodes: Vec<usize> = Vec::new();
    let mut prepared = Vec::with_capacity(cells.len());
    for (place, cc) in cells.iter().enumerate() {
        let base = cell_base(grid, cc.cell);
        let nodes = corner_nodes(grid, base);
        let crossing: Vec<(usize, [f64; 8])> = cc
            .faults
            .iter()
            .filter_map(|f| src.faults.iter().position(|x| x == f))
            .map(|k| (k, nodes.map(|n| src.fault_values[k][n])))
            .collect();
        let mut blocks: Vec<Vec<Side>> = Vec::new();
        for c in 0..8 {
            let mut sides = vec![Side::Free; src.chain_len];
            for (k, v) in &crossing {
                sides[src.faults[*k]] = if v[c] > 0.0 {
                    Side::Hanging
                } else {
                    Side::Foot
                };
            }
            if !blocks.contains(&sides) {
                blocks.push(sides);
            }
        }
        let uncut: Vec<[usize; 8]> = blocks
            .iter()
            .map(|sides| {
                let free = src.free_is_value && sides.iter().all(|s| *s == Side::Free);
                let code = side_code(sides);
                let id = *codes.entry(code).or_insert_with(|| {
                    side_table.push(sides.clone());
                    side_table.len() - 1
                });
                std::array::from_fn(|c| {
                    *slots.entry((nodes[c], id)).or_insert_with(|| {
                        let known = if free { values[nodes[c]] } else { f64::NAN };
                        jobs.push((corner_point(grid, base, c), id, known));
                        job_nodes.push(nodes[c]);
                        jobs.len() - 1
                    })
                })
            })
            .collect();
        prepared.push(Prepared {
            cell: place,
            crossing,
            blocks,
            uncut,
        });
    }
    // The jobs that no clip made before. The node value of a job with `known` is not cached.
    let codes_of: Vec<Vec<u8>> = side_table.iter().map(|s| side_code(s)).collect();
    let todo: Vec<usize> = (0..jobs.len())
        .filter(|&j| {
            !jobs[j].2.is_finite()
                && !cache
                    .known
                    .contains_key(&(job_nodes[j], codes_of[jobs[j].1].clone()))
        })
        .collect();
    let fresh = map_items(&todo, threads, |&j| {
        (src.uncut)(jobs[j].0, &side_table[jobs[j].1])
    });
    for (&j, v) in todo.iter().zip(fresh) {
        cache
            .known
            .insert((job_nodes[j], codes_of[jobs[j].1].clone()), v);
    }
    let made: Vec<f64> = (0..jobs.len())
        .map(|j| {
            if jobs[j].2.is_finite() {
                jobs[j].2
            } else {
                cache.known[&(job_nodes[j], codes_of[jobs[j].1].clone())]
            }
        })
        .collect();
    (prepared, made)
}

/// Make the clipped triangles of all blocks of one crossed cell for each iso, in block order.
///
/// The corner values of a block come from `uncut_values`. The margins of a block are
/// evaluated 1 time, and only if an iso crosses the block.
///
/// Returns
/// -------
/// One triangle list for each iso, in the order of `isos`.
fn cell_triangles(
    grid: &NodeGrid,
    cc: &CrossedCell,
    prep: &Prepared,
    uncut_values: &[f64],
    isos: &[f64],
    src: &ClipSource,
    table: &CaseTable,
) -> Vec<Vec<ClipTri>> {
    let base = cell_base(grid, cc.cell);
    let origin = grid.point(base[0], base[1], base[2]);
    let points: [[f64; 3]; 8] = std::array::from_fn(|c| corner_point(grid, base, c));
    let crossing = &prep.crossing;
    let local =
        |p: [f64; 3]| -> [f64; 3] { std::array::from_fn(|a| (p[a] - origin[a]) / grid.step[a]) };
    let mut out: Vec<Vec<ClipTri>> = vec![Vec::new(); isos.len()];
    for (sides, slots) in prep.blocks.iter().zip(&prep.uncut) {
        let u: [f64; 8] = slots.map(|slot| uncut_values[slot]);
        if u.iter().any(|x| x.is_nan()) {
            continue;
        }
        // The margins: made at the first iso that crosses the block. `Some(None)` is a NaN.
        let mut margins: Option<Option<Vec<[f64; 8]>>> = None;
        for (slot, &iso) in isos.iter().enumerate() {
            let case = (0..8).fold(0u8, |acc, c| acc | (u8::from(u[c] >= iso) << c));
            if case == 0 || case == 255 {
                continue;
            }
            let found = margins.get_or_insert_with(|| {
                let m: Vec<[f64; 8]> = cc
                    .regions
                    .iter()
                    .map(|&r| std::array::from_fn(|c| (src.margin)(r, points[c], sides)))
                    .collect();
                (!m.iter().flatten().any(|x| x.is_nan())).then_some(m)
            });
            let Some(margins) = found else {
                break;
            };
            // The position of the cut on a cell edge of this block (the function of the kernel).
            let edge_point = |e: usize| -> [f64; 3] {
                let [c0, c1] = EDGE_CORNERS[e];
                let (c0, c1) = (c0 as usize, c1 as usize);
                let t = cut_t(u[c0], u[c1], iso);
                edge_vertex(points[c0], points[c1], e / 4, grid.step[e / 4], t)
            };
            // The clip functions: the faults, then the regions.
            let mut funcs: Vec<Box<dyn Fn([f64; 3]) -> f64 + '_>> = Vec::new();
            for (k, v) in crossing {
                let s = if sides[src.faults[*k]] == Side::Hanging {
                    1.0
                } else {
                    -1.0
                };
                funcs.push(Box::new(move |p| s * trilinear(v, local(p))));
            }
            for m in margins.iter() {
                funcs.push(Box::new(move |p| trilinear(m, local(p))));
            }
            for tri in table.triangles(case) {
                let poly0: Vec<[f64; 3]> = tri.iter().map(|&e| edge_point(e as usize)).collect();
                if poly0[0] == poly0[1] || poly0[1] == poly0[2] || poly0[0] == poly0[2] {
                    continue;
                }
                let mut poly = poly0;
                for g in &funcs {
                    poly = clip_polygon(&poly, g.as_ref());
                    if poly.len() < 3 {
                        break;
                    }
                }
                if poly.len() < 3 {
                    continue;
                }
                let normal = |p: [f64; 3]| -> [f64; 3] {
                    let g = trilinear_gradient(&u, local(p), grid.step);
                    let len = (g[0] * g[0] + g[1] * g[1] + g[2] * g[2]).sqrt();
                    if len.is_finite() && len > 0.0 {
                        g.map(|c| -c / len)
                    } else {
                        [f64::NAN; 3]
                    }
                };
                for i in 1..poly.len() - 1 {
                    let p = [poly[0], poly[i], poly[i + 1]];
                    out[slot].push((p, p.map(normal)));
                }
            }
        }
    }
    out
}

/// Map `f` over `items`, in order. With the feature `parallel`, the thread pool does the work.
fn map_items<C: Sync, T: Send>(
    items: &[C],
    threads: usize,
    f: impl Fn(&C) -> T + Sync + Send,
) -> Vec<T> {
    #[cfg(feature = "parallel")]
    {
        use rayon::prelude::*;
        crate::fault::pool::scoped(threads, || items.par_iter().map(&f).collect())
    }
    #[cfg(not(feature = "parallel"))]
    {
        let _ = threads;
        items.iter().map(f).collect()
    }
}

/// Return the exact bits of a point, with -0.0 equal to 0.0. They are the weld key.
fn point_key(p: [f64; 3]) -> [u64; 3] {
    p.map(|c| (c + 0.0).to_bits())
}

/// Add clipped triangles to `mesh`, in the order given.
///
/// A vertex joins an existing vertex of `mesh` (or of an earlier clip triangle) when the
/// positions are bit equal. The kernel and the clip use the same formula on equal values, so
/// the parts join on the cell edges that no clip cuts.
fn add_triangles(mesh: &mut Mesh, triangles: impl Iterator<Item = ClipTri>) {
    let mut index: HashMap<[u64; 3], u32> = HashMap::new();
    for (i, v) in mesh.vertices.iter().enumerate() {
        index.entry(point_key(*v)).or_insert(i as u32);
    }
    for (p, n) in triangles {
        let ids: [u32; 3] = std::array::from_fn(|i| {
            *index.entry(point_key(p[i])).or_insert_with(|| {
                mesh.vertices.push(p[i]);
                mesh.normals.push(n[i]);
                (mesh.vertices.len() - 1) as u32
            })
        });
        if ids[0] != ids[1] && ids[1] != ids[2] && ids[0] != ids[2] {
            mesh.triangles.push(ids);
        }
    }
}

/// Make the isosurfaces of `values` at each of `isos`, ended exactly at the faults and cuts
/// of `src`.
///
/// For each iso, the kernel makes the mesh with the crossed cells skipped. Then the clip adds
/// the clipped triangles of the crossed cells. The kernel part is empty when an iso is outside
/// the range of the finite node values. The clip part does not use that range: a block of a
/// crossed cell can reach an iso with its forced-side values, so its surface is kept.
///
/// The crossed cells, and the corner values and margins of each block, are made 1 time for
/// all isos. The uncut value of a node with one side vector is made 1 time for all cells.
///
/// Parameters
/// ----------
/// grid : the node grid.
/// values : the feature value at each node, x fastest.
/// isos : the isovalues.
/// src : the fault and cut data.
/// threads : the number of threads for the per-cell work (0 = all cores).
///
/// Returns
/// -------
/// One mesh for each iso, in the order of `isos`. Each mesh is the same for each thread count.
pub fn clip_surfaces(
    grid: &NodeGrid,
    values: &[f64],
    isos: &[f64],
    src: &ClipSource,
    threads: usize,
) -> Vec<Mesh> {
    clip_surfaces_cached(grid, values, isos, src, threads, &mut UncutCache::default())
}

/// Make the isosurfaces as `clip_surfaces` does, and share the uncut values with other clips.
///
/// `cache` must be used only with 1 grid and 1 `ClipSource::uncut`.
pub fn clip_surfaces_cached(
    grid: &NodeGrid,
    values: &[f64],
    isos: &[f64],
    src: &ClipSource,
    threads: usize,
    cache: &mut UncutCache,
) -> Vec<Mesh> {
    let cells = crossed_cells(grid, values, src);
    let n = grid.cell_count();
    let mut crossed = vec![false; n.iter().product()];
    for c in &cells {
        crossed[c.cell] = true;
    }
    let table = CaseTable::new();
    let (prepared, uncut_values) = prepare(grid, values, &cells, src, threads, cache);
    let per_cell = map_items(&prepared, threads, |prep| {
        cell_triangles(
            grid,
            &cells[prep.cell],
            prep,
            &uncut_values,
            isos,
            src,
            &table,
        )
    });
    isos.iter()
        .enumerate()
        .map(|(slot, &iso)| {
            let mut mesh = isosurface(grid, values, iso, &|c| crossed[c]);
            add_triangles(
                &mut mesh,
                per_cell.iter().flat_map(|cell| cell[slot].iter().copied()),
            );
            mesh
        })
        .collect()
}

/// Make the isosurface of `values` at `iso`, ended exactly at the faults and cuts of `src`.
///
/// This is `clip_surfaces` with 1 iso.
///
/// Parameters
/// ----------
/// grid : the node grid.
/// values : the feature value at each node, x fastest.
/// iso : the isovalue.
/// src : the fault and cut data.
/// threads : the number of threads for the per-cell work (0 = all cores).
///
/// Returns
/// -------
/// The mesh. It is the same for each thread count.
pub fn clip_surface(
    grid: &NodeGrid,
    values: &[f64],
    iso: f64,
    src: &ClipSource,
    threads: usize,
) -> Mesh {
    clip_surfaces(grid, values, &[iso], src, threads)
        .pop()
        .unwrap_or_default()
}
