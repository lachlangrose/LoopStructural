# Tasks: Cancel an update in the middle of a solve

**Input**: `specs/037-mid-solve-cancel/` (`spec.md`, `plan.md`)
**Prerequisites**: `plan.md` (required), `spec.md`, pull request 48 (branch `refactor/typed-errors-and-names`, commit `199e834c`)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Orchestrator notes

- Run this file with the spec-orchestrator skill. It has the rules for the
  worktree, the sub agents, the checks and the commits.
- Waves: 8. Tiers: [S] = simple model, [M] = standard model.
- Do not start a task with "Blocked by".
- Build branch: `feat/037-mid-solve-cancel`, made from `199e834c`.
- OP1, OP2 and OP3 of `plan.md` use their defaults. No task waits for them.

## Phase 1: Foundation (S1)

- [x] T001 [Found] [M] Add `CoreError::Cancelled`, `check_cancel` and the default `Interpolator::solve_cancellable`, with the test `the_default_method_reads_the_flag_first` (plan D1).
  - Files: `packages/loop_common_core/src/error.rs`, `packages/loop_common_core/src/interpolator.rs`, `packages/loop_interpolation_core_py/src/lib.rs`, `packages/loop_interpolation_core_wasm/src/lib.rs`
  - Needs: none
  - Wave: 1
  - Done when: `cargo test --release the_default_method_reads_the_flag_first`
    in `packages/loop_common_core` passes.
  - Context: The signatures and the text are in plan D1.

## Phase 2: User story 1, the solvers (S1, S2)

- [x] T002 [US1] [M] Test: write `tests/cancel.rs` with 7 solver cases (SC-003, FR-001, FR-005).
  - Files: `packages/loop_interpolation_core/tests/cancel.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo test --release --test cancel` in
    `packages/loop_interpolation_core` compiles, and the cancel tests fail.
  - Context: The cases and the tests are in the table "Tests" of the plan. A
    case that ignores the flag must fail by a limit, not run for ever.
- [x] T003 [US1] [M] Cancel in the grid method (plan D2).
  - Files: `packages/loop_interpolation_core/src/problem.rs`, `packages/loop_interpolation_core/src/fdi_method.rs`
  - Needs: T002
  - Wave: 3
  - Done when: the grid cases of `cargo test --release --test cancel` pass.
- [x] T004 [US1] [M] Cancel in the mesh methods, with the unit test `pcg_stops_at_the_iteration_of_the_cancel` (plan D3).
  - Files: `packages/loop_interpolation_core/src/cg.rs`, `packages/loop_interpolation_core/src/sparse.rs`, `packages/loop_interpolation_core/src/sparse/assembled.rs`, `packages/loop_interpolation_core/src/sparse_admm.rs`, `packages/loop_interpolation_core/src/mesh_method/method.rs`
  - Needs: T003
  - Wave: 4
  - Done when: `cargo test --release` in `packages/loop_interpolation_core`
    passes.

## Phase 3: User stories 1 to 4, the model (S3)

- [x] T005 [US1] [M] Test: a cancel in a solve keeps the edits and names the feature (SC-004, FR-002, FR-003, FR-004).
  - Files: `packages/loop_model_core/tests/engine_progress.rs`, `packages/loop_model_cli/tests/cli.rs`
  - Needs: T004
  - Wave: 5
  - Done when: the 3 new tests of `engine_progress` fail, because the solve
    runs to its end.
- [x] T006 [US1] [M] Pass the cancel through the model build (plan D4).
  - Files: `packages/loop_model_core/src/model/build.rs`, `packages/loop_model_core/src/api/engine/update.rs`, `packages/loop_model_core/src/error.rs`
  - Needs: T005
  - Wave: 6
  - Done when: `cargo test --release --test engine_progress` in
    `packages/loop_model_core` passes.

## Phase 4: Finish (S4)

- [x] T007 [Finish] [P] [M] Correct the documents (plan D5, FR-009).
  - Files: `packages/loop_model_core/src/progress.rs`, `packages/loop_model_core/src/api/engine/update.rs`, `packages/loop_model_core_py/src/model.rs`, `packages/loop_model_core_py/python/loop_model_core/loop_model_core.pyi`, `packages/loop_model_core_wasm/src/lib.rs`, `packages/loop_model_core_wasm/README.md`, `tests/native/test_engine_model.py`, `specs/028-engine-python-object-cli/spec.md`, `ROADMAP.md`, `specs/README.md`
  - Needs: T006
  - Wave: 7
  - Done when: `git grep -n "before the next feature" -- packages` gives
    nothing, and `cargo check --all-targets` passes.
  - Context: The texts are in plan D5.
- [x] T008 [Finish] [P] [M] Write `cancel_wait.rs` and measure SC-001, SC-002 and SC-005 (plan D6).
  - Files: `packages/loop_model_core/examples/cancel_wait.rs`, `packages/loop_model_core/Cargo.toml`, `specs/037-mid-solve-cancel/measurements.md`
  - Needs: T006
  - Wave: 7
  - Done when: `measurements.md` has a value for each limit of SC-001, SC-002
    and SC-005.
- [x] T009 [Finish] [M] Run the full checks (SC-006).
  - Files: `specs/037-mid-solve-cancel/measurements.md`
  - Needs: T007, T008
  - Wave: 8
  - Done when: the format check, the lint and the full test run of each
    package pass, with the feature sets of CI.

## Wave table

| Wave | Tasks | Tier [S] | Tier [M] |
|---|---|---|---|
| 1 | T001 | 0 | 1 |
| 2 | T002 | 0 | 1 |
| 3 | T003 | 0 | 1 |
| 4 | T004 | 0 | 1 |
| 5 | T005 | 0 | 1 |
| 6 | T006 | 0 | 1 |
| 7 | T007, T008 | 0 | 2 |
| 8 | T009 | 0 | 1 |

## Critical path

T001 -> T002 -> T003 -> T004 -> T005 -> T006 -> T007 -> T009

## Dependencies

S1 (T001 to T003) gives the flag to the grid method. S2 (T004) adds the mesh
methods. S3 (T005, T006) connects the model. S4 (T007 to T009) closes the spec.
