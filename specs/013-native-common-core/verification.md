# Verification (spec 013, T046)

Commit checked: `d79c9f97` (branch `feat/013-native-common-core`). Machine: Apple M2 Pro, 10 CPUs.
This file lists every result, also the failures. T043 is NOT done (see "Open").

## Commands

| Command | Result |
|---|---|
| `cargo fmt --all --check` | pass |
| `cargo clippy --workspace --all-targets -- -D warnings` | pass (also with `--features parallel`) |
| `cargo test --workspace --release --no-fail-fast` | pass: 313 passed, 0 failed, 13 ignored |
| `python3 packages/loop_common_core/tools/check_layers.py` | pass (exit 0) |
| `cargo check` of common and model crates, `cargo clippy` of the wasm crate, target `wasm32-unknown-unknown` | pass |
| `cargo build --target wasm32-unknown-unknown --release -p loop-interpolation-core-wasm` | pass |
| Wasm test (FR-012: `build_wasm.sh`, then `npm ci` and Playwright) | NOT RUN locally. CI only. The `wasm-bindgen` CLI here is 0.2.129 and `Cargo.lock` has 0.2.130. `npm` and `node` are not installed. |
| `ruff check LoopStructural packages` | 35 errors. Same count and same file and rule tally as the base `ce827d32`. None is new. |
| `pytest tests` (full) | 4 failed, 3784 passed, 23 skipped. The 4 failures are known (below). |
| `pytest packages/loop_common/tests` | pass: 622 passed |
| `pytest packages/loop_interpolation/tests` | 1 failed (known), 698 passed, 34 skipped |
| `pytest packages/loop_link/tests` | pass: 869 passed, 63 skipped (run before the ruff fix) |
| `pytest packages/loopstructural_visualisation/tests` | pass: 19 passed, 1 skipped (run before the ruff fix) |
| `pytest packages/map2loop/tests` | 1 failed (known, PROJ database), 82 passed (run before the ruff fix) |
| QGIS-plugin compatibility job (SC-005) | NOT RUN locally. CI only. The workflow needs network and a plugin checkout. |

Notes:
- The full `pytest tests` count above was run before the last import-order fix. That fix touched 11 files (import order and comments only). After it, `tests/unit` plus `tests/native_model`, `packages/loop_interpolation/tests` and `packages/loop_common/tests` were run again: 2 failed, 3070 passed, 16 skipped; 1 failed, 698 passed; 622 passed. One of the 2 failures is `test_the_native_fault_frame_is_the_cg_fault_frame`. The name of the other was not captured. The full run before the fix had exactly the 4 known failures, and 2 of them are in `tests/unit`, so the other is most likely `test_fault_restoration_uses_current_frame[PLI]`. This is NOT confirmed.
- `loop_link`, `loopstructural_visualisation` and `map2loop` suites were not run again after the ruff and import-order fixes. The fixes did not touch those packages' tests.

## Known failures (exist at the branch base or have an environment cause)

- `tests/native_build/test_problem_inputs.py::test_solve_field_is_unchanged` (hash).
- `tests/native_folds/test_build_folds.py::test_native_fold_build_passes_re_solve[ex_fold_3_p2_fold]`.
- `tests/unit/modelling/test_frame_copy_and_lifecycle.py::test_fault_restoration_uses_current_frame[PLI]`.
- `tests/unit/modelling/test_native_fault_frame.py::test_the_native_fault_frame_is_the_cg_fault_frame`.
- `packages/loop_interpolation/tests/test_native_no_rows.py::test_import_does_not_import_core`.
- `packages/map2loop/tests/mapdata/test_minimum_fault_length.py::test_update_minimum_fault_length_from_faults` (PROJ database, EPSG:7850).
- Flaky: `tests/fault_evaluation/test_recipes.py::test_fault_model_recipe_round_trip[f0_u1]` failed once with a difference of 1.08e-5 against 1e-5 under CPU load. It passes alone and in the later full run.

## Success criteria

| SC | Result | Evidence |
|---|---|---|
| SC-001 | pass | `check_layers.py` rule 1 finds 0 shared names defined outside the common crate. Exit 0. |
| SC-002 | pass | `cargo tree -e normal` of the common, solver and model crates: no `pyo3`, `numpy` or `wasm-bindgen`. The model crate has 0 `loop-interpolation-core` in its default tree. |
| SC-003 | pass | `cargo run -p loop-model-core --release --example evaluate_recipe -- tests/native/data/example.recipe.yaml`: exit 0, max difference 8.9e-16, tier `same-field`. Also run with an empty environment. |
| SC-004 | pass | `measurements.md`: base 0.5264 s, after the split 0.5264 s, ratio 1.000, limit 1.05. |
| SC-005 | partial | Test suites: see the table. Golden suite runs inside `pytest tests`. The QGIS job is not run locally. |
| SC-006 | pass | `packages/loop_model_core/tests/test_interpolator.rs` builds with a test interpolator. |
| SC-007 | not checked here | Covered by `tests/test_api_compat.py` (55 passed) and the ROADMAP list. FR-008 retire of Python modules is not done (T043). |
| SC-008 | NOT RUN locally | CI job `wasm`. The wasm build step passes. |

## Open

- **T043 blocked.** Kept modules import all 11 modules of the retire list. Nothing was removed. FR-008 is not met by this spec. Pairs: `run-state.json`, key `t043_blockers`.
- Import cycle between `loop_interpolation` and `LoopStructural` (exists at the base). 11 files keep their import order with `# noqa: I001`.
- Other workflows that need a `loop_common_core` wheel step and were not edited: `tester.yml`, `packages.yml`, `documentation.yml`, `model-golden.yml`, `qgis-compat.yml`, `pypi.yml`, `conda.yml`.
- Gaps G1 to G5 of `plan.md` (unchanged):
  - **G1** (FR-005, FR-006): a Rust build from a recipe with no solved-field file needs a Rust data preparation. No spec plans it (OP5).
  - **G2** (FR-008): only the modules that the owner gates release are removed in this spec. The owner specs 010, 011 and 015 remove the others.
  - **G3** (FR-016): the mesh and fold row code of spec 011 stays in the model crate until spec 015 moves it (D6, D11).
  - **G4** (FR-021): the FDI method does not support `GradientNorm` (D7).
  - **G5** (SC-004): the 1.05 limit is checked once. Parallel threads change the run time.
