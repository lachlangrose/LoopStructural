# Baseline: test results of the base (T002)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Conditions

- Commit: `7b5ed8e1`. The code is the code of `eb6832ab`. The commit
  `7b5ed8e1` adds only documents.
- Date: 2026-12-08. No code was changed before or during these runs.
- During the runs, another agent edited documents in the same tree.
- Computer: Apple M2 Pro, macOS, rustc 1.99.0, cargo 1.99.0.
- Python 3.12.13 and ruff 0.17.6, from `.venv` in the repository root.
- Packages installed into `.venv` for this task: none.

## Results

| Command (in the repository root) | Result |
|---|---|
| `cargo test --workspace --release` | pass: 509 passed, 0 failed, 14 ignored |
| `python3 packages/loop_common_core/tools/check_layers.py` | pass: exit code 0 |
| `ruff check LoopStructural packages` | 50 errors (exit code 1) |
| `pytest` | 5 failed, 3781 passed, 23 skipped, 117 deselected (1494 s) |
| `pytest -m golden_slow` | 30 failed, 57 passed, 4 skipped, 7 xfailed, 2 xpassed, 3826 deselected (4026 s) |

The `pytest` commands ran as `python -m pytest` with the options
`-q -rfEs -p no:cacheprovider`.

## Failed tests of `pytest`

These 4 tests failed in the full run and in 3 of 3 runs of only these tests.
They are also in the known list of
`specs/013-native-common-core/verification.md`.

- `tests/native_build/test_problem_inputs.py::test_solve_field_is_unchanged`
- `tests/native_folds/test_build_folds.py::test_native_fold_build_passes_re_solve[ex_fold_3_p2_fold]`
- `tests/unit/modelling/test_frame_copy_and_lifecycle.py::test_fault_restoration_uses_current_frame[PLI]`
- `tests/unit/modelling/test_native_fault_frame.py::test_the_native_fault_frame_is_the_cg_fault_frame`

This test is not stable. It failed in the full run (difference 1.29e-5, limit
1e-5). It passed in 3 of 3 runs of only these 5 tests.

- `tests/fault_evaluation/test_recipes.py::test_fault_model_recipe_round_trip[f2_u1]`

## Failed tests of `pytest -m golden_slow`

One run. Some golden values change from run to run.

`tests/integration/test_recipe_examples.py::test_example_round_trip[...]` (12):

- `basic_2_surface_modelling`
- `basic_4_multiple_groups`
- `basic_5_using_stratigraphic_column`
- `basic_6_unconformities_and_faults`
- `basic_7_fault_parameters_c`
- `fold_2_refolded_folds`
- `fold_3_p2_fold`
- `advanced_1_map_processor`
- `advanced_1_map_foliation`
- `advanced_3_local_weights_a`
- `advanced_3_local_weights_b`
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

## Skipped tests that need a missing package

The packages `pyevtk`, `geoh5py`, `omf`, `geopandas`, `surfepy` and
`loopstructuralvisualisation` are not in `.venv`. The tests that need them did
not run. A later comparison must use the same set of packages.

## Comparison with the expected values

The expected values are in
`specs/015-native-pli-p2-methods/verification.md`, section "After the merge of
the new base".

| Item | Expected | This run |
|---|---|---|
| Rust tests | 509 passed, 14 ignored | equal |
| ruff errors | 50 | equal |
| `pytest` failures | 4 | 5: the 4 stable tests and the unstable `[f2_u1]` test |
| `pytest -m golden_slow` failures | 32 | 30 |

- The 013 report records the same unstable behaviour for the `[f0_u1]` case of
  the same test.
- The 015 section does not give the names of its failed tests. Thus the names
  were not compared with it.
