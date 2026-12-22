//! The report of the features that an edit affects.

use std::collections::{BTreeMap, BTreeSet};

use crate::data::{DataTarget, RawColumn, RawTable};
use crate::definition::Definition;
use crate::error::ModelError;
use crate::history::resolve::HistoryGroup;
use crate::history::{HistoryEvent, ObservationFilter};
use crate::recipe::Feature;
use crate::relations::Relationship;

/// The effect of an edit on a feature.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// The feature needs a new solve.
    NewSolve,
    /// Only the extent of the feature changes.
    ExtentOnly,
}

/// The features that an edit affects.
#[derive(Debug, Clone, PartialEq)]
pub struct Impact {
    /// The name and the effect of each feature, in build order.
    pub features: Vec<(String, Effect)>,
}

/// Follow the relationships of `def` from the direct effects.
///
/// A feature that uses an affected fault or fold frame (fault, splay, fold)
/// needs a new solve. An abut gives the abutting fault only a new extent. A cut or region of a source that needs a new solve
/// changes only the extent of its target. A removed relationship is not in
/// `def`: its effect is in `direct`. The report is in build order.
///
/// A splay needs a new solve when its main fault changes, except for a change
/// of the displacement, the profile or the steps only.
///
/// `moved`: the faults whose direct effect comes only from an edit of the
/// displacement, the profile or the steps. Their frame does not change.
pub(crate) fn propagate(
    def: &Definition,
    direct: Vec<(String, Effect)>,
    moved: &BTreeSet<String>,
) -> Result<Impact, ModelError> {
    let mut moved = moved.clone();
    let mut effects = BTreeMap::new();
    for (name, effect) in direct {
        raise(&mut effects, &name, effect);
    }
    let relationships = def.relationships();
    let mut changed = true;
    while changed {
        changed = false;
        // An intrusion uses its host. A host with any effect gives it a new solve.
        for feature in def.recipe().model.features.iter().flatten() {
            if let Feature::Intrusion(entry) = feature
                && effects.contains_key(&entry.host)
            {
                let raised = raise(&mut effects, &entry.name, Effect::NewSolve);
                if raised {
                    moved.remove(&entry.name);
                }
                changed |= raised;
            }
        }
        for relationship in &relationships {
            // `uses`: the target needs the source to build.
            let (target, source, uses) = match relationship {
                Relationship::FaultActs { target, fault } => (target, fault, true),
                Relationship::Abut { target, entry } => (target, &entry.fault, true),
                Relationship::Splay { target, host } => (target, host, true),
                Relationship::Folds { target, frame } => (target, frame, true),
                Relationship::Cut { target, entry } => (target, &entry.feature, false),
                Relationship::Region { target, entry } => match &entry.feature {
                    Some(source) => (target, source, false),
                    None => continue,
                },
                // A link of a feature to itself.
                Relationship::UnconformityBase { .. } => continue,
            };
            // An abut gives the abutting fault only a new extent.
            if let Relationship::Abut { target, entry } = relationship {
                if effects.contains_key(&entry.fault) {
                    let raised = raise(&mut effects, target, Effect::ExtentOnly);
                    if raised {
                        moved.remove(target);
                    }
                    changed |= raised;
                }
                continue;
            }
            // A splay uses the frame of its main fault. A moved main fault
            // keeps its frame.
            if let Relationship::Splay { target, host } = relationship {
                let solve = match effects.get(host) {
                    Some(Effect::NewSolve) => true,
                    Some(Effect::ExtentOnly) => !moved.contains(host),
                    None => false,
                };
                if solve {
                    let raised = raise(&mut effects, target, Effect::NewSolve);
                    if raised {
                        moved.remove(target);
                    }
                    changed |= raised;
                }
                continue;
            }
            // A used source is a fault or a fold frame, so a change of its
            // extent only also gives a new solve.
            let effect = match effects.get(source) {
                Some(_) if uses => Effect::NewSolve,
                Some(Effect::NewSolve) => Effect::ExtentOnly,
                _ => continue,
            };
            let raised = raise(&mut effects, target, effect);
            if raised {
                moved.remove(target);
            }
            changed |= raised;
        }
    }
    let features = def
        .build_order()?
        .into_iter()
        .filter_map(|name| effects.remove(&name).map(|effect| (name, effect)))
        .collect();
    Ok(Impact { features })
}

/// Give `name` the effect. `NewSolve` replaces `ExtentOnly`. Return true if
/// the effect of `name` changed.
fn raise(effects: &mut BTreeMap<String, Effect>, name: &str, effect: Effect) -> bool {
    let old = effects.get(name);
    if old == Some(&Effect::NewSolve) || old == Some(&effect) {
        return false;
    }
    effects.insert(name.to_string(), effect);
    true
}

/// Compare the resolved definitions `old` and `new`. Return the direct effects of the change.
///
/// A feature that is new, or that has other settings, `faults`, data or group values, needs a
/// new solve. A feature with other `cut_by` or `regions` only has a new extent. A change of the
/// colour or the name has no effect. A change of the basement gives the lowest group a new
/// solve. `changed_units` holds the units whose
/// observations changed. The list is in the order of the features of `new`.
pub(crate) fn history_effects(
    old: &Definition,
    new: &Definition,
    changed_units: &BTreeSet<String>,
) -> Vec<(String, Effect)> {
    let mut effects = Vec::new();
    for feature in new.recipe().model.features.iter().flatten() {
        let name = feature.name();
        let old_feature = old
            .recipe()
            .model
            .features
            .iter()
            .flatten()
            .find(|f| f.name() == name);
        let effect = match old_feature {
            None => Some(Effect::NewSolve),
            Some(old_feature) => feature_effect(old, new, old_feature, feature, changed_units),
        };
        if let Some(effect) = effect {
            effects.push((name.to_string(), effect));
        }
    }
    effects
}

/// Compare one feature of the old definition with the same feature of the new definition.
fn feature_effect(
    old: &Definition,
    new: &Definition,
    old_feature: &Feature,
    feature: &Feature,
    changed_units: &BTreeSet<String>,
) -> Option<Effect> {
    let name = feature.name();
    if let Feature::Intrusion(_) = feature
        && let Some(unit) = intrusion_unit(new, name)
    {
        let table = |def: &Definition| def.tables.get(&DataTarget::Unit(unit.to_string())).cloned();
        let changed = match (table(old), table(new)) {
            (Some(o), Some(n)) => without_unit_column(&o) != without_unit_column(&n),
            (o, n) => o.is_some() != n.is_some(),
        };
        if changed || changed_units.contains(unit) {
            return Some(Effect::NewSolve);
        }
    }
    let old_group = old.history().groups.iter().find(|g| g.function == name);
    let group = new.history().groups.iter().find(|g| g.function == name);
    match (old_group, group) {
        (Some(old_group), Some(group)) => {
            if group_changed(old, new, old_group, group, changed_units) {
                return Some(Effect::NewSolve);
            }
        }
        (None, None) => {}
        _ => return Some(Effect::NewSolve),
    }
    let (old_core, old_extent) = split(old_feature);
    let (core, extent) = split(feature);
    if old_core != core {
        Some(Effect::NewSolve)
    } else if old_extent != extent {
        Some(Effect::ExtentOnly)
    } else {
        None
    }
}

/// Return the name of the unit of the intrusion feature `feature`: the name of its history event.
pub(crate) fn intrusion_unit<'a>(def: &'a Definition, feature: &str) -> Option<&'a str> {
    def.source.model.history.iter().find_map(|e| match e {
        HistoryEvent::Intrusion(i) if i.feature.as_deref() == Some(feature) => {
            Some(i.name.as_str())
        }
        _ => None,
    })
}

/// Return the feature without its `cut_by`, `regions` and (fault only) `abuts`, and these lists.
fn split(feature: &Feature) -> (Feature, String) {
    let mut core = feature.clone();
    let extent = match &mut core {
        Feature::Foliation(e) => (e.cut_by.take(), e.regions.take(), None),
        Feature::Fault(e) => (e.cut_by.take(), e.regions.take(), e.abuts.take()),
        Feature::DomainFault(e) => (e.cut_by.take(), e.regions.take(), None),
        Feature::FoldFrame(e) => (e.cut_by.take(), e.regions.take(), None),
        Feature::FoldedFoliation(e) => (e.cut_by.take(), e.regions.take(), None),
        Feature::FoldedFoldFrame(e) => (e.cut_by.take(), e.regions.take(), None),
        Feature::Intrusion(e) => (e.cut_by.take(), None, None),
    };
    (core, format!("{extent:?}"))
}

/// Return `true` if a group function needs a new solve.
fn group_changed(
    old: &Definition,
    new: &Definition,
    old_group: &HistoryGroup,
    group: &HistoryGroup,
    changed_units: &BTreeSet<String>,
) -> bool {
    let ids = |g: &HistoryGroup| g.units.iter().map(|u| u.id).collect::<Vec<_>>();
    if ids(old_group) != ids(group)
        || old_group.thicknesses != group.thicknesses
        || old_group.mode != group.mode
        || old_group.forced != group.forced
        || old_group.base_value != group.base_value
        || exclude_of(old, old_group) != exclude_of(new, group)
    {
        return true;
    }
    // The lowest group function also uses the `top` rows of the basement.
    let lowest = |def: &Definition, g: &HistoryGroup| {
        std::ptr::eq(def.history().groups.first().unwrap_or(g), g)
    };
    let basement = lowest(new, group) || lowest(old, old_group);
    let basements: Vec<_> = if basement {
        old.history()
            .basement
            .iter()
            .chain(new.history().basement.iter())
            .collect()
    } else {
        Vec::new()
    };
    let used = old_group.units.iter().chain(&group.units).chain(basements);
    if used.into_iter().any(|u| changed_units.contains(&u.name)) {
        return true;
    }
    if basement && basement_changed(old, new) {
        return true;
    }
    // The unit tables, in the order of the units. A rename changes only the `unit` cells.
    old_group.units.iter().zip(&group.units).any(|(o, n)| {
        let o = old.tables.get(&DataTarget::Unit(o.name.clone()));
        let n = new.tables.get(&DataTarget::Unit(n.name.clone()));
        match (o, n) {
            (Some(o), Some(n)) => without_unit_column(o) != without_unit_column(n),
            (o, n) => o.is_some() != n.is_some(),
        }
    })
}

/// Return `true` if the basement is on in one definition only, or if its table changes.
fn basement_changed(old: &Definition, new: &Definition) -> bool {
    match (&old.history().basement, &new.history().basement) {
        (None, None) => false,
        (Some(o), Some(n)) => {
            let o = old.tables.get(&DataTarget::Unit(o.name.clone()));
            let n = new.tables.get(&DataTarget::Unit(n.name.clone()));
            match (o, n) {
                (Some(o), Some(n)) => without_unit_column(o) != without_unit_column(n),
                (o, n) => o.is_some() != n.is_some(),
            }
        }
        _ => true,
    }
}

/// Return the names and the columns of `table`, without the `unit` column.
fn without_unit_column(table: &RawTable) -> Vec<(&str, &RawColumn)> {
    let columns = table.names.iter().zip(&table.columns);
    columns
        .filter(|(name, _)| *name != "unit")
        .map(|(name, column)| (name.as_str(), column))
        .collect()
}

/// Return the `exclude` filter of a group. The first unit that has a group block holds it.
///
/// Each unit name in the filter is the id of the unit, so a rename does not change the filter.
fn exclude_of(def: &Definition, group: &HistoryGroup) -> Option<ObservationFilter> {
    let blocks = def.source().model.history.iter().filter_map(|e| match e {
        HistoryEvent::Unit(u) if group.units.iter().any(|g| g.name == u.name) => u.group.as_ref(),
        _ => None,
    });
    let mut filter = blocks.into_iter().find_map(|b| b.exclude.clone())?;
    let units = def.history().groups.iter().flat_map(|g| &g.units);
    let units = units.chain(def.history().basement.iter());
    let id_of = |name: &str| {
        let id = units.clone().find(|u| u.name == name).map(|u| u.id);
        id.map_or_else(|| name.to_string(), |id| format!("#{id}"))
    };
    for name in filter.units.iter_mut().flatten() {
        *name = id_of(name);
    }
    for row in filter.rows.iter_mut().flatten() {
        row.unit = row.unit.as_deref().map(id_of);
    }
    Some(filter)
}
