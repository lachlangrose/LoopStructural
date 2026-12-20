# Baseline: test results of the base (T001)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Conditions

- Commit: `7cc786c9` (branch `feat/017-native-foliation-build`). No code was
  changed.
- Date: 2026-12-09.
- `git diff --stat 95108d51 HEAD` shows only 4 files in
  `specs/016-rust-recipe-model/`. Thus the code is the code of `95108d51`.
- `pytest` and `pytest -m golden_slow` did NOT run again for this task (a
  decision of the orchestrator). Their results come from task T026 of spec 016,
  which tested commit `95108d51` in the worktree `LoopStructural-rs-016`, on
  2026-12-08 and 2026-12-09.
- rustc 1.99.0, cargo 1.99.0. Python 3.12.13 and ruff 0.17.6 from `.venv` of
  this worktree.

## Results

All commands are for the repository root.

| Command | Result | Source of the number |
|---|---|---|
| `cargo test --workspace --release` | pass: 678 passed, 0 failed, 15 ignored | this task |
| `python3 packages/loop_common_core/tools/check_layers.py` | pass: exit code 0 | this task |
| `ruff check LoopStructural packages` | 50 errors (exit code 1) | this task |
| `pytest` | 6 failed, 3845 passed, 23 skipped, 117 deselected (1558 s) | 016 T026 |
| `pytest -m golden_slow` | 30 failed, 57 passed, 4 skipped, 3891 deselected, 7 xfailed, 2 xpassed (3972 s) | 016 T026 |

The first 3 results are equal to those of
`specs/016-rust-recipe-model/verification.md`.

The `pytest` commands of T026 ran as `python -m pytest` with the options
`-q -rfEs -p no:cacheprovider`. The names below come from its logs
`pytest.log` and `golden_slow.log`, in
`/Users/lgrose/.claude/jobs/75c174a7/tmp/t026/`. These logs are temporary
files. They are not in the repository.

## Failed tests of `pytest` (6)

Stable (4). They also failed in the base run of spec 016
(`specs/016-rust-recipe-model/baseline.md`), and there in 3 of 3 runs of only
these tests.

- `tests/native_build/test_problem_inputs.py::test_solve_field_is_unchanged`
- `tests/native_folds/test_build_folds.py::test_native_fold_build_passes_re_solve[ex_fold_3_p2_fold]`
- `tests/unit/modelling/test_frame_copy_and_lifecycle.py::test_fault_restoration_uses_current_frame[PLI]`
- `tests/unit/modelling/test_native_fault_frame.py::test_the_native_fault_frame_is_the_cg_fault_frame`

Unstable (2), also in the list below.

- `tests/fault_evaluation/test_recipes.py::test_fault_model_recipe_round_trip[f0_u2]`
- `tests/fault_evaluation/test_recipes.py::test_fault_model_recipe_round_trip[f2_u1]`

## Failed tests of `pytest -m golden_slow` (30)

One run. Some golden values change from run to run.

`tests/integration/test_recipe_examples.py::test_example_round_trip[...]` (12):

- `basic_2_surface_modelling`
- `basic_4_multiple_groups`
- `basic_5_using_stratigraphic_column`
- `basic_6_unconformities_and_faults`
- `basic_7_fault_parameters_a` (unstable)
- `basic_7_fault_parameters_b` (unstable)
- `basic_7_fault_parameters_c`
- `fold_2_refolded_folds`
- `fold_3_p2_fold`
- `advanced_1_map_processor`
- `advanced_3_local_weights_a`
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

## Unstable tests that spec 016 saw

A change of result for one of these names is not, alone, a new failure.

| Test | What spec 016 saw |
|---|---|
| `tests/fault_evaluation/test_recipes.py::test_fault_model_recipe_round_trip[f2_u1]` | Failed in the full run of the 016 base (difference 1.29e-5, limit 1e-5) and passed in 3 of 3 runs of that base. Failed in the T026 full run. |
| `tests/fault_evaluation/test_recipes.py::test_fault_model_recipe_round_trip[f0_u2]` | Failed in the T026 full run (difference 1.06e-5). Single runs: 1 of 3 and 4 of 20 on the 016 branch, 2 of 20 with the base extension. |
| `tests/integration/test_recipe_examples.py::test_example_round_trip[basic_7_fault_parameters_a]` | Not in the 016 base run. Failed in the T026 full run. Single runs: 3 of 3 on the 016 branch, 3 of 3 with the base extension. |
| `tests/integration/test_recipe_examples.py::test_example_round_trip[basic_7_fault_parameters_b]` | Not in the 016 base run. Failed in the T026 full run. Single runs: 3 of 3 on the 016 branch, 1 of 3 with the base extension. |
| `tests/integration/test_recipe_examples.py::test_example_round_trip[advanced_1_map_foliation]` | Failed in the 016 base run. Passed in the T026 full run. |
| `tests/integration/test_recipe_examples.py::test_example_round_trip[advanced_3_local_weights_b]` | Failed in the 016 base run. Passed in the T026 full run. |

`specs/013-native-common-core/verification.md` also records
`test_fault_model_recipe_round_trip[f0_u1]` as unstable (it failed once, under
CPU load). It did not fail in the 016 runs.

## Skipped tests that need a missing package

From spec 016: the packages `pyevtk`, `geoh5py`, `omf`, `geopandas`, `surfepy`
and `loopstructuralvisualisation` were not in `.venv`. The tests that need them
did not run. A later comparison must use the same set of packages.
