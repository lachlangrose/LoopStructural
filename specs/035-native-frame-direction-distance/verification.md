# Verification: 035-native-frame-direction-distance

## Base

- Commit: `038f0ed8`. The task did not change code.
- Date: 2026-12-23.
- Computer: Windows 11, 12th Gen Intel(R) Core(TM) i7-12700H.
- Thread count: 20 logical processors. No thread limit was set.
- Merge gate: `pytest` and `ruff`.
- The merge gate does not pass on the base. A later task must compare its failures with the lists below.
- The wall times are from runs in parallel. The two `pytest` runs and one `cargo` run used the computer at the same time.
- Cargo puts its output in `D:/cargo-target` (`~/.cargo/config.toml`), not in `target/`.

### Results

| Command | Result | Passed | Failed | Errors | Skipped or ignored | Wall time |
|---|---|---|---|---|---|---|
| `cargo test --release --no-fail-fast` in `packages/loop_model_core` | fail | 1491 | 1 | 0 | 24 | 6884 s |
| `cargo test --release --no-fail-fast` in `packages/loop_model_cli` | pass | 21 | 0 | 0 | 0 | 189 s |
| `pytest` on the six folders (from the full run) | fail | 910 | 30 | 35 | 137 (and 1 xfail) | part of the full run |
| `pytest` | fail | 4025 | 33 | 35 | 160 (and 1 xfail, 161 deselected) | 7148 s |
| `pytest -m golden_slow` on the six folders | fail | 58 (and 4 xpass) | 1 | 1 | 22 (and 11 xfail, 1112 deselected) | 8002 s |
| `ruff check LoopStructural packages` | fail | - | 50 findings | - | - | short |

The six folders are `tests/native`, `tests/native_model`, `tests/native_build`, `tests/native_folds`, `tests/fault_evaluation` and `tests/model_golden`.
They were not run alone. Their counts and failed tests come from the JUnit file of the full `pytest` run.

The actual Python command was `.venv/Scripts/python.exe -m pytest --continue-on-collection-errors -q -rfE --junitxml=<temporary folder>`.
The extensions were already built with `maturin`.
The actual `ruff` command was `uvx --offline ruff check LoopStructural packages` (ruff 0.17.8).

### Failed test of `loop_model_core`

- `tests/vector_columns.rs::sc001_prepared_data_is_unchanged`: `panicked at packages\loop_model_core\tests\vector_columns.rs:173:5: ex_fold_1_folded_foliation/s0: changed from c1c486fcb381e32b to 1f2fce6cd07fc167`

### Failed tests of `loop_model_cli`

None.

### Failed tests of `pytest` in the six folders

Known base error: Windows has no module `resource` (1):

- `tests/native/test_engine_timing.py`: `ModuleNotFoundError: No module named 'resource'`

`tests/native/test_check_layers.py`: the tests use a `sh` script as a false `cargo`, which Windows does not run (9):

- `tests/native/test_check_layers.py::test_clean_tree_passes`: `AssertionError: rule 2: cargo tree -p loop-common-core failed: error: could not find 'Cargo.toml' in 'C:\Users`
- `tests/native/test_check_layers.py::test_violation[shared_definition]`: `AssertionError: assert 4 == 1`
- `tests/native/test_check_layers.py::test_violation[wasm_in_tree]`: `AssertionError: assert 'wasm-bindgen' in 'rule 2: cargo tree -p loop-common-core failed: error: could not find`
- `tests/native/test_check_layers.py::test_violation[model_depends_on_solver]`: `AssertionError: assert 3 == 1`
- `tests/native/test_check_layers.py::test_violation[row_code]`: `AssertionError: assert 4 == 1`
- `tests/native/test_check_layers.py::test_violation[global_state]`: `AssertionError: assert 4 == 1`
- `tests/native/test_check_layers.py::test_violation[fold_uses_problem]`: `AssertionError: assert 4 == 1`
- `tests/native/test_check_layers.py::test_violation[mesh_rows_uses_problem]`: `AssertionError: assert 4 == 1`
- `tests/native/test_check_layers.py::test_lifetime_and_comment_are_not_static`: `AssertionError: assert 1 == 0`

The test looks for `loop-model` in `.venv/bin`, but Windows has `.venv/Scripts` (2):

- `tests/native/test_engine_cli.py::test_the_wheel_puts_loop_model_on_the_path`: `AssertionError: the wheel does not put loop-model in .venv/bin`
- `tests/native/test_engine_cli.py::test_sc007_cli_fields_agree_with_the_object[python]`: `AssertionError: the wheel does not put loop-model in .venv/bin`

`FileNotFoundError: [WinError 2]`: the tests look for `loop-model` in `target/release`, but Cargo writes to `D:/cargo-target` (51):

- `tests/native/test_engine_cli.py::test_sc014_evaluate_equals_the_object`
- `tests/native/test_engine_cli.py::test_sc007_cli_fields_agree_with_the_object[binary]`
- `tests/native/test_engine_cli.py::test_the_python_command_and_the_binary_give_the_same_summary`
- `tests/native/test_engine_edits.py::test_data_add_remove_and_set_name_the_owner_of_the_rows`
- `tests/native/test_engine_edits.py::test_data_of_the_model_table_names_the_owner_of_the_changed_rows`
- `tests/native/test_engine_edits.py::test_setting_names_the_feature_and_nothing_else`
- `tests/native/test_engine_edits.py::test_bounding_box_gives_all_features_a_new_solve`
- `tests/native/test_engine_edits.py::test_add_feature_needs_a_new_solve_of_the_new_feature_only`
- `tests/native/test_engine_edits.py::test_remove_feature_names_nothing_and_builds_nothing`
- `tests/native/test_engine_edits.py::test_add_and_remove_relationship_give_the_target_a_new_solve`
- `tests/native/test_engine_edits.py::test_history_gives_the_lowest_group_a_new_solve`
- `tests/native/test_engine_edits.py::test_history_rename_unit_changes_only_the_name`
- `tests/native/test_engine_edits.py::test_history_insert_takes_the_feature_and_the_rows`
- `tests/native/test_engine_edits.py::test_fault_displacement_changes_the_extent_of_the_fault`
- `tests/native/test_engine_edits.py::test_fault_profile_changes_the_extent_of_the_fault`
- `tests/native/test_engine_edits.py::test_fault_steps_changes_the_extent_of_the_fault`
- `tests/native/test_engine_edits.py::test_geometry_updates_give_the_fault_a_new_solve`
- `tests/native/test_engine_edits.py::test_story_2_evaluate_with_pending_edits_gives_the_old_values`
- `tests/native/test_engine_edits.py::test_story_2_save_with_fields_and_pending_edits_gives_an_error`
- `tests/native/test_engine_edits.py::test_story_2_a_failing_update_undoes_the_edits_and_names_the_feature[nelements--5.0-InstructionsError]`
- `tests/native/test_engine_edits.py::test_story_2_a_failing_update_undoes_the_edits_and_names_the_feature[tol--1.0-NoConvergenceError]`
- `tests/native/test_engine_edits.py::test_story_2_added_rows_as_a_dict_and_as_a_pandas_table_agree`
- `tests/native/test_engine_edits.py::test_story_2_new_feature_rows_as_a_dict_and_as_a_pandas_table_give_the_same_recipe`
- `tests/native/test_engine_errors.py::test_sc003_an_unknown_feature_is_named`
- `tests/native/test_engine_errors.py::test_sc003_a_bad_data_file_gives_a_data_error`
- `tests/native/test_engine_errors.py::test_sc003_a_bad_edit_gives_an_edit_error`
- `tests/native/test_engine_errors.py::test_sc003_removing_a_feature_in_use_gives_an_in_use_error`
- `tests/native/test_engine_errors.py::test_sc003_save_with_pending_edits_gives_an_error`
- `tests/native/test_engine_errors.py::test_sc003_a_save_path_that_cannot_be_made_names_the_path`
- `tests/native/test_engine_errors.py::test_sc012_a_function_as_a_feature_entry_gives_a_type_error`
- `tests/native/test_engine_errors.py::test_sc012_a_function_as_a_profile_gives_a_type_error`
- `tests/native/test_engine_errors.py::test_sc012_a_function_as_a_region_entry_gives_a_type_error`
- `tests/native/test_engine_errors.py::test_sc012_a_function_in_a_from_dict_recipe_gives_a_type_error`
- `tests/native/test_engine_errors.py::test_fr009_a_refused_edit_changes_nothing`
- `tests/native/test_engine_errors.py::test_fr009_an_unknown_edit_kind_or_key_gives_a_value_error`
- `tests/native/test_engine_errors.py::test_fr009_a_nan_in_an_edit_argument_gives_a_value_error`
- `tests/native/test_engine_model.py::test_sc001_object_equals_rust_bit_for_bit[an_fault_throw]`
- `tests/native/test_engine_model.py::test_sc001_object_equals_rust_bit_for_bit[ex_basic_6_unconformities_and_faults]`
- `tests/native/test_engine_model.py::test_sc001_object_equals_rust_bit_for_bit[ex_advanced_1_map_with_faults]`
- `tests/native/test_engine_model.py::test_sc005_a_second_thread_runs_during_an_update`
- `tests/native/test_engine_model.py::test_sc006_save_and_load_give_no_solve`
- `tests/native/test_engine_model.py::test_sc011_cancel_keeps_the_edits`
- `tests/native/test_engine_model.py::test_sc013_read_access_changes_nothing`
- `tests/native/test_engine_model.py::test_sc018_copy_and_pickle_give_a_type_error[copy]`
- `tests/native/test_engine_model.py::test_sc018_copy_and_pickle_give_a_type_error[deepcopy]`
- `tests/native/test_engine_model.py::test_sc018_copy_and_pickle_give_a_type_error[dumps]`
- `tests/native/test_engine_model.py::test_story1_all_ways_to_make_a_model_agree`
- `tests/native/test_engine_model.py::test_story1_points_edge_cases`
- `tests/native/test_engine_model.py::test_story4_surfaces_and_block_model_equal_the_rust_files`
- `tests/native/test_engine_model.py::test_story4_surfaces_and_block_model`
- `tests/native/test_engine_model.py::test_story6_progress_returns_at_once_during_an_update`

Other failures (2):

- `tests/native/test_mesh_fixtures.py::test_mesh_fixture_is_current[box_delaunay_p1]`: `AssertionError: box_delaunay_p1.elements`
- `tests/native/test_mesh_fixtures.py::test_mesh_fixture_is_current[box_delaunay_p2]`: `AssertionError: box_delaunay_p2.elements`

### Other failed tests of the full `pytest`

The full `pytest` has all the failed tests of the six folders, and these:

- `tests/unit/modelling/test_diagnostics_frames.py::test_native_built_faulted_feature_has_no_assembled_residuals`: `AssertionError: assert {'norm_0': Re...4634162), ...} == {}`
- `tests/unit/modelling/test_native_fault_frame.py::test_the_native_fault_frame_is_the_cg_fault_frame`: `AssertionError: 1`
- `tests/unit/modelling/test_recipe_settings.py::test_fault_steps`: `assert 0.0 > 1e-05`

### Failed tests of `golden_slow`

- `tests/native/test_engine_timing.py`: `ModuleNotFoundError: No module named 'resource'`
- `tests/native/test_builder_examples_golden.py::test_twin_matches_reference[ex_fault_2_fault_network]`: `ModuleNotFoundError: No module named 'geopandas'`

### Engine tests with the program in `target/release`

The 51 `FileNotFoundError` failures have a local cause. The orchestrator copied
`D:/cargo-target/release/loop-model.exe` to `target/release/` of the worktree
(the folder is in `.gitignore`) and ran the four files again, on the same code:

| File in `tests/native` | Passed | Failed | Skipped |
|---|---|---|---|
| `test_engine_edits.py` | 20 | 0 | 0 |
| `test_engine_errors.py` | 17 | 0 | 0 |
| `test_engine_model.py` | 16 | 0 | 0 |
| `test_engine_cli.py` | 1 | 4 | 1 |

The failed tests are `test_the_wheel_puts_loop_model_on_the_path`,
`test_sc007_cli_fields_agree_with_the_object[python]`,
`test_the_python_command_and_the_binary_give_the_same_summary` and
`test_sc014_evaluate_equals_the_object`.

**Compare later runs with this table, not with the 51 failures.** Before each
`pytest` run: `maturin develop --release`, `cargo build --release -p
loop-model-cli`, then copy the program again.

### `ruff` findings

50 findings. Count for each file:

- `LoopStructural/modelling/core/_model_relationships.py`: 5
- `LoopStructural/modelling/core/_native_build.py`: 1
- `LoopStructural/utils/_fault_block.py`: 10
- `packages/loop_common_core/tools/convert_text_mesh_to_tetgen.py`: 1
- `packages/loop_common_core/tools/export_mesh_reference.py`: 12
- `packages/loop_common_core/tools/measure_lookup_baseline.py`: 2
- `packages/loop_interpolation/tests/test_cg_position_tolerance.py`: 2
- `packages/loop_interpolation/tests/test_cg_tolerances.py`: 1
- `packages/loop_link/src/loop_link/objects.py`: 3
- `packages/loop_link/src/loop_link/selection.py`: 3
- `packages/loop_link/src/loop_link/testing/fake_viewer.py`: 1
- `packages/loop_link/src/loop_link/tool.py`: 2
- `packages/loop_link/src/loop_link/viewer.py`: 4
- `packages/loop_link/tests/test_objects.py`: 1
- `packages/loop_link/tests/test_selection.py`: 1
- `packages/loop_link/tests/test_tool.py`: 1

## Timing (T029, SC-007 and SC-008)

2026-12-23, commit `766ed9d9`. Intel Core i7-12700H, Windows 11, release build,
1 thread (the default of the engine). No other tests ran. Analytic curved fault,
FDI, 57 x 57 x 57 = 185 193 nodes, 12 values of coordinate 1, 5 runs.

| Measurement | Times (s) | Median (s) |
|---|---|---|
| Build, new model | 25.01, 23.54, 25.71, 25.05, 25.05 | 25.05 |
| Build, `frame_model: scalar` | 31.37, 32.01, 32.37, 31.83, 31.70 | 31.83 |
| `flag_nodes` and `trace_data` alone | 0.112, 0.120, 0.130, 0.124, 0.132 | 0.124 |

| Criterion | Ratio | Limit | Result |
|---|---|---|---|
| SC-007: check / new build | 0.005 | 0.10 | pass |
| SC-008: new build / old build | 0.79 | 1.5 | pass |

Command: `cargo test --release --test frame_timing -- --ignored --nocapture`.

## Final (T031)

2026-12-24, code of commit `b1dbdd11`. Same computer as the base. The test runs used the computer in parallel.

| Command | Passed | Failed | New failures against the base |
|---|---|---|---|
| `cargo test --release` in `packages/loop_model_core` | 1581 | 1 | 0 |
| `cargo test --release` in `packages/loop_model_cli` | 22 | 0 | 0 |
| `pytest` | 4077 | 18, and 1 error | 0 |
| `pytest -m golden_slow` on the six folders | 58 (and 4 xpass) | 1, and 1 error | 0 |
| `ruff check LoopStructural packages` | - | 50 findings | 0 |
| `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` in the three packages | pass | - | 0 |

- `pytest` ran in 4 parts, and `golden_slow` in 2 parts, divided by file. In this division, 25 tests of
  `tests/native_model` and `tests/native_folds` did not find the fixtures of their `conftest.py`. The two
  folders ran again as whole folders: these 25 tests are skipped, as on the base (`loop_model_core has no NativeModel`).
- 49 tests that failed on the base pass now, because `loop-model` is in `target/release`. Three tests are new.

| Criterion | Test | Measured | Limit | Result |
|---|---|---|---|---|
| SC-001, fitted `f0` | `curved_fault_default` | 0.318 (old model 0.708) | 0.4 | pass |
| SC-001, true `f0` | `curved_fault_true_f0` | 0.0062 | 0.01 | pass |
| SC-002, fitted `f0` | `fold_rates` | largest CV 0.0653 (old model 0.38 and 1.31) | 0.07 | pass |
| SC-002, true `f0` | `fold_rates_true_f0` | largest CV 0.0533 | 0.055 | pass |
| SC-003 | `direction_is_in_the_level_set` | largest 1.5e-13 degrees | 1e-6 degrees | pass |
| SC-004 | `planar_fault_equals_the_old_model` | rms new / old: FDI 7.2e-10 / 1.5e-9, PLI 1.4e-9 / 5.9e-11, P2 8.9e-6 / 5.7e-5 | old + 1e-6 | pass |
| SC-005 | `wrong_value_is_first` | 20 of 20 seeds | 20 of 20 | pass |
| SC-006 | golden tests with `scalar` | 0 new failures | 0 | pass |
| SC-007 | `frame_times` | 0.5 % | 10 % | pass |
| SC-008 | `frame_times` | 0.79 | 1.5 | pass |
| SC-009 | parity tests | 0 new failures; the tests that need `NativeModel` are skipped, as on the base | 0 | pass |

SC-007 and SC-008 were measured on `766ed9d9` (see "Timing"). The later corrections add less than 5 ms for each
later fault that has regions or restored cutters.

US6-6: no file under `LoopStructural/` changed from `038f0ed8`, and the binding sets only `direction: None`.

### After the last two corrections

Fields file version 2 and the slip warning (plan "Answers", 2026-12-24). `loop_model_core`: 1582 passed, 1 failed (the
base failure). `loop_model_cli`: 22 passed. `tests/native` without `test_engine_timing.py`: 442 passed, 15 failed, all
of them on the base. `cargo fmt --check` and `clippy` pass in `loop_model_core`. The other Python folders did not run again.

### After the merge of `loopstructural2`

2026-12-24, merge with `f824d65c`. `loop_model_core`: 1591 passed, 0 failed, 25 ignored; `sc001_prepared_data_is_unchanged`
passes with the new digests of the base. `loop_model_cli`: 22 passed. `tests/native` without `test_engine_timing.py`: 443
passed, 15 failed, all of them on the base. `cargo fmt --check` and `clippy` pass in the three packages. SC-001 (0.318)
and SC-002 (0.0653, and 0.0533 with the true `f0`) did not change. The timing tests and the other Python folders did not
run again.
