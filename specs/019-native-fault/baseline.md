# Baseline: test results of the base (T001)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Conditions

- Commit: `36e5f12b2dba8fe27511ee6cd28ddaeb26bc9d9e`. No code was changed.
- Date: 2026-12-09.
- Spec 018 is in the base. `specs/018-native-unconformity` has
  `verification.md`, and its 20 tasks are done.
- Python 3.12 and ruff 0.16.0 from a new `.venv` of this worktree (made with
  `uv sync --extra native --extra tests --extra dev --extra export --extra inequalities`).
  The baseline of spec 018 used ruff 0.17.6. `uv.lock` was set back to the
  committed file after the sync.
- `pytest` and `pytest -m golden_slow` ran at the same time.

## Results

All commands are for the repository root. The comparison is with
`specs/018-native-unconformity/verification.md`.

| Command | Result | Spec 018 |
|---|---|---|
| `cargo test --workspace --release` | pass: 837 passed, 0 failed, 18 ignored | same |
| `python3 packages/loop_common_core/tools/check_layers.py` | pass: exit code 0 | same |
| `ruff check LoopStructural packages` | 50 errors | same (50) |
| `pytest` | 4 failed, 3876 passed, 20 skipped, 117 deselected (32 min) | 5 failed, 3865 passed, 23 skipped |
| `pytest -m golden_slow` | 30 failed, 57 passed, 2 skipped, 7 xfailed, 2 xpassed (1 h 11 min) | 31 failed, 56 passed, 4 skipped |

The number of skipped tests is lower than in spec 018. The cause is the
environment (more extras installed). It was not checked.

## Failed tests of `pytest` (4)

These are the 4 stable failures of the earlier baselines. The unstable test
`test_change_equals_fresh_build[unconformity_value]` (failed in spec 018) and
`test_fault_model_recipe_round_trip[f2_u2]` passed.

- `tests/native_build/test_problem_inputs.py::test_solve_field_is_unchanged`
- `tests/native_folds/test_build_folds.py::test_native_fold_build_passes_re_solve[ex_fold_3_p2_fold]`
- `tests/unit/modelling/test_frame_copy_and_lifecycle.py::test_fault_restoration_uses_current_frame[PLI]`
- `tests/unit/modelling/test_native_fault_frame.py::test_the_native_fault_frame_is_the_cg_fault_frame`

## Failed tests of `pytest -m golden_slow` (30)

One run. Some golden values change from run to run.

`tests/integration/test_recipe_examples.py::test_example_round_trip[...]` (12):

- `basic_2_surface_modelling`
- `basic_4_multiple_groups`
- `basic_5_using_stratigraphic_column`
- `basic_6_unconformities_and_faults`
- `basic_7_fault_parameters_a` (unstable)
- `basic_7_fault_parameters_b` (unstable)
- `fold_3_p2_fold`
- `advanced_1_map_processor`
- `advanced_1_map_foliation` (unstable)
- `advanced_3_local_weights_a`
- `advanced_3_local_weights_b` (unstable)
- `advanced_3_local_weights_c`

`tests/model_golden/test_example_cases.py::test_example_case_matches_reference[...]` (6):

- `ex_basic_6_unconformities_and_faults`
- `ex_basic_7_fault_parameters_a`
- `ex_basic_7_fault_parameters_b`
- `ex_basic_7_fault_parameters_c`
- `ex_basic_7_fault_parameters_d`
- `ex_fold_1_folded_foliation`

`tests/native_folds/test_examples_011.py::test_example_has_no_python_build[...]` (9):

- `ex_basic_4_multiple_groups`
- `ex_basic_5_using_stratigraphic_column`
- `ex_basic_6_unconformities_and_faults`
- `ex_basic_7_fault_parameters_a`
- `ex_basic_7_fault_parameters_b`
- `ex_basic_7_fault_parameters_c`
- `ex_basic_7_fault_parameters_d`
- `ex_fault_2_fault_network`
- `ex_fold_1_folded_foliation`

Stage tests (3):

- `tests/native_build/test_golden_010.py::test_stage_010_re_solve`
- `tests/native_folds/test_golden_011.py::test_stage_011_re_solve`
- `tests/native_folds/test_golden_011.py::test_stage_011_same_field`

## Comparison with spec 018

- `golden_slow`: `test_example_round_trip[fold_2_refolded_folds]` and
  `test_example_round_trip[basic_7_fault_parameters_c]` passed in this run. They
  failed in the 018 baseline. `basic_7_fault_parameters_b` and
  `advanced_3_local_weights_b` failed in this run. They are on the list of
  unstable tests. All other names are equal to the 018 baseline.
