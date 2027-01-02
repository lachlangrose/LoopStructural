//! Values, gradients and frames of the snapshot at points.

use super::*;
use crate::model::eval::EvalError;

impl Model {
    /// Return the values of one coordinate (0, 1 or 2) of a built fold frame at world
    /// points. `points` holds `x y z` for each point.
    ///
    /// A coordinate above 2 gives `UnknownFeature`. A name that is not a fold frame or a
    /// folded fold frame gives `UnsupportedEvents`. A frame that is not built gives
    /// `Instructions` ("call update").
    pub fn evaluate_fold_frame(
        &self,
        frame: &str,
        coordinate: usize,
        points: &[f64],
    ) -> Result<Vec<f64>, ModelError> {
        let slot = self.fold_frame_slots(frame, coordinate)?[coordinate];
        let pts = to_points(points, frame)?;
        let model = &self.snapshot;
        let threads = self.threads;
        self.run(|| model.feature_values(slot, &pts, threads))
            .map_err(|e| ModelError::Recipe {
                path: frame.to_string(),
                reason: e.to_string(),
            })
    }

    /// The checks of a frame coordinate of a fold frame or a folded fold frame. Return
    /// the 3 slots of the frame.
    fn fold_frame_slots(&self, frame: &str, coordinate: usize) -> Result<[usize; 3], ModelError> {
        if !self.order.iter().any(|n| n == frame) {
            return Err(ModelError::UnknownFeature {
                name: frame.to_string(),
            });
        }
        let is_frame = match self.fold_role(frame)? {
            FoldRole::Frame => true,
            FoldRole::Folded { three, .. } => three,
        };
        if !is_frame {
            return Err(ModelError::UnsupportedEvents {
                events: vec![frame.to_string()],
            });
        }
        if coordinate > 2 {
            return Err(ModelError::UnknownFeature {
                name: format!("{frame}__{coordinate}"),
            });
        }
        self.built_frame_slots(frame, frame)
    }

    /// Return the gradient of a feature at each world point. The result is NaN outside
    /// the feature.
    ///
    /// A name that the model does not have gives `UnknownFeature`. A feature with no
    /// field in the snapshot, and an external feature, give `Recipe`.
    pub fn evaluate_gradients(
        &self,
        feature: &str,
        points: &[[f64; 3]],
    ) -> Result<Vec<[f64; 3]>, ModelError> {
        if !self.order.iter().any(|n| n == feature) {
            return Err(ModelError::UnknownFeature {
                name: feature.to_string(),
            });
        }
        let index = *self
            .state
            .indices
            .get(feature)
            .ok_or_else(|| not_built(feature))?;
        let model = &self.snapshot;
        let threads = self.threads;
        let scale = self.gradient_scale();
        self.run(|| model.feature_gradients(index, points, scale, threads))
            .map(|(gradients, _)| gradients)
            .map_err(|e| ModelError::Recipe {
                path: feature.to_string(),
                reason: e.to_string(),
            })
    }

    /// The Python `element_scale_parameter`: the smallest step of the box, divided by
    /// 10. A step is the side of the box divided by `nsteps`. Only a gradient through
    /// faults uses this scale.
    fn gradient_scale(&self) -> f64 {
        let (low, high) = (self.snapshot.bounds.origin, self.snapshot.bounds.maximum);
        let nsteps = self.recipe().model.bounding_box.nsteps;
        let step = (0..3).fold(f64::INFINITY, |s: f64, k| {
            s.min((high[k] - low[k]) / nsteps[k] as f64)
        });
        step / 10.0
    }

    /// Evaluate a feature at 3n world values. The result is NaN outside the feature.
    ///
    /// A stale feature that was built gives the values of the last good snapshot, until `update` succeeds.
    pub fn evaluate_feature(&self, name: &str, points: &[f64]) -> Result<Vec<f64>, ModelError> {
        if !self.order.iter().any(|n| n == name) {
            return Err(ModelError::UnknownFeature {
                name: name.to_string(),
            });
        }
        if self.is_external(name) {
            let cb = self
                .callback
                .as_ref()
                .ok_or_else(|| ModelError::NoCallback {
                    feature: name.to_string(),
                })?;
            let n = to_points(points, name)?.len();
            let values = cb
                .evaluate(name, points)
                .map_err(|reason| ModelError::Callback {
                    feature: name.to_string(),
                    reason,
                })?;
            if values.len() != n {
                return Err(ModelError::Callback {
                    feature: name.to_string(),
                    reason: format!(
                        "the callback returned {} values for {n} points",
                        values.len()
                    ),
                });
            }
            return Ok(values);
        }
        let index = *self
            .state
            .indices
            .get(name)
            .ok_or_else(|| not_built(name))?;
        let pts = to_points(points, name)?;
        let model = &self.snapshot;
        let threads = self.threads;
        self.run(|| model.feature_values(index, &pts, threads))
            .map_err(|e| ModelError::Recipe {
                path: name.to_string(),
                reason: e.to_string(),
            })
    }

    /// Return the displacement of all faults at 3n world values, in model units.
    ///
    /// It is the sum over the faults with a displacement other than 0. A blocked fault
    /// gives `UnsupportedEvents`, because the sum would not be complete.
    pub fn evaluate_displacement(&self, points: &[f64]) -> Result<Vec<f64>, ModelError> {
        let pts = to_points(points, "points")?;
        let events: Vec<String> = self
            .order
            .iter()
            .filter(|n| self.is_blocked_fault(n))
            .cloned()
            .collect();
        if !events.is_empty() {
            return Err(ModelError::UnsupportedEvents { events });
        }
        if let Some(name) = self
            .order
            .iter()
            .find(|n| self.is_fault(n) && !self.state.fault_indices.contains_key(*n))
        {
            return Err(not_built(name));
        }
        let chain = &self.snapshot.chain;
        self.run(|| {
            let mut sum = vec![0.0; pts.len()];
            for (i, fault) in chain.faults.iter().enumerate() {
                if fault.displacement != 0.0 {
                    for (s, d) in sum.iter_mut().zip(chain.displacement(i, &pts)) {
                        *s += d;
                    }
                }
            }
            Ok(sum)
        })
    }

    /// Return the displacement of one fault at 3n world values, in model units.
    ///
    /// A name that is not a fault of the model gives `UnknownFeature`. A blocked fault
    /// gives `UnsupportedEvents`. A fault with no field gives `Recipe`.
    pub fn evaluate_fault_displacement(
        &self,
        fault: &str,
        points: &[f64],
    ) -> Result<Vec<f64>, ModelError> {
        if !self.order.iter().any(|n| n == fault) || !self.is_fault(fault) {
            return Err(ModelError::UnknownFeature {
                name: fault.to_string(),
            });
        }
        if self.is_blocked_fault(fault) {
            return Err(ModelError::UnsupportedEvents {
                events: vec![fault.to_string()],
            });
        }
        let index = *self
            .state
            .fault_indices
            .get(fault)
            .ok_or_else(|| not_built(fault))?;
        let pts = to_points(points, fault)?;
        let chain = &self.snapshot.chain;
        Ok(self.run(|| chain.displacement(index, &pts)))
    }

    /// Unit direction of coordinate 0, 1 or 2 at 3n world values. NaN where it is not defined.
    /// `frame` is the name of a fault, a fold frame or a folded fold frame.
    ///
    /// A frame with directions gives `n0`, `t1` or `t2` from the gradient of coordinate 0.
    /// A frame of the old model gives the unit gradient of the coordinate. The errors are
    /// those of `evaluate_fault_frame` and `evaluate_fold_frame`.
    pub fn evaluate_frame_direction(
        &self,
        frame: &str,
        coordinate: usize,
        points: &[f64],
    ) -> Result<Vec<[f64; 3]>, ModelError> {
        self.frame_query(frame, coordinate, points, true)
    }

    /// Gradient of the stored coordinate 0, 1 or 2 at 3n world values. NaN outside the
    /// frame. The errors are those of `evaluate_frame_direction`.
    pub fn evaluate_frame_gradient(
        &self,
        frame: &str,
        coordinate: usize,
        points: &[f64],
    ) -> Result<Vec<[f64; 3]>, ModelError> {
        self.frame_query(frame, coordinate, points, false)
    }

    /// The gradient of a frame coordinate or, with `unit`, its unit direction.
    fn frame_query(
        &self,
        frame: &str,
        coordinate: usize,
        points: &[f64],
        unit: bool,
    ) -> Result<Vec<[f64; 3]>, ModelError> {
        let model = &self.snapshot;
        let (scale, threads) = (self.gradient_scale(), self.threads);
        // A direction uses the gradient of coordinate 0, the gradient query that of
        // `coordinate`.
        let (direction, mut vectors) = if self.is_fault(frame) {
            let index = self.fault_frame_index(frame, coordinate)?;
            let pts = to_points(points, frame)?;
            let chain = &model.chain;
            let fault = &chain.faults[index];
            let direction = fault.direction.filter(|_| unit);
            let member = if direction.is_some() { 0 } else { coordinate };
            let n = chain.faults.len();
            let (sides, restored) = (vec![Side::Free; n], vec![false; n]);
            let gradients = self.run(|| {
                // shortcut: one thread with no cutters. Use the pool if large batches are slow.
                let mut gradients = chain.frame_gradient(index, member, &pts, scale, threads);
                // No value (outside the support or the regions): no gradient.
                let values =
                    chain.frame_value_batch(index, member, &pts, &sides, &restored, threads);
                for (g, v) in gradients.iter_mut().zip(values) {
                    if v.is_nan() {
                        *g = [f64::NAN; 3];
                    }
                }
                gradients
            });
            (direction, gradients)
        } else {
            let slots = self.fold_frame_slots(frame, coordinate)?;
            let pts = to_points(points, frame)?;
            let direction = model.frame_directions.get(&slots[0]).copied();
            let direction = direction.filter(|_| unit);
            let slot = slots[if direction.is_some() { 0 } else { coordinate }];
            let gradients = self
                .run(|| {
                    let (mut gradients, _) = model.feature_gradients(slot, &pts, scale, threads)?;
                    // A grid gives a zero gradient outside the support, not NaN.
                    let values = model.feature_values(slot, &pts, threads)?;
                    for (g, v) in gradients.iter_mut().zip(values) {
                        if v.is_nan() {
                            *g = [f64::NAN; 3];
                        }
                    }
                    Ok(gradients)
                })
                .map_err(|e: EvalError| ModelError::Recipe {
                    path: frame.to_string(),
                    reason: e.to_string(),
                })?;
            (direction, gradients)
        };
        if unit {
            for v in &mut vectors {
                *v = match direction {
                    Some(d) => d.direction(coordinate, *v),
                    None => {
                        let length = v.iter().map(|x| x * x).sum::<f64>().sqrt();
                        v.map(|x| x / length)
                    }
                };
            }
        }
        Ok(vectors)
    }

    /// Tip function of a fault and its gradient (Python `evaluate_tip_value`,
    /// `evaluate_tip_gradient`), as `FaultChain::tip`. The errors are those of
    /// `evaluate_fault_frame`.
    pub fn evaluate_fault_tip(
        &self,
        fault: &str,
        points: &[f64],
    ) -> Result<(Vec<f64>, Vec<[f64; 3]>), ModelError> {
        let index = self.fault_frame_index(fault, 0)?;
        let pts = to_points(points, fault)?;
        let (chain, scale) = (&self.snapshot.chain, self.gradient_scale());
        Ok(self.run(|| chain.tip(index, &pts, scale)))
    }

    /// Return one frame coordinate of one fault at 3n world values.
    ///
    /// `coordinate` is 0, 1 or 2. The checks and the errors are the same as for
    /// `evaluate_fault_displacement`. A coordinate above 2 gives `UnknownFeature` with
    /// the name `<fault>__<coordinate>`. A point outside the support gives NaN.
    pub fn evaluate_fault_frame(
        &self,
        fault: &str,
        coordinate: usize,
        points: &[f64],
    ) -> Result<Vec<f64>, ModelError> {
        let index = self.fault_frame_index(fault, coordinate)?;
        let pts = to_points(points, fault)?;
        let chain = &self.snapshot.chain;
        let n = chain.faults.len();
        let sides = vec![Side::Free; n];
        let restored = vec![false; n];
        Ok(self.run(|| {
            chain.frame_value_batch(index, coordinate, &pts, &sides, &restored, self.threads)
        }))
    }

    /// The checks of a frame coordinate of a fault. Return the index of the fault.
    fn fault_frame_index(&self, fault: &str, coordinate: usize) -> Result<usize, ModelError> {
        if !self.order.iter().any(|n| n == fault) || !self.is_fault(fault) {
            return Err(ModelError::UnknownFeature {
                name: fault.to_string(),
            });
        }
        if self.is_blocked_fault(fault) {
            return Err(ModelError::UnsupportedEvents {
                events: vec![fault.to_string()],
            });
        }
        let index = *self
            .state
            .fault_indices
            .get(fault)
            .ok_or_else(|| not_built(fault))?;
        if coordinate > 2 {
            return Err(ModelError::UnknownFeature {
                name: format!("{fault}__{coordinate}"),
            });
        }
        Ok(index)
    }

    /// Return the unit id for each of 3n world values.
    ///
    /// With no job source, a definition that has events that the engine cannot build
    /// gives `UnsupportedEvents`. A fold or intrusion placeholder is not such an event. A
    /// blocked group function, or a group function with no field, gives `Blocked`.
    pub fn evaluate_ids(&self, points: &[f64]) -> Result<Vec<i64>, ModelError> {
        if self.job_source.is_none() {
            let events = unsupported_events(&self.definition, false);
            if !events.is_empty() {
                return Err(ModelError::UnsupportedEvents { events });
            }
            let seeds = group_seeds(&self.definition);
            let blocked = blocked_features(self.recipe(), &seeds);
            let mut features: Vec<String> = Vec::new();
            for group in &self.definition.history().groups {
                let name = &group.function;
                let field = self
                    .state
                    .indices
                    .get(name)
                    .is_some_and(|&i| has_field(&self.snapshot, i));
                if (blocked.contains(name) || !field) && !features.contains(name) {
                    features.push(name.clone());
                }
            }
            if !features.is_empty() {
                return Err(ModelError::Blocked { features });
            }
        }
        let pts = to_points(points, "points")?;
        let model = &self.snapshot;
        let threads = self.threads;
        self.run(|| model.lookup_units(&pts, threads))
            .map_err(|e| ModelError::Recipe {
                path: "points".to_string(),
                reason: e.to_string(),
            })
    }
}

/// Split 3n values into n points. A length that 3 does not divide gives `Recipe`.
fn to_points(points: &[f64], what: &str) -> Result<Vec<[f64; 3]>, ModelError> {
    if !points.len().is_multiple_of(3) {
        return Err(ModelError::Recipe {
            path: what.to_string(),
            reason: "the number of values must be a multiple of 3".to_string(),
        });
    }
    Ok(points.as_chunks::<3>().0.to_vec())
}
