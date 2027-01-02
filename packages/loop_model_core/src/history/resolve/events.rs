//! The checks of the history events and the domain paths.

use super::*;

/// The history indexes that the two lists of a domain fault event cover.
pub(super) struct DomainLists {
    /// The items of the positive list, as indexes. A group item is its units.
    pub(super) positive: BTreeSet<usize>,
    /// The items of the negative list, as indexes.
    pub(super) negative: BTreeSet<usize>,
    /// All events that the event covers, with the events of nested domain fault events.
    pub(super) covered: BTreeSet<usize>,
}

/// The indexes that a list item names. A unit name names one unit. A group name names the unit
/// that has the group block and the units after it that have no group block and are no other
/// item of the event.
pub(super) fn item_indexes(
    history: &[HistoryEvent],
    at: usize,
    item: &str,
    items: &BTreeSet<&str>,
) -> Option<Vec<usize>> {
    let older = &history[..at];
    // A group name comes first: a group block with no `name` has the name of its first unit.
    let first = older.iter().position(|e| match e {
        HistoryEvent::Unit(u) => u
            .group
            .as_ref()
            .is_some_and(|b| b.name.as_deref().unwrap_or(&u.name) == item),
        _ => false,
    });
    let Some(first) = first else {
        let i = older
            .iter()
            .position(|e| event_name_of(e).is_some_and(|n| n == item))?;
        return Some(vec![i]);
    };
    let mut found = vec![first];
    for (j, e) in older.iter().enumerate().skip(first + 1) {
        match e {
            HistoryEvent::Unit(u) if u.group.is_none() && !items.contains(u.name.as_str()) => {
                found.push(j);
            }
            _ => break,
        }
    }
    Some(found)
}

/// The side of a list in the text of an error.
pub(super) fn side_name(positive: bool) -> &'static str {
    if positive { "positive" } else { "negative" }
}

/// Check the lists of the domain fault events (plan D1 items 2 to 4) and give the domain path
/// of each event, by history index (plan D2). Outer domain fault first.
pub(super) fn domain_paths_checked(
    history: &[HistoryEvent],
) -> Result<Vec<Vec<DomainSide>>, ModelError> {
    let mut paths: Vec<Vec<DomainSide>> = vec![Vec::new(); history.len()];
    let mut lists: BTreeMap<usize, DomainLists> = BTreeMap::new();
    for (d, event) in history.iter().enumerate() {
        let HistoryEvent::DomainFault(df) = event else {
            continue;
        };
        let items: BTreeSet<&str> = df
            .positive
            .iter()
            .chain(&df.negative)
            .map(String::as_str)
            .collect();
        let mut sides: [BTreeSet<usize>; 2] = [BTreeSet::new(), BTreeSet::new()];
        let mut covered: [BTreeSet<usize>; 2] = [BTreeSet::new(), BTreeSet::new()];
        for (side, names) in [&df.positive, &df.negative].into_iter().enumerate() {
            for item in names {
                let Some(found) = item_indexes(history, d, item, &items) else {
                    let reason = format!(
                        "the item '{item}' of the domain fault event '{}' is not an older event",
                        df.feature
                    );
                    return Err(history_error(d, reason));
                };
                for i in found {
                    sides[side].insert(i);
                    covered[side].insert(i);
                    if let Some(inner) = lists.get(&i) {
                        covered[side].extend(&inner.covered);
                    }
                }
            }
        }
        let name_at = |i: usize| event_name_of(&history[i]).unwrap_or("");
        if let Some(&i) = covered[0].intersection(&covered[1]).next() {
            let reason = format!(
                "the event '{}' is older than the domain fault event '{}' but is in both lists",
                name_at(i),
                df.feature
            );
            return Err(history_error(d, reason));
        }
        for (side, set) in covered.iter().enumerate() {
            let (Some(&low), Some(&high)) = (set.first(), set.last()) else {
                continue;
            };
            if (low..=high).any(|i| !set.contains(&i)) {
                let reason = format!(
                    "the list '{}' of the domain fault event '{}' is not consecutive",
                    side_name(side == 0),
                    df.feature
                );
                return Err(history_error(d, reason));
            }
        }
        let [positive, negative] = sides;
        let all = covered[0].union(&covered[1]).copied().collect();
        lists.insert(
            d,
            DomainLists {
                positive,
                negative,
                covered: all,
            },
        );
    }
    // The outer event comes later in the history: set the paths from the last event.
    for (&d, list) in lists.iter().rev() {
        let HistoryEvent::DomainFault(df) = &history[d] else {
            continue;
        };
        let base = paths[d].clone();
        for (set, positive) in [(&list.positive, true), (&list.negative, false)] {
            for &i in set {
                let mut path = base.clone();
                path.push(DomainSide {
                    fault: df.feature.clone(),
                    positive,
                });
                paths[i] = path;
            }
        }
    }
    // An event that is in no list is an error. It is checked for the events on the path of the
    // domain fault event itself. An event that an older domain fault event covers is not
    // checked again.
    for (&d, list) in &lists {
        let HistoryEvent::DomainFault(df) = &history[d] else {
            continue;
        };
        let before: BTreeSet<usize> = lists
            .range(..d)
            .flat_map(|(_, l)| l.covered.iter().copied())
            .collect();
        for (i, event) in history.iter().enumerate().take(d) {
            let basement = matches!(event, HistoryEvent::Basement(_));
            if !basement
                && paths[i] == paths[d]
                && !before.contains(&i)
                && !list.covered.contains(&i)
            {
                let reason = format!(
                    "the event '{}' is older than the domain fault event '{}' but is in no list",
                    event_name_of(event).unwrap_or(""),
                    df.feature
                );
                return Err(history_error(d, reason));
            }
        }
    }
    Ok(paths)
}

/// The domain path of each event, by history index. Outer domain fault first. An event in no
/// list has the empty path. The history must be valid: `check_events` checks the lists.
pub(super) fn domain_paths(history: &[HistoryEvent]) -> Vec<Vec<DomainSide>> {
    domain_paths_checked(history).unwrap_or_else(|_| vec![Vec::new(); history.len()])
}

/// True if the event path `e` is a prefix of the path `x`: the event acts on `x`.
pub(super) fn acts_on_path(e: &[DomainSide], x: &[DomainSide]) -> bool {
    x.starts_with(e)
}

/// The name of the domain fault where the paths `a` and `b` split, if neither path is a prefix
/// of the other.
pub(super) fn split_fault<'a>(a: &'a [DomainSide], b: &'a [DomainSide]) -> Option<&'a str> {
    if acts_on_path(a, b) || acts_on_path(b, a) {
        return None;
    }
    let k = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    a.get(k).map(|s| s.fault.as_str())
}

/// A fold event must not be younger than a domain fault event (FR-021).
pub(super) fn check_fold_events(history: &[HistoryEvent]) -> Result<(), ModelError> {
    let first = history
        .iter()
        .position(|e| matches!(e, HistoryEvent::DomainFault(_)));
    let Some(first) = first else {
        return Ok(());
    };
    for (i, event) in history.iter().enumerate().skip(first + 1) {
        if let HistoryEvent::Fold(f) = event {
            let df = match &history[first] {
                HistoryEvent::DomainFault(d) => d.feature.as_str(),
                _ => "",
            };
            let reason = format!(
                "the fold event '{}' is younger than the domain fault event '{df}'; the engine cannot fold a domain fault",
                f.name
            );
            return Err(history_error(i, reason));
        }
    }
    Ok(())
}

/// The result of step 1.
pub(super) struct Events {
    /// The index of each event name.
    pub(super) positions: BTreeMap<String, usize>,
    /// The id of each event. It is 0 for an event that is not a unit.
    pub(super) ids: Vec<i64>,
    /// The basement, if it is on.
    pub(super) basement: Option<HistoryUnit>,
}

/// Step 1: check the events and give the unit ids.
pub(super) fn check_events(
    source: &HistoryRecipe,
    kept: Option<i64>,
) -> Result<Events, ModelError> {
    let history = &source.model.history;
    let declared = source.model.features.as_deref().unwrap_or(&[]);
    let (ids, absent_id) = assign_ids(history, kept)?;
    let mut positions: BTreeMap<String, usize> = BTreeMap::new();
    let mut unit_names: BTreeSet<&str> = BTreeSet::new();
    let mut other_names: BTreeSet<&str> = BTreeSet::new();
    let mut fault_events: BTreeMap<&str, usize> = BTreeMap::new();
    let mut domain_events: BTreeSet<&str> = BTreeSet::new();
    let mut basement = None;
    if !matches!(history.first(), Some(HistoryEvent::Basement(_))) {
        unit_names.insert(BASEMENT_NAME);
        basement = Some(HistoryUnit {
            name: BASEMENT_NAME.to_string(),
            id: absent_id,
            colour: None,
            thickness: None,
        });
    }
    for (i, event) in history.iter().enumerate() {
        match event {
            HistoryEvent::Basement(b) => {
                if i != 0 {
                    return Err(history_error(
                        i,
                        "a basement event must be the first event of the history".into(),
                    ));
                }
                if b.enabled != Some(false) {
                    let name = b.name.as_deref().unwrap_or(BASEMENT_NAME);
                    unit_names.insert(name);
                    positions.entry(name.to_string()).or_insert(i);
                    basement = Some(HistoryUnit {
                        name: name.to_string(),
                        id: ids[i],
                        colour: b.colour.clone(),
                        thickness: None,
                    });
                }
            }
            HistoryEvent::Unit(u) => {
                if let Some(t) = u.thickness
                    && !(t.is_finite() && t > 0.0)
                {
                    let reason = format!(
                        "the thickness of the unit '{}' is {t}; it must be finite and above 0",
                        u.name
                    );
                    return Err(history_error(i, reason));
                }
                if !unit_names.insert(&u.name) {
                    let reason = format!("the unit name '{}' is used twice", u.name);
                    return Err(history_error(i, reason));
                }
                positions.entry(u.name.clone()).or_insert(i);
            }
            HistoryEvent::Unconformity(_) | HistoryEvent::Fold(_) | HistoryEvent::Intrusion(_) => {
                let name = match event {
                    HistoryEvent::Unconformity(u) => &u.name,
                    HistoryEvent::Fold(f) => &f.name,
                    HistoryEvent::Intrusion(n) => &n.name,
                    _ => continue,
                };
                if !other_names.insert(name) {
                    let reason = format!("the event name '{name}' is used twice");
                    return Err(history_error(i, reason));
                }
                positions.insert(name.clone(), i);
            }
            HistoryEvent::Fault(f) => {
                let known = declared
                    .iter()
                    .any(|d| matches!(d, Feature::Fault(_)) && d.name() == f.feature);
                if !known {
                    let reason = format!(
                        "the fault event names '{}', but the recipe declares no fault with this name",
                        f.feature
                    );
                    return Err(history_error(i, reason));
                }
                if fault_events.insert(&f.feature, i).is_some() {
                    let reason = format!("the fault '{}' has two fault events", f.feature);
                    return Err(history_error(i, reason));
                }
                positions.entry(f.feature.clone()).or_insert(i);
            }
            HistoryEvent::DomainFault(f) => {
                let known = declared
                    .iter()
                    .any(|d| matches!(d, Feature::DomainFault(_)) && d.name() == f.feature);
                if !known {
                    let reason = format!(
                        "the domain fault event names '{}', but the recipe declares no domain fault with this name",
                        f.feature
                    );
                    return Err(history_error(i, reason));
                }
                if !domain_events.insert(&f.feature) {
                    let reason = format!(
                        "the domain fault '{}' has two domain fault events",
                        f.feature
                    );
                    return Err(history_error(i, reason));
                }
                positions.entry(f.feature.clone()).or_insert(i);
            }
        }
    }
    domain_paths_checked(history)?;
    check_fold_events(history)?;
    for (j, feature) in declared.iter().enumerate() {
        if !matches!(feature, Feature::Fault(_)) {
            continue;
        }
        let Some(&at) = fault_events.get(feature.name()) else {
            return Err(ModelError::Recipe {
                path: format!("model.features[{j}]"),
                reason: format!(
                    "the fault '{}' has no fault event in the history",
                    feature.name()
                ),
            });
        };
        if has_other_cut(feature, declared) {
            let reason = format!(
                "the fault '{}' has a cut_by list, but the history derives it",
                feature.name()
            );
            return Err(history_error(at, reason));
        }
    }
    Ok(Events {
        positions,
        ids,
        basement,
    })
}
