# Tasks: Make the P2 mesh fault frame solves usable

**Input**: `specs/030-p2-frame-solve-speed/` (`spec.md`, `plan.md`)
**Prerequisites**: `plan.md` (required), `spec.md`, spec 029 built (branch `feat/029-pli-orthogonal-weight`, not merged)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Orchestrator notes

- Run this file with the spec-orchestrator skill. It has the rules for the
  worktree, the sub agents, the checks and the commits.
- Waves: 9. Tiers: [S] = simple model, [M] = standard model.
- Do not start a task with "Blocked by".
- Build branch: `feat/030-p2-frame-solve-speed`, made from the tip of
  `feat/029-pli-orthogonal-weight`. Worktree `/Users/lgrose/dev/LoopStructural-rs-030`.
  Rebase when 029 is merged.
- Build commands: use `.dev-tools/project.json`. In the package folder:
  `cargo check --all-targets`, `cargo test --release`, `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`. Run one cargo command at a time.
  From the repository root: `pytest`, `ruff check LoopStructural packages`,
  `black --check <files>`.
- Python: use the `.venv` of this worktree (T001 makes it with
  `uv sync --extra native --extra tests --extra dev --extra export --extra inequalities`).
  If `uv.lock` changes, undo it with `git checkout uv.lock`. After a change in a Rust
  crate that a binding uses, build the binding again
  (`uv run maturin develop --release -m packages/loop_interpolation_core_py/Cargo.toml`,
  and the same for `packages/loop_model_core_py`) before `pytest`.
- Long runs: one P2 frame case of `update_mesh_fault` takes 20 to 40 min before the fix;
  the whole file about 1 h 50 min. Run them in the background.
- The gate (FR-005): T009 writes the report and stops. T010, T011 and T012 are
  `Blocked by: OP3`. The maintainer answers in `plan.md` "Answers". A family that the
  maintainer does not choose becomes `[~]` with the reason.
- Do not use AMG or any multigrid preconditioner (spec FR-003, plan OP1).
- Tolerance rule: do not change `FRAME_TOLERANCE_P2` (3e-2) or `FRAME_TOLERANCE_PLI`
  (1e-2). The rule is "no new failure" against `baseline.md`.
- Hot files: `packages/loop_interpolation_core/src/sparse/assembled.rs` and
  `src/mesh_method/method.rs` (T005, T010) and `tests/native/study_p2_frame_solve.py`
  (T002, T007) are chains. `specs/030-p2-frame-solve-speed/verification.md` is a chain
  (T006, T008, T009, T013, T015).

## Phase 1: Setup

- [x] T001 [Setup] [M] Make the worktree environment and record the baseline.
  - Files: `specs/030-p2-frame-solve-speed/baseline.md`
  - Needs: none
  - Wave: 1
  - Done when: `baseline.md` lists the result of
    `cargo test --release --test update_mesh_fault` (in `packages/loop_model_core`)
    with exactly one failure:
    `s5_a_mesh_fault_with_trace_anisotropy_1_has_a_gradient_across_the_trace_p2`.
  - Context: Make the `.venv` with the uv command of the notes, and build the 2
    bindings. Run the test file in the background (about 1 h 50 min). Record the
    commit, the date, the machine, the pass and fail count, and the `c0/c1/c2`
    iteration lines that `check_frame` prints for the 4 P2 and 4 PLI cases. Also
    record the result of `pytest packages/loop_interpolation` (known failures only).
    If the result is not the spec 029 T014 result, stop and report.

## Phase 2: User story 1, find the cause (priority P1)

- [x] T002 [P] [US1] [M] Write the `measure` part of the study script (plan D1).
  - Files: `tests/native/study_p2_frame_solve.py`
  - Needs: T001
  - Wave: 2
  - Done when: `python tests/native/study_p2_frame_solve.py measure --case an_fault_throw --method PLI --out /tmp/s030`
    writes `measure__an_fault_throw__PLI.json`, and the self-check passes (Jacobi
    iterations of c0, c1, c2 within 5% of 7052, 2877, 1342); `ruff check tests/native/study_p2_frame_solve.py` passes.
  - Context: Plan D1 has the exact functions: `frame_systems`, `FrameSystem`,
    `Block`, `normal`, `family`, `row_norms`, `diagonal_spread`, `pcg`, `PcgResult`.
    Build a case with `make_mesh_fault_fixtures._build(case, method)` (same folder).
    Blocks: `interpolator.constraints[name]` with keys `matrix` (csc), `b`, `w`. Jacobi:
    `r / d`, `d = N.diagonal()`, `d <= 0` gives 1. Stop rule
    `|r| <= max(rtol*|rhs|, atol)`, `rtol = 1e-8`. Extreme eigenvalues from the CG
    coefficients with `scipy.linalg.eigvalsh_tridiagonal`. Python reference counts
    (spec 029 verification.md, scipy): PLI an_fault_throw 7052/2877/1342, P2
    78943/32313/6405. numpy docstrings and type hints (Ruff D, ANN; py39).

- [x] T003 [P] [US1] [M] Write SSOR and IC(0) preconditioners in Python with tests (plan D4, Python part).
  - Files: `packages/loop_interpolation/src/loop_interpolation/_preconditioner.py`, `packages/loop_interpolation/tests/unit/test_preconditioner.py`
  - Needs: T001
  - Wave: 2
  - Done when: `pytest packages/loop_interpolation/tests/unit/test_preconditioner.py`
    fails with stubs first, then passes.
  - Context: `ssor_operator(N: sparse.csr_matrix, omega: float) -> LinearOperator`:
    with `N = L + D + L^T`, apply = forward solve with `(D/omega + L)`, multiply by
    `D/omega`, backward solve with `(D/omega + L)^T`, multiply by `(2 - omega)/omega`.
    `ic0_operator(N: sparse.csr_matrix) -> LinearOperator`: incomplete Cholesky on the
    pattern of `N`; if a pivot is `<= 1e-12 * N_ii`, restart with `N + alpha*diag(N)`,
    alpha 1e-3, 1e-2, 1e-1; if all fail raise `ValueError("preconditioner")`. Tests:
    `test_ssor_matches_rust_hand_value` (N = [[4,1,0,0],[1,4,1,0],[0,1,4,1],[0,0,1,4]],
    omega 1, r = [1,2,3,4]; compute the expected value with dense numpy in the test
    and write it as a literal, so T010 can copy it), `test_ic0_tridiagonal_exact`
    (IC(0) of a tridiagonal SPD matrix equals its Cholesky factor),
    `test_ic0_shift_rule_gives_a_factor`. No new dependency.

## Phase 3: User story 2, a P2 frame in 2 min (priority P1), first part

- [x] T004 [P] [US2] [M] Test: the P2 frame iteration gate and the PLI guard in `check_frame` (FR-012, SC-001, SC-007).
  - Files: `packages/loop_model_core/tests/update_mesh_fault.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo test --release --test update_mesh_fault s4_frame_an_fault_throw_p2`
    (in `packages/loop_model_core`, background) fails on the sum check
    (sum 151725 > 10000), and `s4_frame_an_fault_throw_pli` passes.
  - Context: Add `const P2_FRAME_ITERATION_LIMIT: usize = 10_000;` with the comment
    "SC-001 of spec 030: sum of the 3 coordinates". Add
    `const PLI_FRAME_ITERATIONS_029: [(&str, usize); 4] = [("an_fault_throw", 12715), ("an_fault_tip", 12448), ("ex_fault_1_fault_only", 12250), ("ex_basic_7_fault_parameters_a", 12926)];`
    (spec 029 T014 sums). In `check_frame(case, method)` sum `iterations` of the 3
    jobs `fault__{c}`. For "P2" fail if `sum > P2_FRAME_ITERATION_LIMIT`. For "PLI"
    fail if `sum * 100 > 110 * <029 sum of the case>`. Print one line for each check,
    as the present lines. Keep the `10 * n_nodes` check and both tolerances.

- [x] T005 [P] [US2] [M] Solve P2 on the assembled normal matrix in Rust (plan D3, SC-002).
  - Files: `packages/loop_interpolation_core/src/mesh_method/method.rs`, `packages/loop_interpolation_core/src/sparse/assembled.rs`, `specs/030-p2-frame-solve-speed/measurements.md`
  - Needs: T001
  - Wave: 2
  - Done when: in `packages/loop_interpolation_core`,
    `cargo test --release assembled_and_implicit_p2_give_the_same_iterations` and
    `cargo test --release --test mesh_p2_parity --test mesh_fold` pass; `measurements.md`
    has the seconds of one iteration before and after.
  - Context: In `MeshMethod::solve` (`method.rs`, near `if self.mesh.order() == Order::P1`)
    call `problem.solve_assembled(&self.cfg.solver)` also for P2 when
    `problem.n_bounds() == 0`; keep `solve_bounded` with bounds. New unit test in
    `sparse/assembled.rs`: a small P2 problem, `solve` and `solve_assembled` give the
    same iterations and solutions within 1e-10. Iteration cost: run
    `packages/loop_model_core/examples/fault_frame_times.rs` for the golden recipe of
    `an_fault_throw` with `P2`, release, 1 thread, before and after; seconds divided by
    the iterations of the job report. No reference changes (same system).

- [x] T006 [US1] [M] Run `measure` for the 4 cases, PLI and P2 (FR-001).
  - Files: `specs/030-p2-frame-solve-speed/verification.md`, `specs/030-p2-frame-solve-speed/study/`
  - Needs: T002
  - Wave: 3
  - Done when: `study/` has 8 `measure__*.json` files, and `verification.md`
    "Measurements" has one table per method: row-norm spread per family, diagonal
    spread, `kappa`, iterations of each coordinate.
  - Context: Cases: `an_fault_throw`, `an_fault_tip`, `ex_fault_1_fault_only`,
    `ex_basic_7_fault_parameters_a`. Run with `--out specs/030-p2-frame-solve-speed/study`.
    P2 runs are slow in Python (up to about 145,000 iterations): run them in the
    background. A self-check failure stops the task.

- [x] T007 [US1] [M] Write the `variants` part of the study script (plan D2, FR-002, FR-003).
  - Files: `tests/native/study_p2_frame_solve.py`
  - Needs: T002, T003
  - Wave: 3
  - Done when: `python tests/native/study_p2_frame_solve.py variants --case an_fault_throw --only jacobi ssor_1.0 --out /tmp/s030`
    writes `variants__an_fault_throw.json` with both variants; `ruff check` passes.
  - Context: Variants (plan D2 table): `jacobi`, `ssor_1.0`, `ssor_1.5`, `ic0`,
    `ilu_bound` (`spilu(N, drop_tol=1e-4, fill_factor=10)`, study only), `equilibrate`
    (row weight `w_r * median_f / |a_r|`), `reg_x0.1`, `reg_x10`, `steep_x0.1`,
    `steep_x10`, `no_measure` (P2 measure factor 1). Import SSOR and IC(0) from
    `loop_interpolation._preconditioner`. Output per variant and coordinate:
    `iterations`, `converged`, `seconds`, `kappa`, `frame_change`
    (`max|x - x0| / (max x0 - min x0)` against the `jacobi` solution). No AMG, no
    multigrid. A variant that does not converge is a result.
    Answer A1 (plan "Answers") adds, in the same file: `--maxiter` (stop of each
    coordinate; T008 uses 20,000); a saved system cache (`--save-systems DIR` writes the
    built `FrameSystem`s of the case once, `--load-systems DIR` reads them, so that
    each variant runs in its own process with no new Python build); a direct
    reference: `frame_change` is against `x_ref`, the sparse direct solve of `N` of the
    base system (written once to the cache), and each result also has `ref_error`
    (`max|x - x_ref| / (max x_ref - min x_ref)`) and the residual it reached. A2:
    `ilu_bound` is removed. Second Done when: on PLI `an_fault_throw` c2,
    `--save-systems` then `variants --load-systems ... --only ic0 --maxiter 20000`
    writes the JSON with `ref_error`; `ruff check` passes.

- [x] T008 [US1] [M] Run the variants and record the cause (FR-002, FR-004, US3).
  - Files: `specs/030-p2-frame-solve-speed/verification.md`, `specs/030-p2-frame-solve-speed/study/`
  - Needs: T006, T007
  - Wave: 4
  - Done when: `study/` has 2 `variants__*.json` files (`an_fault_throw`,
    `ex_basic_7_fault_parameters_a`; answer A1); `verification.md` "Variants"
    has the iterations table and a section "Cause" that names the factor and the
    measurements that support it, and the dot of the trace anisotropy model with
    `no_measure`.
  - Context: Answer A1 (plan "Answers"): 2 cases, all variants except `jacobi` and
    `ilu_bound` (A2), `--maxiter 20000`, one process for each variant with
    `OPENBLAS_NUM_THREADS=1`, many in parallel, frame_change against the direct
    solve. Also run `jacobi` with no cap once for each case, only to record the
    `ref_error` of today's Jacobi solution. For the trace
    anisotropy dot at [500, 350, 450]: if the model of
    `check_trace_anisotropy_of_mesh_fault` (`update_mesh_fault.rs`) has no Python
    recipe, run that Rust test with the P2 measure factor 1 in a local change that is
    not committed, and record the dot. Say if the anisotropy failure has the same
    cause as the slow solve (plan OP5).

- [x] T009 [US2] [M] Write the gate report and stop for the maintainer (FR-005).
  - Files: `specs/030-p2-frame-solve-speed/verification.md`
  - Needs: T005, T008
  - Wave: 5
  - Done when: `verification.md` "Gate report" has, for each option, the measured
    iterations, the estimated seconds of a frame (iterations times the T005 cost of one
    iteration of that preconditioner), the effect on the solution (`frame_change`) and
    on parity; the task reports to the orchestrator that OP3, OP4 and OP5 wait for the
    maintainer.
  - Context: Options are the families of plan D4 (preconditioner) and D5 (system
    change), and combinations of the best of each. Name the two-level P1 correction as
    not tried (plan OP1). OP4 rule: if one iteration costs more than 1.5 times a Jacobi
    iteration, propose `limit = 120 s / seconds per iteration`, rounded down to 1,000.
    For a system change, ask the maintainer for the version effect (minor or major).
    Change no code.

## Phase 4: User story 2, the chosen fix

- [~] T010 [P] [US2] [M] Rust preconditioner for P2 solves (plan D4, Rust part).
  - Files: `packages/loop_interpolation_core/src/sparse.rs`, `packages/loop_interpolation_core/src/sparse/assembled.rs`, `packages/loop_interpolation_core/src/mesh_method/method.rs`
  - Needs: T003, T009
  - Wave: 6
  - Blocked by: OP3
  - Done when: in `packages/loop_interpolation_core`, the tests
    `ssor_omega_1_matches_symmetric_gauss_seidel`, `ic0_of_a_tridiagonal_matrix_is_exact`
    and `ic0_shift_rule_gives_a_factor` fail first, then pass; `cargo test --release`
    has no new failure.
  - Context: `pub(crate) enum PreconditionerKind { Jacobi, Ssor { omega: f64 }, Ic0 }`
    in `sparse.rs`. `SparseProblem` gets the field `preconditioner: PreconditionerKind`
    (default `Jacobi`) and `pub(crate) fn set_preconditioner(&mut self, kind: PreconditionerKind)`.
    `Settings` does not change. `struct SsorFactor`, `struct Ic0Factor` with
    `fn apply(&self, r: &[f64], out: &mut [f64])` in `assembled.rs`; `solve_assembled`
    picks the factor from `self.preconditioner`. `MeshMethod::solve` sets the chosen
    kind for `Order::P2` only. Algorithms and shift rule: as T003 (the SSOR hand value
    is the literal in `test_preconditioner.py`). Only the kinds that the maintainer
    chose ("Answers").

- [~] T011 [P] [US2] [M] Python P2 solve uses the chosen preconditioner (plan D4, FR-007).
  - Files: `packages/loop_interpolation/src/loop_interpolation/_solver_strategy.py`
  - Needs: T003, T009
  - Wave: 6
  - Blocked by: OP3
  - Done when: `pytest packages/loop_interpolation` has no new failure against
    `baseline.md`, and a P2 solve of `an_fault_throw` takes the iterations of the
    chosen variant in T008 (within 5%).
  - Context: In `solve_with_cg` (and `solve_with_cg_normal_equations` if a P2 path
    uses it), for a P2 interpolator pass `M=ssor_operator(N, omega)` or
    `M=ic0_operator(N)` to `scipy.sparse.linalg.cg`, `N = A.T @ A`. The column scaling
    stays (SSOR and IC(0) do not change under `S N S`). Other interpolators keep no `M`.

- [~] T012 [P] [US2] [M] P2 system change in both engines (plan D5, FR-006, FR-007).
  - Files: `packages/loop_interpolation/src/loop_interpolation/_p2interpolator.py`, `packages/loop_interpolation_core/src/mesh_method/rows.rs`, `packages/loop_interpolation_core/src/mesh_method/regularise.rs`
  - Needs: T009
  - Wave: 6
  - Blocked by: OP3
  - Done when: `cargo test --release --test mesh_measure_weights` (in
    `packages/loop_interpolation_core`) and the spec 029 Python row weight parity test
    pass with the new defaults.
  - Context: The change and the values come from "Answers" (a default weight:
    `MeshSettings::default` in `rows.rs`, `steepness_weight` 0.01 today; or row
    equilibration where the rows are made in `regularise.rs` and in `_p2interpolator.py`).
    Python and Rust must give the same row weights (`MeshMethod::row_weights`).

## Phase 5: User story 2 and 3, references and checks

- [~] T013 [US2] [M] Make the references again and pass the frame tests (FR-008 to FR-011, SC-003 to SC-006).
  - Files: `tests/native/data/`, `packages/loop_model_core/tests/data/mesh_faults/`, `fixtures/mesh/`, `packages/loop_interpolation/tests/golden/golden_files/`, `specs/030-p2-frame-solve-speed/verification.md`
  - Needs: T004, T010, T011, T012
  - Wave: 7
  - Done when: `cargo test --release --test update_mesh_fault` (background) passes
    with 0 failures (or only the trace anisotropy test, if the maintainer removed US3),
    and `verification.md` "Changed references" lists each changed file with old and new
    values.
  - Context: Steps of spec 029 plan D6: `python tests/native/make_mesh_fault_fixtures.py --force`
    for the 4 cases, PLI and P2; `python fixtures/make_mesh_fixtures.py`; the P2 goldens
    with `pytest packages/loop_interpolation/tests/golden/test_golden.py --update-golden -k P2`.
    Write each file in the list before you make it again. FDI files must not change
    (`git diff` empty). SC-003: for each case, the ratio (029 sum / new sum) of Python
    (`iterations::` keys of the `.npz`) and of Rust differ by 20% or less; write the
    table. If T010 to T012 are all `[~]`, only run the tests.

- [ ] T014 [Finish] [M] Time the 4 P2 frames (SC-002).
  - Files: `specs/030-p2-frame-solve-speed/measurements.md`
  - Needs: T009
  - Wave: 6
  - Done when: `measurements.md` has, for the 4 cases, the sum of the 3 coordinates
    before (spec 029 head, 7fd53bb6) and after (final code commit), with the miss of
    120 s, if any, and the value.
  - Context: `packages/loop_model_core/examples/fault_frame_times.rs RECIPE.yaml P2`,
    release, 1 thread, the build machine (plan.md A4; a record only, no fix is built). Run in the background, with no other build or test
    on the machine. If a run takes more than 60 s, run it 1 time and say so. Do not time
    Python. Record machine, commit and date.

- [ ] T015 [Finish] [M] Record the ROADMAP decision and run the final checks (FR-013, SC-004, SC-005).
  - Files: `ROADMAP.md`, `specs/030-p2-frame-solve-speed/verification.md`
  - Needs: T001, T002, T003, T004, T005, T006, T007, T008, T009, T014
  - Wave: 7
  - Done when: `ROADMAP.md` has the section "P2 solve speed (spec 030)" and a stage line;
    `update_mesh_fault`, `update_faulted_fault`, `update_abutting_fault` and `pytest`
    have no new failure against `baseline.md`; `verification.md` has the SC table.
  - Context: The decision section: the chosen fix, the date, the version effect from
    "Answers" (minor if only the preconditioner changed). Stage line in the style of the
    spec 029 line at the end of `ROADMAP.md`. SC table: SC-001 to SC-007, each with the
    value and pass or fail. Constitution: `ROADMAP.md` is the source of decisions.

## Wave table

| Wave | Tasks | Tier [S] | Tier [M] |
|---|---|---|---|
| 1 | T001 | 0 | 1 |
| 2 | T002, T003, T004, T005 | 0 | 4 |
| 3 | T006, T007 | 0 | 2 |
| 4 | T008 | 0 | 1 |
| 5 | T009 | 0 | 1 |
| 6 | T014 | 0 | 1 |
| 7 | T015 | 0 | 1 |

## Critical path

T001 -> T002 -> T006 -> T008 -> T009 -> T014 -> T015

T010 to T013 are removed by the gate decision (plan.md A4).

## Dependencies

- T001 (baseline) starts all work.
- Study chain: T002 -> T006 and T002 + T003 -> T007 -> T008 -> T009 (gate).
- T005 (assembled P2) runs at the same time as the study; the gate uses its cost per
  iteration.
- T004 (gate test) is written early and passes only after T013.
- After the gate: T010, T011, T012 (each blocked by OP3) -> T013 -> T014 -> T015.
