//! The build instructions that the `Model` makes from a recipe.

mod fault;
mod fold;
mod frame;
mod profile;
mod rows;
mod settings;
mod support;

use crate::definition::Definition;
use crate::error::ModelError;
use crate::fault::FaultChain;
use crate::history::{GroupMode, HistoryEvent};
use crate::model::build::{FeatureShell, IntrusionJob, Job, MeshWeights, Target};
use crate::observations::{MethodClass, intrusion_rows};
use crate::recipe::{
    Feature, FoldBlock, FoliationEntry, InterpolatorType, Recipe, RegionKind, ScalarSettings,
};
pub use fault::{FaultGeometry, FaultInstructions};
pub(crate) use fault::{fault_geometry, fault_instructions};
pub use fold::FoldInstructions;
pub(crate) use fold::{folded_instructions, frame_instructions};
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::transform::RigidTransform;
pub(crate) use profile::profile_of;
use rows::{data_tables, grid_inputs, mesh_inputs};
use settings::{CheckedSettings, SharedSettings, check_shared, solve_settings};
use std::collections::BTreeSet;
use support::{base_support_geometry, mesh_job, support_geometry};

/// The screening weight of an intrusion that has no `screening` key.
/// The value comes from the scan in `specs/032-native-intrusions/measurements.md` (T013).
const INTRUSION_SCREENING: f64 = 0.05;
/// The weights of the directional regularisation of an intrusion that has no `anisotropy` key:
/// across the host layering, along the strike and along the width.
/// The values come from the scan in `specs/032-native-intrusions/measurements.md` (T013).
const INTRUSION_ANISOTROPY: [f64; 3] = [0.1, 1.0, 1.0];

/// The settings of a foliation that has no `settings` key.
const NO_SETTINGS: ScalarSettings = ScalarSettings {
    buffer: None,
    cgw: None,
    cpw: None,
    gpw: None,
    interpolatortype: None,
    ipw: None,
    nelements: None,
    npw: None,
    position_tolerance: None,
    regularisation: None,
    solver: None,
    solver_kwargs: None,
    tol: None,
    tpw: None,
};

/// Return the class of the method of a group function. A feature with no type uses FDI. A
/// folded feature (a folded foliation, a folded fold frame or a foliation with a `fold`
/// block) always builds on a mesh (OP2), whatever its type.
pub(crate) fn method_class(recipe: &Recipe, function: &str) -> MethodClass {
    let mut features = recipe.model.features.iter().flatten();
    let method = match features.find(|f| f.name() == function) {
        Some(Feature::Foliation(e)) if e.fold.is_some() => return MethodClass::Mesh,
        Some(Feature::FoldedFoliation(_) | Feature::FoldedFoldFrame(_)) => {
            return MethodClass::Mesh;
        }
        Some(Feature::Foliation(e)) => e.settings.as_ref().and_then(|s| s.interpolatortype),
        _ => None,
    };
    match method {
        None | Some(InterpolatorType::FDI) => MethodClass::Grid,
        Some(_) => MethodClass::Mesh,
    }
}

/// Return the functions of the groups that the model cannot build, as seeds for
/// `blocked_features`.
///
/// A group is blocked if the history gives a reason (`HistoryGroup::blocked`), or if it is
/// a group in interfaces mode with a mesh method (the mesh method needs values).
pub(crate) fn group_seeds(def: &Definition) -> BTreeSet<String> {
    def.history()
        .groups
        .iter()
        .filter(|g| {
            let mesh = method_class(def.recipe(), &g.function) == MethodClass::Mesh;
            g.blocked.is_some() || (g.mode == GroupMode::Interfaces && mesh)
        })
        .map(|g| g.function.clone())
        .collect()
}

/// Return the reasons why a fault is blocked by an abutted fault, in recipe order.
///
/// For each fault in `blocked` and each `abuts` entry of it whose fault is in `blocked`, the
/// result has one text.
pub(crate) fn abut_block_reasons(recipe: &Recipe, blocked: &BTreeSet<String>) -> Vec<String> {
    let mut reasons = Vec::new();
    for feature in recipe.model.features.iter().flatten() {
        let Feature::Fault(e) = feature else { continue };
        if !blocked.contains(feature.name()) {
            continue;
        }
        for a in e
            .abuts
            .iter()
            .flatten()
            .filter(|a| blocked.contains(&a.fault))
        {
            reasons.push(format!(
                "fault {} is blocked: it abuts the fault {}, which is blocked",
                feature.name(),
                a.fault
            ));
        }
    }
    reasons
}

/// Return true if the fault `feature` has `splays`, or another fault of the recipe names it in
/// its `splays`.
fn splay_link(recipe: &Recipe, feature: &Feature) -> bool {
    let Feature::Fault(own) = feature else {
        return false;
    };
    own.splays.as_ref().is_some_and(|s| !s.is_empty())
        || recipe.model.features.iter().flatten().any(
            |f| matches!(f, Feature::Fault(e) if e.splays.iter().flatten().any(|n| *n == own.name)),
        )
}

/// Return the reason why the source of the entry `index` of the `regions` of `holder` cannot
/// be used, if any. The source of an `everywhere` entry is not used.
fn source_reason(recipe: &Recipe, holder: &Feature, index: usize) -> Option<String> {
    let entry = holder.cuts_and_regions().1.get(index)?;
    if entry.kind == RegionKind::Everywhere {
        return None;
    }
    // The load of the recipe gives an error for a sign entry with no source feature.
    let source = entry.feature.as_deref()?;
    let found = recipe
        .model
        .features
        .iter()
        .flatten()
        .find(|f| f.name() == source);
    match found {
        None => Some(format!("the source {source} is not declared")),
        Some(Feature::FoldFrame(_) | Feature::FoldedFoldFrame(_)) => {
            Some(format!("the source {source} is a fold frame"))
        }
        Some(_) => None,
    }
}

/// Return the reasons why a feature is blocked by one of its `regions` entries, in recipe
/// order.
///
/// Each text names the feature, the word "region" and the entry index. The reasons are: a
/// region on a fold frame, a folded foliation or a folded fold frame; a region on a fault that
/// has `splays` or that a `splays` list names; a source that is a fold frame, a folded fold
/// frame, not declared or blocked.
pub(crate) fn region_block_reasons(recipe: &Recipe) -> Vec<String> {
    let blocked = blocked_features(recipe, &BTreeSet::new());
    let mut reasons = Vec::new();
    for feature in recipe.model.features.iter().flatten() {
        let name = feature.name();
        let regions = feature.cuts_and_regions().1;
        let own = match feature {
            Feature::FoldFrame(_) | Feature::FoldedFoliation(_) | Feature::FoldedFoldFrame(_) => {
                Some("a fold kind has no region")
            }
            Feature::Fault(_) if !regions.is_empty() && splay_link(recipe, feature) => {
                Some("a fault with splays has no region")
            }
            _ => None,
        };
        for (i, entry) in regions.iter().enumerate() {
            let reason = own.map(str::to_string).or_else(|| {
                source_reason(recipe, feature, i).or_else(|| {
                    let source = entry.feature.as_deref()?;
                    let sign = entry.kind != RegionKind::Everywhere;
                    (sign && blocked.contains(source))
                        .then(|| format!("the source {source} is blocked"))
                })
            });
            if let Some(reason) = reason {
                reasons.push(format!(
                    "feature {name} is blocked: region entry {i}: {reason}"
                ));
            }
        }
    }
    reasons
}

/// Return the names of the blocked features. The model cannot build them.
///
/// A fault is blocked if it has a cut whose source is not a foliation, or a `regions`
/// entry together with `splays` (its own, or the `splays` of another fault that names it).
/// A `faults` list is not a reason by itself. A fault is also blocked if a fault of its
/// `faults` list, a fault that its `abuts` names, or a main fault of its `splays` is blocked.
/// An `abuts` entry is not a reason by itself.
/// A domain fault is blocked for a name in `faults` that is not a fault.
///
/// A foliation is blocked if it has a `frame` block, a name in `faults` that is not a
/// fault, or a cut whose source is not a foliation. A `fold` block is not a reason. A
/// fold frame, a folded foliation and a folded fold frame are blocked for a region, a name
/// in `faults` that is not a fault, or a cut whose source is not a foliation. A cut, or the
/// base of an unconformity, is not a reason by itself. A fault that is a cut source is not
/// blocked for that reason: only the cutter is blocked.
///
/// A `regions` entry is not a reason by itself on a foliation, a domain fault or a fault.
/// Such a feature is blocked if the source of an entry is a fold frame, a folded fold frame,
/// not declared, or blocked (see `region_block_reasons`).
///
/// A cut source can be a foliation, a folded foliation or a foliation with a `fold` block.
/// It cannot be a fold frame or a folded fold frame.
///
/// Each kind is also blocked if a fault of its list, the source of one of
/// its cuts or regions, its fold frame, or the host of an intrusion is blocked. An
/// intrusion has no other reason to be blocked.
///
/// The recipe load rejects a fault with a cut whose source depends on that fault as a cycle
/// (plan OP7), so that case needs no rule here.
///
/// The `seeds` are names that are blocked for another reason, for example the function of a
/// blocked group. They are in the result, and the propagation to the features that they
/// cut or move starts from them too.
pub(crate) fn blocked_features(recipe: &Recipe, seeds: &BTreeSet<String>) -> BTreeSet<String> {
    let features = || recipe.model.features.iter().flatten();
    let of_kind = |faults: bool| -> BTreeSet<&str> {
        features()
            .filter(|f| matches!(f, Feature::Fault(_)) == faults)
            .filter(|f| {
                faults
                    || matches!(
                        f,
                        Feature::Foliation(_)
                            | Feature::FoldedFoliation(_)
                            | Feature::DomainFault(_)
                            | Feature::Intrusion(_)
                    )
            })
            .map(Feature::name)
            .collect()
    };
    let (faults, foliations) = (of_kind(true), of_kind(false));
    let mut blocked: BTreeSet<String> = BTreeSet::new();
    for feature in features() {
        let (cuts, regions) = feature.cuts_and_regions();
        let fault_list = feature.faults_and_frame().0;
        let bad_faults = || fault_list.iter().any(|n| !faults.contains(n.as_str()));
        let bad_source = || {
            regions
                .iter()
                .enumerate()
                .any(|(i, _)| source_reason(recipe, feature, i).is_some())
        };
        let own = match feature {
            Feature::Foliation(e) => e.frame.is_some() || bad_faults() || bad_source(),
            Feature::FoldFrame(_) | Feature::FoldedFoliation(_) | Feature::FoldedFoldFrame(_) => {
                !regions.is_empty() || bad_faults()
            }
            Feature::Fault(_) => {
                (!regions.is_empty() && splay_link(recipe, feature)) || bad_source()
            }
            Feature::DomainFault(_) => bad_faults() || bad_source(),
            // The host of an intrusion and its faults give the blocks of the loop below.
            Feature::Intrusion(_) => false,
        };
        let bad_cut = cuts
            .iter()
            .any(|c| !foliations.contains(c.feature.as_str()));
        if own || bad_cut {
            blocked.insert(feature.name().to_string());
        }
    }
    blocked.extend(seeds.iter().cloned());
    loop {
        let more: Vec<String> = features()
            .filter(|f| !blocked.contains(f.name()))
            .filter(|f| {
                let (cuts, regions) = f.cuts_and_regions();
                let (list, frame) = f.faults_and_frame();
                let abuts_blocked = match f {
                    Feature::Fault(e) => {
                        e.abuts.iter().flatten().any(|a| blocked.contains(&a.fault))
                            || e.splays.iter().flatten().any(|n| blocked.contains(n))
                    }
                    _ => false,
                };
                cuts.iter().any(|c| blocked.contains(&c.feature))
                    || regions
                        .iter()
                        .filter_map(|r| r.feature.as_ref())
                        .any(|n| blocked.contains(n))
                    || list.iter().any(|n| blocked.contains(n))
                    || frame.is_some_and(|n| blocked.contains(n))
                    || matches!(f, Feature::Intrusion(e) if blocked.contains(&e.host))
                    || abuts_blocked
            })
            .map(|f| f.name().to_string())
            .collect();
        if more.is_empty() {
            return blocked;
        }
        blocked.extend(more);
    }
}

/// The scalar settings and the fold block of a foliation or a domain fault that the model can
/// build.
pub(crate) struct ScalarView<'a> {
    /// The name of the feature.
    pub name: &'a str,
    /// The `settings` key.
    pub settings: Option<&'a ScalarSettings>,
    /// The `fold` key. A domain fault has none.
    pub fold: Option<&'a FoldBlock>,
    /// True if the support has the domain growth (a foliation). Python builds a domain fault
    /// with no `domain` build argument, so its support is the base grid only.
    pub domain: bool,
}

/// Return the view of a foliation or a domain fault that the model can build.
///
/// A blocked domain fault gives `Blocked`. A foliation gives the errors of
/// `buildable_foliation`. Any other kind gives `UnsupportedEvents`.
pub(crate) fn buildable_scalar<'a>(
    def: &'a Definition,
    feature: &str,
) -> Result<ScalarView<'a>, ModelError> {
    let found = def
        .recipe()
        .model
        .features
        .iter()
        .flatten()
        .find(|f| f.name() == feature);
    if let Some(Feature::DomainFault(entry)) = found {
        if blocked_features(def.recipe(), &group_seeds(def)).contains(feature) {
            return Err(ModelError::Blocked {
                features: vec![feature.to_string()],
            });
        }
        return Ok(ScalarView {
            name: &entry.name,
            settings: entry.settings.as_ref(),
            fold: None,
            domain: false,
        });
    }
    if let Some(Feature::Intrusion(entry)) = found {
        if blocked_features(def.recipe(), &group_seeds(def)).contains(feature) {
            return Err(ModelError::Blocked {
                features: vec![feature.to_string()],
            });
        }
        return Ok(ScalarView {
            name: &entry.name,
            settings: entry.settings.as_ref(),
            fold: None,
            domain: true,
        });
    }
    let entry = buildable_foliation(def, feature)?;
    Ok(ScalarView {
        name: &entry.name,
        settings: entry.settings.as_ref(),
        fold: entry.fold.as_ref(),
        domain: true,
    })
}

/// Return the entry of a foliation that the model can build.
///
/// A name that the recipe does not have gives `UnknownFeature`. A feature that is not a
/// foliation gives `UnsupportedEvents`, but a blocked fold kind gives `Blocked`. A blocked foliation, also the function of a blocked
/// group, gives `Blocked`.
pub(crate) fn buildable_foliation<'a>(
    def: &'a Definition,
    feature: &str,
) -> Result<&'a FoliationEntry, ModelError> {
    let entry = def
        .recipe()
        .model
        .features
        .iter()
        .flatten()
        .find(|f| f.name() == feature)
        .ok_or_else(|| ModelError::UnknownFeature {
            name: feature.to_string(),
        })?;
    let fold_kind = matches!(
        entry,
        Feature::FoldFrame(_) | Feature::FoldedFoliation(_) | Feature::FoldedFoldFrame(_)
    );
    let is_blocked = || blocked_features(def.recipe(), &group_seeds(def)).contains(feature);
    let Feature::Foliation(entry) = entry else {
        // A blocked fold kind is blocked. An unblocked one is built by `fold_instructions`.
        return Err(if fold_kind && is_blocked() {
            ModelError::Blocked {
                features: vec![feature.to_string()],
            }
        } else {
            ModelError::UnsupportedEvents {
                events: vec![feature.to_string()],
            }
        });
    };
    if is_blocked() {
        return Err(ModelError::Blocked {
            features: vec![feature.to_string()],
        });
    }
    Ok(entry)
}

/// Return the build job of a feature and the number of excluded data rows. `slot` is the
/// index of the feature in the model. It solves nothing.
///
/// `faults` is the chain and the chain indices of the faults of the foliation.
/// With faults, `order`, `vector_order` and the shell order are these indices.
/// The support grows to hold the model box restored through the faults.
/// The data rows are restored later.
/// The errors of `buildable_foliation` apply. A foliation with a `fold` block gives
/// `Instructions`: the caller uses `fold_instructions`.
/// A setting or data that the model cannot use gives `Instructions`. The job has no region: `apply_extents` sets them after the solves.
pub(crate) fn make_job(
    def: &Definition,
    feature: &str,
    slot: usize,
    faults: Option<(&FaultChain, &[usize])>,
) -> Result<(Job, usize), ModelError> {
    scalar_job(def, feature, slot, faults, None).map(|(job, excluded, _)| (job, excluded))
}

/// Return the build job of an intrusion, the number of excluded data rows and the warnings of
/// the conversion of its rows. `slot` is the index of the feature in the model, and `host` is
/// the model index of its host. It solves nothing. The rows of the job are the rows of the
/// recipe: the build shifts them by the shape value.
///
/// The errors of `make_job` apply. A feature that is not an intrusion gives
/// `UnsupportedEvents`.
pub(crate) fn intrusion_job(
    def: &Definition,
    feature: &str,
    slot: usize,
    faults: Option<(&FaultChain, &[usize])>,
    host: usize,
) -> Result<(Job, usize, Vec<String>), ModelError> {
    scalar_job(def, feature, slot, faults, Some(host))
}

/// Make the job of `make_job` and `intrusion_job`. `host` is set only for an intrusion.
fn scalar_job(
    def: &Definition,
    feature: &str,
    slot: usize,
    faults: Option<(&FaultChain, &[usize])>,
    host: Option<usize>,
) -> Result<(Job, usize, Vec<String>), ModelError> {
    let chain_order = faults.map_or_else(Vec::new, |(_, order)| order.to_vec());
    let model = &def.recipe().model;
    let bbox = &model.bounding_box;
    let view = buildable_scalar(def, feature)?;
    let intrusion = model.features.iter().flatten().find_map(|f| match f {
        Feature::Intrusion(e) if e.name == feature => Some(e.as_ref()),
        _ => None,
    });
    if intrusion.is_some() != host.is_some() {
        return Err(ModelError::UnsupportedEvents {
            events: vec![feature.to_string()],
        });
    }

    let error = |reason: String| ModelError::Instructions {
        feature: feature.to_string(),
        reason,
    };
    if view.fold.is_some() {
        return Err(error("use fold_instructions".to_string()));
    }
    let settings = view.settings.unwrap_or(&NO_SETTINGS);
    let regularisation = settings.regularisation;
    let checked = check_shared(
        feature,
        &SharedSettings {
            method: settings.interpolatortype.unwrap_or(InterpolatorType::FDI),
            cgw: settings.cgw,
            cpw: settings.cpw,
            npw: settings.npw,
            gpw: settings.gpw,
            tpw: settings.tpw,
            ipw: settings.ipw,
            regularisation: regularisation.as_slice(),
            tol: settings.tol,
            nelements: settings.nelements,
            buffer: settings.buffer,
            solver: settings.solver.as_deref(),
            solver_kwargs: settings.solver_kwargs.as_ref(),
            position_tolerance: settings.position_tolerance.is_some(),
            model_position_tolerance: model.position_tolerance.is_some(),
            allow_lu: false,
        },
    )?;
    let CheckedSettings {
        order,
        weights,
        cgw,
        regularisation,
        nelements,
        buffer,
    } = checked;
    let regularisation = regularisation[0];
    let kwargs = settings.solver_kwargs.as_ref();

    let support_error = |e: ModelError| {
        error(format!(
            "the support (nelements = {nelements}, buffer = {buffer}): {e}"
        ))
    };
    let frame = RigidTransform::from_optional(bbox.local_origin, bbox.local_rotation)?;
    let support = if view.domain {
        support_geometry(bbox, buffer, nelements, faults)
    } else {
        base_support_geometry(bbox, buffer, nelements)
    }
    .map_err(support_error)?;
    let mut warnings = Vec::new();
    let (data, excluded) = if intrusion.is_some() {
        let event = def
            .source
            .model
            .history
            .iter()
            .find_map(|e| match e {
                HistoryEvent::Intrusion(i) if i.feature.as_deref() == Some(feature) => {
                    Some(i.name.as_str())
                }
                _ => None,
            })
            .ok_or_else(|| error("no intrusion event names this feature".to_string()))?;
        let rows = intrusion_rows(def, event)?;
        warnings = rows.warnings;
        let (data, excluded) = data_tables(feature, &rows.data, frame.as_ref())?;
        (data, excluded + rows.excluded.len())
    } else {
        data_tables(feature, &def.prepared_data(feature)?, frame.as_ref())?
    };

    let bbox_nodes = |nodes: usize| solve_settings(kwargs, settings.tol, bbox, order, nodes);
    let (grid, mesh, mut inputs, solver_settings) = match order {
        None => {
            let inputs = grid_inputs(feature, &data, &support, &weights, regularisation)?;
            let nodes: usize = support.nsteps.iter().product();
            (support, None, inputs, bbox_nodes(nodes))
        }
        Some(order) => {
            let inputs = mesh_inputs(feature, &data)?;
            let mesh_weights = MeshWeights {
                cgw: cgw.unwrap_or(regularisation),
                cpw: weights.cpw,
                npw: weights.npw,
                gpw: weights.gpw,
                tpw: weights.tpw,
                steepness: 0.01,
                quadrature_points: None,
            };
            let mesh = mesh_job(&support, order, frame, mesh_weights).map_err(support_error)?;
            let solver_settings = bbox_nodes(mesh.support.nodes().len());
            // Python gives this grid to each mesh job. The mesh is the support.
            let placeholder = StructuredGrid3D::new([0.0; 3], [2; 3], [1.0; 3]);
            (placeholder, Some(mesh), inputs, solver_settings)
        }
    };
    let mut solver_settings = solver_settings;
    // Python gives a domain fault the `tol` of its settings only: there is no model default.
    if !view.domain && settings.tol.is_none() {
        solver_settings.retain(|(name, _)| name != "tol");
    }
    inputs.ridge_factor =
        Some(intrusion.map_or(1e-8, |e| e.screening.unwrap_or(INTRUSION_SCREENING)));
    inputs.settings = solver_settings;

    let job = Job {
        target: Target::Feature(slot),
        name: view.name.to_string(),
        grid,
        frame,
        order: chain_order.clone(),
        vector_order: chain_order.clone(),
        data,
        inputs,
        orthogonal: Vec::new(),
        equality: Vec::new(),
        warm_start: false,
        feature: Some(FeatureShell {
            order: chain_order,
            regions: Vec::new(),
        }),
        mesh,
        data_restored: false,
        intrusion: intrusion.zip(host).map(|(e, host)| IntrusionJob {
            host,
            direction: e.direction,
            shape: e.shape,
            anisotropy: e.anisotropy.unwrap_or(INTRUSION_ANISOTROPY),
        }),
    };
    Ok((job, excluded, warnings))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Make the definition of one foliation `a` with one value row and the settings.
    fn definition(settings: &str) -> Definition {
        let text = format!(
            r#"{{"schema":"LoopStructural.GeologicalModelRecipe","version":3,"model":{{
           "bounding_box":{{"origin":[0,0,0],"maximum":[1,1,1],"nsteps":[2,2,2]}},
           "history":[],
           "features":[{{"kind":"foliation","name":"a","settings":{settings},
           "data_source":{{"kind":"inline","dataframe":{{
           "columns":["X","Y","Z","val"],"data":[[0.5,0.5,0.5,1.0]]}}}}}}]}}}}"#
        );
        // YAML, because JSON has no value that is not finite.
        let recipe = crate::history::parse_history(&text, false).expect("recipe");
        Definition::load(recipe, None).expect("definition")
    }

    #[test]
    fn a_support_setting_that_is_not_valid_gives_an_error_with_its_name() {
        for (settings, name) in [
            (r#"{"buffer":-0.1}"#, "buffer"),
            (r#"{"nelements":0}"#, "nelements"),
            (r#"{"nelements":-5}"#, "nelements"),
            (r#"{"nelements":1e30}"#, "nelements"),
        ] {
            match make_job(&definition(settings), "a", 0, None) {
                Err(ModelError::Instructions { reason, .. }) => {
                    assert!(reason.contains(name), "{settings}: {reason}");
                }
                other => panic!("{settings}: {:?}", other.map(|(j, _)| j.name)),
            }
        }
        assert!(make_job(&definition("{}"), "a", 0, None).is_ok());
    }

    #[test]
    fn a_weight_setting_that_is_not_valid_gives_an_error_with_its_name() {
        let mut cases = Vec::new();
        for name in ["cpw", "npw", "gpw", "tpw", "ipw", "regularisation", "tol"] {
            for value in [".nan", ".inf", "-.inf"] {
                cases.push((format!(r#"{{"{name}":{value}}}"#), name));
            }
        }
        for method in ["PLI", "P2"] {
            for (setting, name) in [
                (r#""cgw":.nan"#, "cgw"),
                (r#""cgw":.inf"#, "cgw"),
                (r#""cgw":-1"#, "cgw"),
                (r#""regularisation":-1"#, "regularisation"),
                (r#""regularisation":.nan,"cgw":1"#, "regularisation"),
            ] {
                let settings = format!(r#"{{"interpolatortype":"{method}",{setting}}}"#);
                cases.push((settings, name));
            }
        }
        for (settings, name) in cases {
            match make_job(&definition(&settings), "a", 0, None) {
                Err(ModelError::Instructions { reason, .. }) => {
                    let start = format!("the setting {name} = ");
                    assert!(reason.starts_with(&start), "{settings}: {reason}");
                }
                other => panic!("{settings}: {:?}", other.map(|(j, _)| j.name)),
            }
        }
        // A negative regularisation does not set cgw here, so it stays valid.
        for settings in [
            r#"{"regularisation":-1}"#,
            r#"{"interpolatortype":"PLI","regularisation":-1,"cgw":1}"#,
        ] {
            assert!(
                make_job(&definition(settings), "a", 0, None).is_ok(),
                "{settings}"
            );
        }
    }

    /// Make the recipe of the faults A, B and C. A abuts B, and B has a region on a source that is not declared.
    fn abut_recipe() -> Recipe {
        let fault = |name: &str, extra: &str| {
            format!(
                r#"{{"kind":"fault","name":"{name}","displacement":0.0,{extra}
               "data_source":{{"kind":"inline","dataframe":{{
               "columns":["X","Y","Z","val"],"data":[[0.5,0.5,0.5,0.0]]}}}}}}"#
            )
        };
        let text = format!(
            r#"{{"schema":"LoopStructural.GeologicalModelRecipe","version":3,"model":{{
           "bounding_box":{{"origin":[0,0,0],"maximum":[1,1,1],"nsteps":[2,2,2]}},
           "features":[{},{},{}]}}}}"#,
            fault("A", r#""abuts":[{"fault":"B","side":1}],"#),
            fault("B", r#""regions":[{"kind":"positive","feature":"NOPE"}],"#),
            fault("C", "")
        );
        serde_yaml_ng::from_str(&text).expect("recipe")
    }

    #[test]
    fn an_abut_on_a_blocked_fault_gives_one_block_reason() {
        let recipe = abut_recipe();
        let blocked = blocked_features(&recipe, &BTreeSet::new());
        assert_eq!(blocked.len(), 2, "{blocked:?}");
        assert_eq!(
            abut_block_reasons(&recipe, &blocked),
            ["fault A is blocked: it abuts the fault B, which is blocked"]
        );
        assert!(abut_block_reasons(&recipe, &BTreeSet::new()).is_empty());
    }

    #[test]
    fn a_region_on_a_source_that_is_not_declared_gives_one_reason() {
        let recipe = abut_recipe();
        let reasons = region_block_reasons(&recipe);
        assert_eq!(reasons.len(), 1, "{reasons:?}");
        assert!(reasons[0].contains('B') && reasons[0].contains("region entry 0"));
    }

    /// A planar fault at x = 2 on the grid 0..4, with a throw of 8 along y for x > 2.
    fn planar_chain() -> FaultChain {
        use crate::fault::{BlockSettings, Extension, Fault, GridField, Profile, Profile1, Region};
        let grid = StructuredGrid3D::new([0.0; 3], [5; 3], [1.0; 3]);
        let field = |f: fn([f64; 3]) -> f64| {
            let values = (0..grid.n_nodes())
                .map(|n| {
                    let (i, j, k) = grid.node_ijk(n);
                    f([i as f64, j as f64, k as f64])
                })
                .collect::<Vec<f64>>();
            GridField {
                grid,
                frame: None,
                data: values.into(),
            }
        };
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
            displacement: 8.0,
            steps: 1,
        };
        FaultChain {
            faults: vec![std::sync::Arc::new(fault)],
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
    fn a_faulted_job_has_the_chain_order_and_a_support_that_holds_the_restored_box() {
        let text = r#"{"schema":"LoopStructural.GeologicalModelRecipe","version":3,"model":{
            "bounding_box":{"origin":[0,0,0],"maximum":[4,4,4],"nsteps":[5,5,5]},
            "history":[],
            "features":[{"kind":"foliation","name":"a","settings":{"interpolatortype":"PLI"},
            "data_source":{"kind":"inline","dataframe":{
            "columns":["X","Y","Z","val"],"data":[[2.0,2.0,2.0,1.0]]}}}]}}"#;
        let source = crate::history::parse_history(text, true).expect("recipe");
        let def = Definition::load(source, None).expect("definition");
        let chain = planar_chain();
        let (plain, _) = make_job(&def, "a", 0, None).expect("plain");
        assert!(plain.order.is_empty() && plain.feature.as_ref().unwrap().order.is_empty());
        let (job, _) = make_job(&def, "a", 0, Some((&chain, &[0]))).expect("faulted");
        assert_eq!(job.order, vec![0]);
        assert_eq!(job.vector_order, vec![0]);
        assert_eq!(job.feature.as_ref().unwrap().order, vec![0]);
        assert!(!job.data_restored);

        // The mesh support holds the restored nodes of the grown box and is larger than the
        // support with no fault.
        let bounds = |job: &Job| {
            let nodes = job.mesh.as_ref().expect("mesh").support.nodes();
            nodes
                .iter()
                .fold(([f64::MAX; 3], [f64::MIN; 3]), |(lo, hi), p| {
                    (
                        std::array::from_fn(|k| lo[k].min(p[k])),
                        std::array::from_fn(|k| hi[k].max(p[k])),
                    )
                })
        };
        let (lo, hi) = bounds(&job);
        let (plain_lo, plain_hi) = bounds(&plain);
        assert!((0..3).all(|k| lo[k] <= plain_lo[k] && hi[k] >= plain_hi[k]));
        assert!((0..3).any(|k| lo[k] < plain_lo[k] || hi[k] > plain_hi[k]));
        let sides = [crate::fault::Side::Free];
        for i in 0..5 {
            for j in 0..5 {
                let p = [
                    -1.2 + 6.4 * i as f64 / 4.0,
                    -1.2 + 6.4 * j as f64 / 4.0,
                    2.0,
                ];
                let q = chain.restore(&[0], p, false, &sides, &[false]);
                assert!(
                    (0..3).all(|k| lo[k] <= q[k] + 1e-9 && q[k] <= hi[k] + 1e-9),
                    "{q:?}"
                );
            }
        }
    }
}
