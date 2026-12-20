//! Tests of the element quality and the quality report (FR-009; SC-003).

mod common;

use loop_common_core::StructuredGrid3D;
use loop_common_core::mesh::quality::element_quality;
use loop_common_core::mesh::{Order, QualityReport, TetgenSource, TetraSupport, read_tetgen};

/// A regular tetrahedron.
const REGULAR: [[f64; 3]; 4] = [
    [1.0, 1.0, 1.0],
    [1.0, -1.0, -1.0],
    [-1.0, 1.0, -1.0],
    [-1.0, -1.0, 1.0],
];

/// Print the four numbers of a report, so that they can be copied.
fn print_report(label: &str, r: &QualityReport) {
    eprintln!(
        "quality {label}: min_dihedral_deg={} mean_min_dihedral_deg={} min_radius_ratio={} mean_radius_ratio={}",
        r.min_dihedral_deg, r.mean_min_dihedral_deg, r.min_radius_ratio, r.mean_radius_ratio
    );
}

fn grid_mesh(origin: [f64; 3], nsteps: [usize; 3], step: [f64; 3], order: Order) -> TetraSupport {
    let grid = StructuredGrid3D {
        origin,
        nsteps,
        step_vector: step,
    };
    TetraSupport::from_grid(&grid, order, None).expect("grid mesh")
}

#[test]
fn regular_tetrahedron() {
    let q = element_quality(REGULAR);
    let expected = (1.0f64 / 3.0).acos().to_degrees();
    assert!((q.min_dihedral_deg - expected).abs() < 1e-6, "{q:?}");
    assert!((q.min_dihedral_deg - 70.52877937).abs() < 1e-6, "{q:?}");
    assert!((q.radius_ratio - 1.0).abs() < 1e-12, "{q:?}");
}

#[test]
fn sliver_is_poor() {
    let sliver = [
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.4, 0.4, 1e-4],
    ];
    let q = element_quality(sliver);
    assert!(q.min_dihedral_deg < 1.0 || q.radius_ratio < 0.01, "{q:?}");
}

#[test]
fn degenerate_element_gives_zero() {
    let flat = [
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [1.0, 1.0, 0.0],
    ];
    let q = element_quality(flat);
    assert_eq!(q.min_dihedral_deg, 0.0);
    assert_eq!(q.radius_ratio, 0.0);
}

/// Check that two reports have the same five numbers and the same element list.
fn assert_reports_equal(a: &QualityReport, b: &QualityReport) {
    assert_eq!(a.elements.len(), b.elements.len());
    for (x, y) in a.elements.iter().zip(&b.elements) {
        assert!((x.min_dihedral_deg - y.min_dihedral_deg).abs() < 1e-12);
        assert!((x.radius_ratio - y.radius_ratio).abs() < 1e-12);
    }
    assert!((a.min_dihedral_deg - b.min_dihedral_deg).abs() < 1e-12);
    assert!((a.mean_min_dihedral_deg - b.mean_min_dihedral_deg).abs() < 1e-12);
    assert!((a.min_radius_ratio - b.min_radius_ratio).abs() < 1e-12);
    assert!((a.mean_radius_ratio - b.mean_radius_ratio).abs() < 1e-12);
}

#[test]
fn p1_and_p2_reports_agree() {
    let cases = [
        ([0.0; 3], [4, 4, 4], [1.0; 3]),
        ([10.0, -3.0, 2.0], [7, 5, 4], [0.5, 2.0, 1.5]),
    ];
    for (origin, nsteps, step) in cases {
        let p1 = grid_mesh(origin, nsteps, step, Order::P1).quality();
        let p2 = grid_mesh(origin, nsteps, step, Order::P2).quality();
        assert_reports_equal(&p1, &p2);
    }
}

#[test]
fn report_follows_element_quality_of_corners() {
    for order in [Order::P1, Order::P2] {
        let mesh = grid_mesh([10.0, -3.0, 2.0], [7, 5, 4], [0.5, 2.0, 1.5], order);
        let r = mesh.quality();
        assert_eq!(r.elements.len(), mesh.n_elements());
        for (e, got) in r.elements.iter().enumerate() {
            let ids = mesh.element(e);
            let corners = [0, 1, 2, 3].map(|k| mesh.nodes()[ids[k] as usize]);
            let want = element_quality(corners);
            assert!((got.min_dihedral_deg - want.min_dihedral_deg).abs() < 1e-12);
            assert!((got.radius_ratio - want.radius_ratio).abs() < 1e-12);
            assert!(got.radius_ratio > 0.0 && got.radius_ratio <= 1.0, "{got:?}");
            assert!(
                got.min_dihedral_deg > 0.0 && got.min_dihedral_deg <= 70.5288 + 1e-6,
                "{got:?}"
            );
        }
    }
}

#[test]
fn report_minimum_and_mean_follow_elements() {
    let mesh = grid_mesh([10.0, -3.0, 2.0], [7, 5, 4], [0.5, 2.0, 1.5], Order::P1);
    let r = mesh.quality();
    let n = r.elements.len() as f64;
    let min_d = r
        .elements
        .iter()
        .map(|q| q.min_dihedral_deg)
        .fold(f64::INFINITY, f64::min);
    let mean_d = r.elements.iter().map(|q| q.min_dihedral_deg).sum::<f64>() / n;
    let min_r = r
        .elements
        .iter()
        .map(|q| q.radius_ratio)
        .fold(f64::INFINITY, f64::min);
    let mean_r = r.elements.iter().map(|q| q.radius_ratio).sum::<f64>() / n;
    assert!((r.min_dihedral_deg - min_d).abs() < 1e-12);
    assert!((r.mean_min_dihedral_deg - mean_d).abs() < 1e-12);
    assert!((r.min_radius_ratio - min_r).abs() < 1e-12);
    assert!((r.mean_radius_ratio - mean_r).abs() < 1e-12);
}

#[test]
fn unit_grid_report() {
    let mesh = grid_mesh([0.0; 3], [5, 5, 5], [1.0; 3], Order::P1);
    let r = mesh.quality();
    assert_eq!(r.elements.len(), 320);
    print_report("unit", &r);
    // Values measured with the current implementation (plan D12).
    assert!((r.min_dihedral_deg - 54.735610317245346).abs() < 1e-9);
    assert!((r.mean_min_dihedral_deg - 57.89424412689842).abs() < 1e-9);
    assert!((r.min_radius_ratio - 0.7320508075688774).abs() < 1e-9);
    assert!((r.mean_radius_ratio - 0.7856406460550989).abs() < 1e-9);
}

#[test]
fn aniso_grid_report() {
    let mesh = grid_mesh([10.0, -3.0, 2.0], [7, 5, 4], [0.5, 2.0, 1.5], Order::P1);
    let r = mesh.quality();
    assert_eq!(r.elements.len(), mesh.n_elements());
    print_report("aniso", &r);
    // Values measured with the current implementation.
    assert!((r.min_dihedral_deg - 22.61986494804042).abs() < 1e-9);
    assert!((r.mean_min_dihedral_deg - 23.432837477267523).abs() < 1e-9);
    assert!((r.min_radius_ratio - 0.44126130406091413).abs() < 1e-9);
    assert!((r.mean_radius_ratio - 0.46162721040218574).abs() < 1e-9);
}

#[test]
fn fixture_report() {
    let node = common::fixture_text("box.node");
    let ele = common::fixture_text("box.ele");
    let mesh = read_tetgen(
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
    .expect("fixture mesh");
    let r = mesh.quality();
    print_report("fixture", &r);
    assert!(r.min_radius_ratio > 0.0);
    assert!(r.min_dihedral_deg > 0.0);
}
