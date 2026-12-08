//! Constraints that depend on other fields: orthogonal rows and the splay constraint.

use crate::fault::FaultChain;
use crate::fault::Side;
use crate::fault::gradient::{PreparedGradient, finish_gradient, prepare_gradient};
use crate::mesh::field::FieldEval;
use crate::model::Model;
use crate::model::build::{Equality, Orthogonal, Reference};
use loop_common_core::evaluate::{RegionEvaluator, ScalarEvaluator};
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
    model: &Model,
    frame: &Option<RigidTransform>,
    spec: &Orthogonal,
) -> OrthogonalRows {
    orthogonal_rows_with(model, frame, spec, None)
}

/// As `orthogonal_rows`; `own` is the field and the cutters of a frame member that is built
/// but not yet installed in the chain (a reference to the own fault).
pub fn orthogonal_rows_with(
    model: &Model,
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
    model: &Model,
    frame: &Option<RigidTransform>,
    spec: &Orthogonal,
    own: Option<(&(dyn FieldEval + Sync), &[usize])>,
    cache: &mut GradientCache,
) -> OrthogonalRows {
    let chain = &model.chain;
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
        rows.push(spec.weight);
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

/// Make the splay constraint of an `Equality` entry from the host fault field.
///
/// A node is in the region when it is on the low side of the host extent at the splay
/// surface. Return `None` when the splay region cannot be identified: the median equals the
/// reference extent, the reference extent is NaN, or the side is unknown.
pub fn splay_constraint(model: &Model, spec: &Equality) -> Option<SupportConstraint> {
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
    let region = SplayRegion {
        host: host.clone(),
        iv,
        low_side: med > iv,
    };
    Some(SupportConstraint::FixedValues {
        reference: Arc::new(host),
        scale: spec.scale,
        region: Arc::new(region),
        weight: spec.weight,
    })
}
