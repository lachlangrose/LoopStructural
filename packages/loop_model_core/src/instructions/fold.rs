//! The instructions of a fold frame and of a folded feature.

use super::NO_SETTINGS;
use super::frame::FrameOrthogonality;
use super::settings::SharedSettings;
use crate::definition::Definition;
use crate::error::ModelError;
use crate::fault::FaultChain;
use crate::model::ModelSnapshot;
use crate::model::build::{
    Alignment, Data, FoldWeights, Job, SampleRule as BuildSampleRule, Table,
};
use crate::model::fold::FoldReport;
use crate::recipe::{
    DgzAlignment, Feature, FoldSettings, FoldedFoldFrameSettings, FoldedFoliationSettings,
    FrameSettings, InterpolatorType, SampleRule, ScalarOrVec3,
};
use loop_common_core::mesh::Order;

/// The default buffer of a fold frame, a folded foliation and a folded fold frame.
// No code uses this constant until the fold instructions are built.
#[allow(dead_code)]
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
// No code calls this function until the fold instructions are built.
#[allow(dead_code)]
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

/// The instructions of a fold frame: 3 jobs with targets `Target::Feature(slots[c])`.
///
/// The body is not written yet.
// No code calls this function until the fold instructions are built.
#[allow(dead_code)]
pub(crate) fn frame_instructions(
    _def: &Definition,
    _frame: &str,
    _slots: [usize; 3],
    _faults: Option<(&FaultChain, &[usize])>,
) -> Result<(FoldInstructions, usize), ModelError> {
    unimplemented!("the instructions of a fold frame are not built yet")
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
