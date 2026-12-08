//! Tests of the instructions that the `Engine` makes from a recipe (spec 017).

#![cfg(feature = "recipe")]

use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::mesh::{BARY_TOL, Order, TetraSupport};
use loop_model_core::mesh::search::Search;

/// Return `n` points in the box (a fixed linear congruential generator), 3 values for each.
fn random_points(n: usize, origin: [f64; 3], size: [f64; 3]) -> Vec<f64> {
    let mut state: u64 = 1;
    (0..3 * n)
        .map(|i| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let unit = (state >> 11) as f64 / (1_u64 << 53) as f64;
            origin[i % 3] + unit * size[i % 3]
        })
        .collect()
}

/// Return the smallest barycentric coordinate of `p` in element `e`.
fn smallest_bary(s: &TetraSupport, e: usize, p: [f64; 3]) -> f64 {
    let v0 = s.nodes()[s.element(e)[0] as usize];
    s.bary_gradients(e)
        .iter()
        .enumerate()
        .map(|(i, g)| {
            let at_v0 = if i == 0 { 1.0 } else { 0.0 };
            (0..3).fold(at_v0, |b, k| b + g[k] * (p[k] - v0[k]))
        })
        .fold(f64::INFINITY, f64::min)
}

/// Check of an assumption of plan D4: `Search::Cells` also locates the elements of a P2 mesh.
#[test]
fn probe_p2_cells_search() {
    let nodes = [5, 7, 4];
    let step = [2.5, 1.25, 4.0];
    let grid = StructuredGrid3D::new([-3.0, 10.0, 100.0], nodes, step);
    let p1 = TetraSupport::from_grid(&grid, Order::P1, None).expect("P1 mesh");
    let p2 = TetraSupport::from_grid(&grid, Order::P2, None).expect("P2 mesh");

    // The corners of the P1 elements and of the P2 elements are the same, in the same order.
    assert_eq!(p1.n_elements(), p2.n_elements());
    for e in 0..p1.n_elements() {
        let corners = |s: &TetraSupport| -> Vec<[f64; 3]> {
            s.element(e)[..4]
                .iter()
                .map(|&n| s.nodes()[n as usize])
                .collect()
        };
        assert_eq!(corners(&p1), corners(&p2), "corners of element {e}");
    }

    let search = Search::Cells {
        origin: grid.origin,
        nsteps_cells: nodes.map(|n| n - 1),
        step_vector: grid.step_vector,
    };
    let size = std::array::from_fn(|k| (nodes[k] - 1) as f64 * step[k]);
    let points = random_points(10_000, grid.origin, size);
    let located = p2.locate_batch(&points);
    let mut same = 0;
    for (i, &p) in points.as_chunks::<3>().0.iter().enumerate() {
        let found = search.locate(&p2, p).expect("point in the box").element;
        if found == located.element[i] as usize {
            same += 1;
        } else {
            let b = smallest_bary(&p2, found, p);
            assert!(
                b >= -BARY_TOL,
                "point {p:?}: element {found} (smallest bary {b}), mesh element {}",
                located.element[i]
            );
        }
    }
    println!(
        "{same} of 10000 points have the element of locate_batch, {} elements",
        p2.n_elements()
    );
}
