# Implementation plan: Cancel an update in the middle of a solve

**Spec**: [spec.md](spec.md) | **Created**: 2026-12-31 | **Branch**: `feat/037-mid-solve-cancel` from `refactor/typed-errors-and-names` (pull request 48)

## Start condition

- The maintainer accepted the spec and the open points below.
- Pull requests 46, 47 and 48 are merged, or this branch starts from the
  branch of pull request 48 (`199e834c`). All file names and functions below
  are from that commit. They do not exist in this form on `loopstructural2`.

## Open points

None of these blocks a task. The default applies if there is no answer.

- **OP1** Start on the branch of pull request 48, or wait for the merge?
  Default: start on the branch, and rebase after the merge. Pull request 48
  keeps the typed solver error (`NativeBuildError::Solve { source }`), and
  pull request 47 lets an update work on a copy. This plan needs both.
- **OP2** How often does a solver read the flag? Default: before each
  iteration. The measured cost is zero (see "Prototype").
- **OP3** Ctrl-C in `Model.update()` of Python. Default: not in this spec. The
  command line has the pattern already (a second thread and a poll each
  50 ms), so a later change is small.

## Answers

(empty)

## Summary

The cancel flag of `UpdateControl` goes down to the solvers. Three layers
change:

1. `loop-common-core`: the error `Cancelled`, one helper, and one trait method
   with a default.
2. `loop-interpolation-core`: the grid method steps its solve session one
   iteration at a time. The conjugate gradient of the mesh methods reads the
   flag in its loop.
3. `loop-model-core`: the build passes the flag, and turns the solver error
   into the existing `ModelError::Cancelled` with the name of the feature.

No new dependency, no new crate, no recipe change, and no change of a file
format. `loop-model-cli`, the Python object and the browser binding need no
new code for the cancel, only one new error arm and new texts.

## Prototype

A prototype of D1 to D4 was built on `199e834c` on 2026-12-31. It is not in
this repository. Its times are single runs on a 10-core Mac with other work on
the computer.

| Case | Wait from the cancel to the end |
|---|---|
| Grid, map with 6 faults, 10 000 elements, 6 points of the update | 0.4 ms or less |
| Grid, the same model, 100 000 elements, 3 points | 0.9 ms or less |
| Grid, fault network, 1 000 000 elements, 2 points | 2.3 ms or less |
| Grid with multigrid, map, 1 000 000 elements, in the iterations | 29 ms |
| Grid with multigrid, the same, in the setup of the first solve | 798 ms |
| PLI, fault network, 100 000 elements, in the iterations | 77 ms |
| PLI, the same, before the first iteration | 1 286 ms |
| P2, fault network, 20 000 elements, in the iterations | 19 ms |
| P2, the same, before the first iteration | 180 ms |

- Solved fields for the grid method (10 000 elements), PLI (400) and P2 (60):
  no flag, a flag that is never set, and an update after a cancel give the
  same bytes. Solves with bounds were not run.
- Time with a flag that is never set, against no flag, best of 6 alternating
  runs: 1.004 with 1 thread and 0.995 with 4 threads.
- The list of the features to build was the same before and after each cancel.
- The prototype gave the name of the job (`fault_2__0`), not of the feature.
  D4 corrects this (FR-003).
- All test code compiled with no change (FR-007). About 1 000 existing tests
  passed and none failed: all of `loop_common_core`,
  `loop_interpolation_core`, `loop_io_core` and `loop_model_cli`, and a part of
  `loop_model_core` (with `model_build`, `fold_build`, `history_edit` and
  `engine_progress`). The long test binaries `update_*` and most golden tests
  of `loop_model_core`, and the Python tests, were not run. SC-006 is thus
  open.

The longest steps that cannot stop in their middle:

| Step | Elements | Longest time |
|---|---|---|
| Grid, setup of the session, default preconditioner | 1 000 000 | 27 ms |
| Grid, setup of the session, multigrid | 1 000 000 | 1 677 ms |
| PLI, before `begin_solve` (the instructions, which make the mesh) | 100 000 | more than 1 286 ms |
| PLI, `assemble` | 100 000 | 604 ms |
| PLI, rows into the `SparseProblem` | 100 000 | 293 ms |
| PLI, normal matrix | 100 000 | 440 ms |
| After the last solve, map model (grid) | 100 000 | 6 ms |

The PLI time before `begin_solve` is the wait of the cancel at 0.5 s. The error
named the feature, so the check of `begin_solve` stopped the update. The step
itself was not timed. D6 must time it.

## Facts confirmed in the code

Read at `199e834c`.

- `api/engine/update.rs`: `Work::begin_solve` reads the flag before each
  solve call. `Model::solve` and `Model::build_from_source` are the only
  callers of `ModelSnapshot::build_features` in the engine.
- `Model::update_with` keeps the pending edits for `ModelError::Cancelled` and
  calls `undo` for every other error. The build works on the copy `Work`, so a
  cancel in a solve needs no repair (FR-004). The new error must therefore
  arrive as `ModelError::Cancelled`. As `ModelError::Build` it would undo the
  edits of the user.
- `model/build.rs`: the two solver calls are in `build_grid`
  (`method.solve()`) and in `solve_mesh` (`method.solve()`). One fault is one
  `build_features` call with 3 jobs.
- `problem.rs` `Problem::solve` loops over `SolveSession::step(1 << 20)`.
  `step(n)` keeps its state between calls, for CG and for ADMM.
- `cg.rs` `conjugate_gradient_preconditioned` is a closed loop. The mesh
  methods use it from `sparse.rs` (1 call), `sparse/assembled.rs` (1) and
  `sparse_admm.rs` (2). `interpolator.rs` has 2 more calls, which the engine
  does not use.
- The name `solve_with` exists on `FiniteDifferenceInterpolator` with a
  different meaning, so this plan does not use it. The names
  `solve_cancellable`, `check_cancel`, `pcg` and `build_features_cancellable`
  are free.
- `loop_model_cli/src/build.rs` runs the update on a second thread, and polls
  each 50 ms. The program sets its flag from the signal handler. So FR-008
  needs no code.
- The Python object and the program share one flag type (`AtomicBool`) with
  the engine.
- An exhaustive `match` on `CoreError` is in `loop_common_core/src/error.rs`,
  `loop_interpolation_core_py/src/lib.rs` and
  `loop_interpolation_core_wasm/src/lib.rs`.

## Technical context

- Rust, edition 2024. Commands: `.dev-tools/project.json`, for each package
  `cargo check --all-targets`, `cargo test --release`, `cargo fmt --check` and
  `cargo clippy --all-targets -- -D warnings`. CI also checks the feature sets
  default, `parallel`, no default, and wasm.
- `AtomicBool` is in the standard library and works on wasm.

## Constitution check

| Rule | Result | Note |
|---|---|---|
| `GeologicalModel` API boundary | Pass | No Python API changes. `Model.cancel()` keeps its form. |
| Independently testable, reversible stages | Pass | S1 to S3 each pass all tests alone. Revert S3, and the solvers keep an unused method. |
| ROADMAP is the architecture reference | Pass | D5 adds the decision. |
| Specs under `specs/NNN-name/` | Pass | - |
| Merge gate (`pytest`, `ruff`) | Must run | The type stub of the Python package changes. |
| Code conventions | Pass | The Rust documents keep the style of each file. |

## Design decisions

### Stage order

- S1: D1 (common core), D2 (grid method), with tests.
- S2: D3 (mesh methods), with tests.
- S3: D4 (model build), with tests. The user gets the cancel here.
- S4: D5 (documents), D6 (measurements).

S1 comes first. S2 and S3 both need only S1.

### D1. The cancel in the common core (FR-005, FR-007; S1)

`loop_common_core/src/error.rs`: new variant of `CoreError`, after
`SolveRunning`:

```rust
/// The caller asked the solve to stop. There is no result.
Cancelled,
```

Text: `the solve was cancelled`. Add the arm in
`loop_interpolation_core_py/src/lib.rs` (`PyRuntimeError`, as `SolveRunning`)
and in `loop_interpolation_core_wasm/src/lib.rs` (the name `"Cancelled"`).

`loop_common_core/src/interpolator.rs`:

```rust
/// Return `Cancelled` if the flag is set. `None` never cancels.
pub fn check_cancel(cancel: Option<&AtomicBool>) -> Result<(), CoreError>
```

It loads with `Ordering::Relaxed`: the flag protects no other data.

New method of the trait `Interpolator`:

```rust
/// As `solve`, but stop with `Cancelled` soon after the flag is set. The method keeps
/// its last solution then. The default reads the flag only before the solve.
fn solve_cancellable(
    &mut self,
    cancel: Option<&AtomicBool>,
) -> Result<SolveReport, CoreError> {
    check_cancel(cancel)?;
    self.solve()
}
```

The default keeps the test methods of `loop_model_core/tests` and each method
from outside the library compiling (FR-007).

### D2. Grid method (FR-001, FR-006; S1)

`loop_interpolation_core/src/problem.rs`:

```rust
/// As `solve`, but read the cancel flag before each iteration.
pub fn solve_cancellable(
    self,
    s: Settings,
    cancel: Option<&AtomicBool>,
) -> Result<(Field, SolveReport), CoreError>
```

- Call `check_cancel` before `start`, and before each `step`.
- The size of a step is 1 with a flag, and `1 << 20` with no flag.
- `Problem::solve(s)` calls it with `None`.
- On a cancel the session is dropped. This frees its memory (spec 001).
- `start` does not read the flag. It took 27 ms at 1 000 000 elements with the
  default preconditioner. The multigrid setup (`VCycle::new`) took 1.7 s, which
  SC-002 permits.

`fdi_method.rs`: `solve_cancellable` holds the present body of `solve`, and
calls `Problem::solve_cancellable`. `solve` calls it with `None`. On a cancel,
`self.values`, `self.field` and `self.start` do not change, because the body
sets them only after the solve.

This covers CG, ADMM and the multigrid preconditioner, because all of them run
in the session.

### D3. Mesh methods (FR-001, FR-002, FR-006; S2)

`cg.rs`: move the body of `conjugate_gradient_preconditioned` to

```rust
pub(crate) fn pcg<F, P>(
    apply: F,
    precondition: P,
    rhs: &[f64],
    x0: Option<Vec<f64>>,
    max_iter: usize,
    tol: f64,
    cancel: Option<&AtomicBool>,
) -> Result<CgResult, CoreError>
```

It reads the flag at the top of each iteration and gives `Cancelled` on a
cancel. A partial result can thus not be used by accident (FR-005). The public
function keeps its signature and calls `pcg` with no flag.

Each of these gets the parameter `cancel: Option<&AtomicBool>`:

| Function | Change |
|---|---|
| `SparseProblem::solve` | public, no change; calls the new `pub(crate) solve_cancellable` |
| `SparseProblem::solve_bounded` | public, no change; calls the new `pub(crate) solve_bounded_cancellable` |
| `SparseProblem::solve_assembled` | `pub(crate)`, new parameter; also `check_cancel` after the normal matrix |
| `SparseProblem::solve_admm` | `pub(crate)`, new parameter, for both CG calls; also `check_cancel` at the start of each outer iteration, because an inner solve that starts at its tolerance reads no flag |

`mesh_method/method.rs`: `solve_cancellable` holds the present body of
`solve`. It calls `check_cancel` before `assemble`, after `assemble`, and after
the rows are in the `SparseProblem`.

### D4. Model build (FR-002, FR-003, FR-004; S3)

`model/build.rs`:

- New `pub fn build_features_cancellable(&self, jobs, faults, threads, factory, cancel: Option<&AtomicBool>)`
  with the present body of `build_features`. `build_features` keeps its
  signature and calls it with `None`. About 30 test calls stay as they are.
- New field `cancel: Option<&'a AtomicBool>` of `Batch`.
- In the loop over the jobs: `check_cancel` before each job, as
  `NativeBuildError::Solve { job, source: CoreError::Cancelled }`.
- `build_grid` calls `method.solve_cancellable(self.cancel)`. `solve_mesh` gets
  the `Batch` in place of the factory, and does the same.

`api/engine/update.rs`: `Model::solve` and `build_from_source` copy
`work.control.cancel` before the closure, call `build_features_cancellable`,
and map the error with one new function:

```rust
/// Turn the cancel of a solver into the cancel of the update. `name` is the feature.
fn cancelled_as(name: &str, e: NativeBuildError) -> ModelError {
    match e {
        NativeBuildError::Solve { source: CoreError::Cancelled, .. } => {
            ModelError::Cancelled { before: name.into() }
        }
        e => e.into(),
    }
}
```

The mapping is here and not in `From<NativeBuildError>`, because only this
place knows the name of the feature. The job has an internal name.

`error.rs`: the text of `ModelError::Cancelled` becomes
`the update was cancelled before feature {before} was built; the pending edits are kept`.
The variant and its field stay. No test reads the old text.

A cancelled solve sends its `Start` event and no `End` event. This is the rule
of today for a solve that fails.

### D5. Documents (FR-009; S4)

- `progress.rs` (`UpdateControl`), `Model::update_with`, `PyModel::cancel`, and
  `cancel` in `loop_model_core.pyi`: the update stops at the next iteration.
- `specs/028-engine-python-object-cli/spec.md`: FR-011 and SC-011, with a note
  "Cascade from spec 037". Story 5 and story 6 have the same words.
- `ROADMAP.md`, section "Decisions": the cancel reaches the solvers through
  `Interpolator::solve_cancellable`.
- `specs/README.md`: a row for 037.
- `PyModel::update`, its `.pyi` text, and `update` in the browser binding: a
  progress function that raises at the start of the last solve now stops the
  update. Only a raise at the end of the last solve gives a complete update
  with a warning. The two warning texts change.

### D6. Measurements (SC-001, SC-002, SC-005; S4)

New example `loop_model_core/examples/cancel_wait.rs`: arguments are the
recipe, the threads, the elements, the method and the cancel times. It prints
the wait for each cancel and the time ratio of SC-005. Write the results to
`measurements.md`. The times are not a CI test: a shared CI computer would make
them fail by chance.

## Tests

No test asserts a time in ms. Write each test first, and see it fail.

| Test | File | Checks |
|---|---|---|
| `pcg_stops_at_the_iteration_of_the_cancel` | `cg.rs` `mod tests` | `apply` sets the flag in its third call. The result is `Cancelled`, and `apply` ran 3 times. |
| `a_flag_that_is_never_set_changes_no_bit` | `loop_interpolation_core/tests/cancel.rs` | Grid CG, grid multigrid, grid ADMM, PLI, PLI with bounds, P2, P2 with bounds: equal bits (SC-003). |
| `a_cancel_stops_a_solve_and_keeps_the_last_solution` | same | The same 7 cases, larger. A second thread sets the flag at half the measured time of a full solve. The result is `Cancelled`, `values()` is the last solution, and the next solve gives the bits of the full solve. |
| `a_flag_that_is_set_starts_no_solve` | same | The 7 cases give `Cancelled` and have no solution. |
| `the_default_method_reads_the_flag_first` | `loop_common_core` | A method with no own `solve_cancellable`. |
| `a_cancel_in_a_solve_stops_it_and_keeps_the_edits_and_the_snapshot` | `loop_model_core/tests/engine_progress.rs` | For FDI and PLI, and for a feature with 1 job and a fault with 3 jobs: a factory sets the flag when it makes the first method. The error names the feature, not the job. 1 method is made. No `End` event comes for that solve. Edits, stale list and values as before. A second update gives the values of a model with no cancel (SC-004). |
| `test_spec037_a_raise_in_progress_stops_the_last_solve` | `tests/native/test_engine_model.py` | A raise at the start of the last solve raises from `update` and keeps the edits. A raise at the end of the last solve gives a report with a warning. |
| `interrupt_signal_gives_exit_130` | `loop_model_cli/tests/cli.rs` | Existing test. Add: no `end` line comes for the feature that started. |

The factory sets the flag after the check of `begin_solve` and the check before the
job, so only the solver can see it. The test needs no second thread.

`loop_interpolation_core/tests/cancel.rs` is a new test binary. Run
`.github/scripts/rust_test_shards.py check` after it is added.

## Files

| Package | Files |
|---|---|
| `loop_common_core` | `src/error.rs`, `src/interpolator.rs` |
| `loop_interpolation_core` | `src/problem.rs`, `src/fdi_method.rs`, `src/cg.rs`, `src/sparse.rs`, `src/sparse/assembled.rs`, `src/sparse_admm.rs`, `src/mesh_method/method.rs`, `tests/cancel.rs` (new) |
| `loop_interpolation_core_py`, `loop_interpolation_core_wasm` | `src/lib.rs` (one arm each) |
| `loop_model_core` | `src/model/build.rs`, `src/api/engine/update.rs`, `src/error.rs`, `src/progress.rs`, `tests/engine_progress.rs`, `examples/cancel_wait.rs` (new), `Cargo.toml` (the example) |
| `loop_model_core_py` | `src/model.rs` and `python/loop_model_core/loop_model_core.pyi` (texts) |
| `loop_model_core_wasm` | `src/lib.rs` and `README.md` (texts) |
| `loop_model_cli` | `tests/cli.rs` |
| Python tests | `tests/native/test_engine_model.py` |
| Documents | `ROADMAP.md`, `specs/README.md`, `specs/028-engine-python-object-cli/spec.md`, `specs/037-mid-solve-cancel/measurements.md` (new) |

## Requirement coverage

| Item | Part of the plan |
|---|---|
| FR-001 | D2, D3 |
| FR-002 | D3 (`check_cancel` between the steps), D4 (before each job) |
| FR-003 | D4 (`cancelled_as`) |
| FR-004 | D4 (the update works on a copy), test in `engine_progress.rs` |
| FR-005 | D1 (`Cancelled`), D3 (`pcg` gives no partial result) |
| FR-006 | D2, D3, test `a_flag_that_is_never_set_changes_no_bit` |
| FR-007 | D1 (default method), D3 and D4 (public signatures stay) |
| FR-008 | No code. Test in `cli.rs` |
| FR-009 | D5 |
| SC-001, SC-002, SC-005 | D6 |
| SC-003 | `tests/cancel.rs` |
| SC-004 | `engine_progress.rs` |
| SC-006 | The full test run of S1, S2 and S3 |

Gap: SC-002 has limits only for the sizes that it names. With more elements, a
step before the first iteration takes longer (spec, "Risks").

## Handover

For the loop3d viewer:

- `UpdateControl { cancel: Some(&flag), .. }` does not change. The viewer sets
  the flag from its own thread and waits for `ModelError::Cancelled`.
- The viewer sets the flag to false before each update (pull request 46).
- The wait is less than one frame at 60 Hz for a grid.
