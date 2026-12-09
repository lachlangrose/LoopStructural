//! The stratigraphic groups of a model, from the recipe column.

use crate::api::Disagreement;
use crate::edit::column_group_units;
use crate::error::ModelError;
use crate::model::{Group, Unit};
use crate::recipe::Recipe;
use std::collections::HashMap;

/// Return the groups of the column, in the order of evaluation: from the bottom. `indices`
/// gives the model index of each built feature.
///
/// The feature of the group `Group_<i>` is the one that `group_mapping` gives, else the
/// feature with the name `Group_<i>`. A group with no built feature has no units. A unit
/// of a group with a feature must have an `id`.
pub(crate) fn column_groups(
    recipe: &Recipe,
    indices: &HashMap<String, usize>,
) -> Result<Vec<Group>, ModelError> {
    let column = &recipe.model.stratigraphic_column;
    column_group_units(column)
        .into_iter()
        .rev()
        .map(|(key, entries)| {
            let name = column.group_mapping.get(&key).unwrap_or(&key);
            let feature = indices.get(name).copied();
            let mut units = Vec::new();
            if feature.is_some() {
                for entry in entries {
                    let id = entry.id.ok_or_else(|| ModelError::Recipe {
                        path: "model.stratigraphic_column.elements".to_string(),
                        reason: format!("the unit {} has no id", entry.name),
                    })?;
                    units.push(Unit {
                        min: entry.min_value.unwrap_or(0.0),
                        max: entry.max_value.unwrap_or(f64::INFINITY),
                        id,
                    });
                }
            }
            Ok(Group { feature, units })
        })
        .collect()
}

/// Return the column markers that do not agree with the unconformities of the model.
/// This is a stub: the list is empty.
pub(crate) fn column_disagreements(_recipe: &Recipe) -> Vec<Disagreement> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Return a recipe with two groups. The column is from the bottom: `a`, a marker,
    /// `b`, `c`. Thus `Group_0` has `c` and `b`, and `Group_1` has `a`.
    fn recipe(id_of_a: &str) -> Recipe {
        let text = format!(
            r#"
schema: LoopStructural.GeologicalModelRecipe
version: 2
model:
  bounding_box: {{origin: [0, 0, 0], maximum: [1, 1, 1], nsteps: [2, 2, 2]}}
  stratigraphic_column:
    elements:
      - {{name: a{id_of_a}}}
      - {{name: u, unconformity_type: erode}}
      - {{name: b, id: 2, min_value: 0, max_value: 5}}
      - {{name: c, id: 3, min_value: 5}}
    group_mapping: {{Group_0: young}}
"#
        );
        crate::recipe::parse(&text, false).expect("a valid recipe")
    }

    fn limits(group: &Group) -> Vec<(f64, f64, i64)> {
        group.units.iter().map(|u| (u.min, u.max, u.id)).collect()
    }

    #[test]
    fn two_groups_are_from_the_bottom() {
        let indices = HashMap::from([("young".to_string(), 0), ("Group_1".to_string(), 1)]);
        let groups = column_groups(&recipe(", id: 1"), &indices).expect("the groups");
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].feature, Some(1));
        assert_eq!(limits(&groups[0]), [(0.0, f64::INFINITY, 1)]);
        assert_eq!(groups[1].feature, Some(0));
        assert_eq!(limits(&groups[1]), [(5.0, f64::INFINITY, 3), (0.0, 5.0, 2)]);
    }

    #[test]
    fn a_missing_feature_gives_no_units() {
        // `Group_0` has a mapping, thus the feature with the name `Group_0` is not its
        // feature. The unit with no id is in a group with no feature: no error.
        let indices = HashMap::from([("Group_0".to_string(), 0)]);
        let groups = column_groups(&recipe(""), &indices).expect("the groups");
        assert_eq!(groups.len(), 2);
        for group in &groups {
            assert_eq!(group.feature, None);
            assert!(group.units.is_empty());
        }
    }

    #[test]
    fn a_unit_with_no_id_is_an_error() {
        let indices = HashMap::from([("Group_1".to_string(), 0)]);
        let error = column_groups(&recipe(""), &indices).expect_err("a unit with no id");
        assert!(
            matches!(&error, ModelError::Recipe { reason, .. } if reason.contains("unit a ")),
            "{error}"
        );
    }
}
