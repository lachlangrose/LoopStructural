//! The build instructions of one feature. They solve nothing.

use super::*;

impl Model {
    /// Return the build job of a feature. It solves nothing.
    ///
    /// The faults of the job are the closure of the `faults` list of the feature, in the
    /// order that `update` uses to build it. The target is the model slot of the feature.
    /// A feature with no slot gets the next free index. A name that the recipe does not have gives `UnknownFeature`. A feature
    /// that is not a foliation gives `UnsupportedEvents`. A blocked foliation gives
    /// `Blocked`. A setting or data that the model cannot use gives `Instructions`.
    pub fn instructions(&self, feature: &str) -> Result<Job, ModelError> {
        let slot = self.state.indices.get(feature).copied();
        let slot = slot.unwrap_or(self.snapshot.features.len());
        if self.job_source.is_some() {
            return make_job(&self.definition, feature, slot, None).map(|(job, _)| job);
        }
        buildable_scalar(&self.definition, feature)?;
        let named = self.fault_list(feature);
        let order = self.built_faults(feature, &named)?;
        let faults = (!order.is_empty()).then_some((&self.snapshot.chain, order.as_slice()));
        make_job(&self.definition, feature, slot, faults).map(|(job, _)| job)
    }

    /// Return the chain indices of the built faults that move the model, for the faults
    /// `named` of `feature` and the faults that they need, in restore order. A fault that
    /// is not built gives `Instructions`.
    fn built_faults(&self, feature: &str, named: &[String]) -> Result<Vec<usize>, ModelError> {
        let closure = fault_closure(self.recipe(), named).map_err(|e| name_feature(e, feature))?;
        let mut order = Vec::new();
        for name in &closure.order {
            let built = self.state.fault_indices.get(name).filter(|_| {
                let field = self
                    .state
                    .indices
                    .get(name)
                    .is_some_and(|&i| has_field(&self.snapshot, i));
                field && !self.stale.contains(name)
            });
            let Some(&i) = built else {
                // A fault that only the closure adds, with displacement 0, has no field.
                if !named.contains(name) && self.recipe_displacement_is_zero(name) {
                    continue;
                }
                return Err(ModelError::Instructions {
                    feature: feature.to_string(),
                    reason: format!("fault {name} is not built; call update"),
                });
            };
            if self
                .snapshot
                .chain
                .faults
                .get(i)
                .is_some_and(|f| f.displacement != 0.0)
            {
                order.push(i);
            }
        }
        Ok(order)
    }

    /// Return the instructions of a fold frame or a folded feature. It solves nothing.
    ///
    /// A fold frame gives 3 jobs (coordinates 0, 1 and 2). A folded foliation gives 1 job
    /// and its fold. A name that the recipe does not have gives `UnknownFeature`. A
    /// feature that is not a fold frame or a folded feature gives `UnsupportedEvents`. A
    /// setting or data that the model cannot use gives `Instructions`. A blocked feature
    /// gives `Blocked`.
    pub fn fold_instructions(&self, feature: &str) -> Result<FoldInstructions, ModelError> {
        let role = self.fold_role(feature)?;
        let blocked = blocked_features(self.recipe(), &group_seeds(&self.definition));
        if blocked.contains(feature) {
            return Err(ModelError::Blocked {
                features: vec![feature.to_string()],
            });
        }
        let named = self.fault_list(feature);
        let order = self.built_faults(feature, &named)?;
        let faults = (!order.is_empty()).then_some((&self.snapshot.chain, order.as_slice()));
        let next = self.snapshot.features.len();
        let own = |n: usize| -> Vec<usize> {
            match self.state.frame_slots.get(feature) {
                Some(slots) => slots.to_vec(),
                None => (next..next + n).collect(),
            }
        };
        match role {
            FoldRole::Frame => {
                let slots = <[usize; 3]>::try_from(own(3)).expect("3 slots");
                frame_instructions(&self.definition, feature, slots, faults)
                    .map(|(instructions, _)| instructions)
            }
            FoldRole::Folded { frame, three } => {
                let frame_slots = self.built_frame_slots(feature, &frame)?;
                let slots = if three {
                    own(3)
                } else {
                    vec![self.state.indices.get(feature).copied().unwrap_or(next)]
                };
                folded_instructions(
                    &self.definition,
                    feature,
                    &slots,
                    &self.snapshot,
                    frame_slots,
                    faults,
                    self.threads,
                )
                .map(|(instructions, _)| instructions)
            }
        }
    }

    /// Return the 3 slots of the built fold frame `frame`. `feature` is the feature that
    /// needs it. A frame that is not built, or is stale, gives `Instructions`.
    pub(super) fn built_frame_slots(
        &self,
        feature: &str,
        frame: &str,
    ) -> Result<[usize; 3], ModelError> {
        self.state
            .frame_slots
            .get(frame)
            .copied()
            .filter(|slots| {
                !self.stale.contains(frame) && slots.iter().all(|&i| has_field(&self.snapshot, i))
            })
            .ok_or_else(|| ModelError::Instructions {
                feature: feature.to_string(),
                reason: format!("fold frame {frame} is not built; call update"),
            })
    }

    /// Return the instructions of a fault. It solves nothing.
    ///
    /// A name that the recipe does not have gives `UnknownFeature`. A feature that is not
    /// a fault gives `UnsupportedEvents`. A blocked fault gives `Blocked`. A setting or data
    /// that the model cannot use gives `Instructions`.
    pub fn fault_instructions(&self, fault: &str) -> Result<FaultInstructions, ModelError> {
        let index = self.snapshot.chain.faults.len();
        let blocked = self.is_blocked_fault(fault);
        if blocked {
            return Err(ModelError::Blocked {
                features: vec![fault.to_string()],
            });
        }
        let closure = fault_closure(self.recipe(), &self.fault_list(fault))?;
        let mut indices = Vec::new();
        for name in &closure.order {
            let moves = self.recipe().model.features.iter().flatten().any(
                |f| matches!(f, Feature::Fault(e) if e.name == *name && e.displacement != 0.0),
            );
            if !moves {
                continue;
            }
            let built = self
                .state
                .fault_indices
                .get(name)
                .filter(|_| !self.stale.contains(name));
            let Some(&i) = built else {
                return Err(ModelError::Instructions {
                    feature: fault.to_string(),
                    reason: format!("fault {name} is not built; call update"),
                });
            };
            indices.push(i);
        }
        let faults = (!indices.is_empty()).then_some((&self.snapshot.chain, indices.as_slice()));
        let hosts: HashMap<String, usize> = self
            .state
            .fault_indices
            .iter()
            .filter(|(name, _)| !self.stale.contains(*name))
            .map(|(name, &i)| (name.clone(), i))
            .collect();
        fault_instructions(&self.definition, fault, index, faults, &hosts)
            .map(|(instructions, _)| instructions)
    }
}
