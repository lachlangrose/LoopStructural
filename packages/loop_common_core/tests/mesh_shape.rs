//! Shape functions and gradients of P1 and P2 meshes against the Python reference.

mod common;

use common::Rng;
use loop_common_core::StructuredGrid3D;
use loop_common_core::mesh::{Order, TetraSupport};

fn grid() -> StructuredGrid3D {
    StructuredGrid3D {
        origin: [10.0, -3.0, 2.0],
        nsteps: [7, 5, 4],
        step_vector: [0.5, 2.0, 1.5],
    }
}

fn mesh(order: Order) -> TetraSupport {
    TetraSupport::from_grid(&grid(), order, None).expect("mesh")
}

/// One record of a reference file.
struct Record {
    p: [f64; 3],
    bary: [f64; 4],
    element: usize,
    n: [f64; 10],
    dn: [[f64; 3]; 10],
}

/// Read a reference file. The first 8 bytes are the record count.
fn read_records(name: &str) -> Vec<Record> {
    let path = format!("{}/tests/data/{name}", env!("CARGO_MANIFEST_DIR"));
    let bytes = std::fs::read(path).expect("reference file");
    let mut values = bytes
        .as_chunks::<8>()
        .0
        .iter()
        .map(|c| f64::from_le_bytes(*c));
    let count = values.next().expect("count") as usize;
    let values: Vec<f64> = values.collect();
    assert_eq!(values.len(), count * 48, "file size");
    values
        .as_chunks::<48>()
        .0
        .iter()
        .map(|r| {
            let mut dn = [[0.0; 3]; 10];
            for (i, row) in dn.iter_mut().enumerate() {
                row.copy_from_slice(&r[18 + 3 * i..21 + 3 * i]);
            }
            Record {
                p: [r[0], r[1], r[2]],
                bary: [r[3], r[4], r[5], r[6]],
                element: r[7] as usize,
                n: r[8..18].try_into().unwrap(),
                dn,
            }
        })
        .collect()
}

fn check_reference(order: Order, file: &str) {
    let m = mesh(order);
    let width = m.width();
    let records = read_records(file);
    assert!(!records.is_empty());
    for (k, r) in records.iter().enumerate() {
        let loc = m
            .locate(r.p)
            .unwrap_or_else(|| panic!("record {k}: no element"));
        assert_eq!(loc.element, r.element, "record {k}: element");
        for i in 0..4 {
            assert!(
                (loc.bary[i] - r.bary[i]).abs() <= 1e-9,
                "record {k}: bary {i}"
            );
        }
        let n = m.shape(r.bary);
        let dn = m.shape_gradients(r.element, r.bary);
        for i in 0..width {
            assert!((n[i] - r.n[i]).abs() <= 1e-10, "record {k}: N[{i}]");
            for (d, (a, b)) in dn[i].iter().zip(r.dn[i].iter()).enumerate() {
                assert!((a - b).abs() <= 1e-8, "record {k}: dN[{i}][{d}]");
            }
        }
    }
}

#[test]
fn p1_matches_reference() {
    check_reference(Order::P1, "shape_p1.bin");
}

#[test]
fn p2_matches_reference() {
    check_reference(Order::P2, "shape_p2.bin");
}

/// A random point inside the grid, away from the border.
fn random_point(rng: &mut Rng) -> [f64; 3] {
    let g = grid();
    let mut p = [0.0; 3];
    for (d, x) in p.iter_mut().enumerate() {
        let len = (g.nsteps[d] - 1) as f64 * g.step_vector[d];
        *x = g.origin[d] + len * (0.01 + 0.98 * rng.next_f64());
    }
    p
}

#[test]
fn shape_values_sum_to_one() {
    for order in [Order::P1, Order::P2] {
        let m = mesh(order);
        let mut rng = Rng::new(7);
        for _ in 0..100 {
            let p = random_point(&mut rng);
            let loc = m.locate(p).expect("inside");
            let n = m.shape(loc.bary);
            let sum: f64 = n[..m.width()].iter().sum();
            assert!((sum - 1.0).abs() <= 1e-12, "{order:?}: sum {sum}");
        }
    }
}

#[test]
fn linear_field_is_exact() {
    let a = [1.5, -2.0, 0.75];
    let c = 3.25;
    for order in [Order::P1, Order::P2] {
        let m = mesh(order);
        let mut rng = Rng::new(11);
        for _ in 0..100 {
            let p = random_point(&mut rng);
            let loc = m.locate(p).expect("inside");
            let n = m.shape(loc.bary);
            let dn = m.shape_gradients(loc.element, loc.bary);
            let mut value = 0.0;
            let mut grad = [0.0; 3];
            for (i, &node) in m.element(loc.element).iter().enumerate() {
                let x = m.nodes()[node as usize];
                let f = a[0] * x[0] + a[1] * x[1] + a[2] * x[2] + c;
                value += n[i] * f;
                for d in 0..3 {
                    grad[d] += dn[i][d] * f;
                }
            }
            let exact = a[0] * p[0] + a[1] * p[1] + a[2] * p[2] + c;
            assert!((value - exact).abs() <= 1e-9, "{order:?}: value");
            for d in 0..3 {
                assert!((grad[d] - a[d]).abs() <= 1e-9, "{order:?}: gradient {d}");
            }
        }
    }
}
