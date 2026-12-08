# Verification: spec 016-rust-recipe-model (T026)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Result

- All Rust checks pass.
- `ruff` gives the 50 errors of the base.
- By name, 3 failed tests are not in `baseline.md`: 1 of `pytest` and 2 of
  `pytest -m golden_slow`. Each of the 3 also fails with the
  `loop_model_core` extension of the base. See "New names".
- The condition "no new failure against `baseline.md`" is thus not met by
  name. The maintainer must accept these 3 names as unstable or pre-existing.

## Conditions

- Commit: `95108d51`. No code was changed.
- Dates: 2026-12-08 and 2026-12-09. Same computer and tools as `baseline.md`.
- The native extensions in `.venv` were from the base (built before the first
  code change). Before `pytest`, `maturin develop --release --uv` built
  `loop_common_core_py`, `loop_interpolation_core_py` and
  `loop_model_core_py` again from this tree.
- No new package was installed. The versions did not change. `uv pip freeze`
  now shows `loop-common-core` as an editable install of the same folder.
- `~/.cargo/bin` was in `PATH`.

## Commands

All commands ran in the repository root.

| Command | Result |
|---|---|
| `cargo fmt --all --check` | pass |
| `cargo clippy --workspace --all-targets -- -D warnings` | pass |
| the same with `--features parallel` | pass |
| `cargo test --workspace --release` | pass: 678 passed, 0 failed, 15 ignored (base: 509 passed, 14 ignored) |
| the same with `--features parallel` | pass: 678 passed, 0 failed, 15 ignored |
| `cargo test -p loop-model-core --release million_rows_bad_last_row -- --ignored` | pass: 1 passed |
| `python3 packages/loop_common_core/tools/check_layers.py` | pass: exit code 0 |
| `ruff check LoopStructural packages` | 50 errors (base: 50). The branch changes no Python file in these two folders. |
| `ruff check` on the 2 new Python files | pass |
| `black --check` on the 2 new Python files | pass |
| `cargo run -p loop-model-core --release --example evaluate_recipe -- tests/native/data/example.recipe.yaml` | pass: feature `fault`, 8000 points, maximum difference 0, tolerance 1e-4 |
| `python -m pytest -q -rfEs -p no:cacheprovider` | 6 failed, 3845 passed, 23 skipped, 117 deselected (1558 s) |
| `python -m pytest -m golden_slow -q -rfEs -p no:cacheprovider` | 30 failed, 57 passed, 4 skipped, 3891 deselected, 7 xfailed, 2 xpassed (3972 s) |

The 2 new Python files are `tests/native/make_recipe_model_fixtures.py` and
`tests/native/test_recipe_model_fixtures.py`.

## Comparison of names

### `pytest`

- The 4 stable failures and the unstable `[f2_u1]` of `baseline.md` failed.
- New name:
  `tests/fault_evaluation/test_recipes.py::test_fault_model_recipe_round_trip[f0_u2]`.

### `pytest -m golden_slow`

- 28 of the 30 failed names are in `baseline.md`.
- Two names of `baseline.md` passed:
  `test_example_round_trip[advanced_1_map_foliation]` and
  `test_example_round_trip[advanced_3_local_weights_b]`.
- New names, in `tests/integration/test_recipe_examples.py`:
  `test_example_round_trip[basic_7_fault_parameters_a]` and
  `test_example_round_trip[basic_7_fault_parameters_b]`.

### New names

Output of the full runs:

```text
test_fault_model_recipe_round_trip[f0_u2]
  AssertionError: group_0: difference 1.0607240938043105e-05 is more than 1e-05
test_example_round_trip[basic_7_fault_parameters_a]
  AssertionError: evaluate_model: difference 1.0 is more than 1e-05
test_example_round_trip[basic_7_fault_parameters_b]
  AssertionError: strati: difference 1.708904477482065e-05 is more than 1e-05
```

Runs of only these tests. "Base" is the same tree and the same `.venv`, with a
`loop_model_core` wheel of commit `7b5ed8e1` first in `PYTHONPATH`. The wheel
was built in a temporary folder. The other two extensions have no source
change on this branch.

| Test | This branch: failures | Base: failures |
|---|---|---|
| `[f0_u2]`, first set | 1 of 3 | not run |
| `[f0_u2]`, second set | 4 of 20 | 2 of 20 |
| `[basic_7_fault_parameters_a]` | 3 of 3 | 3 of 3 |
| `[basic_7_fault_parameters_b]` | 3 of 3 | 1 of 3 |

- The `basic_7` failure messages of the base are of the same two types as
  those of the branch: a `strati` difference of 1e-5 to 3e-5, and an
  `evaluate_model` difference of 1.0. The messages of the base runs of
  `[f0_u2]` were not kept.
- The numbers of runs are small. They do not show that the failure rate is the
  same on the base and on the branch.
- The feature `float_roundtrip` of `serde_json` applies to the whole
  workspace. A search of the source of `loop_model_core_py` found no use of
  `serde_json` or of the recipe engine.
- `baseline.md` records the same unstable behaviour for `[f2_u1]`, and the 013
  report records it for `[f0_u1]`.
- For the golden names that are also in `baseline.md`, only the names were
  compared. `baseline.md` does not record their messages or values.

## Requirements

Test files are in `packages/loop_model_core/tests/` if no folder is given.

| Requirement | Test | What the test does not check |
|---|---|---|
| FR-001 | `relations.rs`: `fault_acts`, `abut`, `splay`, `folds`, `cut`, `region`, `region_everywhere_has_no_source_event`, `unconformity_base`, `one_unconformity_event_for_each_feature_and_value`, `frame_block_sets_the_event_flag`, `load_error_names_*` | |
| FR-002 | `relations.rs`: `events_with_no_link_have_no_relationship`, `the_stratigraphic_column_makes_no_relationship` | |
| FR-003 | `relations.rs`: `a_cut_does_not_order_its_feature`, `order_cut_on_a_fault`, `order_cut_on_a_splay_host`, `order_region_on_a_fold_frame`, `load_error_names_a_cycle` | |
| FR-004 | `data_read.rs`: `reference_is_relative_to_the_recipe_folder`, `inline_data_with_nan_and_infinity`, `absent_file_is_a_data_error`, `bad_number_names_the_line_and_column`, `unknown_column_keeps_its_text`, `million_rows_bad_last_row` | |
| FR-005 | `edit.rs`: the `data_*`, `setting_*`, `bbox_*`, `feature_*`, `relationship_*`, `unconformity_*` and `column_*` tests | No edit changes a fault `displacement`, `steps`, `profile` or `geometry_updates`, or `position_tolerance` (open gap of the plan). |
| FR-006 | `edit.rs`: each `*_is_rejected` test checks that the definition did not change | |
| FR-007 | `impact.rs`: the `impact_*` tests | The expected effects come from a read of the Python code. No test compares them with the values of a new solve. |
| FR-008 | `impact.rs`: `impact_report_runs_no_build` and the other `impact_*` tests | |
| FR-009 | `save.rs`: the round-trip, data source and failed-save tests, `save_removes_the_fields_file_of_the_target_recipe` | A stop of the process during a save (accepted). |
| FR-010 | All Rust tests of `loop-model-core`. `cargo tree -p loop-model-core -e normal` has no `pyo3`. | No run on a computer with no Python. |
| FR-011 | `data_prepare.rs`: all tests, with `prepared_data_equals_python` | |

## Success criteria

| Criterion | Test | Result | What the test does not check |
|---|---|---|---|
| SC-001 | `relations.rs::golden_cases_match_python` (32 cases); `tests/native/test_recipe_model_fixtures.py::test_recipe_model_fixture_is_current` | pass | List order. On the golden cases, the build order is checked only for fault, abut, splay and fold relationships. The order for a cut or region on a fault, frame or host has only the small `order_*` tests. |
| SC-002 | `save.rs::golden_cases_round_trip`, `finite_golden_cases_round_trip_as_json`; `test_recipe_model_fixtures.py::test_python_loads_the_saved_recipe` (32 cases) | pass | Python only loads the saved YAML, with no solved fields. The test does not compare or build the Python model. Python does not load a saved JSON file or an edited model. |
| SC-003 | `impact.rs`: `impact_fault_acts_*`, `impact_abut_*`, `impact_splay_*`, `impact_folds_*`, `impact_cut_*`, `impact_region_*`, `impact_unconformity_*` | pass | |
| SC-004 | `edit.rs`: a valid and an invalid test for each edit kind | pass | |
| SC-005 | `data_prepare.rs::prepared_data_equals_python`; `test_recipe_model_fixture_is_current` | pass | Only the numeric columns of the prepared data. |

## Not run and not checked

- The CI workflow `.github/workflows/native.yml` did not run.
- The tests that need `pyevtk`, `geoh5py`, `omf`, `geopandas`, `surfepy` or
  `loopstructuralvisualisation` did not run (same set as `baseline.md`).
- The other ignored Rust tests did not run.
- No WebAssembly build and no run on Linux or Windows.
- The Rust reader cannot read a `.json` recipe that contains `Infinity`
  (limit of the plan).

## Decision

2026-12-09: the three failures that are not in `baseline.md` are accepted as
unstable results of the base (see `plan.md`, "Answers"). Thus there is no new
failure that this branch causes, as far as the control runs show.
