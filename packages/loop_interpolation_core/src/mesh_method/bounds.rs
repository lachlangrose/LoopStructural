//! Bound rows of a mesh method.
//!
//! Observation points are in the local frame of the support. The rows have no scale, and the
//! method does not use the weights of the bounds.

use super::rows::{Assembly, BoundBlock};
use super::view::MeshView;
use loop_common_core::mesh::NO_ELEMENT;
use loop_common_core::observation::{Observation, ObservationKind};
use loop_common_core::support_rules::drop_report;

/// Add the rows of a value bound or pair bound observation to `asm`.
///
/// A point outside the mesh, or with a coordinate that is not finite, has no row. A pair has
/// no row if one of its 2 points has none. `asm.dropped` counts these points and pairs. The
/// other kinds add nothing here.
pub(crate) fn bound_rows(v: &MeshView, o: &Observation, asm: &mut Assembly) {
    let n = v.width();
    match o {
        Observation::ValueBound {
            points,
            lower,
            upper,
            ..
        } => {
            let found = v.locate_batch(points);
            let mut b = empty(ObservationKind::ValueBound, n);
            for (i, (&e, &bary)) in found.element.iter().zip(&found.bary).enumerate() {
                if e == NO_ELEMENT {
                    continue;
                }
                push_part(&mut b, v.element(e as usize), &v.shape(bary)[..n]);
                b.lower.push(lower[i]);
                b.upper.push(upper[i]);
            }
            finish(b, o.kind(), found.element.len(), asm);
        }
        Observation::PairBound {
            points_a,
            points_b,
            lower,
            upper,
            ..
        } => {
            let first = v.locate_batch(points_a);
            let second = v.locate_batch(points_b);
            let mut b = empty(ObservationKind::PairBound, 2 * n);
            for (i, (&ea, &eb)) in first.element.iter().zip(&second.element).enumerate() {
                if ea == NO_ELEMENT || eb == NO_ELEMENT {
                    continue;
                }
                let minus = v.shape(second.bary[i]).map(|x| -x);
                push_part(&mut b, v.element(ea as usize), &v.shape(first.bary[i])[..n]);
                push_part(&mut b, v.element(eb as usize), &minus[..n]);
                b.lower.push(lower[i]);
                b.upper.push(upper[i]);
            }
            finish(b, o.kind(), first.element.len(), asm);
        }
        _ => {}
    }
}

/// Make a block with no rows.
fn empty(kind: ObservationKind, width: usize) -> BoundBlock {
    BoundBlock {
        name: kind.as_str().to_string(),
        width,
        cols: vec![],
        coefs: vec![],
        lower: vec![],
        upper: vec![],
    }
}

/// Add node indices and their coefficients to the row that is not complete.
fn push_part(b: &mut BoundBlock, nodes: &[u32], coefs: &[f64]) {
    b.cols.extend(nodes.iter().map(|&c| c as usize));
    b.coefs.extend_from_slice(coefs);
}

/// Count the items without a row, then add the block if it has rows.
fn finish(b: BoundBlock, kind: ObservationKind, n_items: usize, asm: &mut Assembly) {
    asm.dropped
        .extend(drop_report(kind, n_items - b.lower.len()));
    if !b.lower.is_empty() {
        asm.bounds.push(b);
    }
}
