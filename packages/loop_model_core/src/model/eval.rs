//! Native model evaluation: values, gradients and unit ids of a model snapshot.

use super::{Feature, Group, ModelSnapshot, PAR_MIN_POINTS};
use crate::fault::Side;
use crate::mesh::field::FieldEval;

impl ModelSnapshot {
    /// Value of feature `f` at `p`: NaN outside its regions.
    pub fn feature_value(
        &self,
        f: &Feature,
        p: [f64; 3],
        sides: &[Side],
        restored: &[bool],
    ) -> f64 {
        if !self.in_regions(f, p, sides, restored) {
            return f64::NAN;
        }
        let q = self.chain.restore(&f.order, p, false, sides, restored);
        f.field.value(q)
    }

    /// Value of `f` at `p` with no region applied (the uncut value).
    pub fn feature_value_uncut(
        &self,
        f: &Feature,
        p: [f64; 3],
        sides: &[Side],
        restored: &[bool],
    ) -> f64 {
        let q = self.chain.restore(&f.order, p, false, sides, restored);
        f.field.value(q)
    }

    /// Values of `f` at `points`. The regions of `f` with `skip[i]` set do not apply. NaN:
    /// outside the other regions. `skip` has one entry for each region of `f`.
    pub fn feature_values_except(
        &self,
        f: &Feature,
        points: &[[f64; 3]],
        skip: &[bool],
        threads: usize,
    ) -> Vec<f64> {
        debug_assert_eq!(skip.len(), f.regions.len());
        let (sides, restored) = self.free_state();
        Self::map_points(points, threads, |p| {
            let inside = f
                .regions
                .iter()
                .zip(skip)
                .all(|(r, &off)| off || r.contains(&self.chain, p, &sides, &restored));
            if inside {
                let q = self.chain.restore(&f.order, p, false, &sides, &restored);
                f.field.value(q)
            } else {
                f64::NAN
            }
        })
    }

    /// True if all regions of `f` contain the unrestored point `p`.
    fn in_regions(&self, f: &Feature, p: [f64; 3], sides: &[Side], restored: &[bool]) -> bool {
        f.regions
            .iter()
            .all(|r| r.contains(&self.chain, p, sides, restored))
    }

    /// The feature at `index`, or an error text for an index that is out of range or empty.
    fn get_feature(&self, index: usize) -> Result<&Feature, String> {
        match self.features.get(index) {
            Some(Some(f)) => Ok(f),
            Some(None) => Err(format!("feature {index} is not supported")),
            None => Err(format!("feature index {index} is out of range")),
        }
    }

    /// The side and restored flags for a call with no block and no restored fault.
    fn free_state(&self) -> (Vec<Side>, Vec<bool>) {
        let n = self.chain.faults.len();
        (vec![Side::Free; n], vec![false; n])
    }

    /// Map `f` over `points`. Use the thread pool for a large batch with the feature `parallel`.
    fn map_points<T: Send>(
        points: &[[f64; 3]],
        threads: usize,
        f: impl Fn([f64; 3]) -> T + Sync + Send,
    ) -> Vec<T> {
        #[cfg(feature = "parallel")]
        if points.len() >= PAR_MIN_POINTS {
            use rayon::prelude::*;
            return crate::fault::pool::scoped(threads, || {
                points.par_iter().map(|&p| f(p)).collect()
            });
        }
        let _ = (threads, PAR_MIN_POINTS);
        points.iter().map(|&p| f(p)).collect()
    }

    /// Values of feature `feature` at `points`.
    pub fn feature_values(
        &self,
        feature: usize,
        points: &[[f64; 3]],
        threads: usize,
    ) -> Result<Vec<f64>, String> {
        let f = self.get_feature(feature)?;
        let (sides, restored) = self.free_state();
        Ok(Self::map_points(points, threads, |p| {
            self.feature_value(f, p, &sides, &restored)
        }))
    }

    /// Gradients and the count of points that straddle a fault (as 007).
    pub fn feature_gradients(
        &self,
        feature: usize,
        points: &[[f64; 3]],
        scale: f64,
        threads: usize,
    ) -> Result<(Vec<[f64; 3]>, usize), String> {
        let f = self.get_feature(feature)?;
        let (sides, restored) = self.free_state();
        let (mut grads, count) = if f.order.is_empty() {
            (
                Self::map_points(points, threads, |p| f.field.gradient(p)),
                0,
            )
        } else {
            let jumping: Vec<bool> = (0..self.chain.faults.len())
                .map(|i| f.order.contains(&i))
                .collect();
            crate::fault::gradient::feature_gradient_threads(
                &self.chain,
                &f.field,
                points,
                &f.order,
                &sides,
                &restored,
                &jumping,
                scale,
                threads,
            )
        };
        for (g, &p) in grads.iter_mut().zip(points) {
            if !self.in_regions(f, p, &sides, &restored) {
                *g = [f64::NAN; 3];
            }
        }
        Ok((grads, count))
    }

    /// Unit id of each point, -1 if none.
    ///
    /// A point outside the bounds has -1. Else the youngest group that has a value at the point
    /// gives the unit: the unit `k` with `boundaries[k] <= v < boundaries[k + 1]`. The top unit
    /// is open above. A value below the base gives the basement for the oldest group when the
    /// basement is on, else the lowest unit. A point where no group has a value gives the
    /// basement, or -1 when the basement is off.
    pub fn lookup_units(&self, points: &[[f64; 3]], threads: usize) -> Result<Vec<i64>, String> {
        let features = self
            .groups
            .iter()
            .map(|g| g.feature.map(|i| self.get_feature(i)).transpose())
            .collect::<Result<Vec<_>, _>>()?;
        let (sides, restored) = self.free_state();
        Ok(Self::map_points(points, threads, |p| {
            if !self.bounds.contains(p) {
                return -1;
            }
            // The groups are oldest first: look from the youngest.
            for (index, (group, feature)) in self.groups.iter().zip(&features).enumerate().rev() {
                let Some(feature) = feature else { continue };
                let v = self.feature_value(feature, p, &sides, &restored);
                if v.is_nan() || group.ids.is_empty() {
                    continue;
                }
                return self.unit_of(group, index == 0, v);
            }
            self.basement.unwrap_or(-1)
        }))
    }

    /// The unit id of the value `v` in `group`. `oldest` is true for the oldest group.
    fn unit_of(&self, group: &Group, oldest: bool, v: f64) -> i64 {
        let (ids, bounds) = (&group.ids, &group.boundaries);
        let top = ids.len();
        if bounds.len() != top + 1 {
            return -1;
        }
        if v >= bounds[top] {
            return ids[top - 1];
        }
        if v < bounds[0] {
            return match self.basement {
                Some(id) if oldest => id,
                _ => ids[0],
            };
        }
        // The top unit can have no thickness. Then it is open above.
        if bounds[top].is_nan() && v >= bounds[top - 1] {
            return ids[top - 1];
        }
        // A NaN boundary gives no match for the two units next to it.
        (0..top)
            .find(|&k| bounds[k] <= v && v < bounds[k + 1])
            .map_or(-1, |k| ids[k])
    }

    /// Gradient of the model at each point.
    pub fn model_gradients(
        &self,
        points: &[[f64; 3]],
        scale: f64,
        threads: usize,
    ) -> Result<Vec<[f64; 3]>, String> {
        let mut out = vec![[0.0; 3]; points.len()];
        for g in self.groups.iter() {
            let Some(fi) = g.feature else { continue };
            let (grads, _) = self.feature_gradients(fi, points, scale, threads)?;
            for (o, gr) in out.iter_mut().zip(&grads) {
                if !gr.iter().any(|v| v.is_nan()) {
                    *o = *gr;
                }
            }
        }
        Ok(out)
    }
}
