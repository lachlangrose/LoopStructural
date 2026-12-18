//! Apply and restore fault displacement.

use super::{FaultChain, Side};
use crate::mesh::field::FieldEval;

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
        let mut p = p;
        for step in 0..f.steps {
            if step > 0 {
                ([gx, gy, gz], q) = self.frame_values_at(fault, p, sides, restored);
                fraction = self.displacement_fraction(fault, [gx, gy, gz], sides);
            }
            let mut g = f.frame[1].gradient(q);
            // A cut frame has no single gradient on a cutting fault (#425): use the plain grid gradient.
            if g.iter().any(|v| v.is_nan())
                && !p.iter().any(|v| v.is_nan())
                && !f.cutters.is_empty()
            {
                g = f.frame[1].gradient(p);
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
            values,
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
