//! The `Model`: its recipe, its state and its requests.

mod evaluate;
mod instructions;
mod surfaces;
mod update;

use super::{FeatureCallback, JobSource, LoadOptions, UpdateReport, take_frame_checks};
use crate::data::PreparedData;
use crate::definition::{BoundaryValues, Definition};
use crate::edit::Edit;
use crate::error::ModelError;
use crate::extents::{
    AbutPlanes, Extent, RegionFrames, abut_planes, abut_warnings, apply_extents_framed, extents_of,
    link_faults, refresh_faults_framed,
};
use crate::fault::{Region, Side};
use crate::fields_file::{
    FieldGrid, FieldSupport, SolvedField, SolvedFields, load_solved_fields_bytes,
    solved_fields_bytes, write_solved_fields_full,
};
use crate::groups::snapshot_groups;
use crate::history::closure::{FaultClosure, fault_closure};
use crate::history::resolve::write_ids;
use crate::history::{GroupMode, History, HistoryEvent, HistoryRecipe, parse_history};
use crate::impact::{Effect, Impact};
use crate::instructions::{
    FaultInstructions, FoldInstructions, abut_block_reasons, blocked_features, buildable_scalar,
    fault_instructions, folded_instructions, frame_instructions, group_seeds, make_job,
    method_class, region_block_reasons,
};
use crate::load::{empty_model, model_from_fields, recipe_digest, saved_fold};
use crate::mesh::field::{FieldEval, SupportField};
use crate::mesh::search::Search;
use crate::model::build::{FaultShell, Job, NativeBuildError, Target};
use crate::model::fold::FoldReport;
use crate::model::{Feature as ModelFeature, ModelSnapshot};
use crate::observations::{BoundaryReport, GroupReport, group_rows, interface_boundaries};
use crate::progress::{ProgressEvent, Stage, UpdateControl};
use crate::recipe::{Feature, Recipe, RegionKind};
use crate::region_frame::region_frame;
use crate::relations::EventKind;
use crate::timer::Timer;
use loop_common_core::bbox::BoundingBox;
use loop_common_core::error::CoreError;
use loop_common_core::factory::MethodFactory;
use loop_common_core::mesh::{NO_NEIGHBOUR, Order, TetraSupport};
use loop_common_core::report::SolveReport;
use std::borrow::Cow;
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

/// What a build makes beside the snapshot: the places of the features in the snapshot, and the
/// values that later builds take. An update changes a copy and puts it in the model at its end.
#[derive(Clone, Default)]
struct BuildState {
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
    /// The boundary values of the groups. The cut entries of the recipe take them.
    boundaries: BoundaryValues,
}

/// The state of the last successful update. At load, the loaded state. A failed update goes
/// back to it.
struct Committed {
    definition: Definition,
    /// The names of the recipe features, in build order.
    order: Vec<String>,
    /// `mark_changed` and `add_external_feature` also write here, so an undo keeps them.
    revisions: HashMap<String, u64>,
    state: BuildState,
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
    /// The state of the present snapshot.
    state: BuildState,
    /// The state of the last successful update.
    committed: Committed,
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
            EventKind::Unconformity => built.contains(&event.name) || faults.contains(&event.name),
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
        let mut engine = Model::from_recipe_str(&text, json, path.parent(), factory, opts.clone())?;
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
        self.state = BuildState {
            boundaries: groups
                .map(|g| (g.name.clone(), g.boundaries.clone()))
                .collect(),
            indices: loaded.indices,
            fault_indices: loaded.fault_indices,
            frame_slots: loaded.frame_slots,
            folds: loaded.folds,
            region_frames: loaded.region_frames,
        };
        self.committed.state = self.state.clone();
        self.snapshot = Arc::new(loaded.model);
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
                revisions: revisions.clone(),
                state: BuildState::default(),
            },
            state: BuildState::default(),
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
            self.state.indices.remove(name);
            self.state.frame_slots.remove(name);
            self.state.folds.remove(name);
            self.revisions.remove(name);
        }
        for name in &order {
            self.revisions.entry(name.clone()).or_insert(0);
        }
        self.needs = recipe_needs(next.recipe());
        self.needs.extend(self.externals.iter().cloned());
        order.extend(self.externals.iter().map(|(n, _)| n.clone()));
        self.order = order;
        let mut changed: HashSet<&str> = impact.features.iter().map(|(n, _)| n.as_str()).collect();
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
            let slot = self.state.indices.get(name);
            let feature = slot
                .and_then(|&i| self.snapshot.features.get(i))
                .and_then(Option::as_ref)
                .ok_or_else(|| not_built(name))?;
            out.push(solved_field(name, &feature.field)?);
        }
        // A fault is saved as its 3 frame fields. Its slot in `features` is not saved.
        for name in self.order.iter().filter(|n| faults.contains(*n)) {
            let fault = self
                .state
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
            let slots = self
                .state
                .frame_slots
                .get(name)
                .ok_or_else(|| not_built(name))?;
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
            let Some(report) = self.state.folds.get(name) else {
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
            regions: self.state.region_frames.clone(),
            frames: headings,
        })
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
        features
            .any(|f| f.name() == name && matches!(f, Feature::Fault(x) if x.displacement == 0.0))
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
        self.state
            .folds
            .get(feature)
            .filter(|_| !self.stale.contains(feature))
            .map(|report| report.as_ref().clone())
            .ok_or_else(|| ModelError::Instructions {
                feature: feature.to_string(),
                reason: format!("the fold of {feature} is not built; call update"),
            })
    }

    /// Return the role of `feature` in the folds of the recipe. A name that the recipe
    /// does not have gives `UnknownFeature`. A foliation with a `frame` block gives
    /// `Blocked`. Another feature gives `UnsupportedEvents`.
    fn fold_role(&self, feature: &str) -> Result<FoldRole, ModelError> {
        let mut features = self.recipe().model.features.iter().flatten();
        let entry =
            features
                .find(|f| f.name() == feature)
                .ok_or_else(|| ModelError::UnknownFeature {
                    name: feature.to_string(),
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
        let recipe = self.definition.recipe_with(&self.state.boundaries);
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
