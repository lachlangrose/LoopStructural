//! The build instructions that the `Model` makes from a recipe.

mod rows;
mod support;

use crate::definition::Definition;
use crate::error::ModelError;
use crate::history::GroupMode;
use crate::model::build::{FeatureShell, Job, MeshWeights, Target};
use crate::observations::MethodClass;
use crate::recipe::{Feature, FoliationEntry, InterpolatorType, Recipe, ScalarSettings};
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::interpolator::SettingValue;
use loop_common_core::mesh::Order;
use loop_common_core::transform::RigidTransform;
use rows::{DataWeights, data_tables, grid_inputs, mesh_inputs};
use std::collections::BTreeSet;
use support::{mesh_job, support_geometry};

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

/// Return the class of the method of a group function. A feature with no type uses FDI.
pub(crate) fn method_class(recipe: &Recipe, function: &str) -> MethodClass {
    let mut features = recipe.model.features.iter().flatten();
    let method = match features.find(|f| f.name() == function) {
        Some(Feature::Foliation(e)) => e.settings.as_ref().and_then(|s| s.interpolatortype),
        Some(Feature::FoldedFoliation(e)) => e.settings.as_ref().and_then(|s| s.interpolatortype),
        _ => None,
    };
    match method {
        None | Some(InterpolatorType::FDI) => MethodClass::Grid,
        Some(_) => MethodClass::Mesh,
    }
}

/// Return the functions of the groups that the model cannot build, as seeds for
/// `blocked_foliations`.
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

/// Return the names of the blocked foliations. The model cannot build them.
///
/// A foliation is blocked if it has a fault, a region, a `frame` block, a `fold` block, or a
/// cut whose source is not a foliation. A foliation with a cut whose source is blocked is
/// also blocked. A cut, or the base of an unconformity, is not a reason by itself.
///
/// The `seeds` are names that are blocked for another reason, for example the function of a
/// blocked group. They are in the result, and the propagation to the foliations that they
/// cut starts from them too.
pub(crate) fn blocked_foliations(recipe: &Recipe, seeds: &BTreeSet<String>) -> BTreeSet<String> {
    let features = || recipe.model.features.iter().flatten();
    let foliations: BTreeSet<&str> = features()
        .filter(|f| matches!(f, Feature::Foliation(_)))
        .map(Feature::name)
        .collect();
    let mut blocked: BTreeSet<String> = features()
        .filter(|feature| {
            let Feature::Foliation(e) = feature else {
                return false;
            };
            let (cuts, regions) = feature.cuts_and_regions();
            let (faults, fold_frame) = feature.faults_and_frame();
            !regions.is_empty()
                || !faults.is_empty()
                || fold_frame.is_some()
                || e.frame.is_some()
                || cuts
                    .iter()
                    .any(|c| !foliations.contains(c.feature.as_str()))
        })
        .map(|f| f.name().to_string())
        .collect();
    blocked.extend(seeds.iter().cloned());
    loop {
        let more: Vec<String> = features()
            .filter(|f| foliations.contains(f.name()) && !blocked.contains(f.name()))
            .filter(|f| {
                let cuts = f.cuts_and_regions().0;
                cuts.iter().any(|c| blocked.contains(&c.feature))
            })
            .map(|f| f.name().to_string())
            .collect();
        if more.is_empty() {
            return blocked;
        }
        blocked.extend(more);
    }
}

/// Return the entry of a foliation that the engine can build.
///
/// A name that the recipe does not have gives `UnknownFeature`. A feature that is not a
/// foliation gives `UnsupportedEvents`. A blocked foliation, also the function of a blocked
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
    let Feature::Foliation(entry) = entry else {
        return Err(ModelError::UnsupportedEvents {
            events: vec![feature.to_string()],
        });
    };
    if blocked_foliations(def.recipe(), &group_seeds(def)).contains(feature) {
        return Err(ModelError::Blocked {
            features: vec![feature.to_string()],
        });
    }
    Ok(entry)
}

/// Return the order of the mesh of a method. `None` is the finite difference grid. The
/// error is the name of a method that is not supported.
fn mesh_order(method: InterpolatorType) -> Result<Option<Order>, &'static str> {
    match method {
        InterpolatorType::FDI => Ok(None),
        InterpolatorType::PLI | InterpolatorType::P1 => Ok(Some(Order::P1)),
        InterpolatorType::P2 => Ok(Some(Order::P2)),
        InterpolatorType::P2Fold => Err("P2Fold"),
        InterpolatorType::DFI => Err("DFI"),
        InterpolatorType::FdiCn => Err("FDI_CN"),
        InterpolatorType::P1Cn => Err("P1_CN"),
    }
}

/// Return the build job of a feature and the number of excluded data rows. `slot` is the
/// index of the feature in the model. It solves nothing.
///
/// The errors of `buildable_foliation` apply. A setting or data that the model cannot use
/// gives `Instructions`. The job has no region: `apply_extents` sets them after the solves.
pub(crate) fn make_job(
    def: &Definition,
    feature: &str,
    slot: usize,
) -> Result<(Job, usize), ModelError> {
    let model = &def.recipe().model;
    let entry = buildable_foliation(def, feature)?;

    let error = |reason: String| ModelError::Instructions {
        feature: feature.to_string(),
        reason,
    };
    let settings = entry.settings.as_ref().unwrap_or(&NO_SETTINGS);
    let order = mesh_order(settings.interpolatortype.unwrap_or(InterpolatorType::FDI))
        .map_err(|name| error(format!("the method {name} is not supported")))?;
    let kwargs = settings.solver_kwargs.as_ref();
    let unsupported = [
        (order.is_none() && settings.cgw.is_some(), "cgw"),
        (order.is_some() && settings.ipw.is_some(), "ipw"),
        (
            kwargs.is_some_and(|k| k.rtol.is_some()),
            "solver_kwargs.rtol",
        ),
        (
            kwargs.is_some_and(|k| k.atol.is_some()),
            "solver_kwargs.atol",
        ),
        (settings.position_tolerance.is_some(), "position_tolerance"),
        (
            model.position_tolerance.is_some(),
            "position_tolerance of the model",
        ),
    ];
    if let Some((_, name)) = unsupported.iter().find(|(given, _)| *given) {
        return Err(error(format!("the setting {name} is not supported")));
    }
    if let Some(solver) = &settings.solver
        && solver != "cg"
        && solver != "native"
    {
        return Err(error(format!("the setting solver = {solver} is not valid")));
    }
    // A weight that is not valid would remove data or become 0 with no message.
    let mesh_without_cgw = order.is_some() && settings.cgw.is_none();
    let weights = [
        ("cpw", settings.cpw, false),
        ("npw", settings.npw, false),
        ("gpw", settings.gpw, false),
        ("tpw", settings.tpw, false),
        ("ipw", settings.ipw, false),
        ("cgw", settings.cgw, true),
        ("regularisation", settings.regularisation, mesh_without_cgw),
        ("tol", settings.tol, false),
    ];
    for (name, value, not_negative) in weights {
        if let Some(v) = value
            && (!v.is_finite() || (not_negative && v < 0.0))
        {
            return Err(error(format!("the setting {name} = {v} is not valid")));
        }
    }
    let nelements = settings.nelements.unwrap_or(10_000.0);
    if !(nelements.is_finite() && nelements > 0.0) {
        let reason = format!("the setting nelements = {nelements} is not valid");
        return Err(error(reason));
    }
    let buffer = settings.buffer.unwrap_or(0.2);
    if !(buffer.is_finite() && buffer >= 0.0) {
        return Err(error(format!("the setting buffer = {buffer} is not valid")));
    }

    let bbox = &model.bounding_box;
    let support_error = |e: ModelError| {
        error(format!(
            "the support (nelements = {nelements}, buffer = {buffer}): {e}"
        ))
    };
    let frame = RigidTransform::from_optional(bbox.local_origin, bbox.local_rotation)?;
    let support = support_geometry(bbox, buffer, nelements).map_err(support_error)?;
    let (data, excluded) = data_tables(feature, &def.prepared_data(feature)?, frame.as_ref())?;

    let regularisation = settings.regularisation.unwrap_or(1.0);
    let [cpw, npw, gpw, tpw] =
        [settings.cpw, settings.npw, settings.gpw, settings.tpw].map(|w| w.unwrap_or(1.0));
    let mut max_iter = kwargs.and_then(|k| k.maxiter);
    let (grid, mesh, mut inputs) = match order {
        None => {
            let weights = DataWeights {
                cpw,
                npw,
                gpw,
                tpw,
                ipw: settings.ipw.unwrap_or(1.0),
            };
            let inputs = grid_inputs(feature, &data, &support, &weights, regularisation)?;
            let nodes: usize = support.nsteps.iter().product();
            max_iter = max_iter.or(Some(10 * nodes as i64));
            (support, None, inputs)
        }
        Some(order) => {
            let inputs = mesh_inputs(feature, &data)?;
            let weights = MeshWeights {
                cgw: settings.cgw.unwrap_or(regularisation),
                cpw,
                npw,
                gpw,
                tpw,
                steepness: 0.01,
                quadrature_points: None,
            };
            let mesh = mesh_job(&support, order, frame, weights).map_err(support_error)?;
            // A P2 solve needs more iterations than the default of the solver. A P1 job
            // has no `max_iter`, as in Python.
            if order == Order::P2 {
                max_iter = max_iter.or(Some(10 * mesh.support.nodes().len() as i64));
            }
            // Python gives this grid to each mesh job. The mesh is the support.
            let placeholder = StructuredGrid3D::new([0.0; 3], [2; 3], [1.0; 3]);
            (placeholder, Some(mesh), inputs)
        }
    };

    // The default tolerance is relative to the largest side of the model box.
    let side = (0..3).fold(0.0, |s: f64, k| s.max(bbox.maximum[k] - bbox.origin[k]));
    let tol = SettingValue::Float(settings.tol.unwrap_or(1e-10 * side));
    inputs.ridge_factor = Some(1e-8);
    inputs.settings = max_iter
        .map(|n| ("max_iter".to_string(), SettingValue::Int(n)))
        .into_iter()
        .chain([("tol".to_string(), tol)])
        .collect();

    let job = Job {
        target: Target::Feature(slot),
        name: feature.to_string(),
        grid,
        frame,
        order: Vec::new(),
        vector_order: Vec::new(),
        data,
        inputs,
        orthogonal: Vec::new(),
        equality: Vec::new(),
        warm_start: false,
        feature: Some(FeatureShell {
            order: Vec::new(),
            regions: Vec::new(),
        }),
        mesh,
        data_restored: false,
    };
    Ok((job, excluded))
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
            match make_job(&definition(settings), "a", 0) {
                Err(ModelError::Instructions { reason, .. }) => {
                    assert!(reason.contains(name), "{settings}: {reason}");
                }
                other => panic!("{settings}: {:?}", other.map(|(j, _)| j.name)),
            }
        }
        assert!(make_job(&definition("{}"), "a", 0).is_ok());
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
            match make_job(&definition(&settings), "a", 0) {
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
                make_job(&definition(settings), "a", 0).is_ok(),
                "{settings}"
            );
        }
    }
}
