//! The fold events and their settings.

use super::*;

/// Copy each listed key of `defaults` into `own`, when `own` does not set the key.
macro_rules! copy_unset {
    ($own:expr, $defaults:expr, [$($key:ident),* $(,)?]) => {
        $(
            if $own.$key.is_none() {
                $own.$key = $defaults.$key.clone();
            }
        )*
    };
}

/// Copy each key of `defaults` that `own` does not set (FR-018).
pub(super) fn merge_fold_settings(own: &mut FoldSettings, defaults: &FoldSettings) {
    copy_unset!(
        own,
        defaults,
        [
            av_fold_axis,
            axis_calculate_wavelength,
            axis_profile,
            axis_profile_type,
            axis_wl,
            fold_axis,
            fold_axis_w,
            fold_norm,
            fold_normalisation,
            fold_orientation,
            fold_regularisation,
            fold_weights,
            invert_fold_norm,
            limb_calculate_wavelength,
            limb_profile,
            limb_profile_type,
            limb_wl,
            svario,
        ]
    );
}

/// The same for the settings of a declared folded foliation.
pub(super) fn merge_into_folded(own: &mut FoldedFoliationSettings, defaults: &FoldSettings) {
    copy_unset!(
        own,
        defaults,
        [
            av_fold_axis,
            axis_calculate_wavelength,
            axis_profile,
            axis_profile_type,
            axis_wl,
            fold_axis,
            fold_axis_w,
            fold_norm,
            fold_normalisation,
            fold_orientation,
            fold_regularisation,
            fold_weights,
            invert_fold_norm,
            limb_calculate_wavelength,
            limb_profile,
            limb_profile_type,
            limb_wl,
            svario,
        ]
    );
}

/// Folded foliation settings that set no key.
pub(super) fn empty_folded_settings() -> FoldedFoliationSettings {
    FoldedFoliationSettings {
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
    }
}

/// Fold the function of each group that is older than a fold event (FR-018).
///
/// `history` is the event list, `groups` and `spans` as in `derive_relations`. A fold
/// event with a frame folds the function of each group whose span ends before the
/// event on a prefix of its domain path. The feature keys win over the defaults of the event.
/// Faults and fold frames are never folded.
pub(super) fn apply_fold_events(
    history: &[HistoryEvent],
    groups: &[HistoryGroup],
    spans: &[(usize, usize)],
    paths: &[Vec<DomainSide>],
    features: &mut [Feature],
) -> Result<(), ModelError> {
    let frames: BTreeSet<String> = features
        .iter()
        .filter(|f| matches!(f, Feature::FoldFrame(_) | Feature::FoldedFoldFrame(_)))
        .map(|f| f.name().to_string())
        .collect();
    let folds: Vec<(usize, &str, Option<&FoldSettings>)> = history
        .iter()
        .enumerate()
        .filter_map(|(i, e)| match e {
            HistoryEvent::Fold(f) => f.frame.as_deref().map(|n| (i, n, f.settings.as_ref())),
            _ => None,
        })
        .collect();
    for &(i, name, _) in &folds {
        if !frames.contains(name) {
            return Err(ModelError::Recipe {
                path: format!("model.history[{i}].frame"),
                reason: format!("the fold frame {name} is not a declared fold frame"),
            });
        }
    }
    for (g, group) in groups.iter().enumerate() {
        let last = spans.get(g).map_or(0, |s| s.1);
        let events: Vec<&(usize, &str, Option<&FoldSettings>)> = folds
            .iter()
            .filter(|e| e.0 > last && acts_on_path(&paths[e.0], &group.path))
            .collect();
        let Some(&&(_, frame, settings)) = events.first() else {
            continue;
        };
        let Some(feature) = features.iter_mut().find(|f| f.name() == group.function) else {
            continue;
        };
        let own_frame = match feature {
            Feature::FoldedFoliation(_) => true,
            Feature::Foliation(e) => e.fold.is_some(),
            _ => continue,
        };
        if !own_frame && events.len() >= 2 {
            let (a, b) = (events[0], events[1]);
            return Err(ModelError::Recipe {
                path: format!("model.history[{}]", a.0),
                reason: format!(
                    "the group {} is older than the fold events {} and {}; give its feature an \
                     explicit fold_frame key",
                    group.name,
                    event_name(history, a.0),
                    event_name(history, b.0)
                ),
            });
        }
        match feature {
            Feature::Foliation(e) => {
                if e.fold.is_none() && e.frame.is_none() {
                    e.fold = Some(FoldBlock {
                        fold_frame: frame.to_string(),
                        settings: settings.cloned(),
                    });
                } else if let (Some(block), Some(defaults)) = (e.fold.as_mut(), settings) {
                    match block.settings.as_mut() {
                        Some(own) => merge_fold_settings(own, defaults),
                        None => block.settings = Some(defaults.clone()),
                    }
                }
            }
            Feature::FoldedFoliation(e) => {
                if let Some(defaults) = settings {
                    merge_into_folded(
                        e.settings.get_or_insert_with(empty_folded_settings),
                        defaults,
                    );
                }
            }
            _ => {}
        }
    }
    Ok(())
}
