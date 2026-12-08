//! Tests of tetrahedral meshes: element search, shape functions and fields.
//! `p1_*` tests use a P1 mesh of 2 x 2 x 2 cells. `p2_*` tests use P2 meshes.

use loop_common_core::mesh::{Order, Orientation, TetraSupport};
use loop_model_core::mesh::field::{FieldEval, TetraField};
use loop_model_core::mesh::search::Search;
use std::collections::HashMap;
use std::sync::Arc;

const MASK_EVEN: [[usize; 4]; 5] = [
    [7, 1, 2, 4],
    [6, 2, 4, 7],
    [5, 1, 4, 7],
    [0, 1, 2, 4],
    [3, 1, 2, 7],
];
const MASK_ODD: [[usize; 4]; 5] = [
    [0, 6, 5, 3],
    [7, 3, 5, 6],
    [4, 0, 5, 6],
    [2, 0, 3, 6],
    [1, 0, 3, 5],
];

fn near(a: &[f64], b: &[f64], tol: f64) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() <= tol)
}

/// A P1 mesh of 2 x 2 x 2 cells of size 1. Node index is `ix + 3 iy + 9 iz`.
fn p1_support() -> TetraSupport {
    let n = 3;
    let mut nodes = Vec::new();
    for k in 0..n {
        for j in 0..n {
            for i in 0..n {
                nodes.push([i as f64, j as f64, k as f64]);
            }
        }
    }
    let mut elements = Vec::new();
    for iz in 0..2 {
        for iy in 0..2 {
            for ix in 0..2 {
                // Corner c of a cell: (c & 1, (c >> 1) & 1, c >> 2).
                let corner =
                    |c: usize| (ix + (c & 1)) + n * (iy + ((c >> 1) & 1)) + n * n * (iz + (c >> 2));
                let mask = if (ix + iy + iz) % 2 == 0 {
                    &MASK_EVEN
                } else {
                    &MASK_ODD
                };
                for t in mask {
                    elements.extend(t.iter().map(|&c| corner(c) as u32));
                }
            }
        }
    }
    TetraSupport::new(Order::P1, nodes, elements, None, Orientation::Any, None)
        .expect("valid P1 mesh")
}

/// The Python search of `p1_support()`: 2 x 2 x 2 cells of size 1.
fn p1_search() -> Search {
    Search::Cells {
        origin: [0.0; 3],
        nsteps_cells: [2; 3],
        step_vector: [1.0; 3],
    }
}

/// The values of `p1_support().locate` in Python: `TetMesh(origin=0, nsteps_cells=[2, 2, 2],
/// step_vector=1).evaluate_shape(points)`, which gives the barycentric coordinates and the element.
/// Run once with the venv python; the numbers are copied here.
#[test]
fn p1_locate_matches_python() {
    let (s, search) = (p1_support(), p1_search());
    let cases: [([f64; 3], usize, [f64; 4]); 5] = [
        ([0.3, 0.2, 0.1], 3, [0.4, 0.3, 0.2, 0.1]),
        // On the face x = 1 of two cells: the cell of the point is the upper one.
        ([1.0, 0.5, 0.5], 8, [0.0, 0.5, 0.0, 0.5]),
        // On the shared faces of the 5 tetrahedra of a cell: the last matching `j`.
        ([0.5, 0.5, 0.5], 0, [0.25, 0.25, 0.25, 0.25]),
        (
            [1.7, 0.4, 1.2],
            25,
            [
                0.14999999999999997,
                0.55,
                0.2500000000000001,
                0.04999999999999999,
            ],
        ),
        ([1.0, 1.0, 1.0], 39, [0.0, 1.0, 0.0, 0.0]),
    ];
    for (p, element, bary) in cases {
        let l = search
            .locate(&s, p)
            .unwrap_or_else(|| panic!("{p:?} is inside"));
        assert_eq!(l.element, element, "{p:?}");
        assert!(near(&l.bary, &bary, 1e-12), "{p:?} {:?}", l.bary);
    }
}

#[test]
fn p1_locate_outside_is_none() {
    let (s, search) = (p1_support(), p1_search());
    assert!(search.locate(&s, [2.5, 0.5, 0.5]).is_none());
    assert!(search.locate(&s, [-0.1, 0.5, 0.5]).is_none());
}

/// Python gives `elements[3] = [0, 1, 3, 9]`, `elements[25] = [23, 11, 13, 19]`.
#[test]
fn p1_elements_follow_the_masks() {
    let s = p1_support();
    assert_eq!(s.n_elements(), 40);
    assert_eq!(s.width(), 4);
    assert_eq!(s.element(3), &[0, 1, 3, 9]);
    assert_eq!(s.element(25), &[23, 11, 13, 19]);
}

fn linear(p: [f64; 3]) -> f64 {
    1.0 + 2.0 * p[0] - 3.0 * p[1] + 0.5 * p[2]
}

#[test]
fn p1_linear_field_is_exact() {
    let s = Arc::new(p1_support());
    let values = s.nodes().iter().map(|&p| linear(p)).collect();
    let f = TetraField {
        support: s,
        search: Arc::new(p1_search()),
        values,
    };
    for p in [
        [0.3, 0.2, 0.1],
        [1.0, 0.5, 0.5],
        [1.7, 0.4, 1.2],
        [0.5, 1.9, 0.3],
    ] {
        assert!((f.value(p) - linear(p)).abs() <= 1e-12, "{p:?}");
        assert!(near(&f.gradient(p), &[2.0, -3.0, 0.5], 1e-12), "{p:?}");
    }
}

#[test]
fn p1_field_outside_is_nan() {
    let s = Arc::new(p1_support());
    let values = s.nodes().iter().map(|&p| linear(p)).collect();
    let f = TetraField {
        support: s,
        search: Arc::new(p1_search()),
        values,
    };
    assert!(f.value([2.5, 0.5, 0.5]).is_nan());
    assert!(f.gradient([2.5, 0.5, 0.5]).iter().all(|g| g.is_nan()));
}

// ---- P2 ----

/// The edge nodes of a P2 element: `e23, e03, e01, e12, e13, e02`.
const EDGES: [[usize; 2]; 6] = [[2, 3], [0, 3], [0, 1], [1, 2], [1, 3], [0, 2]];

/// A P2 mesh from corner points and tetrahedra (corner indices). Edge nodes are shared.
fn p2_support(
    corners: &[[f64; 3]],
    tets: &[[usize; 4]],
    nsteps: [usize; 3],
) -> (TetraSupport, Search) {
    let mut nodes = corners.to_vec();
    let mut edge_ids: HashMap<(usize, usize), u32> = HashMap::new();
    let mut elements = Vec::new();
    for t in tets {
        elements.extend(t.iter().map(|&c| c as u32));
        for e in EDGES {
            let (a, b) = (t[e[0]], t[e[1]]);
            let id = *edge_ids.entry((a.min(b), a.max(b))).or_insert_with(|| {
                nodes.push(std::array::from_fn(|k| {
                    0.5 * (corners[a][k] + corners[b][k])
                }));
                (nodes.len() - 1) as u32
            });
            elements.push(id);
        }
    }
    // Bucket grid of the box of the corners. `nsteps` counts the bucket nodes (Python rule).
    let lo: [f64; 3] =
        std::array::from_fn(|k| corners.iter().map(|c| c[k]).fold(f64::MAX, f64::min));
    let hi: [f64; 3] =
        std::array::from_fn(|k| corners.iter().map(|c| c[k]).fold(f64::MIN, f64::max));
    let cells: [usize; 3] = std::array::from_fn(|k| nsteps[k] - 1);
    let step: [f64; 3] = std::array::from_fn(|k| (hi[k] - lo[k]) / cells[k] as f64);
    let mut starts = vec![0u32];
    let mut items = Vec::new();
    for bz in 0..cells[2] {
        for by in 0..cells[1] {
            for bx in 0..cells[0] {
                let b = [bx, by, bz];
                for (e, t) in tets.iter().enumerate() {
                    // An element is in each bucket that its box touches.
                    let touches = (0..3).all(|k| {
                        let tmin = t.iter().map(|&c| corners[c][k]).fold(f64::MAX, f64::min);
                        let tmax = t.iter().map(|&c| corners[c][k]).fold(f64::MIN, f64::max);
                        tmax >= lo[k] + step[k] * b[k] as f64
                            && tmin <= lo[k] + step[k] * (b[k] + 1) as f64
                    });
                    if touches {
                        items.push(e as u32);
                    }
                }
                starts.push(items.len() as u32);
            }
        }
    }
    let support = TetraSupport::new(Order::P2, nodes, elements, None, Orientation::Any, None)
        .expect("valid P2 mesh");
    let search = Search::Buckets {
        origin: lo,
        nsteps,
        step_vector: step,
        starts,
        items,
    };
    (support, search)
}

fn quadratic(p: [f64; 3]) -> f64 {
    let [x, y, z] = p;
    1.0 + 2.0 * x - y + 0.5 * z + 0.3 * x * x - 0.7 * x * y
        + 0.2 * y * z
        + 0.4 * z * z
        + 0.1 * x * z
}

fn quadratic_gradient(p: [f64; 3]) -> [f64; 3] {
    let [x, y, z] = p;
    [
        2.0 + 0.6 * x - 0.7 * y + 0.1 * z,
        -1.0 - 0.7 * x + 0.2 * z,
        0.5 + 0.2 * y + 0.8 * z + 0.1 * x,
    ]
}

#[test]
fn p2_quadratic_field_is_exact_on_one_element() {
    let corners = [
        [0.0, 0.0, 0.0],
        [2.0, 0.0, 0.0],
        [0.5, 1.5, 0.0],
        [0.3, 0.4, 1.2],
    ];
    let (s, search) = p2_support(&corners, &[[0, 1, 2, 3]], [2, 2, 2]);
    let s = Arc::new(s);
    let values = s.nodes().iter().map(|&p| quadratic(p)).collect();
    let f = TetraField {
        support: s,
        search: Arc::new(search),
        values,
    };
    for w in [
        [0.25, 0.25, 0.25, 0.25],
        [0.1, 0.2, 0.3, 0.4],
        [0.6, 0.1, 0.2, 0.1],
        [0.05, 0.05, 0.4, 0.5],
    ] {
        let p: [f64; 3] = std::array::from_fn(|k| (0..4).map(|i| w[i] * corners[i][k]).sum());
        assert!((f.value(p) - quadratic(p)).abs() <= 1e-12, "{p:?}");
        assert!(near(&f.gradient(p), &quadratic_gradient(p), 1e-12), "{p:?}");
    }
}

fn bary(v: &[[f64; 3]; 4], p: [f64; 3]) -> [f64; 4] {
    let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let det = |a: [f64; 3], b: [f64; 3], c: [f64; 3]| {
        a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
            + a[2] * (b[0] * c[1] - b[1] * c[0])
    };
    let (ab, ac, ad) = (sub(v[1], v[0]), sub(v[2], v[0]), sub(v[3], v[0]));
    let vol = det(ab, ac, ad);
    let ap = sub(p, v[0]);
    let l1 = det(ap, ac, ad) / vol;
    let l2 = det(ab, ap, ad) / vol;
    let l3 = det(ab, ac, ap) / vol;
    [1.0 - l1 - l2 - l3, l1, l2, l3]
}

/// A bucket search finds the element that a scan of all elements finds.
#[test]
fn p2_bucket_search_matches_full_scan() {
    let corners: Vec<[f64; 3]> = (0..8)
        .map(|c| [(c & 1) as f64, ((c >> 1) & 1) as f64, (c >> 2) as f64])
        .collect();
    let (s, search) = p2_support(&corners, &MASK_EVEN, [4, 4, 4]);
    let mut seed = 12345u64;
    let mut next = || {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        0.01 + 0.98 * ((seed >> 11) as f64 / (1u64 << 53) as f64)
    };
    let mut checked = 0;
    for _ in 0..200 {
        let p = [next(), next(), next()];
        let scan: Vec<(usize, [f64; 4])> = MASK_EVEN
            .iter()
            .enumerate()
            .map(|(e, t)| (e, bary(&std::array::from_fn(|i| corners[t[i]]), p)))
            .filter(|(_, b)| b.iter().all(|&c| c >= 0.0))
            .collect();
        // A point near a face has two answers: skip it.
        if scan.len() != 1 || scan[0].1.iter().any(|&c| c < 1e-9) {
            continue;
        }
        let l = search
            .locate(&s, p)
            .unwrap_or_else(|| panic!("{p:?} is inside"));
        assert_eq!(l.element, scan[0].0, "{p:?}");
        assert!(near(&l.bary, &scan[0].1, 1e-12), "{p:?}");
        checked += 1;
    }
    assert!(checked > 150, "{checked}");
}

#[test]
fn p2_locate_outside_is_none() {
    let corners = [
        [0.0, 0.0, 0.0],
        [2.0, 0.0, 0.0],
        [0.5, 1.5, 0.0],
        [0.3, 0.4, 1.2],
    ];
    let (s, search) = p2_support(&corners, &[[0, 1, 2, 3]], [2, 2, 2]);
    assert!(search.locate(&s, [5.0, 5.0, 5.0]).is_none());
    assert!(search.locate(&s, [1.9, 1.4, 1.1]).is_none());
}
