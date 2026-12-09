//! The build instructions that the `Engine` makes from a recipe.

mod fault;
mod profile;
mod rows;
mod support;

use crate::definition::Definition;
use crate::error::ModelError;
use crate::fault::FaultChain;
use crate::model::build::{FeatureShell, Job, MeshWeights, Target};
use crate::recipe::{Feature, FoliationEntry, InterpolatorType, Recipe, ScalarSettings};
pub(crate) use fault::fault_instructions;
pub use fault::{FaultGeometry, FaultInstructions};
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::interpolator::SettingValue;
use loop_common_core::mesh::Order;
use loop_common_core::transform::RigidTransform;
pub(crate) use profile::profile_of;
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

/// Return the names of the blocked features. The engine cannot build them.
///
/// A fault is blocked if it has `faults`, `abuts`, `splays` or `regions`, or a cut whose
/// source is not a foliation. A fault that such an entry names is blocked too, so both ends
/// of a link are blocked. A domain fault, a fold frame and any other kind are blocked.
///
/// A foliation is blocked if it has a region, a `frame` block, a `fold` block, a name in
/// `faults` that is not a fault, or a cut whose source is not a foliation. A cut, or the
/// base of an unconformity, is not a reason by itself. A fault that is a cut source is not
/// blocked for that reason: only the cutter is blocked.
///
/// A foliation or a fault is also blocked if a fault of its list, or the source of one of
/// its cuts, is blocked.
///
/// The recipe load rejects a fault with a cut whose source depends on that fault as a cycle
/// (plan OP7), so that case needs no rule here.
pub(crate) fn blocked_features(recipe: &Recipe) -> BTreeSet<String> {
    let features = || recipe.model.features.iter().flatten();
    let of_kind = |faults: bool| -> BTreeSet<&str> {
        features()
            .filter(|f| matches!(f, Feature::Fault(_)) == faults)
            .filter(|f| faults || matches!(f, Feature::Foliation(_)))
            .map(Feature::name)
            .collect()
    };
    let (faults, foliations) = (of_kind(true), of_kind(false));
    let mut blocked: BTreeSet<String> = BTreeSet::new();
    for feature in features() {
        let (cuts, regions) = feature.cuts_and_regions();
        let (fault_list, fold_frame) = feature.faults_and_frame();
        let own = match feature {
            Feature::Foliation(e) => {
                !regions.is_empty()
                    || fold_frame.is_some()
                    || e.frame.is_some()
                    || fault_list.iter().any(|n| !faults.contains(n.as_str()))
            }
            Feature::Fault(e) => {
                !regions.is_empty()
                    || !fault_list.is_empty()
                    || e.abuts.as_ref().is_some_and(|a| !a.is_empty())
                    || e.splays.as_ref().is_some_and(|s| !s.is_empty())
            }
            _ => true,
        };
        let bad_cut = cuts
            .iter()
            .any(|c| !foliations.contains(c.feature.as_str()));
        if own || bad_cut {
            blocked.insert(feature.name().to_string());
        }
        // Both ends of a link are blocked. The fault of a link is blocked above.
        if let Feature::Fault(e) = feature {
            let named = e.faults.iter().flatten().chain(e.splays.iter().flatten());
            let abutted = e.abuts.iter().flatten().map(|a| &a.fault);
            let regioned = regions.iter().filter_map(|r| r.feature.as_ref());
            blocked.extend(
                named
                    .chain(abutted)
                    .chain(regioned)
                    .filter(|n| faults.contains(n.as_str()))
                    .cloned(),
            );
        }
    }
    loop {
        let more: Vec<String> = features()
            .filter(|f| {
                matches!(f, Feature::Foliation(_) | Feature::Fault(_))
                    && !blocked.contains(f.name())
            })
            .filter(|f| {
                let cuts = f.cuts_and_regions().0;
                let list = f.faults_and_frame().0;
                cuts.iter().any(|c| blocked.contains(&c.feature))
                    || list.iter().any(|n| blocked.contains(n))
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
/// foliation gives `UnsupportedEvents`. A blocked foliation gives `Blocked`.
pub(crate) fn buildable_foliation<'a>(
    recipe: &'a Recipe,
    feature: &str,
) -> Result<&'a FoliationEntry, ModelError> {
    let entry = recipe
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
    if blocked_features(recipe).contains(feature) {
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
/// `faults` is the chain and the chain indices of the faults of the foliation. It is not used
/// yet. The errors of `buildable_foliation` apply. A setting or data that the engine cannot use
/// gives `Instructions`. The job has no region: `apply_extents` sets them after the solves.
pub(crate) fn make_job(
    def: &Definition,
    feature: &str,
    slot: usize,
    faults: Option<(&FaultChain, &[usize])>,
) -> Result<(Job, usize), ModelError> {
    // The faults of a foliation are not used yet.
    let _ = faults;
    let model = &def.recipe().model;
    let entry = buildable_foliation(def.recipe(), feature)?;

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
        .chain(
            kwargs
                .and_then(|k| k.rtol)
                .map(|v| ("rtol".to_string(), SettingValue::Float(v))),
        )
        .chain(
            kwargs
                .and_then(|k| k.atol)
                .map(|v| ("atol".to_string(), SettingValue::Float(v))),
        )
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
            r#"{{"schema":"LoopStructural.GeologicalModelRecipe","version":2,"model":{{
            "bounding_box":{{"origin":[0,0,0],"maximum":[1,1,1],"nsteps":[2,2,2]}},
            "stratigraphic_column":{{"elements":[],"group_mapping":{{}}}},
            "features":[{{"kind":"foliation","name":"a","settings":{settings},
            "data_source":{{"kind":"inline","dataframe":{{
            "columns":["X","Y","Z","val"],"data":[[0.5,0.5,0.5,1.0]]}}}}}}]}}}}"#
        );
        // YAML, because JSON has no value that is not finite.
        let recipe = crate::recipe::parse(&text, false).expect("recipe");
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
}
