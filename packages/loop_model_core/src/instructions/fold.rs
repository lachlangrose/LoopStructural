//! The instructions of a fold frame and of a folded feature.

use super::NO_SETTINGS;
use super::frame::{
    FrameOrthogonality, MeshFrame, cell_centres, coordinate_rows, frame_pairs, mesh_frame,
};
use super::rows::{data_tables, data_tables_with, grid_inputs, mesh_inputs};
use super::settings::{SharedSettings, check_shared, solve_settings};
use super::support::{fold_p2_support_geometry, fold_support_geometry, mesh_job};
use crate::data::PreparedData;
use crate::definition::Definition;
use crate::error::ModelError;
use crate::fault::FaultChain;
use crate::fold_fit::profile::{ProfileSource, fit_profile};
use crate::fold_fit::{
    axis_rotation_angles, fold_data, intersection_lineations, limb_rotation_angles, mean_lineation,
};
use crate::model::ModelSnapshot;
use crate::model::build::{
    Alignment, Data, FeatureShell, FoldJob, FoldWeights, Job, MeshJob, MeshWeights, Orthogonal,
    Reference, SampleRule as BuildSampleRule, Table, Target,
};
use crate::model::fold::{
    AxisSource, FoldAxis, FoldReport, FoldSpec, ProfileReport, RotationProfile,
};
use crate::model::restore_data::restore_data;
use crate::recipe::{
    BoundingBoxEntry, DgzAlignment, Feature, FoldSettings, FoldedFoldFrameSettings,
    FoldedFoliationSettings, FrameSettings, InterpolatorType, ProfileType, SampleRule,
    ScalarOrVec3, SuppliedProfile,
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
            domain_buffer: s.domain_buffer,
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
            domain_buffer: s.domain_buffer,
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
    domain_buffer: None,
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
    domain_buffer: None,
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
    domain_buffer: None,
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
            domain_buffer: s.domain_buffer,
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
            domain_buffer: s.domain_buffer,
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
                BuildSampleRule::Centroid,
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

/// Check the orthogonality settings of a frame. `fdi` is true if the frame uses a grid.
fn check_orthogonality(
    frame: &str,
    fdi: bool,
    orthogonality: &FrameOrthogonality,
) -> Result<(), ModelError> {
    let error = |reason: String| invalid_setting(frame, reason);
    if fdi && orthogonality.sample_rule.is_some() {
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
    Ok(())
}

/// Return the gradient scale of a fold: the smallest model step divided by 10.
fn model_scale(bbox: &BoundingBoxEntry) -> f64 {
    (0..3)
        .map(|k| (bbox.maximum[k] - bbox.origin[k]) / bbox.nsteps[k] as f64)
        .fold(f64::INFINITY, f64::min)
        / 10.0
}

/// The tables of a frame, the coordinates that have data and the excluded rows of each
/// coordinate.
type FrameTables = (Vec<Data>, [bool; 3], [usize; 3]);

/// Return the data tables of the 3 coordinates of a frame, the coordinates that have data and
/// the count of excluded rows of each coordinate.
fn frame_tables(
    frame: &str,
    data: &PreparedData,
    transform: Option<&RigidTransform>,
    grid: &StructuredGrid3D,
) -> Result<FrameTables, ModelError> {
    let mut excluded = [0; 3];
    let mut tables = Vec::with_capacity(3);
    for (c, slot) in excluded.iter_mut().enumerate() {
        let (mut table, n) = data_tables_with(frame, &coordinate_rows(data, c), transform, true)?;
        // Python (`add_data_to_interpolator`): the gradient rows stay gradient rows if the
        // coordinate has a normal row or 2 different values. Else they become normal rows.
        let mut values: Vec<f64> = table.value.values.chunks(5).map(|r| r[3]).collect();
        values.sort_by(f64::total_cmp);
        values.dedup();
        if table.normal.values.is_empty() && values.len() < 2 {
            let gradient = std::mem::take(&mut table.gradient.values);
            table.normal.values.extend(gradient);
        }
        *slot = n;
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
    Ok((tables, has_data, excluded))
}

/// Return the orthogonal rows of the 3 coordinates of a grid frame (FDI).
fn fdi_orthogonal(
    grid: &StructuredGrid3D,
    has_data: [bool; 3],
    orthogonality: &FrameOrthogonality,
    reference: impl Fn(usize) -> Reference,
) -> [Vec<Orthogonal>; 3] {
    let sampled = cell_centres(grid, orthogonality.step);
    frame_pairs(has_data, orthogonality).map(|pairs| {
        pairs
            .into_iter()
            .map(|(r, weight)| Orthogonal {
                reference: reference(r),
                points: sampled.clone(),
                weight,
                scale: orthogonality.scale,
            })
            .collect()
    })
}

/// The instructions of a fold frame: 3 jobs with targets `Target::Feature(slots[c])`.
///
/// The result is the instructions and the number of excluded data rows. `faults` is the chain
/// and the chain indices of the faults of the frame, in restore order. The data rows stay raw:
/// `build_features` restores them. A name that the recipe does not have gives `UnknownFeature`.
/// A feature that is not a fold frame gives `UnsupportedEvents`. A setting or a datum that the
/// engine cannot use gives `Instructions`.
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
    check_orthogonality(frame, order.is_none(), &orthogonality)?;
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
    let domain = checked.domain_buffer;
    let grid = fold_support_geometry(bbox, buffer, 0.2, nelements, domain, faults)
        .map_err(support_error)?;

    // The tables of the 3 coordinates.
    let data = def.prepared_data(frame)?;
    if data.rows == 0 {
        return Err(error("no data".to_string()));
    }
    let (tables, has_data, rows) = frame_tables(frame, &data, transform.as_ref(), &grid)?;
    let excluded: usize = rows.iter().sum();

    // The orthogonal rows.
    orthogonality.scale = model_scale(bbox);
    let reference = |c: usize| Reference::Feature(slots[c]);
    let (mesh, mut orthogonal): (Option<MeshFrame>, [Vec<Orthogonal>; 3]) = match order {
        None => {
            let orthogonal = fdi_orthogonal(&grid, has_data, &orthogonality, reference);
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

/// Return the rotation profile of a supplied profile.
fn supplied_profile(profile: &SuppliedProfile) -> RotationProfile {
    match *profile {
        SuppliedProfile::FourierSeries(p) => RotationProfile::Fourier {
            c0: p.c0,
            c1: p.c1,
            c2: p.c2,
            w: p.w,
        },
        SuppliedProfile::Trigonometric(p) => RotationProfile::Trigonometric {
            origin: p.origin,
            wavelength: p.wavelength,
            min: p.inflectionpointangle_min,
            max: p.inflectionpointangle_max,
        },
    }
}

/// The keys of one rotation profile of a folded feature.
struct ProfileKeys {
    /// The type of the fitted profile.
    kind: ProfileType,
    /// The wavelength key.
    wavelength: Option<f64>,
    /// The key that switches the S-variogram on.
    calculate: bool,
    /// The profile for messages: "limb" or "axis".
    which: &'static str,
    /// The name of the wavelength key for messages.
    key: &'static str,
}

/// Fit one rotation profile and return its report. A fit that fails to converge gives a
/// warning. A guess that cannot be made gives `Instructions`.
fn fitted_profile(
    feature: &str,
    keys: &ProfileKeys,
    coordinate: Vec<f64>,
    angles: Vec<f64>,
    warnings: &mut Vec<String>,
) -> Result<ProfileReport, ModelError> {
    let fit = fit_profile(
        keys.kind,
        &coordinate,
        &angles,
        keys.wavelength,
        keys.calculate,
    )
    .map_err(|e| {
        invalid_setting(
            feature,
            format!(
                "the fit of the {} profile cannot start: {e} (key {})",
                keys.which, keys.key
            ),
        )
    })?;
    if !fit.converged {
        warnings.push(format!(
            "the fit of the {} profile of {feature} failed; the first guess is kept",
            keys.which
        ));
    }
    Ok(ProfileReport {
        source: ProfileSource::Fitted {
            converged: fit.converged,
        },
        profile: fit.profile,
        angles,
        coordinate,
        svariogram: fit.svariogram,
    })
}

/// Return the report of a supplied profile with the angles and the coordinate at the data.
fn supplied_report(
    profile: &SuppliedProfile,
    coordinate: Vec<f64>,
    angles: Vec<f64>,
) -> ProfileReport {
    ProfileReport {
        source: ProfileSource::Supplied,
        profile: supplied_profile(profile),
        angles,
        coordinate,
        svariogram: None,
    }
}

/// The instructions of a folded foliation (1 slot), of a foliation with a `fold` block (1
/// slot), or of a folded fold frame (3 slots). `view` holds the solved fold frame and
/// `frame_slots` are its 3 slots in `view`.
///
/// The result is the instructions and the number of excluded data rows. The job data are
/// restored through the faults here; the angles and the fit use the raw data. A name that the
/// recipe does not have gives `UnknownFeature`. A foliation with a `frame` block gives
/// `Blocked`. Other features give `UnsupportedEvents`. A setting, a datum or a fit that the
/// engine cannot use gives `Instructions`.
pub(crate) fn folded_instructions(
    def: &Definition,
    feature: &str,
    slots: &[usize],
    view: &ModelSnapshot,
    frame_slots: [usize; 3],
    faults: Option<(&FaultChain, &[usize])>,
    threads: usize,
) -> Result<(FoldInstructions, usize), ModelError> {
    let model = &def.recipe().model;
    let entry = model
        .features
        .iter()
        .flatten()
        .find(|f| f.name() == feature)
        .ok_or_else(|| ModelError::UnknownFeature {
            name: feature.to_string(),
        })?;
    let unsupported = || ModelError::UnsupportedEvents {
        events: vec![feature.to_string()],
    };
    let (frame_name, folded_frame) = match entry {
        Feature::FoldedFoliation(e) => (e.fold_frame.as_str(), false),
        Feature::FoldedFoldFrame(e) => (e.fold_frame.as_str(), true),
        Feature::Foliation(e) => match (&e.frame, &e.fold) {
            (Some(_), _) => {
                return Err(ModelError::Blocked {
                    features: vec![feature.to_string()],
                });
            }
            (None, Some(block)) => (block.fold_frame.as_str(), false),
            (None, None) => return Err(unsupported()),
        },
        _ => return Err(unsupported()),
    };
    let keys = fold_keys(entry).ok_or_else(unsupported)?;
    let error = |reason: String| invalid_setting(feature, reason);
    if slots.len() != if folded_frame { 3 } else { 1 } {
        return Err(error(format!("the feature has {} slots", slots.len())));
    }
    let restore: Vec<usize> = faults.map_or_else(Vec::new, |(_chain, order)| order.to_vec());

    // The method and the weights.
    let (order, method_warning) = fold_mesh_order(feature, keys.method)?;
    let mut warnings: Vec<String> = method_warning.into_iter().collect();
    let (fold_weights, weight_warnings) = fold_weights(feature, order, &keys)?;
    warnings.extend(weight_warnings);
    let mut shared = keys.shared;
    shared.method = match order {
        Order::P1 => InterpolatorType::PLI,
        Order::P2 => InterpolatorType::P2,
    };
    shared.model_position_tolerance = model.position_tolerance.is_some();
    let checked = check_shared(feature, &shared)?;
    let nelements = checked.nelements;
    let weights = checked.weights;
    let mut orthogonality = keys.frame;
    if let Some(o) = &orthogonality {
        check_orthogonality(feature, true, o)?;
    }
    let regularisation: [f64; 3] = match keys.regularisation[..] {
        [a, b, c] if folded_frame => [a, b, c],
        _ => [1.0; 3],
    };

    // The data. A folded fold frame uses the rows of coordinate 0 for the fold.
    let all = def.prepared_data(feature)?;
    if all.rows == 0 {
        return Err(error("no data".to_string()));
    }
    let bbox = &model.bounding_box;
    let transform = RigidTransform::from_optional(bbox.local_origin, bbox.local_rotation)?;
    let fold_rows = if folded_frame {
        coordinate_rows(&all, 0)
    } else {
        all.clone()
    };
    let raw = fold_data(&fold_rows);

    // The fold frame must have a value at the data points.
    let point_column = |name: &str| -> &[f64] {
        fold_rows
            .columns
            .iter()
            .find(|(n, _)| *n == name)
            .map_or(&[], |(_, v)| v.as_slice())
    };
    let [px, py, pz] = ["X", "Y", "Z"].map(point_column);
    let data_points: Vec<[f64; 3]> = (0..fold_rows.rows).map(|i| [px[i], py[i], pz[i]]).collect();
    for (c, slot) in frame_slots.iter().take(2).enumerate() {
        let has_value = view
            .feature_values(*slot, &data_points, threads)
            .is_ok_and(|v| v.iter().any(|x| x.is_finite()));
        if !has_value {
            return Err(error(format!(
                "the fold frame {frame_name} coordinate {c} has no valid value at the data points"
            )));
        }
    }

    // The tables of coordinate 0 and the restore.
    let (mut table0, mut excluded) = data_tables(feature, &fold_rows, transform.as_ref())?;
    if fold_weights.normalisation == Some(0.0) {
        normals_to_gradients(&mut table0);
    }
    if let Some((chain, order)) = faults {
        table0 = restore_data(chain, &transform, order, order, &table0, threads);
    }

    // The support. Python grows the box of a fold kind twice (factory, then interpolator
    // factory).
    let b1 = shared.buffer.unwrap_or(FOLD_BUFFER);
    let b2 = if folded_frame {
        shared.buffer.unwrap_or(0.2)
    } else {
        0.2
    };
    let support_error = |e: ModelError| {
        error(format!(
            "the support (nelements = {nelements}, buffer = {b1}): {e}"
        ))
    };
    if order == Order::P2 && shared.domain_buffer.is_some() {
        let reason = "the setting domain_buffer is not supported with the method P2";
        return Err(error(reason.to_string()));
    }
    let support = match order {
        Order::P2 => fold_p2_support_geometry(bbox, b1, b2, nelements),
        Order::P1 => fold_support_geometry(bbox, b1, b2, nelements, checked.domain_buffer, faults),
    }
    .map_err(support_error)?;
    let mesh_weights = MeshWeights {
        cgw: checked.cgw.unwrap_or(0.0),
        cpw: weights.cpw,
        npw: weights.npw,
        gpw: weights.gpw,
        tpw: weights.tpw,
        steepness: 0.01,
        quadrature_points: None,
    };
    let mut mesh = mesh_job(&support, order, transform, mesh_weights).map_err(support_error)?;
    // Python searches a P2 fold mesh with buckets.
    if order == Order::P2 {
        mesh.extra.search = std::sync::Arc::new(crate::load::mesh_buckets(&mesh.support));
    }

    // The fold.
    let scale = model_scale(bbox);
    let frame_refs = [
        Reference::Feature(frame_slots[0]),
        Reference::Feature(frame_slots[1]),
    ];
    let given = &keys.fold;
    let mut spec = FoldSpec {
        frame: frame_refs,
        scale: [scale, scale],
        axis: FoldAxis::Constant([0.0; 3]),
        limb: RotationProfile::Fourier {
            c0: 0.0,
            c1: 0.0,
            c2: 0.0,
            w: 1.0,
        },
        invert_norm: given.invert_fold_norm.unwrap_or(false),
    };
    let axis_angles = || {
        axis_rotation_angles(
            view,
            [frame_slots[0], frame_slots[1]],
            [scale, scale],
            &raw,
            threads,
        )
    };
    let axis_source = if let Some(axis) = given.fold_axis {
        spec.axis = FoldAxis::Constant(axis);
        AxisSource::Given(axis)
    } else if given.av_fold_axis.is_some() {
        let lineations = intersection_lineations(view, frame_slots[0], &raw)
            .map_err(|e| error(format!("the fold axis cannot be found: {e}")))?;
        let axis = mean_lineation(&lineations);
        spec.axis = FoldAxis::Constant(axis);
        AxisSource::MeanLineation(axis)
    } else if let Some(profile) = &given.axis_profile {
        let (angles, coordinate) = axis_angles();
        let report = supplied_report(profile, coordinate, angles);
        spec.axis = FoldAxis::Rotation(report.profile.clone());
        AxisSource::Rotation(report)
    } else {
        let (angles, coordinate) = axis_angles();
        let keys = ProfileKeys {
            kind: given
                .axis_profile_type
                .unwrap_or(ProfileType::FourierSeries),
            wavelength: given.axis_wl,
            calculate: given.axis_calculate_wavelength.unwrap_or(true),
            which: "axis",
            key: "axis_wl",
        };
        let report = fitted_profile(feature, &keys, coordinate, angles, &mut warnings)?;
        spec.axis = FoldAxis::Rotation(report.profile.clone());
        AxisSource::Rotation(report)
    };
    if given.axis_profile.is_some() && !matches!(axis_source, AxisSource::Rotation(_)) {
        warnings.push(format!("axis_profile of {feature} has no effect"));
    }
    let (angles, coordinate) = limb_rotation_angles(view, &spec, &raw, threads);
    let limb = if let Some(profile) = &given.limb_profile {
        supplied_report(profile, coordinate, angles)
    } else {
        let keys = ProfileKeys {
            kind: given
                .limb_profile_type
                .unwrap_or(ProfileType::FourierSeries),
            wavelength: given.limb_wl,
            calculate: given.limb_calculate_wavelength.unwrap_or(true),
            which: "limb",
            key: "limb_wl",
        };
        fitted_profile(feature, &keys, coordinate, angles, &mut warnings)?
    };
    spec.limb = limb.profile.clone();
    let fold = FoldReport {
        feature: feature.to_string(),
        frame: frame_name.to_string(),
        axis: axis_source,
        limb,
        invert_norm: spec.invert_norm,
    };
    mesh.fold = Some(FoldJob {
        geometry: spec,
        weights: fold_weights,
    });

    // The job of coordinate 0.
    let nodes = mesh.support.nodes().len();
    let solver_settings =
        solve_settings(shared.solver_kwargs, shared.tol, bbox, Some(order), nodes);
    let mut inputs = mesh_inputs(feature, &table0)?;
    inputs.ridge_factor = Some(1e-8);
    inputs.settings = solver_settings;
    // Python gives this grid to each mesh job. The mesh is the support.
    let placeholder = StructuredGrid3D::new([0.0; 3], [2; 3], [1.0; 3]);
    let mut jobs = vec![Job {
        target: Target::Feature(slots[0]),
        name: if folded_frame {
            format!("{feature}__0")
        } else {
            feature.to_string()
        },
        grid: placeholder,
        frame: transform,
        order: restore.clone(),
        vector_order: restore.clone(),
        data: table0,
        inputs,
        orthogonal: Vec::new(),
        equality: Vec::new(),
        warm_start: false,
        feature: Some(FeatureShell {
            order: restore.clone(),
            regions: Vec::new(),
        }),
        mesh: Some(mesh),
        data_restored: true,
    }];

    // The coordinates 1 and 2 of a folded fold frame are FDI jobs.
    if let Some(mut orthogonality) = orthogonality.take() {
        orthogonality.scale = scale;
        let (tables, has_data, rows) = frame_tables(feature, &all, transform.as_ref(), &support)?;
        // Coordinate 0 has its excluded rows already. Add those of the coordinates 1 and 2.
        excluded += rows[1] + rows[2];
        let reference = |c: usize| Reference::Feature(slots[c]);
        let mut orthogonal = fdi_orthogonal(&support, has_data, &orthogonality, reference);
        let nodes = support.nsteps.iter().product();
        let mut solver_settings =
            solve_settings(shared.solver_kwargs, shared.tol, bbox, None, nodes);
        // Python gives the tolerance to an FDI member of a fold frame only if the recipe has it.
        if shared.tol.is_none() {
            solver_settings.retain(|(name, _)| name != "tol");
        }
        for (c, table) in tables.into_iter().enumerate().skip(1) {
            let mut inputs = grid_inputs(feature, &table, &support, &weights, regularisation[c])?;
            inputs.ridge_factor = Some(1e-8);
            inputs.settings = solver_settings.clone();
            jobs.push(Job {
                target: Target::Feature(slots[c]),
                name: format!("{feature}__{c}"),
                grid: support,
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
                mesh: None,
                data_restored: false,
            });
        }
    }
    let instructions = FoldInstructions {
        jobs,
        fold: Some(fold),
        warnings,
    };
    Ok((instructions, excluded))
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

    /// Split the rows `[X, Y, Z, val, nx, ny, nz, gx, gy, gz, coord]` into table rows
    /// `[X, Y, Z, val, vx, vy, vz, vector_type, coord]`. A row with two sets gives two rows.
    fn split_rows(r: &[Option<f64>; 11]) -> Vec<Vec<serde_json::Value>> {
        let make = |val: Option<f64>, v: &[Option<f64>], kind: serde_json::Value| {
            let mut row: Vec<serde_json::Value> =
                r[..3].iter().map(|c| serde_json::json!(c)).collect();
            row.push(serde_json::json!(val));
            row.extend(v.iter().map(|c| serde_json::json!(c)));
            row.push(kind);
            row.push(serde_json::json!(r[10]));
            row
        };
        let mut rows = Vec::new();
        let mut val = r[3];
        for (range, kind) in [(4..7, "normal"), (7..10, "gradient")] {
            if r[range.clone()].iter().any(Option::is_some) {
                rows.push(make(val.take(), &r[range], serde_json::json!(kind)));
            }
        }
        if rows.is_empty() {
            rows.push(make(val, &[None; 3], serde_json::Value::Null));
        }
        rows
    }

    /// Make the definition of a model with 1 fold frame `ff`. `rows` are
    /// `[X, Y, Z, val, nx, ny, nz, gx, gy, gz, coord]`.
    fn frame_definition(rows: &[[Option<f64>; 11]], settings: serde_json::Value) -> Definition {
        use serde_json::json;
        let data: Vec<serde_json::Value> = rows
            .iter()
            .flat_map(split_rows)
            .map(|mut row| {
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
                "columns": ["X", "Y", "Z", "val", "vx", "vy", "vz", "vector_type",
                    "coord", "feature_name"],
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
        for origin in &jobs[0].grid.origin {
            assert!((origin + 3.4).abs() < 1e-9);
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
        // Coordinate 0 has 2 different values (1 and 0), so Python keeps its gradient row as a
        // gradient row (`add_data_to_interpolator`, `_geological_feature_builder.py:292`).
        assert!(jobs[0].data.normal.values.is_empty());
        assert_eq!(jobs[0].data.gradient.values.len(), 7);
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

    /// The tolerance of the number checks.
    const TOL: f64 = 1e-9;

    /// Make a snapshot with a plane fold frame: coordinate 0 is `x + 0.5 y`, coordinate 1 is
    /// `z`, coordinate 2 is `y`.
    fn plane_view() -> ModelSnapshot {
        use crate::fault::{BlockSettings, Extension, GridField};
        use crate::mesh::field::SupportField;
        use crate::model::Feature as ModelFeature;
        use loop_common_core::bbox::BoundingBox;
        const N: usize = 11;
        let field = |f: fn(f64, f64, f64) -> f64| {
            let mut values = Vec::new();
            for k in 0..N {
                for j in 0..N {
                    for i in 0..N {
                        values.push(f(i as f64 - 5.0, j as f64 - 5.0, k as f64 - 5.0));
                    }
                }
            }
            Some(std::sync::Arc::new(ModelFeature {
                name: "frame".into(),
                field: SupportField::Grid(GridField {
                    grid: StructuredGrid3D::new([-5.0; 3], [N; 3], [1.0; 3]),
                    frame: None,
                    data: values.into(),
                }),
                order: vec![],
                regions: vec![],
            }))
        };
        ModelSnapshot {
            chain: FaultChain {
                faults: vec![],
                block: BlockSettings {
                    side_epsilon: 1e-9,
                    extension: Extension::Smooth,
                    exact: 0.25,
                    limit: 0.5,
                    step: 1e-3,
                },
            },
            features: vec![
                field(|x, y, _| x + 0.5 * y),
                field(|_, _, z| z),
                field(|_, y, _| y),
            ],
            groups: std::sync::Arc::new(vec![]),
            bounds: BoundingBox {
                origin: [-5.0; 3],
                maximum: [5.0; 3],
            },
            basement: None,
        }
    }

    /// The columns of the data of a folded foliation.
    const COLUMNS: &str = r#"["X","Y","Z","vx","vy","vz","coord"]"#;

    /// Rows of orientation data (a bedding that dips with the position) of coordinate `c`.
    fn orientation_rows(coord: f64, shift: f64) -> String {
        let rows: Vec<String> = (0..8)
            .map(|i| {
                let t = i as f64 * 0.5 - 2.0;
                format!(
                    "[{},{},{},{},{},{},{}]",
                    t + shift,
                    0.3 * t,
                    1.0 - 0.2 * t,
                    0.2 * t.sin(),
                    0.1,
                    1.0,
                    coord
                )
            })
            .collect();
        rows.join(",")
    }

    /// Make a definition with the fold frame `f` and one folded feature `feature` (JSON text of
    /// the entry without the data) with the rows.
    fn folded_definition(kind: &str, settings: &str, rows: &str) -> Definition {
        let text = format!(
            r#"{{"schema":"LoopStructural.GeologicalModelRecipe","version":3,"model":{{
            "bounding_box":{{"origin":[-5,-5,-5],"maximum":[5,5,5],"nsteps":[11,11,11]}},
            "history":[],
            "features":[
              {{"kind":"fold_frame","name":"f"}},
              {{"kind":"{kind}","name":"s0","fold_frame":"f","settings":{settings},
               "data_source":{{"kind":"inline","dataframe":{{
               "columns":{COLUMNS},"data":[{rows}]}}}}}}]}}}}"#
        );
        let recipe = crate::history::parse_history(&text, false).expect("recipe");
        Definition::load(recipe, None).expect("definition")
    }

    /// The instructions of `s0` with the settings on the plane frame.
    fn folded(settings: &str) -> Result<(FoldInstructions, usize), ModelError> {
        let def = folded_definition("folded_foliation", settings, &orientation_rows(0.0, 0.0));
        folded_instructions(&def, "s0", &[7], &plane_view(), [0, 1, 2], None, 1)
    }

    const SUPPLIED_LIMB: &str =
        r#""limb_profile":{"type":"FOURIER_SERIES","c0":0.1,"c1":0.2,"c2":0.3,"w":6.0}"#;

    #[test]
    fn a_folded_foliation_has_one_mesh_job_with_the_fold() {
        let settings =
            format!(r#"{{"fold_axis":[0,1,0],{SUPPLIED_LIMB},"interpolatortype":"DFI"}}"#);
        let (instructions, excluded) = folded(&settings).unwrap();
        assert_eq!(excluded, 0);
        assert!(
            instructions.warnings.is_empty(),
            "{:?}",
            instructions.warnings
        );
        let [job] = &instructions.jobs[..] else {
            panic!("one job");
        };
        assert_eq!(job.name, "s0");
        assert_eq!(job.target, Target::Feature(7));
        assert!(job.data_restored && !job.warm_start);
        assert_eq!(job.inputs.ridge_factor, Some(1e-8));
        let mesh = job.mesh.as_ref().expect("mesh job");
        assert_eq!(mesh.weights.cgw, 0.0);
        assert_eq!(mesh.weights.steepness, 0.01);
        let fold = mesh.fold.as_ref().expect("fold job");
        assert_eq!(
            fold.geometry.frame,
            [Reference::Feature(0), Reference::Feature(1)]
        );
        assert!((fold.geometry.scale[0] - 10.0 / 11.0 / 10.0).abs() < TOL);
        assert_eq!(fold.geometry.axis, FoldAxis::Constant([0.0, 1.0, 0.0]));
        assert_eq!(fold.weights.orientation, Some(10.0));
        // The box -5 to 5 grown by 0.1 and then by 0.2 starts at -8.4.
        let nodes = mesh.support.nodes();
        let low = nodes.iter().map(|n| n[0]).fold(f64::INFINITY, f64::min);
        assert!((low + 8.4).abs() < 1e-6, "{low}");
        // The orientation rows are normal rows.
        assert_eq!(job.data.normal.values.len(), 8 * 7);
        let report = instructions.fold.expect("report");
        assert_eq!(
            (report.feature.as_str(), report.frame.as_str()),
            ("s0", "f")
        );
        assert_eq!(report.axis, AxisSource::Given([0.0, 1.0, 0.0]));
        assert!(!report.invert_norm);
        assert_eq!(report.limb.source, ProfileSource::Supplied);
        assert_eq!(report.limb.angles.len(), 8);
        assert_eq!(report.limb.coordinate.len(), 8);
        assert!(report.limb.svariogram.is_none());
        assert_eq!(
            report.limb.profile,
            RotationProfile::Fourier {
                c0: 0.1,
                c1: 0.2,
                c2: 0.3,
                w: 6.0
            }
        );
        assert_eq!(fold.geometry.limb, report.limb.profile);
    }

    #[test]
    fn the_method_change_warning_is_given() {
        let settings = format!(r#"{{"fold_axis":[0,1,0],{SUPPLIED_LIMB}}}"#);
        let (instructions, _) = folded(&settings).unwrap();
        assert_eq!(instructions.warnings.len(), 1);
        assert!(instructions.warnings[0].contains("FDI"));
    }

    #[test]
    fn a_zero_normalisation_moves_the_normal_rows_to_the_gradient_table() {
        let settings = format!(
            r#"{{"fold_axis":[0,1,0],{SUPPLIED_LIMB},"interpolatortype":"DFI",
               "fold_weights":{{"fold_normalisation":0.0}}}}"#
        );
        let (instructions, _) = folded(&settings).unwrap();
        let job = &instructions.jobs[0];
        assert!(job.data.normal.values.is_empty());
        assert_eq!(job.data.gradient.values.len(), 8 * 7);
        let fold = job.mesh.as_ref().unwrap().fold.as_ref().unwrap();
        assert_eq!(fold.weights.normalisation, Some(0.0));
        assert_eq!(fold.weights.norm, 0.0);
    }

    #[test]
    fn the_mean_lineation_is_the_axis_with_av_fold_axis() {
        let settings =
            format!(r#"{{"av_fold_axis":true,{SUPPLIED_LIMB},"interpolatortype":"DFI"}}"#);
        let (instructions, _) = folded(&settings).unwrap();
        let report = instructions.fold.unwrap();
        let AxisSource::MeanLineation(axis) = report.axis else {
            panic!("mean lineation");
        };
        assert!(axis.iter().all(|a| a.is_finite()));
        let job = &instructions.jobs[0];
        let fold = job.mesh.as_ref().unwrap().fold.as_ref().unwrap();
        assert_eq!(fold.geometry.axis, FoldAxis::Constant(axis));
    }

    #[test]
    fn a_supplied_axis_profile_is_not_fitted_and_a_given_axis_ignores_it() {
        let axis = r#""axis_profile":{"type":"FOURIER_SERIES","c0":0.0,"c1":0.1,"c2":0.2,"w":4.0}"#;
        let settings = format!(r#"{{{axis},{SUPPLIED_LIMB},"interpolatortype":"DFI"}}"#);
        let (instructions, _) = folded(&settings).unwrap();
        let report = instructions.fold.unwrap();
        let AxisSource::Rotation(profile) = report.axis else {
            panic!("rotation");
        };
        assert_eq!(profile.source, ProfileSource::Supplied);
        assert!(instructions.warnings.is_empty());

        let settings =
            format!(r#"{{{axis},"fold_axis":[1,0,0],{SUPPLIED_LIMB},"interpolatortype":"DFI"}}"#);
        let (instructions, _) = folded(&settings).unwrap();
        assert_eq!(
            instructions.warnings,
            vec!["axis_profile of s0 has no effect".to_string()]
        );
        assert_eq!(
            instructions.fold.unwrap().axis,
            AxisSource::Given([1.0, 0.0, 0.0])
        );
    }

    #[test]
    fn the_profiles_are_fitted_with_the_given_wavelengths() {
        let settings = r#"{"axis_wl":5.0,"axis_calculate_wavelength":false,
            "limb_wl":6.0,"limb_calculate_wavelength":false,"interpolatortype":"DFI"}"#;
        let (instructions, _) = folded(settings).unwrap();
        let report = instructions.fold.unwrap();
        let AxisSource::Rotation(axis) = report.axis else {
            panic!("rotation");
        };
        for profile in [&axis, &report.limb] {
            assert!(matches!(profile.source, ProfileSource::Fitted { .. }));
            assert!(profile.svariogram.is_none());
            assert_eq!(profile.angles.len(), 8);
        }
        let RotationProfile::Fourier { w, .. } = report.limb.profile else {
            panic!("fourier");
        };
        assert!(w.is_finite() && w > 0.0, "{w}");
        // A fit that does not converge gives a warning and keeps the guess.
        let failed = matches!(
            report.limb.source,
            ProfileSource::Fitted { converged: false }
        );
        let warned = instructions
            .warnings
            .iter()
            .any(|w| w.contains("limb profile of s0"));
        assert_eq!(failed, warned);
    }

    #[test]
    fn no_data_for_the_fit_keeps_the_guess_with_a_warning() {
        let def = folded_definition(
            "folded_foliation",
            r#"{"fold_axis":[0,1,0],"limb_wl":6.0,"limb_calculate_wavelength":false,
               "interpolatortype":"DFI"}"#,
            r#"[0.0,0.0,0.0,null,null,null,0.0],[1.0,1.0,1.0,0.0,0.0,1.0,0.0]"#,
        );
        let (instructions, _) =
            folded_instructions(&def, "s0", &[7], &plane_view(), [0, 1, 2], None, 1).unwrap();
        let guess = instructions
            .warnings
            .iter()
            .any(|w| w.contains("first guess is kept"));
        let report = instructions.fold.unwrap();
        // One normal row gives one angle; the fit has 4 unknowns and fails.
        assert!(
            guess
                || matches!(
                    report.limb.source,
                    ProfileSource::Fitted { converged: true }
                )
        );
    }

    #[test]
    fn a_fit_that_cannot_start_names_the_profile_and_the_key() {
        let mut warnings = Vec::new();
        let keys = ProfileKeys {
            kind: ProfileType::FourierSeries,
            wavelength: Some(-1.0),
            calculate: false,
            which: "limb",
            key: "limb_wl",
        };
        let e =
            fitted_profile("s0", &keys, vec![0.0, 1.0], vec![0.0, 1.0], &mut warnings).unwrap_err();
        let reason = reason(e);
        assert!(
            reason.contains("limb") && reason.contains("limb_wl"),
            "{reason}"
        );
        assert!(reason.contains("the wavelength guess is -1; give the wavelength"));
    }

    #[test]
    fn a_frame_with_no_value_at_the_data_is_an_error() {
        let def = folded_definition(
            "folded_foliation",
            &format!(r#"{{"fold_axis":[0,1,0],{SUPPLIED_LIMB},"interpolatortype":"DFI"}}"#),
            &orientation_rows(0.0, 50_000.0),
        );
        let e =
            folded_instructions(&def, "s0", &[7], &plane_view(), [0, 1, 2], None, 1).unwrap_err();
        assert_eq!(
            reason(e),
            "the fold frame f coordinate 0 has no valid value at the data points"
        );
    }

    #[test]
    fn a_feature_that_is_not_folded_gives_unsupported_events() {
        let def = folded_definition("folded_foliation", "{}", &orientation_rows(0.0, 0.0));
        let e =
            folded_instructions(&def, "f", &[7], &plane_view(), [0, 1, 2], None, 1).unwrap_err();
        assert!(matches!(e, ModelError::UnsupportedEvents { .. }), "{e:?}");
        let e =
            folded_instructions(&def, "x", &[7], &plane_view(), [0, 1, 2], None, 1).unwrap_err();
        assert!(matches!(e, ModelError::UnknownFeature { .. }), "{e:?}");
    }

    #[test]
    fn a_folded_fold_frame_has_3_jobs() {
        let rows = [
            orientation_rows(0.0, 0.0),
            orientation_rows(1.0, 0.1),
            orientation_rows(2.0, 0.2),
        ]
        .join(",");
        let def = folded_definition(
            "folded_fold_frame",
            &format!(r#"{{"fold_axis":[0,1,0],{SUPPLIED_LIMB},"interpolatortype":"DFI"}}"#),
            &rows,
        );
        let (instructions, _) =
            folded_instructions(&def, "s0", &[7, 8, 9], &plane_view(), [0, 1, 2], None, 1).unwrap();
        let jobs = &instructions.jobs;
        assert_eq!(jobs.len(), 3);
        for (c, job) in jobs.iter().enumerate() {
            assert_eq!(job.name, format!("s0__{c}"));
            assert_eq!(job.target, Target::Feature(7 + c));
        }
        assert!(jobs[0].mesh.as_ref().is_some_and(|m| m.fold.is_some()) && jobs[0].data_restored);
        assert!(jobs[1].mesh.is_none() && jobs[2].mesh.is_none());
        assert!(!jobs[1].data_restored);
        assert!(jobs[0].orthogonal.is_empty());
        let row = &jobs[1].orthogonal[0];
        assert_eq!(row.reference, Reference::Feature(7));
        assert_eq!(jobs[2].orthogonal.len(), 1);
        assert_eq!(jobs[2].orthogonal[0].reference, Reference::Feature(7));
        // Only coordinate 0 rows give the fold rows.
        assert_eq!(jobs[0].data.normal.values.len(), 8 * 7);
        // A folded fold frame has a buffer b2 of 0.2: the grid starts at -8.4.
        assert!(
            (jobs[1].grid.origin[0] + 8.4).abs() < 1e-6,
            "{:?}",
            jobs[1].grid.origin
        );
        let fold = jobs[0].mesh.as_ref().unwrap().fold.as_ref().unwrap();
        assert!(!fold.geometry.invert_norm);
    }
}
