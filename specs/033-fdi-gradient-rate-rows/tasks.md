# Tasks: Gradient rate rows for the FDI method

**Input**: `specs/033-fdi-gradient-rate-rows/` (`spec.md`, `plan.md`)
**Prerequisites**: `plan.md` (required), `spec.md`, spec 029 built (branch `loopstructural2`, commit `b48b43be`)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Orchestrator notes

- Run this file with the spec-orchestrator skill. It has the rules for the
  worktree, the sub agents, the checks and the commits.
- Waves: 5. Tiers: [S] = simple model, [M] = standard model.
- Do not start a task with "Blocked by".
- Build branch: `feat/033-fdi-gradient-rate-rows`, made from `loopstructural2`
  at `b48b43be`.
- Build commands (`.dev-tools/project.json`), in the package folder
  (`packages/loop_interpolation_core`, `packages/loop_common_core` or
  `packages/loop_model_core`): `cargo check --all-targets`,
  `cargo test --release`, `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`. Run one cargo command at a time.
- No Python file changes. Do not run `pytest` for this spec.
- Known failures exist on the base. The rule is "no new failure". T001 records
  the base.
- Open points OP1 and OP2 of `plan.md` have recommended defaults (no cell
  mask; the rate rows join the tangent list). No task waits for them.
- Hot files: `packages/loop_interpolation_core/tests/gradient_rate.rs` (T004,
  T006) and `specs/033-fdi-gradient-rate-rows/verification.md` (T001, T006,
  T007) are chains.

## Phase 1: Setup

- [ ] T001 [Setup] [P] [S] Record the base test results of the two crates in `verification.md`.
  - Files: `specs/033-fdi-gradient-rate-rows/verification.md`
  - Needs: none
  - Wave: 1
  - Done when: `verification.md` has a "Base" section with the pass and fail
    counts and the names of the failed tests of `cargo test --release` in
    `packages/loop_interpolation_core` and in `packages/loop_model_core`.
  - Context: Run each command in its package folder, one at a time. Copy the
    `test result:` lines and the names of failed tests. Do not change code.
    The file is new. Title: `# Verification: 033-fdi-gradient-rate-rows`.
    Record the commit (`git rev-parse --short HEAD`) and the date.

## Phase 2: Foundation

- [ ] T002 [Found] [P] [M] Add the gradient rate row to the FDI interpolator and to `Problem` (plan D1, D2).
  - Files: `packages/loop_interpolation_core/src/interpolator.rs`, `packages/loop_interpolation_core/src/problem.rs`
  - Needs: none
  - Wave: 1
  - Done when: `cargo test --release --lib gradient_rate` in
    `packages/loop_interpolation_core` fails before the change and passes
    after it, and `cargo test --release` gives no new failure against T001.
  - Context: In `interpolator.rs`, change the private
    `fn build_orthogonal_constraint(&self, point: [f64; 3], vector: [f64; 3], weight: f64) -> Option<PointConstraint>`
    to take `rate: f64` after `vector`, and set `value: rate / row_norm`
    (the row is divided by `row_norm`, as `add_norm_constraint` does). The 3
    existing calls (2 in `add_gradient_constraint`, 1 in
    `add_tangent_constraint`) pass `0.0`. Add
    `pub fn add_gradient_rate_constraint(&mut self, point: [f64; 3], vector: [f64; 3], weight: f64)`:
    `build_orthogonal_constraint(point, vector, norm3(vector), weight)`, push
    into `tangent_constraints`. Doc: `(vector/|vector|) . grad f = |vector|`.
    In `problem.rs`, add `pub fn add_gradient_rate(&mut self, points: &[f64], vectors: &[f64], weights: &[f64]) -> Result<(), CoreError>`
    through `add_vectors("gradient_rate", ...)` calling
    `add_gradient_rate_constraint`; in `add_vectors` add
    `"gradient_rate" => self.interp_mut().reserve_tangent(valid)`.
    Unit test `gradient_rate_sets_the_derivative` in `interpolator.rs`
    `mod tests`: 5×5×5 nodes, step 1, one value `f(0,0,0) = 0`, rate rows
    `(2,0,0)` at all 64 cell centres; solved `∂f/∂x = 2` within 1e-6 at the
    cell centres.

- [ ] T003 [Found] [P] [S] Correct the doc of `GradientNorm` (plan D4).
  - Files: `packages/loop_common_core/src/support_constraint.rs`
  - Needs: none
  - Wave: 1
  - Done when: `cargo check --all-targets` and `cargo test --release --doc`
    pass in `packages/loop_common_core`.
  - Context: Two doc comments change, on the variant
    `SupportConstraint::GradientNorm` (now "The gradient equals the vector in
    direction and norm.") and on `SupportConstraintKind::GradientNorm` (now
    "Gradient equal to a vector."). New text for both: "The derivative of the
    field along the vector direction equals the vector length:
    `(t/|t|) · ∇f = |t|`. One row at each sample point." Doc only; no code
    change.

## Phase 3: User stories 1 and 2 (FDI rate rows, one meaning on all supports)

- [ ] T004 [US1] [M] Test: write `tests/gradient_rate.rs` with the spec 033 scenarios (plan D5).
  - Files: `packages/loop_interpolation_core/tests/gradient_rate.rs`
  - Needs: T002
  - Wave: 2
  - Done when: `cargo test --release --test gradient_rate` in
    `packages/loop_interpolation_core` compiles and fails, because the FDI
    method refuses `GradientNorm` (the mesh and `Problem` tests can pass).
  - Context: New file. Helpers: `struct Constant([f64; 3])`,
    `struct FnVectors(fn([f64; 3]) -> [f64; 3])`,
    `struct NanAt(Vec<usize>, [f64; 3])` (NaN at the given cell-centre
    indices, x fastest), `struct Held(Vec<f64>)`; each implements
    `loop_common_core::evaluate::VectorEvaluator` (`fn vectors(&self, points: &[f64]) -> Vec<f64>`, 3n in, 3n out).
    Methods: `FdiMethod::new(grid, frame)`, `MeshMethod::new_pli`,
    `MeshMethod::new_p2` on `TetraSupport::from_grid(&grid, order, None)` (as
    `tests/mesh_constraints.rs`), P2 setting `SAMPLE_RULE` text `"centroid"`
    or `"gauss4"`. Tests and values: the table of plan D5, except
    `fdi_rate_rows_time` (T006): `fdi_rate_equals_vector_length`,
    `all_supports_give_the_same_rate`,
    `rate_does_not_change_with_the_length_unit`,
    `concentric_fold_rate_is_constant`, `nan_vectors_are_dropped_and_counted`,
    `caller_vectors_do_not_change`,
    `session_and_memory_estimate_include_the_rows` (use `Problem`,
    `Settings`, `Problem::start` and the session as `tests/session_cg.rs`),
    `frame_turns_the_vectors`. Constraint:
    `SupportConstraint::GradientNorm { vectors: Arc<dyn VectorEvaluator>, weight: 1.0 }`.

- [ ] T005 [US1] [M] Add `GradientNorm` to the FDI method at the cell centres (plan D3).
  - Files: `packages/loop_interpolation_core/src/fdi_method.rs`, `packages/loop_interpolation_core/tests/fdi_method.rs`
  - Needs: T004
  - Wave: 3
  - Done when: `cargo test --release --test gradient_rate` and
    `cargo test --release --test fdi_method` pass in
    `packages/loop_interpolation_core`.
  - Context: In `FdiMethod::new`, add `SupportConstraintKind::GradientNorm`
    to `caps.support_constraints` after `GradientOrthogonal`. Add
    `fn cell_centre_points(&self) -> (Vec<f64>, Vec<f64>)` (local, world;
    cells `nsteps[a] - 1` per axis, x fastest; centre
    `origin + (i+0.5, j+0.5, k+0.5) * step_vector`; world through
    `RigidTransform::to_world`, as `node_points`). Replace the
    `GradientNorm` arm of `add_support_rows`: evaluate
    `vectors.try_vectors(&world)?`; norm NaN if not finite or 0;
    `finite_locations(&norms)`; local vector with
    `self.frame.map_or(v, |f| f.vector_to_local(v))`; call
    `p.add_gradient_rate(&points, &v, &vec![*weight; kept.len()])?` when
    `kept` is not empty; return `Ok(("gradient_norm", dropped))`. In
    `tests/fdi_method.rs`, rename `gradient_norm_constraint_is_unsupported`
    to `gradient_norm_constraint_is_supported`: `add_support_constraint`
    returns `Ok(())`, and `capabilities().support_constraints` contains
    `SupportConstraintKind::GradientNorm`.

## Phase 4: Finish

- [ ] T006 [Finish] [M] Timing test of the FDI rate rows (SC-006, plan D6).
  - Files: `packages/loop_interpolation_core/tests/gradient_rate.rs`, `specs/033-fdi-gradient-rate-rows/verification.md`
  - Needs: T001, T005
  - Wave: 4
  - Done when: `cargo test --release --test gradient_rate -- --ignored fdi_rate_rows_time --nocapture`
    passes in `packages/loop_interpolation_core`, and `verification.md` has
    an "SC-006" section with both times.
  - Context: Add `#[ignore]` test `fdi_rate_rows_time`: grid 57×57×57 nodes,
    step 1, `Constant([1.0, 0.0, 0.0])`. Time 1: `Problem::add_gradient_rate`
    on all cell centres (`std::time::Instant`). Time 2: `solve` of an
    `FdiMethod` with the `GradientNorm` constraint and one value row. Assert
    time 1 ≤ 0.2 × time 2. Print both. Record them in `verification.md` with
    the computer name and the thread count.

- [ ] T007 [Finish] [M] Full checks and SC-005 record.
  - Files: `specs/033-fdi-gradient-rate-rows/verification.md`
  - Needs: T003, T006
  - Wave: 5
  - Done when: in `packages/loop_interpolation_core`,
    `packages/loop_common_core` and `packages/loop_model_core`,
    `cargo test --release` has no new failure against the T001 base, and
    `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass;
    `verification.md` has a "Final" section with the counts and a row for
    each SC-001 to SC-006 with the test that checks it.
  - Context: Rule: no new failure (SC-005). A new failure stops the task:
    record it and report; do not change a test tolerance. Map: SC-001
    `fdi_rate_equals_vector_length`, SC-002 `all_supports_give_the_same_rate`,
    SC-003 `rate_does_not_change_with_the_length_unit`, SC-004
    `concentric_fold_rate_is_constant`, SC-005 the full runs, SC-006
    `fdi_rate_rows_time`.

## Wave table

| Wave | Tasks | Tier [S] | Tier [M] |
|---|---|---|---|
| 1 | T001, T002, T003 | 2 | 1 |
| 2 | T004 | 0 | 1 |
| 3 | T005 | 0 | 1 |
| 4 | T006 | 0 | 1 |
| 5 | T007 | 0 | 1 |

## Critical path

T002 -> T004 -> T005 -> T006 -> T007

## Dependencies

- T001 (base), T002 (rows) and T003 (doc) start at once.
- T004 (tests) needs the `Problem` row of T002. T005 (FDI arm) makes the T004
  tests pass.
- T006 (timing) needs T005 and the `verification.md` of T001. T007 runs all
  checks last.
