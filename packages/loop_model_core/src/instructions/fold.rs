//! The instructions of a fold frame and of a folded feature.

use super::NO_SETTINGS;
use super::frame::{
    FrameOrthogonality, MeshFrame, cell_centres, coordinate_rows, frame_pairs, mesh_frame,
};
use super::rows::{data_tables, grid_inputs, mesh_inputs};
use super::settings::{SharedSettings, check_shared, solve_settings};
use super::support::fold_support_geometry;
use crate::definition::Definition;
use crate::error::ModelError;
use crate::fault::FaultChain;
use crate::model::ModelSnapshot;
use crate::model::build::{
    Alignment, Data, FeatureShell, FoldWeights, Job, MeshJob, MeshWeights, Orthogonal, Reference,
    SampleRule as BuildSampleRule, Table, Target,
};
use crate::model::fold::FoldReport;
use crate::recipe::{
    DgzAlignment, Feature, FoldSettings, FoldedFoldFrameSettings, FoldedFoliationSettings,
    FrameSettings, InterpolatorType, SampleRule, ScalarOrVec3,
};
use loop_common_core::grid::StructuredGrid3D;
use loop_common_core::mesh::Order;
use loop_common_core::transform::RigidTransform;

/// The default buffer of a fold frame, a folded foliation and a folded fold frame.
pub(crate) const FOLD_BUFFER: f64 = 0.1;

/// The instructions of a fold frame or a folded feature. They solve nothing.
#[derive(Debug, Clone)]
pub struct FoldInstructions {
    /// 3 jobs for a frame (coordinates 0, 1, 2), 1 job for a folded foliation.
    pub jobs: Vec<Job>,
    /// The fold of a folded feature. `None` for a fold frame.
    pub fold: Option<FoldReport>,
    /// The warnings (method change, fit failure, settings with no effect).
    pub warnings: Vec<String>,
}

/// The settings of a fold feature in one form.
// No code reads these fields until the fold instructions are built.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub(crate) struct FoldKeys<'a> {
    /// The method that the recipe gives. `None` if the recipe gives no method.
    pub method: Option<InterpolatorType>,
    /// The settings that a fault and a foliation share. `allow_lu` is true.
    /// `model_position_tolerance` is false: the caller sets it.
    pub shared: SharedSettings<'a>,
    /// The `regularisation` of a frame as 3 values, or the values of the key. Empty if the
    /// recipe gives none.
    pub regularisation: Vec<f64>,
    /// The fold keys. All keys are `None` for a fold frame.
    pub fold: FoldSettings,
    /// The orthogonality settings of a frame. `None` for a folded foliation. The `scale` is 1:
    /// the caller sets it.
    pub frame: Option<FrameOrthogonality>,
}

/// Return the fold keys with no key set.
fn no_fold_keys() -> FoldSettings {
    FoldSettings {
        av_fold_axis: None,
        axis_calculate_wavelength: None,
        axis_profile: None,
        axis_profile_type: None,
        axis_wl: None,
        fold_axis: None,
        fold_axis_w: None,
        fold_norm: None,
        fold_normalisation: None,
        fold_orientation: None,
        fold_regularisation: None,
        fold_weights: None,
        invert_fold_norm: None,
        limb_calculate_wavelength: None,
        limb_profile: None,
        limb_profile_type: None,
        limb_wl: None,
        svario: None,
    }
}

/// Return the settings of the key `regularisation` of a frame as 3 values.
fn frame_regularisation(value: &Option<ScalarOrVec3>) -> Vec<f64> {
    match value {
        None => Vec::new(),
        Some(ScalarOrVec3::Scalar(v)) => vec![*v; 3],
        Some(ScalarOrVec3::Vector(v)) => v.to_vec(),
    }
}

/// Return the values of a `regularisation` key as a slice (a scalar gives 1 value).
fn scalar_or_vec_slice(value: &Option<ScalarOrVec3>) -> &[f64] {
    match value {
        None => &[],
        Some(ScalarOrVec3::Scalar(v)) => std::slice::from_ref(v),
        Some(ScalarOrVec3::Vector(v)) => v.as_slice(),
    }
}

/// Return the orthogonality settings of a frame. A `step` below 1 gives 0.
fn orthogonality(
    w: [Option<f64>; 3],
    step: Option<i64>,
    sample_rule: Option<SampleRule>,
) -> FrameOrthogonality {
    FrameOrthogonality {
        w1: w[0].unwrap_or(1.0),
        w2: w[1].unwrap_or(1.0),
        w3: w[2].unwrap_or(1.0),
        step: usize::try_from(step.unwrap_or(10)).unwrap_or(0),
        sample_rule,
        scale: 1.0,
    }
}

/// Return the fold keys of a folded foliation.
fn folded_foliation_keys(s: &FoldedFoliationSettings) -> FoldKeys<'_> {
    let fold = FoldSettings {
        av_fold_axis: s.av_fold_axis,
        axis_calculate_wavelength: s.axis_calculate_wavelength,
        axis_profile: s.axis_profile.clone(),
        axis_profile_type: s.axis_profile_type,
        axis_wl: s.axis_wl,
        fold_axis: s.fold_axis,
        fold_axis_w: s.fold_axis_w,
        fold_norm: s.fold_norm,
        fold_normalisation: s.fold_normalisation,
        fold_orientation: s.fold_orientation,
        fold_regularisation: s.fold_regularisation,
        fold_weights: s.fold_weights.clone(),
        invert_fold_norm: s.invert_fold_norm,
        limb_calculate_wavelength: s.limb_calculate_wavelength,
        limb_profile: s.limb_profile.clone(),
        limb_profile_type: s.limb_profile_type,
        limb_wl: s.limb_wl,
        svario: s.svario,
    };
    FoldKeys {
        method: s.interpolatortype,
        shared: SharedSettings {
            method: s.interpolatortype.unwrap_or(InterpolatorType::FDI),
            cgw: s.cgw,
            cpw: s.cpw,
            npw: s.npw,
            gpw: s.gpw,
            tpw: s.tpw,
            ipw: s.ipw,
            regularisation: s.regularisation.as_slice(),
            tol: s.tol,
            nelements: s.nelements,
            buffer: s.buffer,
            solver: s.solver.as_deref(),
            solver_kwargs: s.solver_kwargs.as_ref(),
            position_tolerance: s.position_tolerance.is_some(),
            model_position_tolerance: false,
            allow_lu: true,
        },
        regularisation: s.regularisation.iter().copied().collect(),
        fold,
        frame: None,
    }
}

/// Return the fold keys of a folded fold frame. `invert_fold_norm` is false.
fn folded_fold_frame_keys(s: &FoldedFoldFrameSettings) -> FoldKeys<'_> {
    let fold = FoldSettings {
        av_fold_axis: s.av_fold_axis,
        axis_calculate_wavelength: s.axis_calculate_wavelength,
        axis_profile: s.axis_profile.clone(),
        axis_profile_type: s.axis_profile_type,
        axis_wl: s.axis_wl,
        fold_axis: s.fold_axis,
        fold_axis_w: s.fold_axis_w,
        fold_norm: s.fold_norm,
        fold_normalisation: s.fold_normalisation,
        fold_orientation: s.fold_orientation,
        fold_regularisation: s.fold_regularisation,
        fold_weights: s.fold_weights.clone(),
        invert_fold_norm: Some(false),
        limb_calculate_wavelength: s.limb_calculate_wavelength,
        limb_profile: s.limb_profile.clone(),
        limb_profile_type: s.limb_profile_type,
        limb_wl: s.limb_wl,
        svario: s.svario,
    };
    let regularisation = frame_regularisation(&s.regularisation);
    FoldKeys {
        method: s.interpolatortype,
        shared: SharedSettings {
            method: s.interpolatortype.unwrap_or(InterpolatorType::FDI),
            cgw: None,
            cpw: s.cpw,
            npw: s.npw,
            gpw: s.gpw,
            tpw: s.tpw,
            ipw: s.ipw,
            regularisation: scalar_or_vec_slice(&s.regularisation),
            tol: s.tol,
            nelements: s.nelements,
            buffer: s.buffer,
            solver: s.solver.as_deref(),
            solver_kwargs: s.solver_kwargs.as_ref(),
            position_tolerance: s.position_tolerance.is_some(),
            model_position_tolerance: false,
            allow_lu: true,
        },
        regularisation,
        fold,
        frame: Some(orthogonality(
            [s.w1, s.w2, s.w3],
            s.step,
            s.orthogonal_sample_rule,
        )),
    }
}

/// The settings of a folded foliation that has no `settings` key.
const NO_FOLDED_FOLIATION_SETTINGS: FoldedFoliationSettings = FoldedFoliationSettings {
    av_fold_axis: None,
    axis_calculate_wavelength: None,
    axis_profile: None,
    axis_profile_type: None,
    axis_wl: None,
    buffer: None,
    cgw: None,
    cpw: None,
    fold_axis: None,
    fold_axis_w: None,
    fold_norm: None,
    fold_normalisation: None,
    fold_orientation: None,
    fold_regularisation: None,
    fold_weights: None,
    gpw: None,
    interpolatortype: None,
    invert_fold_norm: None,
    ipw: None,
    limb_calculate_wavelength: None,
    limb_profile: None,
    limb_profile_type: None,
    limb_wl: None,
    nelements: None,
    npw: None,
    position_tolerance: None,
    regularisation: None,
    solver: None,
    solver_kwargs: None,
    svario: None,
    tol: None,
    tpw: None,
};

/// The settings of a fold frame that has no `settings` key.
const NO_FRAME_SETTINGS: FrameSettings = FrameSettings {
    buffer: None,
    cpw: None,
    gpw: None,
    interpolatortype: None,
    ipw: None,
    nelements: None,
    npw: None,
    orthogonal_sample_rule: None,
    position_tolerance: None,
    regularisation: None,
    solver: None,
    solver_kwargs: None,
    step: None,
    tol: None,
    tpw: None,
    w1: None,
    w2: None,
    w3: None,
};

/// The settings of a folded fold frame that has no `settings` key.
const NO_FOLDED_FOLD_FRAME_SETTINGS: FoldedFoldFrameSettings = FoldedFoldFrameSettings {
    av_fold_axis: None,
    axis_calculate_wavelength: None,
    axis_profile: None,
    axis_profile_type: None,
    axis_wl: None,
    buffer: None,
    cpw: None,
    fold_axis: None,
    fold_axis_w: None,
    fold_norm: None,
    fold_normalisation: None,
    fold_orientation: None,
    fold_regularisation: None,
    fold_weights: None,
    gpw: None,
    interpolatortype: None,
    ipw: None,
    limb_calculate_wavelength: None,
    limb_profile: None,
    limb_profile_type: None,
    limb_wl: None,
    nelements: None,
    npw: None,
    orthogonal_sample_rule: None,
    position_tolerance: None,
    regularisation: None,
    solver: None,
    solver_kwargs: None,
    step: None,
    svario: None,
    tol: None,
    tpw: None,
    w1: None,
    w2: None,
    w3: None,
};

/// Return the fold keys of a fold frame.
fn frame_keys(s: &FrameSettings) -> FoldKeys<'_> {
    FoldKeys {
        method: s.interpolatortype,
        shared: SharedSettings {
            method: s.interpolatortype.unwrap_or(InterpolatorType::FDI),
            cgw: None,
            cpw: s.cpw,
            npw: s.npw,
            gpw: s.gpw,
            tpw: s.tpw,
            ipw: s.ipw,
            regularisation: scalar_or_vec_slice(&s.regularisation),
            tol: s.tol,
            nelements: s.nelements,
            buffer: s.buffer,
            solver: s.solver.as_deref(),
            solver_kwargs: s.solver_kwargs.as_ref(),
            position_tolerance: s.position_tolerance.is_some(),
            model_position_tolerance: false,
            allow_lu: true,
        },
        regularisation: frame_regularisation(&s.regularisation),
        fold: no_fold_keys(),
        frame: Some(orthogonality(
            [s.w1, s.w2, s.w3],
            s.step,
            s.orthogonal_sample_rule,
        )),
    }
}

/// Return the fold keys of a foliation with a `fold` block.
fn foliation_keys<'a>(
    s: &'a crate::recipe::ScalarSettings,
    fold: Option<&FoldSettings>,
) -> FoldKeys<'a> {
    FoldKeys {
        method: s.interpolatortype,
        shared: SharedSettings {
            method: s.interpolatortype.unwrap_or(InterpolatorType::FDI),
            cgw: s.cgw,
            cpw: s.cpw,
            npw: s.npw,
            gpw: s.gpw,
            tpw: s.tpw,
            ipw: s.ipw,
            regularisation: s.regularisation.as_slice(),
            tol: s.tol,
            nelements: s.nelements,
            buffer: s.buffer,
            solver: s.solver.as_deref(),
            solver_kwargs: s.solver_kwargs.as_ref(),
            position_tolerance: s.position_tolerance.is_some(),
            model_position_tolerance: false,
            allow_lu: true,
        },
        regularisation: s.regularisation.iter().copied().collect(),
        fold: fold.cloned().unwrap_or_else(no_fold_keys),
        frame: None,
    }
}

/// Return the settings of a fold feature in one form. A feature that is not a fold frame, a
/// folded foliation, a foliation with a `fold` block or a folded fold frame gives `None`.
pub(crate) fn fold_keys(feature: &Feature) -> Option<FoldKeys<'_>> {
    match feature {
        Feature::FoldFrame(e) => Some(frame_keys(
            e.settings.as_ref().unwrap_or(&NO_FRAME_SETTINGS),
        )),
        Feature::FoldedFoliation(e) => Some(folded_foliation_keys(
            e.settings.as_ref().unwrap_or(&NO_FOLDED_FOLIATION_SETTINGS),
        )),
        Feature::FoldedFoldFrame(e) => Some(folded_fold_frame_keys(
            e.settings
                .as_ref()
                .unwrap_or(&NO_FOLDED_FOLD_FRAME_SETTINGS),
        )),
        Feature::Foliation(e) => e.fold.as_ref().map(|block| {
            let settings = e.settings.as_ref().unwrap_or(&NO_SETTINGS);
            foliation_keys(settings, block.settings.as_ref())
        }),
        Feature::Fault(_) | Feature::DomainFault(_) => None,
    }
}

/// Return the name of a method for a message.
fn method_name(method: Option<InterpolatorType>) -> &'static str {
    match method {
        None | Some(InterpolatorType::FDI) => "FDI",
        Some(InterpolatorType::PLI) => "PLI",
        Some(InterpolatorType::P1) => "P1",
        Some(InterpolatorType::P2) => "P2",
        Some(InterpolatorType::P2Fold) => "P2Fold",
        Some(InterpolatorType::DFI) => "DFI",
        Some(InterpolatorType::FdiCn) => "FDI_CN",
        Some(InterpolatorType::P1Cn) => "P1_CN",
    }
}

/// Return the order of the mesh of a folded feature and the warning of a method change
/// (OP2). `DFI` gives P1 and `P2Fold` gives P2, with no warning. `FDI`, `PLI`, `P1`, `P2` and
/// no method give P1 and the warning of Python. `FDI_CN` and `P1_CN` give `Instructions`.
// No code calls this function until the fold instructions are built.
#[allow(dead_code)]
pub(crate) fn fold_mesh_order(
    feature: &str,
    method: Option<InterpolatorType>,
) -> Result<(Order, Option<String>), ModelError> {
    match method {
        Some(InterpolatorType::DFI) => Ok((Order::P1, None)),
        Some(InterpolatorType::P2Fold) => Ok((Order::P2, None)),
        Some(InterpolatorType::FdiCn | InterpolatorType::P1Cn) => Err(ModelError::Instructions {
            feature: feature.to_string(),
            reason: format!(
                "the method {} is not supported for a folded feature",
                method_name(method)
            ),
        }),
        _ => Ok((
            Order::P1,
            Some(format!(
                "Folded foliation only supports ['DFI', 'P2Fold'] interpolators, changing {} \
                 to DFI (feature {feature})",
                method_name(method)
            )),
        )),
    }
}

/// Return the fold weights of a feature and the warnings (OP5, OP9).
///
/// The weights come from `fold_weights` only, with the defaults of the method. A top-level
/// fold weight key has no effect and gives a warning.
// No code calls this function until the fold instructions are built.
#[allow(dead_code)]
pub(crate) fn fold_weights(
    feature: &str,
    order: Order,
    keys: &FoldKeys,
) -> Result<(FoldWeights, Vec<String>), ModelError> {
    let error = |reason: String| ModelError::Instructions {
        feature: feature.to_string(),
        reason,
    };
    let top = &keys.fold;
    let warnings = [
        ("fold_orientation", top.fold_orientation.is_some()),
        ("fold_axis_w", top.fold_axis_w.is_some()),
        ("fold_norm", top.fold_norm.is_some()),
        ("fold_normalisation", top.fold_normalisation.is_some()),
        ("fold_regularisation", top.fold_regularisation.is_some()),
    ]
    .into_iter()
    .filter(|(_, given)| *given)
    .map(|(key, _)| format!("the setting {key} of {feature} has no effect; use fold_weights.{key}"))
    .collect();
    let given = top.fold_weights.as_ref();
    let get = |f: fn(&crate::recipe::FoldWeights) -> Option<f64>| given.and_then(f);
    let normalisation = get(|w| w.fold_normalisation).unwrap_or(1.0);
    let fold_norm = get(|w| w.fold_norm).unwrap_or(-1.0);
    let regularisation = given.and_then(|w| w.fold_regularisation);
    let sample_rule = given.and_then(|w| w.sample_rule);
    let (norm, regularisation, sample_rule) = match order {
        Order::P1 => {
            if sample_rule.is_some() {
                return Err(error(
                    "the fold weight sample_rule is not supported by P1".to_string(),
                ));
            }
            (
                fold_norm * normalisation,
                Some(regularisation.unwrap_or([0.1, 0.01, 0.01])),
                BuildSampleRule::Gauss4,
            )
        }
        Order::P2 => {
            if regularisation.is_some() {
                return Err(error(
                    "the fold weight fold_regularisation is not supported by P2Fold".to_string(),
                ));
            }
            let rule = match sample_rule.unwrap_or(SampleRule::Gauss4) {
                SampleRule::Centroid => BuildSampleRule::Centroid,
                SampleRule::Gauss4 => BuildSampleRule::Gauss4,
            };
            (fold_norm, None, rule)
        }
    };
    let alignment = match given.and_then(|w| w.dgz_alignment) {
        None | Some(DgzAlignment::Warn) => Alignment::Warn,
        Some(DgzAlignment::None) => Alignment::None,
        Some(DgzAlignment::Correct) => Alignment::Correct,
    };
    let weights = FoldWeights {
        orientation: Some(get(|w| w.fold_orientation).unwrap_or(10.0)),
        axis: Some(get(|w| w.fold_axis_w).unwrap_or(10.0)),
        normalisation: Some(normalisation),
        norm,
        regularisation,
        alignment,
        sample_rule,
    };
    Ok((weights, warnings))
}

/// Move the normal rows to the gradient table, as Python does when the normalisation weight
/// is 0 (`_normalisation_constrained`). The rows have the same 7 columns.
// No code calls this function until the fold instructions are built.
#[allow(dead_code)]
pub(crate) fn normals_to_gradients(data: &mut Data) {
    let normal: Table = std::mem::take(&mut data.normal);
    if normal.values.is_empty() {
        data.normal = normal;
        return;
    }
    data.gradient.cols = normal.cols;
    data.gradient.values.extend(normal.values);
    data.normal.cols = normal.cols;
}

/// Return the error of a setting that is not valid.
fn invalid_setting(feature: &str, reason: String) -> ModelError {
    ModelError::Instructions {
        feature: feature.to_string(),
        reason,
    }
}

/// The instructions of a fold frame: 3 jobs with targets `Target::Feature(slots[c])`.
///
/// The result is the instructions and the number of excluded data rows. `faults` is the chain
/// and the chain indices of the faults of the frame, in restore order. The data rows stay raw:
/// `build_features` restores them. A name that the recipe does not have gives `UnknownFeature`.
/// A feature that is not a fold frame gives `UnsupportedEvents`. A setting or a datum that the
/// engine cannot use gives `Instructions`.
// No code calls this function until the models build fold frames.
#[allow(dead_code)]
pub(crate) fn frame_instructions(
    def: &Definition,
    frame: &str,
    slots: [usize; 3],
    faults: Option<(&FaultChain, &[usize])>,
) -> Result<(FoldInstructions, usize), ModelError> {
    let restore: Vec<usize> = faults.map_or_else(Vec::new, |(_chain, order)| order.to_vec());
    let model = &def.recipe().model;
    let feature = model
        .features
        .iter()
        .flatten()
        .find(|f| f.name() == frame)
        .ok_or_else(|| ModelError::UnknownFeature {
            name: frame.to_string(),
        })?;
    let (Feature::FoldFrame(_), Some(keys)) = (feature, fold_keys(feature)) else {
        return Err(ModelError::UnsupportedEvents {
            events: vec![frame.to_string()],
        });
    };
    let error = |reason: String| invalid_setting(frame, reason);
    let mut shared = keys.shared;
    shared.model_position_tolerance = model.position_tolerance.is_some();
    let checked = check_shared(frame, &shared)?;
    let order = checked.order;
    let weights = checked.weights;
    let nelements = checked.nelements;
    let buffer = shared.buffer.unwrap_or(FOLD_BUFFER);
    let mut orthogonality = keys.frame.expect("a fold frame has orthogonality settings");
    if order.is_none() && orthogonality.sample_rule.is_some() {
        return Err(error(
            "the setting orthogonal_sample_rule is not supported".to_string(),
        ));
    }
    if orthogonality.step < 1 {
        return Err(error(
            "the setting step is not valid: it must be 1 or more".to_string(),
        ));
    }
    let weight_settings = [
        ("w1", orthogonality.w1),
        ("w2", orthogonality.w2),
        ("w3", orthogonality.w3),
    ];
    if let Some((name, v)) = weight_settings.iter().find(|(_, v)| !v.is_finite()) {
        return Err(error(format!("the setting {name} = {v} is not valid")));
    }
    let regularisation: [f64; 3] = match keys.regularisation[..] {
        [a, b, c] => [a, b, c],
        _ => [1.0; 3],
    };

    // The support. Python grows the box of a fold kind twice (factory, then interpolator
    // factory).
    let bbox = &model.bounding_box;
    let transform = RigidTransform::from_optional(bbox.local_origin, bbox.local_rotation)?;
    let support_error = |e: ModelError| {
        error(format!(
            "the support (nelements = {nelements}, buffer = {buffer}): {e}"
        ))
    };
    let grid =
        fold_support_geometry(bbox, buffer, 0.2, nelements, faults).map_err(support_error)?;

    // The tables of the 3 coordinates.
    let data = def.prepared_data(frame)?;
    if data.rows == 0 {
        return Err(error("no data".to_string()));
    }
    let mut excluded = 0;
    let mut tables = Vec::with_capacity(3);
    for c in 0..3 {
        let (table, n) = data_tables(frame, &coordinate_rows(&data, c), transform.as_ref())?;
        excluded += n;
        tables.push(table);
    }
    let has_data: [bool; 3] = std::array::from_fn(|c| {
        let t = &tables[c];
        [
            &t.value,
            &t.gradient,
            &t.normal,
            &t.tangent,
            &t.interface,
            &t.inequality,
            &t.inequality_pairs,
        ]
        .iter()
        .any(|t| !t.values.is_empty())
    });
    // A coordinate 1 or 2 with no data has one value row 0 at a node near the middle.
    for c in 1..3 {
        if !has_data[c] {
            let node: Vec<f64> = (0..3)
                .map(|k| grid.origin[k] + (grid.nsteps[k] / 2) as f64 * grid.step_vector[k])
                .chain([0.0, 1.0])
                .collect();
            tables[c].value = Table {
                cols: 5,
                values: node,
            };
        }
    }

    // The orthogonal rows.
    orthogonality.scale = (0..3)
        .map(|k| (bbox.maximum[k] - bbox.origin[k]) / bbox.nsteps[k] as f64)
        .fold(f64::INFINITY, f64::min)
        / 10.0;
    let reference = |c: usize| Reference::Feature(slots[c]);
    let (mesh, mut orthogonal): (Option<MeshFrame>, [Vec<Orthogonal>; 3]) = match order {
        None => {
            let sampled = cell_centres(&grid, orthogonality.step);
            let orthogonal = frame_pairs(has_data, &orthogonality).map(|pairs| {
                pairs
                    .into_iter()
                    .map(|(r, weight)| Orthogonal {
                        reference: reference(r),
                        points: sampled.clone(),
                        weight,
                        scale: orthogonality.scale,
                    })
                    .collect()
            });
            (None, orthogonal)
        }
        Some(order) => {
            let made = mesh_frame(&grid, order, transform, has_data, &orthogonality, reference)
                .map_err(support_error)?;
            let orthogonal = made.orthogonal.clone();
            (Some(made), orthogonal)
        }
    };

    // The settings of the solver, as for a foliation.
    let nodes = mesh
        .as_ref()
        .map_or_else(|| grid.nsteps.iter().product(), |m| m.support.nodes().len());
    let kwargs = shared.solver_kwargs;
    let solver_settings = solve_settings(kwargs, shared.tol, bbox, order, nodes);

    let mut jobs = Vec::with_capacity(3);
    for (c, table) in tables.into_iter().enumerate() {
        let (mut inputs, mesh_job, job_grid) = match &mesh {
            Some(m) => {
                let inputs = mesh_inputs(frame, &table)?;
                let job = MeshJob {
                    support: m.support.clone(),
                    extra: m.extra.clone(),
                    weights: MeshWeights {
                        cgw: regularisation[c],
                        cpw: weights.cpw,
                        npw: weights.npw,
                        gpw: weights.gpw,
                        tpw: weights.tpw,
                        steepness: 0.01,
                        quadrature_points: None,
                    },
                    fold: None,
                };
                // Python gives this grid to each mesh job. The mesh is the support.
                let placeholder = StructuredGrid3D::new([0.0; 3], [2; 3], [1.0; 3]);
                (inputs, Some(job), placeholder)
            }
            None => (
                grid_inputs(frame, &table, &grid, &weights, regularisation[c])?,
                None,
                grid,
            ),
        };
        inputs.ridge_factor = Some(1e-8);
        inputs.settings = solver_settings.clone();
        jobs.push(Job {
            target: Target::Feature(slots[c]),
            name: format!("{frame}__{c}"),
            grid: job_grid,
            frame: transform,
            order: restore.clone(),
            vector_order: restore.clone(),
            data: table,
            inputs,
            orthogonal: std::mem::take(&mut orthogonal[c]),
            equality: Vec::new(),
            warm_start: false,
            feature: Some(FeatureShell {
                order: restore.clone(),
                regions: Vec::new(),
            }),
            mesh: mesh_job,
            data_restored: false,
        });
    }
    let instructions = FoldInstructions {
        jobs,
        fold: None,
        warnings: Vec::new(),
    };
    Ok((instructions, excluded))
}

/// The instructions of a folded foliation (1 slot), of a foliation with a `fold` block (1
/// slot), or of a folded fold frame (3 slots). `view` holds the solved fold frame and
/// `frame_slots` are its 3 slots in `view`.
///
/// The body is not written yet.
// No code calls this function until the fold instructions are built.
#[allow(dead_code)]
pub(crate) fn folded_instructions(
    _def: &Definition,
    _feature: &str,
    _slots: &[usize],
    _view: &ModelSnapshot,
    _frame_slots: [usize; 3],
    _faults: Option<(&FaultChain, &[usize])>,
    _threads: usize,
) -> Result<(FoldInstructions, usize), ModelError> {
    unimplemented!("the instructions of a folded feature are not built yet")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Parse a feature of the recipe from JSON.
    fn feature(text: &str) -> Feature {
        serde_json::from_str(text).expect("feature")
    }

    /// Return the keys of a folded foliation with the settings.
    fn keys_of(settings: &str) -> (Feature, String) {
        let text = format!(
            r#"{{"kind":"folded_foliation","name":"s1","fold_frame":"f","settings":{settings}}}"#
        );
        (feature(&text), "s1".to_string())
    }

    fn weights(settings: &str, order: Order) -> Result<(FoldWeights, Vec<String>), ModelError> {
        let (f, name) = keys_of(settings);
        fold_weights(&name, order, &fold_keys(&f).expect("keys"))
    }

    fn reason(e: ModelError) -> String {
        match e {
            ModelError::Instructions { reason, .. } => reason,
            other => panic!("unexpected error {other:?}"),
        }
    }

    #[test]
    fn dfi_and_p2fold_give_their_order_with_no_warning() {
        let dfi = fold_mesh_order("s1", Some(InterpolatorType::DFI)).unwrap();
        assert_eq!(dfi, (Order::P1, None));
        let p2 = fold_mesh_order("s1", Some(InterpolatorType::P2Fold)).unwrap();
        assert_eq!(p2, (Order::P2, None));
    }

    #[test]
    fn the_other_methods_give_p1_and_the_python_warning() {
        for (method, name) in [
            (Some(InterpolatorType::FDI), "FDI"),
            (Some(InterpolatorType::PLI), "PLI"),
            (Some(InterpolatorType::P1), "P1"),
            (Some(InterpolatorType::P2), "P2"),
            (None, "FDI"),
        ] {
            let (order, warning) = fold_mesh_order("s1", method).unwrap();
            assert_eq!(order, Order::P1);
            let warning = warning.expect("warning");
            assert!(
                warning.contains(name) && warning.contains("to DFI"),
                "{warning}"
            );
        }
    }

    #[test]
    fn a_constant_norm_method_gives_an_error_with_the_feature_and_the_method() {
        for (method, name) in [
            (InterpolatorType::FdiCn, "FDI_CN"),
            (InterpolatorType::P1Cn, "P1_CN"),
        ] {
            let e = fold_mesh_order("s1", Some(method)).unwrap_err();
            assert!(e.to_string().contains("s1"), "{e}");
            assert!(reason(e).contains(name));
        }
    }

    #[test]
    fn the_settings_view_reads_each_kind_of_feature() {
        let (f, _) = keys_of(r#"{"solver":"lu","interpolatortype":"DFI"}"#);
        let keys = fold_keys(&f).unwrap();
        assert!(keys.shared.allow_lu && keys.frame.is_none());
        assert_eq!(keys.method, Some(InterpolatorType::DFI));
        assert_eq!(keys.fold.invert_fold_norm, None);

        let f = feature(
            r#"{"kind":"fold_frame","name":"f","settings":{"regularisation":0.5,"step":4,"w2":0.0}}"#,
        );
        let keys = fold_keys(&f).unwrap();
        assert_eq!(keys.regularisation, vec![0.5; 3]);
        assert!(keys.shared.allow_lu);
        let frame = keys.frame.unwrap();
        assert_eq!(
            (frame.step, frame.w1, frame.w2, frame.w3),
            (4, 1.0, 0.0, 1.0)
        );
        assert!(keys.fold.fold_weights.is_none());

        let f = feature(
            r#"{"kind":"foliation","name":"a","fold":{"fold_frame":"f","settings":{"fold_norm":2.0}},
               "settings":{"solver":"lu","cgw":0.1}}"#,
        );
        let keys = fold_keys(&f).unwrap();
        assert_eq!(keys.fold.fold_norm, Some(2.0));
        assert_eq!(keys.shared.cgw, Some(0.1));
        assert!(keys.shared.allow_lu);

        let f = feature(r#"{"kind":"foliation","name":"a"}"#);
        assert!(fold_keys(&f).is_none());
        let f = feature(r#"{"kind":"folded_fold_frame","name":"g","fold_frame":"f"}"#);
        let keys = fold_keys(&f).unwrap();
        assert_eq!(keys.fold.invert_fold_norm, Some(false));
        assert!(keys.frame.is_some());
    }

    #[test]
    fn the_p1_weights_have_the_python_defaults() {
        let (w, warnings) = weights("{}", Order::P1).unwrap();
        assert!(warnings.is_empty());
        assert_eq!(w.orientation, Some(10.0));
        assert_eq!(w.axis, Some(10.0));
        assert_eq!(w.normalisation, Some(1.0));
        assert_eq!(w.norm, -1.0);
        assert_eq!(w.regularisation, Some([0.1, 0.01, 0.01]));
        assert_eq!(w.alignment, Alignment::Warn);
    }

    #[test]
    fn the_p1_norm_is_the_norm_times_the_normalisation() {
        let (w, _) = weights(
            r#"{"fold_weights":{"fold_norm":-2.0,"fold_normalisation":3.0,"dgz_alignment":"correct"}}"#,
            Order::P1,
        )
        .unwrap();
        assert_eq!(w.norm, -6.0);
        assert_eq!(w.normalisation, Some(3.0));
        assert_eq!(w.alignment, Alignment::Correct);
    }

    #[test]
    fn the_p2_weights_have_no_regularisation_and_the_norm_alone() {
        let (w, _) = weights(
            r#"{"fold_weights":{"fold_norm":-2.0,"fold_normalisation":3.0}}"#,
            Order::P2,
        )
        .unwrap();
        assert_eq!(w.regularisation, None);
        assert_eq!(w.norm, -2.0);
        assert_eq!(w.sample_rule, BuildSampleRule::Gauss4);
        let (w, _) = weights(r#"{"fold_weights":{"sample_rule":"centroid"}}"#, Order::P2).unwrap();
        assert_eq!(w.sample_rule, BuildSampleRule::Centroid);
    }

    #[test]
    fn a_weight_that_the_order_does_not_support_gives_an_error() {
        let e = weights(
            r#"{"fold_weights":{"fold_regularisation":[1,1,1]}}"#,
            Order::P2,
        )
        .unwrap_err();
        assert!(reason(e).contains("fold_regularisation is not supported by P2Fold"));
        let e = weights(r#"{"fold_weights":{"sample_rule":"gauss4"}}"#, Order::P1).unwrap_err();
        assert!(reason(e).contains("sample_rule"));
    }

    #[test]
    fn a_top_level_weight_key_gives_a_warning_and_has_no_effect() {
        let (w, warnings) =
            weights(r#"{"fold_orientation":3.0,"fold_norm":5.0}"#, Order::P1).unwrap();
        assert_eq!(w.orientation, Some(10.0));
        assert_eq!(w.norm, -1.0);
        assert_eq!(
            warnings,
            vec![
                "the setting fold_orientation of s1 has no effect; use fold_weights.fold_orientation",
                "the setting fold_norm of s1 has no effect; use fold_weights.fold_norm",
            ]
        );
    }

    /// Make the definition of a model with 1 fold frame `ff`. `rows` are
    /// `[X, Y, Z, val, nx, ny, nz, gx, gy, gz, coord]`.
    fn frame_definition(rows: &[[Option<f64>; 11]], settings: serde_json::Value) -> Definition {
        use serde_json::json;
        let data: Vec<serde_json::Value> = rows
            .iter()
            .map(|r| {
                let mut row: Vec<serde_json::Value> = r.iter().map(|v| json!(v)).collect();
                row.push(json!("ff"));
                json!(row)
            })
            .collect();
        let recipe = json!({"schema": "LoopStructural.GeologicalModelRecipe", "version": 3,
            "model": {
            "history": [],
            "bounding_box": {"maximum": [10.0, 10.0, 10.0], "nsteps": [5, 5, 5],
                "origin": [0.0, 0.0, 0.0]},
            "data_source": {"kind": "inline", "dataframe": {
                "columns": ["X", "Y", "Z", "val", "nx", "ny", "nz", "gx", "gy", "gz", "coord",
                    "feature_name"],
                "data": data}},
            "features": [{"kind": "fold_frame", "name": "ff", "settings": settings}],
        }});
        let source = crate::test_v3::fault_source(&recipe.to_string());
        Definition::load(source, None).expect("definition")
    }

    /// A row with a position, a value and a coordinate.
    fn value_row(p: [f64; 3], val: f64, coord: f64) -> [Option<f64>; 11] {
        let mut r = [None; 11];
        r[..3].copy_from_slice(&p.map(Some));
        r[3] = Some(val);
        r[10] = Some(coord);
        r
    }

    /// The rows of a frame with data on coordinates 0 and 1 only.
    fn frame_rows() -> Vec<[Option<f64>; 11]> {
        let mut gradient = value_row([5.0, 5.0, 5.0], 0.0, 0.0);
        gradient[7..10].copy_from_slice(&[Some(1.0), Some(0.0), Some(0.0)]);
        vec![
            value_row([2.0, 3.0, 4.0], 1.0, 0.0),
            gradient,
            value_row([4.0, 3.0, 2.0], 2.0, 1.0),
        ]
    }

    #[test]
    fn a_fdi_frame_has_3_jobs_with_the_buffer_and_the_orthogonal_rows() {
        let def = frame_definition(&frame_rows(), serde_json::json!({}));
        let (instructions, excluded) = frame_instructions(&def, "ff", [4, 5, 6], None).unwrap();
        assert_eq!(excluded, 0);
        assert!(instructions.fold.is_none() && instructions.warnings.is_empty());
        let jobs = &instructions.jobs;
        assert_eq!(jobs.len(), 3);
        for (c, job) in jobs.iter().enumerate() {
            assert_eq!(job.name, format!("ff__{c}"));
            assert_eq!(job.target, Target::Feature(4 + c));
            assert!(job.mesh.is_none() && !job.warm_start && !job.data_restored);
            let shell = job.feature.as_ref().expect("shell");
            assert!(shell.order.is_empty() && shell.regions.is_empty());
            assert_eq!(job.inputs.ridge_factor, Some(1e-8));
        }
        // The box 0 to 10 grown by 0.1 and then by 0.2 starts at -3.4.
        for c in 0..3 {
            assert!((jobs[0].grid.origin[c] + 3.4).abs() < 1e-9);
        }
        // Coordinate 0 has no orthogonal row. Coordinate 1 uses coordinate 0 (coordinate 2 has
        // no data). Coordinate 2 has none.
        assert!(jobs[0].orthogonal.is_empty() && jobs[2].orthogonal.is_empty());
        assert_eq!(jobs[1].orthogonal.len(), 1);
        let row = &jobs[1].orthogonal[0];
        assert_eq!(row.reference, Reference::Feature(4));
        assert_eq!(row.weight, 1.0);
        assert!((row.scale - 0.2).abs() < 1e-12, "{}", row.scale);
        // Coordinate 2 has no data: 1 value row 0 at the middle node.
        let value = &jobs[2].data.value;
        assert_eq!(value.cols, 5);
        assert_eq!(&value.values[3..], &[0.0, 1.0]);
        assert_eq!(jobs[1].data.value.values.len(), 5);
        assert_eq!(jobs[0].data.value.values.len(), 10);
        assert_eq!(jobs[0].data.normal.values.len(), 7);
    }

    #[test]
    fn a_pli_frame_has_3_mesh_jobs_with_the_regularisation() {
        let def = frame_definition(
            &frame_rows(),
            serde_json::json!({"interpolatortype": "PLI", "regularisation": [2.0, 3.0, 4.0],
                "step": 5, "w1": 0.5}),
        );
        let (instructions, _) = frame_instructions(&def, "ff", [0, 1, 2], None).unwrap();
        let jobs = &instructions.jobs;
        assert_eq!(jobs.len(), 3);
        for (c, job) in jobs.iter().enumerate() {
            let mesh = job.mesh.as_ref().expect("mesh job");
            assert_eq!(mesh.weights.cgw, [2.0, 3.0, 4.0][c]);
            assert!(mesh.fold.is_none());
            assert_eq!(job.name, format!("ff__{c}"));
        }
        let row = &jobs[1].orthogonal[0];
        assert_eq!(row.reference, Reference::Feature(0));
        assert_eq!(row.weight, 0.5);
        let n = jobs[0].mesh.as_ref().unwrap().support.n_elements();
        assert_eq!(row.points.len(), 3 * n.div_ceil(5));
        assert_eq!(&jobs[2].data.value.values[3..], &[0.0, 1.0]);
    }

    #[test]
    fn a_frame_setting_that_is_not_valid_gives_an_error() {
        for (settings, text) in [
            (
                serde_json::json!({"orthogonal_sample_rule": "centroid"}),
                "orthogonal_sample_rule",
            ),
            (serde_json::json!({"step": 0}), "step"),
            (serde_json::json!({"interpolatortype": "DFI"}), "DFI"),
        ] {
            let def = frame_definition(&frame_rows(), settings);
            let e = frame_instructions(&def, "ff", [0, 1, 2], None).unwrap_err();
            assert!(reason(e).contains(text), "{text}");
        }
    }

    #[test]
    fn normals_move_to_the_gradient_table() {
        let row = |v: f64| vec![0.0, 0.0, 0.0, v, 0.0, 0.0, 1.0];
        let mut data = Data {
            gradient: Table {
                cols: 7,
                values: row(1.0),
            },
            normal: Table {
                cols: 7,
                values: [row(2.0), row(3.0)].concat(),
            },
            ..Default::default()
        };
        normals_to_gradients(&mut data);
        assert!(data.normal.values.is_empty());
        assert_eq!(data.gradient.values.len(), 21);
        assert_eq!(data.gradient.values[10], 2.0);
        let mut empty = Data::default();
        normals_to_gradients(&mut empty);
        assert!(empty.gradient.values.is_empty());
    }
}
