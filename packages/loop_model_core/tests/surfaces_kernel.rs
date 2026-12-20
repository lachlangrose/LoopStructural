//! Tests of the marching cubes kernel, the grids and the choice of the isovalues.

use std::collections::HashMap;

use loop_common_core::bbox::BoundingBox;
use loop_model_core::surfaces::grid::{NodeGrid, cell_centres, surface_grid};
use loop_model_core::surfaces::kernel::{Isovalues, Mesh, choose_values, isosurface};

fn no_skip(_cell: usize) -> bool {
    false
}

/// Make a grid that starts at the origin with the same step on each axis.
fn grid(nodes: [usize; 3], step: f64) -> NodeGrid {
    NodeGrid {
        origin: [0.0; 3],
        step: [step; 3],
        nodes,
    }
}

/// Evaluate `f` at each node of `grid`, x fastest.
fn node_values(grid: &NodeGrid, f: impl Fn([f64; 3]) -> f64) -> Vec<f64> {
    grid.points().into_iter().map(f).collect()
}

/// Count how many triangles use each edge, given by its 2 vertex indices.
fn edge_counts(mesh: &Mesh) -> HashMap<(u32, u32), usize> {
    let mut counts = HashMap::new();
    for t in &mesh.triangles {
        for e in 0..3 {
            let (a, b) = (t[e], t[(e + 1) % 3]);
            *counts.entry((a.min(b), a.max(b))).or_insert(0) += 1;
        }
    }
    counts
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[test]
fn plane_has_exact_height_normals_and_orientation() {
    let g = grid([11, 11, 11], 0.1);
    let values = node_values(&g, |p| p[2]);
    let mesh = isosurface(&g, &values, 0.35, &no_skip);
    assert!(!mesh.triangles.is_empty(), "the plane must give triangles");
    assert_eq!(mesh.vertices.len(), mesh.normals.len());
    for v in &mesh.vertices {
        assert!((v[2] - 0.35).abs() < 1e-12, "vertex z {}", v[2]);
    }
    for n in &mesh.normals {
        assert!(n[0].abs() < 1e-12 && n[1].abs() < 1e-12 && (n[2] + 1.0).abs() < 1e-12);
    }
    for t in &mesh.triangles {
        let [a, b, c] = t.map(|i| mesh.vertices[i as usize]);
        let n = cross(sub(b, a), sub(c, a));
        assert!(n[2] > 0.0, "a triangle does not point to the above side");
    }
}

#[test]
fn sphere_mesh_is_closed() {
    let g = grid([21, 21, 21], 0.1);
    let values = node_values(&g, |p| {
        let d = sub(p, [1.0, 1.0, 1.0]);
        (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
    });
    let mesh = isosurface(&g, &values, 0.6, &no_skip);
    assert!(!mesh.triangles.is_empty(), "the sphere must give triangles");
    for (edge, count) in edge_counts(&mesh) {
        assert_eq!(count, 2, "edge {edge:?} is in {count} triangles");
    }
}

#[test]
fn iso_on_a_node_value_makes_no_duplicate_vertices() {
    let g = grid([11, 11, 11], 0.1);
    let values = node_values(&g, |p| p[2]);
    let iso = values[g.index(0, 0, 3)];
    let mesh = isosurface(&g, &values, iso, &no_skip);
    assert!(!mesh.triangles.is_empty(), "the plane must give triangles");
    for i in 0..mesh.vertices.len() {
        for j in (i + 1)..mesh.vertices.len() {
            let d = sub(mesh.vertices[i], mesh.vertices[j]);
            let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            assert!(dist >= 1e-12, "vertices {i} and {j} are {dist} apart");
        }
    }
}

#[test]
fn nan_node_equals_skipping_the_cells_around_it() {
    let g = grid([11, 11, 11], 0.1);
    let clean = node_values(&g, |p| p[2]);
    let mut with_nan = clean.clone();
    with_nan[g.index(5, 5, 5)] = f64::NAN;
    let iso = 0.45;
    let full = isosurface(&g, &clean, iso, &no_skip);
    let cx = g.cell_count();
    let around = |cell: usize| {
        let (i, j, k) = (cell % cx[0], (cell / cx[0]) % cx[1], cell / (cx[0] * cx[1]));
        (4..=5).contains(&i) && (4..=5).contains(&j) && (4..=5).contains(&k)
    };
    let skipped = isosurface(&g, &clean, iso, &around);
    let masked = isosurface(&g, &with_nan, iso, &no_skip);
    assert!(
        masked.triangles.len() < full.triangles.len(),
        "the NaN node must remove triangles"
    );
    assert!(!masked.triangles.is_empty());
    assert_eq!(masked, skipped);
}

#[test]
fn iso_above_the_maximum_gives_an_empty_mesh() {
    let g = grid([5, 5, 5], 1.0);
    let values = node_values(&g, |p| p[2]);
    let mesh = isosurface(&g, &values, 10.0, &no_skip);
    assert!(mesh.vertices.is_empty() && mesh.normals.is_empty() && mesh.triangles.is_empty());
}

#[test]
fn same_call_gives_equal_meshes() {
    let g = grid([11, 11, 11], 0.1);
    let values = node_values(&g, |p| (p[0] * 3.0).sin() + p[1] * p[2]);
    let a = isosurface(&g, &values, 0.4, &no_skip);
    let b = isosurface(&g, &values, 0.4, &no_skip);
    assert!(!a.triangles.is_empty());
    assert_eq!(a, b);
}

/// Quantise a point so that it can be a map key.
fn key(p: [f64; 3]) -> [i64; 3] {
    p.map(|v| (v * 1e6).round() as i64)
}

#[test]
fn shared_face_has_no_open_edge_for_all_sign_patterns() {
    // 2 cells that share the face x = 1. All 2^12 node patterns include all 256 x 256
    // sign patterns of the 2 cells that agree on the 4 shared nodes.
    let g = grid([3, 2, 2], 1.0);
    let on_face = |p: [f64; 3]| (p[0] - 1.0).abs() < 1e-9;
    let on_outer = |a: [f64; 3], b: [f64; 3]| {
        (1..3).any(|ax| {
            [0.0, 1.0]
                .iter()
                .any(|w| (a[ax] - w).abs() < 1e-9 && (b[ax] - w).abs() < 1e-9)
        })
    };
    for bits in 0u32..(1 << 12) {
        let values: Vec<f64> = (0..12)
            .map(|n| if bits >> n & 1 == 1 { 1.0 } else { 0.0 })
            .collect();
        let mesh = isosurface(&g, &values, 0.5, &no_skip);
        let mut counts: HashMap<([i64; 3], [i64; 3]), usize> = HashMap::new();
        for t in &mesh.triangles {
            for e in 0..3 {
                let a = mesh.vertices[t[e] as usize];
                let b = mesh.vertices[t[(e + 1) % 3] as usize];
                if on_face(a) && on_face(b) && !on_outer(a, b) {
                    let (ka, kb) = (key(a), key(b));
                    *counts.entry((ka.min(kb), ka.max(kb))).or_insert(0) += 1;
                }
            }
        }
        for (edge, count) in counts {
            assert!(
                count >= 2,
                "pattern {bits:#x}: open edge {edge:?} ({count})"
            );
        }
    }
}

#[test]
fn surface_grid_fills_the_box() {
    let b = BoundingBox::new([0.0; 3], [10.0, 20.0, 5.0]).unwrap();
    let g = surface_grid(&b, [11, 21, 6]).unwrap();
    assert_eq!(g.nodes, [11, 21, 6]);
    assert_eq!(g.origin, [0.0; 3]);
    for step in &g.step {
        assert!((step - 1.0).abs() < 1e-12);
    }
    assert!(surface_grid(&b, [1, 5, 5]).is_err());
}

#[test]
fn cell_centres_are_in_the_middle_of_the_cells() {
    let b = BoundingBox::new([0.0; 3], [10.0, 20.0, 5.0]).unwrap();
    let (centres, size) = cell_centres(&b, [10, 20, 5]).unwrap();
    assert_eq!(centres.len(), 1000);
    assert_eq!(size, [1.0, 1.0, 1.0]);
    assert_eq!(centres[0], [0.5, 0.5, 0.5]);
    assert_eq!(centres[1], [1.5, 0.5, 0.5]);
    assert_eq!(centres[10], [0.5, 1.5, 0.5]);
    assert_eq!(centres[200], [0.5, 0.5, 1.5]);
    assert!(cell_centres(&b, [10, 0, 5]).is_err());
}

fn values_with_nan() -> Vec<f64> {
    let mut v: Vec<f64> = (0..=10).map(f64::from).collect();
    v.insert(3, f64::NAN);
    v.push(f64::NAN);
    v
}

#[test]
fn choose_values_follows_python() {
    let v = values_with_nan();
    assert_eq!(choose_values(&v, &Isovalues::Mean), vec![5.0]);
    let got = choose_values(&v, &Isovalues::Count(5));
    let want = [0.5, 2.75, 5.0, 7.25, 9.5];
    assert_eq!(got.len(), 5);
    for (a, b) in got.iter().zip(want) {
        assert!((a - b).abs() < 1e-12, "{a} != {b}");
    }
    let one = choose_values(&v, &Isovalues::Count(1));
    assert_eq!(one.len(), 1);
    assert!((one[0] - 0.5).abs() < 1e-12);
    let given = vec![1.5, 2.5];
    assert_eq!(choose_values(&v, &Isovalues::Values(given.clone())), given);
}
