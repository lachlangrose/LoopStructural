# Verification of spec 019

<!-- Written in ASD-STE100 Simplified Technical English. -->

Commit checked: `5629deff` (HEAD of the worktree). Date: 2026-12-10. No code was
changed for this file. All commands ran from the repository root with the
worktree `.venv` (Python 3.12, ruff 0.16.0).

## Final commands

| Command | Result |
|---|---|
| `cargo fmt --all --check` | pass |
| `cargo clippy --workspace --all-targets -- -D warnings` | pass |
| `cargo clippy --workspace --all-targets --features parallel -- -D warnings` | pass |
| `cargo test --workspace --release --no-fail-fast` | 1 failed (known, OP8), 1046 passed, 18 ignored (baseline 837 passed) |
| `cargo test --workspace --release --features parallel --no-fail-fast` | 1 failed (known, OP8), 1046 passed, 18 ignored |
| `cargo test --release --features recipe --test update_fault -- gold_ --nocapture` | 3 passed, 1 failed (known, OP8) |
| `python3 packages/loop_common_core/tools/check_layers.py` | pass (exit code 0) |
| `ruff check LoopStructural packages` | 50 errors (equal to baseline, 50) |
| `black --check` on the 2 changed Python files | pass (run with `uvx black`, because `.venv` has no black) |
| `pytest tests/native/test_instruction_fixtures.py` (after rebuild of the extension) | pass: 82 passed |
| `pytest` | 6 failed, 3937 passed, 20 skipped, 117 deselected (31 min) |
| `pytest -m golden_slow` | 30 failed, 57 passed, 2 skipped, 7 xfailed, 2 xpassed (1 h 9 min) |

The only failed Rust test in both `cargo test` runs is
`gold_uncut_advanced_1_gives_the_reference_unit_ids` in
`packages/loop_model_core/tests/update_fault.rs` (`390 of 464829 ids are
different`). It is a known open decision (OP8), not a pass. See "Open decisions".

The Rust tests (FR-012) need no Python: `cargo test` ran with no Python call
(the Python extension crates compile, but no Rust test starts Python).

`maturin` is not in `.venv`. The extension was rebuilt with
`uv pip install --reinstall --no-deps ./packages/loop_model_core_py` (this
builds with maturin as the build backend). The profile is the one that
backend uses by default, not a separate `--release` run.

## Comparison with the baseline (`baseline.md`)

`pytest`: 4 of the 6 failures are the 4 stable failures of the baseline.
2 failures are not in the baseline list:

- `tests/fault_evaluation/test_recipes.py::test_fault_model_recipe_round_trip[f2_u3]`
  (`group_0: difference 1.27e-5 is more than 1e-5`)
- `tests/fault_evaluation/test_recipes.py::test_fault_model_recipe_round_trip[stopped_fault]`
  (`group_0: difference 1.10e-5 is more than 1e-5`)

Both are the same unstable test as `f2_u2`, which the baseline names as
unstable (it failed in an earlier baseline and passed in this one). The
differences are just above the tolerance. The 20 `round_trip` tests of the file
all passed when run alone (20 passed in 54 s). The test is a Python recipe
round trip; spec 019 changes no Python code of this path (only the 2 test
fixture files in `tests/native/`). A second rerun with the folders
`tests/fault_evaluation` and `tests/native_model` was stopped, so the cause of
the flake is not proved. A person should confirm that this does not block the
merge.

`golden_slow`: 30 failed, equal to the baseline count (30). The names are the
baseline names, except 2 that moved, all on the unstable list of the baseline
and of spec 018: `test_example_round_trip[basic_7_fault_parameters_c]` and
`[fold_2_refolded_folds]` failed here, and `[basic_7_fault_parameters_b]` and
`[advanced_3_local_weights_b]` passed. These two names failed in the spec 018
baseline.

Pass rule: no new failed test, no new ruff error. Result: no new stable
failure; 2 unstable failures (above) need the person's decision. Ruff has no
new error.

## Open decisions

- OP8: `gold_uncut_advanced_1_gives_the_reference_unit_ids` fails with 390 of
  464829 ids different (0.084 %). The engine equals Python when the Python run
  uses the fallback rows multiplied by 4 (difference 2 of FR-002). The
  maintainer must choose: regenerate `reference.npz` with the x4 convention, or
  accept 0.084 %. The test and its tolerance are not changed.

## Requirements and tests

Test files are in `packages/loop_model_core/tests/` (Rust) and `tests/native/`
(Python). "ifault" is `instructions_fault.rs`, "ufault" is `update_fault.rs`.
All listed tests passed, except the OP8 test.

| Item | Tests | Result |
|---|---|---|
| FR-001 | ifault: `golden_support_*` and `golden_*` (12 faults of the 12 cases); `rules_fault_*` (24 tests, for example `rules_fault_geometry_updates_equal_the_reference`, `rules_fault_points_with_a_pitch_equal_the_reference`, `rules_fault_force_mesh_geometry_equals_the_reference`, `rules_fault_instructions_do_not_call_the_method_factory`) | pass |
| FR-002 | ifault: `rules_fault_anisotropy_default_is_0_also_after_a_geometry_update`, `rules_fault_fallback_gives_a_warning_and_the_raw_rows`, `rules_fault_fallback_coordinates_1_and_2_have_one_value_row`, `rules_fault_an_update_changes_only_the_items_that_it_names`, `rules_fault_anisotropy_of_the_recipe_stays_after_an_update`, `rules_fault_the_support_does_not_accumulate_over_updates`, `rules_fault_computed_normal_has_a_positive_largest_component`, `rules_fault_two_updates_of_one_item_the_last_wins`; `instructions.rs` `rules_rtol_and_atol_are_job_settings` | pass |
| FR-003 | ifault: `rules_fault_method_pli_and_p2_give_an_error_with_the_fault_and_the_method` | pass |
| FR-004 | ifault: `faulted_*` (8 `faulted_`, 20 `faulted_cut_`, `faulted_an_fault_throw_strati_pli`, `faulted_without_a_built_fault_gives_is_not_built`); `model_eval.rs` `faulted_values_equal_restored_field_values`; ufault `s3_a_faulted_foliation_differs_by_the_throw_across_the_fault` | pass |
| FR-005 | ifault: `rules_fault_orthogonal_sample_rule_gives_an_error_with_the_name`, `rules_fault_position_tolerance_gives_an_error_with_the_name`, `rules_fault_coordinate_0_with_no_data_gives_the_error_no_data`; `instructions.rs` `rules_rtol_and_atol_are_job_settings`, `rules_settings_that_are_not_supported_give_an_error_with_the_name` | pass |
| FR-006 | ufault: `s3_an_edit_builds_the_fault_and_the_foliation_that_it_acts_on`, `s3_an_edit_of_the_data_of_a_faulted_foliation_builds_only_this_foliation`, `s5_a_data_or_setting_edit_of_a_fault_solves_the_fault_and_its_users_only` | pass |
| FR-015 | `edit.rs` `fault_edit_*` (7 tests); ufault `s5_a_displacement_edit_...`, `s5_a_profile_edit_...`, `s5_a_steps_edit_...`, `s5_a_geometry_updates_edit_...`, `s5_a_displacement_of_0_changes_to_a_displacement_and_back`, `s5_a_failed_update_after_a_fault_edit_restores_the_definition_and_the_displacement` | pass |
| FR-007 | ufault: `s3_a_fault_that_no_foliation_uses_is_built_and_evaluated`, `s3_first_update_builds_each_fault_once_before_its_foliations`, `s4_a_cut_fault_moves_points_only_where_the_cut_keeps_it`, `s4_the_field_of_a_cut_fault_has_no_value_outside_the_cut`, `s4_a_change_of_the_data_of_a_cut_*` (2); ifault `extents_*` (12) | pass |
| FR-008 | ufault: `s3_a_fault_with_a_link_is_blocked_with_the_other_end_and_the_dependents`, `s3_a_domain_fault_is_blocked`, `s3_a_fault_cut_by_a_blocked_source_is_blocked`, `s3_a_fault_cut_by_a_source_that_is_no_foliation_is_blocked`, `s6_a_save_with_a_blocked_fault_is_refused` | pass |
| FR-009 | ifault: `cubic_profile_values`, `rules_fault_cubic_profile_with_fewer_than_3_constraints_gives_an_error`, `rules_fault_anisotropy_entries_equal_the_reference`, `rules_fault_geometry_updates_equal_the_reference`; `edit.rs` `fault_edit_with_a_cubic_profile_of_fewer_than_3_constraints_is_rejected` | pass |
| FR-010 | ufault `s6_*` (6 tests); `solved_fields.rs` `fault_fields_file_has_3_members_for_each_fault_also_for_an_unused_fault`; ufault `s4_a_load_of_a_saved_model_keeps_the_cuts`; Python `test_there_is_one_fields_file_for_each_faulted_case`, `test_python_loads_a_faulted_model` | pass |
| FR-011 | ufault: `s3_the_displacement_has_the_size_and_sign_of_the_throw`, `s3_the_displacement_query_has_the_layout_and_errors_of_evaluate_feature`, `s3_the_total_displacement_is_the_sum_over_the_faults_with_a_displacement`, `s3_a_fault_with_displacement_0_is_built_and_moves_nothing`, `gold_uncut_displacements_are_the_reference`, `gold_cut_displacements_are_the_reference` | pass |
| FR-012 | `cargo test --workspace --release` (no Python) | pass (except OP8 test) |
| FR-013 | ufault: `s3_unit_ids_work_with_a_fault`, `s6_a_saved_golden_model_loads_with_no_solve_and_the_same_values`, `gold_uncut_*`, `gold_cut_*` | pass, except `gold_uncut_advanced_1_gives_the_reference_unit_ids` (OP8) |
| FR-014 | ufault: `s4_a_cut_by_a_faulted_foliation_has_no_value_where_the_base_with_its_faults_says_so`, `s4_a_faulted_foliation_that_is_cut_by_a_foliation_has_no_value_outside_the_cut`, `gold_cut_cases_give_the_reference_unit_ids`, `gold_cut_displacements_are_the_reference`; ifault `faulted_cut_*` (20) | pass |
| SC-001 | ifault `golden_support_*`, `golden_*`, `extents_*`, `faulted_*`, `faulted_cut_*` for the 13 named cases (and `rules_fault_*`); Python `test_instruction_fixture_is_current` | pass |
| SC-002 | `gold_uncut_advanced_1_gives_the_reference_unit_ids`, `gold_cut_cases_give_the_reference_unit_ids` | `ex_advanced_1_map_with_faults` FAIL (OP8); 5 cut cases pass. Numbers below |
| SC-003 | ufault `s3_an_edit_builds_the_fault_and_the_foliation_that_it_acts_on`, `s3_an_edit_of_the_data_of_a_faulted_foliation_builds_only_this_foliation` | pass |
| SC-004 | ifault `rules_fault_anisotropy_entries_equal_the_reference`, `rules_fault_anisotropy_default_is_0_also_after_a_geometry_update`, `rules_fault_geometry_updates_equal_the_reference`; ufault `s5_a_geometry_updates_edit_builds_the_frame_and_the_users_of_the_fault` | pass |
| SC-005 | ufault `s6_a_saved_golden_model_loads_with_no_solve_and_the_same_values`, `s6_a_save_after_an_edit_of_the_displacement_loads_the_new_displacement`; Python `test_python_loads_a_faulted_model` | pass |
| SC-006 | ufault `s3_a_faulted_foliation_differs_by_the_throw_across_the_fault` (PLI and P2 block); ifault `faulted_an_fault_throw_strati_pli` | pass |
| SC-007 | ufault `s3_the_order_of_the_faults_of_a_foliation_is_the_order_of_its_list` | pass |
| SC-008 | ufault `s3_an_fault_throw_builds_from_the_recipe_to_values` | pass |
| SC-009 | ifault `cubic_profile_values` | pass |
| SC-010 | ufault `gold_uncut_displacements_are_the_reference`, `gold_cut_displacements_are_the_reference` | pass. Numbers below |
| SC-011 | ufault `s5_*` (the 7 tests of FR-015 listed above) | pass |

## Golden results

From `cargo test --release --features recipe --test update_fault -- gold_
--nocapture`. Ids: a point is compared if it is farther than 1e-3 times the
largest box side from a unit boundary, a cut or a fault (and, for the cut
cases, where its NaN status does not change within one margin).

SC-002 (unit ids):

| Case | Compared | Differing |
|---|---|---|
| `ex_advanced_1_map_with_faults` (`gold_uncut_`) | 464829 | 390 (0.084 %) FAIL, OP8 |
| `ex_basic_6_unconformities_and_faults` | 458976 (91.8 % of the grid) | 0 |
| `ex_basic_7_fault_parameters_a` | 458976 (91.8 %) | 0 |
| `ex_basic_7_fault_parameters_b` | 459430 (91.9 %) | 0 |
| `ex_basic_7_fault_parameters_c` | 453316 (90.7 %) | 0 |
| `ex_basic_7_fault_parameters_d` | 452038 (90.4 %) | 0 |

SC-010 (displacements): the tests pass. `gold_uncut_displacements_are_the_reference`
printed `compared 8 faults, skipped cases: []`. `gold_cut_displacements_are_the_reference`
printed `compared 5 faults`. The tests print no point count and no largest
difference; they assert the tolerance of SC-010 (1e-3 times the fault
displacement). So these two numbers are not recorded here.

## Limits of the proof (plan, "Gaps and limits")

- No Python reference exists for anisotropy rows after a solve, for the zero
  fields, or for the eigenvector branches of the normal (OP6).
- No golden case uses `points: true`, `fault_pitch` or `force_mesh_geometry:
  true`. Two small inline fixtures cover `points` with `fault_pitch` and
  `force_mesh_geometry`.
- SC-001 compares faulted foliation jobs with fault frames that Python solved,
  not with frames of the engine (OP4).
- SC-002 uses only the 6 named cases.
- Python has no gradient at some points of 2 SC-001 cases. No criterion
  compares a gradient with a reference.
- The Python references stop CG at `max(1e-8*norm(b), tol)` when a recipe gives
  no `rtol`. The engine keeps its relative rule. Fault members are badly
  conditioned.
- OP8: the 6 faults of `ex_advanced_1_map_with_faults` have no normal rows. The
  engine equals Python with the fallback rows x4 (390 ids differ with the
  stated difference 2).
- T030: for the `gold_cut_` ids the test also leaves out the points whose NaN
  status changes within one margin. The cause is the layer z=50, which lies on
  the `nconf = 0` contact plane, where solver noise (tol 1e-7) flips the NaN
  status. The compared points are 90.4 % to 91.9 % of the grid; the ids at the
  contact layer are not checked. No tolerance and no margin changed.
- The `gold_cut_` tests take about 5 minutes each (central differences over
  500000 points).

## Not run

- `maturin develop` was not run (`maturin` is not in `.venv`). The extension
  was rebuilt with `uv pip install --reinstall --no-deps
  ./packages/loop_model_core_py`, then `pytest tests/native/test_instruction_fixtures.py`
  ran (82 passed). The two long pytest commands ran after this rebuild.
- The second rerun of `tests/fault_evaluation` and `tests/native_model`, to
  find the cause of the flake of `test_fault_model_recipe_round_trip`, was
  stopped.
- The two long pytest commands ran at the same time (as in the baseline).

## Open minor review findings (from `run-state.json`)

1. W3 T008: the dip direction assertion in `test_instruction_fixtures.py`
   cannot fail (`or endswith dip_anisotropy`).
2. W3 T008: the anisotropy scale is only checked >0, not `min(step)/10`.
3. W3 T003: the `cg_tolerance` methods test covers fdi and pli, not p2.
4. W4: legacy dense CG calls in `loop_common_core` `interpolator.rs` (about
   2370, 2402, 2564, 3016) still use `tol`/`inner_tol`.
5. W7 T015: the fault centre mean filters NaN, then `pairwise_sum`;
   `np.nanmean` differs for more than 7 rows with NaN (`fault.rs` about 401).
6. W7 T015: the doc comment of `data_tables` in `rows.rs` is awkward.
7. W7 T015: a negative `settings.tol` is not rejected (`fault.rs` about 700).
8. W8 T017: stub `evaluate_fault_displacement` (replaced by T027).
9. W9 T020: `us1_a_cut_of_a_fault_stays_an_unsupported_event` is now blocked by
   the link, not by the cut.
10. W9 T018: the tolerance 5.0 of SC-008 in `update_fault.rs` is not explained.
11. W10 T019: `assert_blocks` does not check `report.blocked` for blocked
    faults; the failed-solve test relies on `maxiter:1` failing.
12. W12 T024: the `refresh_faults` steps default differs from `load.rs:552`
    (steps 0 or negative should be 10).
13. W12: Python `restore_through` also restores cutter faults and orders cut
    faults; Rust uses list order.
14. W13 T026: the fault `__0/__1/__2` grids are not checked for agreement in
    `model_from_fields`.
15. W13 T026: a duplicate name in the order would push a fault twice.
16. W13 T026: no tests for a `__2` Tet field, a NaN field, or a skipped
    `cut_by` fault.
17. W14 T018/T028: the SC-008 jump tolerance is 15 % of the throw (compensated
    by a Python-vertex check).
18. W14 T027: `evaluate_displacement` skips an unbuilt fault silently.
19. W14 T027: a non-stale foliation is not rebuilt if its fault was rebuilt in
    the same update but is not in the chain.
20. W15 T029: the `gold_cut` ids test ignores the value of
    `ColumnElement::Unconformity` (stricter, not weaker).
21. W15 T029: the `gold_cut` tests take about 5 minutes.
22. W16 T030: `refresh_faults` makes a new `Arc<Fault>` on every update for
    faults with cuts (cost only).
23. W16 T030: a fault lost by `apply_extents` stays in `fault_indices`.
24. W16 T029: the NaN-edge filter also removes the margin shell at the box
    faces.
25. W17 T034: the edited-displacement test uses the literal `1e-8*1000.0`.
26. W18 T035: the doc of `save_with_fields` (`api.rs:561`) says "stale
    foliation" only; the code also checks stale faults.

## Port onto spec 020 (2026-12-10)

Spec 019 is merged with `feat/020-geological-history` (recipe version 3, the
geological history). Merge commit: `71df6fa0`. Commits after the merge:
`b7690020`, `d63ab753`, `fdec4038`, `9dcd6ade`, `f36597b6`.

### What changed

- The history gives the faults of a group function (restore order: the
  younger fault first) and the cuts of a fault (from the erode events). A
  free feature keeps its declared `faults` and `cut_by`.
- A declared `cut_by` of a fault is a load error of spec 020. Thus the case
  "a fault cut by a source that is no foliation" (FR-008) cannot occur. The
  test `s3_a_fault_cut_by_a_source_that_is_no_foliation_is_blocked` is
  replaced by `s3_a_declared_cut_of_a_fault_is_a_load_error`.
- Each declared fault must have a fault event in the history. The hand
  recipes of the tests get fault events (`common::with_fault_events`).
- The blocked rule is one function, `blocked_features(recipe, seeds)`. It has
  the fault conditions of spec 019 and the blocked groups of spec 020.
- The load of solved fields repeats its pass until no more features load. A
  group function comes after the declared features in the build order, so a
  fault can come before its cut source (`b7690020`).
- The assembled solve of spec 020 now uses the `rtol` and `atol` stop rule of
  spec 019 (`9dcd6ade`). Before this fix,
  `cg_tolerance.rs::methods_accept_rtol_and_atol_and_stop_by_them` failed
  after the merge (PLI: 107 iterations with and without `rtol`). The test does
  not exist on the 020 branch, so it cannot fail there.
- OP10: the update report has a warning for 2 faults of one history level
  that intersect and have no stated relation (`faults`, `abuts` or `splays`).
  The warning is in `UpdateReport::warnings` (`d63ab753`). Tests:
  `op10_two_intersecting_faults_of_one_level_with_no_relation_give_a_warning`,
  `op10_two_faults_of_one_level_that_do_not_intersect_give_no_warning`.
- The golden tests load the version 3 recipe of the converter
  (`common::v3::v3_recipe`). No tolerance and no margin changed.
- The unit ids of the golden faulted cases use the changed references of
  spec 020 (table "Changed references" of
  `specs/020-geological-history/verification.md`):
  - `ex_advanced_1_map_with_faults`: the reference id -1 below the value 0 or
    with no value is the basement id 0 (304520 points). The reference id -1
    above the top boundary is the top unit id 11 (2150 points).
  - The 5 cut cases: the reference id -1 above the top boundary of the
    youngest group is its top unit id. A reference id with no unit in the
    history (the other -1 ids and the id 5 of `series4`) is not compared.
- 020 tests that expected a blocked fault now expect a built fault:
  `history_edit.rs` scenario 3, `unconformity.rs`
  `history_move_of_a_contact_changes_the_cut_of_a_fault_and_solves_only_its_foliation`
  (the new cut of the fault solves "base" again; the fault and "cover" do not
  solve).
- The Python load test T036 and the `NativeModel` binding are removed
  (spec 020 removed the binding).

### Test counts

| Command | Result |
|---|---|
| `cargo fmt --all --check` | pass |
| `cargo clippy --workspace --all-targets -- -D warnings` | pass |
| `cargo check --all-targets` in `packages/loop_model_core_py` | pass |
| `cargo test --workspace --release --no-fail-fast` | 1218 passed, 1 failed (known, OP8), 20 ignored (86 test binaries) |
| `python packages/loop_common_core/tools/check_layers.py` | pass (exit code 0) |

Compare: spec 019 before the port: 1046 passed, 1 failed (OP8), 18 ignored.
Spec 020: 1003 passed, 0 failed, 20 ignored (83 binaries). The only failure
is `gold_uncut_advanced_1_gives_the_reference_unit_ids`, with `390 of 464829
ids are different`. This is the same number as before the port (OP8). The
test does not exist on the 020 branch, thus it cannot fail there.

Golden ids after the port (`cargo test --release --test update_fault gold_
-- --nocapture`):

| Case | Compared | Differing |
|---|---|---|
| `ex_advanced_1_map_with_faults` | 464829 | 390 (OP8, as before) |
| `ex_basic_6_unconformities_and_faults` | 281116 (56.2 %) | 0 |
| `ex_basic_7_fault_parameters_a` | 281116 (56.2 %) | 0 |
| `ex_basic_7_fault_parameters_b` | 281404 (56.3 %) | 0 |
| `ex_basic_7_fault_parameters_c` | 279546 (55.9 %) | 0 |
| `ex_basic_7_fault_parameters_d` | 274998 (55.0 %) | 0 |

`gold_uncut_displacements_are_the_reference` (8 faults) and
`gold_cut_displacements_are_the_reference` (5 faults) pass.

### Open items

- OP8 stays open (390 ids of `ex_advanced_1_map_with_faults`).
- The gold cut cases compare 55 % to 56 % of the grid, not 90 % to 92 %. The
  points with the reference id of `series4` or with an other id -1 (about
  190000 for each case) have no unit in the version 3 history.
- The OP10 warning uses a grid of 16 x 16 x 16 cells. Two faults that meet
  only in a region smaller than one cell can give no warning. On
  `ex_advanced_1_map_with_faults` it gives 5 warnings (the 6 faults are in
  one level and have no relation).
- A fault that becomes blocked late (a NaN boundary of its cut) keeps its
  entry in the fault chain (review finding 23 is the same type of item).
- Version 3 cannot state a declared cut of a fault. A test of FR-008 for a
  cut by a source that is no foliation is not possible.
- The Python load of a faulted model (T036) is removed. No Python test loads
  a faulted model.
