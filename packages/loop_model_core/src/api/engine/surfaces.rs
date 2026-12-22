//! Surface and block model requests on `Model`.

use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;

use super::{Model, blocked_features, group_seeds, not_built};
use crate::error::ModelError;
use crate::fault::{Region, Side};
use crate::history::HistoryUnit;
use crate::mesh::field::{FieldEval, SupportField};
use crate::model::Feature as Field;
use crate::recipe::{Colour, Feature};
use crate::surfaces::clip::{ClipSource, UncutCache, clip_surfaces_cached};
use crate::surfaces::grid::{NodeGrid, cell_centres, surface_grid};
use crate::surfaces::kernel::{Mesh, choose_values};
use crate::surfaces::{
    BlockModelRequest, BlockModelResult, Isovalues, SkipReason, Skipped, SurfaceResult,
};
use loop_io_core::{
    Association, BlockModel, COLOUR, DISPLACEMENT, DataArray, FEATURE, Frame, NORMALS, Surface,
    UNIT, UNIT_ID, VALUE, ValueMapEntry, Values,
};

/// Return the node values of `f` with the regions of `skip` off.
///
/// Only a NaN node can change when a region is off. A finite node is inside all regions, so
/// it keeps its value in `values`. The function evaluates again only the NaN nodes.
fn own_cut_values(
    snapshot: &crate::model::ModelSnapshot,
    f: &Field,
    pts: &[[f64; 3]],
    values: &[f64],
    skip: &[bool],
    threads: usize,
) -> Vec<f64> {
    let list: Vec<usize> = (0..values.len()).filter(|&m| values[m].is_nan()).collect();
    let points: Vec<[f64; 3]> = list.iter().map(|&m| pts[m]).collect();
    let fresh = snapshot.feature_values_except(f, &points, skip, threads);
    let mut out = values.to_vec();
    for (&m, v) in list.iter().zip(fresh) {
        out[m] = v;
    }
    out
}

/// The node values of a request.
struct Evaluated {
    /// The values with all regions applied. NaN: outside a region.
    values: Vec<f64>,
    /// For a foliation with an own cut: the values with the own cuts off.
    own: Option<OwnBase>,
}

impl Evaluated {
    /// Make the node values of a target with no own cut.
    fn plain(values: Vec<f64>) -> Self {
        Self { values, own: None }
    }
}

/// The node values of a foliation with all own cuts off, made with one evaluation.
struct OwnBase {
    /// The values with the own cuts off. NaN: outside another region.
    base: Vec<f64>,
    /// One flag for each region of the foliation: true for an own cut that `base` leaves off.
    cut: Vec<bool>,
}

/// Return true if the node value `v` is in the side of the unconformity region `r`. The test
/// is the test of `Region::contains` for an `Unconformity` region. Other regions give false.
fn unconformity_holds(r: &Region, v: f64) -> bool {
    match r {
        Region::Unconformity { value, sign, .. } => {
            if *sign {
                v <= *value
            } else {
                v >= *value
            }
        }
        _ => false,
    }
}

/// Return the values of `base` with the own cuts that `skip` leaves on applied. A node that is NaN in
/// `base` stays NaN. `cut` and `keep` have one entry for each region.
fn apply_cuts(base: &[f64], regions: &[Region], cut: &[bool], skip: &[bool]) -> Vec<f64> {
    let active: Vec<&Region> = regions
        .iter()
        .zip(cut.iter().zip(skip))
        .filter(|&(_, (&is_cut, &off))| is_cut && !off)
        .map(|(r, _)| r)
        .collect();
    base.iter()
        .map(|&v| {
            if active.iter().all(|r| unconformity_holds(r, v)) {
                v
            } else {
                f64::NAN
            }
        })
        .collect()
}

/// What a request evaluates.
enum Target {
    /// A feature of the caller: only the kernel, no fault and no cut.
    External,
    /// A foliation of the snapshot.
    Foliation(Arc<Field>),
    /// Coordinate 0 of a fault: its chain index and the regions of the surface.
    Fault { index: usize, regions: Vec<Region> },
}

/// Why a feature cannot give a surface.
enum Gate {
    Blocked,
    NotBuilt,
}

impl Gate {
    /// Return the skip reason of this gate.
    fn reason(&self) -> SkipReason {
        match self {
            Gate::Blocked => SkipReason::Blocked,
            Gate::NotBuilt => SkipReason::NotBuilt,
        }
    }

    /// Return the error of a request for one named feature.
    fn error(&self, name: &str) -> ModelError {
        match self {
            Gate::Blocked => ModelError::Blocked {
                features: vec![name.to_string()],
            },
            Gate::NotBuilt => not_built(name),
        }
    }
}

/// One surface that a request wants.
struct Wanted {
    name: String,
    value: f64,
    /// The unit name and its colour.
    unit: Option<(String, [i64; 4])>,
}

/// Return the colour of a unit as 8-bit RGBA (plan OP4).
fn colour_bytes(colour: Option<&Colour>) -> [i64; 4] {
    const GREY: [i64; 4] = [128, 128, 128, 255];
    match colour {
        Some(Colour::Numbers(v)) if v.len() >= 3 && v.iter().all(|x| x.is_finite()) => {
            let byte = |x: f64| (x.clamp(0.0, 1.0) * 255.0).round() as i64;
            [byte(v[0]), byte(v[1]), byte(v[2]), 255]
        }
        Some(Colour::Text(t)) => {
            let hex = t.strip_prefix('#').unwrap_or("");
            let byte = |k: usize| {
                hex.get(2 * k..2 * k + 2)
                    .and_then(|h| i64::from_str_radix(h, 16).ok())
            };
            match (hex.len(), byte(0), byte(1), byte(2)) {
                (6 | 8, Some(r), Some(g), Some(b)) if hex.is_ascii() => [r, g, b, 255],
                _ => GREY,
            }
        }
        _ => GREY,
    }
}

/// Return the value map entry of a unit.
fn value_entry(unit: &HistoryUnit) -> ValueMapEntry {
    let c = colour_bytes(unit.colour.as_ref());
    ValueMapEntry {
        id: unit.id,
        name: unit.name.clone(),
        colour: c.map(|x| x as u8),
    }
}

/// Make the surface of a mesh with the arrays of plan D7.
fn make_surface(
    mesh: Mesh,
    name: String,
    feature: &str,
    value: f64,
    unit: Option<&(String, [i64; 4])>,
) -> Surface {
    let object = |name: &str, components: usize, values: Values| DataArray {
        name: name.to_string(),
        association: Association::Object,
        components,
        values,
        value_map: None,
    };
    let mut data = vec![
        DataArray {
            name: NORMALS.to_string(),
            association: Association::Vertex,
            components: 3,
            values: Values::Float(mesh.normals.iter().flatten().copied().collect()),
            value_map: None,
        },
        object(VALUE, 1, Values::Float(vec![value])),
        object(FEATURE, 1, Values::Text(vec![feature.to_string()])),
    ];
    if let Some((unit, colour)) = unit {
        data.push(object(UNIT, 1, Values::Text(vec![unit.clone()])));
        data.push(object(COLOUR, 4, Values::Integer(colour.to_vec())));
    }
    Surface {
        name,
        vertices: mesh.vertices,
        triangles: mesh.triangles,
        data,
    }
}

impl Model {
    /// Return the names of the blocked features.
    fn blocked_set(&self) -> BTreeSet<String> {
        blocked_features(self.recipe(), &group_seeds(&self.definition))
    }

    /// Return the surface grid: `nodes`, else the box `nsteps`.
    fn surface_grid_of(&self, nodes: Option<[usize; 3]>) -> Result<NodeGrid, ModelError> {
        let nodes = nodes.unwrap_or_else(|| {
            self.recipe()
                .model
                .bounding_box
                .nsteps
                .map(|n| n.max(0) as usize)
        });
        surface_grid(&self.snapshot.bounds, nodes).map_err(|reason| ModelError::Recipe {
            path: "nodes".into(),
            reason,
        })
    }

    /// Return the stale features among `names` and the features that they need, in build order.
    fn stale_with(&self, names: &[String]) -> Vec<String> {
        let mut seen: HashSet<String> = names.iter().cloned().collect();
        let mut stack: Vec<String> = names.to_vec();
        while let Some(n) = stack.pop() {
            for d in self.needs.get(&n).into_iter().flatten() {
                if seen.insert(d.clone()) {
                    stack.push(d.clone());
                }
            }
        }
        self.order
            .iter()
            .filter(|n| seen.contains(*n) && self.stale.contains(*n))
            .cloned()
            .collect()
    }

    /// Return what a request evaluates for the feature `name`, or the reason why it cannot.
    fn target(&self, name: &str, blocked: &BTreeSet<String>) -> Result<Target, Gate> {
        if self.is_external(name) {
            return Ok(Target::External);
        }
        if blocked.contains(name) {
            return Err(Gate::Blocked);
        }
        if self.is_fault(name) {
            let index = *self.fault_indices.get(name).ok_or(Gate::NotBuilt)?;
            if self.snapshot.chain.faults.get(index).is_none() {
                return Err(Gate::NotBuilt);
            }
            let regions = self.fault_regions(name, index);
            return Ok(Target::Fault { index, regions });
        }
        let slot = self.indices.get(name).ok_or(Gate::NotBuilt)?;
        match self.snapshot.features.get(*slot) {
            Some(Some(f)) => Ok(Target::Foliation(f.clone())),
            _ => Err(Gate::NotBuilt),
        }
    }

    /// Return the regions of the surface of a fault: its own regions of coordinate 0 and, for a
    /// splay, one `Abut` region for each main fault (plan D6, OP3).
    fn fault_regions(&self, name: &str, index: usize) -> Vec<Region> {
        let chain = &self.snapshot.chain;
        let mut regions = chain.faults[index].regions[0].clone();
        let entry = self
            .recipe()
            .model
            .features
            .iter()
            .flatten()
            .find_map(|f| match f {
                Feature::Fault(e) if e.name == name => Some(e),
                _ => None,
            });
        let Some(entry) = entry else {
            return regions;
        };
        let Ok(own) = self.fault_instructions(name) else {
            return regions;
        };
        let centre = own.geometry.center;
        let free = vec![Side::Free; chain.faults.len()];
        let none = vec![false; chain.faults.len()];
        for main in entry.splays.iter().flatten() {
            let Some(&m) = self.fault_indices.get(main) else {
                continue;
            };
            let Ok(plane) = self.fault_instructions(main) else {
                continue;
            };
            let (normal, mc) = (plane.geometry.normal, plane.geometry.center);
            let mut v = chain.frame_value(m, 0, centre, &free, &none);
            if v.is_nan() {
                v = (0..3).map(|i| (centre[i] - mc[i]) * normal[i]).sum();
            }
            regions.push(Region::Abut {
                positive: v > 0.0,
                fault: m,
                normal,
                centre: mc,
            });
        }
        regions
    }

    /// Tell which regions of the foliation `f` are own cuts with the same field and the same
    /// faults as `f`. Return `None` if there is no such region. For such a region, the field
    /// value of the node is the value of `f` at the node, so one evaluation gives both.
    ///
    /// The region holds a clone of the field of its source, not a shared `Arc` of the field of
    /// `f`. No identity test is possible, so the check compares the values of both fields at
    /// up to 9 sample nodes.
    fn own_cut_flags(&self, feature: &str, f: &Field, pts: &[[f64; 3]]) -> Option<Vec<bool>> {
        if f.regions.is_empty() {
            return None;
        }
        let extents = self.extents(feature).ok()?;
        if extents.len() != f.regions.len() {
            return None;
        }
        let chain = &self.snapshot.chain;
        let n = chain.faults.len();
        let (free, none) = (vec![Side::Free; n], vec![false; n]);
        // At up to 9 sample nodes, the field of the region must give the same bits as `f`.
        let step = (pts.len() / 8).max(1);
        let same_field = |region: &SupportField| -> bool {
            pts.iter().step_by(step).all(|&p| {
                let q = chain.restore(&f.order, p, false, &free, &none);
                f.field.value(q).to_bits() == region.value(q).to_bits()
            })
        };
        let cut: Vec<bool> = f
            .regions
            .iter()
            .zip(&extents)
            .map(|(region, extent)| match region {
                Region::Unconformity { field, faults, .. } => {
                    extent.source == feature && *faults == f.order && same_field(field)
                }
                _ => false,
            })
            .collect();
        cut.contains(&true).then_some(cut)
    }

    /// Evaluate the feature at all grid nodes, one time.
    ///
    /// A foliation with an own cut is evaluated one time with the own cuts off. The values
    /// with all regions come from the same values, with the side test of each own cut.
    fn grid_values(
        &self,
        name: &str,
        target: &Target,
        pts: &[[f64; 3]],
    ) -> Result<Evaluated, ModelError> {
        if let Target::Fault { index, .. } = target {
            let chain = &self.snapshot.chain;
            let n = chain.faults.len();
            let (free, none) = (vec![Side::Free; n], vec![false; n]);
            let threads = self.threads;
            let values =
                self.run(|| chain.frame_value_batch(*index, 0, pts, &free, &none, threads));
            return Ok(Evaluated::plain(values));
        }
        if let Target::Foliation(f) = target
            && let Some(cut) = self.own_cut_flags(name, f, pts)
        {
            let snapshot = &*self.snapshot;
            let threads = self.threads;
            let base = self.run(|| snapshot.feature_values_except(f, pts, &cut, threads));
            let values = apply_cuts(&base, &f.regions, &cut, &vec![false; cut.len()]);
            return Ok(Evaluated {
                values,
                own: Some(OwnBase { base, cut }),
            });
        }
        let flat: Vec<f64> = pts.iter().flatten().copied().collect();
        Ok(Evaluated::plain(self.evaluate_feature(name, &flat)?))
    }

    /// Tell which regions of `target` do not apply to the surface at `iso`. A surface is not
    /// cut by the unconformity that it defines: the region of the feature that has the feature
    /// as its source, with a value equal to `iso`. The list has one entry for each region.
    fn own_cuts(&self, feature: &str, target: &Target, iso: f64) -> Vec<bool> {
        let regions: &[Region] = match target {
            Target::External => &[],
            Target::Foliation(f) => &f.regions,
            Target::Fault { regions, .. } => regions,
        };
        let mut skip = vec![false; regions.len()];
        if regions.is_empty() {
            return skip;
        }
        // If the lists do not match in length, use no own cut (as `own_cut_flags` does).
        if let Ok(extents) = self.extents(feature)
            && extents.len() == regions.len()
        {
            for ((off, region), extent) in skip.iter_mut().zip(regions).zip(&extents) {
                let same =
                    (extent.value - iso).abs() <= 1e-6 * (1.0 + extent.value.abs().max(iso.abs()));
                *off = matches!(region, Region::Unconformity { .. })
                    && extent.source == feature
                    && same;
            }
        }
        skip
    }

    /// Make the meshes of the isovalues `isos` from the node values, with the same crossed cells.
    ///
    /// For an isovalue that the own cut of the feature defines, the node values and the clip
    /// do not apply that cut (see `own_cuts`).
    fn meshes(
        &self,
        feature: &str,
        target: &Target,
        grid: &NodeGrid,
        pts: &[[f64; 3]],
        evaluated: &Evaluated,
        isos: &[f64],
    ) -> Vec<Mesh> {
        let snapshot = &*self.snapshot;
        let chain = &snapshot.chain;
        let threads = self.threads;
        self.run(|| {
            let n = chain.faults.len();
            let (free, none) = (vec![Side::Free; n], vec![false; n]);
            let (faults, all): (Vec<usize>, &[Region]) = match target {
                Target::External => (Vec::new(), &[]),
                Target::Foliation(f) => (f.order.clone(), &f.regions),
                Target::Fault { index, regions } => (chain.faults[*index].cutters.clone(), regions),
            };
            let mut fault_values: Vec<Vec<f64>> = faults
                .iter()
                .map(|&k| chain.frame_value_batch(k, 0, pts, &free, &none, threads))
                .collect();
            let uncut = |p: [f64; 3], sides: &[Side]| -> f64 {
                match target {
                    Target::External => f64::NAN,
                    Target::Foliation(f) => snapshot.feature_value_uncut(f, p, sides, &none),
                    Target::Fault { index, .. } => {
                        chain.frame_value_uncut(*index, 0, p, sides, &none)
                    }
                }
            };
            // The isos with the same skip vector share the regions and the node values.
            let mut groups: Vec<(Vec<bool>, Vec<usize>)> = Vec::new();
            for (slot, &iso) in isos.iter().enumerate() {
                let skip = self.own_cuts(feature, target, iso);
                match groups.iter_mut().find(|(known, _)| *known == skip) {
                    Some((_, slots)) => slots.push(slot),
                    None => groups.push((skip, vec![slot])),
                }
            }
            let mut cache = UncutCache::default();
            let mut meshes: Vec<Mesh> = vec![Mesh::default(); isos.len()];
            for (skip, slots) in &groups {
                let regions: Vec<Region> = all
                    .iter()
                    .zip(skip)
                    .filter(|(_, off)| !**off)
                    .map(|(r, _)| r.clone())
                    .collect();
                let own_values;
                let values = &evaluated.values[..];
                let node_values = match (target, &evaluated.own) {
                    (Target::Foliation(f), Some(own))
                        if skip.iter().zip(&own.cut).all(|(&off, &cut)| !off || cut) =>
                    {
                        own_values = apply_cuts(&own.base, &f.regions, &own.cut, skip);
                        &own_values[..]
                    }
                    (Target::Foliation(f), _) if skip.contains(&true) => {
                        own_values = own_cut_values(snapshot, f, pts, values, skip, threads);
                        &own_values[..]
                    }
                    _ => values,
                };
                let margin = |r: usize, p: [f64; 3], sides: &[Side]| -> f64 {
                    regions[r].margin(chain, p, sides, &none)
                };
                let src = ClipSource {
                    faults: faults.clone(),
                    fault_values: std::mem::take(&mut fault_values),
                    regions: regions.len(),
                    free_is_value: matches!(target, Target::Foliation(_)),
                    uncut: &uncut,
                    margin: &margin,
                    chain_len: n,
                    epsilon: chain.block.side_epsilon,
                };
                let group_isos: Vec<f64> = slots.iter().map(|&slot| isos[slot]).collect();
                let made =
                    clip_surfaces_cached(grid, node_values, &group_isos, &src, threads, &mut cache);
                for (&slot, mesh) in slots.iter().zip(made) {
                    meshes[slot] = mesh;
                }
                fault_values = src.fault_values;
            }
            meshes
        })
    }

    /// Make the surfaces of one feature from one evaluation and add them to `result`.
    fn emit(
        &self,
        feature: &str,
        target: &Target,
        (grid, pts): (&NodeGrid, &[[f64; 3]]),
        evaluated: &Evaluated,
        want: Vec<Wanted>,
        result: &mut SurfaceResult,
    ) {
        if !evaluated.values.iter().any(|v| v.is_finite()) {
            result.skipped.push(Skipped {
                feature: feature.to_string(),
                unit: None,
                value: None,
                reason: SkipReason::NoValues,
            });
            return;
        }
        let isos: Vec<f64> = want.iter().map(|w| w.value).collect();
        let meshes = self.meshes(feature, target, grid, pts, evaluated, &isos);
        for (w, mesh) in want.into_iter().zip(meshes) {
            if mesh.triangles.is_empty() {
                result.skipped.push(Skipped {
                    feature: feature.to_string(),
                    unit: w.unit.map(|(name, _)| name),
                    value: Some(w.value),
                    reason: SkipReason::NoSurface,
                });
            } else {
                let surface = make_surface(mesh, w.name, feature, w.value, w.unit.as_ref());
                result.surfaces.push(surface);
            }
        }
    }

    /// Make the isosurfaces of one feature (a foliation, coordinate 0 of a fault by the fault
    /// name, or an external feature).
    ///
    /// Parameters
    /// ----------
    /// feature : the feature name.
    /// values : the isovalues.
    /// nodes : the node counts of the surface grid. `None`: the box `nsteps`.
    pub fn isosurfaces(
        &self,
        feature: &str,
        values: &Isovalues,
        nodes: Option<[usize; 3]>,
    ) -> Result<SurfaceResult, ModelError> {
        if !self.order.iter().any(|n| n == feature) {
            return Err(ModelError::UnknownFeature {
                name: feature.to_string(),
            });
        }
        let target = self
            .target(feature, &self.blocked_set())
            .map_err(|gate| gate.error(feature))?;
        let grid = self.surface_grid_of(nodes)?;
        let pts = grid.points();
        let field = self.grid_values(feature, &target, &pts)?;
        let chosen = choose_values(&field.values, values);
        let many = chosen.len() != 1;
        let want = chosen
            .into_iter()
            .map(|value| Wanted {
                name: if many {
                    format!("{feature}_{value}")
                } else {
                    feature.to_string()
                },
                value,
                unit: None,
            })
            .collect();
        let mut result = SurfaceResult {
            surfaces: Vec::new(),
            skipped: Vec::new(),
            stale: self.stale_with(&[feature.to_string()]),
        };
        self.emit(feature, &target, (&grid, &pts), &field, want, &mut result);
        Ok(result)
    }

    /// Make the stratigraphic surfaces, the oldest group first and the lowest unit of a group
    /// first (the order of Python).
    ///
    /// Parameters
    /// ----------
    /// units : only these units. `None`: all units.
    /// tops : make the top of each unit, else the base.
    /// nodes : the node counts of the surface grid. `None`: the box `nsteps`.
    pub fn stratigraphic_surfaces(
        &self,
        units: Option<&[String]>,
        tops: bool,
        nodes: Option<[usize; 3]>,
    ) -> Result<SurfaceResult, ModelError> {
        let history = self.history();
        for name in units.into_iter().flatten() {
            let known = history
                .groups
                .iter()
                .any(|g| g.units.iter().any(|u| u.name == *name))
                || history.intrusions.iter().any(|i| i.name == *name);
            if !known {
                return Err(ModelError::UnknownFeature { name: name.clone() });
            }
        }
        let grid = self.surface_grid_of(nodes)?;
        let pts = grid.points();
        let blocked = self.blocked_set();
        let mut result = SurfaceResult {
            surfaces: Vec::new(),
            skipped: Vec::new(),
            stale: Vec::new(),
        };
        let mut used = Vec::new();
        for group in history.groups.iter() {
            let selected: Vec<_> = group
                .units
                .iter()
                .enumerate()
                .filter(|(_, u)| units.is_none_or(|list| list.contains(&u.name)))
                .collect();
            if selected.is_empty() {
                continue;
            }
            let function = group.function.as_str();
            let skip = |unit: &str, value: Option<f64>, reason| Skipped {
                feature: function.to_string(),
                unit: Some(unit.to_string()),
                value,
                reason,
            };
            let target = match self.target(function, &blocked) {
                Ok(target) => target,
                Err(gate) => {
                    for (_, u) in &selected {
                        result.skipped.push(skip(&u.name, None, gate.reason()));
                    }
                    continue;
                }
            };
            let boundaries = self.boundary_values(&group.name).unwrap_or_default();
            let mut want = Vec::new();
            for (k, u) in &selected {
                let at = if tops { k + 1 } else { *k };
                let value = boundaries.get(at).copied().unwrap_or(f64::NAN);
                if value.is_nan() {
                    result
                        .skipped
                        .push(skip(&u.name, None, SkipReason::NoBoundary));
                    continue;
                }
                let colour = colour_bytes(u.colour.as_ref());
                want.push(Wanted {
                    name: u.name.clone(),
                    value,
                    unit: Some((u.name.clone(), colour)),
                });
            }
            if want.is_empty() {
                continue;
            }
            let field = self.grid_values(function, &target, &pts)?;
            used.push(function.to_string());
            self.emit(function, &target, (&grid, &pts), &field, want, &mut result);
        }
        // The surface of an intrusion is its boundary 0. The top and the base are one surface.
        for intrusion in history
            .intrusions
            .iter()
            .filter(|i| units.is_none_or(|list| list.contains(&i.name)))
        {
            let function = intrusion.function.as_str();
            let target = match self.target(function, &blocked) {
                Ok(target) => target,
                Err(gate) => {
                    result.skipped.push(Skipped {
                        feature: function.to_string(),
                        unit: Some(intrusion.name.clone()),
                        value: None,
                        reason: gate.reason(),
                    });
                    continue;
                }
            };
            let want = vec![Wanted {
                name: intrusion.name.clone(),
                value: 0.0,
                unit: Some((
                    intrusion.name.clone(),
                    colour_bytes(intrusion.colour.as_ref()),
                )),
            }];
            let field = self.grid_values(function, &target, &pts)?;
            used.push(function.to_string());
            self.emit(function, &target, (&grid, &pts), &field, want, &mut result);
        }
        result.stale = self.stale_with(&used);
        Ok(result)
    }

    /// Make the fault surfaces, in the order of the faults in the recipe (the order of Python).
    /// This order can differ from the build order. With `faults` = `None`, a recipe fault that
    /// is not built gives a `Skipped` entry with the reason `NotBuilt`.
    ///
    /// Parameters
    /// ----------
    /// faults : only these faults. `None`: all faults of the model.
    /// nodes : the node counts of the surface grid. `None`: the box `nsteps`.
    pub fn fault_surfaces(
        &self,
        faults: Option<&[String]>,
        nodes: Option<[usize; 3]>,
    ) -> Result<SurfaceResult, ModelError> {
        let names: Vec<String> = match faults {
            Some(list) => {
                for name in list {
                    if !self.is_fault(name) {
                        return Err(ModelError::UnknownFeature { name: name.clone() });
                    }
                }
                list.to_vec()
            }
            None => self
                .recipe()
                .model
                .features
                .iter()
                .flatten()
                .filter(|f| matches!(f, Feature::Fault(_)))
                .map(|f| f.name().to_string())
                .collect(),
        };
        let grid = self.surface_grid_of(nodes)?;
        let pts = grid.points();
        let blocked = self.blocked_set();
        let mut result = SurfaceResult {
            surfaces: Vec::new(),
            skipped: Vec::new(),
            stale: Vec::new(),
        };
        for name in &names {
            let target = match self.target(name, &blocked) {
                Ok(target) => target,
                Err(gate) if faults.is_some() => return Err(gate.error(name)),
                Err(gate) => {
                    result.skipped.push(Skipped {
                        feature: name.clone(),
                        unit: None,
                        value: None,
                        reason: gate.reason(),
                    });
                    continue;
                }
            };
            let field = self.grid_values(name, &target, &pts)?;
            let want = vec![Wanted {
                name: name.clone(),
                value: 0.0,
                unit: None,
            }];
            self.emit(name, &target, (&grid, &pts), &field, want, &mut result);
        }
        result.stale = self.stale_with(&names);
        Ok(result)
    }

    /// Make a block model.
    ///
    /// Parameters
    /// ----------
    /// request : the cells, the features and the displacement to add.
    pub fn block_model(&self, request: &BlockModelRequest) -> Result<BlockModelResult, ModelError> {
        let blocked = self.blocked_set();
        for name in &request.features {
            if !self.order.iter().any(|n| n == name) {
                return Err(ModelError::UnknownFeature { name: name.clone() });
            }
            if !self.is_external(name) {
                self.target(name, &blocked)
                    .map_err(|gate| gate.error(name))?;
            }
        }
        let cells = request.cells.unwrap_or_else(|| {
            self.recipe()
                .model
                .bounding_box
                .nsteps
                .map(|n| (n - 1).max(0) as usize)
        });
        let bounds = &self.snapshot.bounds;
        let (centres, cell_sizes) =
            cell_centres(bounds, cells).map_err(|reason| ModelError::Recipe {
                path: "cells".into(),
                reason,
            })?;
        // Copy the centres only one time.
        let flat: Vec<f64> = centres.iter().flatten().copied().collect();
        drop(centres);

        let ids = self.evaluate_ids(&flat)?;
        let history = self.history();
        let mut entries = Vec::new();
        let mut groups = Vec::new();
        for group in &history.groups {
            for u in &group.units {
                entries.push(value_entry(u));
                groups.push(group.name.clone());
            }
        }
        for i in &history.intrusions {
            let unit = HistoryUnit {
                name: i.name.clone(),
                id: i.id,
                colour: i.colour.clone(),
                thickness: None,
            };
            entries.push(value_entry(&unit));
            groups.push(i.name.clone());
        }
        if let Some(basement) = &history.basement {
            entries.push(value_entry(basement));
            groups.push(String::new());
        }
        let group_count = groups.len();
        let mut data = vec![DataArray {
            name: UNIT_ID.to_string(),
            association: Association::Cell,
            components: 1,
            values: Values::Integer(ids),
            value_map: Some(entries),
        }];
        // An object array has one value with one component for each map entry.
        if group_count > 0 {
            data.push(DataArray {
                name: "unit_group".to_string(),
                association: Association::Object,
                components: group_count,
                values: Values::Text(groups),
                value_map: None,
            });
        }
        let cell_array = |name: &str, values: Vec<f64>| DataArray {
            name: name.to_string(),
            association: Association::Cell,
            components: 1,
            values: Values::Float(values),
            value_map: None,
        };
        for name in &request.features {
            let values = self.evaluate_feature(name, &flat)?;
            data.push(cell_array(name, values));
        }
        if request.displacement {
            let values = self.evaluate_displacement(&flat)?;
            data.push(cell_array(DISPLACEMENT, values));
        }

        let entry = &self.recipe().model.bounding_box;
        let identity = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let frame = entry
            .local_rotation
            .filter(|rotation| *rotation != identity)
            .map(|rotation| Frame {
                origin: entry.local_origin.unwrap_or([0.0; 3]),
                rotation,
            });
        let mut used: Vec<String> = history.groups.iter().map(|g| g.function.clone()).collect();
        used.extend(history.intrusions.iter().map(|i| i.function.clone()));
        used.extend(request.features.iter().cloned());
        Ok(BlockModelResult {
            block_model: BlockModel {
                name: "block model".to_string(),
                origin: bounds.origin,
                cell_sizes,
                cells: cells.map(|n| n as u64),
                frame,
                data,
            },
            skipped: Vec::new(),
            stale: self.stale_with(&used),
        })
    }

    /// Set the number of threads of the evaluations.
    pub fn set_threads(&mut self, threads: usize) {
        self.threads = threads;
    }
}
