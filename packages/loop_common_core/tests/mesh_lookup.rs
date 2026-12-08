//! Tests of the element lookup against the brute-force check (FR-002, FR-003; SC-004).

mod common;

use common::{Rng, fixture_text, rotate_xy};
use loop_common_core::{
    BARY_TOL, Located, NO_ELEMENT, Order, Orientation, StructuredGrid3D, TetgenSource,
    TetraSupport, read_tetgen,
};

/// The number of random points for each mesh.
fn n_points() -> usize {
    if cfg!(debug_assertions) {
        100_000
    } else {
        1_000_000
    }
}

/// The largest number of element tests that the brute-force check may do for one mesh.
const BRUTE_BUDGET: usize = 300_000_000;

/// A mesh as plain arrays, so that it can be turned and made again.
struct Raw {
    order: Order,
    nodes: Vec<[f64; 3]>,
    elements: Vec<u32>,
}

impl Raw {
    fn of(mesh: &TetraSupport) -> Raw {
        Raw {
            order: mesh.order(),
            nodes: mesh.nodes().to_vec(),
            elements: (0..mesh.n_elements())
                .flat_map(|e| mesh.element(e).to_vec())
                .collect(),
        }
    }

    fn build(&self) -> TetraSupport {
        TetraSupport::new(
            self.order,
            self.nodes.clone(),
            self.elements.clone(),
            None,
            Orientation::Any,
            None,
        )
        .expect("mesh")
    }

    /// Return the same mesh with every node turned by 45 degrees.
    fn turned(&self) -> Raw {
        Raw {
            order: self.order,
            nodes: self.nodes.iter().map(|&p| rotate_xy(p, 45.0)).collect(),
            elements: self.elements.clone(),
        }
    }
}

fn grid_mesh(origin: [f64; 3], nsteps: [usize; 3], step: [f64; 3], order: Order) -> TetraSupport {
    let grid = StructuredGrid3D {
        origin,
        nsteps,
        step_vector: step,
    };
    TetraSupport::from_grid(&grid, order, None).expect("grid mesh")
}

fn unit() -> TetraSupport {
    grid_mesh([0.0; 3], [5, 5, 5], [1.0; 3], Order::P1)
}

fn thin() -> TetraSupport {
    grid_mesh([0.0; 3], [9, 9, 3], [1.0, 1.0, 0.001], Order::P1)
}

fn big() -> TetraSupport {
    grid_mesh([0.0; 3], [21, 21, 21], [1.0; 3], Order::P1)
}

fn aniso() -> TetraSupport {
    grid_mesh([10.0, -3.0, 2.0], [7, 5, 4], [0.5, 2.0, 1.5], Order::P2)
}

fn fixture() -> TetraSupport {
    let node = fixture_text("box.node");
    let ele = fixture_text("box.ele");
    read_tetgen(
        TetgenSource {
            name: "box.node",
            text: &node,
        },
        TetgenSource {
            name: "box.ele",
            text: &ele,
        },
        None,
        Order::P1,
        None,
    )
    .expect("fixture mesh")
}

/// Return the box of the nodes, enlarged by 10 percent.
fn enlarged_box(nodes: &[[f64; 3]]) -> ([f64; 3], [f64; 3]) {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for p in nodes {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    for k in 0..3 {
        let pad = 0.05 * (hi[k] - lo[k]);
        lo[k] -= pad;
        hi[k] += pad;
    }
    (lo, hi)
}

/// Make random points (flat array) in the enlarged box of the nodes.
fn random_points(nodes: &[[f64; 3]], seed: u64) -> Vec<f64> {
    let (lo, hi) = enlarged_box(nodes);
    let mut rng = Rng::new(seed);
    let mut out = Vec::with_capacity(3 * n_points());
    for _ in 0..n_points() {
        for k in 0..3 {
            out.push(lo[k] + (hi[k] - lo[k]) * rng.next_f64());
        }
    }
    out
}

/// The barycentric coordinates of `p` in the first 4 corners of element `e` (Cramer's rule).
fn explicit_bary(mesh: &TetraSupport, e: usize, p: [f64; 3]) -> [f64; 4] {
    let c: Vec<[f64; 3]> = mesh.element(e)[..4]
        .iter()
        .map(|&i| mesh.nodes()[i as usize])
        .collect();
    let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let det = |a: [f64; 3], b: [f64; 3], d: [f64; 3]| {
        a[0] * (b[1] * d[2] - b[2] * d[1]) - a[1] * (b[0] * d[2] - b[2] * d[0])
            + a[2] * (b[0] * d[1] - b[1] * d[0])
    };
    let (a, b, d) = (sub(c[1], c[0]), sub(c[2], c[0]), sub(c[3], c[0]));
    let v = det(a, b, d);
    let q = sub(p, c[0]);
    let l1 = det(q, b, d) / v;
    let l2 = det(a, q, d) / v;
    let l3 = det(a, b, q) / v;
    [1.0 - l1 - l2 - l3, l1, l2, l3]
}

/// The lowest element that holds `p`, found with an explicit loop.
fn explicit_first(mesh: &TetraSupport, p: [f64; 3]) -> Option<usize> {
    (0..mesh.n_elements()).find(|&e| explicit_bary(mesh, e, p).iter().all(|&b| b >= -BARY_TOL))
}

/// Check one point of a batch against `locate` and, if `brute`, against the brute-force check.
fn check_point(mesh: &TetraSupport, res: &Located, i: usize, p: [f64; 3], brute: bool) {
    let single = mesh.locate(p);
    match single {
        Some(loc) => {
            assert_eq!(res.element[i] as usize, loc.element, "point {i}");
            assert_eq!(res.bary[i], loc.bary, "point {i}");
            for &b in &loc.bary {
                assert!((-1e-9..=1.0 + 1e-9).contains(&b), "point {i}: bary {b}");
            }
        }
        None => {
            assert_eq!(res.element[i], NO_ELEMENT, "point {i}");
            assert!(res.bary[i].iter().all(|b| b.is_nan()), "point {i}");
        }
    }
    if brute {
        let reference = mesh.locate_brute_force(p);
        match (single, reference) {
            (None, None) => {}
            (Some(a), Some(b)) => {
                assert_eq!(a.element, b.element, "point {i}: element");
                for k in 0..4 {
                    assert!((a.bary[k] - b.bary[k]).abs() <= 1e-12, "point {i}: bary");
                }
            }
            (a, b) => panic!("point {i}: locate {a:?}, brute force {b:?}"),
        }
    }
}

/// Run the random-point check on one mesh.
fn check_random(mesh: &TetraSupport, seed: u64) {
    let points = random_points(mesh.nodes(), seed);
    let res = mesh.locate_batch(&points);
    let n = points.len() / 3;
    assert_eq!(res.element.len(), n);
    assert_eq!(res.bary.len(), n);
    // The brute-force check is slow for big meshes: test a sample of the points.
    let stride = (n * mesh.n_elements()).div_ceil(BRUTE_BUDGET).max(1);
    let mut inside = 0usize;
    for i in 0..n {
        let p = [points[3 * i], points[3 * i + 1], points[3 * i + 2]];
        check_point(mesh, &res, i, p, i % stride == 0);
        if res.element[i] != NO_ELEMENT {
            inside += 1;
        }
    }
    assert!(inside > 0, "no point is inside");
    assert!(inside < n, "no point is outside");
}

/// Check a base mesh in its two forms.
fn check_both(raw: &Raw, seed: u64) {
    check_random(&raw.build(), seed);
    check_random(&raw.turned().build(), seed + 1);
}

#[test]
fn unit_p1_matches_brute_force() {
    check_both(&Raw::of(&unit()), 11);
}

#[test]
fn thin_p1_matches_brute_force() {
    check_both(&Raw::of(&thin()), 12);
}

#[test]
fn big_p1_matches_brute_force() {
    check_both(&Raw::of(&big()), 13);
}

#[test]
fn fixture_matches_brute_force() {
    check_both(&Raw::of(&fixture()), 14);
}

#[test]
fn aniso_p2_matches_brute_force() {
    check_both(&Raw::of(&aniso()), 15);
}

#[test]
fn point_outside_the_box_has_no_element() {
    for raw in [Raw::of(&unit()), Raw::of(&fixture()).turned()] {
        let mesh = raw.build();
        let (lo, hi) = enlarged_box(mesh.nodes());
        // The enlarged box is bigger than the node box: its corners are outside.
        let points: Vec<f64> = [lo, hi, [lo[0], hi[1], lo[2]]].concat();
        let res = mesh.locate_batch(&points);
        assert_eq!(res.element, vec![NO_ELEMENT; 3]);
        assert!(res.bary.iter().all(|b| b.iter().all(|x| x.is_nan())));
        for k in 0..3 {
            assert!(
                mesh.locate([points[3 * k], points[3 * k + 1], points[3 * k + 2]])
                    .is_none()
            );
        }
    }
}

/// Points on faces, edges and nodes of a mesh.
fn special_points(mesh: &TetraSupport) -> Vec<[f64; 3]> {
    let nodes = mesh.nodes();
    let mut out = Vec::new();
    let faces = mesh.faces();
    let step = (faces.nodes.len() / 200).max(1);
    for f in faces.nodes.iter().step_by(step) {
        let [a, b, c] = f.map(|i| nodes[i as usize]);
        out.push(std::array::from_fn(|k| (a[k] + b[k] + c[k]) / 3.0));
        out.push(std::array::from_fn(|k| 0.5 * (a[k] + b[k])));
        out.push(std::array::from_fn(|k| 0.5 * (b[k] + c[k])));
        out.push(a);
        out.push(b);
        out.push(c);
    }
    out
}

fn check_special(mesh: &TetraSupport) {
    let points = special_points(mesh);
    assert!(!points.is_empty());
    let flat: Vec<f64> = points.iter().flatten().copied().collect();
    let res = mesh.locate_batch(&flat);
    for (i, &p) in points.iter().enumerate() {
        let expected = explicit_first(mesh, p).expect("a point of the mesh is inside");
        let brute = mesh.locate_brute_force(p).expect("brute force");
        let found = mesh.locate(p).expect("locate");
        assert_eq!(brute.element, expected, "point {i}: brute force");
        assert_eq!(found.element, expected, "point {i}: locate");
        assert_eq!(res.element[i] as usize, expected, "point {i}: batch");
    }
}

#[test]
fn shared_faces_edges_and_nodes_give_the_lowest_element() {
    check_special(&unit());
    check_special(&Raw::of(&unit()).turned().build());
    check_special(&Raw::of(&fixture()).turned().build());
}

#[test]
fn non_finite_points_give_none() {
    let mesh = unit();
    let bad = [
        [f64::NAN, 1.0, 1.0],
        [1.0, f64::INFINITY, 1.0],
        [1.0, 1.0, f64::NEG_INFINITY],
        [f64::NAN; 3],
    ];
    let flat: Vec<f64> = bad.iter().flatten().copied().collect();
    for p in bad {
        assert!(mesh.locate(p).is_none());
    }
    let res = mesh.locate_batch(&flat);
    assert_eq!(res.element, vec![NO_ELEMENT; 4]);
    assert!(res.bary.iter().all(|b| b.iter().all(|x| x.is_nan())));
}

#[test]
fn hole_gives_none() {
    let full = unit();
    let n = full.n_elements();
    let mut elements = Vec::new();
    for e in 0..n {
        let c = full.barycentre(e);
        let in_cell = c.iter().all(|&x| x > 1.0 && x < 2.0);
        if !in_cell {
            elements.extend_from_slice(full.element(e));
        }
    }
    assert!(elements.len() < 4 * n);
    let mesh = TetraSupport::new(
        Order::P1,
        full.nodes().to_vec(),
        elements,
        None,
        Orientation::Any,
        None,
    )
    .expect("mesh with a hole");
    assert!(mesh.locate([1.5, 1.5, 1.5]).is_none());
    assert!(mesh.locate_brute_force([1.5, 1.5, 1.5]).is_none());
    assert_eq!(
        mesh.locate_batch(&[1.5, 1.5, 1.5]).element,
        vec![NO_ELEMENT]
    );
    assert!(mesh.locate([0.5, 0.5, 0.5]).is_some());
    assert!(mesh.locate([3.5, 3.5, 3.5]).is_some());
}

#[test]
fn tiny_element_is_found_at_its_barycentre() {
    // A big tetrahedron and a tiny one that fills a corner of it.
    // The tiny one shares node 1 only and extends away from the big one.
    // Its edge is 5e-5 times the size of the big one, so the volume ratio is 1e-13.
    let (a, b, c) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
    let big_volume: f64 = 1.0 / 6.0;
    let edge = (6.0 * 1e-13 * big_volume).cbrt();
    let nodes = vec![
        [0.0; 3],
        a,
        b,
        c,
        [a[0] + edge, a[1], a[2]],
        [a[0], a[1] + edge, a[2]],
        [a[0], a[1], a[2] + edge],
    ];
    let mesh = TetraSupport::new(
        Order::P1,
        nodes,
        vec![0, 1, 2, 3, 1, 4, 5, 6],
        None,
        Orientation::Any,
        None,
    )
    .expect("two elements");
    let ratio = mesh.volume(1).abs() / (mesh.volume(0).abs() + mesh.volume(1).abs());
    assert!((5e-14..2e-13).contains(&ratio), "ratio {ratio}");
    for e in 0..2 {
        let p = mesh.barycentre(e);
        let loc = mesh.locate(p).expect("barycentre is inside");
        assert_eq!(loc.element, e);
        assert_eq!(mesh.locate_brute_force(p).expect("brute force").element, e);
        assert_eq!(mesh.locate_batch(&p).element, vec![e as u32]);
    }
}

/// Centre and outward unit normal of boundary faces (faces that only one element has).
fn boundary_faces(mesh: &TetraSupport) -> Vec<([f64; 3], [f64; 3])> {
    let nodes = mesh.nodes();
    let mut count: std::collections::HashMap<[u32; 3], usize> = std::collections::HashMap::new();
    let mut owner: Vec<([u32; 3], u32)> = Vec::new();
    for e in 0..mesh.n_elements() {
        let c = &mesh.element(e)[..4];
        for opp in 0..4 {
            let mut f: Vec<u32> = (0..4).filter(|&k| k != opp).map(|k| c[k]).collect();
            f.sort_unstable();
            let key = [f[0], f[1], f[2]];
            *count.entry(key).or_insert(0) += 1;
            owner.push((key, c[opp]));
        }
    }
    let mut out = Vec::new();
    for (key, opposite) in owner {
        if count[&key] != 1 {
            continue;
        }
        let [a, b, c] = key.map(|i| nodes[i as usize]);
        let o = nodes[opposite as usize];
        let sub = |x: [f64; 3], y: [f64; 3]| [x[0] - y[0], x[1] - y[1], x[2] - y[2]];
        let (u, v) = (sub(b, a), sub(c, a));
        let mut n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        let towards = sub(o, a);
        let sign = if n[0] * towards[0] + n[1] * towards[1] + n[2] * towards[2] > 0.0 {
            -1.0
        } else {
            1.0
        };
        for x in &mut n {
            *x *= sign / len;
        }
        out.push((std::array::from_fn(|k| (a[k] + b[k] + c[k]) / 3.0), n));
    }
    out
}

/// Check the points that are `dist` outside boundary faces. Return the number of points
/// that the explicit check finds inside.
fn check_outside_faces(mesh: &TetraSupport, dist: f64) -> usize {
    let faces = boundary_faces(mesh);
    assert!(!faces.is_empty());
    let step = (faces.len() / 100).max(1);
    let mut found_inside = 0;
    for (centre, n) in faces.iter().step_by(step) {
        let p: [f64; 3] = std::array::from_fn(|k| centre[k] + dist * n[k]);
        let batch = mesh.locate_batch(&p);
        let single = mesh.locate(p);
        let brute = mesh.locate_brute_force(p);
        if dist > BARY_TOL {
            // Clearly outside: no element for all three.
            assert!(
                single.is_none() && brute.is_none(),
                "point {p:?} is outside"
            );
            assert_eq!(batch.element[0], NO_ELEMENT, "point {p:?} is outside");
            continue;
        }
        if let Some(expected) = explicit_first(mesh, p) {
            found_inside += 1;
            assert_eq!(single.map(|l| l.element), Some(expected), "locate {p:?}");
            assert_eq!(brute.map(|l| l.element), Some(expected), "brute {p:?}");
            assert_eq!(batch.element[0] as usize, expected, "batch {p:?}");
        }
    }
    found_inside
}

#[test]
fn point_just_outside_a_boundary_face_is_inside_by_tolerance() {
    let meshes = [
        unit(),
        Raw::of(&unit()).turned().build(),
        Raw::of(&fixture()).turned().build(),
    ];
    let mut total = 0;
    for mesh in &meshes {
        for dist in [3e-10, 9e-10] {
            total += check_outside_faces(mesh, dist);
        }
        // A point 1e-7 outside is not inside.
        check_outside_faces(mesh, 1e-7);
    }
    assert!(total >= 10, "only {total} points are inside");
}
