//! The stencils and the combined kernel of the regularisation.

use super::*;

pub(super) fn build_border_stencils(
    grid: &StructuredGrid3D,
    weights: BorderRegularisationWeights,
) -> Vec<(EdgeStencil, f64)> {
    let axis_weights = [weights.dx, weights.dy, weights.dz];
    let mut stencils = Vec::new();
    #[allow(clippy::needless_range_loop)]
    for axis in 0..3 {
        let w = axis_weights[axis];
        if let Some(s) = edge_forward(axis, &grid.nsteps) {
            stencils.push((s, w));
        }
        if let Some(s) = edge_backward(axis, &grid.nsteps) {
            stencils.push((s, w));
        }
    }
    stencils
}

/// One entry of the fused six-family regularisation kernel: `flat_offset` is
/// the tap's grid-step displacement (each component in `-2..=2`)
/// pre-converted to a flat (F-order) index delta for this grid shape (i.e.
/// `e.0 + nx*e.1 + nx*ny*e.2`, computed once when the kernel is built rather
/// than recomputed for every node `fused_interior_regularisation_into`
/// visits), and the paired `f64` is `sum_family w_family^2 * sum_{d1,d2 in
/// family taps: d2-d1==offset} coeff[d1]*coeff[d2]` -- the combined `S^T S`
/// autocorrelation kernel described in the module docs / `TASKS.md`'s "fused
/// single-kernel regularisation" item.
pub(super) type KernelTap = (i64, f64);

/// Minimum grid-step distance to the nearest *true* domain edge along any
/// axis (0 for the outermost node layer, 1 for the next layer in, ...).
/// Composing two radius-1 stencils (forward then adjoint) is only a
/// translation-invariant radius-2 stencil away from the boundary; see
/// `fused_interior_regularisation_into`'s doc comment for the full argument.
#[inline]
pub(super) fn dist_to_true_edge(nsteps: &[usize; 3], i: usize, j: usize, k: usize) -> usize {
    let dx = i.min(nsteps[0] - 1 - i);
    let dy = j.min(nsteps[1] - 1 - j);
    let dz = k.min(nsteps[2] - 1 - k);
    dx.min(dy).min(dz)
}

/// Precompute, once per grid shape (independent of regularisation weights):
/// - `shell_row_indices`: flat indices of every node at distance <= 2 from
///   the true edge -- the candidate stencil *row centres* whose forward
///   value can ever contribute to a boundary-shell output node once both a
///   forward and an adjoint radius-1 step are applied (see
///   `shell_regularisation_correction_into`).
/// - `shell_output_indices`: flat indices at distance < 2 -- the output
///   nodes `fused_interior_regularisation_into` deliberately skips and that
///   `shell_regularisation_correction_into` must fix up exactly.
/// - the former's flat-index inverse (`flat -> position`, `u32::MAX` for
///   non-shell-row nodes), so the adjoint half of the shell correction can
///   find a row's forward value by flat index in O(1).
///
/// All three tables hold `u32` values to use 4 bytes per entry. The top
/// value `u32::MAX` is the empty marker.
pub(super) fn build_shell_indices(
    grid: &StructuredGrid3D,
    tracker: &mut MemTracker,
) -> Result<ShellTables, CoreError> {
    let dof = grid.n_nodes();
    assert!(
        dof < u32::MAX as usize,
        "grid has too many nodes for the u32 shell tables"
    );
    let mut shell_rows = Vec::new();
    let mut shell_outputs = Vec::new();
    for flat in 0..dof {
        let (i, j, k) = grid.node_ijk(flat);
        let d = dist_to_true_edge(&grid.nsteps, i, j, k);
        if d <= 2 {
            shell_rows.push(flat as u32);
        }
        if d < 2 {
            shell_outputs.push(flat as u32);
        }
    }
    // The lookup is the only table of size dof. The tracker counts it.
    let mut lookup: Vec<u32> = tracker.try_zeroed(dof)?;
    lookup.fill(u32::MAX);
    for (pos, &flat) in shell_rows.iter().enumerate() {
        lookup[flat as usize] = pos as u32;
    }
    Ok(ShellTables {
        rows: shell_rows,
        outputs: shell_outputs,
        lookup,
    })
}

/// The three shell tables (see `build_shell_indices`).
pub(super) struct ShellTables {
    /// Flat indices of the nodes at distance <= 2 from the true edge.
    pub(super) rows: Vec<u32>,
    /// Flat indices of the nodes at distance < 2.
    pub(super) outputs: Vec<u32>,
    /// Inverse of `rows`: flat index to position, `u32::MAX` if not a row.
    pub(super) lookup: Vec<u32>,
}

/// Build the fused single-kernel regularisation's combined (5,5,5)-radius
/// autocorrelation kernel from the six curvature families' (already
/// unit-L2-normalised) taps and their scalar weights (see module docs).
/// Every one of the six families always qualifies for fusion in this crate
/// (unlike the Python original, which also has to guard against
/// spatially-varying per-dof weights and caller-supplied custom masks --
/// neither exists here: `RegularisationWeights` is always one scalar per
/// family and the six stencils are always the fixed canonical shapes from
/// `stencil::{dxx, dyy, dzz, dxy, dxz, dyz}`), so this simply sums every
/// family's contribution unconditionally (skipping any with zero weight,
/// which would contribute nothing anyway).
pub(super) fn build_combined_kernel(
    stencils: &[(Stencil, f64); 6],
    grid: &StructuredGrid3D,
) -> Vec<KernelTap> {
    let mut map: HashMap<(i32, i32, i32), f64> = HashMap::new();
    for (stencil, weight) in stencils {
        if *weight == 0.0 {
            continue;
        }
        let w2 = weight * weight;
        for (d1, c1) in stencil.offsets.iter().zip(stencil.coeffs.iter()) {
            for (d2, c2) in stencil.offsets.iter().zip(stencil.coeffs.iter()) {
                let e = (d2.0 - d1.0, d2.1 - d1.1, d2.2 - d1.2);
                *map.entry(e).or_insert(0.0) += w2 * c1 * c2;
            }
        }
    }
    // `HashMap`'s iteration order is randomised per-instance (a fresh random
    // hasher seed per `HashMap::new()`), so two structurally-identical
    // interpolators (same grid shape, same weights) could otherwise end up
    // with their combined kernel taps in a different order -- and since
    // float addition isn't associative, summing the *same* taps in a
    // *different* order in `fused_interior_regularisation_into` can differ
    // by a ULP or two between the two instances. Sorting by offset makes
    // the kernel's (and therefore every downstream sum's) order a pure
    // function of the stencils/weights, restoring the bit-for-bit
    // reproducibility every other part of this crate already assumes
    // between structurally-identical interpolators.
    let mut offsets: Vec<((i32, i32, i32), f64)> =
        map.into_iter().filter(|(_, v)| v.abs() > 1e-15).collect();
    offsets.sort_by_key(|(e, _)| *e);
    // Pre-convert each (i32,i32,i32) offset to a flat index delta for this
    // grid shape once, here, rather than recomputing `nx*e.1 + nx*ny*e.2`
    // for every (node, tap) pair inside `fused_interior_regularisation_into`'s
    // hot loop -- this was previously the dominant cost of the fused pass,
    // since it re-did the same two multiplies per tap on every single node
    // visited instead of once per tap ever.
    let nx_i = grid.nsteps[0] as i64;
    let ny_i = grid.nsteps[1] as i64;
    offsets
        .into_iter()
        .map(|(e, c)| (e.0 as i64 + nx_i * e.1 as i64 + nx_i * ny_i * e.2 as i64, c))
        .collect()
}

/// Look up a stencil's normalised coefficient at a specific tap offset (0 if
/// the stencil has no tap there). Only used to build the `BlockJacobiX`
/// preconditioner's off-diagonal (see `dxx_and_border_dx_offdiagonal`),
/// where we need specific named taps rather than an iteration over all of
/// them.
pub(super) fn coeff_at(stencil: &Stencil, offset: (i32, i32, i32)) -> f64 {
    stencil
        .offsets
        .iter()
        .zip(stencil.coeffs.iter())
        .find(|(o, _)| **o == offset)
        .map(|(_, c)| *c)
        .unwrap_or(0.0)
}
