//! Tests of the native fault restore on hand-built fault chains.
//!
//! Not done: a comparison with `FaultSegment.apply_to_points`. The frame grids of a
//! LoopStructural model are too big to copy into a test. T013 and the Python
//! tests cover that comparison.

use loop_common_core::grid::StructuredGrid3D;
use loop_model_core::fault::profile::{Profile, Profile1};
use loop_model_core::fault::{
    BlockSettings, Extension, Fault, FaultChain, GridField, Region, Side,
};
use loop_model_core::mesh::field::FieldEval;

const N: usize = 11;

/// A grid on [-5, 5]^3 with node values `f(x, y, z)`.
fn grid(f: impl Fn(f64, f64, f64) -> f64) -> GridField {
    let mut values = Vec::new();
    for k in 0..N {
        for j in 0..N {
            for i in 0..N {
                values.push(f(i as f64 - 5.0, j as f64 - 5.0, k as f64 - 5.0));
            }
        }
    }
    GridField {
        grid: StructuredGrid3D::new([-5.0; 3], [N; 3], [1.0; 3]),
        frame: None,
        data: values.into(),
    }
}

fn fault(x0: f64, gx: Profile1, displacement: f64, steps: usize) -> Fault {
    Fault {
        frame: [
            grid(|x, _, _| x - x0).into(),
            grid(|_, y, _| y).into(),
            grid(|_, _, z| z).into(),
        ],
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
    }
}

fn chain(faults: Vec<Fault>) -> FaultChain {
    FaultChain {
        faults: faults.into_iter().map(std::sync::Arc::new).collect(),
        block: BlockSettings {
            side_epsilon: 1e-9,
            extension: Extension::Smooth,
            exact: 0.25,
            limit: 0.5,
            step: 1e-3,
        },
    }
}

fn close(a: [f64; 3], b: [f64; 3], tol: f64) -> bool {
    (0..3).all(|i| (a[i] - b[i]).abs() <= tol)
}

#[test]
fn constant_displacement_shifts_along_slip() {
    let c = chain(vec![fault(0.0, Profile1::Ones, 0.7, 4)]);
    let s = [Side::Free];
    let r = c.restore(&[0], [1.0, 0.5, 0.25], false, &s, &[false]);
    assert!(close(r, [1.0, 1.2, 0.25], 1e-12), "{r:?}");
}

/// A planar fault with a constant profile and an oblique slip direction that crosses
/// many cell faces: the restored point is p + D u, the forward point is p - D u.
#[test]
fn planar_constant_profile_is_exact() {
    let mut f = fault(-4.0, Profile1::Ones, 2.5, 10);
    f.frame[1] = grid(|_, y, z| 0.6 * y + 0.8 * z).into();
    let c = chain(vec![f]);
    let s = [Side::Free];
    let p = [1.0, -2.3, -1.7];
    let r = c.restore(&[0], p, false, &s, &[false]);
    assert!(close(r, [1.0, -2.3 + 1.5, -1.7 + 2.0], 1e-12), "{r:?}");
    let r = c.restore(&[0], p, true, &s, &[false]);
    assert!(close(r, [1.0, -2.3 - 1.5, -1.7 - 2.0], 1e-12), "{r:?}");
}

/// A path that leaves the frame stops on its boundary, where the slip stops: here at
/// z = 5 after 3.125 of the 10 slip. (A plain Heun step stopped half a step past it.)
#[test]
fn path_stops_where_it_leaves_the_frame() {
    let mut f = fault(-4.0, Profile1::Ones, 10.0, 10);
    f.frame[1] = grid(|_, y, z| 0.6 * y + 0.8 * z).into();
    let c = chain(vec![f]);
    let r = c.restore(&[0], [1.0, 2.0, 2.5], false, &[Side::Free], &[false]);
    assert!(close(r, [1.0, 3.875, 5.0], 1e-6), "{r:?}");
}

/// Where the profile tapers to 0 the path slows and does not reach the end of the
/// profile: dy/dt = 10 (1 - y^2)^2 from y = 0.5 ends at y = 0.9741 (RK4, 1e5 steps),
/// not on y = 1 where the bisection finds D = 0.
#[test]
fn path_does_not_stop_where_the_profile_tapers() {
    let mut f = fault(-4.0, Profile1::Ones, 10.0, 10);
    f.profile.gy = Profile1::SmoothPeak;
    let c = chain(vec![f]);
    let r = c.restore(&[0], [1.0, 0.5, 0.0], false, &[Side::Free], &[false]);
    assert!((r[1] - 0.9741).abs() < 5e-3 && r[1] < 1.0 - 1e-6, "{r:?}");
}

/// Two points 1e-3 either side of a face of the gy grid, in the slip direction, go to
/// near places. The slip direction of gy = y + 0.6 x y^2 jumps at each y face
/// (the fixed Euler steps give a gap of 2.2e-2 here).
#[test]
fn restore_is_continuous_across_a_cell_face() {
    let mut f = fault(-4.0, Profile1::Ones, 3.0, 10);
    f.frame[1] = grid(|x, y, _| y + 0.6 * x * y * y).into();
    let c = chain(vec![f]);
    let s = [Side::Free];
    let face = [1.3, 1.0, 0.4];
    let g = c.faults[0].frame[1].gradient(face);
    let n = (g[0] * g[0] + g[1] * g[1] + g[2] * g[2]).sqrt();
    let at = |e: f64| std::array::from_fn(|a| face[a] + e * g[a] / n);
    let a = c.restore(&[0], at(-1e-3), false, &s, &[false]);
    let b = c.restore(&[0], at(1e-3), false, &s, &[false]);
    let gap = (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt();
    assert!(gap < 1e-2, "{gap}");
}

#[test]
fn reverse_undoes_restore() {
    let c = chain(vec![fault(0.0, Profile1::Ones, 0.7, 3)]);
    let s = [Side::Free];
    let p = [1.0, 0.5, 0.25];
    let r = c.restore(&[0], p, false, &s, &[false]);
    let b = c.restore(&[0], r, true, &s, &[false]);
    assert!(close(b, p, 1e-9), "{b:?}");
}

#[test]
fn nan_in_gives_nan_out() {
    let c = chain(vec![fault(0.0, Profile1::Ones, 0.7, 2)]);
    let r = c.restore(&[0], [f64::NAN, 0.0, 0.0], false, &[Side::Free], &[false]);
    assert!(r[0].is_nan());
    let r = c.restore(&[0], [1.0, f64::NAN, 0.0], false, &[Side::Free], &[false]);
    assert!(r[1].is_nan());
}

#[test]
fn absent_side_moves_nothing() {
    let c = chain(vec![fault(0.0, Profile1::Ones, 0.7, 2)]);
    let p = [1.0, 0.5, 0.25];
    assert_eq!(c.apply(0, p, false, &[Side::Absent], &[false]), p);
}

#[test]
fn footwall_point_does_not_move() {
    let gx = Profile1::Composite {
        positive: Box::new(Profile1::Ones),
        negative: Box::new(Profile1::Zeros),
    };
    let c = chain(vec![fault(0.0, gx, 0.7, 2)]);
    let s = [Side::Free];
    let foot = [-1.0, 0.5, 0.25];
    assert_eq!(c.apply(0, foot, false, &s, &[false]), foot);
    let hang = c.apply(0, [1.0, 0.5, 0.25], false, &s, &[false]);
    assert!(close(hang, [1.0, 1.2, 0.25], 1e-12));
}

#[test]
fn two_faults_equal_two_applies_and_restored_skips() {
    let c = chain(vec![
        fault(0.0, Profile1::Ones, 0.5, 2),
        fault(0.0, Profile1::Ones, 0.25, 1),
    ]);
    let s = [Side::Free, Side::Free];
    let p = [1.0, 0.0, 0.0];
    let a = c.apply(0, p, false, &s, &[false, false]);
    let b = c.apply(1, a, false, &s, &[true, false]);
    let r = c.restore(&[0, 1], p, false, &s, &[false, false]);
    assert!(close(r, b, 1e-15));
    assert!(close(r, [1.0, 0.75, 0.0], 1e-12));
    let skip = c.restore(&[0, 1], p, false, &s, &[true, false]);
    assert!(close(skip, [1.0, 0.25, 0.0], 1e-12));
}

#[test]
fn sign_region_excludes_point() {
    // The region is the positive side of fault 1 (x - 3 > 0); the point has x = 1.
    let mut a = fault(0.0, Profile1::Ones, 0.7, 2);
    let b = fault(3.0, Profile1::Ones, 0.0, 1);
    let region = Region::Sign {
        positive: true,
        fault: 1,
        vector: Some([1.0, 0.0, 0.0]),
        point: Some([3.0, 0.0, 0.0]),
    };
    a.regions[0].push(region);
    let c = chain(vec![a, b]);
    let s = [Side::Free, Side::Free];
    let p = [1.0, 0.5, 0.25];
    assert!(c.frame_value(0, 0, p, &s, &[false; 2]).is_nan());
    assert_eq!(c.restore(&[0], p, false, &s, &[false; 2]), p);
    let q = [4.0, 0.5, 0.25];
    assert!(!c.frame_value(0, 0, q, &s, &[false; 2]).is_nan());
}

#[test]
fn unconformity_region() {
    let mut a = fault(0.0, Profile1::Ones, 0.7, 1);
    a.regions[0].push(Region::Unconformity {
        field: std::sync::Arc::new(loop_model_core::mesh::field::SupportField::Grid(grid(
            |_, _, z| z,
        ))),
        faults: vec![],
        value: 1.0,
        sign: true,
    });
    let c = chain(vec![a]);
    let s = [Side::Free];
    assert!(!c.frame_value(0, 0, [1.0, 0.0, 0.5], &s, &[false]).is_nan());
    assert!(c.frame_value(0, 0, [1.0, 0.0, 2.0], &s, &[false]).is_nan());
    assert!(
        c.frame_value(0, 0, [1.0, 0.0, f64::NAN], &s, &[false])
            .is_nan()
    );
}

#[test]
fn batch_equals_single_and_empty() {
    let c = chain(vec![fault(0.0, Profile1::Ones, 0.7, 3)]);
    let s = [Side::Free];
    let pts: Vec<[f64; 3]> = (0..50)
        .map(|i| [i as f64 * 0.1 - 2.5, 0.01 * i as f64, 0.3])
        .chain([[f64::NAN, 0.0, 0.0]])
        .collect();
    for threads in [0, 1, 3] {
        let b = c.restore_batch(&[0], &pts, false, &s, &[false], threads);
        let v = c.frame_value_batch(0, 0, &pts, &s, &[false], threads);
        for (i, p) in pts.iter().enumerate() {
            let r = c.restore(&[0], *p, false, &s, &[false]);
            for k in 0..3 {
                assert!(b[i][k] == r[k] || (b[i][k].is_nan() && r[k].is_nan()));
            }
            let e = c.frame_value(0, 0, *p, &s, &[false]);
            assert!(v[i] == e || (v[i].is_nan() && e.is_nan()));
        }
    }
    assert!(
        c.restore_batch(&[0], &[], false, &s, &[false], 2)
            .is_empty()
    );
    assert!(c.frame_value_batch(0, 0, &[], &s, &[false], 2).is_empty());
}
