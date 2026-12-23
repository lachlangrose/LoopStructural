//! Apply and restore fault displacement.

use super::{FaultChain, GridField, Side};
use crate::mesh::field::{FieldEval, SupportField, TetraField};
use crate::mesh::search::Search;
use loop_common_core::mesh::Order;

/// Bisections that find where a step leaves the mask: 2^-30 of the step length.
const BOUNDARY_BISECTIONS: usize = 30;
/// |D| next to the boundary, as a fraction of |D| at the step start, below which
/// D tapers to 0 instead of a jump to 0.
const TAPER: f64 = 1e-3;

/// The members of a frame whose slip is stepped one element at a time.
enum Stepping<'a> {
    /// One structured grid: a step for each cell.
    Cells([&'a GridField; 3]),
    /// One P1 tetrahedral mesh: a step for each tetrahedron.
    Tets([&'a TetraField; 3]),
}

/// Put the frame value `v` on the side `side` of the fault. NaN stays NaN.
/// A side other than the hanging wall or the foot wall gives `v` unchanged.
pub fn force_side(v: f64, side: Side, epsilon: f64) -> f64 {
    let s = match side {
        Side::Hanging => 1.0,
        Side::Foot => -1.0,
        _ => return v,
    };
    if v.is_nan() {
        v
    } else {
        s * v.abs().max(epsilon)
    }
}

impl FaultChain {
    /// Return the displacement of one fault at world points, in model units. No side is
    /// forced and no fault is restored. The sign is as in Python `evaluate_displacement`.
    /// It is 0 where the frame has no value: outside the support or outside a region.
    pub fn displacement(&self, fault: usize, world: &[[f64; 3]]) -> Vec<f64> {
        let sides = vec![Side::Free; self.faults.len()];
        let restored = vec![false; self.faults.len()];
        let scale = self.faults[fault].displacement;
        world
            .iter()
            .map(|&p| {
                let (g, _) = self.frame_values_at(fault, p, &sides, &restored);
                self.displacement_fraction(fault, g, &sides) * scale
            })
            .collect()
    }

    /// Move the point `p` through one fault. Use `reverse` to undo the displacement.
    pub fn apply(
        &self,
        fault: usize,
        p: [f64; 3],
        reverse: bool,
        sides: &[Side],
        restored: &[bool],
    ) -> [f64; 3] {
        if sides[fault] == Side::Absent {
            return p;
        }
        let f = &self.faults[fault];
        let sign = if reverse { -1.0 } else { 1.0 };
        let ([mut gx, mut gy, mut gz], mut q) = self.frame_values_at(fault, p, sides, restored);
        let mut fraction = self.displacement_fraction(fault, [gx, gy, gz], sides);
        // The mask uses the fraction before the displacement scale, as the Python code does.
        if fraction.abs().partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
            return p;
        }
        let d = fraction * f.displacement * sign;
        match self.cell_stepping_members(fault) {
            Some(Stepping::Cells(m)) => {
                return self.integrate_cells(fault, m, p, d, sign, sides, restored);
            }
            Some(Stepping::Tets(m)) => {
                return self.integrate_tets(fault, m, p, d, sign, sides, restored);
            }
            None => {}
        }
        // shortcut: a frame that younger faults cut keeps the fixed-step Euler loop, which
        // jumps at the element faces; upgrade when that frame gets element stepping.
        let mut p = p;
        for step in 0..f.steps {
            if step > 0 {
                ([gx, gy, gz], q) = self.frame_values_at(fault, p, sides, restored);
                fraction = self.displacement_fraction(fault, [gx, gy, gz], sides);
            }
            let mut g = f.slip_direction(q);
            // A cut frame has no single gradient on a cutting fault (#425): use the plain grid gradient.
            if g.iter().any(|v| v.is_nan())
                && !p.iter().any(|v| v.is_nan())
                && !f.cutters.is_empty()
            {
                g = f.slip_direction(p);
            }
            // No direction (a gate): the point stops. A NaN must not move it.
            if f.direction.is_some() && g.iter().any(|v| v.is_nan()) {
                break;
            }
            let ok = !(gx.is_nan() || gy.is_nan() || gz.is_nan());
            let d = fraction * f.displacement * sign;
            let mag = if ok {
                g.iter().map(|v| v * v).sum::<f64>().sqrt()
            } else {
                0.0
            };
            if mag > 0.0 {
                g = g.map(|v| v / mag);
            }
            let scale = (1.0 / f.steps as f64) * d;
            for i in 0..3 {
                p[i] += g[i] * scale;
            }
        }
        p
    }

    /// Return the three frame members if the slip of `fault` is stepped element by
    /// element, or None for the fixed-step Euler loop. This is the place to choose the
    /// integration method of a fault. As Python `FaultSegment._shared_frame_members`:
    /// the three members are on one grid (or one P1 `TetMesh`) with the same transform,
    /// no fault cuts the frame, and the members have the same regions.
    fn cell_stepping_members(&self, fault: usize) -> Option<Stepping<'_>> {
        let f = &self.faults[fault];
        if !f.cutters.is_empty() {
            return None;
        }
        // Python compares the region lists of the members. Here only `regions[0]` can be
        // different (it alone gets the abut regions), and then it is longer. So equal
        // lengths mean equal lists, and the integration checks one list for all members.
        if !f.regions.iter().all(|r| r.len() == f.regions[1].len()) {
            return None;
        }
        match &f.frame {
            [
                SupportField::Grid(a),
                SupportField::Grid(b),
                SupportField::Grid(c),
            ] => {
                let same = |x: &GridField| {
                    x.grid.origin == b.grid.origin
                        && x.grid.nsteps == b.grid.nsteps
                        && x.grid.step_vector == b.grid.step_vector
                        && x.frame == b.frame
                };
                let grid = &b.grid;
                let usable = grid.nsteps.iter().all(|&n| n >= 2)
                    && grid.step_vector.iter().all(|&h| h > 0.0);
                (same(a) && same(c) && usable).then_some(Stepping::Cells([a, b, c]))
            }
            [
                SupportField::Tetra(a),
                SupportField::Tetra(b),
                SupportField::Tetra(c),
            ] => {
                // Only the Python `TetMesh` (cells of 5 P1 tetrahedra): its gradient is
                // constant in each element.
                let cells = matches!(*b.search, Search::Cells { .. });
                let same = |x: &TetraField| {
                    x.support.digest() == b.support.digest()
                        && x.support.frame() == b.support.frame()
                        && x.search == b.search
                };
                let usable = cells && b.support.order() == Order::P1;
                (same(a) && same(c) && usable).then_some(Stepping::Tets([a, b, c]))
            }
            _ => None,
        }
    }

    /// Move `p` along the slip of `fault` with one 2nd-order (Heun) step for each cell
    /// of the grid of frame coordinate 1 (Pollock 1988). A step of fixed length that
    /// crosses a cell face uses the gradient of one cell for the whole step, so near
    /// points go to different places. Here a step ends at the face of its cell, and its
    /// second stage uses the polynomial of the same cell, so the result is continuous.
    /// `d` is the signed displacement at `p`. Port of Python `FaultSegment._integrate_cells`.
    /// The members share one grid and transform, so one trilinear lookup gives all three.
    /// With a `direction`, the slip is `t1` from the smoothed gradient of coordinate 0.
    #[allow(clippy::too_many_arguments)]
    fn integrate_cells(
        &self,
        fault: usize,
        members: [&GridField; 3],
        p: [f64; 3],
        d: f64,
        sign: f64,
        sides: &[Side],
        restored: &[bool],
    ) -> [f64; 3] {
        // Guard against a point that cannot leave a face: the last step uses the time left.
        const MAX_STEPS: usize = 1000;
        let f = &self.faults[fault];
        // The member that gives the slip: coordinate 0 with a `direction`, else coordinate 1.
        let field = members[if f.direction.is_some() { 0 } else { 1 }];
        let grid = &field.grid;
        let (lo, h) = (grid.origin, grid.step_vector);
        let ncell: [usize; 3] = std::array::from_fn(|a| grid.nsteps[a] - 1);
        let hi: [f64; 3] = std::array::from_fn(|a| lo[a] + h[a] * ncell[a] as f64);
        let hmin = h[0].min(h[1]).min(h[2]);
        let to_local = |q: [f64; 3]| field.frame.map_or(q, |t| t.to_local(q));
        let to_world = |q: [f64; 3]| field.frame.map_or(q, |t| t.to_world(q));
        // As `frame_values_at` (no cutters: the frame point is `q`), with one region
        // check and one grid lookup for the three members.
        let displacement = |q: [f64; 3]| {
            let l = to_local(q);
            // The exact box, as Python: the 1e-9 cell margin of the lookup would move
            // the frame edge that the bisection finds.
            let inside = (0..3).all(|a| l[a] >= lo[a] && l[a] <= hi[a])
                && f.regions[1]
                    .iter()
                    .all(|r| r.contains(self, q, sides, restored));
            let g = match grid.trilinear_coeffs(l).filter(|_| inside) {
                Some((corners, w)) => std::array::from_fn(|i| {
                    (0..8).map(|c| w[c] * members[i].data.get(corners[c])).sum()
                }),
                None => [f64::NAN; 3],
            };
            self.displacement_fraction(fault, g, sides) * f.displacement * sign
        };
        let unit = |v: [f64; 3]| {
            let n = norm(v);
            (n > 0.0).then(|| v.map(|x| x / n))
        };
        let frame_direction = f.direction.map(|t| t.in_frame(field.frame.as_ref()));
        // The unit slip direction in the grid frame, or None where there is none.
        let slip = |cell: [usize; 3], local: [f64; 3]| match &frame_direction {
            Some(t) => {
                let v = t.direction(1, smooth_gradient(field, cell, local));
                (!v[0].is_nan()).then_some(v)
            }
            None => unit(cell_gradient(field, cell, local)),
        };

        let mut p = p;
        if p.iter().any(|v| !v.is_finite()) {
            return p;
        }
        let mut t_left: f64 = 1.0;
        let mut prev = [0.0; 3]; // the direction of the last step, in the grid frame
        for iteration in 0..=MAX_STEPS {
            if t_left <= 1e-12 {
                break;
            }
            let d = if iteration == 0 { d } else { displacement(p) };
            let local = to_local(p);
            // A point without displacement or outside the frame stops, as in the Euler steps.
            if d == 0.0 || d.is_nan() || !(0..3).all(|a| local[a] >= lo[a] && local[a] <= hi[a]) {
                break;
            }
            // A point on a face takes the cell ahead of it in the direction of motion.
            let cell: [usize; 3] = std::array::from_fn(|a| {
                let q = (local[a] - lo[a]) / h[a] + 1e-6 * prev[a];
                q.floor().clamp(0.0, (ncell[a] - 1) as f64) as usize
            });
            let Some(u) = slip(cell, local) else {
                break;
            };
            let motion = u.map(|x| x * d.signum());
            let mut s = f64::INFINITY;
            for a in 0..3 {
                let face =
                    lo[a] + h[a] * (cell[a] as f64 + if motion[a] > 0.0 { 1.0 } else { 0.0 });
                let sa = (face - local[a]) / motion[a];
                if sa.is_finite() && sa >= 0.0 {
                    s = s.min(sa);
                }
            }
            let mut dt = t_left.min(s / d.abs());
            if dt.is_nan() || dt <= 0.0 {
                // A sliding path: the new cell points back across the face. Cross it.
                dt = t_left.min(0.5 * hmin / d.abs());
            }
            if iteration == MAX_STEPS {
                dt = t_left;
            }
            let k1 = u.map(|x| x * d);
            let trial: [f64; 3] = std::array::from_fn(|a| local[a] + k1[a] * dt);
            let d1 = displacement(to_world(trial));
            if d1 == 0.0 || d1.is_nan() {
                // The slip stops inside this step. Find where on the first stage by bisection.
                let (mut a, mut b, mut da) = (0.0, dt, d);
                for _ in 0..BOUNDARY_BISECTIONS {
                    let m = 0.5 * (a + b);
                    let dm = displacement(to_world(std::array::from_fn(|i| local[i] + k1[i] * m)));
                    if dm == 0.0 || dm.is_nan() {
                        b = m;
                    } else {
                        (a, da) = (m, dm);
                    }
                }
                // Where D jumps to 0 (a mask or the frame edge) the path stops there; a Heun
                // step would stop up to half a cell away. Where the profile tapers to 0 the
                // path slows and does not reach it: keep the Heun step.
                if da.abs() > TAPER * d.abs() {
                    return to_world(std::array::from_fn(|i| local[i] + k1[i] * b));
                }
            }
            // The polynomial of the start cell, extended past the face: another cell
            // would bring the jumps back.
            let u1 = slip(cell, trial).unwrap_or(u);
            let step: [f64; 3] = std::array::from_fn(|a| 0.5 * dt * (k1[a] + u1[a] * d1));
            p = to_world(std::array::from_fn(|a| local[a] + step[a]));
            t_left -= dt;
            prev = unit(step).unwrap_or(motion);
        }
        p
    }

    /// Move `p` along the slip of `fault` with one 2nd-order (Heun) step for each
    /// tetrahedron of the P1 mesh of frame coordinate 1. As `integrate_cells`: the
    /// gradient is constant in each element and jumps at its faces. Where the gradients of
    /// two elements point at each other, a path has no way forward and near points go to
    /// different places. So the slip direction is `TetraField::node_gradients` interpolated
    /// in the element: it is continuous. A step ends at the exit face of its element, and
    /// the second stage uses the polynomial of the same element.
    /// Port of Python `FaultSegment._integrate_tets`. With a `direction`, the slip is `t1`
    /// from the node gradients of coordinate 0.
    #[allow(clippy::too_many_arguments)]
    fn integrate_tets(
        &self,
        fault: usize,
        members: [&TetraField; 3],
        p: [f64; 3],
        d: f64,
        sign: f64,
        sides: &[Side],
        restored: &[bool],
    ) -> [f64; 3] {
        // Guard against a point that cannot leave a face: the last step uses the time left.
        const MAX_STEPS: usize = 1000;
        let f = &self.faults[fault];
        // As `integrate_cells`: the member that gives the slip.
        let field = members[if f.direction.is_some() { 0 } else { 1 }];
        let mesh = &*field.support;
        let Search::Cells { step_vector: h, .. } = &*field.search else {
            unreachable!("cell_stepping_members accepts only a TetMesh search")
        };
        let hmin = h[0].min(h[1]).min(h[2]);
        let frame = mesh.frame();
        let to_local = |q: [f64; 3]| frame.map_or(q, |t| t.to_local(q));
        let to_world = |q: [f64; 3]| frame.map_or(q, |t| t.to_world(q));
        let locate = |q: [f64; 3]| field.search.locate(mesh, q);
        // As `frame_values_at` (no cutters: the frame point is `q`), with one region
        // check and one element search for the three members.
        let displacement = |q: [f64; 3]| {
            let inside = f.regions[1]
                .iter()
                .all(|r| r.contains(self, q, sides, restored));
            let g = match locate(to_local(q)).filter(|_| inside) {
                Some(l) => {
                    let nodes = mesh.element(l.element);
                    std::array::from_fn(|i| {
                        (0..4)
                            .map(|k| l.bary[k] * members[i].values[nodes[k] as usize])
                            .sum()
                    })
                }
                None => [f64::NAN; 3],
            };
            self.displacement_fraction(fault, g, sides) * f.displacement * sign
        };
        let node_gradients = field.node_gradients();
        let frame_direction = f.direction.map(|t| t.in_frame(frame));
        // The unit slip direction, or None where there is none.
        let direction = |element: usize, bary: [f64; 4]| {
            let nodes = mesh.element(element);
            let g: [f64; 3] = std::array::from_fn(|a| {
                (0..4)
                    .map(|k| bary[k] * node_gradients[nodes[k] as usize][a])
                    .sum()
            });
            if let Some(t) = &frame_direction {
                let v = t.direction(1, g);
                return (!v[0].is_nan()).then_some(v);
            }
            let n = norm(g);
            (n > 0.0).then(|| g.map(|x| x / n))
        };
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];

        let mut p = p;
        if p.iter().any(|v| !v.is_finite()) {
            return p;
        }
        let mut t_left: f64 = 1.0;
        for iteration in 0..=MAX_STEPS {
            if t_left <= 1e-12 {
                break;
            }
            let d = if iteration == 0 { d } else { displacement(p) };
            let local = to_local(p);
            // A point without displacement or outside the frame stops, as in the Euler steps.
            let Some(here) = locate(local).filter(|_| d != 0.0 && !d.is_nan()) else {
                break;
            };
            let Some(u) = direction(here.element, here.bary) else {
                break;
            };
            let motion = u.map(|x| x * d.signum());
            // A point on a face takes the element ahead of it in the direction of motion;
            // a probe past the border of the mesh uses the element of the point itself.
            let probe: [f64; 3] = std::array::from_fn(|a| local[a] + 1e-6 * h[a] * motion[a]);
            let element = locate(probe).map_or(here.element, |l| l.element);
            let bg = mesh.bary_gradients(element);
            let nodes = mesh.element(element);
            // The barycentric coordinates of the point, and the exit along the ray.
            let v0 = mesh.nodes()[nodes[0] as usize];
            let r0: [f64; 3] = std::array::from_fn(|a| local[a] - v0[a]);
            let bary: [f64; 4] =
                std::array::from_fn(|k| dot(bg[k], r0) + if k == 0 { 1.0 } else { 0.0 });
            let rate = bg.map(|grad| dot(grad, motion));
            let mut s = f64::INFINITY;
            for k in 0..4 {
                let sk = -bary[k] / rate[k];
                if rate[k] < 0.0 && sk.is_finite() && sk >= 0.0 {
                    s = s.min(sk);
                }
            }
            let mut dt = t_left.min(s / d.abs());
            if dt.is_nan() || dt <= 0.0 {
                // The path grazes an edge or a face: a short step instead of a step of zero.
                dt = t_left.min(0.5 * hmin / d.abs());
            }
            if iteration == MAX_STEPS {
                dt = t_left;
            }
            let k1 = u.map(|x| x * d);
            let trial: [f64; 3] = std::array::from_fn(|a| local[a] + k1[a] * dt);
            let d1 = displacement(to_world(trial));
            if d1 == 0.0 || d1.is_nan() {
                // As `integrate_cells`: the slip stops inside this step. Find where on the
                // first stage by bisection; stop there at a jump, keep the step at a taper.
                let (mut a, mut b, mut da) = (0.0, dt, d);
                for _ in 0..BOUNDARY_BISECTIONS {
                    let m = 0.5 * (a + b);
                    let dm = displacement(to_world(std::array::from_fn(|i| local[i] + k1[i] * m)));
                    if dm == 0.0 || dm.is_nan() {
                        b = m;
                    } else {
                        (a, da) = (m, dm);
                    }
                }
                if da.abs() > TAPER * d.abs() {
                    return to_world(std::array::from_fn(|i| local[i] + k1[i] * b));
                }
            }
            // The second stage uses the polynomial of the same element.
            let end = std::array::from_fn(|k| bary[k] + rate[k] * d.abs() * dt);
            let u1 = direction(element, end).unwrap_or([0.0; 3]);
            let step: [f64; 3] = std::array::from_fn(|a| 0.5 * dt * (k1[a] + u1[a] * d1));
            p = to_world(std::array::from_fn(|a| local[a] + step[a]));
            t_left -= dt;
        }
        p
    }

    /// Move the point `p` through the faults in `order`. A fault that is already
    /// restored is skipped, and each fault is marked done after it moves the point.
    pub fn restore(
        &self,
        order: &[usize],
        p: [f64; 3],
        reverse: bool,
        sides: &[Side],
        restored: &[bool],
    ) -> [f64; 3] {
        // A chain of up to 64 faults uses a stack copy of `restored`: no allocation.
        let mut stack = [false; 64];
        let mut heap;
        let done: &mut [bool] = if restored.len() <= 64 {
            let d = &mut stack[..restored.len()];
            d.copy_from_slice(restored);
            d
        } else {
            heap = restored.to_vec();
            &mut heap
        };
        let mut p = p;
        for &f in order {
            if done[f] {
                continue;
            }
            p = self.apply(f, p, reverse, sides, done);
            done[f] = true;
        }
        p
    }

    /// Return one frame coordinate of a fault at `p`, with the region mask applied.
    pub fn frame_value(
        &self,
        fault: usize,
        coordinate: usize,
        p: [f64; 3],
        sides: &[Side],
        restored: &[bool],
    ) -> f64 {
        self.frame_value_at(fault, coordinate, p, &mut None, sides, restored)
    }

    /// As `frame_value`, but with no region of the coordinate applied (the uncut value).
    pub fn frame_value_uncut(
        &self,
        fault: usize,
        coordinate: usize,
        p: [f64; 3],
        sides: &[Side],
        restored: &[bool],
    ) -> f64 {
        let q = self.frame_point(fault, p, sides, restored);
        self.faults[fault].frame[coordinate].value(q)
    }

    /// As `frame_value`. `q` holds the frame point of `p` once it is known.
    fn frame_value_at(
        &self,
        fault: usize,
        coordinate: usize,
        p: [f64; 3],
        q: &mut Option<[f64; 3]>,
        sides: &[Side],
        restored: &[bool],
    ) -> f64 {
        let f = &self.faults[fault];
        if !f.regions[coordinate]
            .iter()
            .all(|r| r.contains(self, p, sides, restored))
        {
            return f64::NAN;
        }
        let q = *q.get_or_insert_with(|| self.frame_point(fault, p, sides, restored));
        f.frame[coordinate].value(q)
    }

    /// Move all points through the faults in `order`. Use `threads` threads
    /// (0 is all cores) with the feature `parallel`; otherwise `threads` has no effect.
    pub fn restore_batch(
        &self,
        order: &[usize],
        points: &[[f64; 3]],
        reverse: bool,
        sides: &[Side],
        restored: &[bool],
        threads: usize,
    ) -> Vec<[f64; 3]> {
        self.batch(points, threads, |p| {
            self.restore(order, p, reverse, sides, restored)
        })
    }

    /// Return one frame coordinate of a fault at all points.
    pub fn frame_value_batch(
        &self,
        fault: usize,
        coordinate: usize,
        points: &[[f64; 3]],
        sides: &[Side],
        restored: &[bool],
        threads: usize,
    ) -> Vec<f64> {
        self.batch(points, threads, |p| {
            self.frame_value(fault, coordinate, p, sides, restored)
        })
    }

    #[cfg(feature = "parallel")]
    fn batch<T: Send>(
        &self,
        points: &[[f64; 3]],
        threads: usize,
        f: impl Fn([f64; 3]) -> T + Sync + Send,
    ) -> Vec<T> {
        use rayon::prelude::*;
        super::pool::scoped(threads, || points.par_iter().map(|&p| f(p)).collect())
    }

    #[cfg(not(feature = "parallel"))]
    fn batch<T>(&self, points: &[[f64; 3]], _threads: usize, f: impl Fn([f64; 3]) -> T) -> Vec<T> {
        points.iter().map(|&p| f(p)).collect()
    }

    /// Return the point at which the frame of `fault` is read: `p` restored
    /// through the cutters that are not yet restored.
    fn frame_point(
        &self,
        fault: usize,
        p: [f64; 3],
        sides: &[Side],
        restored: &[bool],
    ) -> [f64; 3] {
        let cutters = &self.faults[fault].cutters;
        if cutters.iter().all(|&c| restored[c]) {
            p
        } else {
            self.restore(cutters, p, false, sides, restored)
        }
    }

    /// Return the three frame coordinates of `fault` at `p` and the frame point of `p`.
    fn frame_values_at(
        &self,
        fault: usize,
        p: [f64; 3],
        sides: &[Side],
        restored: &[bool],
    ) -> ([f64; 3], [f64; 3]) {
        let mut q = None;
        let g = std::array::from_fn(|i| self.frame_value_at(fault, i, p, &mut q, sides, restored));
        let q = q.unwrap_or_else(|| self.frame_point(fault, p, sides, restored));
        (g, q)
    }

    /// Return the displacement at the frame coordinates as a fraction of the displacement.
    /// Return zero if a coordinate is NaN.
    fn displacement_fraction(&self, fault: usize, g: [f64; 3], sides: &[Side]) -> f64 {
        let side = sides[fault];
        let forced = force_side(g[0], side, self.block.side_epsilon);
        if forced.is_nan() || g[1].is_nan() || g[2].is_nan() {
            return 0.0;
        }
        self.faults[fault]
            .profile
            .block_displacement(g[0], forced, g[1], g[2], side, &self.block)
    }
}

fn norm(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// Return the gradient, in the grid frame, of the trilinear polynomial of `cell` at the
/// local point `local`. The polynomial is not clipped to the cell.
fn cell_gradient(field: &GridField, cell: [usize; 3], local: [f64; 3]) -> [f64; 3] {
    let grid = &field.grid;
    let (lo, h) = (grid.origin, grid.step_vector);
    let t: [f64; 3] = std::array::from_fn(|a| (local[a] - lo[a]) / h[a] - cell[a] as f64);
    let mut g = [0.0; 3];
    for corner in 0..8 {
        let b = [corner & 1, (corner >> 1) & 1, (corner >> 2) & 1];
        let v = field
            .data
            .get(grid.index(cell[0] + b[0], cell[1] + b[1], cell[2] + b[2]));
        let w: [f64; 3] = std::array::from_fn(|a| if b[a] == 0 { 1.0 - t[a] } else { t[a] });
        let dw: [f64; 3] = std::array::from_fn(|a| if b[a] == 0 { -1.0 } else { 1.0 });
        g[0] += v * dw[0] * w[1] * w[2] / h[0];
        g[1] += v * w[0] * dw[1] * w[2] / h[1];
        g[2] += v * w[0] * w[1] * dw[2] / h[2];
    }
    g
}

/// Return the gradient, in the grid frame, at the local point `local`: the central
/// differences at the 8 nodes of `cell` (one-sided at the border of the grid), trilinear in
/// the cell. It is continuous across the faces. The polynomial is not clipped to the cell.
fn smooth_gradient(field: &GridField, cell: [usize; 3], local: [f64; 3]) -> [f64; 3] {
    let grid = &field.grid;
    let (lo, h) = (grid.origin, grid.step_vector);
    let t: [f64; 3] = std::array::from_fn(|a| (local[a] - lo[a]) / h[a] - cell[a] as f64);
    let value = |n: [usize; 3]| field.data.get(grid.index(n[0], n[1], n[2]));
    let mut g = [0.0; 3];
    for corner in 0..8 {
        let b = [corner & 1, (corner >> 1) & 1, (corner >> 2) & 1];
        let node: [usize; 3] = std::array::from_fn(|a| cell[a] + b[a]);
        let weight: f64 = (0..3)
            .map(|a| if b[a] == 0 { 1.0 - t[a] } else { t[a] })
            .product();
        for a in 0..3 {
            let (mut below, mut above) = (node, node);
            below[a] = node[a].saturating_sub(1);
            above[a] = (node[a] + 1).min(grid.nsteps[a] - 1);
            let length = (above[a] - below[a]) as f64 * h[a];
            g[a] += weight * (value(above) - value(below)) / length;
        }
    }
    g
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fault::{BlockSettings, Extension, Fault, GridField, Profile, Profile1, Region};
    use loop_common_core::grid::StructuredGrid3D;
    use std::sync::Arc;

    /// A field on the grid 0..4 with the value `f` at each node.
    fn field(f: impl Fn([f64; 3]) -> f64) -> GridField {
        let grid = StructuredGrid3D::new([0.0; 3], [5; 3], [1.0; 3]);
        let mut values = vec![0.0; grid.n_nodes()];
        for (n, v) in values.iter_mut().enumerate() {
            let (i, j, k) = grid.node_ijk(n);
            *v = f([i as f64, j as f64, k as f64]);
        }
        GridField {
            grid,
            frame: None,
            data: values.into(),
        }
    }

    /// A planar fault at x = 2 with throw 3 at y = 2. The profile along y is a smooth peak.
    /// The region of coordinate 1 keeps the points with x > 2.
    fn chain() -> FaultChain {
        let fault = Fault {
            frame: [
                field(|p| p[0] - 2.0).into(),
                field(|p| (p[1] - 2.0) / 2.0).into(),
                field(|p| p[2]).into(),
            ],
            cutters: Vec::new(),
            regions: [
                Vec::new(),
                vec![Region::Sign {
                    positive: true,
                    fault: 0,
                    vector: Some([1.0, 0.0, 0.0]),
                    point: Some([2.0, 0.0, 0.0]),
                }],
                Vec::new(),
            ],
            profile: Profile {
                scale: 1.0,
                gx: Profile1::Ones,
                gy: Profile1::SmoothPeak,
                gz: Profile1::Ones,
            },
            displacement: 3.0,
            steps: 1,
            direction: None,
        };
        FaultChain {
            faults: vec![Arc::new(fault)],
            block: BlockSettings {
                side_epsilon: 1e-6,
                extension: Extension::Mirror,
                exact: 1.0,
                limit: 1.0,
                step: 0.1,
            },
        }
    }

    #[test]
    fn displacement_of_a_planar_fault() {
        let d = chain().displacement(
            0,
            &[
                [3.0, 2.0, 1.0],  // on the peak: the full throw
                [3.0, 3.0, 1.0],  // gy = 0.5: 3 * (0.5^4 - 2 * 0.5^2 + 1)
                [10.0, 2.0, 1.0], // outside the support
                [1.0, 2.0, 1.0],  // outside the region
            ],
        );
        assert!((d[0] - 3.0).abs() < 1e-12);
        assert!((d[1] - 3.0 * 0.5625).abs() < 1e-12);
        assert_eq!(d[2], 0.0);
        assert_eq!(d[3], 0.0);
    }
}
