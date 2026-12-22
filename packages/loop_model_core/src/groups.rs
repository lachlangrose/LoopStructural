//! The stratigraphic groups of a model snapshot, from the history.

use crate::definition::BoundaryValues;
use crate::history::History;
use crate::model::Group;
use std::collections::HashMap;

/// Return the groups of the history, oldest first. `indices` gives the model index of each
/// feature that has a field.
///
/// The feature of a group is the one that has the name of the group function. The boundaries
/// of a group are `values[group]`, if it has the right length. Else they are the boundaries
/// of the history. The groups of the intrusions follow their place in the history. Their top
/// boundary is closed.
pub(crate) fn snapshot_groups(
    history: &History,
    values: &BoundaryValues,
    indices: &HashMap<String, usize>,
) -> Vec<Group> {
    let mut groups: Vec<Group> = history
        .groups
        .iter()
        .map(|g| {
            let boundaries = match values.get(&g.name) {
                Some(b) if b.len() == g.units.len() + 1 => b.clone(),
                _ => g.boundaries.clone(),
            };
            Group {
                name: g.name.clone(),
                feature: indices.get(&g.function).copied(),
                ids: g.units.iter().map(|u| u.id).collect(),
                boundaries,
                path: g.path.clone(),
                top_closed: false,
            }
        })
        .collect();
    for (n, i) in history.intrusions.iter().enumerate() {
        let at = (i.at + n).min(groups.len());
        groups.insert(
            at,
            Group {
                name: i.name.clone(),
                feature: indices.get(&i.function).copied(),
                ids: vec![i.id],
                boundaries: vec![f64::NEG_INFINITY, 0.0],
                path: i.path.clone(),
                top_closed: true,
            },
        );
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::{GroupMode, HistoryGroup, HistoryUnit};
    use std::collections::BTreeMap;

    /// A group of the history with the units `ids` and the boundaries `boundaries`.
    fn group(name: &str, function: &str, ids: &[i64], boundaries: Vec<f64>) -> HistoryGroup {
        HistoryGroup {
            name: name.to_string(),
            function: function.to_string(),
            declared: false,
            path: Vec::new(),
            units: ids
                .iter()
                .map(|&id| HistoryUnit {
                    name: format!("u{id}"),
                    id,
                    colour: None,
                    thickness: None,
                })
                .collect(),
            mode: GroupMode::Values,
            forced: false,
            thicknesses: vec![None; ids.len()],
            base_value: 0.0,
            boundaries,
            below: None,
            above: None,
            blocked: None,
        }
    }

    /// A history with two groups: `old` (units 1 and 2) and `young` (unit 3).
    fn history() -> History {
        History {
            groups: vec![
                group("old", "f_old", &[1, 2], vec![0.0, 1.0, 2.0]),
                group("young", "f_young", &[3], vec![5.0, 6.0]),
            ],
            basement: None,
            levels: Vec::new(),
            positions: BTreeMap::new(),
            domains: BTreeMap::new(),
            intrusions: Vec::new(),
        }
    }

    #[test]
    fn the_groups_are_oldest_first_with_the_features_of_the_functions() {
        let indices = HashMap::from([("f_young".to_string(), 4), ("f_old".to_string(), 7)]);
        let groups = snapshot_groups(&history(), &BTreeMap::new(), &indices);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].name, "old");
        assert_eq!(groups[0].feature, Some(7));
        assert_eq!(groups[0].ids, [1, 2]);
        assert_eq!(groups[1].name, "young");
        assert_eq!(groups[1].feature, Some(4));
        assert_eq!(groups[1].ids, [3]);
    }

    #[test]
    fn a_group_with_no_field_has_no_feature() {
        let indices = HashMap::from([("f_young".to_string(), 0)]);
        let groups = snapshot_groups(&history(), &BTreeMap::new(), &indices);
        assert_eq!(groups[0].feature, None);
        assert_eq!(groups[0].ids, [1, 2]);
        assert_eq!(groups[1].feature, Some(0));
    }

    #[test]
    fn the_boundaries_are_the_values_else_those_of_the_history() {
        let values = BTreeMap::from([("old".to_string(), vec![-1.0, 0.5, 3.0])]);
        let groups = snapshot_groups(&history(), &values, &HashMap::new());
        assert_eq!(groups[0].boundaries, [-1.0, 0.5, 3.0]);
        assert_eq!(groups[1].boundaries, [5.0, 6.0]);
    }

    #[test]
    fn values_of_the_wrong_length_are_not_used() {
        let values = BTreeMap::from([("old".to_string(), vec![-1.0, 3.0])]);
        let groups = snapshot_groups(&history(), &values, &HashMap::new());
        assert_eq!(groups[0].boundaries, [0.0, 1.0, 2.0]);
    }
}
