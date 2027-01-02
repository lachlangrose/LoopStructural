//! The update of the model: build, commit and undo.

use super::*;

/// The work of one update. It is a copy, so a failed or cancelled update changes nothing in
/// the model.
struct Work<'a> {
    control: UpdateControl<'a>,
    /// The number of solves that started.
    solves: usize,
    /// The new snapshot.
    model: ModelSnapshot,
    /// The new state.
    state: BuildState,
    report: UpdateReport,
    /// The blocked features. With a job source, the model does not use this rule.
    blocked: BTreeSet<String>,
    /// The planes of the abutted faults.
    planes: AbutPlanes,
}

/// Turn the cancel of a solver into the cancel of the update. `name` is the feature: the error
/// has only the internal name of a job.
fn cancelled_as(name: &str, e: NativeBuildError) -> ModelError {
    match e {
        NativeBuildError::Solve {
            source: CoreError::Cancelled,
            ..
        } => ModelError::Cancelled {
            before: name.into(),
        },
        e => e.into(),
    }
}

impl Work<'_> {
    /// Stop with `Cancelled` if the cancel flag is set. Else count the solve and send
    /// its `Start` event. Return the time of the start.
    fn begin_solve(&mut self, name: &str) -> Result<Timer, ModelError> {
        if self
            .control
            .cancel
            .is_some_and(|flag| flag.load(Ordering::SeqCst))
        {
            return Err(ModelError::Cancelled {
                before: name.into(),
            });
        }
        self.solves += 1;
        self.send(name, Stage::Start, None);
        Ok(Timer::start())
    }

    /// Send the `End` event of the solve that `begin_solve` started.
    fn end_solve(&self, name: &str, start: Timer) {
        self.send(name, Stage::End, Some(start));
    }

    fn send(&self, name: &str, stage: Stage, start: Option<Timer>) {
        if let Some(progress) = self.control.progress {
            progress(&ProgressEvent {
                feature: name.to_string(),
                stage,
                index: self.solves,
                seconds: start.map(|s| s.seconds()),
            });
        }
    }

    /// Set the regions of the faults `names` again.
    fn refresh_faults(&mut self, recipe: &Recipe, names: &[String]) -> Result<(), ModelError> {
        refresh_faults_framed(
            recipe,
            names,
            &self.state.indices,
            &self.state.fault_indices,
            &self.planes,
            &self.state.region_frames,
            &mut self.model,
        )
    }

    /// Return the chain indices of the built faults of `names` with displacement other than 0.
    fn displacing(&self, names: &[String]) -> Vec<usize> {
        names
            .iter()
            .filter_map(|n| self.state.fault_indices.get(n).copied())
            .filter(|&i| self.model.chain.faults[i].displacement != 0.0)
            .collect()
    }

    /// Add the warnings and the excluded rows of the instructions of `name` to the report.
    fn note_instructions(&mut self, name: &str, warnings: Vec<String>, excluded: usize) {
        if excluded > 0 {
            self.report.excluded_rows.push((name.to_string(), excluded));
        }
        self.report.warnings.extend(warnings);
    }

    /// True if this update built a feature of `names`.
    fn built_any(&self, names: &[String]) -> bool {
        names.iter().any(|n| self.report.built.contains(n))
    }

    /// Remove the fields of the blocked and the removed features.
    fn clear_unused_slots(&mut self) {
        let blocked = &self.blocked;
        let mut used: HashSet<usize> = self
            .state
            .indices
            .iter()
            .filter(|(name, _)| !blocked.contains(*name))
            .map(|(_, &i)| i)
            .collect();
        // The 3 slots of a fold frame, or of a folded fold frame, stay.
        let frames = self.state.frame_slots.iter();
        used.extend(
            frames
                .filter(|(name, _)| !blocked.contains(*name))
                .flat_map(|(_, slots)| slots.iter().copied()),
        );
        for (i, slot) in self.model.features.iter_mut().enumerate() {
            if !used.contains(&i) {
                *slot = None;
            }
        }
        self.model.frame_directions.retain(|i, _| used.contains(i));
    }
}

impl Model {
    /// True if the definition is not the definition of the last successful update.
    pub(super) fn has_pending_edits(&self) -> bool {
        let (now, last) = (&self.definition, &self.committed.definition);
        // A NaN in the recipe is not equal to itself. Its debug text is equal.
        now != last
            && (now.tables != last.tables
                || format!("{:?}", now.recipe) != format!("{:?}", last.recipe))
    }

    /// Keep the present state as the state of the last successful update.
    fn commit(&mut self) {
        let recipe_features = self.order.len() - self.externals.len();
        self.committed = Committed {
            definition: self.definition.clone(),
            order: self.order[..recipe_features].to_vec(),
            revisions: self.revisions.clone(),
            state: self.state.clone(),
        };
        self.edited.clear();
        self.removed_marks.clear();
        self.marked.clear();
    }

    /// Go back to the state of the last successful update. With no pending edit, this
    /// changes nothing. The snapshot, the marks of `mark_changed` and the external
    /// features stay.
    fn undo(&mut self) {
        self.definition = self.committed.definition.clone();
        self.state = self.committed.state.clone();
        self.revisions = self.committed.revisions.clone();
        self.order = self.committed.order.clone();
        self.order
            .extend(self.externals.iter().map(|(n, _)| n.clone()));
        // An external feature can depend on a feature that only a pending edit added.
        for (_, deps) in &mut self.externals {
            deps.retain(|d| self.order.contains(d));
        }
        self.needs = recipe_needs(self.definition.recipe());
        self.needs.extend(self.externals.iter().cloned());
        for name in std::mem::take(&mut self.edited) {
            self.stale.remove(&name);
        }
        self.stale.extend(std::mem::take(&mut self.removed_marks));
        self.stale.retain(|n| self.order.contains(n));
        // `mark_changed` used the pending graph. The restored graph can have more dependents.
        let roots = self.marked.iter().filter(|n| self.order.contains(n));
        let names = self.with_dependents(roots.map(String::as_str));
        self.stale.extend(names);
    }

    /// Run `f` in the thread pool of this model, if the feature `parallel` is on.
    pub(super) fn run<R: Send>(&self, f: impl FnOnce() -> R + Send) -> R {
        #[cfg(feature = "parallel")]
        return self.pools.install(self.threads, f);
        #[cfg(not(feature = "parallel"))]
        f()
    }

    /// Build the features that need a build.
    ///
    /// On an error, the last good snapshot stays and all pending edits are undone: the
    /// definition is again the definition of the last successful update.
    ///
    /// With a job source, the model builds the stale features with its jobs.
    ///
    /// With no job source, the model makes the jobs from the definition. It builds each
    /// foliation that is not blocked and that is stale or has no field. It removes the
    /// field of each blocked or removed feature, and makes the bounds and the
    /// stratigraphic groups again. Other recipe features stay stale. A solve that does
    /// not converge gives `NoConvergence`.
    ///
    /// Also with no job source, each update applies the cuts and base restrictions of the
    /// unconformities after the solves (see `extents`). It does this also when it builds
    /// nothing, so an edit of only the extents needs no solve. With a job source, the
    /// jobs give the regions.
    pub fn update(&mut self) -> Result<UpdateReport, ModelError> {
        self.update_with(UpdateControl::default())
    }

    /// Do an `update` with a progress function and a cancel flag.
    ///
    /// The update only reads the cancel flag: the caller resets it before a new update.
    /// The update reads the flag before each solve and before each iteration of a solver. If the
    /// flag is `true`, the update stops with `Cancelled` and keeps the pending edits, the stale
    /// set and the snapshot as they were before the update. A later `update` then builds the
    /// model. The progress function gets a `Start` event before each solve and an `End` event
    /// after each solve that succeeds.
    pub fn update_with(&mut self, control: UpdateControl<'_>) -> Result<UpdateReport, ModelError> {
        let result = self.build(control);
        match &result {
            Ok(_) => self.commit(),
            // A cancel keeps the pending edits.
            Err(ModelError::Cancelled { .. }) => {}
            Err(_) => self.undo(),
        }
        result
    }

    /// The build of `update`. It changes the model only if it succeeds.
    fn build(&mut self, control: UpdateControl<'_>) -> Result<UpdateReport, ModelError> {
        let stale = self.stale();
        if let Some(name) = stale.iter().find(|n| self.is_external(n))
            && self.callback.is_none()
        {
            return Err(ModelError::NoCallback {
                feature: name.clone(),
            });
        }
        let mut work = Work {
            control,
            solves: 0,
            model: ModelSnapshot::clone(&self.snapshot),
            state: self.state.clone(),
            report: UpdateReport {
                built: Vec::new(),
                reports: Vec::new(),
                build_seconds: Vec::new(),
                not_built_events: Vec::new(),
                blocked: Vec::new(),
                excluded_rows: Vec::new(),
                warnings: Vec::new(),
                groups: Vec::new(),
                frames: Vec::new(),
            },
            blocked: BTreeSet::new(),
            planes: AbutPlanes::new(),
        };
        if let Some(js) = &self.job_source {
            self.build_from_source(js.as_ref(), &stale, &mut work)?;
        } else {
            self.build_from_recipe(&mut work)?;
        }
        // No step after this line can fail.
        if self.job_source.is_some() {
            self.stale.clear();
        } else {
            // A built foliation that a boundary with no value blocks stays stale.
            let built = work.report.built.iter();
            for name in built.filter(|n| !work.blocked.contains(*n)) {
                self.stale.remove(name);
            }
            // The callback evaluates an external feature. It needs no build.
            for (name, _) in &self.externals {
                self.stale.remove(name);
            }
        }
        self.snapshot = Arc::new(work.model);
        self.state = work.state;
        Ok(work.report)
    }

    /// Build the stale features with the jobs of the job source, in one solve.
    fn build_from_source(
        &self,
        js: &dyn JobSource,
        stale: &[String],
        work: &mut Work<'_>,
    ) -> Result<(), ModelError> {
        let mut jobs: Vec<Job> = Vec::new();
        for name in stale.iter().filter(|n| !self.is_external(n)) {
            let job = js
                .job(name, &self.snapshot)
                .map_err(|e| name_feature(e, name))?;
            if let Target::Feature(i) = job.target {
                work.state.indices.insert(name.clone(), i);
            }
            jobs.push(job);
            work.report.built.push(name.clone());
        }
        // The jobs and `report.built` have the same order. The first name is the name of the
        // solve.
        let Some(name) = work.report.built.first().cloned() else {
            return Ok(());
        };
        let factory = self.factory.clone();
        let threads = self.threads;
        let start = work.begin_solve(&name)?;
        let old = &self.snapshot;
        // `build_features` only warns about a solve that does not converge. The jobs of a job
        // source keep that rule.
        let cancel = work.control.cancel;
        let (model, mut build) = self
            .run(move || old.build_features_cancellable(jobs, Vec::new(), threads, factory, cancel))
            .map_err(|e| cancelled_as(&name, e))?;
        work.end_solve(&name, start);
        take_frame_checks(&mut work.report, &mut build);
        work.report.reports = build.into_iter().map(SolveReport::from).collect();
        work.model = model;
        Ok(())
    }

    /// Build the features that need it from the definition. Then make the regions, the bounds
    /// and the groups again.
    fn build_from_recipe(&self, work: &mut Work<'_>) -> Result<(), ModelError> {
        let def = &self.definition;
        work.report.not_built_events = unsupported_events(def, true);
        // The functions of the blocked groups.
        let seeds = group_seeds(def);
        work.blocked = blocked_features(self.recipe(), &seeds);
        let reasons = abut_block_reasons(self.recipe(), &work.blocked);
        work.report.warnings.extend(reasons);
        let reasons = region_block_reasons(self.recipe());
        work.report.warnings.extend(reasons);
        work.planes = abut_planes(def, &work.blocked)?;
        self.build_native(work)?;
        let warnings =
            self.level_warnings(&work.model, &work.state.fault_indices, &work.report.built);
        work.report.warnings.extend(warnings);
        self.set_boundaries(work)?;
        self.block_valueless(work, seeds);
        // A blocked or removed feature has no field.
        work.clear_unused_slots();
        self.set_extents(work)?;
        // A group takes only a feature that has a field.
        let mut fields = work.state.indices.clone();
        fields.retain(|_, i| has_field(&work.model, *i));
        let history = def.history();
        let groups = snapshot_groups(history, &work.state.boundaries, &fields);
        work.model.groups = Arc::new(groups);
        work.model.basement = history.basement.as_ref().map(|u| u.id);
        Ok(())
    }

    /// Make the boundary values and the reports of the groups. The fields are raw here.
    fn set_boundaries(&self, work: &mut Work<'_>) -> Result<(), ModelError> {
        let def = &self.definition;
        let history = def.history();
        let model = &work.model;
        let mut boundaries = BoundaryValues::new();
        for group in &history.groups {
            let built = work.report.built.contains(&group.function)
                && !work.blocked.contains(&group.function);
            let feature = work
                .state
                .indices
                .get(&group.function)
                .and_then(|&i| model.features.get(i))
                .and_then(Option::as_ref)
                .filter(|_| built);
            let method = method_class(def.recipe(), &group.function);
            let mut group_report = None;
            if built {
                let rows = group_rows(&def.source, history, &def.tables, &group.name, method);
                group_report = Some(rows?.1);
            }
            let list = match (group.mode, feature) {
                (GroupMode::Values, _) => Some(group.boundaries.clone()),
                (GroupMode::Interfaces, Some(feature)) => {
                    let found = raw_boundaries(def, &group.name, model, feature)?;
                    let list = found.iter().map(|b| b.value).collect();
                    if let Some(r) = &mut group_report {
                        r.boundaries = found;
                    }
                    Some(list)
                }
                // A group that the update did not build keeps its last values.
                (GroupMode::Interfaces, None) => self.state.boundaries.get(&group.name).cloned(),
            };
            if let Some(list) = list {
                boundaries.insert(group.name.clone(), list);
            }
            work.report.groups.extend(group_report);
        }
        work.state.boundaries = boundaries;
        Ok(())
    }

    /// Block each foliation with a cut that takes a boundary with no value. `seeds` are the
    /// functions of the blocked groups.
    fn block_valueless(&self, work: &mut Work<'_>, mut seeds: BTreeSet<String>) {
        let has_value = |group: &str, boundary: usize| {
            let list = work.state.boundaries.get(group);
            list.and_then(|b| b.get(boundary))
                .is_some_and(|v| !v.is_nan())
        };
        let no_value: Vec<String> = self
            .definition
            .slots
            .iter()
            .filter(|s| !has_value(&s.group, s.boundary))
            .map(|s| s.target.clone())
            .collect();
        if no_value.is_empty() {
            return;
        }
        seeds.extend(no_value);
        let all = blocked_features(self.recipe(), &seeds);
        let foliations = foliations(&self.definition);
        let names = self.order.iter().filter(|n| foliations.contains(*n));
        for name in names.filter(|n| all.contains(*n) && !work.blocked.contains(*n)) {
            // The reason: the boundary has no value.
            work.report.blocked.push(name.clone());
        }
        work.blocked = all;
    }

    /// Set the regions of all faults and features from the cuts and the region entries.
    fn set_extents(&self, work: &mut Work<'_>) -> Result<(), ModelError> {
        let recipe = self.definition.recipe_with(&work.state.boundaries);
        let names: Vec<String> = work.state.fault_indices.keys().cloned().collect();
        link_faults(
            &recipe,
            &work.state.indices,
            &work.state.fault_indices,
            &mut work.model,
        )?;
        // The frames of the foliations and the domain faults. A fault has its frames
        // from the build.
        let holders: Vec<String> = recipe
            .model
            .features
            .iter()
            .flatten()
            .filter(|f| matches!(f, Feature::Foliation(_) | Feature::DomainFault(_)))
            .map(|f| f.name().to_string())
            .filter(|n| !work.blocked.contains(n))
            .filter(|n| {
                let slot = work.state.indices.get(n);
                slot.is_some_and(|&i| has_field(&work.model, i))
            })
            .collect();
        for name in &holders {
            self.set_region_frames(work, name)
                .map_err(|e| name_feature(e, name))?;
        }
        // A blocked or removed holder, and a holder with no field, has no frames. Thus
        // a save writes no frame that is out of date.
        let BuildState {
            indices,
            fault_indices,
            region_frames,
            ..
        } = &mut work.state;
        region_frames.retain(|n, _| {
            (holders.contains(n) || fault_indices.contains_key(n))
                && indices.get(n).is_some_and(|&i| has_field(&work.model, i))
        });
        work.refresh_faults(&recipe, &names)?;
        let state = &work.state;
        apply_extents_framed(
            &recipe,
            &work.blocked,
            &state.indices,
            &state.fault_indices,
            &state.region_frames,
            &mut work.model,
        );
        let warnings = abut_warnings(&self.definition, &state.fault_indices, &work.model)?;
        work.report.warnings.extend(warnings);
        Ok(())
    }

    /// Build the jobs of `jobs` and `shells` on the model of `work`. Add the solve reports to
    /// its report. A solve that does not converge gives `NoConvergence`.
    fn solve(
        &self,
        work: &mut Work<'_>,
        name: &str,
        jobs: Vec<Job>,
        shells: Vec<FaultShell>,
    ) -> Result<(), ModelError> {
        let factory = self.factory.clone();
        let threads = self.threads;
        let start = work.begin_solve(name)?;
        let old = &work.model;
        let cancel = work.control.cancel;
        let (model, mut build) = self
            .run(move || old.build_features_cancellable(jobs, shells, threads, factory, cancel))
            .map_err(|e| cancelled_as(name, e))?;
        if let Some(r) = build.iter().find(|r| !r.converged) {
            return Err(ModelError::NoConvergence {
                feature: r.name.clone(),
            });
        }
        work.model = model;
        let report = &mut work.report;
        take_frame_checks(report, &mut build);
        report
            .build_seconds
            .extend(build.iter().map(|r| (r.name.clone(), r.seconds)));
        report
            .reports
            .extend(build.into_iter().map(SolveReport::from));
        work.end_solve(name, start);
        Ok(())
    }

    /// Return the chain indices of the faults `names` with displacement other than 0.
    /// A fault that is not in `fault_indices` gives `Instructions`.
    fn moving_indices(
        &self,
        names: &[String],
        fault_indices: &HashMap<String, usize>,
    ) -> Result<Vec<usize>, ModelError> {
        let mut order = Vec::new();
        for name in names {
            let moves = self.recipe().model.features.iter().flatten().any(
                |f| matches!(f, Feature::Fault(e) if e.name == *name && e.displacement != 0.0),
            );
            if !moves {
                continue;
            }
            let Some(&i) = fault_indices.get(name) else {
                return Err(ModelError::Instructions {
                    feature: name.clone(),
                    reason: format!("fault {name} is not built"),
                });
            };
            order.push(i);
        }
        Ok(order)
    }

    /// Return the faults of the feature `name` and the faults that they need.
    fn closure_of(&self, name: &str) -> Result<FaultClosure, ModelError> {
        fault_closure(self.recipe(), &self.fault_list(name))
    }

    /// Build the faults, the foliations and the fold kinds that need a build, one after the
    /// other.
    fn build_native(&self, work: &mut Work<'_>) -> Result<(), ModelError> {
        let foliations = foliations(&self.definition);
        // The solves read the box of the current recipe.
        let bbox = &self.recipe().model.bounding_box;
        work.model.bounds = BoundingBox::new(bbox.origin, bbox.maximum)?;
        self.keep_faults(work)?;
        for name in &self.order {
            let is_fault = self.is_fault(name);
            let role = if is_fault {
                None
            } else {
                self.fold_role(name).ok()
            };
            if !is_fault && role.is_none() && !foliations.contains(name) {
                continue;
            }
            if work.blocked.contains(name) {
                // `blocked` lists only the foliations. `not_built_events` has the faults.
                if !is_fault {
                    work.report.blocked.push(name.clone());
                }
                continue;
            }
            let built = match &role {
                _ if is_fault => self.build_fault(work, name),
                Some(role) => self.build_fold_kind(work, name, role),
                None => self.build_scalar(work, name),
            };
            if built? {
                work.report.built.push(name.clone());
            }
        }
        Ok(())
    }

    /// Make a new chain with the faults that need no build. This compacts the indices.
    fn keep_faults(&self, work: &mut Work<'_>) -> Result<(), ModelError> {
        let mut chain = Vec::new();
        let kept = &mut work.state.fault_indices;
        kept.clear();
        for name in self.order.iter().filter(|n| self.is_fault(n)) {
            let slot = self.state.indices.get(name).copied();
            let old = self
                .state
                .fault_indices
                .get(name)
                .and_then(|&i| self.snapshot.chain.faults.get(i));
            let field = slot.is_some_and(|i| has_field(&self.snapshot, i));
            // Each fault of the closure must stay too. The loop runs in build order.
            let closure = self.closure_of(name).map_err(|e| name_feature(e, name))?;
            let closed = closure.order.iter().all(|n| kept.contains_key(n));
            if let Some(fault) = old
                && field
                && !work.blocked.contains(name)
                && !self.stale.contains(name)
                && closed
            {
                kept.insert(name.clone(), chain.len());
                chain.push(fault.clone());
            }
        }
        work.model.chain.faults = chain;
        link_faults(
            self.recipe(),
            &work.state.indices,
            &work.state.fault_indices,
            &mut work.model,
        )?;
        // The abut regions of a kept fault hold chain indices of the old chain. The turn of
        // the fault sets them again.
        for slot in &mut work.model.chain.faults {
            let is_abut = |r: &Region| matches!(r, Region::Abut { .. });
            if slot.regions[0].iter().any(is_abut) {
                Arc::make_mut(slot).regions[0].retain(|r| !is_abut(r));
            }
        }
        Ok(())
    }

    /// Build the fault `name`, or only set the regions of a fault that stays. Return true if
    /// the fault was built.
    fn build_fault(&self, work: &mut Work<'_>, name: &String) -> Result<bool, ModelError> {
        let named = |e| name_feature(e, name);
        let own = std::slice::from_ref(name);
        // The frames of the regions of the fault come before its regions.
        self.set_region_frames(work, name).map_err(named)?;
        // The boundary values that the cuts of the faults take. A group function that this
        // update built gave new values.
        let recipe = self.definition.recipe_with(&work.state.boundaries);
        if work.state.fault_indices.contains_key(name) {
            work.refresh_faults(&recipe, own).map_err(named)?;
            return Ok(false);
        }
        let index = work.model.chain.faults.len();
        let closure = self.closure_of(name).map_err(named)?;
        work.refresh_faults(&recipe, &closure.order)
            .map_err(named)?;
        let hosts = &work.state.fault_indices;
        let order = self.moving_indices(&closure.order, hosts).map_err(named)?;
        let faults = (!order.is_empty()).then_some((&work.model.chain, order.as_slice()));
        let (instructions, excluded) =
            fault_instructions(&self.definition, name, index, faults, hosts).map_err(named)?;
        work.note_instructions(name, instructions.warnings, excluded);
        let jobs = Vec::from(instructions.jobs);
        self.solve(work, name, jobs, vec![instructions.shell])?;
        let feature = Some(Arc::new(ModelFeature {
            name: name.clone(),
            field: work.model.chain.faults[index].frame[0].clone(),
            order,
            regions: Vec::new(),
        }));
        let features = &mut work.model.features;
        let slot = work.state.indices.get(name).copied();
        let slot = slot.unwrap_or(features.len());
        if slot < features.len() {
            features[slot] = feature;
        } else {
            features.push(feature);
        }
        work.state.indices.insert(name.clone(), slot);
        work.state.fault_indices.insert(name.clone(), index);
        // The cuts and the abuts of the new fault. Its slot feature has the same
        // regions, for a feature that reads it later in the build.
        work.refresh_faults(&recipe, own).map_err(named)?;
        let regions = work.model.chain.faults[index].regions[0].clone();
        if let Some(Some(feature)) = work.model.features.get_mut(slot) {
            Arc::make_mut(feature).regions = regions;
        }
        Ok(true)
    }

    /// Build a fold frame or a folded feature, if it needs a build. The frame (3 slots) has
    /// its own build. Return true if the feature was built.
    fn build_fold_kind(
        &self,
        work: &mut Work<'_>,
        name: &String,
        role: &FoldRole,
    ) -> Result<bool, ModelError> {
        let named = |e| name_feature(e, name);
        let (frame, three) = match role {
            FoldRole::Frame => (None, true),
            FoldRole::Folded { frame, three } => (Some(frame), *three),
        };
        let slot = work.state.indices.get(name).copied();
        let known = work.state.frame_slots.get(name).copied();
        let known = known.filter(|_| three);
        let built = match known {
            Some(slots) => slots.iter().all(|&i| has_field(&work.model, i)),
            None => !three && slot.is_some_and(|i| has_field(&work.model, i)),
        };
        let list = self.closure_of(name).map_err(named)?.order;
        // A fault or a fold frame that this update built makes the feature stale.
        let moved = work.built_any(&list) || frame.is_some_and(|f| work.report.built.contains(f));
        if built && !self.stale.contains(name) && !moved {
            return Ok(false);
        }
        let next = work.model.features.len();
        let slots: [usize; 3] = known.unwrap_or([next, next + 1, next + 2]);
        let own = if three {
            slots.to_vec()
        } else {
            vec![slot.unwrap_or(next)]
        };
        let recipe = self.definition.recipe_with(&work.state.boundaries);
        work.refresh_faults(&recipe, &list).map_err(named)?;
        let order = work.displacing(&list);
        let faults = (!order.is_empty()).then_some((&work.model.chain, order.as_slice()));
        let instructions = match frame {
            None => frame_instructions(&self.definition, name, slots, faults),
            Some(frame) => {
                let frame_slots = work.state.frame_slots.get(frame).copied();
                let frame_slots = frame_slots.ok_or_else(|| ModelError::Instructions {
                    feature: name.clone(),
                    reason: format!("fold frame {frame} is not built; call update"),
                })?;
                folded_instructions(
                    &self.definition,
                    name,
                    &own,
                    &work.model,
                    frame_slots,
                    faults,
                    self.threads,
                )
            }
        };
        let (instructions, excluded) = instructions.map_err(named)?;
        work.note_instructions(name, instructions.warnings, excluded);
        self.solve(work, name, instructions.jobs, Vec::new())?;
        work.state.indices.insert(name.clone(), own[0]);
        if three {
            work.state.frame_slots.insert(name.clone(), slots);
        } else {
            self.interface_values(work, name, own[0])?;
        }
        if let Some(fold) = instructions.fold {
            work.state.folds.insert(name.clone(), Arc::new(fold));
        }
        Ok(true)
    }

    /// Build a foliation or a domain fault with one scalar field, if it needs a build. Return
    /// true if the feature was built.
    fn build_scalar(&self, work: &mut Work<'_>, name: &String) -> Result<bool, ModelError> {
        let named = |e| name_feature(e, name);
        let slot = work.state.indices.get(name).copied();
        let built = slot.is_some_and(|i| has_field(&work.model, i));
        let closure = self.closure_of(name).map_err(named)?;
        // A fault that this update built makes its users stale.
        if built && !self.stale.contains(name) && !work.built_any(&closure.order) {
            return Ok(false);
        }
        let slot = slot.unwrap_or(work.model.features.len());
        let recipe = self.definition.recipe_with(&work.state.boundaries);
        work.refresh_faults(&recipe, &closure.order)
            .map_err(named)?;
        for d in &closure.added {
            if !work.displacing(std::slice::from_ref(d)).is_empty() {
                work.report.warnings.push(format!(
                    "feature {name}: the fault {d} displaces a fault of the list and restores the feature too; the list does not name it"
                ));
            }
        }
        let order = work.displacing(&closure.order);
        let faults = (!order.is_empty()).then_some((&work.model.chain, order.as_slice()));
        let (job, excluded) = make_job(&self.definition, name, slot, faults).map_err(named)?;
        work.note_instructions(name, Vec::new(), excluded);
        self.solve(work, name, vec![job], Vec::new())?;
        work.state.indices.insert(name.clone(), slot);
        if self.definition.history().domains.contains_key(name) {
            check_domain_crosses(&work.model, name, slot)?;
        } else {
            self.interface_values(work, name, slot)?;
        }
        Ok(true)
    }

    /// Return a warning for each 2 faults of one history level that intersect and have no
    /// stated relation (`faults`, `abuts` or `splays`). At least one of the 2 faults is in
    /// `built`, so a warning comes after a build of a frame.
    ///
    /// The 2 faults intersect if one cell of a grid of 16 x 16 x 16 cells on the model box
    /// holds a part of the 2 fault surfaces (coordinate 0 changes sign in the cell) and a
    /// point of the cell where each fault has a displacement other than 0.
    fn level_warnings(
        &self,
        model: &ModelSnapshot,
        fault_indices: &HashMap<String, usize>,
        built: &[String],
    ) -> Vec<String> {
        const CELLS: usize = 16;
        let entry = |name: &str| {
            let mut features = self.recipe().model.features.iter().flatten();
            features.find_map(|f| match f {
                Feature::Fault(e) if e.name == name => Some(e),
                _ => None,
            })
        };
        let related = |a: &str, b: &str| {
            entry(a).is_some_and(|e| {
                e.faults.iter().flatten().any(|n| n == b)
                    || e.abuts.iter().flatten().any(|x| x.fault == b)
                    || e.splays.iter().flatten().any(|n| n == b)
            })
        };
        let bbox = &self.recipe().model.bounding_box;
        let n = CELLS + 1;
        let mut points = Vec::with_capacity(n * n * n);
        for i in 0..n {
            for j in 0..n {
                for k in 0..n {
                    let t = [i, j, k].map(|v| v as f64 / CELLS as f64);
                    points.push(std::array::from_fn(|a| {
                        bbox.origin[a] + t[a] * (bbox.maximum[a] - bbox.origin[a])
                    }));
                }
            }
        }
        let node = |i: usize, j: usize, k: usize| (i * n + j) * n + k;
        // For each fault: the value of coordinate 0 and the displacement at each node.
        let sample = |index: usize| -> (Vec<f64>, Vec<f64>) {
            let fault = &model.chain.faults[index];
            let values = points.iter().map(|&p| fault.frame[0].value(p)).collect();
            (values, model.chain.displacement(index, &points))
        };
        // A fault can be in many pairs, so keep its sample.
        let mut samples = HashMap::new();
        let mut warnings = Vec::new();
        for level in &self.definition.history().levels {
            let faults: Vec<(&String, usize)> = level
                .iter()
                .filter_map(|name| fault_indices.get(name).map(|&i| (name, i)))
                .collect();
            for (x, &(a, ia)) in faults.iter().enumerate() {
                for &(b, ib) in &faults[x + 1..] {
                    let new = built.contains(a) || built.contains(b);
                    if !new || related(a, b) || related(b, a) {
                        continue;
                    }
                    for index in [ia, ib] {
                        samples.entry(index).or_insert_with(|| sample(index));
                    }
                    let (sa, sb) = (&samples[&ia], &samples[&ib]);
                    let crosses = |values: &[f64], corners: &[usize]| {
                        let v: Vec<f64> = corners.iter().map(|&c| values[c]).collect();
                        v.iter().all(|x| x.is_finite())
                            && v.iter().any(|&x| x <= 0.0)
                            && v.iter().any(|&x| x >= 0.0)
                    };
                    let moves = |d: &[f64], corners: &[usize]| {
                        corners.iter().any(|&c| d[c].is_finite() && d[c] != 0.0)
                    };
                    let mut meet = false;
                    'cells: for i in 0..CELLS {
                        for j in 0..CELLS {
                            for k in 0..CELLS {
                                let corners: Vec<usize> = (0..8)
                                    .map(|c| node(i + (c >> 2), j + ((c >> 1) & 1), k + (c & 1)))
                                    .collect();
                                if crosses(&sa.0, &corners)
                                    && crosses(&sb.0, &corners)
                                    && moves(&sa.1, &corners)
                                    && moves(&sb.1, &corners)
                                {
                                    meet = true;
                                    break 'cells;
                                }
                            }
                        }
                    }
                    if meet {
                        let reason = "no relation is stated (faults, abuts or splays)";
                        warnings.push(format!(
                            "the faults {a} and {b} are in one level of the history and \
                             intersect, but {reason}"
                        ));
                    }
                }
            }
        }
        warnings
    }

    /// Find the boundary values of each group in interfaces mode whose function is
    /// `name`, from the raw field in `slot`. Write them into the state of `work`.
    fn interface_values(
        &self,
        work: &mut Work<'_>,
        name: &str,
        slot: usize,
    ) -> Result<(), ModelError> {
        let Some(Some(feature)) = work.model.features.get(slot) else {
            return Ok(());
        };
        let groups = self.definition.history().groups.iter();
        for group in groups.filter(|g| g.function == name && g.mode == GroupMode::Interfaces) {
            let found = raw_boundaries(&self.definition, &group.name, &work.model, feature)?;
            let values = found.iter().map(|b| b.value).collect();
            work.state.boundaries.insert(group.name.clone(), values);
        }
        Ok(())
    }

    /// Set the frames of the `positive` and `negative` entries of the `regions` of `name`. A
    /// frame stays if its entry is the entry of the last successful update, and this update did
    /// not build its source. Else it is set again. A feature with no such entry has no frames.
    fn set_region_frames(&self, work: &mut Work<'_>, name: &str) -> Result<(), ModelError> {
        let entries_of = |recipe: &Recipe| {
            let mut features = recipe.model.features.iter().flatten();
            features
                .find(|f| f.name() == name)
                .map_or(Vec::new(), |f| f.cuts_and_regions().1.to_vec())
        };
        let def = &self.definition;
        let entries = entries_of(def.recipe());
        let old = entries_of(self.committed.definition.recipe());
        let state = &mut work.state;
        let mut found = BTreeMap::new();
        for (i, entry) in entries.iter().enumerate() {
            if entry.kind == RegionKind::Everywhere {
                continue;
            }
            let source = entry.feature.as_ref();
            let rebuilt = source.is_some_and(|s| work.report.built.contains(s));
            let kept = state
                .region_frames
                .get(name)
                .and_then(|m| m.get(&i))
                .filter(|_| !rebuilt && old.get(i) == Some(entry));
            let frame = match kept {
                Some(frame) => *frame,
                None => {
                    let (slots, faults) = (&state.indices, &state.fault_indices);
                    region_frame(def, &work.model, slots, faults, name, i, entry)?
                }
            };
            found.insert(i, frame);
        }
        if found.is_empty() {
            state.region_frames.remove(name);
        } else {
            state.region_frames.insert(name.to_string(), found);
        }
        Ok(())
    }
}

/// Return the boundaries of a group in interfaces mode from the raw field of `feature`.
fn raw_boundaries(
    def: &Definition,
    group: &str,
    model: &ModelSnapshot,
    feature: &ModelFeature,
) -> Result<Vec<BoundaryReport>, ModelError> {
    // The contacts are in the present space: restore them.
    let skip = vec![true; feature.regions.len()];
    let field = |points: &[[f64; 3]]| -> Vec<f64> {
        model.feature_values_except(feature, points, &skip, 1)
    };
    interface_boundaries(def, group, &field)
}

/// Return an error if the zero surface of the domain fault `name` does not cross its support.
fn check_domain_crosses(model: &ModelSnapshot, name: &str, slot: usize) -> Result<(), ModelError> {
    let values = model.features[slot]
        .as_ref()
        .map_or(Cow::Borrowed(&[][..]), |f| f.field.node_values());
    if values.iter().any(|&v| v > 0.0) && values.iter().any(|&v| v < 0.0) {
        return Ok(());
    }
    Err(ModelError::Instructions {
        feature: name.to_string(),
        reason: format!("the zero surface of the domain fault '{name}' does not cross its support"),
    })
}
