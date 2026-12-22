//! The cuts and base restrictions of the features of a recipe.

use crate::definition::Definition;
use crate::error::ModelError;
use crate::fault::{Region, Side};
use crate::history::closure::fault_closure;
use crate::instructions::{fault_geometry, profile_of};
use crate::mesh::field::SupportField;
use crate::model::ModelSnapshot;
use crate::recipe::{self, FaultEntry, Feature, Keep, Recipe, RegionKind, UnconformityType};
use crate::region_frame::RegionFrame;
use std::collections::{BTreeMap, BTreeSet, HashMap};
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

/// The frames of the region entries: for each holder, the frame of each entry by entry index.
pub(crate) type RegionFrames = BTreeMap<String, BTreeMap<usize, RegionFrame>>;

/// The deepest chain of sources that `holder_regions` follows. A deeper chain gives `None`.
const MAX_DEPTH: usize = 64;

/// The maps that the regions of a feature need.
struct Maps<'a> {
    recipe: &'a Recipe,
    indices: &'a HashMap<String, usize>,
    fault_indices: &'a HashMap<String, usize>,
    frames: &'a RegionFrames,
}

/// The regions of the feature `name`: the regions of its cuts, then the regions of its
/// `positive` and `negative` entries. An `everywhere` entry gives none.
///
/// A fault source gives `Region::Sign`. Any other source gives `Region::FeatureSign`, with
/// the new regions of the source as `extents`. The result is `None` if a source has no field,
/// a source fault is not built, or an entry has no frame.
fn holder_regions(
    maps: &Maps,
    name: &str,
    model: &ModelSnapshot,
    fields: &mut HashMap<usize, Arc<SupportField>>,
    depth: usize,
) -> Option<(Vec<Region>, Vec<Region>)> {
    if depth > MAX_DEPTH {
        return None;
    }
    let cuts = regions_of(&extents_of(maps.recipe, name), maps.indices, model, fields)?;
    let mut features = maps.recipe.model.features.iter().flatten();
    let entries = features
        .find(|f| f.name() == name)
        .map_or(&[][..], |f| f.cuts_and_regions().1);
    let mut signs = Vec::new();
    for (i, entry) in entries.iter().enumerate() {
        if entry.kind == RegionKind::Everywhere {
            continue;
        }
        let positive = entry.kind == RegionKind::Positive;
        let source = entry.feature.as_deref()?;
        let frame = maps.frames.get(name)?.get(&i)?;
        if fault_entry(maps.recipe, source).is_some() {
            signs.push(Region::Sign {
                positive,
                fault: *maps.fault_indices.get(source)?,
                vector: Some(frame.vector),
                point: Some(frame.point),
            });
            continue;
        }
        let slot = *maps.indices.get(source)?;
        let built = model.features.get(slot)?.as_ref()?;
        let field = fields
            .entry(slot)
            .or_insert_with(|| Arc::new(built.field.clone()))
            .clone();
        let (mut extents, more) = holder_regions(maps, source, model, fields, depth + 1)?;
        extents.extend(more);
        signs.push(Region::FeatureSign {
            positive,
            field,
            faults: built.order.clone(),
            extents,
            point: frame.point,
            vector: frame.vector,
        });
    }
    Some((cuts, signs))
}

/// Return true if the recipe gives the feature `name` a `positive` or `negative` region entry.
fn has_sign_entries(recipe: &Recipe, name: &str) -> bool {
    let mut features = recipe.model.features.iter().flatten();
    features.find(|f| f.name() == name).is_some_and(|f| {
        f.cuts_and_regions()
            .1
            .iter()
            .any(|r| r.kind != RegionKind::Everywhere)
    })
}

/// The number of steps of a fault: the value of the recipe if it is 1 or more, else 10.
pub(crate) fn steps_of(entry: &FaultEntry) -> usize {
    entry
        .steps
        .and_then(|s| usize::try_from(s).ok())
        .filter(|&s| s >= 1)
        .unwrap_or(10)
}

/// Set the regions of each foliation, domain fault and fault of `recipe` that is not in
/// `blocked` and has a field, with no region frames. See `apply_extents_framed`. Only the
/// unit tests use it.
#[cfg(test)]
pub(crate) fn apply_extents(
    recipe: &Recipe,
    blocked: &BTreeSet<String>,
    indices: &HashMap<String, usize>,
    fault_indices: &HashMap<String, usize>,
    model: &mut ModelSnapshot,
) -> Vec<String> {
    let frames = RegionFrames::new();
    apply_extents_framed(recipe, blocked, indices, fault_indices, &frames, model)
}

/// Set the regions of each foliation, domain fault and fault of `recipe` that is not in
/// `blocked` and has a field. The new list replaces the old list. A region holds the field of
/// its source with no regions applied. The features are handled in the build order of the
/// recipe.
///
/// First come the regions of the cuts. Then a `positive` or `negative` entry gives
/// `Region::FeatureSign` (a foliation or domain fault source, with the new regions of the
/// source as `extents`) or `Region::Sign` (a fault source), with the frame of the entry in
/// `frames`. An `everywhere` entry gives none.
///
/// The slot feature of a fault that is in `fault_indices` gets a copy of `regions[0]` of
/// the fault in the chain: the cuts, the abuts and the regions. `refresh_faults` must run
/// before.
///
/// Return the names of the features that lose their field because a source has none, or an
/// entry has no frame.
pub(crate) fn apply_extents_framed(
    recipe: &Recipe,
    blocked: &BTreeSet<String>,
    indices: &HashMap<String, usize>,
    fault_indices: &HashMap<String, usize>,
    frames: &RegionFrames,
    model: &mut ModelSnapshot,
) -> Vec<String> {
    let slot_of = |name: &str| indices.get(name).copied();
    let field_of = |i: usize| model.features.get(i).and_then(Option::as_ref);
    let maps = Maps {
        recipe,
        indices,
        fault_indices,
        frames,
    };
    let by_name: HashMap<&str, &Feature> = recipe
        .model
        .features
        .iter()
        .flatten()
        .map(|f| (f.name(), f))
        .collect();
    let order = recipe
        .build_order()
        .unwrap_or_else(|_| by_name.keys().map(|n| n.to_string()).collect());
    // shortcut: each update clones each source field; add a cache only if a measurement
    // shows a need.
    let mut fields = HashMap::new();
    // All changes come from the input model. None: the target loses its field.
    let mut changes: Vec<(usize, Option<Vec<Region>>)> = Vec::new();
    let mut lost = Vec::new();
    for name in &order {
        let Some(&entry) = by_name.get(name.as_str()) else {
            continue;
        };
        if !matches!(
            entry,
            Feature::Foliation(_)
                | Feature::Fault(_)
                | Feature::DomainFault(_)
                | Feature::Intrusion(_)
        ) || blocked.contains(name)
        {
            continue;
        }
        let Some((slot, target)) = slot_of(name).and_then(|i| Some((i, field_of(i)?))) else {
            continue;
        };
        let extents = extents_of(recipe, name);
        // A fault in the chain: its slot feature has the cuts and the abuts of the fault.
        let chain_regions = match entry {
            Feature::Fault(_) => fault_indices
                .get(name)
                .and_then(|&i| model.chain.faults.get(i))
                .map(|f| f.regions[0].clone()),
            _ => None,
        };
        if extents.is_empty()
            && !has_sign_entries(recipe, name)
            && target.regions.is_empty()
            && chain_regions.as_ref().is_none_or(Vec::is_empty)
        {
            continue;
        }
        let mut regions = holder_regions(&maps, name, model, &mut fields, 0).map(|(mut c, s)| {
            c.extend(s);
            c
        });
        if regions.is_none() {
            lost.push(name.to_string());
        } else if chain_regions.is_some() {
            regions = chain_regions;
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

/// The plane of an abutted fault: the centre and the unit normal that the engine uses for it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct AbutPlane {
    /// `FaultGeometry::center`, world coordinates.
    pub centre: [f64; 3],
    /// `FaultGeometry::normal`.
    pub normal: [f64; 3],
}

/// The planes of the abutted faults, by name.
pub(crate) type AbutPlanes = HashMap<String, AbutPlane>;

/// Return the plane of each fault that a fault of the recipe abuts. The abutting fault and the
/// abutted fault are not in `blocked`. The plane comes from `fault_geometry` (spec 019); it
/// solves nothing. An error of `fault_geometry` is returned.
pub(crate) fn abut_planes(
    def: &Definition,
    blocked: &BTreeSet<String>,
) -> Result<AbutPlanes, ModelError> {
    let recipe = def.recipe();
    let mut planes = AbutPlanes::new();
    for feature in recipe.model.features.iter().flatten() {
        let Feature::Fault(entry) = feature else {
            continue;
        };
        if blocked.contains(&entry.name) {
            continue;
        }
        for abut in entry.abuts.iter().flatten() {
            if blocked.contains(&abut.fault) || planes.contains_key(&abut.fault) {
                continue;
            }
            let Some(other) = fault_entry(recipe, &abut.fault) else {
                continue;
            };
            let (geometry, _) = fault_geometry(def, other)?;
            planes.insert(
                abut.fault.clone(),
                AbutPlane {
                    centre: geometry.center,
                    normal: geometry.normal,
                },
            );
        }
    }
    Ok(planes)
}

/// Return the abut regions of the fault `name`, one for each entry of its `abuts` list, in list
/// order. An abutted fault that is not in `fault_indices`, or has no plane, gives
/// `ModelError::Instructions` with the reason "fault B is not built; call update".
fn abut_regions(
    recipe: &Recipe,
    name: &str,
    planes: &AbutPlanes,
    fault_indices: &HashMap<String, usize>,
) -> Result<Vec<Region>, ModelError> {
    let Some(entry) = fault_entry(recipe, name) else {
        return Ok(Vec::new());
    };
    entry
        .abuts
        .iter()
        .flatten()
        .map(
            |abut| match (fault_indices.get(&abut.fault), planes.get(&abut.fault)) {
                (Some(&fault), Some(plane)) => Ok(Region::Abut {
                    positive: abut.side == recipe::Side::Positive,
                    fault,
                    normal: plane.normal,
                    centre: plane.centre,
                }),
                _ => Err(ModelError::Instructions {
                    feature: name.to_string(),
                    reason: format!("fault {} is not built; call update", abut.fault),
                }),
            },
        )
        .collect()
}

/// Return true if the 2 lists hold the same regions. A `Sign` region is never equal to another.
/// A `FeatureSign` region is equal to another if all its values are equal and the 2 fields are
/// the same `Arc`.
fn same_regions(a: &[Region], b: &[Region]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|pair| match pair {
            (
                Region::Abut {
                    positive,
                    fault,
                    normal,
                    centre,
                },
                Region::Abut {
                    positive: p,
                    fault: f,
                    normal: n,
                    centre: c,
                },
            ) => positive == p && fault == f && normal == n && centre == c,
            (
                Region::Unconformity {
                    field,
                    faults,
                    value,
                    sign,
                },
                Region::Unconformity {
                    field: fi,
                    faults: fa,
                    value: v,
                    sign: s,
                },
            ) => Arc::ptr_eq(field, fi) && faults == fa && value == v && sign == s,
            (
                Region::FeatureSign {
                    positive,
                    field,
                    faults,
                    extents,
                    point,
                    vector,
                },
                Region::FeatureSign {
                    positive: po,
                    field: fi,
                    faults: fa,
                    extents: ex,
                    point: pt,
                    vector: ve,
                },
            ) => {
                positive == po
                    && Arc::ptr_eq(field, fi)
                    && faults == fa
                    && point == pt
                    && vector == ve
                    && same_regions(extents, ex)
            }
            _ => false,
        })
}

/// Set the profile, displacement and steps of the faults `names` from the recipe, with no
/// region frames. See `refresh_faults_framed`. Only the unit tests use it.
#[cfg(test)]
pub(crate) fn refresh_faults(
    recipe: &Recipe,
    names: &[String],
    indices: &HashMap<String, usize>,
    fault_indices: &HashMap<String, usize>,
    planes: &AbutPlanes,
    model: &mut ModelSnapshot,
) -> Result<(), ModelError> {
    let frames = RegionFrames::new();
    refresh_faults_framed(
        recipe,
        names,
        indices,
        fault_indices,
        planes,
        &frames,
        model,
    )
}

/// Set the profile, displacement and steps of the faults `names` from the recipe. A
/// fault that is not in `fault_indices` or not in the recipe stays as it is. It solves
/// nothing. A fault that has cuts or regions gets the regions of its cut sources and of its
/// `positive` and `negative` entries (with the frames in `frames`) in the 3 lists of
/// `Fault::regions`; a source with no field leaves these regions as they are. A fault
/// that abuts gets the abut regions in `regions[0]` only: `[cuts + abuts + regions,
/// cuts + regions, cuts + regions]`.
///
/// The `Arc<Fault>` of a fault changes only if a value differs. The frame is cloned.
///
/// A bad profile gives `ModelError::Instructions`. An abutted fault that has no index or no
/// plane gives `ModelError::Instructions`.
pub(crate) fn refresh_faults_framed(
    recipe: &Recipe,
    names: &[String],
    indices: &HashMap<String, usize>,
    fault_indices: &HashMap<String, usize>,
    planes: &AbutPlanes,
    frames: &RegionFrames,
    model: &mut ModelSnapshot,
) -> Result<(), ModelError> {
    let maps = Maps {
        recipe,
        indices,
        fault_indices,
        frames,
    };
    for name in names {
        let (Some(&i), Some(entry)) = (fault_indices.get(name), fault_entry(recipe, name)) else {
            continue;
        };
        let extents = extents_of(recipe, name);
        let abuts = abut_regions(recipe, name, planes, fault_indices)?;
        let old = model.chain.faults.get(i).map(|f| f.regions.clone());
        let skip = extents.is_empty()
            && !has_sign_entries(recipe, name)
            && abuts.is_empty()
            && old.as_ref().is_none_or(|l| l.iter().all(Vec::is_empty));
        let regions = if skip {
            None
        } else {
            // A source with no field keeps the old regions (`regions[1]`).
            let found = holder_regions(&maps, name, model, &mut HashMap::new(), 0)
                .or_else(|| old.as_ref().map(|l| (l[1].clone(), Vec::new())));
            found.map(|(cuts, signs)| {
                let mut first = cuts.clone();
                first.extend(abuts);
                first.extend(signs.iter().cloned());
                let mut second = cuts;
                second.extend(signs);
                [first, second.clone(), second]
            })
        };
        let Some(slot) = model.chain.faults.get_mut(i) else {
            continue;
        };
        if let Some(regions) = regions
            && !slot
                .regions
                .iter()
                .zip(&regions)
                .all(|(a, b)| same_regions(a, b))
        {
            Arc::make_mut(slot).regions = regions;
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

/// Return one warning for each abut whose stated side differs from the side that Python
/// infers: the median of coordinate 0 of the abutted fault at the data points of the
/// abutting fault (the rows of coordinate 0 of `prepared_data`, finite X, Y, Z). The
/// inferred side is 1 if the median of the finite values is above 0, else -1 (also when no
/// value is finite), as Python `add_abutting_fault`. Only the faults in `fault_indices` are
/// checked.
pub(crate) fn abut_warnings(
    def: &Definition,
    fault_indices: &HashMap<String, usize>,
    model: &ModelSnapshot,
) -> Result<Vec<String>, ModelError> {
    let n = model.chain.faults.len();
    let (free, none) = (vec![Side::Free; n], vec![false; n]);
    let mut warnings = Vec::new();
    for feature in def.recipe().model.features.iter().flatten() {
        let Feature::Fault(entry) = feature else {
            continue;
        };
        if !fault_indices.contains_key(&entry.name) || entry.abuts.is_none() {
            continue;
        }
        let data = def.prepared_data(&entry.name)?;
        let column = |name: &str| -> &[f64] {
            data.columns
                .iter()
                .find(|(c, _)| *c == name)
                .map_or(&[][..], |(_, v)| v.as_slice())
        };
        let (x, y, z, coord) = (column("X"), column("Y"), column("Z"), column("coord"));
        let points: Vec<[f64; 3]> = (0..data.rows)
            .filter(|&r| coord[r] == 0.0)
            .map(|r| [x[r], y[r], z[r]])
            .filter(|p| p.iter().all(|c| c.is_finite()))
            .collect();
        for abut in entry.abuts.iter().flatten() {
            let Some(&other) = fault_indices.get(&abut.fault) else {
                continue;
            };
            let mut values: Vec<f64> = points
                .iter()
                .map(|&p| model.chain.frame_value(other, 0, p, &free, &none))
                .filter(|v| v.is_finite())
                .collect();
            values.sort_by(f64::total_cmp);
            let m = values.len();
            let median = match m {
                0 => f64::NAN,
                _ if m % 2 == 1 => values[m / 2],
                _ => (values[m / 2 - 1] + values[m / 2]) / 2.0,
            };
            let inferred = if median > 0.0 {
                recipe::Side::Positive
            } else {
                recipe::Side::Negative
            };
            if inferred != abut.side {
                let side = if abut.side == recipe::Side::Positive {
                    1
                } else {
                    -1
                };
                warnings.push(format!(
                    "fault {}: it abuts the fault {} on side {side}, but the median of {} at the data points of {} is on the other side",
                    entry.name, abut.fault, abut.fault, entry.name
                ));
            }
        }
    }
    Ok(warnings)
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
            data: vec![0.0; 8].into(),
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
                Region::Abut { .. } | Region::FeatureSign { .. } => {
                    panic!("not an unconformity region")
                }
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
        assert!(
            apply_extents(&recipe, &blocked, &indices(), &HashMap::new(), &mut model).is_empty()
        );
        assert_eq!(limits(&model, 0), [(10.0, true), (20.0, true)]);
        assert_eq!(limits(&model, 1), [(10.0, false), (20.0, true)]);
        assert_eq!(limits(&model, 2), [(20.0, false)]);
        recipe.model.unconformities = None;
        assert!(
            apply_extents(&recipe, &blocked, &indices(), &HashMap::new(), &mut model).is_empty()
        );
        assert_eq!(limits(&model, 1), [(20.0, true)]);
        assert_eq!(limits(&model, 2), []);
    }

    #[test]
    fn a_source_with_no_field_removes_the_field_of_the_target() {
        let recipe = recipe();
        let mut model = crate::load::empty_model(&recipe).expect("a model");
        model.features = vec![feature("A"), None, feature("C")];
        let lost = apply_extents(
            &recipe,
            &BTreeSet::new(),
            &indices(),
            &HashMap::new(),
            &mut model,
        );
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
            data: vec![0.0; 8].into(),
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
        refresh_faults(
            &recipe,
            &names,
            &indices,
            &faults,
            &AbutPlanes::new(),
            &mut model,
        )
        .unwrap();
        let got = &model.chain.faults;
        assert!(!Arc::ptr_eq(&got[0], &before[0]));
        assert_eq!(got[0].displacement, 5.0);
        assert_eq!(got[1].displacement, 0.0);
        assert!(Arc::ptr_eq(&got[1], &before[1]));
        assert!(Arc::ptr_eq(&got[2], &before[2]));
        assert_eq!(got[2].steps, 4);
    }
}
