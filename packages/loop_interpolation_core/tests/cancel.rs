//! The cancel flag of `Interpolator::solve_cancellable` (spec 037).
//!
//! Each test runs all the solvers that a model build can use: the grid method with the two
//! preconditioners and with bounds, and the mesh methods with and without bounds.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use loop_common_core::error::CoreError;
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::interpolator::{Interpolator, SettingValue, setting};
use loop_common_core::mesh::{NO_NEIGHBOUR, Order, TetraSupport};
use loop_common_core::observation::Observation;
use loop_interpolation_core::fdi_method::FdiMethod;
use loop_interpolation_core::mesh_method::MeshMethod;

/// Length of each side of the box `[0, SIDE]^3`.
const SIDE: f64 = 4.0;

/// The solvers. The number is the number of nodes on each side of the grid.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Case {
    Grid(usize),
    GridMultigrid(usize),
    GridBounds(usize),
    Pli(usize),
    PliBounds(usize),
    P2(usize),
    P2Bounds(usize),
}

/// Cases that are small. Each solve is fast.
const SMALL: [Case; 7] = [
    Case::Grid(12),
    Case::GridMultigrid(12),
    Case::GridBounds(12),
    Case::Pli(7),
    Case::PliBounds(7),
    Case::P2(5),
    Case::P2Bounds(5),
];

/// Cases with a solve that is long enough to cancel in its middle.
const LONG: [Case; 7] = [
    Case::Grid(28),
    Case::GridMultigrid(32),
    Case::GridBounds(20),
    Case::Pli(20),
    Case::PliBounds(20),
    Case::P2(7),
    Case::P2Bounds(6),
];

/// A method of the case, with its data.
fn method(case: Case) -> Box<dyn Interpolator> {
    let (n, bounds) = match case {
        Case::Grid(n) | Case::GridMultigrid(n) | Case::Pli(n) | Case::P2(n) => (n, false),
        Case::GridBounds(n) | Case::PliBounds(n) | Case::P2Bounds(n) => (n, true),
    };
    let grid = StructuredGrid3D::new([0.0; 3], [n; 3], [SIDE / (n - 1) as f64; 3]);
    let mut points = inner_points();
    let mut method: Box<dyn Interpolator> = match case {
        Case::Grid(_) | Case::GridBounds(_) => Box::new(FdiMethod::new(grid, None).expect("fdi")),
        Case::GridMultigrid(_) => {
            let mut m = FdiMethod::new(grid, None).expect("fdi");
            m.set_setting("preconditioner", SettingValue::Text("multigrid".into()))
                .expect("preconditioner");
            Box::new(m)
        }
        Case::Pli(_) | Case::PliBounds(_) => {
            let mesh = Arc::new(TetraSupport::from_grid(&grid, Order::P1, None).expect("a mesh"));
            Box::new(MeshMethod::new_pli(mesh).expect("pli"))
        }
        Case::P2(_) | Case::P2Bounds(_) => {
            let mesh = Arc::new(TetraSupport::from_grid(&grid, Order::P2, None).expect("a mesh"));
            // Without data in the corner elements the P2 system is singular.
            points.extend(corner_points(&mesh));
            Box::new(MeshMethod::new_p2(mesh).expect("p2"))
        }
    };
    // A small tolerance gives many iterations.
    method
        .set_setting(setting::TOL, SettingValue::Float(1e-12))
        .expect("tol");
    method
        .set_setting(setting::MAX_ITER, SettingValue::Int(100_000))
        .expect("max_iter");
    let values: Vec<f64> = points
        .chunks(3)
        .map(|p| p[0] + 0.2 * (2.0 * p[1]).sin())
        .collect();
    let weights = vec![1.0; values.len()];
    let value = Observation::Value {
        points,
        values,
        weights,
    };
    method.add_observation(value).expect("the data");
    if bounds {
        // The data want about 3 here, so the bound acts.
        let points = [[3.0, 0.7, 0.6], [3.0, 2.2, 1.3], [3.0, 3.1, 3.4]].concat();
        method
            .add_observation(Observation::ValueBound {
                points,
                lower: vec![-10.0; 3],
                upper: vec![2.7; 3],
                weights: vec![1.0; 3],
            })
            .expect("the bounds");
    }
    method
}

/// 40 points in the box: a low discrepancy sequence.
fn inner_points() -> Vec<f64> {
    (1..=40)
        .flat_map(|i| [2f64, 3.0, 5.0].map(|p| 0.1 + 3.8 * (i as f64 * p.sqrt()).fract()))
        .collect()
}

/// The centres of the elements that have only one neighbour.
fn corner_points(mesh: &TetraSupport) -> Vec<f64> {
    (0..mesh.n_elements())
        .filter(|&e| {
            let n = mesh.neighbours(e);
            n.iter().filter(|&&i| i != NO_NEIGHBOUR).count() == 1
        })
        .flat_map(|e| mesh.barycentre(e))
        .collect()
}

fn bits(values: &[f64]) -> Vec<u64> {
    values.iter().map(|v| v.to_bits()).collect()
}

/// Run a solve of `method`. A second thread sets the flag after `wait`.
fn cancel_after(method: &mut dyn Interpolator, wait: Duration) -> Result<(), CoreError> {
    let flag = AtomicBool::new(false);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(wait);
            flag.store(true, Ordering::Relaxed);
        });
        method.solve_cancellable(Some(&flag)).map(|_| ())
    })
}

#[test]
fn a_flag_that_is_never_set_changes_no_bit() {
    for case in SMALL {
        let mut plain = method(case);
        let expected = plain.solve().expect("solve");
        assert!(expected.iterations > 1, "{case:?}: the solve must iterate");
        let flag = AtomicBool::new(false);
        for cancel in [None, Some(&flag)] {
            let mut m = method(case);
            let report = m.solve_cancellable(cancel).expect("solve_cancellable");
            assert_eq!(bits(m.values()), bits(plain.values()), "{case:?}");
            assert_eq!(report.iterations, expected.iterations, "{case:?}");
            assert_eq!(report.residual, expected.residual, "{case:?}");
        }
    }
}

#[test]
fn a_flag_that_is_set_starts_no_solve() {
    let flag = AtomicBool::new(true);
    for case in SMALL {
        let mut m = method(case);
        let result = m.solve_cancellable(Some(&flag));
        assert_eq!(result.err(), Some(CoreError::Cancelled), "{case:?}");
        assert!(m.values().is_empty(), "{case:?}: there is no solution");
    }
}

#[test]
fn a_cancel_stops_a_solve_and_keeps_the_last_solution() {
    for case in LONG {
        let mut m = method(case);
        let n = {
            m.solve().expect("first solve");
            m.values().len()
        };
        // Each solve starts from zero, so each one has the same iterations.
        m.set_start(&vec![0.0; n]).expect("start");
        let start = Instant::now();
        let full = m.solve().expect("full solve");
        let time = start.elapsed();
        let solution = bits(m.values());
        println!("{case:?}: {} iterations in {time:?}", full.iterations);

        // The cancel comes at half the time of the solve, so no fixed wait is necessary. One
        // attempt can be late on a busy computer. A solver that ignores the flag fails them all.
        let cancelled = (1..=3).any(|attempt| {
            m.set_start(&vec![0.0; n]).expect("start");
            let result = cancel_after(m.as_mut(), time / (2 * attempt));
            if let Err(e) = &result {
                assert_eq!(*e, CoreError::Cancelled, "{case:?}");
            }
            assert_eq!(bits(m.values()), solution, "{case:?}: the last solution");
            result.is_err()
        });
        assert!(cancelled, "{case:?}: the solve did not stop ({time:?})");

        // The cancel keeps the start of the caller. The next solve does all the iterations.
        let again = m.solve().expect("solve after the cancel");
        assert_eq!(again.iterations, full.iterations, "{case:?}");
        assert_eq!(bits(m.values()), solution, "{case:?}: after the cancel");
    }
}
