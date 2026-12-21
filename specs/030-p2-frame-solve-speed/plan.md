# Implementation plan: Make the P2 mesh fault frame solves usable

**Spec**: [spec.md](spec.md) | **Created**: 2026-12-17 | **Status**: Draft

Write in ASD-STE100 Simplified Technical English.

## Start condition

- Branch `feat/030-p2-frame-solve-speed` from `feat/029-pli-orthogonal-weight`
  (spec Dependencies). Rebase when 029 is merged.
- Worktree `/Users/lgrose/dev/LoopStructural-rs-030`.
- Before the first task, `cargo test --release --test update_mesh_fault` in
  `packages/loop_model_core` must have the result of spec 029 T014: one
  failure (`s5_..._trace_anisotropy_1_..._p2`). Record it in `baseline.md`.
  This run takes about 1 h 50 min. Run it in the background.

## Open points

- **OP1. Two-level (P1 coarse) correction.** A P2 system has a P1 system in
  it (the vertex nodes). A correction on that coarse space is the usual fix
  for P2 conditioning. The spec puts "AMG and other multigrid
  preconditioners" out of scope. Recommended: do not study it. Name it in
  the FR-005 report as an option that was not tried.
- **OP2. Python preconditioner parity.** FR-007 asks for the same
  preconditioner in both engines. SSOR is exact in both (D4). An incomplete
  Cholesky in Rust has no exact scipy match (`spilu` is ILUTP with a
  permutation). Recommended: the study uses `spilu` only as an upper bound
  of what an incomplete factor can give. A shipped incomplete factor needs
  the same algorithm in both engines (IC(0) in Python too, written in the
  module of D4).
- **OP3. The fix is chosen at the gate (FR-005).** Stages S4 to S6 have one
  design for each fix family (D3 to D5). The gate picks the families. The
  planner updates "Answers" and `tasks.md` gets the tasks of the chosen
  families only.
- **OP4. SC-001 limit after a stronger preconditioner (spec OP3).** If the
  chosen preconditioner makes one iteration cost more than 1.5 times a
  Jacobi iteration, set the limit from SC-002 at the gate:
  `limit = 120 s / (measured seconds of one iteration)`, rounded down to
  1,000. Record it in "Answers" and in `verification.md`.
- **OP5. The trace anisotropy failure (spec OP2).** If the study shows that
  its cause is not the cause of the slow solve, the gate decides if US3
  stays.

## Answers

Answers of the maintainer during the build (2026-12-18). The gate of S3 adds
the answers to OP3, OP4 and OP5.

- **A1. Scope of the variant runs (T008).** The full set (11 variants, 4
  cases, Python P2) takes 1.5 to 2 days on the build machine. The maintainer
  chose a shorter study:
  - Cases: `an_fault_throw` and `ex_basic_7_fault_parameters_a` (the worst
    case). The other 2 cases keep only their `measure` results (T006).
  - Each variant stops at 20,000 iterations for each coordinate (SC-001 is
    10,000 for the whole frame, so a variant that needs more fails the target).
    A capped run records `converged = false`, the iterations, the residual it
    reached and `kappa`.
  - The variant `jacobi` is not run again: the `measure` runs have the Jacobi
    counts of the 4 cases.
  - Each variant runs in its own process with 1 BLAS thread, many processes at
    the same time.
  - `frame_change` is measured against the solution of a sparse direct solve of
    `N`, not against the Jacobi solution. Reason: on `an_fault_throw` P2 the
    `ssor_1.0` solution differs from the Jacobi solution by 0.19, 0.61 and 0.70
    of the range (c0, c1, c2). With `kappa` about 1.6e9 and `rtol` 1e-8, the
    residual rule does not make the error small, so the Jacobi solution is not
    a reliable reference. The study also records the error of the Jacobi
    solution against the direct solution.
- **A3. Gate, first step (2026-12-18).** Before OP3 is decided, the maintainer
  asked for two more study variants. Reason: P2 works well when constraints are
  dense in all elements (the fold model, with fold constraints at quadrature
  points), and the fault frames have very few data rows. A global steepness x10
  also changes P2Fold, where P2 works.
  - `steep_adaptive`: a steepness weight for each element that is higher where
    there are few other constraints (from 1 times to at most 10 times the
    base weight), computed from the rows of the system, so that both engines
    can compute the same weight.
  - `steep_boundary`: steepness rows also on the boundary elements (today only
    on the inner elements).
  Both alone and with IC(0), on the 2 study cases. OP3 waits for these results.
- **A4. Gate decision (2026-12-21).** After the A3 results the maintainer
  chose to keep P2 as it is and to make it a non-default option:
  - OP3: no fix. The P2 system, its weights and its preconditioner do not
    change. T010 to T013 are removed. The assembled P2 normal matrix of T005
    stays: it changes no result and cuts the time of one iteration by 3.1x.
  - OP4: no iteration limit for P2. `check_frame` prints the P2 sum but does
    not fail on it. The PLI guard (SC-007) stays.
  - OP5: US3 (trace anisotropy) is not in this spec. The test stays
    `#[ignore]`.
  - P2 is already not a default (Python `GeologicalModel` uses FDI, folds use
    DFI, the Rust recipe path uses P2 only when a recipe asks for it). The
    user guide gets a note: P2 is opt-in and not for fields with sparse data.
  - Version effect: none. No result and no API changes.
  - SC-002 timing: on the build machine (i7-12700H), as a record only.
- **A2. `ilu_bound` (plan D2, OP2).** Not run. On PLI c2 it did not finish in
  1 h. It was a study-only upper bound and never a shipped option.

## Summary

The study runs in Python, on the same systems that Rust solves (row weight
parity of spec 029 SC-005). It measures the conditioning of each frame
system and the CG iterations of each variant (one factor at a time). Rust
then gets the chosen fix, and Python gets the same fix. A speed change that
does not change the system (assembled P2 normal matrix in Rust) is always
done: it cuts the time of one iteration and changes no result.

## Facts confirmed in the code

On `feat/029-pli-orthogonal-weight`, 2026-12-17:

- Rust P1 solves on an assembled normal matrix:
  `MeshMethod::solve` calls `problem.solve_assembled` for `Order::P1`
  (`mesh_method/method.rs:497`). P2 calls `problem.solve_bounded`, which with
  no bounds calls `SparseProblem::solve` on the implicit `NormalOperator`
  (`sparse_admm.rs:88`, `sparse.rs:42`). Each P2 iteration thus does
  `A^T (W^2 (A x))` over all rows.
- Both Rust paths use `conjugate_gradient_preconditioned` with
  `jacobi(diag, r, out)` (`sparse.rs:147`, `sparse/assembled.rs`).
- Python P2 assembles `A`, scales the columns
  (`apply_scaling_matrix = True`, `_discrete_interpolator.py:121, 968`) and
  calls `scipy.sparse.linalg.cg(A.T @ A, A.T @ b)` with no preconditioner
  (`_solver_strategy.py:284`). Column scaling and Jacobi give the same
  iterations in exact arithmetic.
- P2 regularisation rows (`mesh_method/regularise.rs:102`): the gradient
  jump at the face sample points (`shared element jump cp{i}`, weight
  `w * fs.weight_at(p) * area_factor(k)`) and 6 second derivative blocks
  `gradsteepness_{i}` on the inner elements only (weight
  `steepness_weight * volume_factor(e)`).
- The Python constraint blocks are in `interpolator.constraints[name]` with
  keys `matrix` (csc), `b` and `w` (`_discrete_interpolator.py:464`).
- `tests/native/make_mesh_fault_fixtures.py` builds the 4 cases in Python
  (`_build(case, method)`) and records each CG solve
  (`_record_solves`).
- `packages/loop_model_core/examples/fault_frame_times.rs` measures the
  frame build time for `FDI`, `PLI` or `P2`.
- Fault mesh jobs: `max_iter = 10 * nodes` for P2
  (`loop_model_core/src/instructions/settings.rs:153`).
- `check_frame` in `tests/update_mesh_fault.rs:357` reads
  `update.reports[place].iterations` for each job `fault__{c}`.

## Technical context

- Rust: `loop_interpolation_core` (solver, rows), `loop_model_core` (fault
  jobs, tests).
- Python: `packages/loop_interpolation` (P2 interpolator, solver strategy).
- Study tools: numpy, scipy (installed). No new dependency.
- Machine for SC-002: Apple M2 Pro (as spec 029 D8), release, 1 thread.

## Constitution check

| Rule | Result | Note |
|---|---|---|
| ROADMAP is the source of decisions | Pass | D7 writes the decision (FR-013) |
| Testable, reversible stages | Pass | S1 to S3 change no result; S4 to S6 each have a test and can be reverted alone |
| `GeologicalModel` API compatibility | Pass | No API change. P2 results can change (D5); D7 records the version effect |
| Specs under `specs/NNN-name/` | Pass | |
| Ruff (D, ANN), py39 | Pass | The study script and D4 Python code have numpy docstrings and type hints |

## Design decisions

### Stage order

| Stage | Content | Changes results |
|---|---|---|
| S1 | Study script, measurements (D1) | No |
| S2 | Variant runs (D2) | No |
| S3 | Gate: report to the maintainer (FR-005) | No |
| S4 | Assembled P2 normal matrix in Rust (D3) | No (same system) |
| S5 | Preconditioner in both engines, if chosen (D4) | Iterate path only |
| S6 | System change in both engines, if chosen (D5) | Yes |
| S7 | Iteration gate test, references, timing, ROADMAP (D6, D7) | References |

S4 does not wait for the gate: it changes no result.

### D1. Study script (FR-001, FR-004; S1)

New file `tests/native/study_p2_frame_solve.py`. It is a script, not a
test (`if __name__ == "__main__":`).

```
python tests/native/study_p2_frame_solve.py measure --case CASE --method {PLI,P2} --out DIR
python tests/native/study_p2_frame_solve.py variants --case CASE --out DIR [--only NAME ...]
```

`CASE` is one of `an_fault_throw`, `an_fault_tip`, `ex_fault_1_fault_only`,
`ex_basic_7_fault_parameters_a`.

Functions:

- `frame_systems(case: str, method: str) -> list[FrameSystem]`: call
  `make_mesh_fault_fixtures._build(case, method)`, then for each coordinate
  `c` of the fault frame read `interpolator.constraints` and the ridge
  factor. Return one `FrameSystem` per coordinate.
- `@dataclass FrameSystem`: `case: str`, `method: str`, `coordinate: int`,
  `blocks: dict[str, Block]`, `ridge: float`, `dof: int`.
- `@dataclass Block`: `matrix: sparse.csr_matrix`, `b: np.ndarray`,
  `w: np.ndarray` (one weight per row).
- `normal(system: FrameSystem, weights: dict[str, np.ndarray] | None = None)
  -> tuple[sparse.csr_matrix, np.ndarray]`: return
  `N = sum_k A_k^T W_k^2 A_k + ridge^2 I` and `rhs`. `weights` replaces the
  row weights of named blocks (D2).
- `family(name: str) -> str`: map a block name to one of `regularisation`
  (`shared element jump*`, `gradsteepness_*`, `edge jump*`), `value`,
  `gradient`, `orthogonal`, `norm`, `other`.
- `row_norms(system) -> dict[str, dict]`: for each family, the min, median,
  max and `max/min` of `|w_r a_r|` (rows with norm 0 left out), and the row
  count.
- `diagonal_spread(N) -> dict`: min, median, max and `max/min` of the
  diagonal (values > 0 only).
- `pcg(N, rhs, apply_m, rtol=1e-8, atol=0.0, maxiter=None) -> PcgResult`:
  preconditioned CG, about 30 lines, that also keeps the CG coefficients.
  `apply_m(r) -> z`. The stop rule is `|r| <= max(rtol * |rhs|, atol)`, the
  rule of `_solver_strategy._set_cg_tolerances`. `maxiter` default is
  `10 * dof`.
- `@dataclass PcgResult`: `x`, `iterations: int`, `converged: bool`,
  `seconds: float`, `lambda_min: float`, `lambda_max: float`,
  `kappa: float`.
  `lambda_min` and `lambda_max` are the extreme eigenvalues of the Lanczos
  tridiagonal matrix of the CG steps (`scipy.linalg.eigvalsh_tridiagonal`;
  the method of `_solver_strategy._smallest_ritz_value`). They estimate the
  spectrum of `M^-1 N`.
- `measure` writes `DIR/measure__{case}__{method}.json`: for each
  coordinate, `row_norms`, `diagonal_spread`, and the `PcgResult` of the
  Jacobi run (no `x`).

Jacobi preconditioner: `apply_m = lambda r: r / d` with `d = N.diagonal()`
and `d <= 0` replaced by 1 (the Rust `jacobi` rule).

Check (US1 scenario 1): the Jacobi iterations of each coordinate are within
5% of the spec 029 Python counts (verification.md, the table of the
Python solve). A larger difference stops the stage: the captured system is
not the solved system.

### D2. Variants (FR-002, FR-003; S2)

`variants` runs each variant on each coordinate of the P2 systems of the
case and writes `DIR/variants__{case}.json`:
`{variant: {coordinate: {iterations, converged, seconds, kappa,
frame_change}}}`. `frame_change` is `max|x - x_0| / (max x_0 - min x_0)`
against the Jacobi solution `x_0` (0 for a preconditioner variant within
the stop tolerance).

One factor at a time:

| Name | Change | Family |
|---|---|---|
| `jacobi` | baseline | preconditioner |
| `ssor_1.0`, `ssor_1.5` | SSOR, `omega` 1.0 and 1.5 (D4 algorithm) | preconditioner |
| `ic0` | IC(0) with the shift rule of D4 | preconditioner |
| `ilu_bound` | `spilu(N, drop_tol=1e-4, fill_factor=10)` (OP2: upper bound only) | preconditioner |
| `equilibrate` | each row weight `w_r * median_f / |a_r|`, `median_f` the median row norm `|a_r|` of its family | system |
| `reg_x0.1`, `reg_x10` | regularisation weight times 0.1 and 10 | system |
| `steep_x0.1`, `steep_x10` | `steepness_weight` times 0.1 and 10 | system |
| `no_measure` | P2 rows of spec 029 with the factor 1 (measure weight off) | system (study only) |

No AMG and no multigrid variant (FR-003, OP1). The variant `no_measure`
also runs the trace anisotropy test model (US3, OP5): the script gets the
model from the test fixture of `check_trace_anisotropy_of_mesh_fault`
and writes the dot at [500, 350, 450]. If that model has no Python recipe,
run the Rust test with the P2 measure factor 1 in a local change that is not
committed, and record the dot.

A variant with `converged = false` is a result, not an error.

### D3. Assembled P2 normal matrix in Rust (SC-002; S4)

- `mesh_method/method.rs`, `MeshMethod::solve`: for `Order::P2` with no
  bounds, call `problem.solve_assembled(&self.cfg.solver)` (as P1). With
  bounds keep `solve_bounded`.
- No other change. The system and the iterations are the same, so no
  reference changes.
- Test: `mesh_p2_parity` and `mesh_fold` pass with no change of limit.
  New unit test in `sparse/assembled.rs`:
  `assembled_and_implicit_p2_give_the_same_iterations` (a small P2 mesh of
  `regularise.rs` tests, both paths, iterations equal, solutions within
  1e-10).
- Record the seconds of one iteration before and after (from
  `fault_frame_times`, `an_fault_throw` P2, seconds / iterations).

### D4. Preconditioner in both engines (FR-007; S5; only if chosen)

The algorithm is fixed here so both engines are the same.

- **SSOR** on the assembled normal matrix `N = L + D + L^T`:
  `M = (D/ω + L) (D/ω)^-1 (D/ω + L)^T * ω / (2 - ω)`. Apply: forward
  solve with `(D/ω + L)`, scale by `D/ω`, backward solve with
  `(D/ω + L)^T`, times `(2 - ω)/ω`. `omega` from the gate.
- **IC(0)**: incomplete Cholesky of `N` on the pattern of `N`. If a pivot is
  not more than `1e-12 * D_ii`, restart with `N + α diag(N)`,
  `α = 1e-3, 1e-2, 1e-1` in turn. If all fail, error
  `CoreError::InvalidInput { constraint: "preconditioner", .. }`.

Rust:

- `sparse.rs`: new `pub(crate) enum PreconditionerKind { Jacobi, Ssor { omega: f64 }, Ic0 }`
  (name checked free). `SparseProblem` gets the field
  `preconditioner: PreconditionerKind` (default `Jacobi`) and
  `pub(crate) fn set_preconditioner(&mut self, kind: PreconditionerKind)`,
  as `ridge_factor`. `Settings` does not change: it is public, and a public
  field cannot have a crate-private type.
- `sparse/assembled.rs`: `struct SsorFactor` and `struct Ic0Factor` with
  `fn apply(&self, r: &[f64], out: &mut [f64])`. `solve_assembled` picks the
  factor from `self.preconditioner`.
- `mesh_method/method.rs`: `MeshMethod::solve` calls
  `problem.set_preconditioner(<chosen kind>)` for `Order::P2`.
  P1 keeps `Jacobi`. No new public setting name (principle VII): the
  maintainer did not ask for a choice.
- Tests in `sparse/assembled.rs`: `ssor_omega_1_matches_symmetric_gauss_seidel`
  (a 4 x 4 matrix, apply against a hand value), `ic0_of_a_tridiagonal_matrix_is_exact`,
  `ic0_shift_rule_gives_a_factor` (a matrix with a zero pivot).

Python:

- New module `packages/loop_interpolation/src/loop_interpolation/_preconditioner.py`:
  `ssor_operator(N: sparse.csr_matrix, omega: float) -> LinearOperator` and
  `ic0_operator(N: sparse.csr_matrix) -> LinearOperator`, the same
  algorithm and shift rule. The study script (D2) imports this module, so
  the study measures the shipped code.
- `_solver_strategy.py`, `solve_with_cg`: for a P2 interpolator, assemble
  `N = A.T @ A`, pass `M=<operator>` to `scipy.sparse.linalg.cg`. The column
  scaling stays: SSOR and IC(0) do not change under a symmetric diagonal
  scaling `S N S`, so the iterations are the Rust iterations.
- Test `packages/loop_interpolation/tests/unit/test_preconditioner.py`:
  `test_ssor_matches_rust_hand_value` (the same 4 x 4 matrix and value as
  the Rust test), `test_ic0_tridiagonal_exact`.

### D5. System change in both engines (FR-006, FR-007; S6; only if chosen)

A system change is a change of a default row weight of P2 (regularisation,
`steepness_weight`, or row equilibration). The values come from the gate.

- Python: the default in `_p2interpolator.py` (the weight or the row
  scaling at the place where the rows are added).
- Rust: the default in `mesh_method/rows.rs` (`MeshSettings::default`) or the
  row weights in `mesh_method/regularise.rs`.
- Row weight parity (spec 029 `MeshMethod::row_weights`) must hold:
  `mesh_measure_weights` and the Python test of spec 029 D5 pass.
- Then D6 makes the references again.

### D6. Gate test and references (FR-010, FR-012, SC-001, SC-003 to SC-007; S7)

- `tests/update_mesh_fault.rs`: new constant
  `const P2_FRAME_ITERATION_LIMIT: usize = 10_000;` (or the OP4 value), with
  a comment "SC-001 of spec 030: sum of the 3 coordinates". In
  `check_frame`, for `method == "P2"`, sum the 3 job iterations and assert
  `sum <= P2_FRAME_ITERATION_LIMIT`. For `method == "PLI"` assert the sum is
  at most 1.10 times the spec 029 sum of the case (SC-007; the 4 sums from
  spec 029 verification.md as a `const` table `PLI_FRAME_ITERATIONS_029`).
  The `10 * n_nodes` check stays (FR-010).
- If S5 or S6 ran: make the references again with the spec 029 D6 steps
  (`make_mesh_fault_fixtures.py --force` for the 4 cases, PLI and P2;
  `fixtures/make_mesh_fixtures.py`; the P2 goldens of
  `packages/loop_interpolation/tests/golden/` with `--update-golden`). Each
  changed file goes in `verification.md`, "Changed references", with the old
  and new values (SC-006).
- SC-003: the Python iteration counts come from the `iterations::` keys of
  the new `.npz` files. The ratio (029 sum / 030 sum) of Python and of Rust
  differ by 20% or less for each case.
- SC-005: `check_frame` keeps `FRAME_TOLERANCE_P2` and
  `FRAME_TOLERANCE_PLI`. FDI: the FDI tests of `update_mesh_fault` pass
  with no change of limit and no FDI reference changes (git diff of the FDI
  files is empty).
- SC-004: the whole file `update_mesh_fault` passes, P2 trace anisotropy
  included (FR-011). If US3 left the spec at the gate (OP5), the test stays
  `[!]` and `verification.md` says why.

### D7. Timing and ROADMAP (SC-002, FR-013; S7)

- Run `fault_frame_times` for the 4 golden recipes with `P2`, release, 1
  thread, median of 3 runs, no other build on the machine. Sum of the 3
  coordinates of each frame must be 120 s or less. Write
  `specs/030-p2-frame-solve-speed/measurements.md`: machine, commit, date,
  runs, median, result.
- `ROADMAP.md`: new section "P2 solve speed (spec 030)" under the decisions,
  with the chosen fix, the date, and the version effect (minor if only the
  iterate path changed; for a system change, the maintainer says minor or
  major at the gate). Add the stage line at the end.

## Components and files

**loop_interpolation_core** (Rust)

- `src/mesh_method/method.rs` (D3, D4)
- `src/sparse.rs` (D4)
- `src/sparse/assembled.rs` (D3, D4)
- `src/mesh_method/rows.rs`, `src/mesh_method/regularise.rs` (D5)

**loop_model_core** (Rust)

- `tests/update_mesh_fault.rs` (D6)

**loop_interpolation** (Python)

- `src/loop_interpolation/_preconditioner.py` (new, D4)
- `src/loop_interpolation/_solver_strategy.py` (D4)
- `src/loop_interpolation/_p2interpolator.py` (D5)
- `tests/unit/test_preconditioner.py` (new, D4)
- `tests/golden/golden_files/*P2*` (D6, regenerated only)

**Repository tests and tools**

- `tests/native/study_p2_frame_solve.py` (new, D1, D2)
- `tests/native/data/...`, `packages/loop_model_core/tests/data/mesh_faults/*`,
  `fixtures/mesh/*_p2.json` (D6, regenerated only)

**Documents**

- `specs/030-p2-frame-solve-speed/baseline.md`, `verification.md`,
  `measurements.md` (new)
- `ROADMAP.md` (D7)

## Test strategy

- S1, S2: the study script has a self-check (D1 check, 5% match). No unit
  test: it is a tool, and its output goes into `verification.md`.
- S4: the new unit test of D3, and the present mesh parity tests.
- S5: the unit tests of D4 in both engines, with the same hand value.
- S6: the row weight parity tests of spec 029.
- S7: `update_mesh_fault` (all), `update_faulted_fault`,
  `update_abutting_fault`, `pytest packages/loop_interpolation`,
  `tests/native/test_mesh_fault_fixtures.py`, `tests/native/test_mesh_fixtures.py`.
  The long runs go in the background.

## Requirement coverage

| Requirement | Plan part | Gap |
|---|---|---|
| FR-001 | D1 | none |
| FR-002 | D2 | none |
| FR-003 | D2 (no AMG), OP1 | none |
| FR-004 | D1, D2, S3 report in `verification.md` | none |
| FR-005 | S3 gate, OP3 | process step |
| FR-006 | D4 (all P2 methods default), D5 | none |
| FR-007 | D4 (same algorithm in `_preconditioner.py`), D5 | none |
| FR-008 | D6 (`FRAME_TOLERANCE_P2`) | none |
| FR-009 | D6 (PLI tolerance, FDI files unchanged) | none |
| FR-010 | D6 (`10 * n_nodes` stays) | none |
| FR-011 | D6, OP5 | depends on the gate |
| FR-012 | D6 (`P2_FRAME_ITERATION_LIMIT`) | none |
| FR-013 | D7 | none |
| SC-001 | D6, OP4 | none |
| SC-002 | D3, D7 | none |
| SC-003 | D6 | none |
| SC-004 | D6 | none |
| SC-005 | D6 | none |
| SC-006 | D6 | none |
| SC-007 | D6 (`PLI_FRAME_ITERATIONS_029`) | none |

## Handover

- `PreconditionerKind` and `SparseProblem::set_preconditioner` (Rust,
  crate-private) if S5 runs: later mesh specs (025 fold on P2) get the P2 default.
- `loop_interpolation._preconditioner.{ssor_operator, ic0_operator}` if S5
  runs.
- `tests/native/study_p2_frame_solve.py`: a tool to measure a mesh system;
  the P2 fold work of spec 025 can use it.
- The ROADMAP decision "P2 solve speed (spec 030)".
