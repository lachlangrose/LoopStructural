//! The cuts and base restrictions of the features of a recipe.

use crate::error::ModelError;
use crate::fault::Region;
use crate::history::closure::fault_closure;
use crate::instructions::profile_of;
use crate::mesh::field::SupportField;
use crate::model::ModelSnapshot;
use crate::recipe::{FaultEntry, Feature, Keep, Recipe, UnconformityType};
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
/// `recipe` is the resolved recipe of the definition, with the values of the boundaries in
/// the cut entries (`Definition::recipe_with`). An entry with a NaN value is not valid.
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

/// The regions of `extents`, one for each extent, or `None` if a source has no field.
/// A region holds the field of its source with no regions applied. `fields` caches the
/// copies by slot.
fn regions_of(
    extents: &[Extent],
    indices: &HashMap<String, usize>,
    model: &ModelSnapshot,
    fields: &mut HashMap<usize, Arc<SupportField>>,
) -> Option<Vec<Region>> {
    extents
        .iter()
        .map(|e| {
            let i = indices.get(&e.source).copied()?;
            let source = model.features.get(i)?.as_ref()?;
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
        .collect()
}

/// The number of steps of a fault: the value of the recipe if it is 1 or more, else 10.
pub(crate) fn steps_of(entry: &FaultEntry) -> usize {
    entry
        .steps
        .and_then(|s| usize::try_from(s).ok())
        .filter(|&s| s >= 1)
        .unwrap_or(10)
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
    model: &mut ModelSnapshot,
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
        if !matches!(entry, Feature::Foliation(_) | Feature::Fault(_)) || blocked.contains(name) {
            continue;
        }
        let Some((slot, target)) = slot_of(name).and_then(|i| Some((i, field_of(i)?))) else {
            continue;
        };
        let extents = extents_of(recipe, name);
        if extents.is_empty() && target.regions.is_empty() {
            continue;
        }
        let regions = regions_of(&extents, indices, model, &mut fields);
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

/// Return the entry of the fault `name` of the recipe.
fn fault_entry<'a>(recipe: &'a Recipe, name: &str) -> Option<&'a FaultEntry> {
    recipe
        .model
        .features
        .iter()
        .flatten()
        .find_map(|f| match f {
            Feature::Fault(e) if e.name == name => Some(&**e),
            _ => None,
        })
}

/// Set the profile, displacement and steps of the faults `names` from the recipe. A
/// fault that is not in `fault_indices` or not in the recipe stays as it is. It solves
/// nothing. A fault that has cuts gets the regions of its cut sources in the 3 lists of
/// `Fault::regions`; a cut source with no field leaves the regions as they are.
///
/// The `Arc<Fault>` of a fault changes only if a value differs. The frame is cloned.
///
/// A bad profile gives `ModelError::Instructions`.
pub(crate) fn refresh_faults(
    recipe: &Recipe,
    names: &[String],
    indices: &HashMap<String, usize>,
    fault_indices: &HashMap<String, usize>,
    model: &mut ModelSnapshot,
) -> Result<(), ModelError> {
    for name in names {
        let (Some(&i), Some(entry)) = (fault_indices.get(name), fault_entry(recipe, name)) else {
            continue;
        };
        let extents = extents_of(recipe, name);
        let regions = if extents.is_empty()
            && model
                .chain
                .faults
                .get(i)
                .is_none_or(|f| f.regions[0].is_empty())
        {
            None
        } else {
            regions_of(&extents, indices, model, &mut HashMap::new())
        };
        let Some(slot) = model.chain.faults.get_mut(i) else {
            continue;
        };
        if let Some(regions) = regions {
            let fault = Arc::make_mut(slot);
            fault.regions = [regions.clone(), regions.clone(), regions];
        }
        let profile = profile_of(entry)?;
        let steps = steps_of(entry);
        // `Profile` has no equality: its debug text holds every value.
        let same = slot.displacement == entry.displacement
            && slot.steps == steps
            && format!("{:?}", slot.profile) == format!("{profile:?}");
        if !same {
            let fault = Arc::make_mut(slot);
            fault.profile = profile;
            fault.displacement = entry.displacement;
            fault.steps = steps;
        }
    }
    Ok(())
}

/// Set the restore order of each built feature and the cutters of each built fault.
///
/// The order of a foliation is the closure of its `faults` list. The cutters of a
/// fault, and the order of its slot feature, are the closure of the `faults` list of
/// the fault. Each order is in chain indices, without the faults with displacement 0.
/// A closure error (a cycle) is returned.
pub(crate) fn link_faults(
    recipe: &Recipe,
    indices: &HashMap<String, usize>,
    fault_indices: &HashMap<String, usize>,
    model: &mut ModelSnapshot,
) -> Result<(), ModelError> {
    for entry in recipe.model.features.iter().flatten() {
        let Some(&slot) = indices.get(entry.name()) else {
            continue;
        };
        let is_fault = matches!(entry, Feature::Fault(_));
        if is_fault && !fault_indices.contains_key(entry.name()) {
            continue;
        }
        let closure = fault_closure(recipe, entry.faults_and_frame().0)?;
        let order: Vec<usize> = closure
            .order
            .iter()
            .filter(|n| fault_entry(recipe, n).is_some_and(|f| f.displacement != 0.0))
            .filter_map(|n| fault_indices.get(n).copied())
            .collect();
        if is_fault
            && let Some(&i) = fault_indices.get(entry.name())
            && let Some(fault) = model.chain.faults.get_mut(i)
            && fault.cutters != order
        {
            Arc::make_mut(fault).cutters = order.clone();
        }
        let Some(Some(feature)) = model.features.get_mut(slot) else {
            continue;
        };
        if feature.order != order {
            Arc::make_mut(feature).order = order;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::definition::Definition;
    use crate::fault::GridField;
    use crate::mesh::field::SupportField;
    use loop_common_core::grid::StructuredGrid3D;

    /// Make the definition of a version 3 text.
    fn definition(text: &str) -> Definition {
        let source = crate::history::parse_history(text, false).expect("history");
        Definition::load(source, None).expect("definition")
    }

    /// Return a recipe with three groups. The group function `B` has two list entries
    /// (an erosional one of 10 and an onlap one of 12) and one cut by `A`.
    fn recipe() -> Recipe {
        let def = definition(
            r#"
schema: LoopStructural.GeologicalModelRecipe
version: 3
model:
  bounding_box: {origin: [0, 0, 0], maximum: [1, 1, 1], nsteps: [2, 2, 2]}
  history:
    - {kind: unit, name: a1, thickness: 1, group: {name: gA, feature: A, base_value: 0}}
    - {kind: unconformity, name: E, type: erode}
    - {kind: unit, name: b1, thickness: 2, group: {name: gB, feature: B, base_value: 10}}
    - {kind: unconformity, name: O, type: erode}
    - {kind: unit, name: c1, thickness: 3, group: {name: gC, feature: C, base_value: 20}}
  features:
    - {kind: foliation, name: A}
    - {kind: foliation, name: B}
    - {kind: foliation, name: C}
"#,
        );
        def.recipe().clone()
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
    fn limits(model: &ModelSnapshot, i: usize) -> Vec<(f64, bool)> {
        let regions = &model.features[i].as_ref().expect("a field").regions;
        regions
            .iter()
            .map(|r| match r {
                Region::Unconformity { value, sign, .. } => (*value, *sign),
                Region::Sign { .. } => panic!("not an unconformity region"),
                Region::Abut { .. } => panic!("not an unconformity region"),
            })
            .collect()
    }

    fn indices() -> HashMap<String, usize> {
        HashMap::from([
            ("A".to_string(), 0),
            ("B".to_string(), 1),
            ("C".to_string(), 2),
        ])
    }

    #[test]
    fn list_entries_come_before_cuts() {
        let got: Vec<_> = extents_of(&recipe(), "B")
            .into_iter()
            .map(|e| (e.source, e.value, e.keep))
            .collect();
        let want = [("B", 10.0, Keep::Above), ("C", 20.0, Keep::Below)];
        assert_eq!(got, want.map(|(s, v, k)| (s.to_string(), v, k)));
    }

    #[test]
    fn old_regions_are_removed() {
        let mut recipe = recipe();
        let mut model = crate::load::empty_model(&recipe).expect("a model");
        model.features = vec![feature("A"), feature("B"), feature("C")];
        let blocked = BTreeSet::new();
        assert!(apply_extents(&recipe, &blocked, &indices(), &mut model).is_empty());
        assert_eq!(limits(&model, 0), [(10.0, true), (20.0, true)]);
        assert_eq!(limits(&model, 1), [(10.0, false), (20.0, true)]);
        assert_eq!(limits(&model, 2), [(20.0, false)]);
        recipe.model.unconformities = None;
        assert!(apply_extents(&recipe, &blocked, &indices(), &mut model).is_empty());
        assert_eq!(limits(&model, 1), [(20.0, true)]);
        assert_eq!(limits(&model, 2), []);
    }

    #[test]
    fn a_source_with_no_field_removes_the_field_of_the_target() {
        let recipe = recipe();
        let mut model = crate::load::empty_model(&recipe).expect("a model");
        model.features = vec![feature("A"), None, feature("C")];
        let lost = apply_extents(&recipe, &BTreeSet::new(), &indices(), &mut model);
        assert_eq!(lost, ["A"]);
        assert!(model.features[0].is_none());
    }

    /// Return the recipe of one foliation `name` that has a cut by itself.
    fn self_cut(name: &str, keep: &str, value: f64) -> Recipe {
        let def = definition(&format!(
            r#"
schema: LoopStructural.GeologicalModelRecipe
version: 3
model:
  bounding_box: {{origin: [0, 0, 0], maximum: [1, 1, 1], nsteps: [2, 2, 2]}}
  history: []
  features:
    - {{kind: foliation, name: {name}, cut_by: [{{feature: {name}, keep: {keep}, value: {value}}}]}}
"#
        ));
        def.recipe().clone()
    }

    /// Return the recipe of two groups with one unconformity between them.
    fn contact(kind: &str) -> Recipe {
        let def = definition(&format!(
            r#"
schema: LoopStructural.GeologicalModelRecipe
version: 3
model:
  bounding_box: {{origin: [0, 0, 0], maximum: [1, 1, 1], nsteps: [2, 2, 2]}}
  history:
    - {{kind: unit, name: a1, thickness: 1, group: {{name: gA, feature: A, base_value: 0}}}}
    - {{kind: unconformity, name: U, type: {kind}}}
    - {{kind: unit, name: b1, thickness: 2, group: {{name: gB, feature: B, base_value: 10}}}}
  features:
    - {{kind: foliation, name: A}}
    - {{kind: foliation, name: B}}
"#
        ));
        def.recipe().clone()
    }

    #[test]
    fn a_self_cut_gives_the_extent_of_the_list_entry() {
        // Erosional: the feature keeps the side above the value.
        let erode = extents_of(&contact("erode"), "B");
        assert_eq!(erode.len(), 1);
        assert_eq!(erode[0].keep, Keep::Above);
        assert_eq!(
            extents_of(&self_cut("B", "above", erode[0].value), "B"),
            erode
        );
        // Onlap: the feature keeps the side below the value.
        let onlap = extents_of(&contact("onlap"), "A");
        assert_eq!(onlap.len(), 1);
        assert_eq!(onlap[0].keep, Keep::Below);
        assert_eq!(
            extents_of(&self_cut("A", "below", onlap[0].value), "A"),
            onlap
        );
    }

    /// Return a resolved recipe with 3 faults and a foliation that lists them.
    fn fault_recipe() -> Recipe {
        let text = r#"
schema: LoopStructural.GeologicalModelRecipe
version: 3
model:
  bounding_box: {origin: [0, 0, 0], maximum: [1, 1, 1], nsteps: [2, 2, 2]}
  features:
    - {kind: fault, name: f0, displacement: 5}
    - {kind: fault, name: f1, displacement: 0}
    - {kind: fault, name: f2, displacement: 7, steps: 4}
    - {kind: foliation, name: s, faults: [f2, f1, f0, gone]}
"#;
        // A resolved recipe: the test does not need a history.
        serde_yaml_ng::from_str(text).expect("a valid recipe")
    }

    /// Return a fault with the value of the recipe of `fault_recipe` for `f0`.
    fn fault(displacement: f64, steps: usize) -> Arc<crate::fault::Fault> {
        let grid = || GridField {
            grid: StructuredGrid3D::new([0.0; 3], [2; 3], [1.0; 3]),
            frame: None,
            values: vec![0.0; 8],
        };
        Arc::new(crate::fault::Fault {
            frame: [grid().into(), grid().into(), grid().into()],
            cutters: Vec::new(),
            regions: Default::default(),
            profile: crate::instructions::profile_of(
                fault_entry(&fault_recipe(), "f0").expect("an entry"),
            )
            .expect("a profile"),
            displacement,
            steps,
        })
    }

    fn fault_maps() -> (HashMap<String, usize>, HashMap<String, usize>) {
        let faults = ["f0", "f1", "f2"]
            .iter()
            .enumerate()
            .map(|(i, n)| (n.to_string(), i))
            .collect();
        (HashMap::from([("s".to_string(), 0)]), faults)
    }

    #[test]
    fn order_skips_zero_displacement_and_unknown_faults() {
        let recipe = fault_recipe();
        let mut model = crate::load::empty_model(&recipe).expect("a model");
        model.features = vec![feature("s")];
        let (indices, faults) = fault_maps();
        link_faults(&recipe, &indices, &faults, &mut model).unwrap();
        assert_eq!(model.features[0].as_ref().unwrap().order, [2, 0]);
    }

    #[test]
    fn a_missing_or_bad_steps_value_gives_10() {
        let entry = |steps: Option<i64>| {
            let mut e = fault_entry(&fault_recipe(), "f0")
                .expect("an entry")
                .clone();
            e.steps = steps;
            e
        };
        assert_eq!(steps_of(&entry(None)), 10);
        assert_eq!(steps_of(&entry(Some(0))), 10);
        assert_eq!(steps_of(&entry(Some(-3))), 10);
        assert_eq!(steps_of(&entry(Some(4))), 4);
    }

    #[test]
    fn displacement_and_steps_come_from_the_recipe() {
        let recipe = fault_recipe();
        let mut model = crate::load::empty_model(&recipe).expect("a model");
        model.chain.faults = vec![fault(1.0, 10), fault(0.0, 10), fault(7.0, 4)];
        let before = model.chain.faults.clone();
        let (indices, faults) = fault_maps();
        let names: Vec<String> = ["f0", "f1", "f2"].map(String::from).to_vec();
        refresh_faults(&recipe, &names, &indices, &faults, &mut model).unwrap();
        let got = &model.chain.faults;
        assert!(!Arc::ptr_eq(&got[0], &before[0]));
        assert_eq!(got[0].displacement, 5.0);
        assert_eq!(got[1].displacement, 0.0);
        assert!(Arc::ptr_eq(&got[1], &before[1]));
        assert!(Arc::ptr_eq(&got[2], &before[2]));
        assert_eq!(got[2].steps, 4);
    }
}
