//! The groups of the history: their units, thicknesses and boundaries.

use super::*;

/// A run of units before the group blocks are read.
pub(super) struct RawGroup {
    /// The indexes in the history of the units, oldest first.
    pub(super) units: Vec<usize>,
    /// The domain path of the units.
    pub(super) path: Vec<DomainSide>,
    /// The unconformity below, and its type.
    pub(super) below: Option<(String, ContactType)>,
    /// The unconformity above, and its type.
    pub(super) above: Option<(String, ContactType)>,
}

/// True if the unit `u` starts a new group in the open group `group` with no contact: both
/// group functions have explicit crops of one domain fault, and the crops keep opposite sides
/// (plan D3, OP2 b).
pub(super) fn splits_by_crops(
    history: &[HistoryEvent],
    declared: &[Feature],
    group: &RawGroup,
    u: &UnitEvent,
) -> bool {
    let Some(block) = u.group.as_ref() else {
        return false;
    };
    let open = group.units.iter().find_map(|&i| match &history[i] {
        HistoryEvent::Unit(o) => o.group.as_ref(),
        _ => None,
    });
    let Some(open) = open else {
        return false;
    };
    let own = domain_crops(declared, block.feature.as_deref());
    domain_crops(declared, open.feature.as_deref())
        .iter()
        .any(|(fault, keep)| own.iter().any(|(f, k)| f == fault && k != keep))
}

/// Step 2: split the units into groups.
pub(super) fn split_groups(
    history: &[HistoryEvent],
    declared: &[Feature],
    paths: &[Vec<DomainSide>],
) -> Result<Vec<RawGroup>, ModelError> {
    let mut groups: Vec<RawGroup> = Vec::new();
    let mut open = false;
    let mut pending: Option<usize> = None;
    let mut last: Option<(usize, &UnconformityEvent)> = None;
    for (i, event) in history.iter().enumerate() {
        match event {
            HistoryEvent::Basement(_) => {}
            HistoryEvent::Unit(u) => {
                // The end of a list ends a group. So does a crop of a domain fault on each side.
                // A unit that is younger than the domain fault event that ended the lists does
                // not end the group: the event lies between the units, and this is an error.
                let splits = groups.last().filter(|_| open).is_some_and(|group| {
                    let after_event = pending.is_some()
                        && group.path.len() > paths[i].len()
                        && group.path.starts_with(&paths[i]);
                    !after_event
                        && (group.path != paths[i] || splits_by_crops(history, declared, group, u))
                });
                match groups.last_mut() {
                    Some(group) if open && !splits => {
                        if let Some(p) = pending {
                            let before = match &history[group.units[group.units.len() - 1]] {
                                HistoryEvent::Unit(b) => b.name.as_str(),
                                _ => "",
                            };
                            let reason = format!(
                                "the {} lies between the units '{before}' and '{}' of one group; \
                                 add an unconformity between them, or move the event",
                                event_label(&history[p]),
                                u.name
                            );
                            return Err(history_error(p, reason));
                        }
                        group.units.push(i);
                    }
                    _ => {
                        groups.push(RawGroup {
                            units: vec![i],
                            path: paths[i].clone(),
                            below: last.map(|(_, c)| (c.name.clone(), c.kind)),
                            above: None,
                        });
                        open = true;
                    }
                }
                pending = None;
                last = None;
            }
            HistoryEvent::Unconformity(c) => {
                if let Some((_, before)) = last {
                    let reason = format!(
                        "the unconformities '{}' and '{}' have no unit between them",
                        before.name, c.name
                    );
                    return Err(history_error(i, reason));
                }
                if c.kind == ContactType::Onlap && groups.is_empty() {
                    let reason = format!("the onlap '{}' has no group below it", c.name);
                    return Err(history_error(i, reason));
                }
                if let Some(group) = groups.last_mut()
                    && open
                {
                    group.above = Some((c.name.clone(), c.kind));
                    open = false;
                }
                pending = None;
                last = Some((i, c));
            }
            HistoryEvent::Fault(_)
            | HistoryEvent::DomainFault(_)
            | HistoryEvent::Fold(_)
            | HistoryEvent::Intrusion(_) => {
                if open && pending.is_none() {
                    pending = Some(i);
                }
            }
        }
    }
    if let Some((i, c)) = last
        && c.kind == ContactType::Erode
    {
        let reason = format!("the erode '{}' has no group above it", c.name);
        return Err(history_error(i, reason));
    }
    Ok(groups)
}

/// A group after step 3.
pub(super) struct Planned<'a> {
    /// The name of the group.
    pub(super) name: String,
    /// The feature name of the group function.
    pub(super) function: String,
    /// True when the function is a declared feature.
    pub(super) declared: bool,
    /// The function that the group makes, when it names no feature.
    pub(super) new_feature: Option<Feature>,
    /// The forced mode.
    pub(super) mode: Option<GroupMode>,
    /// The base value.
    pub(super) base_value: f64,
    /// The index in the history of the event that names the group.
    pub(super) anchor: usize,
    /// The units, oldest first.
    pub(super) units: Vec<(usize, &'a UnitEvent)>,
    /// The domain path of the units.
    pub(super) path: Vec<DomainSide>,
    /// The unconformity below, and its type.
    pub(super) below: Option<(String, ContactType)>,
    /// The unconformity above, and its type.
    pub(super) above: Option<(String, ContactType)>,
    /// The filter of the group block.
    pub(super) filter: Option<&'a ObservationFilter>,
}

/// The table that a feature reads, if it has one.
pub(super) fn data_source_of(feature: &Feature) -> Option<&DataSource> {
    match feature {
        Feature::Foliation(e) => e.data_source.as_ref(),
        Feature::Fault(e) => e.data_source.as_ref(),
        Feature::DomainFault(_) => None,
        Feature::FoldFrame(e) => e.data_source.as_ref(),
        Feature::FoldedFoliation(e) => e.data_source.as_ref(),
        Feature::FoldedFoldFrame(e) => e.data_source.as_ref(),
    }
}

/// Check that a declared feature can be the function of a group.
pub(super) fn check_group_function(
    feature: &Feature,
    declared: &[Feature],
    anchor: usize,
) -> Result<(), ModelError> {
    let name = feature.name();
    if !matches!(feature, Feature::Foliation(_) | Feature::FoldedFoliation(_)) {
        let reason = format!("the feature '{name}' is not a foliation or a folded foliation");
        return Err(history_error(anchor, reason));
    }
    let key = if data_source_of(feature).is_some() {
        Some("data_source")
    } else if !feature.faults_and_frame().0.is_empty() {
        Some("faults")
    } else if has_other_cut(feature, declared) {
        Some("cut_by")
    } else {
        None
    };
    match key {
        Some(key) => {
            let reason = format!(
                "the group function '{name}' has a {key} key, but the history gives this value"
            );
            Err(history_error(anchor, reason))
        }
        None => Ok(()),
    }
}

/// Step 3: read the group blocks and choose the group functions.
pub(super) fn plan_groups<'a>(
    history: &'a [HistoryEvent],
    declared: &[Feature],
    raw: Vec<RawGroup>,
) -> Result<Vec<Planned<'a>>, ModelError> {
    let mut used: BTreeSet<&str> = BTreeSet::new();
    let mut group_names: BTreeSet<String> = BTreeSet::new();
    let mut planned = Vec::with_capacity(raw.len());
    for group in raw {
        let units: Vec<(usize, &UnitEvent)> = group
            .units
            .iter()
            .filter_map(|&i| match &history[i] {
                HistoryEvent::Unit(u) => Some((i, u)),
                _ => None,
            })
            .collect();
        let blocks: Vec<(usize, &UnitEvent, &GroupBlock)> = units
            .iter()
            .filter_map(|&(i, u)| u.group.as_ref().map(|b| (i, u, b)))
            .collect();
        if let Some((i, u, _)) = blocks.get(1) {
            let reason = format!(
                "the unit '{}' has a group block, but the group has one already",
                u.name
            );
            return Err(history_error(*i, reason));
        }
        let block = blocks.first().map(|b| b.2);
        let first = units
            .first()
            .ok_or_else(|| history_error(0, "a group has no unit".to_string()))?;
        let anchor = blocks.first().map_or(first.0, |b| b.0);
        let name = block
            .and_then(|b| b.name.clone())
            .unwrap_or_else(|| first.1.name.clone());
        if !group_names.insert(name.clone()) {
            let reason = format!("the group name '{name}' is used twice");
            return Err(history_error(anchor, reason));
        }
        let (function, is_declared, new_feature) = match block.and_then(|b| b.feature.as_deref()) {
            Some(feature_name) => {
                if block.is_some_and(|b| b.settings.is_some()) {
                    let reason = format!(
                        "the group '{name}' names the feature '{feature_name}' and has settings"
                    );
                    return Err(history_error(anchor, reason));
                }
                let Some(feature) = declared.iter().find(|f| f.name() == feature_name) else {
                    let reason = format!(
                        "the group '{name}' names the feature '{feature_name}', which is not declared"
                    );
                    return Err(history_error(anchor, reason));
                };
                check_group_function(feature, declared, anchor)?;
                if !used.insert(feature.name()) {
                    let reason = format!(
                        "the feature '{feature_name}' serves one group only, but the group '{name}' names it too"
                    );
                    return Err(history_error(anchor, reason));
                }
                (feature_name.to_string(), true, None)
            }
            None => {
                let entry = FoliationEntry {
                    cut_by: None,
                    data_source: None,
                    faults: None,
                    fold: None,
                    frame: None,
                    name: name.clone(),
                    regions: None,
                    settings: block.and_then(|b| b.settings.clone()),
                };
                (
                    name.clone(),
                    false,
                    Some(Feature::Foliation(Box::new(entry))),
                )
            }
        };
        planned.push(Planned {
            name,
            function,
            declared: is_declared,
            new_feature,
            mode: block.and_then(|b| b.mode),
            base_value: block.and_then(|b| b.base_value).unwrap_or(0.0),
            anchor,
            units,
            path: group.path,
            below: group.below,
            above: group.above,
            filter: block.and_then(|b| b.exclude.as_ref()),
        });
    }
    for group in &planned {
        let taken = declared.iter().any(|f| f.name() == group.name);
        if taken && (!group.declared || !used.contains(group.name.as_str())) {
            let reason = format!(
                "the group name '{}' is the name of a declared feature that no group names",
                group.name
            );
            return Err(history_error(group.anchor, reason));
        }
    }
    Ok(planned)
}

/// The observations of one unit.
#[derive(Default)]
pub(super) struct UnitCounts {
    /// The number of rows of each kind.
    pub(super) kinds: BTreeMap<String, usize>,
    /// The thickness values of the rows of the kind `thickness`.
    pub(super) thicknesses: Vec<f64>,
    /// The number of `top` rows of the top unit that interfaces mode does not use. They are in
    /// `kinds`.
    pub(super) open_tops: usize,
}

impl UnitCounts {
    /// The number of rows of all kinds that a group uses.
    ///
    /// `place` is the index of the unit in the group, `None` for the basement. The rows that
    /// `select` leaves out are not in the number: the open top rows in interfaces mode, the
    /// `inside` rows of a method on a mesh, and in values mode the rows of a boundary with no
    /// value. `boundaries` are the boundary values of the group.
    pub(super) fn total(
        &self,
        place: Option<usize>,
        mode: GroupMode,
        method: MethodClass,
        boundaries: &[f64],
    ) -> usize {
        let kept: usize = self
            .kinds
            .iter()
            .filter_map(|(name, &n)| Some((parse_kind(name)?, n)))
            .filter(|&(kind, _)| {
                RowRules::method_reason(kind, method).is_none()
                    && (mode != GroupMode::Values
                        || RowRules::boundary_reason(
                            RowRules::boundary_of(kind, place.is_none(), place.unwrap_or(0)),
                            boundaries,
                        )
                        .is_none())
            })
            .map(|(_, n)| n)
            .sum();
        match mode {
            GroupMode::Interfaces => kept.saturating_sub(self.open_tops),
            GroupMode::Values => kept,
        }
    }

    /// The number of rows of one kind.
    pub(super) fn count(&self, kind: &str) -> usize {
        self.kinds.get(kind).copied().unwrap_or(0)
    }
}

/// The column of a table with this name.
pub(super) fn column<'a>(table: &'a RawTable, name: &str) -> Option<&'a RawColumn> {
    table
        .names
        .iter()
        .zip(&table.columns)
        .find(|(n, _)| *n == name)
        .map(|(_, c)| c)
}

/// The number of rows of a table.
pub(super) fn row_count(table: &RawTable) -> usize {
    table.columns.first().map_or(0, |c| match c {
        RawColumn::Number(v) => v.len(),
        RawColumn::Value(v) => v.len(),
    })
}

/// Step 4: count the observation rows of each unit name, for each group.
///
/// A group counts only the rows that it keeps by the row rules of `group_data` (the rules that
/// do not depend on the mode, the boundaries or the method). The result has one map for each
/// group, in the order of `planned`.
pub(super) fn count_observations(
    tables: &BTreeMap<DataTarget, Arc<RawTable>>,
    planned: &[Planned<'_>],
    basement: Option<&str>,
) -> Vec<BTreeMap<String, UnitCounts>> {
    let unit_names: Vec<Vec<&str>> = planned
        .iter()
        .map(|g| g.units.iter().map(|(_, u)| u.name.as_str()).collect())
        .collect();
    let mut result = Vec::with_capacity(planned.len());
    for (index, group) in planned.iter().enumerate() {
        let onlap = matches!(group.above, Some((_, ContactType::Onlap)));
        let rules = RowRules::new(basement, &unit_names, index, onlap, group.filter);
        let mut counts: BTreeMap<String, UnitCounts> = BTreeMap::new();
        for (target, table) in tables {
            let fixed = match target {
                DataTarget::Model => None,
                DataTarget::Unit(name) => Some(name.as_str()),
                DataTarget::Feature(_) => continue,
            };
            let columns = RowColumns::new(table);
            let thickness_column = match column(table, "thickness") {
                Some(RawColumn::Number(values)) => Some(values),
                _ => None,
            };
            for row in 0..row_count(table) {
                let Some(unit) = columns.unit_of(fixed, row) else {
                    continue;
                };
                let Ok((_, _, kind)) = rules.check(&columns, fixed, unit, row, false) else {
                    continue;
                };
                let open = rules.check(&columns, fixed, unit, row, true).is_err();
                let entry = counts.entry(unit.to_string()).or_default();
                *entry.kinds.entry(kind_name(kind).to_string()).or_insert(0) += 1;
                entry.open_tops += usize::from(open);
                if kind == UnitDataKind::Thickness
                    && let Some(&value) = thickness_column.and_then(|v| v.get(row))
                {
                    entry.thicknesses.push(value);
                }
            }
        }
        result.push(counts);
    }
    result
}

/// The class of the method of the function of a group. A function with no type uses FDI. A
/// folded feature (a folded foliation, a folded fold frame or a foliation with a `fold`
/// block) always builds on a mesh, whatever its type. This is the same rule as
/// `instructions::method_class`, but the function can be a new feature of the plan.
pub(super) fn method_of(group: &Planned<'_>, declared: &[Feature]) -> MethodClass {
    let feature = group
        .new_feature
        .as_ref()
        .or_else(|| declared.iter().find(|f| f.name() == group.function));
    let method = match feature {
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

/// The median of the finite values above 0. An even count gives the mean of the two middle
/// values. No such value gives `None`.
pub(super) fn median_thickness(values: &[f64]) -> Option<f64> {
    let mut good: Vec<f64> = values
        .iter()
        .copied()
        .filter(|v| v.is_finite() && *v > 0.0)
        .collect();
    good.sort_by(f64::total_cmp);
    let n = good.len();
    match n {
        0 => None,
        _ if n % 2 == 1 => Some(good[n / 2]),
        _ => Some((good[n / 2 - 1] + good[n / 2]) / 2.0),
    }
}

/// Steps 5 and 6: the thickness, the mode, the blocked reason and the boundaries of a group.
pub(super) fn derive_group(
    group: &Planned<'_>,
    ids: &[i64],
    counts: &BTreeMap<String, UnitCounts>,
    extra_unit: Option<&str>,
    method: MethodClass,
) -> HistoryGroup {
    let units: Vec<HistoryUnit> = group
        .units
        .iter()
        .map(|&(i, u)| HistoryUnit {
            name: u.name.clone(),
            id: ids[i],
            colour: u.colour.clone(),
            thickness: u.thickness,
        })
        .collect();
    let thicknesses: Vec<Option<f64>> = units
        .iter()
        .map(|u| {
            u.thickness.or_else(|| {
                counts
                    .get(&u.name)
                    .and_then(|c| median_thickness(&c.thicknesses))
            })
        })
        .collect();
    // Values mode needs the thickness of each unit, but the top unit when nothing lies on it.
    let top_needed = matches!(group.above, Some((_, ContactType::Onlap)));
    let needed = if top_needed {
        units.len()
    } else {
        units.len().saturating_sub(1)
    };
    let missing = (0..needed).find(|&k| thicknesses[k].is_none());
    let mode = group.mode.unwrap_or(if missing.is_none() {
        GroupMode::Values
    } else {
        GroupMode::Interfaces
    });
    let mut boundaries = vec![f64::NAN; units.len() + 1];
    if mode == GroupMode::Values {
        boundaries[0] = group.base_value;
        for k in 0..units.len() {
            boundaries[k + 1] = match thicknesses[k] {
                Some(t) => boundaries[k] + t,
                None => f64::NAN,
            };
        }
    }
    let forced = group.mode.is_some();
    let observed = |name: &str| counts.get(name);
    let any_observation = units
        .iter()
        .enumerate()
        .map(|(k, u)| (u.name.as_str(), Some(k)))
        .chain(extra_unit.map(|n| (n, None)))
        .any(|(n, place)| {
            observed(n).is_some_and(|c| c.total(place, mode, method, &boundaries) > 0)
        });
    let any_orientation = units
        .iter()
        .any(|u| observed(&u.name).is_some_and(|c| c.count("orientation") > 0));
    let blocked = match (mode, missing) {
        (GroupMode::Values, Some(k)) if forced => Some(format!(
            "the group '{}' uses values mode, but the unit '{}' has no thickness",
            group.name, units[k].name
        )),
        _ if !any_observation => Some(format!("the group '{}' has no observation", group.name)),
        (GroupMode::Interfaces, _) if !any_orientation => Some(format!(
            "the group '{}' uses interfaces mode, but it has no orientation observation",
            group.name
        )),
        _ => None,
    };
    HistoryGroup {
        name: group.name.clone(),
        function: group.function.clone(),
        declared: group.declared,
        units,
        path: group.path.clone(),
        mode,
        forced,
        thicknesses,
        base_value: group.base_value,
        boundaries,
        below: group.below.clone(),
        above: group.above.clone(),
        blocked,
    }
}
