//! Tests: the split-grid mesh equals the Python reference mesh.

mod common;

use loop_common_core::{MeshError, NO_NEIGHBOUR, Order, StructuredGrid3D, TetraSupport};
use serde_json::Value;

/// Read an array of 3 numbers.
fn vec3(v: &Value) -> [f64; 3] {
    let a = v.as_array().expect("array");
    [
        a[0].as_f64().unwrap(),
        a[1].as_f64().unwrap(),
        a[2].as_f64().unwrap(),
    ]
}

/// Read an array of unsigned integers.
fn ints(v: &Value) -> Vec<i64> {
    v.as_array()
        .expect("array")
        .iter()
        .map(|x| x.as_i64().unwrap())
        .collect()
}

/// Return true when `a` equals `b` to a relative difference of 1e-12.
fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-12 * b.abs().max(1.0)
}

fn grid_of(g: &Value) -> StructuredGrid3D {
    let n = ints(&g["nsteps"]);
    StructuredGrid3D {
        origin: vec3(&g["origin"]),
        nsteps: [n[0] as usize, n[1] as usize, n[2] as usize],
        step_vector: vec3(&g["step_vector"]),
    }
}

/// Compare the nodes and the elements of a mesh with a reference block.
fn check_nodes_elements(mesh: &TetraSupport, block: &Value, label: &str) {
    let nodes = block["nodes"].as_array().unwrap();
    assert_eq!(mesh.n_nodes(), nodes.len(), "{label}: node count");
    for (i, n) in nodes.iter().enumerate() {
        let r = vec3(n);
        let m = mesh.nodes()[i];
        for (k, rk) in r.iter().enumerate() {
            assert!(close(m[k], *rk), "{label}: node {i} axis {k}");
        }
    }
    let elems = block["elements"].as_array().unwrap();
    assert_eq!(mesh.n_elements(), elems.len(), "{label}: element count");
    for (e, row) in elems.iter().enumerate() {
        let r: Vec<u32> = ints(row).iter().map(|&x| x as u32).collect();
        assert_eq!(mesh.element(e), r.as_slice(), "{label}: element {e}");
    }
}

#[test]
fn split_grid_equals_reference() {
    let reference = common::load_reference();
    let grids = reference["grids"].as_array().unwrap();
    assert_eq!(grids.len(), 5);
    for g in grids {
        let name = g["name"].as_str().unwrap();
        let grid = grid_of(g);

        // P1 mesh.
        let label = format!("{name} P1");
        let mesh = TetraSupport::from_grid(&grid, Order::P1, None).expect("P1 mesh");
        let p1 = &g["p1"];
        check_nodes_elements(&mesh, p1, &label);

        // Neighbour rows are compared as sorted sets (OP4).
        for (e, row) in p1["neighbours"].as_array().unwrap().iter().enumerate() {
            let mut r: Vec<u32> = ints(row)
                .iter()
                .map(|&x| if x < 0 { NO_NEIGHBOUR } else { x as u32 })
                .collect();
            r.sort_unstable();
            let mut m = mesh.neighbours(e).to_vec();
            m.sort_unstable();
            assert_eq!(m, r, "{label}: neighbours of element {e}");
        }

        let faces = mesh.faces();
        let pairs = p1["pairs"].as_array().unwrap();
        let fnodes = p1["face_nodes"].as_array().unwrap();
        let fnorm = p1["face_normals"].as_array().unwrap();
        assert_eq!(faces.pairs.len(), pairs.len(), "{label}: pair count");
        assert_eq!(faces.nodes.len(), fnodes.len(), "{label}: face count");
        assert_eq!(faces.normals.len(), fnorm.len(), "{label}: normal count");
        for (i, p) in pairs.iter().enumerate() {
            let r = ints(p);
            assert_eq!(
                faces.pairs[i],
                [r[0] as u32, r[1] as u32],
                "{label}: pair {i}"
            );
        }
        // Python orders the nodes of a face by an unstable numpy tie-break.
        // Compare the nodes as a set and the normal up to sign.
        // The pairs stay an exact comparison.
        for (i, n) in fnodes.iter().enumerate() {
            let r = ints(n);
            let mut want = [r[0] as u32, r[1] as u32, r[2] as u32];
            let mut got = faces.nodes[i];
            want.sort_unstable();
            got.sort_unstable();
            assert_eq!(got, want, "{label}: face nodes {i}");
        }
        for (i, n) in fnorm.iter().enumerate() {
            let r = vec3(n);
            let same = (0..3).all(|k| close(faces.normals[i][k], r[k]));
            let flipped = (0..3).all(|k| close(faces.normals[i][k], -r[k]));
            assert!(same || flipped, "{label}: normal {i}");
        }

        // P2 mesh.
        let label = format!("{name} P2");
        let mesh = TetraSupport::from_grid(&grid, Order::P2, None).expect("P2 mesh");
        check_nodes_elements(&mesh, &g["p2"], &label);
    }
}

#[test]
fn bad_grid_is_rejected() {
    let bad = |nsteps: [usize; 3], step: [f64; 3]| {
        let grid = StructuredGrid3D {
            origin: [0.0; 3],
            nsteps,
            step_vector: step,
        };
        TetraSupport::from_grid(&grid, Order::P1, None)
    };
    assert!(matches!(
        bad([1, 3, 3], [1.0; 3]),
        Err(MeshError::BadGrid { .. })
    ));
    assert!(matches!(
        bad([3, 3, 3], [1.0, 0.0, 1.0]),
        Err(MeshError::BadGrid { .. })
    ));
}

#[test]
fn thin_grid_builds() {
    let grid = StructuredGrid3D {
        origin: [0.0; 3],
        nsteps: [9, 9, 3],
        step_vector: [1.0, 1.0, 0.001],
    };
    let mesh = TetraSupport::from_grid(&grid, Order::P1, None).expect("thin mesh");
    assert_eq!(mesh.n_elements(), 5 * 8 * 8 * 2);
}

#[test]
fn quality_report_has_one_entry_per_element() {
    let grid = StructuredGrid3D {
        origin: [0.0; 3],
        nsteps: [5, 5, 5],
        step_vector: [1.0; 3],
    };
    let mesh = TetraSupport::from_grid(&grid, Order::P1, None).expect("unit mesh");
    let report = mesh.quality();
    assert_eq!(report.elements.len(), mesh.n_elements());
}
