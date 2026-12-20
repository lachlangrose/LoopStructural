# Baseline: test results of the base (T001)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Conditions

- Commit: `041f0e8d727de4ee7f8935a6f7ab2a3b8c89e2ee`. No code was changed.
- Date: 2026-12-14.
- Spec 019 is in the base. `specs/019-native-fault/verification.md` is the
  comparison.
- Python 3.12 and ruff 0.16.0 from a `.venv` of this worktree (made with
  `uv sync --extra native --extra tests --extra dev --extra export --extra inequalities`).
  `uv.lock` was set back to the committed file.
- `pytest` and `pytest -m golden_slow` ran at the same time as the cargo
  tests. The cargo tests of `update_fault` took 340 to 416 s because of this
  load.

## Results

The comparison is with `specs/019-native-fault/verification.md`.

| Command | Result | Spec 019 |
|---|---|---|
| `cargo test --release --no-fail-fast` in `packages/loop_model_core` | 825 passed, 1 failed (known, OP8), 6 ignored (38 result lines) | not recorded for this package alone |
| `cargo test --release --features parallel --no-fail-fast` in `packages/loop_model_core` | 825 passed, 1 failed (known, OP8), 6 ignored (38 result lines) | not recorded for this package alone |
| `python3 packages/loop_common_core/tools/check_layers.py` | pass: exit code 0 | pass |
| `ruff check LoopStructural packages` | 50 errors | same (50) |
| `pytest` | 32 failed, 3768 passed, 127 skipped, 117 deselected (18 min) | 6 failed, 3937 passed, 20 skipped, 117 deselected |
| `pytest -m golden_slow` | 8 failed, 57 passed, 24 skipped, 7 xfailed, 2 xpassed (44 min) | 30 failed, 57 passed, 2 skipped, 7 xfailed, 2 xpassed |

## Failed Rust test

The only failed Rust test, in both runs, is
`gold_uncut_advanced_1_gives_the_reference_unit_ids` in
`packages/loop_model_core/tests/update_fault.rs` (line 1355). The message is
`390 of 464829 ids are different`. This is the known open decision OP8 of spec
019 (`specs/019-native-fault/verification.md`, "Open decisions"). It is a
failure of the base, not a stop condition for spec 021. The 47 other tests of
`update_fault` pass, with the 5 `gold_cut_` and the `gold_uncut_` cases of the
fault examples.

## Failed tests of `pytest` (32)

Outputs: `pytest_base.txt` and `pytest_golden_base.txt` in the scratchpad of the
orchestrator (not in the repository).

2 of the 4 stable failures of the earlier baselines failed here:

- `tests/native_build/test_problem_inputs.py::test_solve_field_is_unchanged`
- `tests/unit/modelling/test_native_fault_frame.py::test_the_native_fault_frame_is_the_cg_fault_frame`

The other 2 stable names passed:
`test_fault_restoration_uses_current_frame[PLI]` and
`test_native_fold_build_passes_re_solve[ex_fold_3_p2_fold]`.

30 failures are not in the spec 019 list (all in `tests/`):

`tests/fault_evaluation/test_native_faults.py` (6):

- `test_native_off_by_variable`
- `test_native_restore_matches_python[cutting_faults]`
- `test_native_restore_matches_python[f1_u0]`
- `test_native_restore_matches_python[f4_u0]`
- `test_native_restore_matches_python[f4_u3]`
- `test_native_used_by_default`

`tests/fault_evaluation/test_native_field.py` (11):

- `test_gradient_on_fault_is_nan_and_warns_once`
- `test_native_capture_matches_python[cutting_faults]`
- `test_native_capture_matches_python[f1_u0]`
- `test_native_capture_matches_python[f4_u0]`
- `test_native_capture_matches_python[f4_u3]`
- `test_native_capture_matches_python[faulted_fold]`
- `test_native_capture_matches_python[onlap_domain]`
- `test_native_capture_matches_python[plugin]`
- `test_native_capture_matches_python[stopped_fault]`
- `test_native_feature_value_exists`
- `test_unconformity_region_uses_native_path`

`tests/fault_evaluation/test_native_safety.py` (9):

- `test_bad_spec_raises_and_state_is_kept`
- `test_changed_displacement_is_used`
- `test_empty_points`
- `test_gil_is_released_during_restore`
- `test_nan_coordinate`
- `test_native_path_is_used`
- `test_one_thread_equals_all_threads`
- `test_second_call_reads_no_file_and_keeps_chain`
- `test_two_threads_equal_single_thread`

`tests/native/test_instruction_fixtures.py` (3):

- `test_the_anisotropy_file_has_the_2_directions`
- `test_the_profile_file_has_the_python_profile`
- `test_there_is_one_fields_file_for_each_faulted_case`

`tests/unit/modelling/test_diagnostics_frames.py` (1):

- `test_native_built_faulted_feature_has_no_assembled_residuals`

Cause (checked by the orchestrator): spec 020 removed the `NativeModel`
binding of `loop_model_core` (see `specs/019-native-fault/verification.md`,
"The Python load test T036 and the `NativeModel` binding are removed"). The
installed extension was rebuilt from the base source with
`uv pip install --reinstall --no-deps --no-cache` for the 3 binding packages:
`loop_model_core` still has no `NativeModel` and no `NATIVE_MODEL_VERSION`. Thus
`native_model_enabled` is false, `_native_model.feature_value` and
`restore_points` return `None`, and the Python tests that need the native model
fail or skip. This is the state of the base, not a stale extension. Spec 020 did
not run `pytest` (`specs/020-*/verification.md`), so these failures did not show
before. The numbers of this file are the base for SC-011.

## Failed tests of `pytest -m golden_slow` (8)

One run, at the base (no `NativeModel` binding, see above). The
failures have `nan` or `inf` misfits and a `model_id_agreement` above 0.005.

`tests/model_golden/test_example_cases.py::test_example_case_matches_reference[...]` (7):

- `ex_basic_6_unconformities_and_faults`
- `ex_basic_7_fault_parameters_a`
- `ex_basic_7_fault_parameters_b`
- `ex_basic_7_fault_parameters_c`
- `ex_basic_7_fault_parameters_d`
- `ex_fold_1_folded_foliation`
- `ex_fold_3_p2_fold`

`tests/integration/test_recipe_examples.py::test_example_round_trip[...]` (1):

- `fold_3_p2_fold`

24 tests were skipped (22 more than spec 019). The output has no skip reasons.

## Fault golden tests of spec 019 (for SC-011)

The `golden_slow` fault tests of spec 019 are the fault cases of the 019
baseline. Result in this run (`fail` is a name in the failed list above;
`not failed` is a name that is not in the list. The output has one dot for each
test and no names, so passed and skipped are not separated).

| Test | Spec 019 | This run |
|---|---|---|
| `test_example_case_matches_reference[ex_basic_6_unconformities_and_faults]` | fail | fail |
| `test_example_case_matches_reference[ex_basic_7_fault_parameters_a]` | fail | fail |
| `test_example_case_matches_reference[ex_basic_7_fault_parameters_b]` | fail | fail |
| `test_example_case_matches_reference[ex_basic_7_fault_parameters_c]` | fail | fail |
| `test_example_case_matches_reference[ex_basic_7_fault_parameters_d]` | fail | fail |
| `test_example_round_trip[basic_6_unconformities_and_faults]` | fail | not failed |
| `test_example_round_trip[basic_7_fault_parameters_a]` | fail (unstable) | not failed |
| `test_example_round_trip[basic_7_fault_parameters_b]` | pass (unstable) | not failed |
| `test_example_round_trip[basic_7_fault_parameters_c]` | fail (unstable) | not failed |
| `test_has_no_python_build[ex_basic_6_unconformities_and_faults]`, `[ex_basic_7_fault_parameters_a]` to `[_d]`, `[ex_fault_2_fault_network]` (`tests/native_folds/test_examples_011.py::test_example_has_no_python_build`) | fail | not failed |
| `tests/native_build/test_golden_010.py::test_stage_010_re_solve`, `tests/native_folds/test_golden_011.py::test_stage_011_re_solve` and `::test_stage_011_same_field` | fail | not failed |

Rust (spec 019 "Golden results"): in this run `gold_uncut_advanced_1_gives_the_reference_unit_ids`
fails (390 of 464829, OP8), as in spec 019. The other `gold_uncut_` and
`gold_cut_` tests pass. This run printed no point counts (no `--nocapture`).

## Comparison with spec 019

- Rust: same failure as spec 019 (OP8). No new Rust failure.
- Layer check and ruff: equal (pass, 50 errors).
- `pytest`: 32 failed against 6 (4 stable + 2 flaky `round_trip`). 30 names
  are new. 2 of the 4 stable names failed here; the other 2 passed. The
  `test_fault_model_recipe_round_trip` flakes of spec 019 passed.
- `pytest -m golden_slow`: 8 failed against 30. The 7 `test_example_cases`
  names and `fold_3_p2_fold` failed in the 018 and 019 baselines. The
  `test_example_cases` failures here have `nan` misfits. The 22 other 019
  failure names (round trips, `test_examples_011`, stage tests) did not fail
  here. 24 tests were skipped against 2.
- The two runs ran at the same time as each other and as the cargo tests.
- The extra failures and skips come from the removed `NativeModel` binding
  (spec 020). They are the base. The rule at the end is "no new failure".
