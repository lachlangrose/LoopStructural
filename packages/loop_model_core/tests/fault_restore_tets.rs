//! Tests of the element stepping of the fault slip on a P1 tetrahedral mesh
//! (`FaultChain::integrate_tets`), and its parity with Python `FaultSegment._integrate_tets`.

#![cfg(feature = "recipe")]

use std::io::Read;
use std::path::Path;
use std::sync::Arc;

use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::mesh::{Order, TetraSupport};
use loop_common_core::transform::RigidTransform;
use loop_model_core::fault::profile::{Profile, Profile1};
use loop_model_core::fault::{BlockSettings, Extension, Fault, FaultChain, GridField, Side};
use loop_model_core::mesh::field::{SupportField, TetraField};
use loop_model_core::mesh::search::Search;

const N: usize = 11;

/// A P1 field on the `TetMesh` of `grid` with node values `f(local point)`.
fn tet_on(
    grid: &StructuredGrid3D,
    frame: Option<RigidTransform>,
    values: Vec<f64>,
) -> SupportField {
    let support = TetraSupport::from_grid(grid, Order::P1, frame).expect("mesh");
    let search = Search::Cells {
        origin: grid.origin,
        nsteps_cells: grid.nsteps.map(|n| n - 1),
        step_vector: grid.step_vector,
    };
    SupportField::Tetra(TetraField::new(Arc::new(support), Arc::new(search), values))
}

/// A P1 field on the mesh of [-5, 5]^3 (unit cells) with node values `f(x, y, z)`.
fn tet(f: impl Fn(f64, f64, f64) -> f64) -> SupportField {
    let grid = StructuredGrid3D::new([-5.0; 3], [N; 3], [1.0; 3]);
    let support = TetraSupport::from_grid(&grid, Order::P1, None).expect("mesh");
    let values = support
        .nodes()
        .iter()
        .map(|p| f(p[0], p[1], p[2]))
        .collect();
    tet_on(&grid, None, values)
}

/// A grid field on [-5, 5]^3 with node values `f(x, y, z)`.
fn grid(f: impl Fn(f64, f64, f64) -> f64) -> SupportField {
    let mut values = Vec::new();
    for k in 0..N {
        for j in 0..N {
            for i in 0..N {
                values.push(f(i as f64 - 5.0, j as f64 - 5.0, k as f64 - 5.0));
            }
        }
    }
    SupportField::Grid(GridField {
        grid: StructuredGrid3D::new([-5.0; 3], [N; 3], [1.0; 3]),
        frame: None,
        data: values.into(),
    })
}

fn block() -> BlockSettings {
    BlockSettings {
        side_epsilon: 1e-9,
        extension: Extension::Smooth,
        exact: 0.25,
        limit: 0.5,
        step: 1e-3,
    }
}

fn chain(frame: [SupportField; 3], gx: Profile1, displacement: f64, steps: usize) -> FaultChain {
    let fault = Fault {
        frame,
        cutters: vec![],
        regions: [vec![], vec![], vec![]],
        profile: Profile {
            scale: 1.0,
            gx,
            gy: Profile1::Ones,
            gz: Profile1::Ones,
        },
        displacement,
        steps,
        direction: None,
    };
    FaultChain {
        faults: vec![Arc::new(fault)],
        block: block(),
    }
}

fn close(a: [f64; 3], b: [f64; 3], tol: f64) -> bool {
    (0..3).all(|i| (a[i] - b[i]).abs() <= tol)
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

/// A planar fault with a constant profile and an oblique slip direction that crosses many
/// tetrahedron faces: the restored point is p + D u, the forward point is p - D u.
#[test]
fn tet_planar_constant_profile_is_exact() {
    let c = chain(
        [
            tet(|x, _, _| x + 4.0),
            tet(|_, y, z| 0.6 * y + 0.8 * z),
            tet(|_, _, z| z),
        ],
        Profile1::Ones,
        2.5,
        10,
    );
    let s = [Side::Free];
    let p = [1.0, -2.3, -1.7];
    let r = c.restore(&[0], p, false, &s, &[false]);
    assert!(close(r, [1.0, -2.3 + 1.5, -1.7 + 2.0], 1e-12), "{r:?}");
    let r = c.restore(&[0], p, true, &s, &[false]);
    assert!(close(r, [1.0, -2.3 - 1.5, -1.7 - 2.0], 1e-12), "{r:?}");
}

/// A path that leaves the mesh stops on its boundary, where the slip stops: here at
/// z = 5 after 3.125 of the 10 slip (as `path_stops_where_it_leaves_the_frame`).
#[test]
fn tet_path_stops_where_it_leaves_the_mesh() {
    let c = chain(
        [
            tet(|x, _, _| x + 4.0),
            tet(|_, y, z| 0.6 * y + 0.8 * z),
            tet(|_, _, z| z),
        ],
        Profile1::Ones,
        10.0,
        10,
    );
    let r = c.restore(&[0], [1.0, 2.0, 2.5], false, &[Side::Free], &[false]);
    assert!(close(r, [1.0, 3.875, 5.0], 1e-6), "{r:?}");
}

/// Where the profile tapers to 0 the path slows and does not reach the end of the
/// profile: dy/dt = 10 (1 - y^2)^2 from y = 0.5 ends at y = 0.9741 (RK4, 1e5 steps).
#[test]
fn tet_path_does_not_stop_where_the_profile_tapers() {
    let mut c = chain(
        [tet(|x, _, _| x + 4.0), tet(|_, y, _| y), tet(|_, _, z| z)],
        Profile1::Ones,
        10.0,
        10,
    );
    Arc::get_mut(&mut c.faults[0])
        .expect("one owner")
        .profile
        .gy = Profile1::SmoothPeak;
    let r = c.restore(&[0], [1.0, 0.5, 0.0], false, &[Side::Free], &[false]);
    assert!((r[1] - 0.9741).abs() < 5e-3 && r[1] < 1.0 - 1e-6, "{r:?}");
}

/// Two points 1e-3 either side of a tetrahedron face (the plane y = 1), along the slip,
/// go to near places. The slip direction of gy = y + 0.6 x y^2 jumps at each face. The
/// fixed Euler steps (a frame with one grid member, so no element stepping) jump there.
#[test]
fn tet_restore_is_continuous_across_a_face() {
    let gy = |x: f64, y: f64, _: f64| y + 0.6 * x * y * y;
    let stepped = chain(
        [tet(|x, _, _| x + 4.0), tet(gy), tet(|_, _, z| z)],
        Profile1::Ones,
        3.0,
        10,
    );
    let euler = chain(
        [tet(|x, _, _| x + 4.0), tet(gy), grid(|_, _, z| z)],
        Profile1::Ones,
        3.0,
        10,
    );
    let s = [Side::Free];
    let face = [1.3, 1.0, 0.4];
    // The gradient of the polynomial at the face.
    let g: [f64; 3] = [0.6 * face[1] * face[1], 1.0 + 1.2 * face[0] * face[1], 0.0];
    let n = (g[0] * g[0] + g[1] * g[1]).sqrt();
    let at = |e: f64| std::array::from_fn(|a| face[a] + e * g[a] / n);
    let gap = |c: &FaultChain| {
        let a = c.restore(&[0], at(-1e-3), false, &s, &[false]);
        let b = c.restore(&[0], at(1e-3), false, &s, &[false]);
        distance(a, b)
    };
    let (stepped, euler) = (gap(&stepped), gap(&euler));
    println!("gap: element stepping {stepped:.3e}, Euler {euler:.3e}");
    assert!(stepped < 1e-2, "{stepped}");
    assert!(euler > stepped, "Euler {euler}, stepping {stepped}");
}

/// Points 1e-6 apart go to near places where the slip directions of two tetrahedra point
/// at each other: the gradient of gy = y - 0.8 x^2 points to the plane of faces x = 0.
#[test]
fn tet_restore_is_continuous_where_the_elements_point_at_each_other() {
    let c = chain(
        [
            tet(|x, _, _| x + 9.0),
            tet(|x, y, _| y - 0.8 * x * x),
            tet(|_, _, z| z),
        ],
        Profile1::Ones,
        3.0,
        10,
    );
    let s = [Side::Free];
    let mut worst: f64 = 0.0;
    for i in 0..400 {
        let t = f64::from(i);
        let p = [
            (t * 0.37) % 3.0 - 1.5,
            (t * 0.61) % 3.0 - 2.5,
            (t * 0.83) % 4.0 - 2.0,
        ];
        let a = c.restore(&[0], p, false, &s, &[false]);
        let b = c.restore(&[0], [p[0] + 1e-6, p[1], p[2]], false, &s, &[false]);
        worst = worst.max(distance(a, b));
    }
    println!("largest gap {worst:.3e}");
    assert!(worst < 1e-4, "{worst}");
}

/// The values of the array `name` of an npz file, as f64.
fn npz(path: &Path, name: &str) -> Vec<f64> {
    let file = std::fs::File::open(path).expect("npz file");
    let mut archive = zip::ZipArchive::new(file).expect("zip");
    let mut bytes = Vec::new();
    archive
        .by_name(&format!("{name}.npy"))
        .unwrap_or_else(|e| panic!("array {name}: {e}"))
        .read_to_end(&mut bytes)
        .expect("bytes of the array");
    npyz::NpyFile::new(bytes.as_slice())
        .expect("npy")
        .into_vec::<f64>()
        .expect("f64 values")
}

fn v3(v: &[f64]) -> [f64; 3] {
    [v[0], v[1], v[2]]
}

/// The listric fault of `tests/unit/modelling/test_fault_cell_stepping.py` with a PLI frame
/// (`tests/native/make_pli_stepping_fixture.py`): Rust gives the Python points to 1e-6, with
/// the same NaN points, for the blocks none, +1 and -1, to restore and forward.
#[test]
fn tet_stepping_agrees_with_python_on_the_listric_fault() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/pli_stepping/listric.npz");
    let rotation = npz(&path, "local_rotation");
    let frame = RigidTransform::from_optional(
        Some(v3(&npz(&path, "local_origin"))),
        Some(std::array::from_fn(|i| v3(&rotation[3 * i..]))),
    )
    .expect("frame");
    let nsteps = npz(&path, "nsteps");
    let grid = StructuredGrid3D::new(
        v3(&npz(&path, "origin")),
        std::array::from_fn(|i| nsteps[i] as usize),
        v3(&npz(&path, "step_vector")),
    );
    let member = |i: usize| tet_on(&grid, frame, npz(&path, &format!("values{i}")));
    let gx = Profile1::Composite {
        positive: Box::new(Profile1::Ones),
        negative: Box::new(Profile1::Zeros),
    };
    let c = chain(
        [member(0), member(1), member(2)],
        gx,
        npz(&path, "displacement")[0],
        10,
    );
    let points = npz(&path, "points");
    for (name, side) in [
        ("none", Side::Free),
        ("hanging", Side::Hanging),
        ("foot", Side::Foot),
    ] {
        for (key, reverse) in [("restore", false), ("forward", true)] {
            let reference = npz(&path, &format!("{key}::{name}"));
            let mut worst: f64 = 0.0;
            for (p, r) in points.chunks(3).zip(reference.chunks(3)) {
                let q = c.restore(&[0], v3(p), reverse, &[side], &[false]);
                for a in 0..3 {
                    assert_eq!(q[a].is_nan(), r[a].is_nan(), "{key} {name}: NaN at {p:?}");
                    if !r[a].is_nan() {
                        worst = worst.max((q[a] - r[a]).abs());
                    }
                }
            }
            println!("{key} {name}: largest difference {worst:.3e}");
            assert!(worst < 1e-6, "{key} {name}: {worst}");
        }
    }
}
