//! The cuts and base restrictions of the features of a recipe.

use crate::error::ModelError;
use crate::fault::Region;
use crate::model::Model;
use crate::recipe::{Feature, Keep, Recipe, UnconformityType};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

/// One limit of a feature: it has values only where the solved field of `source` is on
/// the side `keep` of `value`.
#[derive(Debug, Clone, PartialEq)]
pub struct Extent {
    /// The name of the feature whose solved field gives the limit.
    pub source: String,
    /// The value of the source field at the limit.
    pub value: f64,
    /// The side of the value that the feature keeps.
    pub keep: Keep,
}

/// Return the extents of a feature of any kind.
///
/// First come the entries of the unconformity list that name the feature (the feature
/// is its own source), then its `cut_by` entries. The order and the age of the features
/// make no extent.
pub(crate) fn extents_of(recipe: &Recipe, feature: &str) -> Vec<Extent> {
    let list = recipe.model.unconformities.iter().flatten();
    let mut extents: Vec<Extent> = list
        .filter(|u| u.feature == feature)
        .map(|u| Extent {
            source: u.feature.clone(),
            value: u.value,
            keep: match u.kind {
                UnconformityType::Erosional => Keep::Above,
                UnconformityType::Onlap => Keep::Below,
            },
        })
        .collect();
    let mut features = recipe.model.features.iter().flatten();
    if let Some(f) = features.find(|f| f.name() == feature) {
        extents.extend(f.cuts_and_regions().0.iter().map(|c| Extent {
            source: c.feature.clone(),
            value: c.value,
            keep: c.keep,
        }));
    }
    extents
}

/// Set the regions of each foliation of `recipe` that is not in `blocked` and has a
/// field. The new list replaces the old list. A region holds the field of its source
/// with no regions applied.
///
/// Return the names of the foliations that lose their field because a source has none.
pub(crate) fn apply_extents(
    recipe: &Recipe,
    blocked: &BTreeSet<String>,
    indices: &HashMap<String, usize>,
    model: &mut Model,
) -> Vec<String> {
    let slot_of = |name: &str| indices.get(name).copied();
    let field_of = |i: usize| model.features.get(i).and_then(Option::as_ref);
    // shortcut: each update clones each source field; add a cache only if a measurement
    // shows a need.
    let mut fields = HashMap::new();
    // All changes come from the input model. None: the target loses its field.
    let mut changes: Vec<(usize, Option<Vec<Region>>)> = Vec::new();
    let mut lost = Vec::new();
    for entry in recipe.model.features.iter().flatten() {
        let name = entry.name();
        if !matches!(entry, Feature::Foliation(_)) || blocked.contains(name) {
            continue;
        }
        let Some((slot, target)) = slot_of(name).and_then(|i| Some((i, field_of(i)?))) else {
            continue;
        };
        let extents = extents_of(recipe, name);
        if extents.is_empty() && target.regions.is_empty() {
            continue;
        }
        let regions: Option<Vec<Region>> = extents
            .iter()
            .map(|e| {
                let i = slot_of(&e.source)?;
                let source = field_of(i)?;
                let field = fields
                    .entry(i)
                    .or_insert_with(|| Arc::new(source.field.clone()));
                Some(Region::Unconformity {
                    field: field.clone(),
                    faults: source.order.clone(),
                    value: e.value,
                    sign: e.keep == Keep::Below,
                })
            })
            .collect();
        if regions.is_none() {
            lost.push(name.to_string());
        }
        changes.push((slot, regions));
    }
    for (i, regions) in changes {
        match (regions, &mut model.features[i]) {
            (Some(regions), Some(feature)) => Arc::make_mut(feature).regions = regions,
            (_, slot) => *slot = None,
        }
    }
    lost
}

/// Set the cut regions, profile, displacement and steps of the faults `names` from the
/// recipe and the solved fields of their cut sources. It solves nothing. Not built yet: it
/// always gives an error.
pub(crate) fn refresh_faults(
    recipe: &Recipe,
    names: &[String],
    indices: &HashMap<String, usize>,
    fault_indices: &HashMap<String, usize>,
    model: &mut Model,
) -> Result<(), ModelError> {
    let _ = (recipe, names, indices, fault_indices, model);
    Err(ModelError::Edit {
        reason: "refresh_faults is not built yet".to_string(),
    })
}

/// Set `Feature::order` of each built foliation from its faults. Not built yet: it changes
/// nothing.
pub(crate) fn link_faults(
    recipe: &Recipe,
    indices: &HashMap<String, usize>,
    fault_indices: &HashMap<String, usize>,
    model: &mut Model,
) {
    let _ = (recipe, indices, fault_indices, model);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fault::GridField;
    use crate::mesh::field::SupportField;
    use loop_common_core::grid::StructuredGrid3D;

    /// Return a recipe: `base` has two list entries and one cut by `top`.
    fn recipe() -> Recipe {
        let text = r#"
schema: LoopStructural.GeologicalModelRecipe
version: 2
model:
  bounding_box: {origin: [0, 0, 0], maximum: [1, 1, 1], nsteps: [2, 2, 2]}
  stratigraphic_column: {elements: [], group_mapping: {}}
  features:
    - {kind: foliation, name: top}
    - {kind: foliation, name: base, cut_by: [{feature: top, keep: below, value: 3}]}
  unconformities:
    - {feature: base, type: onlap, value: 1}
    - {feature: top, type: erosional, value: 9}
    - {feature: base, type: erosional, value: 2}
"#;
        crate::recipe::parse(text, false).expect("a valid recipe")
    }

    /// Return a model feature with one old region.
    fn feature(name: &str) -> Option<Arc<crate::model::Feature>> {
        let field = SupportField::Grid(GridField {
            grid: StructuredGrid3D::new([0.0; 3], [2; 3], [1.0; 3]),
            frame: None,
            values: vec![0.0; 8],
        });
        let old = Region::Unconformity {
            field: Arc::new(field.clone()),
            faults: Vec::new(),
            value: -1.0,
            sign: true,
        };
        Some(Arc::new(crate::model::Feature {
            name: name.to_string(),
            field,
            order: Vec::new(),
            regions: vec![old],
        }))
    }

    /// Return the value and the sign of each region of the feature in slot `i`.
    fn limits(model: &Model, i: usize) -> Vec<(f64, bool)> {
        let regions = &model.features[i].as_ref().expect("a field").regions;
        regions
            .iter()
            .map(|r| match r {
                Region::Unconformity { value, sign, .. } => (*value, *sign),
                Region::Sign { .. } => panic!("not an unconformity region"),
            })
            .collect()
    }

    fn indices() -> HashMap<String, usize> {
        HashMap::from([("top".to_string(), 0), ("base".to_string(), 1)])
    }

    #[test]
    fn list_entries_come_before_cuts() {
        let got: Vec<_> = extents_of(&recipe(), "base")
            .into_iter()
            .map(|e| (e.source, e.value, e.keep))
            .collect();
        let want = [
            ("base", 1.0, Keep::Below),
            ("base", 2.0, Keep::Above),
            ("top", 3.0, Keep::Below),
        ];
        assert_eq!(got, want.map(|(s, v, k)| (s.to_string(), v, k)));
    }

    #[test]
    fn old_regions_are_removed() {
        let mut recipe = recipe();
        let mut model = crate::load::empty_model(&recipe).expect("a model");
        model.features = vec![feature("top"), feature("base")];
        let blocked = BTreeSet::new();
        assert!(apply_extents(&recipe, &blocked, &indices(), &mut model).is_empty());
        assert_eq!(limits(&model, 0), [(9.0, false)]);
        assert_eq!(limits(&model, 1), [(1.0, true), (2.0, false), (3.0, true)]);
        recipe.model.unconformities = None;
        assert!(apply_extents(&recipe, &blocked, &indices(), &mut model).is_empty());
        assert_eq!(limits(&model, 0), []);
        assert_eq!(limits(&model, 1), [(3.0, true)]);
    }

    #[test]
    fn a_source_with_no_field_removes_the_field_of_the_target() {
        let recipe = recipe();
        let mut model = crate::load::empty_model(&recipe).expect("a model");
        model.features = vec![None, feature("base")];
        let lost = apply_extents(&recipe, &BTreeSet::new(), &indices(), &mut model);
        assert_eq!(lost, ["base"]);
        assert!(model.features[1].is_none());
    }
}
