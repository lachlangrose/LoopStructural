//! Constraints that depend on other fields: orthogonal rows, the splay constraint and the
//! fold constraints.

use crate::fault::FaultChain;
use crate::fault::Side;
use crate::fault::gradient::{PreparedGradient, finish_gradient, prepare_gradient};
use crate::mesh::field::FieldEval;
use crate::model::ModelSnapshot;
use crate::model::build::{Equality, FoldJob, Orthogonal, Reference, Table};
use crate::model::eval::EvalError;
use crate::model::fold::{FoldEvaluator, FoldField, fold_norm_target};
use loop_common_core::evaluate::{RegionEvaluator, ScalarEvaluator, VectorEvaluator};
use loop_common_core::mesh::Order;
use loop_common_core::support_constraint::SupportConstraint;
use loop_common_core::transform::RigidTransform;
use std::sync::Arc;

/// The tangent rows of an `Orthogonal` entry.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OrthogonalRows {
    /// 7 values for each kept point: x y z vx vy vz w, in the local frame, with a unit vector.
    pub rows: Vec<f64>,
    /// The number of points left out because the gradient is not finite or is zero.
    pub excluded: usize,
}

/// Make the tangent rows of an `Orthogonal` entry from the gradient of its reference field.
///
/// Points where the gradient is not finite or is zero are left out and counted in
/// `excluded`. If the reference is not in the model, the result is empty.
pub fn orthogonal_rows(
    model: &ModelSnapshot,
    frame: &Option<RigidTransform>,
    spec: &Orthogonal,
) -> OrthogonalRows {
    orthogonal_rows_with(model, frame, spec, None)
}

/// As `orthogonal_rows`; `own` is the field and the cutters of a frame member that is built
/// but not yet installed in the chain (a reference to the own fault).
pub fn orthogonal_rows_with(
    model: &ModelSnapshot,
    frame: &Option<RigidTransform>,
    spec: &Orthogonal,
    own: Option<(&(dyn FieldEval + Sync), &[usize])>,
) -> OrthogonalRows {
    orthogonal_rows_cached(model, frame, spec, own, &mut GradientCache::default())
}

/// The restored tetrahedra of the last orthogonal entry. The restore does not read the field,
/// so the entries of the 3 members of a fault with the same points and order share it.
#[derive(Default)]
pub struct GradientCache {
    entry: Option<CacheEntry>,
}

struct CacheEntry {
    world: Vec<[f64; 3]>,
    order: Vec<usize>,
    scale: f64,
    /// The faults of the chain (held, so no address is reused): a changed chain is a miss.
    faults: Vec<Arc<crate::fault::Fault>>,
    prepared: PreparedGradient,
}

/// As `orthogonal_rows_with`, reusing the restore of `cache` for equal points and order.
pub fn orthogonal_rows_cached(
    model: &ModelSnapshot,
    frame: &Option<RigidTransform>,
    spec: &Orthogonal,
    own: Option<(&(dyn FieldEval + Sync), &[usize])>,
    cache: &mut GradientCache,
) -> OrthogonalRows {
    let chain = &model.chain;
    // A direction is the gradient at each point: no field and no restore.
    if let (None, Reference::Direction(d)) = (own, spec.reference) {
        let local: Vec<[f64; 3]> = spec.points.as_chunks::<3>().0.to_vec();
        return tangent_rows(frame, &local, vec![d; local.len()], spec.weight);
    }
    let (field, order): (&(dyn FieldEval + Sync), &[usize]) = match (own, spec.reference) {
        (Some(o), _) => o,
        (None, r) => match r {
            Reference::Feature(i) => match model.features.get(i) {
                Some(Some(f)) => (&f.field as &(dyn FieldEval + Sync), &f.order),
                _ => return OrthogonalRows::default(),
            },
            Reference::FaultMember { fault, coordinate } => match chain.faults.get(fault) {
                Some(f) if coordinate < 3 => {
                    (&f.frame[coordinate] as &(dyn FieldEval + Sync), &f.cutters)
                }
                _ => return OrthogonalRows::default(),
            },
            Reference::Direction(_) => return OrthogonalRows::default(),
        },
    };
    let n = chain.faults.len();
    let sides = vec![Side::Free; n];
    let restored = vec![false; n];
    let jumping: Vec<bool> = (0..n).map(|i| order.contains(&i)).collect();
    let local: Vec<[f64; 3]> = spec.points.as_chunks::<3>().0.to_vec();
    let world: Vec<[f64; 3]> = local
        .iter()
        .map(|&p| frame.map_or(p, |f| f.to_world(p)))
        .collect();
    // As Python `evaluate_gradient`: a field without faults has the gradient of its grid;
    // a faulted field has the gradient of a tetrahedron of the restored points.
    let grads: Vec<[f64; 3]> = if order.is_empty() {
        world
            .iter()
            .map(|&p| FieldEval::gradient(field, p))
            .collect()
    } else {
        let faults = chain.faults.clone();
        let hit = cache.entry.as_ref().is_some_and(|e| {
            e.world == world
                && e.order == order
                && e.scale == spec.scale
                && e.faults.len() == faults.len()
                && e.faults.iter().zip(&faults).all(|(a, b)| Arc::ptr_eq(a, b))
        });
        if !hit {
            let prepared = prepare_gradient(
                chain, &world, order, &sides, &restored, &jumping, spec.scale, 0,
            );
            cache.entry = Some(CacheEntry {
                world: world.clone(),
                order: order.to_vec(),
                scale: spec.scale,
                faults,
                prepared,
            });
        }
        let prepared = cache.entry.as_ref().map(|e| &e.prepared);
        prepared.map_or_else(Vec::new, |p| finish_gradient(field, p, 0))
    };
    tangent_rows(frame, &local, grads, spec.weight)
}

/// Make the rows of the local points from their world gradients. A gradient that is not finite
/// or is zero leaves its point out.
fn tangent_rows(
    frame: &Option<RigidTransform>,
    local: &[[f64; 3]],
    grads: Vec<[f64; 3]>,
    weight: f64,
) -> OrthogonalRows {
    let mut rows = Vec::with_capacity(local.len() * 7);
    let mut excluded = 0;
    for (p, g) in local.iter().zip(grads) {
        let norm = g.iter().map(|x| x * x).sum::<f64>().sqrt();
        if !norm.is_finite() || norm == 0.0 {
            excluded += 1;
            continue;
        }
        let u = g.map(|x| x / norm);
        let v = frame.map_or(u, |f| f.vector_to_local(u));
        rows.extend_from_slice(p);
        rows.extend_from_slice(&v);
        rows.push(weight);
    }
    OrthogonalRows { rows, excluded }
}

/// The values of the host fault member 0 at world points.
#[derive(Clone)]
struct HostValues {
    chain: FaultChain,
    host: usize,
}

impl HostValues {
    /// Return the value of coordinate `c` of the host fault at the world point `p`.
    fn value(&self, c: usize, p: [f64; 3]) -> f64 {
        let n = self.chain.faults.len();
        let sides = vec![Side::Free; n];
        let restored = vec![false; n];
        self.chain.frame_value(self.host, c, p, &sides, &restored)
    }
}

impl ScalarEvaluator for HostValues {
    fn values(&self, points: &[f64]) -> Vec<f64> {
        points
            .as_chunks::<3>()
            .0
            .iter()
            .map(|p| self.value(0, *p))
            .collect()
    }
}

/// The splay region: the points on the low side of the host extent at the splay surface.
struct SplayRegion {
    host: HostValues,
    /// The extent of the host at the splay surface.
    iv: f64,
    /// True if the median of the extents is above `iv`.
    low_side: bool,
}

impl RegionEvaluator for SplayRegion {
    fn contains(&self, points: &[f64]) -> Vec<bool> {
        points
            .as_chunks::<3>()
            .0
            .iter()
            .map(|p| {
                let e = self.host.value(2, *p);
                // A NaN extent gives false in both tests.
                if self.low_side {
                    e < self.iv
                } else {
                    e > self.iv
                }
            })
            .collect()
    }
}

/// The junction value and the side of a splay entry: (junction, low_side). low_side is
/// true when the region is extent < junction. None: the region cannot be found.
pub fn splay_junction(model: &ModelSnapshot, spec: &Equality) -> Option<(f64, bool)> {
    let chain = &model.chain;
    if spec.host >= chain.faults.len() {
        return None;
    }
    let host = HostValues {
        chain: chain.clone(),
        host: spec.host,
    };
    let ext: Vec<f64> = spec
        .surface_points
        .iter()
        .map(|&p| host.value(2, p))
        .collect();
    // The surface point nearest to the host surface; NaN is skipped.
    let mut best: Option<(f64, f64)> = None;
    for (&p, &e) in spec.surface_points.iter().zip(&ext) {
        let s = host.value(0, p).abs();
        if !s.is_nan() && best.is_none_or(|(b, _)| s < b) {
            best = Some((s, e));
        }
    }
    let mut finite: Vec<f64> = ext.into_iter().filter(|e| !e.is_nan()).collect();
    let (_, iv) = best?;
    if finite.is_empty() || iv.is_nan() {
        return None;
    }
    finite.sort_by(f64::total_cmp);
    let m = finite.len();
    let med = if m % 2 == 1 {
        finite[m / 2]
    } else {
        (finite[m / 2 - 1] + finite[m / 2]) / 2.0
    };
    if med == iv {
        return None;
    }
    Some((iv, med > iv))
}

/// Make the splay constraint of an `Equality` entry from the host fault field.
///
/// A node is in the region when it is on the low side of the host extent at the splay
/// surface. Return `None` when the splay region cannot be identified: the median equals the
/// reference extent, the reference extent is NaN, or the side is unknown.
pub fn splay_constraint(model: &ModelSnapshot, spec: &Equality) -> Option<SupportConstraint> {
    let (iv, low_side) = splay_junction(model, spec)?;
    let host = HostValues {
        chain: model.chain.clone(),
        host: spec.host,
    };
    let region = SplayRegion {
        host: host.clone(),
        iv,
        low_side,
    };
    Some(SupportConstraint::FixedValues {
        reference: Arc::new(host),
        scale: spec.scale,
        region: Arc::new(region),
        weight: spec.weight,
    })
}

/// The normal data (x y z vx vy vz) of a table in the local frame `frame`, in the world frame.
fn world_normals(frame: &Option<RigidTransform>, t: &Table) -> Vec<[f64; 6]> {
    if t.cols < 6 {
        return vec![];
    }
    t.values
        .chunks_exact(t.cols)
        .map(|r| {
            let (mut p, mut v) = ([r[0], r[1], r[2]], [r[3], r[4], r[5]]);
            if let Some(f) = frame {
                (p, v) = (f.to_world(p), f.vector_to_world(v));
            }
            [p[0], p[1], p[2], v[0], v[1], v[2]]
        })
        .collect()
}

/// Make the support constraints of the fold of a mesh job. Return them and the warnings.
///
/// `normals` is the normal data of the job, in the local frame `frame`. A family with no
/// weight, or with a weight that is not more than 0, has no constraint. Only a P1 mesh has
/// the fold regularisation. If a fold frame feature is not in `view`, there is no constraint.
pub(crate) fn fold_constraints(
    view: &ModelSnapshot,
    frame: &Option<RigidTransform>,
    order: Order,
    fold: &FoldJob,
    normals: &Table,
    threads: usize,
) -> Result<(Vec<SupportConstraint>, Vec<String>), EvalError> {
    let missing = fold.geometry.frame.iter().any(|r| match r {
        Reference::Feature(i) => !matches!(view.features.get(*i), Some(Some(_))),
        Reference::FaultMember { .. } | Reference::Direction(_) => false,
    });
    if missing {
        let warning = "fold rows skipped: a fold frame feature is not in the model";
        return Ok((vec![], vec![warning.into()]));
    }
    let shared = Arc::new(view.clone());
    let geometry = Arc::new(fold.geometry.clone());
    let field = |kind| -> Arc<dyn VectorEvaluator> {
        Arc::new(FoldEvaluator::new(
            shared.clone(),
            geometry.clone(),
            kind,
            threads,
        ))
    };
    let used = |w: Option<f64>| w.filter(|&w| w > 0.0);
    let fw = &fold.weights;
    let mut out = Vec::new();
    let mut warnings = Vec::new();
    for (w, kind) in [
        (fw.orientation, FoldField::Orientation),
        (fw.axis, FoldField::Axis),
    ] {
        if let Some(weight) = used(w) {
            let vectors = field(kind);
            out.push(SupportConstraint::GradientOrthogonal { vectors, weight });
        }
    }
    if let Some(weight) = used(fw.normalisation) {
        let (target, found) = fold_norm_target(
            view,
            &fold.geometry,
            &world_normals(frame, normals),
            fw.norm,
            fw.alignment,
            threads,
        )?;
        warnings.extend(found);
        let vectors = field(FoldField::DipIsogon { target });
        out.push(SupportConstraint::GradientNorm { vectors, weight });
    }
    if let (Order::P1, Some(reg)) = (order, fw.regularisation) {
        let kinds = [
            FoldField::DipIsogon { target: 1.0 },
            FoldField::Orientation,
            FoldField::Axis,
        ];
        for (w, kind) in reg.into_iter().zip(kinds) {
            if let Some(weight) = used(Some(w)) {
                let directions = field(kind);
                out.push(SupportConstraint::DirectionalRegularisation { directions, weight });
            }
        }
    }
    Ok((out, warnings))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fault::{BlockSettings, Extension};
    use loop_common_core::bbox::BoundingBox;

    fn empty_model() -> ModelSnapshot {
        ModelSnapshot {
            chain: FaultChain {
                faults: Vec::new(),
                block: BlockSettings {
                    side_epsilon: 1e-9,
                    extension: Extension::Smooth,
                    exact: 0.25,
                    limit: 0.5,
                    step: 1e-3,
                },
            },
            features: Vec::new(),
            groups: Arc::new(Vec::new()),
            bounds: BoundingBox::new([0.0; 3], [1.0; 3]).unwrap(),
            basement: None,
            frame_directions: Default::default(),
        }
    }

    fn spec(direction: [f64; 3]) -> Orthogonal {
        Orthogonal {
            reference: Reference::Direction(direction),
            points: vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0],
            weight: 0.5,
            scale: 1.0,
        }
    }

    #[test]
    fn direction_rows_hold_the_unit_vector_at_each_point() {
        let model = empty_model();
        let result = orthogonal_rows(&model, &None, &spec([0.0, 3.0, 4.0]));
        assert_eq!(result.excluded, 0);
        assert_eq!(
            result.rows,
            vec![
                1.0, 2.0, 3.0, 0.0, 0.6, 0.8, 0.5, 4.0, 5.0, 6.0, 0.0, 0.6, 0.8, 0.5
            ]
        );
    }

    #[test]
    fn a_zero_direction_leaves_out_all_points() {
        let model = empty_model();
        let result = orthogonal_rows(&model, &None, &spec([0.0; 3]));
        assert!(result.rows.is_empty());
        assert_eq!(result.excluded, 2);
    }
}
