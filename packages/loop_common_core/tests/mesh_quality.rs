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

#[test]
fn p1_and_p2_reports_agree() {
    let p1 = grid_mesh([0.0; 3], [4, 4, 4], [1.0; 3], Order::P1).quality();
    let p2 = grid_mesh([0.0; 3], [4, 4, 4], [1.0; 3], Order::P2).quality();
    assert_eq!(p1.elements.len(), p2.elements.len());
    for (a, b) in p1.elements.iter().zip(&p2.elements) {
        assert!((a.min_dihedral_deg - b.min_dihedral_deg).abs() < 1e-9);
        assert!((a.radius_ratio - b.radius_ratio).abs() < 1e-12);
    }
    assert!((p1.min_dihedral_deg - p2.min_dihedral_deg).abs() < 1e-9);
    assert!((p1.mean_radius_ratio - p2.mean_radius_ratio).abs() < 1e-12);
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
}

#[test]
fn aniso_grid_report() {
    let mesh = grid_mesh([10.0, -3.0, 2.0], [7, 5, 4], [0.5, 2.0, 1.5], Order::P1);
    let r = mesh.quality();
    assert_eq!(r.elements.len(), mesh.n_elements());
    print_report("aniso", &r);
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
