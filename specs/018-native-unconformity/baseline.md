# Baseline: test results of the base (T001)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Conditions

- Commit: `c9306bee67dddb7644e854cd84a414668ad0f627` (branch
  `feat/018-native-unconformity`). No code was changed.
- Date: 2026-12-09.
- `git diff --stat dd66598b HEAD` shows only 8 files: `ROADMAP.md`,
  `specs/README.md`, and `spec.md`, `plan.md` and `tasks.md` in
  `specs/018-native-unconformity/` and `specs/019-native-fault/`. Thus the code
  is the code of `dd66598b`.
- `specs/018-native-unconformity/run-state.json` was not committed.
- `pytest` and `pytest -m golden_slow` did NOT run again for this task (a
  decision of the orchestrator). Their results come from task T025 of spec 017
  (`specs/017-native-foliation-build/verification.md`).
- rustc 1.99.0, cargo 1.99.0. Python 3.12.13 and ruff 0.17.6 from `.venv` of
  this worktree. The package versions are those of the `.venv` of the 017
  worktree. The layer check ran with `python3` (Python 3.13.2).

## Results

All commands are for the repository root.

| Command | Result | Source of the number |
|---|---|---|
| `cargo test --workspace --release` | pass: 778 passed, 0 failed, 18 ignored | this task |
| `python3 packages/loop_common_core/tools/check_layers.py` | pass: exit code 0 | this task |
| `ruff check LoopStructural packages` | 50 errors (exit code 1) | this task |
| `python -m pytest tests/native/test_instruction_fixtures.py -q -rs -p no:cacheprovider` | pass: 10 passed | this task |
| `pytest` | 5 failed, 3856 passed, 23 skipped, 117 deselected (1650 s) | 017 T025 |
| `pytest -m golden_slow` | 30 failed, 57 passed, 4 skipped, 7 xfailed, 2 xpassed (1 h 7 min) | 017 T025 |

The first 3 results are equal to those of
`specs/017-native-foliation-build/verification.md`.

The full `pytest` run of 017 used commit `a517bade` with the changes that became
commit `e3432161`. `verification.md` of 017 explains why the result applies to
`e3432161`. `git diff --stat e3432161 dd66598b` shows only files in
`specs/017-native-foliation-build/`.

## Where the test names come from

`verification.md` of 017 does not give the full lists of failed names. It gives
the counts and the differences from
`specs/017-native-foliation-build/baseline.md`. The lists below are made from
these 2 files. They are not copied from a test log of 017.

- `pytest`: the 4 stable failures of the 017 baseline failed, its 2 unstable
  names passed, and 1 name is new (`[f2_u2]`).
- `pytest -m golden_slow`: the 30 names are the 30 names of the 017 baseline,
  with `advanced_1_map_foliation` in place of `basic_7_fault_parameters_b`.

## Failed tests of `pytest` (5)

Stable (4):

- `tests/native_build/test_problem_inputs.py::test_solve_field_is_unchanged`
- `tests/native_folds/test_build_folds.py::test_native_fold_build_passes_re_solve[ex_fold_3_p2_fold]`
- `tests/unit/modelling/test_frame_copy_and_lifecycle.py::test_fault_restoration_uses_current_frame[PLI]`
- `tests/unit/modelling/test_native_fault_frame.py::test_the_native_fault_frame_is_the_cg_fault_frame`

Unstable (1):

- `tests/fault_evaluation/test_recipes.py::test_fault_model_recipe_round_trip[f2_u2]`

## Failed tests of `pytest -m golden_slow` (30)

One run. Some golden values change from run to run.

`tests/integration/test_recipe_examples.py::test_example_round_trip[...]` (12):

- `basic_2_surface_modelling`
- `basic_4_multiple_groups`
- `basic_5_using_stratigraphic_column`
- `basic_6_unconformities_and_faults`
- `basic_7_fault_parameters_a` (unstable)
- `basic_7_fault_parameters_c`
- `fold_2_refolded_folds`
- `fold_3_p2_fold`
- `advanced_1_map_foliation` (unstable)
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

## Unstable tests that specs 013 to 017 saw

A change of result for one of these names is not, alone, a new failure. The
017 baseline gives the details of the spec 016 runs.

- `tests/fault_evaluation/test_recipes.py::test_fault_model_recipe_round_trip[...]`:
  `f0_u1` (spec 013), `f0_u2`, `f2_u1` (spec 016), `f2_u2` (spec 017: 2 of 20
  single runs failed on the 017 branch and 2 of 20 on its start commit).
- `tests/integration/test_recipe_examples.py::test_example_round_trip[...]`:
  `basic_7_fault_parameters_a`, `basic_7_fault_parameters_b`,
  `advanced_1_map_foliation`, `advanced_3_local_weights_b`.

## Skipped tests that need a missing package

The packages `pyevtk`, `geoh5py`, `omf`, `geopandas`, `surfepy` and
`loopstructuralvisualisation` are not in `.venv`. The tests that need them do
not run. A later comparison must use the same set of packages.

## How to use `.venv`

Run `source .venv/bin/activate` in the repository root, then `python -m pytest`
or `ruff check LoopStructural packages`. To build a native extension again, run
`maturin develop --release -m packages/<name>_py/Cargo.toml`. If conda is
active, `maturin` stops. Then remove `CONDA_PREFIX` from the environment.
