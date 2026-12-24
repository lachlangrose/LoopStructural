//! The API of the model crate: the `Model` and its traits.

use crate::error::ModelError;
use crate::model::ModelSnapshot;
use crate::model::build::Job;
use loop_common_core::report::SolveReport;

/// A callback that evaluates a feature that Python defines.
pub trait FeatureCallback: Send + Sync {
    /// Evaluate the feature. `points` holds 3n world values. Return n values.
    fn evaluate(&self, feature: &str, points: &[f64]) -> Result<Vec<f64>, String>;
}

/// A source of build jobs for the stale features.
pub trait JobSource: Send + Sync {
    /// Return the build job of one stale feature.
    fn job(&self, feature: &str, model: &ModelSnapshot) -> Result<Job, ModelError>;
}

/// Options for the load of a model.
#[derive(Debug, Clone)]
pub struct LoadOptions {
    /// Read the solved fields from the fields file.
    pub solved_fields: bool,
    /// The number of threads to use.
    pub threads: usize,
}

impl Default for LoadOptions {
    fn default() -> Self {
        LoadOptions {
            solved_fields: true,
            threads: 1,
        }
    }
}

/// The result of an update.
#[derive(Debug, Clone)]
pub struct UpdateReport {
    /// The names of the features that the update built, in build order.
    pub built: Vec<String>,
    /// The solve reports of the built features.
    pub reports: Vec<SolveReport>,
    /// For each solved job, its name and its build time in seconds, in build order. The time is NaN
    /// on `wasm32-unknown-unknown`, which has no clock.
    pub build_seconds: Vec<(String, f64)>,
    /// The events of the recipe that the update cannot build.
    pub not_built_events: Vec<String>,
    /// The features that the update did not build because a relationship blocks them.
    pub blocked: Vec<String>,
    /// For each feature with excluded data rows, its name and the number of these rows.
    pub excluded_rows: Vec<(String, usize)>,
    /// The warnings of the update.
    pub warnings: Vec<String>,
    /// The frame checks of the distance jobs (spec 035).
    pub frames: Vec<crate::frame_check::FrameCheck>,
    /// The reports of the groups that the update built, oldest group first.
    #[cfg(feature = "recipe")]
    pub groups: Vec<crate::observations::GroupReport>,
}

/// A difference of a datum above this part of the range of the solved values gives a warning.
#[cfg(feature = "recipe")]
const DATA_TOLERANCE: f64 = 1e-3;

/// The warnings of one frame check. `values` are the solved node values of the coordinate.
#[cfg(feature = "recipe")]
fn frame_warnings(check: &crate::frame_check::FrameCheck, values: &[f64]) -> Vec<String> {
    let name = format!("Frame {}, coordinate {}", check.frame, check.coordinate);
    let percentage = |n: usize| 100.0 * n as f64 / check.nodes as f64;
    let mut out = Vec::new();
    if check.closed > 0 {
        out.push(format!(
            "{name}: {} nodes ({:.1} %) are on closed streamlines or on streamlines that cross \
             the start surface two times.",
            check.closed,
            percentage(check.closed)
        ));
    }
    let finite = values.iter().copied().filter(|v| v.is_finite());
    let (low, high) = finite.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), v| {
        (low.min(v), high.max(v))
    });
    let limit = DATA_TOLERANCE * (high - low);
    let mut wrong = check.data.iter().filter_map(|d| {
        let difference = d.difference.filter(|x| x.abs() > limit)?;
        Some((d, d.path_value?, difference))
    });
    if let Some((d, path_value, difference)) = wrong.next() {
        out.push(format!(
            "{name}: {} data differ from the path length to the start surface by more than \
             0.1 % of the range. The first is value row {}: value {}, path value {path_value}, \
             difference {difference}.",
            1 + wrong.count(),
            d.row,
            d.value
        ));
    }
    if 2 * check.undefined > check.nodes {
        out.push(format!(
            "{name}: there is no direction at {:.1} % of the nodes. The distance is not \
             reliable there.",
            percentage(check.undefined)
        ));
    }
    if check.unconnected > 0 {
        out.push(format!(
            "{name}: {} nodes do not connect to the start surface. Their values are \
             extrapolated.",
            check.unconnected
        ));
    }
    out
}

/// Move the frame checks of `build` to `report` and add their warnings.
#[cfg(feature = "recipe")]
fn take_frame_checks(report: &mut UpdateReport, build: &mut [crate::model::build::BuildReport]) {
    for r in build {
        if let Some(check) = r.frame_check.take() {
            report.warnings.extend(frame_warnings(&check, &r.values));
            report.frames.push(check);
        }
    }
}

#[cfg(feature = "recipe")]
pub use engine::Model;

#[cfg(feature = "recipe")]
mod engine {
    mod surfaces;

    use super::{FeatureCallback, JobSource, LoadOptions, UpdateReport, take_frame_checks};
    use crate::data::PreparedData;
    use crate::definition::{BoundaryValues, Definition};
    use crate::edit::Edit;
    use crate::error::ModelError;
    use crate::extents::{
        AbutPlanes, Extent, RegionFrames, abut_planes, abut_warnings, apply_extents_framed,
        extents_of, link_faults, refresh_faults_framed,
    };
    use crate::fault::{Region, Side};
    use crate::fields_file::{
        FieldGrid, FieldSupport, SolvedField, SolvedFields, load_solved_fields_bytes,
        solved_fields_bytes, write_solved_fields_full,
    };
    use crate::groups::snapshot_groups;
    use crate::history::closure::fault_closure;
    use crate::history::resolve::write_ids;
    use crate::history::{GroupMode, History, HistoryEvent, HistoryRecipe, parse_history};
    use crate::impact::{Effect, Impact};
    use crate::instructions::{
        FaultInstructions, FoldInstructions, abut_block_reasons, blocked_features,
        buildable_scalar, fault_instructions, folded_instructions, frame_instructions, group_seeds,
        make_job, method_class, region_block_reasons,
    };
    use crate::load::{empty_model, model_from_fields, recipe_digest, saved_fold};
    use crate::mesh::field::{FieldEval, SupportField};
    use crate::mesh::search::Search;
    use crate::model::build::{FaultShell, Job, Target};
    use crate::model::fold::FoldReport;
    use crate::model::{Feature as ModelFeature, ModelSnapshot};
    use crate::observations::{GroupReport, group_rows, interface_boundaries};
    use crate::progress::{ProgressEvent, Stage, UpdateControl};
    use crate::recipe::{Feature, Recipe, RegionKind};
    use crate::region_frame::region_frame;
    use crate::relations::EventKind;
    use crate::timer::Timer;
    use loop_common_core::bbox::BoundingBox;
    use loop_common_core::factory::MethodFactory;
    use loop_common_core::mesh::{NO_NEIGHBOUR, Order, TetraSupport};
    use loop_common_core::report::{DroppedCount, SolveReport};
    use std::borrow::Cow;
    use std::cell::Cell;
    use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
    use std::hash::{BuildHasher, RandomState};
    use std::sync::Arc;
    use std::sync::atomic::Ordering;

    /// The role of a feature in the folds of the recipe.
    enum FoldRole {
        /// A fold frame.
        Frame,
        /// A folded feature. `three` is true for a folded fold frame (3 slots).
        Folded { frame: String, three: bool },
    }

    /// The state of the last successful update. A failed update goes back to it.
    struct Committed {
        definition: Definition,
        /// The names of the recipe features, in build order.
        order: Vec<String>,
        indices: HashMap<String, usize>,
        /// The index in `ModelSnapshot::chain` of each built fault.
        fault_indices: HashMap<String, usize>,
        /// The 3 slots in `ModelSnapshot::features` of each built fold frame.
        frame_slots: HashMap<String, [usize; 3]>,
        /// The fold of each built folded feature.
        folds: HashMap<String, Arc<FoldReport>>,
        /// `mark_changed` and `add_external_feature` also write here, so an undo keeps them.
        revisions: HashMap<String, u64>,
        /// The boundary values of the groups of the last successful update.
        boundaries: BoundaryValues,
        /// The frames of the region entries of the last successful update.
        region_frames: RegionFrames,
    }

    /// A model with its recipe. It owns all its data and shares nothing with other models.
    pub struct Model {
        /// The recipe and its data.
        definition: Definition,
        /// The last good snapshot.
        snapshot: Arc<ModelSnapshot>,
        /// The revision of each feature. `mark_changed` increases it.
        revisions: HashMap<String, u64>,
        factory: Arc<dyn MethodFactory>,
        callback: Option<Arc<dyn FeatureCallback>>,
        job_source: Option<Arc<dyn JobSource>>,
        /// The features that the caller defines, with their dependencies, in the order of adding.
        externals: Vec<(String, Vec<String>)>,
        /// The names of all features, in build order. The external features are at the end.
        order: Vec<String>,
        /// For each feature, the features that it needs (all relation edges of the recipe).
        needs: HashMap<String, Vec<String>>,
        /// The names of the stale features.
        stale: HashSet<String>,
        /// The index in `ModelSnapshot::features` of each built feature.
        indices: HashMap<String, usize>,
        /// The index in `ModelSnapshot::chain` of each built fault.
        fault_indices: HashMap<String, usize>,
        /// The 3 slots in `ModelSnapshot::features` of each built fold frame.
        frame_slots: HashMap<String, [usize; 3]>,
        /// The fold of each built folded feature.
        folds: HashMap<String, Arc<FoldReport>>,
        /// The frame of each `positive` or `negative` region entry, by holder and entry index.
        region_frames: RegionFrames,
        /// The state of the last successful update. At load, the loaded state.
        committed: Committed,
        /// The boundary values of the groups. The cut entries of the recipe take them.
        boundaries: BoundaryValues,
        /// The names that pending edits newly put into `stale`.
        edited: BTreeSet<String>,
        /// The stale marks of the features that pending edits removed.
        removed_marks: BTreeSet<String>,
        /// The names that `mark_changed` got after the last successful update.
        marked: BTreeSet<String>,
        threads: usize,
        /// The thread pools of this model. No other model uses them.
        #[cfg(feature = "parallel")]
        pools: crate::fault::pool::PoolSet,
    }

    /// Return the names that a feature needs: cut, region, fault, fold frame, abut and splay.
    fn needs_of(feature: &Feature) -> Vec<String> {
        let (cuts, regions) = feature.cuts_and_regions();
        let (faults, frame) = feature.faults_and_frame();
        let mut out: Vec<String> = cuts.iter().map(|c| c.feature.clone()).collect();
        out.extend(regions.iter().filter_map(|r| r.feature.clone()));
        out.extend(faults.iter().cloned());
        out.extend(frame.map(str::to_string));
        if let Feature::Fault(e) = feature {
            out.extend(e.abuts.iter().flatten().map(|a| a.fault.clone()));
            out.extend(e.splays.iter().flatten().cloned());
        }
        out.dedup();
        out
    }

    /// Return the needs of each feature of the recipe.
    fn recipe_needs(recipe: &Recipe) -> HashMap<String, Vec<String>> {
        recipe
            .model
            .features
            .iter()
            .flatten()
            .map(|f| (f.name().to_string(), needs_of(f)))
            .collect()
    }

    /// Return the names of the events that the model cannot build.
    ///
    /// A foliation event is not in the result. An unconformity event is not in the result if
    /// its base is a foliation or a fault that is not blocked. The event of a fault that is not
    /// blocked is not in the result. A blocked fault stays an event. A fold or intrusion
    /// placeholder is in the result only with `placeholders`.
    fn unsupported_events(def: &Definition, placeholders: bool) -> Vec<String> {
        let blocked = blocked_features(def.recipe(), &group_seeds(def));
        let mut built = foliations(def);
        built.retain(|n| !blocked.contains(n));
        let faults: HashSet<String> = def
            .events()
            .into_iter()
            .filter(|e| e.kind == EventKind::Fault && !blocked.contains(&e.name))
            .map(|e| e.name)
            .collect();
        let mut names: Vec<String> = Vec::new();
        for event in def.events() {
            let supported = match event.kind {
                EventKind::Foliation => true,
                EventKind::Unconformity => {
                    built.contains(&event.name) || faults.contains(&event.name)
                }
                EventKind::Fault => faults.contains(&event.name),
                EventKind::FoldFrame | EventKind::FoldedFoliation | EventKind::FoldedFoldFrame => {
                    !blocked.contains(&event.name)
                }
                EventKind::Fold => fold_frame_ok(def, &event.name, &blocked),
                EventKind::Intrusion => !placeholders,
                EventKind::DomainFault => !blocked.contains(&event.name),
            };
            if !supported && !names.contains(&event.name) {
                names.push(event.name);
            }
        }
        names
    }

    /// Return whether a fold placeholder has no frame, or a frame that is not blocked.
    fn fold_frame_ok(def: &Definition, name: &str, blocked: &BTreeSet<String>) -> bool {
        def.source.model.history.iter().all(|event| match event {
            HistoryEvent::Fold(f) if f.name == name => f
                .frame
                .as_ref()
                .is_none_or(|frame| !blocked.contains(frame)),
            _ => true,
        })
    }

    /// Return the names of the foliations of the definition. A folded foliation is one.
    fn foliations(def: &Definition) -> HashSet<String> {
        def.events()
            .into_iter()
            .filter(|e| {
                matches!(
                    e.kind,
                    EventKind::Foliation | EventKind::FoldedFoliation | EventKind::DomainFault
                )
            })
            .map(|e| e.name)
            .collect()
    }

    /// Return the JSON text of a P2 support, with the keys of the Python `to_dict`.
    ///
    /// The 3 grid keys are there only for a cell search. The grid of a bucket search is not
    /// the grid of the mesh.
    fn p2_json(support: &TetraSupport, search: &Search) -> String {
        let n = support.n_elements();
        let elements: Vec<&[u32]> = (0..n).map(|e| support.element(e)).collect();
        // Python uses -1 for no neighbour.
        let neighbour = |x| {
            if x == NO_NEIGHBOUR { -1 } else { i64::from(x) }
        };
        let neighbours: Vec<[i64; 4]> = (0..n)
            .map(|e| support.neighbours(e).map(neighbour))
            .collect();
        let mut out = serde_json::json!({
            // `SupportType.P2UnstructuredTetMesh` of Python.
            "type": 11,
            "nodes": support.nodes(),
            "elements": elements,
            "neighbours": neighbours,
        });
        if let Search::Cells {
            origin,
            nsteps_cells,
            step_vector,
        } = search
        {
            out["origin"] = serde_json::json!(origin);
            out["step_vector"] = serde_json::json!(step_vector);
            out["nsteps_cells"] = serde_json::json!(nsteps_cells);
        }
        out.to_string()
    }

    /// Return a field of the snapshot as the fields file holds it.
    ///
    /// A linear mesh with no cell search has no grid, so the file cannot hold it.
    fn solved_field(name: &str, field: &SupportField) -> Result<SolvedField, ModelError> {
        // The recipe has the local frame, so the rotation of the file is the identity.
        let grid = |origin, step_vector, nsteps| FieldGrid {
            origin,
            step_vector,
            nsteps,
            rotation_xy: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        };
        let (support, values) = match field {
            SupportField::Grid(f) => {
                let g = &f.grid;
                let support = FieldSupport::Grid(grid(g.origin, g.step_vector, g.nsteps));
                (support, f.data.as_f64())
            }
            SupportField::Tetra(f) => {
                let support = match (f.support.order(), f.search.as_ref()) {
                    (Order::P2, search) => FieldSupport::P2 {
                        support_json: p2_json(&f.support, search),
                    },
                    (
                        Order::P1,
                        Search::Cells {
                            origin,
                            nsteps_cells,
                            step_vector,
                        },
                    ) => {
                        let nodes = nsteps_cells.map(|n| n + 1);
                        FieldSupport::Tet(grid(*origin, *step_vector, nodes))
                    }
                    (Order::P1, Search::Buckets { .. }) => {
                        return Err(ModelError::Recipe {
                            path: name.to_string(),
                            reason: "a linear mesh with no grid cannot be saved".to_string(),
                        });
                    }
                };
                (support, Cow::Borrowed(&f.values[..]))
            }
        };
        Ok(SolvedField {
            name: name.to_string(),
            support,
            values: values.into_owned(),
        })
    }

    /// True if the snapshot has a field in the slot.
    fn has_field(model: &ModelSnapshot, slot: usize) -> bool {
        matches!(model.features.get(slot), Some(Some(_)))
    }

    /// Give a core error or a data error the name of its feature. Other errors do not change.
    fn name_feature(error: ModelError, feature: &str) -> ModelError {
        match error {
            ModelError::Core(_) | ModelError::Data { .. } => ModelError::Instructions {
                feature: feature.to_string(),
                reason: error.to_string(),
            },
            other => other,
        }
    }

    /// Set the frames of the `positive` and `negative` entries of the `regions` of `name` in
    /// `frames`. A frame stays if its entry is the entry of `committed`, the definition of the
    /// last successful update, and the update did not build its source (`built`). Else it is
    /// set again. A feature with no such entry has no frames.
    fn set_region_frames(
        def: &Definition,
        committed: &Definition,
        frames: &mut RegionFrames,
        name: &str,
        model: &ModelSnapshot,
        maps: (&HashMap<String, usize>, &HashMap<String, usize>),
        built: &[String],
    ) -> Result<(), ModelError> {
        let entries_of = |recipe: &Recipe| {
            let mut features = recipe.model.features.iter().flatten();
            features
                .find(|f| f.name() == name)
                .map_or(Vec::new(), |f| f.cuts_and_regions().1.to_vec())
        };
        let entries = entries_of(def.recipe());
        let old = entries_of(committed.recipe());
        let mut found = BTreeMap::new();
        for (i, entry) in entries.iter().enumerate() {
            if entry.kind == RegionKind::Everywhere {
                continue;
            }
            let rebuilt = entry.feature.as_ref().is_some_and(|s| built.contains(s));
            let kept = frames
                .get(name)
                .and_then(|m| m.get(&i))
                .filter(|_| !rebuilt && old.get(i) == Some(entry));
            let frame = match kept {
                Some(frame) => *frame,
                None => region_frame(def, model, maps.0, maps.1, name, i, entry)?,
            };
            found.insert(i, frame);
        }
        if found.is_empty() {
            frames.remove(name);
        } else {
            frames.insert(name.to_string(), found);
        }
        Ok(())
    }

    /// Return the group of the history with this name. Another name gives `Recipe`.
    fn unknown_group<'a>(
        def: &'a Definition,
        group: &str,
    ) -> Result<&'a crate::history::HistoryGroup, ModelError> {
        def.history()
            .groups
            .iter()
            .find(|g| g.name == group)
            .ok_or_else(|| ModelError::Recipe {
                path: format!("group '{group}'"),
                reason: "the model has no group with this name".to_string(),
            })
    }

    /// Make the error for a feature that has no field in the snapshot.
    fn not_built(name: &str) -> ModelError {
        ModelError::Recipe {
            path: name.to_string(),
            reason: "the feature is not built".to_string(),
        }
    }

    impl Model {
        /// Make a model from a recipe file. A `.json` suffix means JSON, any other suffix YAML.
        ///
        /// With the option `solved_fields`, and if the file `<stem>.fields.npz` is next to the
        /// recipe, the model reads the solved fields and makes the snapshot from them. It
        /// builds nothing. It applies the cuts and base restrictions of the unconformities to
        /// the loaded foliations. The features that the file cannot give (folds, faulted
        /// foliations, regions, blocked foliations, cubic profiles with constraints,
        /// features that need a solve) stay stale.
        pub fn from_recipe_file(
            path: &std::path::Path,
            factory: Arc<dyn MethodFactory>,
            opts: LoadOptions,
        ) -> Result<Model, ModelError> {
            let text = std::fs::read_to_string(path).map_err(|e| ModelError::Recipe {
                path: path.display().to_string(),
                reason: format!("the file cannot be read: {e}"),
            })?;
            let json = path.extension().and_then(|e| e.to_str()) == Some("json");
            let mut engine =
                Model::from_recipe_str(&text, json, path.parent(), factory, opts.clone())?;
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            let fields_path = path.with_file_name(format!("{stem}.fields.npz"));
            if opts.solved_fields && fields_path.exists() {
                let digest = recipe_digest(&text, json)?;
                let fields = crate::fields_file::load_solved_fields(&fields_path, &digest)?;
                engine.set_fields(&fields)?;
            }
            Ok(engine)
        }

        /// Make a model from JSON recipe text and the solved fields of `fields_bytes`. It is
        /// `from_recipe_file` with no files: it builds nothing, and the features that the
        /// fields cannot give stay stale. Fields of another recipe give `Recipe`.
        pub fn from_recipe_and_fields(
            text: &str,
            fields: &[u8],
            factory: Arc<dyn MethodFactory>,
            opts: LoadOptions,
        ) -> Result<Model, ModelError> {
            let mut engine = Model::from_recipe_str(text, true, None, factory, opts)?;
            let digest = recipe_digest(&engine.recipe_json()?, true)?;
            engine.set_fields(&load_solved_fields_bytes(fields, &digest)?)?;
            Ok(engine)
        }

        /// Make the snapshot of a new model from solved fields.
        fn set_fields(&mut self, fields: &SolvedFields) -> Result<(), ModelError> {
            let loaded = model_from_fields(&self.definition, &self.order, fields)?;
            self.stale.retain(|n| !loaded.indices.contains_key(n));
            let groups = loaded.model.groups.iter();
            self.boundaries = groups
                .map(|g| (g.name.clone(), g.boundaries.clone()))
                .collect();
            self.committed.boundaries = self.boundaries.clone();
            self.snapshot = Arc::new(loaded.model);
            self.committed.indices = loaded.indices.clone();
            self.committed.fault_indices = loaded.fault_indices.clone();
            self.committed.frame_slots = loaded.frame_slots.clone();
            self.committed.folds = loaded.folds.clone();
            self.committed.region_frames = loaded.region_frames.clone();
            self.indices = loaded.indices;
            self.fault_indices = loaded.fault_indices;
            self.frame_slots = loaded.frame_slots;
            self.folds = loaded.folds;
            self.region_frames = loaded.region_frames;
            Ok(())
        }

        /// Make a model from recipe text. `base` is the folder for relative paths.
        ///
        /// The model reads all data. An absent or bad data file is an error.
        pub fn from_recipe_str(
            text: &str,
            json: bool,
            base: Option<&std::path::Path>,
            factory: Arc<dyn MethodFactory>,
            opts: LoadOptions,
        ) -> Result<Model, ModelError> {
            let source = parse_history(text, json)?;
            let mut definition = Definition::load(source, base)?;
            write_ids(&mut definition.source, &definition.history);
            definition.recipe().check_frame_settings()?;
            let order = definition.recipe().build_order()?;
            let needs = recipe_needs(definition.recipe());
            let model = Arc::new(empty_model(definition.recipe())?);
            let revisions: HashMap<String, u64> = order.iter().map(|n| (n.clone(), 0)).collect();
            Ok(Model {
                stale: order.iter().cloned().collect(),
                committed: Committed {
                    definition: definition.clone(),
                    order: order.clone(),
                    indices: HashMap::new(),
                    fault_indices: HashMap::new(),
                    frame_slots: HashMap::new(),
                    folds: HashMap::new(),
                    revisions: revisions.clone(),
                    boundaries: BoundaryValues::new(),
                    region_frames: RegionFrames::new(),
                },
                boundaries: BoundaryValues::new(),
                edited: BTreeSet::new(),
                removed_marks: BTreeSet::new(),
                marked: BTreeSet::new(),
                revisions,
                definition,
                snapshot: model,
                factory,
                callback: None,
                job_source: None,
                externals: Vec::new(),
                order,
                needs,
                indices: HashMap::new(),
                fault_indices: HashMap::new(),
                frame_slots: HashMap::new(),
                folds: HashMap::new(),
                region_frames: RegionFrames::new(),
                threads: opts.threads,
                #[cfg(feature = "parallel")]
                pools: crate::fault::pool::PoolSet::new(),
            })
        }

        /// Set the callback for the features that Python defines.
        pub fn set_callback(&mut self, cb: Arc<dyn FeatureCallback>) {
            self.callback = Some(cb);
        }

        /// Set the source of the build jobs.
        pub fn set_job_source(&mut self, js: Arc<dyn JobSource>) {
            self.job_source = Some(js);
        }

        /// Add a feature that the caller defines (for example in Python). It is not in the recipe.
        /// It depends on the named features, joins the stale set, and the callback evaluates it.
        /// A name that is in use gives `Recipe`. A feature that a pending edit removed keeps
        /// its name in use until `update` succeeds. An unknown dependency gives
        /// `UnknownFeature`.
        ///
        /// A failed `update` keeps the external feature. It removes only the dependencies on
        /// the features that the undo removes.
        pub fn add_external_feature(
            &mut self,
            name: &str,
            depends_on: &[&str],
        ) -> Result<(), ModelError> {
            let in_use = |order: &[String]| order.iter().any(|n| n == name);
            if in_use(&self.order) || in_use(&self.committed.order) {
                return Err(ModelError::Recipe {
                    path: name.to_string(),
                    reason: "the feature name is already in use".to_string(),
                });
            }
            if let Some(d) = depends_on
                .iter()
                .find(|d| !self.order.iter().any(|n| n == *d))
            {
                return Err(ModelError::UnknownFeature {
                    name: d.to_string(),
                });
            }
            let deps: Vec<String> = depends_on.iter().map(|d| d.to_string()).collect();
            self.needs.insert(name.to_string(), deps.clone());
            self.externals.push((name.to_string(), deps));
            self.order.push(name.to_string());
            self.revisions.insert(name.to_string(), 0);
            self.committed.revisions.insert(name.to_string(), 0);
            self.stale.insert(name.to_string());
            Ok(())
        }

        /// Return the recipe of the model.
        pub fn recipe(&self) -> &Recipe {
            self.definition.recipe()
        }

        /// Return the version 3 source of the model.
        pub fn source(&self) -> &HistoryRecipe {
            self.definition.source()
        }

        /// Return the history that the resolve derives from the source.
        pub fn history(&self) -> &History {
            self.definition.history()
        }

        /// Return the definition of the model.
        pub fn definition(&self) -> &Definition {
            &self.definition
        }

        /// Apply an edit and report the features that it affects. It builds nothing.
        ///
        /// With a job source, all features of the report become stale. With none, only the
        /// features of the report that need a new solve become stale. In the two cases, the
        /// external features that depend on a feature of the report become stale.
        /// The snapshot does not change. A removed feature keeps its slot in the snapshot.
        /// On an error, the model does not change.
        ///
        /// The edited definition must pass the checks of the load. The removal of a feature
        /// that an external feature depends on gives `InUse`. A new feature with the name of
        /// an external feature gives `Edit`.
        pub fn edit(&mut self, edit: Edit) -> Result<Impact, ModelError> {
            let mut next = self.definition.clone();
            let moved: BTreeSet<String> = match &edit {
                Edit::FaultDisplacement { fault, .. }
                | Edit::FaultProfile { fault, .. }
                | Edit::FaultSteps { fault, .. } => [fault.clone()].into(),
                _ => BTreeSet::new(),
            };
            let mut direct = crate::edit::apply(&mut next, edit)?;
            next.recipe().check_frame_settings()?;
            let mut order = next.build_order()?;
            next.check_data()?;
            // Only for its check of the bounding box.
            empty_model(next.recipe())?;
            if let Some((name, _)) = self.externals.iter().find(|(n, _)| order.contains(n)) {
                return Err(ModelError::Edit {
                    reason: format!("the feature name {name} is already in use"),
                });
            }
            let removed: Vec<String> = self
                .order
                .iter()
                .filter(|n| !self.is_external(n) && !order.contains(n))
                .cloned()
                .collect();
            for name in &removed {
                let users: Vec<String> = self
                    .externals
                    .iter()
                    .filter(|(_, deps)| deps.contains(name))
                    .map(|(user, _)| user.clone())
                    .collect();
                if !users.is_empty() {
                    return Err(ModelError::InUse {
                        name: name.clone(),
                        users,
                    });
                }
            }
            direct.extend(self.definition.heading_effects(&next));
            let impact = crate::impact::propagate(&next, direct, &moved)?;

            // No step after this line can fail.
            for name in &removed {
                // A mark that no pending edit made must come back after an undo.
                let by_edit = self.edited.remove(name);
                if self.stale.remove(name) && !by_edit {
                    self.removed_marks.insert(name.clone());
                }
                self.indices.remove(name);
                self.frame_slots.remove(name);
                self.folds.remove(name);
                self.revisions.remove(name);
            }
            for name in &order {
                self.revisions.entry(name.clone()).or_insert(0);
            }
            self.needs = recipe_needs(next.recipe());
            self.needs.extend(self.externals.iter().cloned());
            order.extend(self.externals.iter().map(|(n, _)| n.clone()));
            self.order = order;
            let mut changed: HashSet<&str> =
                impact.features.iter().map(|(n, _)| n.as_str()).collect();
            // An external feature depends only on earlier names, so one pass is sufficient.
            for (name, deps) in &self.externals {
                if deps.iter().any(|d| changed.contains(d.as_str())) {
                    changed.insert(name);
                }
            }
            // With no job source, `update` builds only for a new solve.
            if self.job_source.is_none() {
                for (name, effect) in &impact.features {
                    if *effect != Effect::NewSolve {
                        changed.remove(name.as_str());
                    }
                }
            }
            for name in changed {
                if self.stale.insert(name.to_string()) {
                    self.edited.insert(name.to_string());
                }
            }
            self.definition = next;
            Ok(impact)
        }

        /// Save the recipe and its data. `path` is the new recipe file.
        pub fn save(&self, path: &std::path::Path) -> Result<(), ModelError> {
            crate::save::save(&self.definition, path)
        }

        /// Save the recipe, its data and the solved fields. `path` is the new recipe file.
        ///
        /// The solved fields file is `<stem>.fields.npz`, next to `path`. Its format is the
        /// format of the Python package.
        ///
        /// All checks run before any file changes. Pending edits, or a stale foliation that is
        /// not blocked, give `PendingEdits`. A blocked foliation gives `Blocked`. An event that
        /// the engine cannot build gives `UnsupportedEvents`.
        ///
        /// Then the model does `save`, which removes the old fields file, and writes the new
        /// one. If the write of the fields fails, the definition stays saved with no fields
        /// file.
        ///
        /// The saved file holds the raw fields, and the recipe is the authority for cuts and
        /// base restrictions, also for a model built with a `JobSource`.
        pub fn save_with_fields(&self, path: &std::path::Path) -> Result<(), ModelError> {
            let solved = self.solved_fields()?;
            self.save(path)?;
            let fail = |reason: String| ModelError::Recipe {
                path: path.display().to_string(),
                reason,
            };
            // The digest is of the text that the save wrote.
            let text = std::fs::read_to_string(path)
                .map_err(|e| fail(format!("the file cannot be read: {e}")))?;
            let json = path.extension().and_then(|e| e.to_str()) == Some("json");
            let digest = recipe_digest(&text, json)?;
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            let target = path.with_file_name(format!("{stem}.fields.npz"));
            // A reader must not see an incomplete file. Each save has its own name.
            let tag = RandomState::new().hash_one(std::process::id());
            let temp = path.with_file_name(format!(".{stem}.fields.npz.{tag:016x}.tmp"));
            let written = write_solved_fields_full(&temp, &digest, &solved).and_then(|()| {
                std::fs::rename(&temp, &target)
                    .map_err(|e| fail(format!("the fields file cannot be written: {e}")))
            });
            if written.is_err() {
                // A temporary file that is not there is not an error.
                let _ = std::fs::remove_file(&temp);
            }
            written
        }

        /// Return the recipe with its edits as JSON text, as `save` writes it to a `.json` file.
        pub fn recipe_json(&self) -> Result<String, ModelError> {
            crate::save::recipe_text(&self.definition, std::path::Path::new("recipe.json"))
        }

        /// Return the solved fields as the bytes of the file that `save_with_fields` writes.
        /// The errors are the refusals of `save_with_fields`. Load the bytes with
        /// `from_recipe_and_fields` and the text of `recipe_json`.
        pub fn fields_bytes(&self) -> Result<Vec<u8>, ModelError> {
            let solved = self.solved_fields()?;
            solved_fields_bytes(&recipe_digest(&self.recipe_json()?, true)?, &solved)
        }

        /// Return the solved fields in build order, the fold state of each folded feature, the
        /// region frames and the frame headings.
        /// A foliation gives one field. A fault, a fold frame and a folded fold frame give 3
        /// fields `"{name}__{c}"`. The fold key is the name of a folded foliation, or
        /// `"{name}__0"` of a folded fold frame. The errors are the refusals of
        /// `save_with_fields`.
        fn solved_fields(&self) -> Result<SolvedFields, ModelError> {
            let foliations = foliations(&self.definition);
            let frames: HashSet<String> = self
                .definition
                .events()
                .into_iter()
                .filter(|e| matches!(e.kind, EventKind::FoldFrame | EventKind::FoldedFoldFrame))
                .map(|e| e.name)
                .collect();
            let faults: HashSet<String> = self
                .definition
                .events()
                .into_iter()
                .filter(|e| e.kind == EventKind::Fault)
                .map(|e| e.name)
                .collect();
            let blocked = blocked_features(self.recipe(), &group_seeds(&self.definition));
            let stale = |n: &String| self.stale.contains(n) && !blocked.contains(n);
            let kinds = foliations.iter().chain(&faults).chain(&frames);
            if self.has_pending_edits() || kinds.into_iter().any(stale) {
                return Err(ModelError::PendingEdits);
            }
            if !blocked.is_empty() {
                let features = self.order.iter().filter(|n| blocked.contains(*n));
                return Err(ModelError::Blocked {
                    features: features.cloned().collect(),
                });
            }
            let events = unsupported_events(&self.definition, true);
            if !events.is_empty() {
                return Err(ModelError::UnsupportedEvents { events });
            }
            let mut out = Vec::new();
            let mut headings = BTreeMap::new();
            for name in self.order.iter().filter(|n| foliations.contains(*n)) {
                let slot = self.indices.get(name);
                let feature = slot
                    .and_then(|&i| self.snapshot.features.get(i))
                    .and_then(Option::as_ref)
                    .ok_or_else(|| not_built(name))?;
                out.push(solved_field(name, &feature.field)?);
            }
            // A fault is saved as its 3 frame fields. Its slot in `features` is not saved.
            for name in self.order.iter().filter(|n| faults.contains(*n)) {
                let fault = self
                    .fault_indices
                    .get(name)
                    .and_then(|&i| self.snapshot.chain.faults.get(i))
                    .ok_or_else(|| not_built(name))?;
                if let Some(d) = fault.direction {
                    headings.insert(name.clone(), d.heading);
                }
                for (k, frame) in fault.frame.iter().enumerate() {
                    out.push(solved_field(&format!("{name}__{k}"), frame)?);
                }
            }
            // A fold frame and a folded fold frame are saved as their 3 fields.
            for name in self.order.iter().filter(|n| frames.contains(*n)) {
                let slots = self.frame_slots.get(name).ok_or_else(|| not_built(name))?;
                if let Some(d) = self.snapshot.frame_directions.get(&slots[0]) {
                    headings.insert(name.clone(), d.heading);
                }
                for (k, &slot) in slots.iter().enumerate() {
                    let feature = self
                        .snapshot
                        .features
                        .get(slot)
                        .and_then(Option::as_ref)
                        .ok_or_else(|| not_built(name))?;
                    out.push(solved_field(&format!("{name}__{k}"), &feature.field)?);
                }
            }
            let mut folds = BTreeMap::new();
            for name in &self.order {
                let Some(report) = self.folds.get(name) else {
                    continue;
                };
                let key = if frames.contains(name) {
                    format!("{name}__0")
                } else {
                    name.clone()
                };
                folds.insert(key, saved_fold(report));
            }
            Ok(SolvedFields {
                fields: out,
                folds,
                regions: self.region_frames.clone(),
                frames: headings,
            })
        }

        /// Return the build job of a feature. It solves nothing.
        ///
        /// The faults of the job are the closure of the `faults` list of the feature, in the
        /// order that `update` uses to build it. The target is the model slot of the feature.
        /// A feature with no slot gets the next free index. A name that the recipe does not have gives `UnknownFeature`. A feature
        /// that is not a foliation gives `UnsupportedEvents`. A blocked foliation gives
        /// `Blocked`. A setting or data that the model cannot use gives `Instructions`.
        pub fn instructions(&self, feature: &str) -> Result<Job, ModelError> {
            let slot = self.indices.get(feature).copied();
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
            let closure =
                fault_closure(self.recipe(), named).map_err(|e| name_feature(e, feature))?;
            let mut order = Vec::new();
            for name in &closure.order {
                let built = self.fault_indices.get(name).filter(|_| {
                    let field = self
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

        /// Return the `faults` list of a feature of the recipe. A name that is not there gives
        /// an empty list.
        fn fault_list(&self, feature: &str) -> Vec<String> {
            let mut features = self.recipe().model.features.iter().flatten();
            features
                .find(|f| f.name() == feature)
                .map(|f| f.faults_and_frame().0.to_vec())
                .unwrap_or_default()
        }

        /// Return true if the fault `name` of the recipe has displacement 0.
        fn recipe_displacement_is_zero(&self, name: &str) -> bool {
            let mut features = self.recipe().model.features.iter().flatten();
            features.any(|f| {
                f.name() == name && matches!(f, Feature::Fault(x) if x.displacement == 0.0)
            })
        }

        /// Return true if `name` is a fault of the recipe.
        fn is_fault(&self, name: &str) -> bool {
            let mut features = self.recipe().model.features.iter().flatten();
            features.any(|f| f.name() == name && matches!(f, Feature::Fault(_)))
        }

        /// Return true if `name` is a fault of the recipe that is blocked.
        fn is_blocked_fault(&self, name: &str) -> bool {
            let mut features = self.recipe().model.features.iter().flatten();
            let kind = features.any(|f| f.name() == name && matches!(f, Feature::Fault(_)));
            kind && blocked_features(self.recipe(), &group_seeds(&self.definition)).contains(name)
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
                match self.frame_slots.get(feature) {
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
                        vec![self.indices.get(feature).copied().unwrap_or(next)]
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

        /// Return the fold of a built or loaded folded feature.
        ///
        /// A name that is not a folded feature gives `UnsupportedEvents`. A blocked feature
        /// gives `Blocked`. A folded feature that is not built gives `Instructions` ("call
        /// update").
        pub fn fold_report(&self, feature: &str) -> Result<FoldReport, ModelError> {
            if !matches!(self.fold_role(feature)?, FoldRole::Folded { .. }) {
                return Err(ModelError::UnsupportedEvents {
                    events: vec![feature.to_string()],
                });
            }
            let blocked = blocked_features(self.recipe(), &group_seeds(&self.definition));
            if blocked.contains(feature) {
                return Err(ModelError::Blocked {
                    features: vec![feature.to_string()],
                });
            }
            self.folds
                .get(feature)
                .filter(|_| !self.stale.contains(feature))
                .map(|report| report.as_ref().clone())
                .ok_or_else(|| ModelError::Instructions {
                    feature: feature.to_string(),
                    reason: format!("the fold of {feature} is not built; call update"),
                })
        }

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
                .map_err(|reason| ModelError::Recipe {
                    path: frame.to_string(),
                    reason,
                })
        }

        /// The checks of a frame coordinate of a fold frame or a folded fold frame. Return
        /// the 3 slots of the frame.
        fn fold_frame_slots(
            &self,
            frame: &str,
            coordinate: usize,
        ) -> Result<[usize; 3], ModelError> {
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

        /// Return the role of `feature` in the folds of the recipe. A name that the recipe
        /// does not have gives `UnknownFeature`. A foliation with a `frame` block gives
        /// `Blocked`. Another feature gives `UnsupportedEvents`.
        fn fold_role(&self, feature: &str) -> Result<FoldRole, ModelError> {
            let mut features = self.recipe().model.features.iter().flatten();
            let entry = features.find(|f| f.name() == feature).ok_or_else(|| {
                ModelError::UnknownFeature {
                    name: feature.to_string(),
                }
            })?;
            let folded = |frame: &str, three: bool| FoldRole::Folded {
                frame: frame.to_string(),
                three,
            };
            match entry {
                Feature::FoldFrame(_) => Ok(FoldRole::Frame),
                Feature::FoldedFoliation(e) => Ok(folded(&e.fold_frame, false)),
                Feature::FoldedFoldFrame(e) => Ok(folded(&e.fold_frame, true)),
                Feature::Foliation(e) => match (&e.frame, &e.fold) {
                    (Some(_), _) => Err(ModelError::Blocked {
                        features: vec![feature.to_string()],
                    }),
                    (None, Some(block)) => Ok(folded(&block.fold_frame, false)),
                    (None, None) => Err(ModelError::UnsupportedEvents {
                        events: vec![feature.to_string()],
                    }),
                },
                _ => Err(ModelError::UnsupportedEvents {
                    events: vec![feature.to_string()],
                }),
            }
        }

        /// Return the 3 slots of the built fold frame `frame`. `feature` is the feature that
        /// needs it. A frame that is not built, or is stale, gives `Instructions`.
        fn built_frame_slots(&self, feature: &str, frame: &str) -> Result<[usize; 3], ModelError> {
            self.frame_slots
                .get(frame)
                .copied()
                .filter(|slots| {
                    !self.stale.contains(frame)
                        && slots.iter().all(|&i| has_field(&self.snapshot, i))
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
            let faults =
                (!indices.is_empty()).then_some((&self.snapshot.chain, indices.as_slice()));
            let hosts: HashMap<String, usize> = self
                .fault_indices
                .iter()
                .filter(|(name, _)| !self.stale.contains(*name))
                .map(|(name, &i)| (name.clone(), i))
                .collect();
            fault_instructions(&self.definition, fault, index, faults, &hosts)
                .map(|(instructions, _)| instructions)
        }

        /// The cuts and base restrictions of a foliation. It solves nothing.
        ///
        /// A boundary value that the last update found fills each entry that takes one.
        ///
        /// A name that the recipe does not have gives `UnknownFeature`. A feature that is not
        /// a foliation or a fault gives `UnsupportedEvents`. A blocked feature gives `Blocked`.
        pub fn extents(&self, feature: &str) -> Result<Vec<Extent>, ModelError> {
            if self.is_blocked_fault(feature) {
                return Err(ModelError::Blocked {
                    features: vec![feature.to_string()],
                });
            }
            if !self.is_fault(feature) {
                buildable_scalar(&self.definition, feature)?;
            }
            let recipe = self.definition.recipe_with(&self.boundaries);
            Ok(extents_of(&recipe, feature))
        }

        /// Return the data rows and the report of a group. It solves nothing.
        ///
        /// A name that is not a group of the history gives `Recipe`.
        pub fn constraints(&self, group: &str) -> Result<(PreparedData, GroupReport), ModelError> {
            let def = &self.definition;
            let function = unknown_group(def, group)?;
            let method = method_class(def.recipe(), &function.function);
            group_rows(&def.source, def.history(), &def.tables, group, method)
        }

        /// Return the boundary values of a group from the snapshot. It solves nothing.
        ///
        /// The list has one value for each unit and one for the top. NaN: the boundary has no
        /// value. Before the first update, these are the values that the history gives. A name
        /// that is not a group of the history gives `Recipe`.
        pub fn boundary_values(&self, group: &str) -> Result<Vec<f64>, ModelError> {
            let known = unknown_group(&self.definition, group)?;
            let built = self.snapshot.groups.iter().find(|g| g.name == group);
            Ok(built.map_or_else(|| known.boundaries.clone(), |g| g.boundaries.clone()))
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
                .indices
                .get(feature)
                .ok_or_else(|| not_built(feature))?;
            let model = &self.snapshot;
            let threads = self.threads;
            let scale = self.gradient_scale();
            self.run(|| model.feature_gradients(index, points, scale, threads))
                .map(|(gradients, _)| gradients)
                .map_err(|reason| ModelError::Recipe {
                    path: feature.to_string(),
                    reason,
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

        /// Return the revision of a feature. It grows with each `mark_changed` of the feature.
        pub fn revision(&self, feature: &str) -> Option<u64> {
            self.revisions.get(feature).copied()
        }

        /// Return the current snapshot of the model.
        pub fn snapshot(&self) -> &ModelSnapshot {
            &self.snapshot
        }

        /// Return the names of the stale features, in build order.
        pub fn stale(&self) -> Vec<String> {
            self.order
                .iter()
                .filter(|n| self.stale.contains(*n))
                .cloned()
                .collect()
        }

        /// Mark a feature as changed. The features that depend on it become stale.
        /// The dependents are found over all relation edges, also over the transitive ones.
        ///
        /// A stale feature that was built gives the values of the last good snapshot, until `update` succeeds.
        /// A mark stays after a failed `update`.
        pub fn mark_changed(&mut self, feature: &str) -> Result<(), ModelError> {
            if !self.order.iter().any(|n| n == feature) {
                return Err(ModelError::UnknownFeature {
                    name: feature.to_string(),
                });
            }
            for revisions in [&mut self.revisions, &mut self.committed.revisions] {
                if let Some(r) = revisions.get_mut(feature) {
                    *r += 1;
                }
            }
            self.marked.insert(feature.to_string());
            let names = self.with_dependents([feature]);
            for name in &names {
                self.edited.remove(name);
            }
            self.stale.extend(names);
            Ok(())
        }

        /// Return the roots and all features that depend on them, over all relation edges.
        fn with_dependents<'a>(&'a self, roots: impl IntoIterator<Item = &'a str>) -> Vec<String> {
            let mut found: HashSet<&str> = roots.into_iter().collect();
            loop {
                let more: Vec<&str> = self
                    .order
                    .iter()
                    .filter(|n| !found.contains(n.as_str()))
                    .filter(|n| {
                        self.needs
                            .get(*n)
                            .is_some_and(|d| d.iter().any(|x| found.contains(x.as_str())))
                    })
                    .map(String::as_str)
                    .collect();
                if more.is_empty() {
                    break;
                }
                found.extend(more);
            }
            found.into_iter().map(str::to_string).collect()
        }

        fn is_external(&self, name: &str) -> bool {
            self.externals.iter().any(|(n, _)| n == name)
        }

        /// True if the definition is not the definition of the last successful update.
        fn has_pending_edits(&self) -> bool {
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
                indices: self.indices.clone(),
                fault_indices: self.fault_indices.clone(),
                frame_slots: self.frame_slots.clone(),
                folds: self.folds.clone(),
                revisions: self.revisions.clone(),
                boundaries: self.boundaries.clone(),
                region_frames: self.region_frames.clone(),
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
            self.indices = self.committed.indices.clone();
            self.fault_indices = self.committed.fault_indices.clone();
            self.frame_slots = self.committed.frame_slots.clone();
            self.folds = self.committed.folds.clone();
            self.region_frames = self.committed.region_frames.clone();
            self.revisions = self.committed.revisions.clone();
            self.boundaries = self.committed.boundaries.clone();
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
        fn run<R: Send>(&self, f: impl FnOnce() -> R + Send) -> R {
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
        /// The update stores `false` in the cancel flag when it starts. Before each solve it
        /// reads the flag. If the flag is `true`, the update stops with `Cancelled` and keeps
        /// the pending edits, the stale set and the snapshot as they were before the update.
        /// A later `update` then builds the model. The progress function gets a `Start` event
        /// before each solve and an `End` event after each solve that succeeds.
        pub fn update_with(
            &mut self,
            control: UpdateControl<'_>,
        ) -> Result<UpdateReport, ModelError> {
            if let Some(flag) = control.cancel {
                flag.store(false, Ordering::SeqCst);
            }
            let frames = self.region_frames.clone();
            let frame_slots = self.frame_slots.clone();
            let folds = self.folds.clone();
            let counter = Cell::new(0usize);
            let result = self.build(control, &counter);
            match &result {
                Ok(_) => self.commit(),
                // A cancel keeps the pending edits. The build changes only these fields of
                // the model before its last step, so only these go back.
                Err(ModelError::Cancelled { .. }) => {
                    self.region_frames = frames;
                    self.frame_slots = frame_slots;
                    self.folds = folds;
                }
                Err(_) => self.undo(),
            }
            result
        }

        /// Stop with `Cancelled` if the cancel flag is set. Else count the solve and send
        /// its `Start` event. Return the time of the start.
        fn begin_solve(
            control: UpdateControl<'_>,
            counter: &Cell<usize>,
            name: &str,
        ) -> Result<Timer, ModelError> {
            if control
                .cancel
                .is_some_and(|flag| flag.load(Ordering::SeqCst))
            {
                return Err(ModelError::Cancelled {
                    before: name.into(),
                });
            }
            counter.set(counter.get() + 1);
            if let Some(progress) = control.progress {
                progress(&ProgressEvent {
                    feature: name.to_string(),
                    stage: Stage::Start,
                    index: counter.get(),
                    seconds: None,
                });
            }
            Ok(Timer::start())
        }

        /// Send the `End` event of the solve that `begin_solve` started.
        fn end_solve(control: UpdateControl<'_>, counter: &Cell<usize>, name: &str, start: Timer) {
            if let Some(progress) = control.progress {
                progress(&ProgressEvent {
                    feature: name.to_string(),
                    stage: Stage::End,
                    index: counter.get(),
                    seconds: Some(start.seconds()),
                });
            }
        }

        /// The build of `update`. It changes the model only if it succeeds.
        fn build(
            &mut self,
            control: UpdateControl<'_>,
            counter: &Cell<usize>,
        ) -> Result<UpdateReport, ModelError> {
            let stale = self.stale();
            if let Some(name) = stale.iter().find(|n| self.is_external(n))
                && self.callback.is_none()
            {
                return Err(ModelError::NoCallback {
                    feature: name.clone(),
                });
            }
            let mut report = UpdateReport {
                built: Vec::new(),
                reports: Vec::new(),
                build_seconds: Vec::new(),
                not_built_events: Vec::new(),
                blocked: Vec::new(),
                excluded_rows: Vec::new(),
                warnings: Vec::new(),
                groups: Vec::new(),
                frames: Vec::new(),
            };
            let mut jobs: Vec<Job> = Vec::new();
            let mut indices = self.indices.clone();
            let mut fault_indices = self.fault_indices.clone();
            let mut native: Option<ModelSnapshot> = None;
            let mut planes = AbutPlanes::new();
            // The blocked features. With a job source, the model does not use this rule.
            let mut blocked = BTreeSet::new();
            // The functions of the blocked groups, and the targets of a boundary with no value.
            let mut seeds = BTreeSet::new();
            if let Some(js) = &self.job_source {
                for name in stale.iter().filter(|n| !self.is_external(n)) {
                    let job = js
                        .job(name, &self.snapshot)
                        .map_err(|e| name_feature(e, name))?;
                    if let Target::Feature(i) = job.target {
                        indices.insert(name.clone(), i);
                    }
                    jobs.push(job);
                    report.built.push(name.clone());
                }
            } else {
                report.not_built_events = unsupported_events(&self.definition, true);
                seeds = group_seeds(&self.definition);
                blocked = blocked_features(self.recipe(), &seeds);
                report
                    .warnings
                    .extend(abut_block_reasons(self.recipe(), &blocked));
                report.warnings.extend(region_block_reasons(self.recipe()));
                planes = abut_planes(&self.definition, &blocked)?;
                native = Some(self.build_native(
                    &mut report,
                    &mut indices,
                    &mut fault_indices,
                    &blocked,
                    &planes,
                    control,
                    counter,
                )?);
            }
            let mut model = if let Some(model) = native {
                model
            } else if jobs.is_empty() {
                ModelSnapshot::clone(&self.snapshot)
            } else {
                let old = self.snapshot.clone();
                let factory = self.factory.clone();
                let threads = self.threads;
                // The jobs and `report.built` have the same order. The first name is the
                // name of the solve.
                let name = report.built.first().cloned().unwrap_or_default();
                let start = Self::begin_solve(control, counter, &name)?;
                let (model, mut build) =
                    self.run(move || old.build_features(jobs, Vec::new(), threads, factory))?;
                Self::end_solve(control, counter, &name, start);
                // `build_features` only warns. The jobs of a job source keep that rule.
                if self.job_source.is_none()
                    && let Some(r) = build.iter().find(|r| !r.converged)
                {
                    return Err(ModelError::NoConvergence {
                        feature: r.name.clone(),
                    });
                }
                take_frame_checks(&mut report, &mut build);
                report.reports = build
                    .into_iter()
                    .map(|r| SolveReport {
                        converged: r.converged,
                        iterations: r.iterations,
                        residual: r.residual,
                        max_violation: 0.0,
                        peak_bytes: 0,
                        warnings: r.warnings,
                        dropped: Vec::new(),
                    })
                    .collect();
                model
            };
            if self.job_source.is_none() {
                let warnings = self.level_warnings(&model, &fault_indices, &report.built);
                report.warnings.extend(warnings);
            }
            let mut boundaries = self.boundaries.clone();
            if self.job_source.is_none() {
                let def = &self.definition;
                let history = def.history();
                // The boundary values and the reports of the groups. The fields are raw here.
                boundaries = BoundaryValues::new();
                for group in &history.groups {
                    let built = report.built.contains(&group.function)
                        && !blocked.contains(&group.function);
                    let feature = indices
                        .get(&group.function)
                        .and_then(|&i| model.features.get(i))
                        .and_then(Option::as_ref)
                        .filter(|_| built);
                    let method = method_class(def.recipe(), &group.function);
                    let mut group_report = None;
                    if built {
                        let rows =
                            group_rows(&def.source, history, &def.tables, &group.name, method);
                        group_report = Some(rows?.1);
                    }
                    let list = match (group.mode, feature) {
                        (GroupMode::Values, _) => Some(group.boundaries.clone()),
                        (GroupMode::Interfaces, Some(feature)) => {
                            let field = |points: &[[f64; 3]]| -> Vec<f64> {
                                points.iter().map(|&p| feature.field.value(p)).collect()
                            };
                            let found = interface_boundaries(def, &group.name, &field)?;
                            let list = found.iter().map(|b| b.value).collect();
                            if let Some(r) = &mut group_report {
                                r.boundaries = found;
                            }
                            Some(list)
                        }
                        // A group that the update did not build keeps its last values.
                        (GroupMode::Interfaces, None) => self.boundaries.get(&group.name).cloned(),
                    };
                    if let Some(list) = list {
                        boundaries.insert(group.name.clone(), list);
                    }
                    report.groups.extend(group_report);
                }
                // A cut that takes a boundary with no value blocks its foliation.
                let has_value = |group: &str, boundary: usize| {
                    boundaries
                        .get(group)
                        .and_then(|b| b.get(boundary))
                        .is_some_and(|v| !v.is_nan())
                };
                let no_value: Vec<String> = def
                    .slots
                    .iter()
                    .filter(|s| !has_value(&s.group, s.boundary))
                    .map(|s| s.target.clone())
                    .collect();
                if !no_value.is_empty() {
                    seeds.extend(no_value);
                    let all = blocked_features(self.recipe(), &seeds);
                    let foliations = foliations(&self.definition);
                    let names = self.order.iter().filter(|n| foliations.contains(*n));
                    for name in names.filter(|n| all.contains(*n) && !blocked.contains(*n)) {
                        // The reason: the boundary has no value.
                        report.blocked.push(name.clone());
                    }
                    blocked = all;
                }
                // A blocked or removed feature has no field.
                let mut used: HashSet<usize> = indices
                    .iter()
                    .filter(|(name, _)| !blocked.contains(*name))
                    .map(|(_, &i)| i)
                    .collect();
                // The 3 slots of a fold frame, or of a folded fold frame, stay.
                let frames = self.frame_slots.iter();
                used.extend(
                    frames
                        .filter(|(name, _)| !blocked.contains(*name))
                        .flat_map(|(_, slots)| slots.iter().copied()),
                );
                for (i, slot) in model.features.iter_mut().enumerate() {
                    if !used.contains(&i) {
                        *slot = None;
                    }
                }
                model.frame_directions.retain(|i, _| used.contains(i));
                let recipe = def.recipe_with(&boundaries);
                let names: Vec<String> = fault_indices.keys().cloned().collect();
                link_faults(&recipe, &indices, &fault_indices, &mut model)?;
                // The frames of the foliations and the domain faults. A fault has its frames
                // from the build.
                let holders: Vec<String> = recipe
                    .model
                    .features
                    .iter()
                    .flatten()
                    .filter(|f| matches!(f, Feature::Foliation(_) | Feature::DomainFault(_)))
                    .map(|f| f.name().to_string())
                    .filter(|n| !blocked.contains(n))
                    .filter(|n| indices.get(n).is_some_and(|&i| has_field(&model, i)))
                    .collect();
                for name in &holders {
                    set_region_frames(
                        def,
                        &self.committed.definition,
                        &mut self.region_frames,
                        name,
                        &model,
                        (&indices, &fault_indices),
                        &report.built,
                    )
                    .map_err(|e| name_feature(e, name))?;
                }
                // A blocked or removed holder, and a holder with no field, has no frames. Thus
                // a save writes no frame that is out of date.
                self.region_frames.retain(|n, _| {
                    let slot = indices.get(n);
                    (holders.contains(n) || fault_indices.contains_key(n))
                        && slot.is_some_and(|&i| has_field(&model, i))
                });
                refresh_faults_framed(
                    &recipe,
                    &names,
                    &indices,
                    &fault_indices,
                    &planes,
                    &self.region_frames,
                    &mut model,
                )?;
                let frames = &self.region_frames;
                apply_extents_framed(
                    &recipe,
                    &blocked,
                    &indices,
                    &fault_indices,
                    frames,
                    &mut model,
                );
                report
                    .warnings
                    .extend(abut_warnings(def, &fault_indices, &model)?);
                // A group takes only a feature that has a field.
                let mut fields = indices.clone();
                fields.retain(|_, i| has_field(&model, *i));
                model.groups = Arc::new(snapshot_groups(history, &boundaries, &fields));
                model.basement = history.basement.as_ref().map(|u| u.id);
            }
            // No step after this line can fail.
            if self.job_source.is_some() {
                self.stale.clear();
            } else {
                // A built foliation that a boundary with no value blocks stays stale.
                for name in report.built.iter().filter(|n| !blocked.contains(*n)) {
                    self.stale.remove(name);
                }
                // The callback evaluates an external feature. It needs no build.
                for (name, _) in &self.externals {
                    self.stale.remove(name);
                }
            }
            self.snapshot = Arc::new(model);
            self.indices = indices;
            self.fault_indices = fault_indices;
            self.boundaries = boundaries;
            Ok(report)
        }

        /// Build the jobs of `jobs` and `shells` on `model`. Add the solve reports to `report`.
        /// A solve that does not converge gives `NoConvergence`.
        #[allow(clippy::too_many_arguments)]
        fn solve(
            &self,
            model: ModelSnapshot,
            jobs: Vec<Job>,
            shells: Vec<FaultShell>,
            report: &mut UpdateReport,
            name: &str,
            control: UpdateControl<'_>,
            counter: &Cell<usize>,
        ) -> Result<ModelSnapshot, ModelError> {
            let factory = self.factory.clone();
            let threads = self.threads;
            let start = Self::begin_solve(control, counter, name)?;
            let (model, mut build) =
                self.run(move || model.build_features(jobs, shells, threads, factory))?;
            if let Some(r) = build.iter().find(|r| !r.converged) {
                return Err(ModelError::NoConvergence {
                    feature: r.name.clone(),
                });
            }
            take_frame_checks(report, &mut build);
            report
                .build_seconds
                .extend(build.iter().map(|r| (r.name.clone(), r.seconds)));
            report.reports.extend(build.into_iter().map(|r| {
                SolveReport {
                    converged: r.converged,
                    iterations: r.iterations,
                    residual: r.residual,
                    max_violation: 0.0,
                    peak_bytes: 0,
                    warnings: r.warnings,
                    dropped: r
                        .excluded
                        .iter()
                        .map(|(c, n)| DroppedCount {
                            constraint: c.clone(),
                            count: *n,
                        })
                        .collect(),
                }
            }));
            Self::end_solve(control, counter, name, start);
            Ok(model)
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

        /// Build the faults, the foliations and the fold kinds that need a build, one after the
        /// other, on a copy of the snapshot. Change `indices` and `fault_indices` to the new
        /// values. The fold maps of the model (`frame_slots`, `folds`) change at once: a failed
        /// update restores them with `undo`.
        #[allow(clippy::too_many_arguments)]
        fn build_native(
            &mut self,
            report: &mut UpdateReport,
            indices: &mut HashMap<String, usize>,
            fault_indices: &mut HashMap<String, usize>,
            blocked: &BTreeSet<String>,
            planes: &AbutPlanes,
            control: UpdateControl<'_>,
            counter: &Cell<usize>,
        ) -> Result<ModelSnapshot, ModelError> {
            let foliations = foliations(&self.definition);
            let mut model = ModelSnapshot::clone(&self.snapshot);
            // The solves read the box of the current recipe.
            let bbox = &self.recipe().model.bounding_box;
            model.bounds = BoundingBox::new(bbox.origin, bbox.maximum)?;
            // A new chain with the faults that stay. This compacts the indices.
            let mut chain = Vec::new();
            fault_indices.clear();
            for name in self.order.iter().filter(|n| self.is_fault(n)) {
                let slot = self.indices.get(name).copied();
                let old = self
                    .fault_indices
                    .get(name)
                    .and_then(|&i| self.snapshot.chain.faults.get(i));
                let field = slot.is_some_and(|i| has_field(&self.snapshot, i));
                // Each fault of the closure must stay too. The loop runs in build order.
                let closure = fault_closure(self.recipe(), &self.fault_list(name))
                    .map_err(|e| name_feature(e, name))?;
                let closed = closure.order.iter().all(|n| fault_indices.contains_key(n));
                if let Some(fault) = old
                    && field
                    && !blocked.contains(name)
                    && !self.stale.contains(name)
                    && closed
                {
                    fault_indices.insert(name.clone(), chain.len());
                    chain.push(fault.clone());
                }
            }
            model.chain.faults = chain;
            link_faults(self.recipe(), indices, fault_indices, &mut model)?;
            // The abut regions of a kept fault hold chain indices of the old chain. The turn of
            // the fault sets them again.
            for slot in &mut model.chain.faults {
                let is_abut = |r: &Region| matches!(r, Region::Abut { .. });
                if slot.regions[0].iter().any(is_abut) {
                    Arc::make_mut(slot).regions[0].retain(|r| !is_abut(r));
                }
            }
            // The boundary values that the cuts of the faults take. A group function that this
            // update builds gives new values before the faults that it cuts are refreshed.
            let mut boundaries = self.boundaries.clone();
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
                if blocked.contains(name) {
                    // `blocked` lists only the foliations. `not_built_events` has the faults.
                    if !is_fault {
                        report.blocked.push(name.clone());
                    }
                    continue;
                }
                let slot = indices.get(name).copied();
                if is_fault {
                    // The frames of the regions of the fault come before its regions.
                    set_region_frames(
                        &self.definition,
                        &self.committed.definition,
                        &mut self.region_frames,
                        name,
                        &model,
                        (indices, fault_indices),
                        &report.built,
                    )
                    .map_err(|e| name_feature(e, name))?;
                    if fault_indices.contains_key(name) {
                        let recipe = self.definition.recipe_with(&boundaries);
                        refresh_faults_framed(
                            &recipe,
                            std::slice::from_ref(name),
                            indices,
                            fault_indices,
                            planes,
                            &self.region_frames,
                            &mut model,
                        )
                        .map_err(|e| name_feature(e, name))?;
                        continue;
                    }
                    let index = model.chain.faults.len();
                    let closure = fault_closure(self.recipe(), &self.fault_list(name))
                        .map_err(|e| name_feature(e, name))?;
                    let recipe = self.definition.recipe_with(&boundaries);
                    refresh_faults_framed(
                        &recipe,
                        &closure.order,
                        indices,
                        fault_indices,
                        planes,
                        &self.region_frames,
                        &mut model,
                    )
                    .map_err(|e| name_feature(e, name))?;
                    let order = self
                        .moving_indices(&closure.order, fault_indices)
                        .map_err(|e| name_feature(e, name))?;
                    let faults = (!order.is_empty()).then_some((&model.chain, order.as_slice()));
                    let (instructions, excluded) =
                        fault_instructions(&self.definition, name, index, faults, fault_indices)
                            .map_err(|e| name_feature(e, name))?;
                    if excluded > 0 {
                        report.excluded_rows.push((name.clone(), excluded));
                    }
                    report.warnings.extend(instructions.warnings);
                    let jobs = Vec::from(instructions.jobs);
                    model = self.solve(
                        model,
                        jobs,
                        vec![instructions.shell],
                        report,
                        name,
                        control,
                        counter,
                    )?;
                    let feature = ModelFeature {
                        name: name.clone(),
                        field: model.chain.faults[index].frame[0].clone(),
                        order,
                        regions: Vec::new(),
                    };
                    let slot = slot.unwrap_or(model.features.len());
                    if slot < model.features.len() {
                        model.features[slot] = Some(Arc::new(feature));
                    } else {
                        model.features.push(Some(Arc::new(feature)));
                    }
                    indices.insert(name.clone(), slot);
                    fault_indices.insert(name.clone(), index);
                    // The cuts and the abuts of the new fault. Its slot feature has the same
                    // regions, for a feature that reads it later in this loop.
                    refresh_faults_framed(
                        &self.definition.recipe_with(&boundaries),
                        std::slice::from_ref(name),
                        indices,
                        fault_indices,
                        planes,
                        &self.region_frames,
                        &mut model,
                    )
                    .map_err(|e| name_feature(e, name))?;
                    let regions = model.chain.faults[index].regions[0].clone();
                    if let Some(Some(feature)) = model.features.get_mut(slot) {
                        Arc::make_mut(feature).regions = regions;
                    }
                } else if let Some(role) = role {
                    // A fold frame or a folded feature. The frame (3 slots) has its own build.
                    let (frame, three) = match &role {
                        FoldRole::Frame => (None, true),
                        FoldRole::Folded { frame, three } => (Some(frame.as_str()), *three),
                    };
                    let known = if three {
                        self.frame_slots.get(name).copied()
                    } else {
                        None
                    };
                    let built = match known {
                        Some(slots) => slots.iter().all(|&i| has_field(&model, i)),
                        None => !three && slot.is_some_and(|i| has_field(&model, i)),
                    };
                    let closure = fault_closure(self.recipe(), &self.fault_list(name))
                        .map_err(|e| name_feature(e, name))?;
                    let list = closure.order;
                    // A fault or a fold frame that this update built makes the feature stale.
                    let moved = list.iter().any(|n| report.built.contains(n))
                        || frame.is_some_and(|f| report.built.iter().any(|n| n == f));
                    if built && !self.stale.contains(name) && !moved {
                        continue;
                    }
                    let next = model.features.len();
                    let slots: [usize; 3] = known.unwrap_or([next, next + 1, next + 2]);
                    let recipe = self.definition.recipe_with(&boundaries);
                    refresh_faults_framed(
                        &recipe,
                        &list,
                        indices,
                        fault_indices,
                        planes,
                        &self.region_frames,
                        &mut model,
                    )
                    .map_err(|e| name_feature(e, name))?;
                    let order: Vec<usize> = list
                        .iter()
                        .filter_map(|n| fault_indices.get(n).copied())
                        .filter(|&i| model.chain.faults[i].displacement != 0.0)
                        .collect();
                    let faults = (!order.is_empty()).then_some((&model.chain, order.as_slice()));
                    let instructions = match frame {
                        None => frame_instructions(&self.definition, name, slots, faults),
                        Some(frame) => {
                            let frame_slots =
                                self.frame_slots.get(frame).copied().ok_or_else(|| {
                                    ModelError::Instructions {
                                        feature: name.clone(),
                                        reason: format!(
                                            "fold frame {frame} is not built; call update"
                                        ),
                                    }
                                })?;
                            let own = if three {
                                slots.to_vec()
                            } else {
                                vec![slot.unwrap_or(next)]
                            };
                            folded_instructions(
                                &self.definition,
                                name,
                                &own,
                                &model,
                                frame_slots,
                                faults,
                                self.threads,
                            )
                        }
                    };
                    let (instructions, excluded) =
                        instructions.map_err(|e| name_feature(e, name))?;
                    if excluded > 0 {
                        report.excluded_rows.push((name.clone(), excluded));
                    }
                    report.warnings.extend(instructions.warnings);
                    model = self.solve(
                        model,
                        instructions.jobs,
                        Vec::new(),
                        report,
                        name,
                        control,
                        counter,
                    )?;
                    if three {
                        self.frame_slots.insert(name.clone(), slots);
                        indices.insert(name.clone(), slots[0]);
                    } else {
                        let slot = slot.unwrap_or(next);
                        indices.insert(name.clone(), slot);
                        self.interface_values(name, slot, &model, &mut boundaries)?;
                    }
                    if let Some(fold) = instructions.fold {
                        self.folds.insert(name.clone(), Arc::new(fold));
                    }
                } else {
                    let built = slot.is_some_and(|i| has_field(&model, i));
                    let closure = fault_closure(self.recipe(), &self.fault_list(name))
                        .map_err(|e| name_feature(e, name))?;
                    let list = closure.order;
                    // A fault that this update built makes its users stale.
                    let moved = list.iter().any(|n| report.built.contains(n));
                    if built && !self.stale.contains(name) && !moved {
                        continue;
                    }
                    let slot = slot.unwrap_or(model.features.len());
                    let recipe = self.definition.recipe_with(&boundaries);
                    refresh_faults_framed(
                        &recipe,
                        &list,
                        indices,
                        fault_indices,
                        planes,
                        &self.region_frames,
                        &mut model,
                    )
                    .map_err(|e| name_feature(e, name))?;
                    for d in &closure.added {
                        if fault_indices
                            .get(d)
                            .is_some_and(|&i| model.chain.faults[i].displacement != 0.0)
                        {
                            report.warnings.push(format!(
                                "feature {name}: the fault {d} displaces a fault of the list and restores the feature too; the list does not name it"
                            ));
                        }
                    }
                    let order: Vec<usize> = list
                        .iter()
                        .filter_map(|n| fault_indices.get(n).copied())
                        .filter(|&i| model.chain.faults[i].displacement != 0.0)
                        .collect();
                    let faults = (!order.is_empty()).then_some((&model.chain, order.as_slice()));
                    let (job, excluded) = make_job(&self.definition, name, slot, faults)
                        .map_err(|e| name_feature(e, name))?;
                    if excluded > 0 {
                        report.excluded_rows.push((name.clone(), excluded));
                    }
                    model =
                        self.solve(model, vec![job], Vec::new(), report, name, control, counter)?;
                    indices.insert(name.clone(), slot);
                    if self.definition.history().domains.contains_key(name) {
                        let values = model.features[slot]
                            .as_ref()
                            .map_or(Cow::Borrowed(&[][..]), |f| f.field.node_values());
                        let crosses =
                            values.iter().any(|&v| v > 0.0) && values.iter().any(|&v| v < 0.0);
                        if !crosses {
                            return Err(ModelError::Instructions {
                                feature: name.clone(),
                                reason: format!(
                                    "the zero surface of the domain fault '{name}' does not cross its support"
                                ),
                            });
                        }
                    } else {
                        self.interface_values(name, slot, &model, &mut boundaries)?;
                    }
                }
                report.built.push(name.clone());
            }
            Ok(model)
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
                        let (sa, sb) = (sample(ia), sample(ib));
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
                                        .map(|c| {
                                            node(i + (c >> 2), j + ((c >> 1) & 1), k + (c & 1))
                                        })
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
        /// `name`, from the raw field in `slot` of `model`. Write them into `boundaries`.
        fn interface_values(
            &self,
            name: &str,
            slot: usize,
            model: &ModelSnapshot,
            boundaries: &mut BoundaryValues,
        ) -> Result<(), ModelError> {
            let Some(Some(feature)) = model.features.get(slot) else {
                return Ok(());
            };
            let groups = self.definition.history().groups.iter();
            for group in groups.filter(|g| g.function == name && g.mode == GroupMode::Interfaces) {
                let field = |points: &[[f64; 3]]| -> Vec<f64> {
                    points.iter().map(|&p| feature.field.value(p)).collect()
                };
                let found = interface_boundaries(&self.definition, &group.name, &field)?;
                boundaries.insert(group.name.clone(), found.iter().map(|b| b.value).collect());
            }
            Ok(())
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
            let index = *self.indices.get(name).ok_or_else(|| not_built(name))?;
            let pts = to_points(points, name)?;
            let model = &self.snapshot;
            let threads = self.threads;
            self.run(|| model.feature_values(index, &pts, threads))
                .map_err(|reason| ModelError::Recipe {
                    path: name.to_string(),
                    reason,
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
                .find(|n| self.is_fault(n) && !self.fault_indices.contains_key(*n))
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
                        let (mut gradients, _) =
                            model.feature_gradients(slot, &pts, scale, threads)?;
                        // A grid gives a zero gradient outside the support, not NaN.
                        let values = model.feature_values(slot, &pts, threads)?;
                        for (g, v) in gradients.iter_mut().zip(values) {
                            if v.is_nan() {
                                *g = [f64::NAN; 3];
                            }
                        }
                        Ok(gradients)
                    })
                    .map_err(|reason| ModelError::Recipe {
                        path: frame.to_string(),
                        reason,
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
                .map_err(|reason| ModelError::Recipe {
                    path: "points".to_string(),
                    reason,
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

    #[cfg(test)]
    mod send_check {
        use super::Model;

        fn _send<T: Send>() {}

        #[test]
        fn model_is_send() {
            _send::<Model>();
        }
    }
}

#[cfg(all(test, feature = "recipe"))]
#[path = "../tests/common/frames.rs"]
mod frames;

#[cfg(all(test, feature = "recipe"))]
mod frame_query_check {
    use super::frames::{Case, Options, P};
    use super::{LoadOptions, Model};
    use loop_interpolation_core::StandardFactory;
    use serde_json::{Value, json};
    use std::sync::Arc;

    fn model(text: &str) -> Model {
        Model::from_recipe_str(
            text,
            true,
            None,
            Arc::new(StandardFactory),
            LoadOptions::default(),
        )
        .expect("model")
    }

    /// The errors of the 2 queries are the errors of the value queries.
    #[test]
    fn errors_are_those_of_the_value_queries() {
        for (case, other) in [(Case::PlanarFault, "x"), (Case::SimilarFold, "fault")] {
            let mut model = model(&case.recipe(&Options::default()));
            let check = |model: &Model, name: &str, coordinate: usize, points: &[f64]| {
                let value = if case.is_fault() {
                    model.evaluate_fault_frame(name, coordinate, points)
                } else {
                    model.evaluate_fold_frame(name, coordinate, points)
                };
                let expected = value.expect_err("an error").to_string();
                for found in [
                    model.evaluate_frame_direction(name, coordinate, points),
                    model.evaluate_frame_gradient(name, coordinate, points),
                ] {
                    assert_eq!(found.expect_err("an error").to_string(), expected);
                }
            };
            check(&model, case.name(), 0, &[0.0; 3]); // not built
            model.update().expect("update");
            check(&model, other, 0, &[0.0; 3]); // unknown name
            check(&model, case.name(), 3, &[0.0; 3]);
            check(&model, case.name(), 0, &[0.0; 2]);
            for coordinate in 0..3 {
                let far = [1e6; 3];
                for found in [
                    model.evaluate_frame_direction(case.name(), coordinate, &far),
                    model.evaluate_frame_gradient(case.name(), coordinate, &far),
                ] {
                    assert!(found.expect("a result")[0].iter().all(|v| v.is_nan()));
                }
            }
        }
    }

    /// The gradient of a cut fault goes through its cutter, and agrees with a finite
    /// difference of the values away from the cutter.
    #[test]
    fn gradient_of_a_cut_fault() {
        let text = Case::PlanarFault.recipe(&Options::default());
        let mut recipe: Value = serde_json::from_str(&text).expect("JSON");
        let mut cutter = recipe["model"]["features"][0].clone();
        cutter["name"] = json!("cutter");
        cutter["settings"]["fault_normal_vector"] = json!([0.0, 0.0, 1.0]);
        cutter["settings"]["fault_slip_vector"] = json!([1.0, 0.0, 0.0]);
        for row in cutter["data_source"]["dataframe"]["data"]
            .as_array_mut()
            .expect("rows")
        {
            let z = row[2].clone();
            row[2] = row[0].clone();
            row[0] = z;
        }
        recipe["model"]["features"][0]["faults"] = json!(["cutter"]);
        recipe["model"]["features"]
            .as_array_mut()
            .expect("features")
            .push(cutter);
        recipe["model"]["history"] = json!([
            {"kind": "fault", "feature": "fault", "acts_on": []},
            {"kind": "fault", "feature": "cutter", "acts_on": []},
        ]);
        let mut model = model(&recipe.to_string());
        model.update().expect("update");
        assert!(
            model
                .snapshot()
                .chain
                .faults
                .iter()
                .any(|f| !f.cutters.is_empty())
        );
        let points: Vec<P> = Case::PlanarFault
            .points(200, 5)
            .into_iter()
            .filter(|p| p[2].abs() > 2.0)
            .collect();
        let gradients = model
            .evaluate_frame_gradient("fault", 0, points.as_flattened())
            .expect("gradients");
        let directions = model
            .evaluate_frame_direction("fault", 1, points.as_flattened())
            .expect("directions");
        let h = 1e-3;
        let mut errors = Vec::new();
        for ((&p, g), t) in points.iter().zip(&gradients).zip(&directions) {
            let fd: P = std::array::from_fn(|k| {
                let shift = |d: f64| {
                    let mut q = p;
                    q[k] += d;
                    model.evaluate_fault_frame("fault", 0, &q).expect("value")[0]
                };
                (shift(h) - shift(-h)) / (2.0 * h)
            });
            let norm = |v: P| v.iter().map(|x| x * x).sum::<f64>().sqrt();
            errors.push(norm(std::array::from_fn(|k| g[k] - fd[k])) / norm(fd));
            let along: f64 = (0..3).map(|k| t[k] * g[k]).sum::<f64>() / norm(*g);
            assert!(along.abs() < 1e-9 && (norm(*t) - 1.0).abs() < 1e-9, "{t:?}");
        }
        errors.sort_by(f64::total_cmp);
        let (median, largest) = (errors[errors.len() / 2], errors[errors.len() - 1]);
        println!("cut fault gradient: median {median}, largest {largest}");
        assert!(median <= 1e-2, "{median}");
    }
}

#[cfg(all(test, feature = "recipe"))]
mod frame_report_tests {
    use super::frames::{Case, Datum, Options};
    use super::{LoadOptions, Model, UpdateReport, frame_warnings};
    use crate::edit::{Edit, SettingsBlock};
    use crate::error::ModelError;
    use crate::frame_check::{DatumCheck, FrameCheck};
    use crate::impact::Effect;
    use crate::mesh::field::SupportField;
    use loop_common_core::transform::RigidTransform;
    use loop_interpolation_core::StandardFactory;
    use serde_json::{Value, json};
    use std::sync::Arc;

    #[test]
    fn no_direction_warns_and_nan_is_null_in_the_json() {
        let check = FrameCheck {
            frame: "f".into(),
            coordinate: 1,
            nodes: 4,
            unconnected: 0,
            closed: 0,
            undefined: 3,
            data_offset: f64::NAN,
            data: vec![DatumCheck {
                row: 0,
                point: [f64::INFINITY, 0.0, 0.0],
                value: f64::NAN,
                path_value: Some(f64::NAN),
                difference: Some(f64::NAN),
                partner: None,
            }],
            flags: Vec::new(),
        };
        assert_eq!(
            frame_warnings(&check, &[0.0, 1.0]),
            [
                "Frame f, coordinate 1: there is no direction at 75.0 % of the nodes. The \
              distance is not reliable there."
            ]
        );
        let report = UpdateReport {
            built: Vec::new(),
            reports: Vec::new(),
            build_seconds: Vec::new(),
            not_built_events: Vec::new(),
            blocked: Vec::new(),
            excluded_rows: Vec::new(),
            warnings: Vec::new(),
            frames: vec![check],
            groups: Vec::new(),
        };
        let text = crate::report_json::update_report(&report).to_string();
        let json: serde_json::Value = serde_json::from_str(&text).expect("valid JSON");
        let frame = &json["frames"][0];
        assert!(frame["data_offset"].is_null());
        for key in ["value", "path_value", "difference"] {
            assert!(frame["data"][0][key].is_null(), "{key}: {frame}");
        }
        assert!(frame["data"][0]["point"][0].is_null());
    }

    /// The similar fold as a fold frame, with a start surface and the box `(origin, rotation)`.
    fn fold_recipe(rotation: Option<([f64; 3], [[f64; 3]; 3])>) -> String {
        let options = Options {
            nelements: 20000.0,
            ..Options::default()
        };
        let mut recipe: Value =
            serde_json::from_str(&Case::SimilarFold.recipe(&options)).expect("JSON");
        recipe["model"]["features"][0]["settings"]["start_surface"] =
            json!({"point": [6.0, 1.0, 0.0], "normal": [1.0, 0.0, 0.0]});
        if let Some((origin, rotation)) = rotation {
            recipe["model"]["bounding_box"]["local_origin"] = json!(origin);
            recipe["model"]["bounding_box"]["local_rotation"] = json!(rotation);
        }
        recipe.to_string()
    }

    fn built(text: &str) -> (Model, UpdateReport) {
        let options = LoadOptions {
            solved_fields: false,
            threads: 1,
        };
        let mut model =
            Model::from_recipe_str(text, true, None, Arc::new(StandardFactory), options)
                .expect("load");
        let report = model.update().expect("update");
        (model, report)
    }

    fn nodes(report: &UpdateReport) -> Vec<usize> {
        report.frames.iter().map(|c| c.nodes).collect()
    }

    #[test]
    fn an_edit_of_the_box_gives_the_nodes_of_a_new_model() {
        let (mut model, before) = built(&fold_recipe(None));
        let mut bbox = model.recipe().model.bounding_box.clone();
        bbox.maximum[0] -= 3.0;
        model.edit(Edit::BoundingBox(bbox.clone())).expect("edit");
        let after = model.update().expect("update");

        let mut recipe: Value = serde_json::from_str(&fold_recipe(None)).expect("JSON");
        recipe["model"]["bounding_box"]["maximum"] = json!(bbox.maximum);
        let (_, new) = built(&recipe.to_string());
        assert_eq!(nodes(&after), nodes(&new));
        assert_ne!(nodes(&after), nodes(&before));
    }

    #[test]
    fn a_rotated_box_counts_the_nodes_of_the_world_box() {
        let (sin, cos) = 30_f64.to_radians().sin_cos();
        let rotation = [[cos, sin, 0.0], [-sin, cos, 0.0], [0.0, 0.0, 1.0]];
        let (origin, maximum) = Case::SimilarFold.bounds();
        RigidTransform::new(origin, rotation).expect("a rotation");
        let (model, report) = built(&fold_recipe(Some((origin, rotation))));
        let Some(SupportField::Grid(f0)) = model.snapshot().features[0].as_ref().map(|f| &f.field)
        else {
            panic!("no grid field");
        };
        let cell: f64 = f0.grid.step_vector.iter().product();
        let volume: f64 = (0..3).map(|a| maximum[a] - origin[a]).product();
        let want = volume / cell;
        for check in &report.frames {
            let n = check.nodes as f64;
            assert!((n / want - 1.0).abs() < 0.3, "{n} {want}");
            assert!(check.nodes < f0.grid.n_nodes());
            assert_eq!(check.flags.len(), check.nodes);
        }
        assert_eq!(report.frames.len(), 2);
    }

    /// Each datum of the check of coordinate 1 is one of `values`.
    fn assert_input_data(report: &UpdateReport, values: &[Datum]) {
        let check = &report.frames[0];
        assert_eq!((check.coordinate, check.data.len()), (1, values.len()));
        for d in &check.data {
            let found = values.iter().any(|v| {
                (0..3).all(|a| (d.point[a] - v.point[a]).abs() < 1e-9)
                    && (d.value - v.value).abs() < 1e-9
            });
            assert!(found, "not an input datum: {:?} {}", d.point, d.value);
            if let (Some(path), Some(difference)) = (d.path_value, d.difference) {
                assert!((difference - (d.value - path)).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn data_of_a_rotated_box_with_an_offset_are_the_input_data() {
        let mut values = Case::SimilarFold.values(6, 1);
        for v in &mut values {
            v.value += 5.0;
        }
        let options = Options {
            values: &values,
            ..Options::default()
        };
        let mut recipe: Value =
            serde_json::from_str(&Case::SimilarFold.recipe(&options)).expect("JSON");
        let (sin, cos) = 30_f64.to_radians().sin_cos();
        let bbox = &mut recipe["model"]["bounding_box"];
        bbox["local_origin"] = json!([1.0, -2.0, 0.5]);
        bbox["local_rotation"] = json!([[cos, sin, 0.0], [-sin, cos, 0.0], [0.0, 0.0, 1.0]]);
        let (_, report) = built(&recipe.to_string());
        assert!(report.frames[0].data_offset.abs() > 1.0);
        assert_input_data(&report, &values);
    }

    #[test]
    fn data_of_a_cut_fault_are_the_input_data() {
        let values = Case::PlanarFault.values(12, 1);
        let options = Options {
            values: &values,
            ..Options::default()
        };
        let mut recipe: Value =
            serde_json::from_str(&Case::PlanarFault.recipe(&options)).expect("JSON");
        // A younger fault on the plane z = 0 with the slip y displaces the data above it.
        let mut young: Value =
            serde_json::from_str(&Case::PlanarFault.recipe(&Options::default())).expect("JSON");
        let mut young = young["model"]["features"][0].take();
        young["name"] = json!("young");
        young["settings"]["fault_normal_vector"] = json!([0.0, 0.0, 1.0]);
        young["settings"]["fault_slip_vector"] = json!([0.0, 1.0, 0.0]);
        for row in young["data_source"]["dataframe"]["data"]
            .as_array_mut()
            .expect("rows")
        {
            // The points (0, y, a) of the plane x = 0 go to (a, y, 0).
            row[0] = row[2].clone();
            row[2] = json!(0.0);
        }
        let model = &mut recipe["model"];
        model["features"][0]["faults"] = json!(["young"]);
        model["features"]
            .as_array_mut()
            .expect("features")
            .push(young);
        model["history"] = json!([
            {"kind": "fault", "feature": "fault", "acts_on": []},
            {"kind": "fault", "feature": "young", "acts_on": []},
        ]);
        let (model, report) = built(&recipe.to_string());
        let chain = &model.snapshot().chain;
        assert!(chain.faults.iter().any(|f| !f.cutters.is_empty()));
        let cut = report.frames.iter().position(|c| c.frame == "fault");
        let mut report = report.clone();
        report
            .frames
            .drain(..cut.expect("the check of the cut fault"));
        assert_input_data(&report, &values);
    }

    /// Save the model and load it again. `name` gives the folder.
    fn saved_and_loaded(model: &Model, name: &str) -> Model {
        let dir = std::env::temp_dir().join(format!("{name}_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("folder");
        let path = dir.join("m.json");
        model.save_with_fields(&path).expect("save");
        let loaded = Model::from_recipe_file(&path, Arc::new(StandardFactory), Default::default())
            .expect("load");
        std::fs::remove_dir_all(&dir).expect("remove");
        loaded
    }

    #[test]
    fn a_rotated_and_moved_box_loads_with_equal_directions() {
        let (sin, cos) = 30_f64.to_radians().sin_cos();
        let rotation = [[cos, sin, 0.0], [-sin, cos, 0.0], [0.0, 0.0, 1.0]];
        for case in [Case::SimilarFold, Case::PlanarFault] {
            let mut recipe: Value =
                serde_json::from_str(&case.recipe(&Options::default())).expect("JSON");
            let bbox = &mut recipe["model"]["bounding_box"];
            bbox["local_origin"] = json!([1.0, -2.0, 0.5]);
            bbox["local_rotation"] = json!(rotation);
            let (model, _) = built(&recipe.to_string());
            let loaded = saved_and_loaded(&model, case.name());
            assert_eq!(loaded.stale(), Vec::<String>::new());
            let direction = |m: &Model| {
                let s = m.snapshot();
                let fault = s.chain.faults.first().and_then(|f| f.direction);
                fault.or_else(|| s.frame_directions.values().next().copied())
            };
            let want = direction(&model).expect("a direction");
            assert_eq!(
                direction(&loaded),
                Some(want),
                "{case:?}: heading and gradient"
            );
            let points: Vec<f64> = case.points(50, 3).into_iter().flatten().collect();
            for k in 1..3 {
                let of = |m: &Model| {
                    let d = m.evaluate_frame_direction(case.name(), k, &points);
                    d.expect("directions")
                };
                let (a, b) = (of(&model), of(&loaded));
                assert!(a.iter().any(|v| v[0].is_finite()));
                for (a, b) in a.iter().flatten().zip(b.iter().flatten()) {
                    assert!(
                        (a - b).abs() <= 1e-12 || (a.is_nan() && b.is_nan()),
                        "{a} {b}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_folded_fold_frame_loads_with_equal_directions() {
        let case = Case::SimilarFold;
        let mut recipe: Value =
            serde_json::from_str(&case.recipe(&Options::default())).expect("JSON");
        let rows: Vec<Value> = case
            .points(60, 7)
            .iter()
            .map(|&p| {
                let n = case.grad_f0(p);
                json!([p[0], p[1], p[2], case.f0(p), n[0], n[1], n[2]])
            })
            .collect();
        let features = recipe["model"]["features"].as_array_mut();
        features.expect("features").push(json!({
            "name": "s0",
            "kind": "folded_fold_frame",
            "fold_frame": case.name(),
            "settings": {"interpolatortype": "FDI", "nelements": 500, "fold_axis": [0, 1, 0],
                "limb_wl": 7.0, "limb_calculate_wavelength": false},
            "data_source": {"kind": "inline", "dataframe": {
                "columns": ["X", "Y", "Z", "val", "vx", "vy", "vz"],
                "data": rows,
            }},
        }));
        let (model, _) = built(&recipe.to_string());
        let loaded = saved_and_loaded(&model, "folded_frame");
        assert_eq!(loaded.stale(), Vec::<String>::new());
        assert_eq!(loaded.snapshot().frame_directions.len(), 2);
        let points: Vec<f64> = case.points(50, 3).into_iter().flatten().collect();
        for k in 1..3 {
            let of = |m: &Model| {
                let d = m.evaluate_frame_direction("s0", k, &points);
                d.expect("directions")
            };
            let (a, b) = (of(&model), of(&loaded));
            assert!(a.iter().any(|v| v[0].is_finite()));
            for (a, b) in a.iter().flatten().zip(b.iter().flatten()) {
                assert!(
                    (a - b).abs() <= 1e-12 || (a.is_nan() && b.is_nan()),
                    "{a} {b}"
                );
            }
        }
    }

    #[test]
    fn a_removed_fold_frame_has_no_direction() {
        let (mut model, _) = built(&fold_recipe(None));
        assert_eq!(model.snapshot().frame_directions.len(), 1);
        let name = Case::SimilarFold.name().to_string();
        model.edit(Edit::RemoveFeature { name }).expect("edit");
        model.update().expect("update");
        assert!(model.snapshot().frame_directions.is_empty());
    }

    /// The similar fold as the fold frame "frame". Its data are f0 = z only, so the heading
    /// comes from the `fold_axis` of the first user.
    fn frame_without_axis_data() -> Value {
        let case = Case::SimilarFold;
        let mut recipe: Value =
            serde_json::from_str(&case.recipe(&Options::default())).expect("JSON");
        let rows: Vec<Value> = case
            .points(100, 100)
            .iter()
            .map(|p| json!([p[0], p[1], p[2], p[2], 0.0, 0.0, 1.0, "gradient", 0]))
            .collect();
        let frame = &mut recipe["model"]["features"][0];
        frame["data_source"]["dataframe"]["data"] = json!(rows);
        frame["settings"]["nelements"] = json!(500);
        recipe
    }

    /// A folded foliation "s0" that uses the frame "frame".
    fn user(axis: [f64; 3]) -> Value {
        let rows: Vec<Value> = Case::SimilarFold
            .points(40, 7)
            .iter()
            .map(|p| json!([p[0], p[1], p[2], p[2], 0.0, 0.0, 1.0]))
            .collect();
        json!({"name": "s0", "kind": "folded_foliation", "fold_frame": "frame",
            "settings": {"interpolatortype": "FDI", "nelements": 500, "fold_axis": axis,
                "limb_wl": 7.0, "limb_calculate_wavelength": false},
            "data_source": {"kind": "inline", "dataframe": {
                "columns": ["X", "Y", "Z", "val", "vx", "vy", "vz"], "data": rows}}})
    }

    fn with_user(mut recipe: Value, axis: [f64; 3]) -> Value {
        let features = recipe["model"]["features"].as_array_mut();
        features.expect("features").push(user(axis));
        recipe
    }

    fn loaded_text(recipe: &Value) -> Model {
        let options = LoadOptions::default();
        let text = recipe.to_string();
        Model::from_recipe_str(&text, true, None, Arc::new(StandardFactory), options).expect("load")
    }

    fn set_axis(axis: [f64; 3]) -> Edit {
        Edit::Setting {
            feature: "s0".into(),
            block: SettingsBlock::Main,
            key: "fold_axis".into(),
            value: Some(json!(axis)),
        }
    }

    fn add_user(axis: [f64; 3]) -> Edit {
        Edit::AddFeature {
            entry: Box::new(serde_json::from_value(user(axis)).expect("a feature")),
            data: None,
        }
    }

    fn remove_user() -> Edit {
        Edit::RemoveFeature { name: "s0".into() }
    }

    /// The effect of `edit` on the frame "frame" of `recipe`.
    fn frame_effect(recipe: &Value, edit: Edit) -> Option<Effect> {
        let impact = loaded_text(recipe).edit(edit).expect("edit");
        let mut features = impact.features.into_iter();
        features.find(|(n, _)| n == "frame").map(|(_, e)| e)
    }

    #[test]
    fn an_edit_of_the_fold_axis_gives_the_directions_of_a_new_model() {
        let recipe = |axis| with_user(frame_without_axis_data(), axis).to_string();
        let (mut model, _) = built(&recipe([1.0, 0.0, 0.0]));
        model.edit(set_axis([0.0, 1.0, 0.0])).expect("edit");
        let path = std::env::temp_dir().join("frame_axis_pending.json");
        assert!(matches!(
            model.save_with_fields(&path),
            Err(ModelError::PendingEdits)
        ));
        model.update().expect("update");
        let (new, _) = built(&recipe([0.0, 1.0, 0.0]));
        let of = |m: &Model| {
            let d = m.evaluate_frame_direction("frame", 1, &[6.0, 1.0, 0.0]);
            d.expect("directions")
        };
        assert_eq!(of(&model), of(&new));
    }

    #[test]
    fn a_new_heading_makes_the_frame_stale() {
        let alone = frame_without_axis_data();
        let used = with_user(alone.clone(), [1.0, 0.0, 0.0]);
        let new = Some(Effect::NewSolve);
        assert_eq!(frame_effect(&used, set_axis([0.0, 1.0, 0.0])), new);
        assert_eq!(frame_effect(&alone, add_user([1.0, 0.0, 0.0])), new);
        assert_eq!(frame_effect(&used, remove_user()), new);
        // The same direction is the same heading.
        assert_eq!(frame_effect(&used, set_axis([2.0, 0.0, 0.0])), None);
    }

    #[test]
    fn a_fold_axis_does_not_change_a_frame_with_axis_data_or_the_old_model() {
        let data: Value =
            serde_json::from_str(&Case::SimilarFold.recipe(&Options::default())).expect("JSON");
        let mut old = frame_without_axis_data();
        old["model"]["frame_model"] = json!("scalar");
        for alone in [data, old] {
            let used = with_user(alone.clone(), [1.0, 0.0, 0.0]);
            assert_eq!(frame_effect(&used, set_axis([0.0, 1.0, 0.0])), None);
            assert_eq!(frame_effect(&alone, add_user([1.0, 0.0, 0.0])), None);
            assert_eq!(frame_effect(&used, remove_user()), None);
        }
    }

    #[test]
    fn inequality_rows_get_the_offset_of_the_value_rows() {
        let case = Case::SimilarFold;
        let recipe = |origin: f64| {
            let mut recipe = frame_without_axis_data();
            let table = &mut recipe["model"]["features"][0]["data_source"]["dataframe"];
            table["columns"] = json!([
                "X",
                "Y",
                "Z",
                "val",
                "vx",
                "vy",
                "vz",
                "vector_type",
                "coord",
                "l",
                "u"
            ]);
            let rows = table["data"].as_array_mut().expect("rows");
            for row in rows.iter_mut() {
                let row = row.as_array_mut().expect("row");
                row.extend([Value::Null, Value::Null]);
            }
            rows.push(json!([3, 1, 0, null, 1, 0, 0, "normal", 1, null, null]));
            for p in case.points(12, 1) {
                let v = p[0] - 6.0 + origin;
                rows.push(json!([
                    p[0], p[1], p[2], v, null, null, null, null, 1, null, null
                ]));
            }
            for p in case.points(6, 2) {
                let v = p[0] - 6.0 + origin;
                let (l, u) = (v - 0.5, v + 0.5);
                rows.push(json!([
                    p[0], p[1], p[2], null, null, null, null, null, 1, l, u
                ]));
            }
            recipe.to_string()
        };
        let points: Vec<f64> = case.points(100, 3).into_iter().flatten().collect();
        let of = |origin| {
            let (model, _) = built(&recipe(origin));
            let v = model.evaluate_fold_frame("frame", 1, &points);
            v.expect("values")
        };
        let worst = of(0.0)
            .iter()
            .zip(of(100.0))
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f64::max);
        assert!(worst < 1e-6, "{worst}");
    }
}
