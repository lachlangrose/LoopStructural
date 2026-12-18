//! The crossed cells and the clip of a surface at a fault or a cut (FR-006, plan D5).
//!
//! The tests use a `ClipSource` of closures. No model is built.

use std::collections::HashMap;

use loop_model_core::fault::Side;
use loop_model_core::surfaces::clip::{
    ClipSource, MarginFn, UncutCache, clip_surface, clip_surfaces, clip_surfaces_cached,
    crossed_cells,
};
use loop_model_core::surfaces::grid::NodeGrid;
use loop_model_core::surfaces::kernel::Mesh;

/// The grid of all tests: 21 nodes on each axis, step 0.05. The origin is moved so that the
/// planes of the tests (x = 0.5, z = 0.5, z = 0.35) are inside the cells, not on the nodes.
fn grid() -> NodeGrid {
    NodeGrid {
        origin: [-0.012, -0.007, -0.003],
        step: [0.05; 3],
        nodes: [21; 3],
    }
}

/// The throw of the fault x = 0.5: the uncut value is `z + 0.1` on the hanging side. With
/// `support_edge`, the fault has no value (and no throw) for y > 0.6.
fn throw(p: [f64; 3], support_edge: bool) -> f64 {
    if p[0] > 0.5 && !(support_edge && p[1] > 0.6) {
        0.1
    } else {
        0.0
    }
}

/// Run `f` with the grid, the node values and the source of the fault x = 0.5.
fn with_fault<R>(support_edge: bool, f: impl FnOnce(&NodeGrid, &[f64], &ClipSource) -> R) -> R {
    let grid = grid();
    let points = grid.points();
    let fault_values: Vec<f64> = points
        .iter()
        .map(|p| {
            if support_edge && p[1] > 0.6 {
                f64::NAN
            } else {
                p[0] - 0.5
            }
        })
        .collect();
    let values: Vec<f64> = points
        .iter()
        .map(|p| p[2] + throw(*p, support_edge))
        .collect();
    let uncut = move |p: [f64; 3], sides: &[Side]| match sides[0] {
        Side::Hanging => p[2] + 0.1,
        Side::Foot => p[2],
        _ => p[2] + throw(p, support_edge),
    };
    let margin = |_r: usize, _p: [f64; 3], _s: &[Side]| 1.0;
    let src = ClipSource {
        free_is_value: false,
        faults: vec![0],
        fault_values: vec![fault_values],
        regions: 0,
        uncut: &uncut,
        margin: &margin,
        chain_len: 1,
        epsilon: 1e-9,
    };
    f(&grid, &values, &src)
}

/// Make the mesh of the fault x = 0.5 at iso 0.45.
fn fault_mesh(support_edge: bool, threads: usize) -> Mesh {
    with_fault(support_edge, |grid, values, src| {
        clip_surface(grid, values, 0.45, src, threads)
    })
}

/// The x range of the column of the cells that the fault x = 0.5 crosses.
const COLUMN: (f64, f64) = (0.488, 0.538);

#[test]
fn crossed_cells_has_a_cell_for_fault_0() {
    let cells = with_fault(false, crossed_cells);
    assert!(
        cells.iter().any(|c| c.faults.contains(&0)),
        "no crossed cell with fault 0"
    );
    assert!(
        cells.windows(2).all(|w| w[0].cell < w[1].cell),
        "not in index order"
    );
}

#[test]
fn fault_clip_has_no_triangle_over_the_fault() {
    let mesh = fault_mesh(false, 1);
    assert!(!mesh.triangles.is_empty(), "empty mesh");
    for t in &mesh.triangles {
        let g: Vec<f64> = t
            .iter()
            .map(|&i| mesh.vertices[i as usize][0] - 0.5)
            .collect();
        let positive = g.iter().any(|&v| v > 1e-9);
        let negative = g.iter().any(|&v| v < -1e-9);
        assert!(!(positive && negative), "triangle over the fault: {g:?}");
    }
}

#[test]
fn fault_clip_vertices_lie_on_the_fault_in_two_parts() {
    let mesh = fault_mesh(false, 1);
    // A vertex inside the column, not on a cell plane, is a clip vertex.
    let clip: Vec<[f64; 3]> = mesh
        .vertices
        .iter()
        .copied()
        .filter(|v| v[0] > COLUMN.0 + 1e-9 && v[0] < COLUMN.1 - 1e-9)
        .collect();
    assert!(!clip.is_empty(), "no clip vertex");
    for v in &clip {
        assert!(
            (v[0] - 0.5).abs() < 1e-12,
            "clip vertex off the fault: {v:?}"
        );
        let hanging = (v[2] - 0.35).abs() < 1e-9;
        let foot = (v[2] - 0.45).abs() < 1e-9;
        assert!(hanging || foot, "clip vertex in no part: {v:?}");
    }
    assert!(
        clip.iter().any(|v| (v[2] - 0.35).abs() < 1e-9),
        "no hanging part"
    );
    assert!(
        clip.iter().any(|v| (v[2] - 0.45).abs() < 1e-9),
        "no foot part"
    );
}

/// The boundary edges of a mesh, as pairs of welded vertex points.
fn boundary_edges(mesh: &Mesh) -> Vec<([f64; 3], [f64; 3])> {
    let key = |v: [f64; 3]| v.map(|c| (c * 1e7).round() as i64);
    let mut id: HashMap<[i64; 3], usize> = HashMap::new();
    let mut weld = |i: u32| {
        let n = id.len();
        *id.entry(key(mesh.vertices[i as usize])).or_insert(n)
    };
    let mut count: HashMap<(usize, usize), (usize, u32, u32)> = HashMap::new();
    for t in &mesh.triangles {
        for e in 0..3 {
            let (a, b) = (t[e], t[(e + 1) % 3]);
            let (wa, wb) = (weld(a), weld(b));
            if wa == wb {
                continue;
            }
            let entry = count.entry((wa.min(wb), wa.max(wb))).or_insert((0, a, b));
            entry.0 += 1;
        }
    }
    count
        .values()
        .filter(|(n, _, _)| *n == 1)
        .map(|&(_, a, b)| (mesh.vertices[a as usize], mesh.vertices[b as usize]))
        .collect()
}

#[test]
fn surface_joins_where_the_fault_support_ends() {
    let mesh = fault_mesh(true, 1);
    assert!(!mesh.triangles.is_empty(), "empty mesh");
    assert!(
        mesh.vertices.iter().any(|v| v[1] > 0.7),
        "no surface beyond the support"
    );
    let g = grid();
    let low = g.origin;
    let high = g.point(20, 20, 20);
    for (a, b) in boundary_edges(&mesh) {
        if a[1] > 0.7 && b[1] > 0.7 {
            let on_box_face = (0..3).any(|k| {
                [low[k], high[k]]
                    .iter()
                    .any(|&w| (a[k] - w).abs() < 1e-9 && (b[k] - w).abs() < 1e-9)
            });
            assert!(on_box_face, "boundary edge inside the box: {a:?} {b:?}");
        }
    }
}

#[test]
fn flat_cut_ends_the_surface_at_the_cut() {
    let grid = grid();
    let points = grid.points();
    // The feature is NaN where the region does not hold (z > 0.5).
    let values: Vec<f64> = points
        .iter()
        .map(|p| if p[2] <= 0.5 { p[0] } else { f64::NAN })
        .collect();
    let uncut = |p: [f64; 3], _s: &[Side]| p[0];
    let margin = |_r: usize, p: [f64; 3], _s: &[Side]| 0.5 - p[2];
    let src = ClipSource {
        free_is_value: false,
        faults: vec![],
        fault_values: vec![],
        regions: 1,
        uncut: &uncut,
        margin: &margin,
        chain_len: 0,
        epsilon: 1e-9,
    };
    let mesh = clip_surface(&grid, &values, 0.3, &src, 1);
    assert!(!mesh.triangles.is_empty(), "empty mesh");
    let top = mesh.vertices.iter().map(|v| v[2]).fold(f64::MIN, f64::max);
    assert!((top - 0.5).abs() < 1e-12, "the mesh ends at z = {top}");
    assert!(
        mesh.vertices.iter().all(|v| v[2] <= 0.5 + 1e-12),
        "vertex above the cut"
    );
}

#[test]
fn clip_is_equal_for_one_and_four_threads() {
    assert_eq!(fault_mesh(false, 1), fault_mesh(false, 4));
}

#[test]
fn clip_keeps_a_surface_that_exists_only_in_crossed_cells() {
    let grid = grid();
    let points = grid.points();
    // The node values (free sides) are at most 0.3, so they do not reach iso 0.45.
    let values: Vec<f64> = points.iter().map(|p| 0.3 * p[2]).collect();
    let fault_values: Vec<f64> = points.iter().map(|p| p[0] - 0.5).collect();
    // The forced-side values of the blocks reach iso 0.45 at z = 0.35 (hanging) and z = 0.45 (foot).
    let uncut = |p: [f64; 3], sides: &[Side]| match sides[0] {
        Side::Hanging => p[2] + 0.1,
        _ => p[2],
    };
    let margin = |_r: usize, _p: [f64; 3], _s: &[Side]| 1.0;
    let src = ClipSource {
        free_is_value: false,
        faults: vec![0],
        fault_values: vec![fault_values],
        regions: 0,
        uncut: &uncut,
        margin: &margin,
        chain_len: 1,
        epsilon: 1e-9,
    };
    let mesh = clip_surface(&grid, &values, 0.45, &src, 1);
    assert!(!mesh.triangles.is_empty(), "empty mesh");
    for v in &mesh.vertices {
        let hanging = (v[2] - 0.35).abs() < 1e-9 && v[0] >= 0.5 - 1e-12;
        let foot = (v[2] - 0.45).abs() < 1e-9 && v[0] <= 0.5 + 1e-12;
        assert!(hanging || foot, "vertex on the wrong side: {v:?}");
    }
}

/// The isos of the tests of `clip_surfaces`. The iso 0.45 and the iso 0.2 cross the crossed
/// cells (the faulted column). The iso 5.0 crosses no cell.
const ISOS: [f64; 4] = [0.45, 5.0, 0.2, 0.35];

#[test]
fn clip_surfaces_equals_one_clip_for_each_iso() {
    for support_edge in [false, true] {
        with_fault(support_edge, |grid, values, src| {
            let single: Vec<String> = ISOS
                .iter()
                .map(|&iso| format!("{:?}", clip_surface(grid, values, iso, src, 1)))
                .collect();
            assert!(
                single[0].contains("triangles: [["),
                "the iso 0.45 has no triangle"
            );
            for threads in [1, 4] {
                let many: Vec<String> = clip_surfaces(grid, values, &ISOS, src, threads)
                    .iter()
                    .map(|m| format!("{m:?}"))
                    .collect();
                assert_eq!(many, single, "{threads} threads, edge {support_edge}");
            }
            // The iso 5.0 gives an empty mesh.
            assert!(
                clip_surfaces(grid, values, &[5.0], src, 1)[0]
                    .triangles
                    .is_empty()
            );
        });
    }
}

#[test]
fn clip_surfaces_evaluates_each_corner_one_time() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let grid = grid();
    let points = grid.points();
    let values: Vec<f64> = points.iter().map(|p| p[2] + throw(*p, false)).collect();
    let fault_values: Vec<f64> = points.iter().map(|p| p[0] - 0.5).collect();
    let calls = AtomicUsize::new(0);
    let uncut = |p: [f64; 3], sides: &[Side]| {
        calls.fetch_add(1, Ordering::Relaxed);
        match sides[0] {
            Side::Hanging => p[2] + 0.1,
            _ => p[2],
        }
    };
    let margin = |_r: usize, _p: [f64; 3], _s: &[Side]| 1.0;
    let src = ClipSource {
        free_is_value: false,
        faults: vec![0],
        fault_values: vec![fault_values],
        regions: 0,
        uncut: &uncut,
        margin: &margin,
        chain_len: 1,
        epsilon: 1e-9,
    };
    clip_surfaces(&grid, &values, &ISOS[..1], &src, 1);
    let one = calls.swap(0, Ordering::Relaxed);
    clip_surfaces(&grid, &values, &ISOS, &src, 1);
    let four = calls.load(Ordering::Relaxed);
    assert!(one > 0);
    assert_eq!(one, four, "more evaluations for more isos");
}

#[test]
fn shared_uncut_cache_and_free_node_values_do_not_change_the_meshes() {
    let plain = with_fault(false, |grid, values, src| {
        clip_surfaces(grid, values, &[0.45, 0.25], src, 1)
    });
    // Two clips share one cache. The second clip takes all uncut values from it.
    let (first, second) = with_fault(false, |grid, values, src| {
        let mut cache = UncutCache::default();
        let first = clip_surfaces_cached(grid, values, &[0.45, 0.25], src, 1, &mut cache);
        let second = clip_surfaces_cached(grid, values, &[0.45, 0.25], src, 1, &mut cache);
        (first, second)
    });
    assert_eq!(first, plain, "the first clip with a cache is not the same");
    assert_eq!(second, plain, "the clip with a used cache is not the same");
    // The uncut value at free sides is the node value: the flag changes no mesh.
    let mut flagged = plain.clone();
    with_fault(false, |grid, values, src| {
        let src = ClipSource {
            free_is_value: true,
            faults: src.faults.clone(),
            fault_values: src.fault_values.clone(),
            regions: src.regions,
            uncut: src.uncut,
            margin: src.margin,
            chain_len: src.chain_len,
            epsilon: src.epsilon,
        };
        flagged = clip_surfaces(grid, values, &[0.45, 0.25], &src, 1);
    });
    assert_eq!(flagged, plain, "the flag changes a mesh");
}

/// The source of the one-cell tests below: the fault x = 0.5 crosses the cell, the uncut value
/// is z, and the margin of the only region is `margin`.
fn one_cell_source<'a>(
    grid: &NodeGrid,
    uncut: &'a (dyn Fn([f64; 3], &[Side]) -> f64 + Sync),
    margin: &'a MarginFn<'a>,
) -> ClipSource<'a> {
    ClipSource {
        free_is_value: false,
        faults: vec![0],
        fault_values: vec![grid.points().iter().map(|p| p[0] - 0.5).collect()],
        regions: 1,
        uncut,
        margin,
        chain_len: 1,
        epsilon: 1e-9,
    }
}

/// A fault crosses a cell where one corner of the feature has no value, because the margin of
/// its only region is NaN there. The kernel masks such a cell. The clip must give no triangle
/// too (plan D5 rule 2: a candidate with no crossing region gives no triangle; rule 4: a NaN
/// margin gives no triangle).
#[test]
fn fault_crossed_cell_with_nan_margin_gives_no_triangle() {
    let one = NodeGrid {
        origin: [0.0; 3],
        step: [1.0; 3],
        nodes: [2; 3],
    };
    let values: Vec<f64> = one
        .points()
        .iter()
        .enumerate()
        .map(|(i, p)| if i == 0 { f64::NAN } else { p[2] })
        .collect();
    let uncut = |p: [f64; 3], _s: &[Side]| p[2];
    let margin = |_r: usize, p: [f64; 3], _s: &[Side]| {
        if p == [0.0, 0.0, 0.0] { f64::NAN } else { 1.0 }
    };
    let src = one_cell_source(&one, &uncut, &margin);
    let mesh = clip_surface(&one, &values, 0.5, &src, 1);
    assert!(
        mesh.triangles.is_empty(),
        "{} triangles in a masked cell",
        mesh.triangles.len()
    );
}

/// A fault crosses a cell that is fully outside the only region of the feature: all node
/// values are NaN and the margin is -1 at each corner. The uncut field z crosses the iso, but
/// the feature has no value in the cell, so the clip must give no triangle.
#[test]
fn fault_crossed_cell_fully_outside_the_region_gives_no_triangle() {
    let one = NodeGrid {
        origin: [0.0; 3],
        step: [1.0; 3],
        nodes: [2; 3],
    };
    let values = vec![f64::NAN; one.points().len()];
    let uncut = |p: [f64; 3], _s: &[Side]| p[2];
    let margin = |_r: usize, _p: [f64; 3], _s: &[Side]| -1.0;
    let src = one_cell_source(&one, &uncut, &margin);
    let mesh = clip_surface(&one, &values, 0.5, &src, 1);
    assert!(
        mesh.triangles.is_empty(),
        "{} triangles outside the region",
        mesh.triangles.len()
    );
}
