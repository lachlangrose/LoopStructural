//! The cuts, the fault lists and the levels that the history gives.

use super::*;

/// An unconformity event with the groups next to it.
pub(super) struct Contact<'a> {
    /// The index in the history.
    pub(super) pos: usize,
    /// The type of the contact.
    pub(super) kind: ContactType,
    /// The faults that the event names, if it names any.
    pub(super) truncates: Option<&'a [String]>,
    /// The index of the group directly below.
    pub(super) below: Option<usize>,
    /// The index of the group directly above.
    pub(super) above: Option<usize>,
}

/// The result of steps 7 and 8, except the changes in the features.
pub(super) struct Relations {
    /// The structural events of each level, oldest level first.
    pub(super) levels: Vec<Vec<String>>,
    /// The own restrictions of the group functions.
    pub(super) unconformities: Vec<UnconformityEntry>,
    /// The cut slots.
    pub(super) slots: Vec<CutSlot>,
    /// The derived `faults` and `cut_by` lists of each feature.
    pub(super) lists: BTreeMap<String, (Vec<String>, Vec<CutEntry>)>,
}

/// The first and the last history index of the units of each group.
pub(super) fn group_spans(planned: &[Planned<'_>]) -> Vec<(usize, usize)> {
    planned
        .iter()
        .map(|g| {
            let first = g.units.iter().map(|u| u.0).min().unwrap_or(0);
            let last = g.units.iter().map(|u| u.0).max().unwrap_or(0);
            (first, last)
        })
        .collect()
}

/// The levels, and the level of each structural event name.
///
/// A level is a run of consecutive structural events. A unit, a basement or an
/// unconformity ends the run.
pub(super) fn find_levels(history: &[HistoryEvent]) -> (Vec<Vec<String>>, BTreeMap<String, usize>) {
    let mut levels: Vec<Vec<String>> = Vec::new();
    let mut level_of: BTreeMap<String, usize> = BTreeMap::new();
    let mut open = false;
    for event in history {
        let name = match event {
            HistoryEvent::Fault(f) => Some(f.feature.as_str()),
            HistoryEvent::DomainFault(f) => Some(f.feature.as_str()),
            HistoryEvent::Fold(f) => Some(f.name.as_str()),
            HistoryEvent::Intrusion(i) => Some(i.name.as_str()),
            _ => None,
        };
        let Some(name) = name else {
            open = false;
            continue;
        };
        if !open {
            levels.push(Vec::new());
            open = true;
        }
        level_of.insert(name.to_string(), levels.len().saturating_sub(1));
        if let Some(level) = levels.last_mut() {
            level.push(name.to_string());
        }
    }
    (levels, level_of)
}

/// The unconformity events and the groups next to them.
pub(super) fn find_contacts<'a>(
    history: &'a [HistoryEvent],
    spans: &[(usize, usize)],
) -> Vec<Contact<'a>> {
    history
        .iter()
        .enumerate()
        .filter_map(|(pos, event)| match event {
            HistoryEvent::Unconformity(u) => Some(Contact {
                pos,
                kind: u.kind,
                truncates: u.truncates.as_deref(),
                below: (0..spans.len()).rev().find(|&g| spans[g].1 < pos),
                above: (0..spans.len()).find(|&g| spans[g].0 > pos),
            }),
            _ => None,
        })
        .collect()
}

/// Check that an `acts_on` list and a `truncates` list name known items.
pub(super) fn check_names(
    history: &[HistoryEvent],
    groups: &[HistoryGroup],
    faults: &BTreeSet<&str>,
    paths: &[Vec<DomainSide>],
) -> Result<(), ModelError> {
    for (i, event) in history.iter().enumerate() {
        match event {
            HistoryEvent::Fault(f) => {
                for name in f.acts_on.iter().flatten() {
                    let Some(group) = groups.iter().find(|g| &g.name == name) else {
                        let reason = format!(
                            "the fault '{}' acts on the group '{name}', which does not exist",
                            f.feature
                        );
                        return Err(history_error(i, reason));
                    };
                    check_same_side(&paths[i], &group.path, name, &f.feature, i)?;
                }
            }
            HistoryEvent::Unconformity(u) => {
                if u.kind == ContactType::Onlap && u.truncates.is_some() {
                    let reason = format!(
                        "the unconformity '{}' is an onlap, and an onlap truncates no fault: remove `truncates`",
                        u.name
                    );
                    return Err(history_error(i, reason));
                }
                for name in u.truncates.iter().flatten() {
                    if !faults.contains(name.as_str()) {
                        let reason = format!(
                            "the unconformity '{}' truncates '{name}', which is not a fault of the history",
                            u.name
                        );
                        return Err(history_error(i, reason));
                    }
                    let at = history
                        .iter()
                        .position(|e| matches!(e, HistoryEvent::Fault(f) if f.feature == *name));
                    if let Some(at) = at {
                        check_same_side(&paths[i], &paths[at], name, &u.name, i)?;
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// Check that an event with the path `event` can act on the item with the path `item` (OP4).
pub(super) fn check_same_side(
    event: &[DomainSide],
    item: &[DomainSide],
    name: &str,
    owner: &str,
    index: usize,
) -> Result<(), ModelError> {
    if acts_on_path(event, item) {
        return Ok(());
    }
    let k = event.iter().zip(item).take_while(|(a, b)| a == b).count();
    let fault = event.get(k).map_or("", |s| s.fault.as_str());
    let reason = format!(
        "the item '{name}' of '{owner}' is on the other side of the domain fault '{fault}'"
    );
    Err(history_error(index, reason))
}

/// Check that no fault abuts or splays from a fault of a later level, and that no fault
/// displaces a fault of a later level (FR-015, spec 022 FR-009).
pub(super) fn check_levels(
    history: &[HistoryEvent],
    declared: &BTreeMap<&str, &FaultEntry>,
    level_of: &BTreeMap<String, usize>,
    paths: &[Vec<DomainSide>],
) -> Result<(), ModelError> {
    for (i, event) in history.iter().enumerate() {
        let HistoryEvent::Fault(f) = event else {
            continue;
        };
        let Some(entry) = declared.get(f.feature.as_str()) else {
            continue;
        };
        // A stated relation needs the two faults on one path (edge case of D3).
        let related = entry
            .abuts
            .iter()
            .flatten()
            .map(|a| a.fault.as_str())
            .chain(entry.splays.iter().flatten().map(String::as_str))
            .chain(entry.faults.iter().flatten().map(String::as_str));
        for other in related {
            let at = history
                .iter()
                .position(|e| matches!(e, HistoryEvent::Fault(o) if o.feature == other));
            if let Some(df) = at.and_then(|j| split_fault(&paths[i], &paths[j])) {
                let reason = format!(
                    "the faults '{}' and '{other}' are on the two sides of the domain fault '{df}'",
                    f.feature
                );
                return Err(history_error(i, reason));
            }
        }
        let abuts = entry
            .abuts
            .iter()
            .flatten()
            .map(|a| ("abuts", a.fault.as_str()));
        let splays = entry
            .splays
            .iter()
            .flatten()
            .map(|s| ("splays from", s.as_str()));
        for (verb, other) in abuts.chain(splays) {
            let own = level_of.get(f.feature.as_str());
            if level_of.get(other).zip(own).is_some_and(|(o, l)| o > l) {
                let reason = format!(
                    "the fault '{}' {verb} the fault '{other}', which is in a later level",
                    f.feature
                );
                return Err(history_error(i, reason));
            }
        }
        for displacer in entry.faults.iter().flatten() {
            let own = level_of.get(f.feature.as_str());
            if level_of
                .get(displacer.as_str())
                .zip(own)
                .is_some_and(|(d, l)| d < l)
            {
                let reason = format!(
                    "the fault '{displacer}' displaces the fault '{}', which is in a later level",
                    f.feature
                );
                return Err(history_error(i, reason));
            }
        }
    }
    Ok(())
}

/// Sort faults into the restore order: a topological sort.
///
/// `before(a, b)` is true when the model restores `a` before `b`. Among the faults with no
/// edge left, the fault with the larger history index comes first.
pub(super) fn restore_order(
    nodes: &[(&str, usize)],
    before: &dyn Fn(&str, &str) -> bool,
) -> Result<Vec<String>, ModelError> {
    let mut left: Vec<usize> = (0..nodes.len()).collect();
    let mut order = Vec::with_capacity(nodes.len());
    while !left.is_empty() {
        let pick = left
            .iter()
            .copied()
            .filter(|&b| {
                !left
                    .iter()
                    .any(|&a| a != b && before(nodes[a].0, nodes[b].0))
            })
            .max_by_key(|&k| nodes[k].1);
        let Some(k) = pick else {
            let names: Vec<&str> = left.iter().map(|&k| nodes[k].0).collect();
            return Err(ModelError::Recipe {
                path: "model.features".to_string(),
                reason: format!("cycle of relations among {}", names.join(", ")),
            });
        };
        order.push(nodes[k].0.to_string());
        left.retain(|&x| x != k);
    }
    Ok(order)
}

/// The builder of the cut entries and of the cut slots.
pub(super) struct CutBuilder<'a> {
    /// The derived groups.
    pub(super) groups: &'a [HistoryGroup],
    /// The slots of the entries with a NaN value.
    pub(super) slots: Vec<CutSlot>,
}

impl CutBuilder<'_> {
    /// The value of a boundary. NaN when the boundary does not exist.
    pub(super) fn value(&self, group: usize, boundary: usize) -> f64 {
        self.groups
            .get(group)
            .and_then(|g| g.boundaries.get(boundary))
            .copied()
            .unwrap_or(f64::NAN)
    }

    /// The index of the top boundary of a group.
    pub(super) fn top(&self, group: usize) -> usize {
        self.groups.get(group).map_or(0, |g| g.units.len())
    }

    /// The function name of a group.
    pub(super) fn function(&self, group: usize) -> String {
        self.groups
            .get(group)
            .map_or_else(String::new, |g| g.function.clone())
    }

    /// Record a slot when the value is NaN.
    pub(super) fn slot(&mut self, target: &str, place: CutPlace, group: usize, boundary: usize) {
        if self.value(group, boundary).is_nan() {
            let group = self
                .groups
                .get(group)
                .map_or_else(String::new, |g| g.name.clone());
            self.slots.push(CutSlot {
                target: target.to_string(),
                place,
                group,
                boundary,
            });
        }
    }

    /// Add a cut of `target` by a boundary of a group.
    pub(super) fn cut(
        &mut self,
        target: &str,
        list: &mut Vec<CutEntry>,
        (group, boundary): (usize, usize),
        keep: Keep,
    ) {
        self.slot(target, CutPlace::CutBy(list.len()), group, boundary);
        list.push(CutEntry {
            feature: self.function(group),
            keep,
            value: self.value(group, boundary),
        });
    }

    /// Add an own restriction of a group function.
    pub(super) fn restriction(
        &mut self,
        list: &mut Vec<UnconformityEntry>,
        (group, boundary): (usize, usize),
        kind: UnconformityType,
    ) {
        let target = self.function(group);
        self.slot(&target, CutPlace::Unconformity(list.len()), group, boundary);
        list.push(UnconformityEntry {
            feature: target,
            kind,
            value: self.value(group, boundary),
        });
    }
}

/// The crops of a feature on the path `path`: one entry for each step of the path, outer
/// first. An explicit crop of the same domain fault in `explicit` replaces the derived entry.
/// Each other explicit crop follows the derived entries.
pub(super) fn domain_crop_entries(path: &[DomainSide], explicit: &[CutEntry]) -> Vec<CutEntry> {
    let mut crops: Vec<CutEntry> = path
        .iter()
        .map(|step| {
            explicit
                .iter()
                .find(|c| c.feature == step.fault)
                .cloned()
                .unwrap_or_else(|| CutEntry {
                    feature: step.fault.clone(),
                    value: 0.0,
                    keep: if step.positive {
                        Keep::Above
                    } else {
                        Keep::Below
                    },
                })
        })
        .collect();
    let others = explicit
        .iter()
        .filter(|c| !path.iter().any(|step| step.fault == c.feature));
    crops.extend(others.cloned());
    crops
}

/// The explicit crops of the declared feature `name`: its `cut_by` entries whose source is a
/// declared domain fault.
pub(super) fn explicit_cuts(declared: &[Feature], name: &str) -> Vec<CutEntry> {
    let Some(feature) = declared.iter().find(|f| f.name() == name) else {
        return Vec::new();
    };
    feature
        .cuts_and_regions()
        .0
        .iter()
        .filter(|c| {
            declared
                .iter()
                .any(|d| matches!(d, Feature::DomainFault(_)) && d.name() == c.feature)
        })
        .cloned()
        .collect()
}

/// Steps 7 and 8: the relations that the history gives (plan D4).
pub(super) fn derive_relations(
    source: &HistoryRecipe,
    groups: &[HistoryGroup],
    spans: &[(usize, usize)],
) -> Result<Relations, ModelError> {
    let history = &source.model.history;
    let declared = source.model.features.as_deref().unwrap_or(&[]);
    let entries: BTreeMap<&str, &FaultEntry> = declared
        .iter()
        .filter_map(|f| match f {
            Feature::Fault(e) => Some((e.name.as_str(), &**e)),
            _ => None,
        })
        .collect();
    let (levels, level_of) = find_levels(history);
    let contacts = find_contacts(history, spans);
    let fault_events: Vec<(usize, &str, Option<&[String]>)> = history
        .iter()
        .enumerate()
        .filter_map(|(i, e)| match e {
            HistoryEvent::Fault(f) => Some((i, f.feature.as_str(), f.acts_on.as_deref())),
            _ => None,
        })
        .collect();
    let fault_names: BTreeSet<&str> = fault_events.iter().map(|f| f.1).collect();
    let paths = domain_paths(history);
    check_names(history, groups, &fault_names, &paths)?;
    check_levels(history, &entries, &level_of, &paths)?;
    // `a` is restored before `b` when `a` displaces `b`, or `a` abuts or splays from `b`.
    let before = |a: &str, b: &str| {
        let displaces = entries
            .get(b)
            .is_some_and(|e| e.faults.iter().flatten().any(|f| f == a));
        let joins = entries.get(a).is_some_and(|e| {
            e.abuts.iter().flatten().any(|x| x.fault == b)
                || e.splays.iter().flatten().any(|s| s == b)
        });
        displaces || joins
    };
    let mut builder = CutBuilder {
        groups,
        slots: Vec::new(),
    };
    let mut lists: BTreeMap<String, (Vec<String>, Vec<CutEntry>)> = BTreeMap::new();
    for (g, group) in groups.iter().enumerate() {
        let last = spans.get(g).map_or(0, |s| s.1);
        let acting: Vec<(&str, usize)> = fault_events
            .iter()
            .filter(|(i, _, acts_on)| match acts_on {
                Some(list) => list.contains(&group.name),
                None => *i > last && acts_on_path(&paths[*i], &group.path),
            })
            .map(|&(i, name, _)| (name, i))
            .collect();
        let faults = restore_order(&acting, &before)?;
        let mut cuts: Vec<CutEntry> = Vec::new();
        for contact in contacts
            .iter()
            .filter(|c| c.pos > last && acts_on_path(&paths[c.pos], &group.path))
        {
            match (contact.kind, contact.above, contact.below) {
                (ContactType::Erode, Some(a), _) => {
                    builder.cut(&group.function, &mut cuts, (a, 0), Keep::Below);
                }
                (ContactType::Onlap, _, below) => {
                    if let Some(b) = below.filter(|&b| b != g) {
                        let top = builder.top(b);
                        builder.cut(&group.function, &mut cuts, (b, top), Keep::Below);
                    }
                    break;
                }
                _ => {}
            }
        }
        let below_onlap = contacts
            .iter()
            .find(|c| c.above == Some(g) && c.kind == ContactType::Onlap);
        if let Some(b) = below_onlap.and_then(|c| c.below) {
            let top = builder.top(b);
            builder.cut(&group.function, &mut cuts, (b, top), Keep::Above);
        }
        cuts.extend(domain_crop_entries(
            &group.path,
            &explicit_cuts(declared, &group.function),
        ));
        lists.insert(group.function.clone(), (faults, cuts));
    }
    for &(pos, name, _) in &fault_events {
        let mut cuts: Vec<CutEntry> = Vec::new();
        for contact in contacts.iter().filter(|c| c.kind == ContactType::Erode) {
            let truncated = match contact.truncates {
                Some(list) => list.iter().any(|f| f == name),
                None => contact.pos > pos && acts_on_path(&paths[contact.pos], &paths[pos]),
            };
            if let (true, Some(a)) = (truncated, contact.above) {
                builder.cut(name, &mut cuts, (a, 0), Keep::Below);
            }
        }
        cuts.extend(domain_crop_entries(
            &paths[pos],
            &explicit_cuts(declared, name),
        ));
        lists.insert(name.to_string(), (Vec::new(), cuts));
    }
    // A domain fault is displaced by the younger faults on a prefix path, and truncated by the
    // younger erodes on a prefix path.
    for (pos, event) in history.iter().enumerate() {
        let HistoryEvent::DomainFault(df) = event else {
            continue;
        };
        let name = df.feature.as_str();
        let acting: Vec<(&str, usize)> = fault_events
            .iter()
            .filter(|(i, _, acts_on)| {
                *i > pos && acts_on.is_none() && acts_on_path(&paths[*i], &paths[pos])
            })
            .map(|&(i, n, _)| (n, i))
            .collect();
        let faults = restore_order(&acting, &before)?;
        let mut cuts: Vec<CutEntry> = Vec::new();
        for contact in contacts.iter().filter(|c| c.kind == ContactType::Erode) {
            let truncated = match contact.truncates {
                Some(list) => list.iter().any(|f| f == name),
                None => contact.pos > pos && acts_on_path(&paths[contact.pos], &paths[pos]),
            };
            if let (true, Some(a)) = (truncated, contact.above) {
                builder.cut(name, &mut cuts, (a, 0), Keep::Below);
            }
        }
        cuts.extend(domain_crop_entries(
            &paths[pos],
            &explicit_cuts(declared, name),
        ));
        lists.insert(name.to_string(), (faults, cuts));
    }
    let mut unconformities: Vec<UnconformityEntry> = Vec::new();
    for contact in &contacts {
        match (contact.kind, contact.above, contact.below) {
            (ContactType::Erode, Some(a), _) => {
                builder.restriction(&mut unconformities, (a, 0), UnconformityType::Erosional);
            }
            (ContactType::Onlap, _, Some(b)) => {
                let top = builder.top(b);
                builder.restriction(&mut unconformities, (b, top), UnconformityType::Onlap);
            }
            _ => {}
        }
    }
    Ok(Relations {
        levels,
        unconformities,
        slots: builder.slots,
        lists,
    })
}

/// Write the derived `faults` and `cut_by` lists into a feature.
///
/// A fault gets its `cut_by` list only. A domain fault keeps its own `faults` list. A feature of another kind is not changed.
pub(super) fn set_relations(feature: &mut Feature, faults: Vec<String>, cuts: Vec<CutEntry>) {
    let faults = (!faults.is_empty()).then_some(faults);
    let cuts = (!cuts.is_empty()).then_some(cuts);
    match feature {
        Feature::Foliation(e) => {
            e.faults = faults;
            e.cut_by = cuts;
        }
        Feature::FoldedFoliation(e) => {
            e.faults = faults;
            e.cut_by = cuts;
        }
        Feature::Fault(e) => e.cut_by = cuts,
        Feature::DomainFault(e) => {
            if e.faults.is_none() {
                e.faults = faults;
            }
            e.cut_by = cuts;
        }
        _ => {}
    }
}
