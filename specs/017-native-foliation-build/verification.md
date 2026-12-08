# Verification: spec 017-native-foliation-build (T025)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Result

- All Rust checks pass.
- `ruff` gives 50 errors. The base gives 50 errors.
- By name, 1 failed test of `pytest` is not in `baseline.md`:
  `test_fault_model_recipe_round_trip[f2_u2]`. It is also unstable on the base.
  See "Comparison of names".
- `pytest -m golden_slow`: 30 failed, 57 passed. All 30 names are in
  `baseline.md` (some as unstable). No new name.
- The condition "no new failure against `baseline.md`" is thus not met by name
  for `[f2_u2]` only. The orchestrator accepted it as unstable, with the
  maintainer rule "take the recommended answer": 20 runs gave 2 failures here
  and 2 failures on the start commit. A maintainer can reject this.

## Conditions

- Commit: `e3432161`. No code was changed. `plan.md` and `run-state.json` had
  changes that were not committed.
- Date: 2026-12-09. Apple M2 Pro (10 cores), 16 GB, macOS 15.6.1.
- rustc 1.99.0. Python 3.12.13, ruff 0.17.6, black 26.12.0 from `.venv` of this
  worktree.
- The computer was busy (load average from 9 to 15) because the `pytest` runs
  and the Rust commands ran at the same time.
- `~/.cargo/bin` was in `PATH`.
- `maturin` did not run for this task. The 3 native extensions in `.venv` have
  file times from 03:19 to 03:20. Each Rust source file of this branch that was
  examined (`mesh/search.rs`, `mesh/lookup.rs`, `fields_file.rs`, `load.rs`) is
  older.

## Commands

All commands ran in the repository root.

| Command | Result |
|---|---|
| `cargo fmt --all --check` | pass |
| `cargo clippy --workspace --all-targets -- -D warnings` | pass |
| the same with `--features parallel` | pass |
| `cargo test --workspace --release` | pass: 778 passed, 0 failed, 18 ignored (base: 678 passed, 15 ignored) |
| the same with `--features parallel` | pass: 778 passed, 0 failed, 18 ignored |
| `cargo test -p loop-model-core --release --test update_foliation -- --ignored us2_unit_edit_is_fast --nocapture` | pass. 3 runs: 8.2, 7.0 and 8.0 microseconds (limit 10 ms), on the computer above |
| `cargo test -p loop-model-core --release --test instructions -- --ignored rules_million_rows` | pass: 1 passed, 5.7 s |
| `python3 packages/loop_common_core/tools/check_layers.py` | pass: exit code 0 |
| `ruff check LoopStructural packages` | 50 errors (base: 50) |
| `ruff check` on the 2 new Python files | pass |
| `black --check` on the 2 new Python files | pass |
| `cargo run -p loop-model-core --release --example evaluate_recipe -- tests/native/data/example.recipe.yaml` | pass: feature `fault`, 8000 points, maximum difference 0, tolerance 1e-4 |
| `python -m pytest tests/native/test_instruction_fixtures.py -q -rs -p no:cacheprovider` | pass: 10 passed, 0 skipped |
| `python -m pytest -q -rfEs -p no:cacheprovider` (run by the orchestrator) | 5 failed, 3856 passed, 23 skipped, 117 deselected (1650 s) |
| `python -m pytest -m golden_slow -q -rfEs -p no:cacheprovider` (run by the orchestrator) | see the line below |

golden_slow: 30 failed, 57 passed, 4 skipped, 7 xfailed, 2 xpassed, in
1 h 7 min. The run was at the same time as other builds and tests.

The 2 new Python files are `tests/native/make_instruction_fixtures.py` and
`tests/native/test_instruction_fixtures.py`.

### The commit of the full `pytest` run

The full `pytest` run used commit `a517bade` with the changes that are now
commit `e3432161`, not yet committed. The only source change of `e3432161` is
in `instructions/mod.rs`: a P2 job gets a default `max_iter`.

- A search of `loop_model_core_py/src` found no use of `instructions` or of the
  engine of `api.rs`. Thus the Python extension does not use the changed code.
- The 2 tests `test_python_loads_the_built_model` do use it, through
  `cargo run --example build_recipe`. Their cases are FDI and PLI, and the
  change is for P2 only. They passed again at `e3432161` (the run of
  `test_instruction_fixtures.py` above).

### The default P2 size

The ignored test `golden_p2_builds_with_the_default_size` did NOT run again for
this task. It ran one time before the `#[ignore]` was added: 132022 nodes,
56153 iterations, 1083.8 s.

## Comparison of names

### `pytest`

- The 4 stable failures of `baseline.md` failed.
- The 2 unstable names of `baseline.md` (`[f0_u2]`, `[f2_u1]`) passed.
- New name:
  `tests/fault_evaluation/test_recipes.py::test_fault_model_recipe_round_trip[f2_u2]`.

Runs of only this test, 20 times in each tree (by the orchestrator). The base
is the worktree `LoopStructural-rs-016` with its own `.venv`, at the start
commit of this spec.

| Tree | Passed | Failed |
|---|---|---|
| this branch | 18 | 2 |
| base | 18 | 2 |

The number of runs is small. It shows that the test is unstable on the base. It
does not show that the failure rate is the same.

### `pytest -m golden_slow`

The 30 failed names are all in `baseline.md`. Against the final run of spec 016,
`advanced_1_map_foliation` failed here and passed there, and
`basic_7_fault_parameters_b` passed here and failed there. Both are in the list
of unstable names of `baseline.md`.

## Requirements

Test files are in `packages/loop_model_core/tests/` if no folder is given.

| Requirement | Test | What the test does not check |
|---|---|---|
| FR-001 | `instructions.rs`: the 6 `golden_<case>` tests, `golden_rotated_box`; `update_foliation.rs::us1_first_update_builds_each_foliation_and_second_update_builds_nothing` | `golden_rotated_box` compares the support and the data, not the selections, the settings or the mesh weights. |
| FR-002 | `instructions.rs`: `rules_methods_make_the_job_of_their_support`, `rules_methods_that_are_not_supported_give_an_error_with_the_name`, `golden_p2_job`, `golden_p2_builds`, `golden_p2_builds_with_the_default_size` (ignored) | The default P2 size is not in the normal test run. A negative `solver_kwargs.maxiter` fails only at the solve. |
| FR-003 | `instructions.rs`: `rules_fdi_point_families_and_their_weights`, `rules_interface_rows`, `rules_inequality_rows`, `rules_pair_rows`, `rules_mesh_methods_reject_interface_and_inequality_rows`, `rules_rows_that_are_not_finite_are_excluded`, `rules_short_vectors_are_excluded`, `rules_weights_that_are_zero_negative_or_not_finite`, `rules_more_than_100000_pair_rows_give_an_error`, `rules_million_rows` (ignored); `update_foliation.rs::us1_the_report_counts_each_excluded_row_of_a_feature` | The pair row limit is a total in the engine and for each id pair in Python; no test with 3 ids separates the 2 rules. A row that a family weight of 0 (for example `cpw: 0`) removes is not counted. No test has the "not enough memory" error of the edge case. |
| FR-004 | `instructions.rs`: `rules_the_instructions_do_not_call_the_method_factory`; the golden tests use a factory that stops the test if it is called | |
| FR-005 | `update_foliation.rs`: `us1_evaluate_gradients_gives_the_gradient_of_the_field`, `us1_groups_take_the_mapped_feature_and_the_younger_group_wins`, `us1_a_group_with_no_mapping_takes_the_feature_of_its_name`, `us1_a_group_with_no_feature_gives_no_id`, `us1_a_unit_with_no_id_is_an_error`, `us1_an_flat_layers_gives_the_reference_unit_ids` | `us1_a_unit_with_no_id_is_an_error` accepts any error. Gradients are checked on a flat field only. |
| FR-006 | `instructions.rs`: `rules_settings_that_are_not_supported_give_an_error_with_the_name`, `rules_methods_that_are_not_supported_give_an_error_with_the_name`, `rules_position_tolerance_of_the_model_gives_an_error`; `update_foliation.rs::us2_a_bad_setting_undoes_all_pending_edits` | The tests use a list of settings. They cannot show that no other setting is ignored. |
| FR-007 | `update_foliation.rs`: `us1_first_update_*`, `us1_a_fault_blocks_its_foliation_and_the_report_names_both`, `us1_the_base_of_an_unconformity_is_blocked`; `instructions.rs::rules_a_blocked_foliation_gives_blocked` | `evaluate_feature` of a blocked foliation that was built before gives an error with an internal slot number; no test checks the text. |
| FR-008 | `update_foliation.rs`: `us2_a_data_edit_builds_only_the_edited_foliation`, `us2_a_unit_value_edit_builds_nothing_and_gives_new_ids`, `us2_an_added_foliation_is_the_only_build`, `us2_a_box_edit_builds_each_foliation`, `us2_the_points_of_a_removed_foliation_of_a_group_have_no_id`, `us2_a_blocked_foliation_has_no_values_and_the_removal_of_its_cut_builds_it` | |
| FR-009 | `update_foliation.rs`: `us2_a_bad_setting_*`, `us2_a_foliation_with_no_data_*`, `us2_a_solve_that_does_not_converge_*`, `us2_a_mark_stays_after_a_failed_update`; `engine_update.rs`: the tests of a failed update | No test has bounds with no solution. No test checks that a build error or a core error of `update` names the feature. |
| FR-010 | `solved_fields.rs`: `file_round_trip_of_the_three_supports`, `file_metadata_has_the_keys_of_python`, the 3 `save_and_load_*` tests (they also check the groups), `a_loaded_p2_field_has_values_on_shared_faces`, the 4 `refuse_*` tests; `fields_file.rs` | No test loads a text metadata entry larger than 1 MiB, reads the saved P2 `support_json` keys, or checks the state after a failed write of the fields file. |
| FR-011 | All Rust tests of `loop-model-core` run with no Python. `cargo tree -p loop-model-core -e normal --all-features` has no `pyo3`. | No run on a computer with no Python. The reference files of the golden tests come from Python and are stored. |

## Success criteria

| Criterion | Test | Result | What the test does not check |
|---|---|---|---|
| SC-001 | `instructions.rs`: `golden_an_flat_layers`, `golden_an_dipping_plane`, `golden_ex_basic_2_surface_modelling`, `golden_ex_advanced_1_map_foliation`, `golden_ex_advanced_3_local_weights_a`, `golden_ex_fold_1_foliation`; for P2 `golden_p2_job`. `tests/native/test_instruction_fixtures.py::test_instruction_fixture_is_current` checks that the reference files are current. | pass | The method name is taken from the support (grid: FDI, mesh: PLI). P2 has no Python job: its expected job is written in the test. |
| SC-002 | `update_foliation.rs::us1_an_flat_layers_gives_the_reference_unit_ids` | pass | The reference ids are stored; Python does not run in the test. |
| SC-003 | `update_foliation.rs::us2_a_data_edit_builds_only_the_edited_foliation` | pass | |
| SC-004 | `update_foliation.rs::us2_unit_edit_is_fast` (ignored); `us2_a_unit_value_edit_builds_nothing_and_gives_new_ids` for "0 solves" | pass | The timed model has 1 foliation. SC-004 names the model of SC-003, which has 2. The time test is not in the normal test run. |
| SC-005 | `solved_fields.rs`: `save_and_load_of_an_fdi_model_needs_no_solve`, `..._pli_...`, `..._p2_...`; `test_instruction_fixtures.py::test_python_loads_the_built_model` (`an_flat_layers` FDI, `ex_fold_1_foliation` PLI) | pass | Python load is tested for FDI and PLI only. Python compares values, not unit ids, and the test needs only 1 finite value. It skips without `cargo` or without one of the 3 native packages. A P2 load in Python was a manual check, not a test (`plan.md`, "Answers"); it was not done again for this task. |

## Not run and not checked

- `golden_p2_builds_with_the_default_size` (see above).
- The other ignored Rust tests: 15 of the 18 ignored tests did not run (2 ran
  for this task).
- The CI workflow `.github/workflows/native.yml` did not run. Its path filters
  do not include `LoopStructural/modelling/core/**` or
  `tests/model_golden/cases/**`.
- The tests that need `pyevtk`, `geoh5py`, `omf`, `surfepy` or
  `loopstructuralvisualisation` did not run.
- No WebAssembly build and no run on Linux or Windows.
- The accuracy and the speed of the interpolation methods (out of scope).

## Open for a maintainer

- The default P2 build takes about 18 minutes. A P2 job that cannot converge
  runs up to `10 * n_nodes` iterations before the error (`plan.md`, "Answers").
- The other open minor findings of the reviews are in `run-state.json`.
