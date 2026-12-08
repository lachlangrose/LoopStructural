# Verification: native PLI and P2 methods (T037)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Conditions

- Commit: `36cb1101` for the Rust commands, ruff, the layer check and the
  tests of the layer check and the fixtures. The full `pytest` and golden
  runs used `910db6b8`. `36cb1101` changes the bounded solve (no Python
  caller) and `tests/native/test_check_layers.py`.
- Computer: Apple M2 Pro, macOS, rustc 1.99.0.
- Target `wasm32-unknown-unknown`: installed.
- Gate (maintainer): no new test failure and no new ruff error. Before this
  spec, the base had 17 pytest failures, 114 ruff errors, a failing layer
  check and 381 passing Rust tests.

## Commands

### In `packages/loop_interpolation_core`

| Command | Result |
|---|---|
| `cargo fmt --check` | pass |
| `cargo clippy --all-targets -- -D warnings` | pass |
| `cargo clippy --all-targets --features parallel -- -D warnings` | pass |
| `cargo test --release` | pass (part of the workspace run below) |
| `cargo test --release --features parallel` | pass (part of the workspace run below) |
| `cargo build --release --target wasm32-unknown-unknown` | pass |
| `cargo tree -p loop-interpolation-core -e normal` | pass: the only dependency is `loop-common-core`. 0 lines with `pyo3`, `numpy` or `wasm-bindgen`. With `--features parallel` for the wasm target, the tree adds only `rayon` and its dependencies. |

### In the repository root

| Command | Result |
|---|---|
| `cargo fmt --check` | pass |
| `cargo clippy --workspace --all-targets -- -D warnings` | pass |
| `cargo clippy --workspace --all-targets --features parallel -- -D warnings` | pass |
| `cargo clippy -p loop-interpolation-core-wasm --target wasm32-unknown-unknown -- -D warnings` | pass |
| `cargo test --workspace --release` | pass: 496 passed, 0 failed, 14 ignored (base: 381 passed, 13 ignored) |
| `cargo test --workspace --release --features parallel` | pass: 496 passed, 0 failed, 14 ignored |
| `python packages/loop_common_core/tools/check_layers.py` | pass: exit code 0. The base failed this check. `ROW_EXCEPTIONS` is now empty. |
| `ruff check LoopStructural packages` | pass for the gate (114 errors, as base). The command exits with code 1. |
| `pytest` | pass for the gate: 3775 passed, 10 failed, 23 skipped. 9 failures are in the base list. The 1 new failure (`test_row_exception_files_may_use_problem`) was an old rule of the layer check; the test now asserts the new rule and passes |
| Golden suite of spec 008 | pass for the gate. `pytest -m golden_slow`: 55 passed, 32 failed, 4 skipped. All 32 also fail on the base commit `a84968ac` (30 in one run; `test_example_round_trip[basic_7_fault_parameters_b]` and `_c` fail on the base in 6 and 4 of 6 repeat runs). Several of these values change from run to run, so an equal failure is not proof of an equal field |

Notes on ruff:

- The count is equal to the base count. The two error lists were not compared
  line by line.
- The changed Python files outside `check_layers.py` have 0 ruff errors.
- `packages/loop_common_core/tools/check_layers.py` has ruff errors, and
  `black --check` would change it. The base file also fails `black --check`.
  This spec changed one line of it.

The one new ignored Rust test is `pli_speed_on_claudius` (a timed run).

### Not run

- Format command of the project (`black .`): not part of T037.
- Jobs of `native.yml` that T037 does not name: the WebAssembly package build
  (`build_wasm.sh`), its size check, the browser tests, the example with no
  Python, the wheel builds on 3 systems and the reference problems.
- The SC-004 timed run: not repeated. The number below comes from
  `measurements.md`.

## Success criteria

Test paths are in `packages/loop_interpolation_core/tests/` unless a path is
given.

| SC | Test | Result | What the test does not check |
|---|---|---|---|
| SC-001 | `mesh_pli_parity.rs` (3 fixtures, nodes and 10 000 points) | pass | The tolerances are not the words of the spec. Values: 1e-8 x the range of the field values, not 1e-8 x the box size (the range is smaller than the longest box side, so the test is not weaker than that reading). Gradients: 1e-6 x the largest gradient norm of the fixture, not 1e-6 of the norm at each point. This is weaker where the gradient is small (in `box_delaunay_p1` the norms are 0.29 to 14.2). The fixtures have no interface data and no bounds. |
| SC-002 | `mesh_p2_parity.rs` (3 fixtures, both sample rules, also the second derivative) | pass | Same tolerance reading as SC-001, but per component. The sample rule has no effect on a solve with data only, so the 2 rules give the same run here. `mesh_fold.rs` is the test that shows an effect of the rule. |
| SC-003 | `mesh_fold.rs`: `fold_misfit_p1`, `fold_misfit_p2_centroid`, `fold_misfit_p2_gauss4` | pass. Native / Python misfit: P1 0.09370 / 0.09380; P2 centroid 0.08769 / 0.08861; P2 gauss4 0.02353 / 0.02353 | The fixture is not a refolded fold. It is the analytic cylindrical fold `an_fold` (plan OP12). The misfit points are the 10 000 evaluation points. |
| SC-004 | `mesh_speed.rs` (ignored; prints the time and does not assert the target) | **target missed**: 1.447 s with all threads, 0.718 x the Python P1 median of 2.016 s. Target: 0.504 s (0.25 x). With 1 thread: 5.090 s. See `measurements.md`. | The target. The test checks only that the solve converges, and no normal test run starts it. |
| SC-005 | none: `mesh_conditioning.rs` does not exist | **waiting for OP7** (T030 is blocked: the maintainer must supply the claudius TetGen files) | Not checked. |
| SC-006 | No test file. The wasm build and `cargo tree` commands above | pass | The `native.yml` WebAssembly package job was not run. |
| SC-007 | `packages/loop_model_core/tests/golden_pli.rs` (case `an_flat_layers`) | pass: unit ids agree on 10 000 of 10 000 points | The test makes the FDI job and the PLI job itself, because the `Engine` does not make jobs from a recipe. It runs only in Rust. The limit is 90 % agreement, so it finds only large errors. The case has no origin shift and no rotation. |
| SC-008 | `mesh_threads.rs` (1 and 4 threads; `box_delaunay` and `box_split_long`, P1 and P2; only with `parallel`) | pass | The fixtures have no bounds and no support constraints, so those paths are not compared between thread counts. |

## Functional requirements

All tests in this table pass, except where the result says other words.

| FR | Test | Result | What is not checked |
|---|---|---|---|
| FR-001 | `mesh_pli_parity.rs`, `mesh_constraints.rs`, `standard_factory.rs` | pass | - |
| FR-002 | `mesh_p2_parity.rs`, `mesh_fold.rs` (`fold_misfit_p2_*`), `standard_factory.rs` | pass | - |
| FR-003 | `mesh_constraints.rs` (gradient, normal, tangent, interface), parity tests, unit tests in `src/mesh_method/points.rs` | pass | No solve test of the interface constraint with P2. No Python reference for the interface constraint (plan OP3). |
| FR-004 | `mesh_fold.rs` (fixed values, gradient orthogonal, gradient norm, mesh frame, dropped vectors), unit tests in `src/mesh_method/support.rs` | pass | The orthogonality test (story 3, scenario 1) uses its own limit of 1e-2, not the SC-003 tolerance. |
| FR-005 | parity tests, `mesh_constraints.rs` (`regularisation_changes_the_pli_values`, `steepness_weight_changes_the_p2_values`), unit tests in `src/mesh_method/regularise.rs` | pass | No test changes the edge jump weight of P2. |
| FR-006 | `mesh_constraints.rs` (warm start, dropped counts, non-convergence) | pass | The warm start test uses only PLI. `report.residual` is an absolute norm here, and the FDI method gives a relative one. No test compares them. |
| FR-007 | parity tests, `mesh_constraints.rs` (`a_point_outside_the_mesh_has_no_value`), unit tests in `src/mesh_method/evaluate.rs` | pass | - |
| FR-008 | `mesh_constraints.rs` (capabilities, settings), unit test `check_kind_rejects_a_kind_that_is_not_listed` in `src/mesh_method/method.rs` | pass | The two methods support all constraint kinds of today. So story 1, scenario 4 is checked only on the helper function, not through `add_observation`. |
| FR-009 | No test of its own. `check_layers.py` and `cargo tree` | pass for these checks | No automatic check that the method code knows no mesh file format and no mesh generator. A search of the `use` lines of `src/mesh_method/` shows only the common crate, the standard library and modules of the solver crate. |
| FR-010 | wasm build command | pass | See SC-006. |
| FR-011 | No test. `measurements.md` and `scripts/native_mesh_baseline.py` | done: P1 median 2.016 s, P2 median 138.896 s, 3 runs each | The script was not committed at the stated commit. Another process used about one core during the run. |
| FR-012 | `mesh_constraints.rs` (`constant_norm_is_accepted_only_when_off`) | pass | - |
| FR-013 | `mesh_bounds.rs` (P1 and P2), `sparse_bounds.rs` | pass | Analytic tests only. No Python reference (plan OP3). |
| FR-014 | `mesh_fold.rs` (`directional_regularisation_lowers_the_jump_along_the_direction`, mesh frame) | pass | The test checks only that the jump is lower. |
| FR-015 | `mesh_threads.rs` | pass | See SC-008. No test checks that all threads do work. The times of SC-004 show a speed increase. |

`tests/native/test_mesh_fixtures.py` checks that the fixture files agree with a
new Python solve. Its result is part of the `pytest` line. It uses
`np.allclose` with the default `atol` of 1e-8, so it is weaker than the stated
`rtol` of 1e-12.

The open minor review findings are in `run-state.json` (`findings.open_minor`).

## Status of T037

- SC-004: target missed.
- SC-005: waiting for OP7.
- The "Done when" rule of T037 ("each result is pass") is not met for ruff
  (114 errors, as base; pass for the gate only).

## End review

- 1 major finding fixed in `36cb1101`: a bounded solve that stopped at
  `max_iter` gave `Infeasible`. It now gives the last iterate.
- Open: the stall test can give a false `Infeasible` for a feasible
  problem (about 100 chained pair bounds, or one much heavier row).

## After the merge of the new base (2026-12-08)

The branch now includes `feat/014-native-tetmesh` at `e810508d` (merge
`1cef56c2`). The results above are from before the merge, on the old base
`ab61c266`. The results in this section replace them.

The model keeps the Python element search and recipe faces. The mesh methods
accept them (`SupportSpec::TetraWith`). Review: 1 major finding (no test of
this connection), fixed in `558f47c7`, recheck passed.

| Check at `558f47c7`, compared with `e810508d` | Result |
|---|---|
| Rust tests, default and `parallel` | 509 passed, 0 failed, 14 ignored |
| fmt, clippy, wasm build, layer check | pass |
| ruff | 50 errors, as the base |
| `pytest` | 4 failed (the base has 5); no new failure |
| `pytest -m golden_slow` | 32 failed (the base has 31). The extra one, the `basic_7_fault_parameters_c` round trip, also fails now and then on the base |
| Mesh node values against the base | largest difference 2.8e-7 of the field range, equal iteration counts |

- The row tests of `tests/native_folds/test_fold_rows.py` that this spec
  removed pass on the new base (7 passed, 4 skipped).
- A bounded solve is sensitive to rounding: a change of the rows at rounding
  level moved one bounded solution by 3e-3.
- SC-004 was not measured again after the merge.

## CI (pull request 14)

- Only the golden workflow and one Python job run, because the pull request is
  not in the stack on `master`. The Rust and wheel jobs did not run.
- Golden shard 1: 11 passed, 1 failed (`fold_3_p2_fold` round trip). The base
  fails it in the same way on this computer.
- Golden shard 4: 39 passed, 2 failed. Pull request 12 has the same 2.
- The wheel failures of pull requests 11 and 12 come from solver sums whose
  order changes from run to run, and test points on a fault plane. The fix is
  not in this branch.
