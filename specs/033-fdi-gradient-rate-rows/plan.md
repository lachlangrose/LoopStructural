# Implementation plan: Gradient rate rows for the FDI method

**Spec**: [spec.md](spec.md) | **Created**: 2026-12-21 | **Branch**: `feat/033-fdi-gradient-rate-rows` from `loopstructural2`

## Start condition

- Spec 033 has no open `[NEEDS CLARIFICATION]` item (review and cascade
  2026-12-21, commit `eec72719`).
- Spec 029 is built on `loopstructural2`: the mesh rows use
  `MeshView::volume_factor` (measure weight). SC-003 needs it for PLI and P2.
- Only `packages/loop_interpolation_core` and one doc comment in
  `packages/loop_common_core` change. No Python, no `loop_model_core`.

## Open points

- **OP1** Default: none. The FDI rows are at the cell centres of the box
  grid. The FDI method has no cell mask today, so "a cell with fewer than 8
  active corner nodes" (spec edge case) cannot occur. Recommended: no mask
  code; one note in the test file. Answer below if a mask is needed.
- **OP2** Default: the rate rows join the tangent list of the interpolator
  (D1). The solve report and the memory estimate then count them as
  tangent rows. Recommended: accept. A separate list costs one more family
  in the operator, the diagonal, the right side and the counts, for no
  change of the result.

## Answers

(empty)

## Summary

The FDI method accepts the support constraint `GradientNorm`. For each cell
centre, it evaluates the vector `t`, and adds one row
`(t/|t|)·∇f = |t|` with the trilinear gradient of the cell. The row uses the
same row normalisation as the tangent and gradient rows of FDI. No new
public type. Three new functions, one doc comment, one new test file, and
one changed test.

## Facts confirmed in the code

Read on `loopstructural2` at `eec72719`.

- `fdi_method.rs`: `FdiMethod::new` lists the support constraints
  `FixedValues`, `GradientOrthogonal`, `DirectionalRegularisation`.
  `add_support_constraint` refuses each kind that is not in the list.
  `add_support_rows` returns `UnsupportedConstraint` for `GradientNorm`
  (line 278). The other support rows use `node_points()` (all nodes).
- `fdi_method.rs` `GradientOrthogonal` arm: evaluates `vectors.try_vectors`
  at the world points, sets NaN for a vector of length 0, uses
  `finite_locations`, turns each vector to local with
  `RigidTransform::vector_to_local`, and calls `Problem::add_tangent`. The
  caller's evaluator is not changed (it gives a new `Vec`).
- `problem.rs` `add_vectors(family, points, vectors, weights, add)`: checks
  lengths, finite points, vectors of length more than 0 (`check_vector`) and
  weights, reserves rows by family, counts points outside the grid, calls
  `add` for each row.
- `interpolator.rs` `build_orthogonal_constraint(point, vector, weight)`
  (private, line 1079): trilinear gradient coefficients, `v_unit · grad`,
  divided by the row norm; `value: 0.0`. Callers: `add_gradient_constraint`
  (2 calls) and `add_tangent_constraint`.
- `interpolator.rs` `add_norm_constraint` uses `value = target / row_norm`
  with the same row normalisation. The right side
  (`add_data_rhs`) includes `tangent_constraints`, so a tangent row with a
  value that is not 0 is solved correctly. `Problem::counts()` counts
  `n_tangent_constraints()`, so `estimate_memory` and `Problem::start`
  (session) include the rows.
- Row normalisation: each FDI row is divided by the norm of its
  coefficients. A change of the length unit by a factor `k` (points times
  `k`, rate the same, thus values times `k`) multiplies the residual of each
  row kind by `k`. The solution then scales exactly (FR-005). No new weight
  rule is necessary.
- `mesh_method/support.rs` `gradient_rows`: the row is
  `(t/|t|)·∇f = |t|`, weight `w · rule factor · volume_factor(e)`,
  centroid or `gauss4` points. This is the reference meaning (FR-002).
- `loop_common_core/src/support_constraint.rs`: the doc of `GradientNorm`
  says "The gradient equals the vector in direction and norm". This is not
  what the mesh rows do (one row along the direction). D4 corrects it.
- `loop_model_core/src/model/constraints.rs` `fold_constraints` sends
  `GradientNorm` only for mesh jobs (`build.rs` line 774, `mesh.fold`). No
  FDI caller exists, so FR-008 holds.
- `tests/fdi_method.rs::gradient_norm_constraint_is_unsupported` expects the
  old error. It must change.

## Technical context

- Language: Rust 2021, crate `loop_interpolation_core`; doc change in
  `loop_common_core`.
- Commands (`.dev-tools/project.json`): `cargo check --all-targets`,
  `cargo test --release`, `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`, each in the package folder.
- No new dependency.

## Constitution check

| Rule | Result | Note |
|---|---|---|
| GeologicalModel API boundary | Pass | No Python change; no model result changes (FR-008). |
| Independently testable, reversible stage | Pass | One constraint path. Revert: remove the arm and the capability. |
| ROADMAP is the architecture reference | Pass | No decision changes. Spec 032 adds the ROADMAP entry. |
| Specs under `specs/NNN-name/` | Pass | – |
| Merge gate (`pytest`, `ruff`) | Not applicable | No Python file changes. The cargo commands apply. |
| Code conventions (numpy docstrings, type hints) | Not applicable | Rust only. |

## Design decisions

### Stage order

- S1: D1 and D2 (interpolator and problem rows), with unit tests.
- S2: D3 (FDI method arm and capability) and D4 (doc), with the changed FDI
  test.
- S3: D5 (integration tests) and D6 (timing).

### D1. Interpolator row (FR-002, FR-005; S1)

In `interpolator.rs`:

- Change the private `build_orthogonal_constraint` to
  `fn build_orthogonal_constraint(&self, point: [f64; 3], vector: [f64; 3], rate: f64, weight: f64) -> Option<PointConstraint>`.
  It sets `value: rate / row_norm`. The 3 existing calls pass `0.0`, so their
  rows do not change.
- Add:

```rust
/// Add a gradient rate row at `point`: `(vector/|vector|) . grad f = |vector|`.
/// One row, normalised as the tangent rows. Points outside the grid, or a
/// vector of length 0, are dropped.
pub fn add_gradient_rate_constraint(&mut self, point: [f64; 3], vector: [f64; 3], weight: f64)
```

  It calls `build_orthogonal_constraint(point, vector, norm3(vector), weight)`
  and pushes the row into `tangent_constraints` (OP2).

Unit test in `interpolator.rs` `mod tests`: on a 5×5×5 grid with one value
row `f(0) = 0` and rate rows along `x` with length 2 at all cell centres,
the solved `∂f/∂x` is 2 within 1e-6.

### D2. Problem rows (FR-004, FR-007; S1)

In `problem.rs`:

```rust
/// Gradient rate rows: `(v/|v|) . grad f = |v|` at each point.
pub fn add_gradient_rate(
    &mut self,
    points: &[f64],
    vectors: &[f64],
    weights: &[f64],
) -> Result<(), CoreError>
```

It calls `add_vectors("gradient_rate", points, vectors, weights, |i, p, v, w| i.add_gradient_rate_constraint(p, v, w))`.
In `add_vectors`, the `match family` gets `"gradient_rate" => self.interp_mut().reserve_tangent(valid)`.
The checks of `add_vectors` apply (a vector of length 0 is an input error at
this level; the FDI method removes those vectors first, D3).

### D3. FDI method (FR-001, FR-003, FR-004, FR-006; S2)

In `fdi_method.rs`:

- `FdiMethod::new`: add `SupportConstraintKind::GradientNorm` to
  `caps.support_constraints` (after `GradientOrthogonal`).
- Add:

```rust
/// Return the local and the world coordinates of all cell centres, x index fastest.
fn cell_centre_points(&self) -> (Vec<f64>, Vec<f64>)
```

  The cells are `(nsteps[a] - 1)` on each axis. The centre of cell
  `(i, j, k)` is `origin + (i + 0.5, j + 0.5, k + 0.5) * step_vector`
  (local); world with `RigidTransform::to_world`, as `node_points`.
- Replace the `GradientNorm` arm of `add_support_rows`:
  1. `let (local, world) = self.cell_centre_points();`
  2. `let t = vectors.try_vectors(&world)?;`
  3. For each point, the norm of `t`; NaN if it is not finite or is 0.
  4. `let (kept, dropped) = finite_locations(&norms);`
  5. For each kept point, the local vector:
     `self.frame.map_or(v, |f| f.vector_to_local(v))` (a rigid transform
     keeps the length, so the rate does not change).
  6. If `kept` is not empty: `p.add_gradient_rate(&points, &v, &vec![*weight; kept.len()])?`.
  7. `Ok(("gradient_norm", dropped))`.

  The `try_vectors` result is a new `Vec`, so the caller's data do not change
  (FR-006).

### D4. Doc of `GradientNorm` (FR-002; S2)

In `packages/loop_common_core/src/support_constraint.rs`, change the doc of
the `GradientNorm` variant and of `SupportConstraintKind::GradientNorm` to:
"The derivative of the field along the vector direction equals the vector
length: `(t/|t|) · ∇f = |t|`. One row at each sample point."

### D5. Tests (all SC; S3)

New file `packages/loop_interpolation_core/tests/gradient_rate.rs`. Helpers
in the file: `struct Constant([f64; 3])` and `struct FnVectors(fn([f64; 3]) -> [f64; 3])`
that implement `VectorEvaluator`, and `struct NanAt(Vec<usize>, [f64; 3])`
that gives NaN at given cell centres. Mesh supports come from
`tests/common/mesh_fixture.rs` (as `mesh_constraints.rs` uses it).

| Test | Checks |
|---|---|
| `fdi_rate_equals_vector_length` | FDI box 9×9×9 nodes over `[0,8]^3`, one value `f(4,4,4)=0`, `GradientNorm` with `Constant(d·L)`, `d = (1,2,2)/3`, `L ∈ {0.5, 1, 2}`: `evaluate_gradient · d = L` within 1e-6 at all cell centres (US1-1, US1-2, SC-001). |
| `all_supports_give_the_same_rate` | Same case on FDI, PLI, P2 `centroid`, P2 `gauss4` (box mesh of the fixture): rate within 1e-6 of `L` on each (US2-1, SC-002). |
| `rate_does_not_change_with_the_length_unit` | Each support at scale 1 and 1000 (points and grid times 1000, same vectors): rate equal within 1e-6, iteration counts within 10 % (US2-2, SC-003). |
| `concentric_fold_rate_is_constant` | FDI grid over `x ∈ [-10,10]`, `z ∈ [0.5,10]`, `y ∈ [0,4]`, cell 0.25. `t = (z, 0, -x)/r`. Value rows `f = 0` on the plane `x = 0`. Rate CV along 10 arcs `r ∈ [2.5, 9.5]` (outside 2 cells of the core) is 0.05 or less (US1-3, SC-004). |
| `nan_vectors_are_dropped_and_counted` | `NanAt` at 10 cell centres: no error, `report.dropped` has `gradient_norm` with count 10 (US1-4, FR-004). |
| `caller_vectors_do_not_change` | An evaluator that holds a `Vec<f64>`; after `solve`, the vector is bit-for-bit the same (US1-5, FR-006). |
| `session_and_memory_estimate_include_the_rows` | `Problem` with `add_gradient_rate`: `start(settings)` stepped to the end gives the field of `solve` within 1e-8; `estimate_memory` is larger than without the rows (US1-6, FR-007). |
| `frame_turns_the_vectors` | FDI with a rigid `frame` (rotation 30° about z): rate along the world direction is `L` within 1e-6 (spec edge case "frame"). |

Changed test in `tests/fdi_method.rs`:
`gradient_norm_constraint_is_unsupported` becomes
`gradient_norm_constraint_is_supported`: the call returns `Ok(())` and
`capabilities().support_constraints` contains `GradientNorm`.

### D6. Timing (SC-006; S3)

`#[ignore]` test `fdi_rate_rows_time` in `gradient_rate.rs`, on a grid of
57×57×57 nodes (185 193) with a `Constant` vector:

1. Time `Problem::add_gradient_rate` on all cell centres with
   `std::time::Instant`.
2. Time the `solve` of an `FdiMethod` with the same constraint and one value.
3. Pass if time 1 is 20 % of time 2 or less. Print both times.

Time 1 does not include the evaluation of the vectors, because the caller's
evaluator owns that cost. Record the numbers in
`specs/033-fdi-gradient-rate-rows/verification.md`.

## Components and files

**loop_common_core**

- `packages/loop_common_core/src/support_constraint.rs` (D4, doc only)

**loop_interpolation_core**

- `packages/loop_interpolation_core/src/interpolator.rs` (D1)
- `packages/loop_interpolation_core/src/problem.rs` (D2)
- `packages/loop_interpolation_core/src/fdi_method.rs` (D3)
- `packages/loop_interpolation_core/tests/gradient_rate.rs` (new, D5, D6)
- `packages/loop_interpolation_core/tests/fdi_method.rs` (D5, one test)

**specs**

- `specs/033-fdi-gradient-rate-rows/verification.md` (new, D6 and SC-005)

## Test strategy

- S1: `cargo test --release -p loop_interpolation_core --lib` (D1 unit test).
- S2: `cargo test --release --test fdi_method`.
- S3: `cargo test --release --test gradient_rate`, then
  `cargo test --release -- --ignored fdi_rate_rows_time`.
- SC-005: `cargo test --release` in `packages/loop_interpolation_core` and
  `packages/loop_model_core`; 0 new failures against a baseline run on
  `loopstructural2` before S1 (record both in `verification.md`).
- `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` in both
  changed packages.

## Requirement coverage

| Requirement | Plan part | Test |
|---|---|---|
| FR-001 | D3 (capability, arm) | `fdi_rate_equals_vector_length`, changed `fdi_method.rs` test |
| FR-002 | D1, D4 | `fdi_rate_equals_vector_length`, `all_supports_give_the_same_rate` |
| FR-003 | D3 `cell_centre_points` | `fdi_rate_equals_vector_length` |
| FR-004 | D3 steps 3 to 4 | `nan_vectors_are_dropped_and_counted` |
| FR-005 | Row normalisation (Facts), D1 | `rate_does_not_change_with_the_length_unit` |
| FR-006 | D3 step 2 | `caller_vectors_do_not_change` |
| FR-007 | D2 (tangent list in counts) | `session_and_memory_estimate_include_the_rows` |
| FR-008 | D1 (old calls pass 0.0); no FDI caller of `GradientNorm` | SC-005 run |
| SC-001 | D5 | `fdi_rate_equals_vector_length` |
| SC-002 | D5 | `all_supports_give_the_same_rate` |
| SC-003 | D5 | `rate_does_not_change_with_the_length_unit` |
| SC-004 | D5 | `concentric_fold_rate_is_constant` |
| SC-005 | Test strategy | full test runs, `verification.md` |
| SC-006 | D6 | `fdi_rate_rows_time` (ignored) |

No gap.

## Handover

For spec 032:

- `SupportConstraint::GradientNorm { vectors, weight }` works on FDI, PLI
  and P2 with one meaning: `(t/|t|)·∇f = |t|`. Spec 032 passes `λ·t` with
  weight 1 (spec 032 FR-004, FR-005).
- FDI sample points are the cell centres; PLI the element centroids; P2
  `centroid` or `gauss4` by the method setting `sample_rule`.
- A NaN vector gives no row and a `gradient_norm` dropped count; spec 032
  uses NaN where `t` is not defined (spec 032 FR-019).
- `Problem::add_gradient_rate(points, vectors, weights)` for a direct FDI
  caller.
