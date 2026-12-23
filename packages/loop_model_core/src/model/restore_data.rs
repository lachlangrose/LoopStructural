//! Restore of the constraint data through the faults.

use crate::fault::{FaultChain, Side};
use crate::model::PAR_MIN_POINTS;
use crate::model::build::{Data, Table};
use loop_common_core::transform::RigidTransform;
use std::sync::Arc;

/// Corners of a regular tetrahedron with centre `p` and edge scale `scale`.
pub fn regular_tetrahedron(p: [f64; 3], scale: f64) -> [[f64; 3]; 4] {
    let a = (8.0f64 / 9.0).sqrt();
    let b = (2.0f64 / 9.0).sqrt();
    let c = (2.0f64 / 3.0).sqrt();
    let unit = [
        [a, 0.0, -1.0 / 3.0],
        [-b, c, -1.0 / 3.0],
        [-b, -c, -1.0 / 3.0],
        [0.0, 0.0, 1.0],
    ];
    unit.map(|u| std::array::from_fn(|k| p[k] + u[k] * scale))
}

/// Gradient of the linear function with `values` at the 4 `corners`.
pub fn gradient_from_tetrahedron(corners: &[[f64; 3]; 4], values: [f64; 4]) -> [f64; 3] {
    // Solve m g = dv, with the edge vectors from corner 0 as the rows of m (Cramer's rule).
    let m: [[f64; 3]; 3] =
        std::array::from_fn(|i| std::array::from_fn(|k| corners[i + 1][k] - corners[0][k]));
    let dv: [f64; 3] = std::array::from_fn(|i| values[i + 1] - values[0]);
    let det = |m: &[[f64; 3]; 3]| {
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    };
    let d = det(&m);
    std::array::from_fn(|k| {
        let mut mk = m;
        for i in 0..3 {
            mk[i][k] = dv[i];
        }
        det(&mk) / d
    })
}

/// World point from a local point: `R^T q + origin`.
fn to_world(frame: &Option<RigidTransform>, q: [f64; 3]) -> [f64; 3] {
    frame.map_or(q, |f| f.to_world(q))
}

/// World vector from a local vector: `R^T v`.
fn to_world_vector(frame: &Option<RigidTransform>, v: [f64; 3]) -> [f64; 3] {
    frame.map_or(v, |f| f.vector_to_world(v))
}

/// Local vector from a world vector: `R v`.
fn to_local_vector(frame: &Option<RigidTransform>, v: [f64; 3]) -> [f64; 3] {
    frame.map_or(v, |f| f.vector_to_local(v))
}

/// Local point from a world point: `R (p - origin)`.
fn to_local(frame: &Option<RigidTransform>, p: [f64; 3]) -> [f64; 3] {
    frame.map_or(p, |f| f.to_local(p))
}

/// The vector `v` at the point `q` after the fault `f`, from a tetrahedron of the edge scale
/// `scale` around `q`.
fn turn_vector(
    chain: &FaultChain,
    f: usize,
    q: [f64; 3],
    v: [f64; 3],
    scale: f64,
    sides: &[Side],
    done: &[bool],
) -> [f64; 3] {
    let mut t = regular_tetrahedron(q, scale);
    let c: [f64; 4] = std::array::from_fn(|i| (0..3).map(|k| (t[i][k] - q[k]) * v[k]).sum());
    for corner in t.iter_mut() {
        *corner = chain.apply(f, *corner, false, sides, done);
    }
    gradient_from_tetrahedron(&t, c)
}

/// Force the side of the fault `f` (and of its cutters that are not yet restored) to the side
/// of the point `q`: the sign of coordinate 0, and 0 is the hanging wall. With no value of one
/// of the 3 coordinates there is no displacement at `q`, so the fault is absent.
fn force_side_of(chain: &FaultChain, f: usize, q: [f64; 3], sides: &mut [Side], done: &[bool]) {
    for &c in &chain.faults[f].cutters {
        if !done[c] && sides[c] == Side::Free {
            force_side_of(chain, c, q, sides, done);
        }
    }
    let [g, g1, g2] = [0, 1, 2].map(|k| chain.frame_value(f, k, q, sides, done));
    sides[f] = if g.is_nan() || g1.is_nan() || g2.is_nan() {
        Side::Absent
    } else if g < 0.0 {
        Side::Foot
    } else {
        Side::Hanging
    };
}

/// The chain that turns the vectors through the fault `f`, or `None` if `chain` can do it.
/// The fault has no regions, so a region edge at the point does not divide the tetrahedron.
/// With all its cutters restored it has no cutters, so it moves the corners with the element
/// steps: the error of the fixed steps is large for a small tetrahedron.
// shortcut: this copies the node values of one frame, once for each fault of a job. Put the
// frame of `Fault` behind an `Arc` if large grids make this slow.
fn whole_fault(chain: &FaultChain, f: usize, done: &[bool]) -> Option<FaultChain> {
    let fault = &chain.faults[f];
    let restored = !fault.cutters.is_empty() && fault.cutters.iter().all(|&c| done[c]);
    (restored || fault.regions.iter().any(|r| !r.is_empty())).then(|| {
        let mut whole = chain.clone();
        let fault = Arc::make_mut(&mut whole.faults[f]);
        fault.regions = Default::default();
        if restored {
            fault.cutters.clear();
        }
        whole
    })
}

/// Restore the world point `p` through `order`, and the world `vectors` at `p` through
/// `vector_order`. Each fault moves the point and the tetrahedron of a vector on one side:
/// the side of the point. So the jump of a fault at the point does not go into a vector.
/// The regions of a fault control the movement of the point, not of the tetrahedron.
/// `scale` is the edge scale of the tetrahedron.
pub fn restore_on_one_side(
    chain: &FaultChain,
    order: &[usize],
    vector_order: &[usize],
    p: [f64; 3],
    mut vectors: [[f64; 3]; 3],
    scale: f64,
) -> ([f64; 3], [[f64; 3]; 3]) {
    let n = chain.faults.len();
    let mut q = p;
    let mut done = vec![false; n];
    for &f in vector_order {
        let mut sides = vec![Side::Free; n];
        force_side_of(chain, f, q, &mut sides, &done);
        // An absent fault moves no corner, so it needs no copy.
        let whole = (sides[f] != Side::Absent)
            .then(|| whole_fault(chain, f, &done))
            .flatten();
        let turning = whole.as_ref().unwrap_or(chain);
        vectors = vectors.map(|v| turn_vector(turning, f, q, v, scale, &sides, &done));
        q = chain.apply(f, q, false, &sides, &done);
        done[f] = true;
    }
    let mut p = p;
    let mut done = vec![false; n];
    for &f in order {
        if !done[f] {
            let mut sides = vec![Side::Free; n];
            force_side_of(chain, f, p, &mut sides, &done);
            p = chain.apply(f, p, false, &sides, &done);
            done[f] = true;
        }
    }
    (p, vectors)
}

/// Restore the rows of one table. `vector_order` is `Some` for a table with a vector in columns 3..6.
fn restore_table(
    chain: &FaultChain,
    frame: &Option<RigidTransform>,
    order: &[usize],
    vector_order: Option<&[usize]>,
    table: &Table,
    threads: usize,
) -> Table {
    let cols = table.cols;
    // A vector table needs the 3 point and 3 vector columns.
    if vector_order.is_some() && cols < 6 {
        return table.clone();
    }
    let sides = vec![Side::Free; chain.faults.len()];
    let restored = vec![false; chain.faults.len()];
    let row = |src: &[f64], dst: &mut [f64]| {
        dst.copy_from_slice(src);
        let p = to_world(frame, [src[0], src[1], src[2]]);
        if let Some(vo) = vector_order {
            let mut v = to_world_vector(frame, [src[3], src[4], src[5]]);
            let mut q = p;
            let mut done = restored.clone();
            for &f in vo {
                v = turn_vector(chain, f, q, v, 1.0, &sides, &done);
                q = chain.apply(f, q, false, &sides, &done);
                done[f] = true;
            }
            dst[3..6].copy_from_slice(&to_local_vector(frame, v));
        }
        let p = chain.restore(order, p, false, &sides, &restored);
        dst[0..3].copy_from_slice(&to_local(frame, p));
    };
    let mut out = table.values.clone();
    if cols >= 3 {
        #[cfg(feature = "parallel")]
        if out.len() / cols >= PAR_MIN_POINTS {
            use rayon::prelude::*;
            crate::fault::pool::scoped(threads, || {
                out.par_chunks_mut(cols)
                    .zip(table.values.par_chunks(cols))
                    .for_each(|(d, s)| row(s, d));
            });
            return Table { cols, values: out };
        }
        let _ = (threads, PAR_MIN_POINTS);
        for (d, s) in out.chunks_mut(cols).zip(table.values.chunks(cols)) {
            row(s, d);
        }
    }
    Table { cols, values: out }
}

/// Restore the points and rotate the vectors of `data` through the faults (world frame).
pub fn restore_data(
    chain: &FaultChain,
    frame: &Option<RigidTransform>,
    order: &[usize],
    vector_order: &[usize],
    data: &Data,
    threads: usize,
) -> Data {
    let plain = |t: &Table| restore_table(chain, frame, order, None, t, threads);
    let vect = |t: &Table| restore_table(chain, frame, order, Some(vector_order), t, threads);
    Data {
        value: plain(&data.value),
        gradient: vect(&data.gradient),
        normal: vect(&data.normal),
        tangent: vect(&data.tangent),
        interface: plain(&data.interface),
        inequality: plain(&data.inequality),
        inequality_pairs: plain(&data.inequality_pairs),
    }
}
