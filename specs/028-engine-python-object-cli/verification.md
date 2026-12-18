# Verification of spec 028 (engine Python object and command line)

| Item | Value |
| --- | --- |
| Branch | `feat/028-engine-python-object-cli` |
| Worktree | `/Users/lgrose/dev/LoopStructural-rs-028` |
| Final code commit | `19b62bf6` (the commit of this file follows it) |
| Base | `b6d966bc` merge of 026 and 027 with fixes; plan and tasks from `3fca2dbb` |
| Machine | Apple M2 Pro, 10 cores, 16 GiB, macOS 15.6.1; Python 3.13.2 (`.venv`) |
| Date | 2026-12-18 |
| Tasks | 21 of 21 `[x]`; no `[!]` task |

## Runs

Each number below names its run. Run R1 is the Rust run; runs P1 to P4 are the Python
runs after the end review fixes and the extension rebuild.

| Run | Commit | What |
| --- | --- | --- |
| R1 | `681eecee` for `loop_model_core`, `loop_interpolation_core`, `loop_io_core` | The code of these crates did not change after `53c1f84b`, so R1 stands for the final commit. |
| P1 | `ec26fc3d` (end review fixes), extension rebuilt with `maturin develop --release` | Command line crate, binding crate, full `pytest` with the package. |
| P2 | `5c1ea66e` | SC-009 wheel smoke test (new venv, numpy only). |
| P3 | `e7a72ed4` | SC-010 full `pytest` without the package. |
| P4 | `19b62bf6` | `test_instruction_fixtures.py` with the package, after the fix of the fixture test. |
| T | `8316f161` | T020 timing (one run), see `measurements.md`. |

The commits after `ec26fc3d` change only Python test files (`5c1ea66e` and `19b62bf6`: the
fixture test writes a new fault fields file only into a temporary folder; `e7a72ed4`: the
engine tests skip without the package).

## Commands and results

| Command | Run | Result |
| --- | --- | --- |
| `cargo test --release --no-fail-fast --lib --test <each tests/*.rs except update_mesh_fault>` in `packages/loop_model_core`, serial (63 targets) | R1 | 1396 passed, 1 failed, 16 ignored |
| the same with `--features parallel` | R1 | 1399 passed, 1 failed, 16 ignored |
| `cargo clippy --all-targets -- -D warnings` in `loop_model_core`, serial and `--features parallel` | R1 | exit 0, exit 0 |
| `cargo fmt --check` in `loop_model_core` | R1 | exit 0 |
| `cargo test --release` in `packages/loop_interpolation_core` (30 targets) | R1 | 306 passed, 0 failed, 14 ignored |
| `cargo test --release` in `packages/loop_io_core` | R1 | 22 passed, 0 failed |
| `cargo clippy` in `loop_interpolation_core` and `loop_io_core` | R1 | exit 0, exit 0 |
| `cargo test --release` in `packages/loop_model_cli` | P1 | 16 passed, 0 failed |
| `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` in `loop_model_cli` | P1 | exit 0, exit 0 |
| `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` in `loop_model_core_py` | P1 | exit 0, exit 0 |
| `maturin develop --release` in `loop_model_core_py` | P1 | exit 0 |
| `.venv/bin/python -m pytest` (full suite, with the package) | P1 | 3850 passed, 30 failed, 130 skipped, 117 deselected (24 min 39 s) |
| `pytest tests/unit/test_public_api_contract.py` | P1 | 2 passed |
| `pytest packages/loop_interpolation/tests` | P1 | 744 passed, 34 skipped (the base: 744 passed, 34 skipped) |
| `uvx ruff check LoopStructural packages` | P1 | 50 findings (the base: 50 findings) |
| `pytest tests/native/test_instruction_fixtures.py` (with the package) | P4 | 82 passed, 1 failed (`test_there_is_one_file_for_each_name`, from the base; the same as P1) |
| full `pytest` without the package (`.venv-nocore`, `--continue-on-collection-errors`) | P3 | 3701 passed, 3 failed, 124 skipped, 117 deselected, 2 collection errors (17 min 11 s). The 3 failures are also in the P1 list. The 2 errors are `tests/native_model/test_settings.py` and `test_region_validation.py` (from the base). `.venv-nocore` was removed. |
| SC-009: `maturin build --release`, new venv with numpy only, install the wheel, run the smoke script of `.github/workflows/model-core-wheels.yml` | P2 | wheel `loop_model_core-0.1.0-cp39-abi3-macosx_11_0_arm64.whl`; "fault kernel restore ok", "model update and evaluate ok", "loop-model command ok"; exit 0 |
| `LOOP_TIMING=1 pytest -s tests/native/test_engine_timing.py` | T | 2 passed; SC-004 pass (see below) |
| `pytest tests/native/test_vtk_export.py -rs` (027 VTK reader) | before wave 5 | 3 passed, 0 skipped |

## Failed and skipped items

- Rust: the only failure is `update_fault gold_uncut_advanced_1_gives_the_reference_unit_ids`,
  serial and parallel. It is the base failure of `baseline.md`. Spec 028 does not change
  `update_fault`. `update_mesh_fault` (about 2 h) was not run, as in the base.
- Python, with the package (P1): 30 failures. Spec 028 changes no file under
  `LoopStructural/`, `tests/fault_evaluation/`, `tests/native_build/`, `tests/unit/`,
  `packages/loop_common*`, `packages/loop_interpolation*`, and no code path of these
  tests. So the failures come from the base. `baseline.md` has no full `pytest` run of
  the base (it ran only the `loop_interpolation` suite), so this is a check of the code
  history and not a second run of the base:
  - 26 tests in `tests/fault_evaluation/test_native_faults.py` (6),
    `test_native_field.py` (11) and `test_native_safety.py` (9): the LoopStructural
    native fault path needs `loop_model_core.NativeModel`, which `aa363bb9` removed on
    2026-12-09, before the base. The helpers then return `None`.
  - `tests/native/test_instruction_fixtures.py::test_there_is_one_file_for_each_name`:
    the test expects 6 cases; spec 026 (`6cef8d8e`, before the base) added the 7th.
  - `tests/native_build/test_problem_inputs.py::test_solve_field_is_unchanged`: a solver
    hash of `loop_interpolation`.
  - `tests/unit/modelling/test_diagnostics_frames.py::test_native_built_faulted_feature_has_no_assembled_residuals`
    and `tests/unit/modelling/test_native_fault_frame.py::test_the_native_fault_frame_is_the_cg_fault_frame`
    (9.37e-4 against the bound 6.25e-4): native interpolation paths that spec 028 does not change.
- The full `pytest` run needs `dill` (the `tests` extra). The first P1 attempt stopped at
  collection because `.venv` did not have it; it was installed with
  `uv pip install dill`. This is an environment change, not a code change.
- Two older files, `tests/native_model/test_settings.py` and
  `tests/native_model/test_region_validation.py` (last change `aa363bb9`, before the
  base), import `loop_model_core` at module level, so they give collection errors
  without the package. Spec 028's own engine tests skip without it (`e7a72ed4`).

## Requirement coverage

| Item | Evidence | Result |
| --- | --- | --- |
| FR-001 | `test_sc017_exports`; the binding class `Model` holds only the engine | pass (P1) |
| FR-002 | `test_story1_all_ways_to_make_a_model_agree`, `test_sc003_a_version_2_recipe_names_the_conversion` | pass (P1) |
| FR-003 | `test_sc001_*`, `test_sc006_*` (update report); `tests/edit_json.rs` report JSON tests | pass (P1, R1) |
| FR-004 | `test_sc001_object_equals_rust_bit_for_bit` (3 cases, 1 thread), `test_story1_points_edge_cases` | pass (P1) |
| FR-005 | `test_engine_edits.py` (12 kinds, dict and pandas rows), `tests/edit_json.rs` (23) | pass (P1, R1) |
| FR-006 | `test_sc013_read_access_changes_nothing` | pass (P1) |
| FR-007 | `test_sc006_save_and_load_give_no_solve`, `test_sc007_cli_fields_agree_with_the_object` | pass (P1) |
| FR-008 | `test_story4_surfaces_and_block_model_equal_the_rust_files` (values against the VTK files of the binary), `test_story4_surfaces_and_block_model` | pass (P1) |
| FR-009 | `test_engine_errors.py` (`test_sc003_*`, `test_fr009_*`) | pass (P1) |
| FR-010 | `test_sc005_a_second_thread_runs_during_an_update`, `test_story6_progress_returns_at_once_during_an_update` | pass (P1) |
| FR-011 | `tests/engine_progress.rs` (4), `test_sc011_cancel_keeps_the_edits`, the exit 130 tests of `cli.rs` and `test_interrupt_of_the_python_command_gives_130` | pass (R1, P1) |
| FR-012 | `test_sc012_*` (4) | pass (P1) |
| FR-013 | `cli.rs` build, evaluate, convert and help tests | pass (P1) |
| FR-014 | `cli.rs`: exit 0 `build_writes_the_output_set_and_exit_0`; exit 1 `blocked_features_give_exit_1_and_the_output_set`; exit 2 `bad_recipe_gives_exit_2_one_line_and_no_output`, `an_output_folder_without_force_is_not_changed`, `convert_does_not_replace_an_existing_data_file`; exit 130 `cancel_gives_exit_130_and_leaves_the_folder_as_it_was`, `a_cancel_flag_set_before_the_update_gives_exit_130`, `a_poll_that_fires_after_the_update_gives_exit_130_and_no_output`, `interrupt_signal_gives_exit_130` | pass (P1) |
| FR-015 | `json_summary_parses_and_has_the_keys`; the exit 1 test checks `blocked` and `not_built_events` | pass (P1) |
| FR-016 | `the_binary_does_not_link_python`, `test_the_wheel_puts_loop_model_on_the_path`; `.github/workflows/model-cli-release.yml` and the dispatch step in `release-please.yml` | local pass; the 5 platforms need CI |
| FR-017 | SC-009 wheel smoke test | pass (P2) on macOS arm64; the other platforms need CI |
| FR-018 | `test_sc017_exports` (`ENGINE_VERSION`, `RECIPE_VERSION`, no `NativeModel`) | pass (P1) |
| FR-019 | the new class `loop_model_core.Model`; `GeologicalModel` unchanged; `ROADMAP.md` (plan D11) | pass (P1) |
| FR-020 | no Python module removed; public API test | pass (P1) |
| FR-021 | `test_sc005_*`, `test_story6_*`; a call from inside the progress function raises `RuntimeError` (wave 6 fix) | pass (P1) |
| FR-022 | SC-001, SC-007 and SC-014 tests | pass (P1) |
| SC-001 | `test_sc001_object_equals_rust_bit_for_bit` (3 cases, 1 thread on both sides) | pass (P1) |
| SC-002 | `test_engine_edits.py`, 12 kinds | pass (P1) |
| SC-003 | `test_sc003_each_kind_raises_its_subclass` and the other `test_sc003_*` tests | pass (P1) |
| SC-004 | `measurements.md`: Rust 0.9236 s, Python 0.9324 s, bound 1.10 x rust + 5 ms = 1.0210 s, ratio 1.0095 | pass (T) |
| SC-005 | `test_sc005_a_second_thread_runs_during_an_update` | pass (P1) |
| SC-006 | `test_sc006_save_and_load_give_no_solve`, `saved_fields_next_to_the_recipe_give_no_solve` | pass (P1) |
| SC-007 | `test_sc007_cli_fields_agree_with_the_object` (Python command and binary, 1e-8), `build_runs_with_an_empty_environment`, `the_binary_does_not_link_python` | pass (P1) |
| SC-008 | the FR-014 tests | pass (P1) |
| SC-009 | wheel smoke test on macOS arm64 | pass (P2); 5 platforms need CI |
| SC-010 | public API test 2 passed (P1); full `pytest` with the package: 0 new failures (P1); without the package: 0 new failures (P3) | pass |
| SC-011 | `test_sc011_cancel_keeps_the_edits` (6 stale features, no start after the cancel), `cancel_before_the_second_solve_keeps_the_edits_and_the_snapshot` | pass (P1, R1) |
| SC-012 | `test_sc012_*` | pass (P1) |
| SC-013 | `test_sc013_read_access_changes_nothing` | pass (P1) |
| SC-014 | `test_sc014_evaluate_equals_the_object`, `evaluate_csv_and_npy_give_the_same_values` | pass (P1) |
| SC-015 | `json_summary_parses_and_has_the_keys`, the exit 1 test | pass (P1) |
| SC-016 | `model-cli-release.yml` (5 targets) and the release-please dispatch | needs CI; not run |
| SC-017 | `test_sc017_exports` | pass (P1) |
| SC-018 | `test_sc018_copy_and_pickle_give_a_type_error` | pass (P1) |

## Decisions and checks of the managing session

- OP1 to OP16: the recommended answers (plan "Answers").
- Exit 1 output set (decision A): the recipe and the data without the fields file, the
  warning "solved fields not written: ...", one "left out: ..." warning for each feature
  that `--surfaces` or `--block-model` leaves out. The save rule of the earlier spec does
  not change.
- A `data` value in `add_feature` or a history `insert` JSON is an error that says to use
  `rows`. The serde text of a missing `bounding_box` key stays.
- Merge check 1: `Region::FeatureSign` `contains` and `margin` use one function,
  `feature_sign_value`. Outside the support it uses the clamped source value (026 FR-007
  difference 2). New test
  `feature_sign_outside_the_support_uses_the_clamped_value_in_contains_and_margin`. In
  026's T024 case the point is outside the model box, so the surface grid cannot show it;
  the unit test checks `margin`, which the clip uses. See `merge-checks.md`.
- Merge check 2: `packages/loop_io_core` is a Rust crate only. 027's VTK reader test runs:
  3 passed, 0 skipped; `vtk` 9.7.2 is in `.venv` as a dependency of `pyvista`.
- Release trigger: `release-please.yml` dispatches `model-cli-release.yml` with the
  `loopstructural-native` tag (the component that sets the workspace version of the
  crates). `on: release` stays. Nothing was pushed or triggered. Follow-up: a change only
  in `packages/loop_model_cli` or `packages/loop_model_core` does not make a native
  release by itself (older than spec 028).
- Timing (T020): one run, no other build or test. The managing session reports zoom and
  Spotlight indexing at low load (each under about 20 % of one core).
- A test wrote `ex_fault_1_fault_only__faults.fields.npz` into
  `packages/loop_model_core/tests/data/instructions`: `test_instruction_fixture_is_current`
  builds the faulted cases, and the generator wrote a fields file for each case with no
  committed file. `5c1ea66e` and `19b62bf6`: the generator reads the committed file when it
  exists, and writes a new file only to `FIELDS_OUT`, which the test sets to a temporary
  folder. The file was deleted and not committed.
- T016: `Model.save` makes a missing folder (an earlier spec), so the save error test uses
  a path whose parent is a regular file.

## Reviews

Each of waves 2 to 9 had a wave review, and the spec had an end review (one reviewer,
`Focus: all`, read only in the spec worktree, because the managing session's rule is to
work only in this worktree). Findings: see `run-state.json`. All blocker and major
findings are fixed. Open minor items:

- `report_json`: the `excluded_rows` and `dropped` lists become JSON maps; a repeated
  name loses an entry.
- `--cells` without `--block-model` is ignored with no warning.
- `convert_file` gives its notes only on success; a fields-copy error hides them.

## Needs CI

SC-009 and FR-017 on the other 4 platforms, SC-016 and FR-016 (the release archives for 5
platforms), and `actionlint` on the workflows (not installed here; the YAML parses).
