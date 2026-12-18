# Verification of spec 024

<!-- Written in ASD-STE100 Simplified Technical English. -->

Commit checked: `e338722d` (the merge of the final commit `40fdb604` of spec 029 into
`feat/024-native-splay-fault`). Date: 2026-12-17. The base is `79c3b94d` (`baseline.md`).
All results below come from this commit. Rust commands ran in `packages/loop_model_core`
(and in `packages/loop_interpolation_core` and `packages/loop_model_core_py` where the
row says so). Python commands ran from the repository root with the `.venv` of this
worktree. The two binding packages (`loop-model-core`, `loop-interpolation-core`) were built
again from this worktree before the Python runs (`direct_url.json` names this worktree
path); `uv.lock` was restored with `git checkout uv.lock`.

Result in one line: there is no new failed test and no new ruff error against
`baseline.md`. Rust has 1 failed test (OP8, known). `pytest` has the same 29 base failures.
`pytest -m golden_slow` has 7 of the 8 base failures (the eighth now passes or is marked
insensitive by spec 029).

## Commands

| Command | Result |
|---|---|
| `cargo fmt --check` | pass |
| `cargo clippy --all-targets -- -D warnings` | pass |
| `cargo clippy --all-targets --features parallel -- -D warnings` | pass |
| `cargo test --release --no-fail-fast --lib` and one `--test <name>` for each of the 45 files of `tests/*.rs` except `update_mesh_fault` | 1007 passed, 1 failed, 10 ignored (46 result lines, 15 min) |
| the same with `--features parallel` | 1007 passed, 1 failed (the same 1), 10 ignored (14 min) |
| `cargo test --release --no-fail-fast --features parallel --test update_mesh_fault` | 36 passed, 0 failed, 7 ignored (13 min; the same as spec 029) |
| `cargo test --release --test mesh_fold --test mesh_constraints --test mesh_measure_weights --test mesh_pli_parity --test mesh_p2_parity --test mesh_overrides` (`packages/loop_interpolation_core`) | 64 passed, 0 failed (spec 029 counts: 10, 30, 5, 4, 4, 10 plus `mesh_overrides`; all pass) |
| `cargo check --all-targets` (`packages/loop_model_core_py`) | pass |
| `python3 packages/loop_common_core/tools/check_layers.py` (run with `.venv/bin/python`) | pass (exit code 0) |
| `ruff check LoopStructural packages` | 50 errors (8 fixable). Base: 50 errors. No new error. |
| `black --check tests/native/make_instruction_fixtures.py` | pass (1 file unchanged) |
| `pytest` | 29 failed, 3788 passed, 127 skipped, 117 deselected (19 min) |
| `pytest -m golden_slow` | 7 failed, 57 passed, 24 skipped, 8 xfailed, 2 xpassed, 3963 deselected (39 min) |

Notes on the counts:

- The Rust target count in `baseline.md` is 43 test files plus `--lib`. This run uses 45 files
  (`golden_splay_fault` and `update_splay_fault` are new).
- The `update_mesh_fault` run in `baseline.md` was not run there. Spec 029 `verification.md`
  gives 36 passed and 7 ignored; this run gives the same.
- Running `tests/native/test_instruction_fixtures.py` wrote the stray file
  `packages/loop_model_core/tests/data/instructions/ex_fault_1_fault_only__faults.fields.npz`.
  It was deleted after `pytest`. `git status` shows no change except this file
  `verification.md`.

### The 1 failed Rust test (serial and `parallel`, the same)

- `update_fault` `gold_uncut_advanced_1_gives_the_reference_unit_ids` (390 of 464829 ids are
  different): OP8, known, in the base.

The second base failure, `update_fault` `s3_a_faulted_foliation_differs_by_the_throw_across_the_fault`,
passes now. Cause: spec 029 (merged). Its PLI orthogonal weight gives a throw that agrees. Spec 029
also split the P2 part into the test `s3_a_faulted_foliation_differs_by_the_throw_across_the_fault_p2`,
which it parked (ignored). This is not a change of spec 024.

### The 10 ignored Rust tests (serial and `parallel`, the same)

| Test | File | Reason |
|---|---|---|
| `s3_foliation_p2_has_the_restore_order_and_the_horizons` | `update_splay_fault.rs` | "P2 mesh fault solves parked; see the P2 speed spec" (spec 024; user decision through the managing session) |
| `s3_s_p2_and_m_pli_hold_the_splay` | `update_splay_fault.rs` | the same |
| `s3_s_fdi_and_m_p2_hold_the_splay` | `update_splay_fault.rs` | the same |
| `s3_a_faulted_foliation_differs_by_the_throw_across_the_fault_p2` | `update_fault.rs` | spec 029: fails at 029 (jump 99.98 vs throw 100, limit 1e-2); parked with the slow P2 solves |
| `golden_p2_builds_with_the_default_size` | | base: slow, about 18 minutes in release |
| `million_rows_bad_last_row` | | base: writes and reads 1 000 000 rows |
| `rules_million_rows` | | base: 1 000 000 rows |
| `sc004_history_colour_edit_is_fast` | | base: timed test |
| `sc006_constraints_of_a_million_observations` | | base: timed test |
| `sc006_lookup_overhead` | | base: timed test |

`update_mesh_fault` has 7 more ignored tests, all P2 and parked by spec 029 (the same 7 as in
its `verification.md`): `s4_frame_an_fault_throw_p2_agrees_with_python`,
`s4_frame_an_fault_tip_p2_agrees_with_python`, `s4_frame_ex_basic_7_p2_agrees_with_python`,
`s4_frame_ex_fault_1_p2_agrees_with_python`,
`s5_a_mesh_fault_with_trace_anisotropy_1_has_a_gradient_across_the_trace_p2`,
`s5_the_displacement_of_a_mesh_fault_is_the_python_displacement_p2`,
`s5_the_ids_of_a_model_with_a_mesh_fault_are_the_python_ids_p2`.

The 3 P2 splay tests are the only P2 tests of this spec. Thus FR-010 and SC-006 are tested for
splay and main fault of the methods FDI and PLI, and not for P2 (see "What was not run").

## Comparison with `baseline.md`

| Item | Base | Now | Change |
|---|---|---|---|
| Rust, all targets except `update_mesh_fault` | 967 passed, 2 failed, 6 ignored | 1007 passed, 1 failed, 10 ignored | +40 passed (the new tests of this spec and of spec 029, less the removed tests of T003); -1 failed (spec 029, see above); +4 ignored (3 splay P2 tests of this spec, 1 P2 test of spec 029) |
| Rust, the same with `parallel` | 967 / 2 / 6 | 1007 / 1 / 10 | as above |
| `update_mesh_fault` (`parallel`) | not run | 36 passed, 7 ignored | as spec 029 |
| ruff | 50 errors | 50 errors | none |
| `pytest` | 29 failed, 3786 passed | 29 failed, 3788 passed | none failed; +2 passed (tests of `tests/native/` that T016 touched; not itemised) |
| `pytest -m golden_slow` | 8 failed, 57 passed, 7 xfailed | 7 failed, 57 passed, 8 xfailed | -1 failed, +1 xfailed (spec 029, see below) |

The 29 failed names of `pytest` are the 29 names of `baseline.md` (6 in `test_native_faults.py`,
11 in `test_native_field.py`, 9 in `test_native_safety.py`, 1 each in
`tests/native_build/test_problem_inputs.py`, `tests/unit/modelling/test_diagnostics_frames.py` and
`tests/unit/modelling/test_native_fault_frame.py`). The cause is the same as in the base: no
`NativeModel` binding.

The 7 failed names of `pytest -m golden_slow` are 7 of the 8 names of `baseline.md`:
`tests/integration/test_recipe_examples.py::test_example_round_trip[fold_3_p2_fold]` and, in
`tests/model_golden/test_example_cases.py::test_example_case_matches_reference`,
`ex_basic_6_unconformities_and_faults`, `ex_basic_7_fault_parameters_a`, `_b`, `_c`, `_d`
and `ex_fold_3_p2_fold`. The eighth base name,
`test_regularisation_sensitivity.py::test_regularisation_x10_fails[ex_fold_1_folded_foliation]`,
does not fail now: spec 029 (decision of its managing session, 2026-12-17) marks
`ex_fold_1_folded_foliation` as insensitive (`xfail`), so it adds the 8th `xfailed` item. This
change comes from spec 029, not from spec 024.

Golden tests of specs 017 to 023 and 029: no golden test of these specs changed its result
against `baseline.md`, except the changes that spec 029 states in its own `verification.md`.
Each Rust golden test passes (`golden_pli`, `instructions_fault`, `golden_abutting_fault`, the
`update_*` golden tests), except OP8 above. The `ex_fold_*` model golden cases: 029 regenerated
the goldens of `ex_fold_1_foliation` and `ex_fold_1_folded_foliation`, and both pass here.
`ex_fold_3_p2_fold` keeps its base failure with no change (a P2 fold, as in spec 029). Spec 024
has no code that touches a fold, so all changes of fold results come from the merge of spec 029.

## Tests that T003 changed

T003 changed the tests that used `splays` as a blocking link (commit `2a6cdf69`; `splays` now does
not block, `regions` still blocks). Each one now uses a `regions` entry
(`{"kind":"positive","feature":...}`) in place of `splays`, and each one passes:

| File | Change |
|---|---|
| `tests/instructions.rs` | 3 tests: the blocked-link fault `lf`, `f` and `north_fault` use `regions` in place of `splays` |
| `tests/solved_fields.rs` | `LINKED_FAULT` uses `regions` |
| `tests/unconformity.rs` | 2 tests: `fault_with("f", ...)` uses `regions` |
| `tests/update_fault.rs` | the list of links of the blocked test has 1 entry (`regions`), the `splays` entry is removed; the second use of the link (line 2418) uses `regions` |
| `tests/update_foliation.rs` | `fault_with("f", ...)` uses `regions` |
| `tests/update_abutting_fault.rs` | the abut test with a link `E` uses `regions`; the test `s3_a_splay_stays_blocked` is removed (a splay does not block now, see FR-003) |
| `tests/update_faulted_fault.rs` | `s3_a_faulted_fault_that_splays_stays_blocked` is renamed `s3_a_faulted_fault_with_a_region_stays_blocked`; it now repeats `s3_a_faulted_fault_that_has_regions_stays_blocked` (a duplicate, kept to keep the history; the maintainer can remove it); the third-fault test uses `regions` for `B` |
| `tests/model_build.rs` | 2 `Equality` literals get `host_name: "host".into()` |
| `tests/impact.rs` | 2 new tests (see SC-005) |

`tests/impact.rs` line 262 and line 568 (`fault("s", json!({"splays": ["h"]}))`) are not
changed: they use `splays` for the impact only.

## Requirement coverage

Test files: `us` = `tests/update_splay_fault.rs`, `gs` = `tests/golden_splay_fault.rs`,
`if` = `tests/instructions_fault.rs`, `im` = `tests/impact.rs`. Each test passes, except the 3
tests marked `[ign]` (ignored, P2 parked).

| Item | Tests |
|---|---|
| FR-001 | us `s2_the_splay_entry_has_the_scale_the_weight_and_the_points`; gs `splay_entry_is_the_reference` |
| FR-002 | gs `splay_entry_is_the_reference` (the junction value, the side, the region nodes, the scale, the weight, the rows); if `golden_support_an_fault_splay_fault_a`, `golden_an_fault_splay_fault_a`, `golden_support_an_fault_splay_fault_b`, `golden_an_fault_splay_fault_b`; us `s3_a_splay_with_no_value_0_point_gives_one_warning` (difference 1) |
| FR-003 | us `s1_a_splay_blocks_no_fault`, `s1_a_blocked_main_fault_blocks_the_splay`; the T003 tests (see above) |
| FR-004 | us `s3_the_built_list_has_m_before_s`, `s3_a_splay_of_a_splay_is_built_after_its_main_fault`, `s2_a_stale_main_fault_gives_not_built`; gs `update_builds_the_host_first` |
| FR-005 | us `s3_a_splay_with_no_value_0_point_gives_one_warning`, `s3_the_other_side_of_the_junction_gives_low_side_false` (the side) |
| FR-006 | us `s3_the_count_of_region_nodes_with_no_m_value_is_dropped`, `s3_a_splay_from_2_main_faults_has_2_entries` |
| FR-007 | us `s3_foliation_fdi_has_the_restore_order_and_the_horizons`, `s3_foliation_pli_has_the_restore_order_and_the_horizons`, `s3_foliation_p2_has_the_restore_order_and_the_horizons` `[ign]`; gs `splay_ids_and_displacements_are_the_reference` |
| FR-008 | gs `splay_ids_and_displacements_are_the_reference`, `splay_values_follow_the_host_in_the_region`; us `s3_a_displaced_splay_keeps_its_surface_points_as_given`, `s3_a_splay_that_abuts_its_main_fault_keeps_the_mask_and_the_splay` |
| FR-009 | us `s4_data_of_m_solves_m_s_and_f`, `s4_a_setting_of_m_solves_m_s_and_f`, `s4_a_geometry_update_of_m_solves_m_s_and_f`, `s4_a_cut_of_m_changes_only_the_extent_of_m`, `s4_the_displacement_of_m_does_not_solve_s`, `s4_the_profile_of_m_does_not_solve_s`, `s4_the_steps_of_m_do_not_solve_s`, `s4_data_of_s_solves_s_and_f_only`, `s4_a_setting_of_s_solves_s_and_f_only`, `s4_a_removed_and_added_splay_relationship_solves_s_and_f`; im `impact_splay_gives_the_target_a_new_solve`, `impact_extent_change_of_a_splay_host_gives_its_users_a_new_solve`, `impact_displacement_of_a_splay_host_gives_no_splay_solve` |
| FR-010 | us `s3_s_pli_and_m_fdi_hold_the_splay`, `s3_foliation_pli_has_the_restore_order_and_the_horizons` (PLI); FDI in all other tests and in gs; `s3_s_p2_and_m_pli_hold_the_splay` `[ign]`, `s3_s_fdi_and_m_p2_hold_the_splay` `[ign]` (P2) |
| FR-011 | us `s5_a_saved_model_with_a_splay_loads_with_no_solve_and_the_same_values`, `s5_a_fields_file_without_the_main_fault_leaves_s_and_f_stale` |
| FR-012 | all Rust tests above run with no Python |
| FR-013 | gs `splay_entry_is_the_reference` (default region: the same as Python); if the 4 `an_fault_splay` rows |
| FR-014 | us `s2_no_major_axis_is_an_error` |
| SC-001 | if `golden_support_an_fault_splay_fault_a`, `golden_an_fault_splay_fault_a`, `golden_support_an_fault_splay_fault_b`, `golden_an_fault_splay_fault_b`; gs `splay_entry_is_the_reference` (junction value, side, region nodes, scale, weight, rows; value-0 rows of `data` equal Python `builders[0].data`: 45 points at 1e-9) |
| SC-002 | gs `splay_trace_is_the_analytic_line` |
| SC-003 | gs `splay_ids_and_displacements_are_the_reference` (unit ids) |
| SC-004 | gs `splay_ids_and_displacements_are_the_reference` (displacements) |
| SC-005 | us the 10 `s4_` tests above (main fault data: 3 solved features; splay data: 2 solved features); im the 3 `impact_*splay*` tests |
| SC-006 | us `s3_the_other_side_of_the_junction_gives_low_side_false`, `s3_a_splay_with_no_value_0_point_gives_one_warning`, `s3_s_pli_and_m_fdi_hold_the_splay` (PLI), `s2_no_major_axis_is_an_error`; the P2 splay: `s3_s_p2_and_m_pli_hold_the_splay` `[ign]`, `s3_s_fdi_and_m_p2_hold_the_splay` `[ign]` |
| SC-007 | us `s5_a_saved_model_with_a_splay_loads_with_no_solve_and_the_same_values` |
| SC-008 | gs `update_builds_the_host_first`, `splay_ids_and_displacements_are_the_reference` (recipe to values, no Python) |
| SC-009 | gs `splay_values_follow_the_host_in_the_region` (see the open point on the tolerance) |

## "Not verified" items of the plan

1. The value-0 rows of `data` after `geometry_rows` are the value-0 rows of Python
   `builders[0].data`: verified. The test of SC-001 (gs `splay_entry_is_the_reference`) compares 45
   points at 1e-9.
2. `make_instruction_fixtures.py` writes `an_fault_splay` with no change of its fault code: NOT true.
   `_fault_reference` needs the host of a splay. The managing session approved one change in
   `make_instruction_fixtures.py` only (T016): it passes `pending` for each host of
   `builders[0]._equality_constraints`, only when the fault has splays. No production Python code
   changed. `black --check` passes on this file.
3. A fault with a `regions` entry still loads in each changed D1 test: verified. Each T003 test
   passes.

## Gaps and limits of the plan

- OP1: the spec edge case says "restored" points. The engine copies Python: the value-0 points
  as given, not restored. The maintainer corrected the spec edge case. Test: us
  `s3_a_displaced_splay_keeps_its_surface_points_as_given`.
- OP3: a displacement edit of a fault that the main fault abuts still solves the splay again
  (conservative): an abut raises the main fault out of the "displacement only" set. Test: none for
  this limit. T013 recorded it as known.
- OP6: no row count in the report for a region with all the nodes or none. The test of the edge
  case checks the count of `dropped` (FR-006) and the values of SC-009.
- With 2 main faults, the FR-006 count of a job is one sum, not one count for each main fault
  (Python keeps one count for each). Test: us `s3_a_splay_from_2_main_faults_has_2_entries` checks
  the entries, and the count is the sum.
- US4 (PLI and P2 splays) has stated checks only. There is no Python reference for a PLI splay or a
  P2 splay. The PLI check passes; the 2 P2 checks are ignored (parked).

## Answers to OP1 to OP6 (plan.md "Answers")

| OP | Answer (maintainer, 2026-12-16) | Where it is tested or used |
|---|---|---|
| OP1 | Copy Python: the value-0 points as given, not restored. The spec edge case is corrected. | us `s3_a_displaced_splay_keeps_its_surface_points_as_given`; gs `splay_entry_is_the_reference` |
| OP2 | The default applies: the FR-006 count is in `SolveReport::dropped` of the job `<splay>__0`, as `DroppedCount { constraint: "equality", count }`. | us `s3_the_count_of_region_nodes_with_no_m_value_is_dropped` |
| OP3 | The default applies: `propagate` ignores a main fault that has only a direct displacement, profile or steps effect. Limit above. | us `s4_the_displacement_of_m_does_not_solve_s`, `s4_the_profile_of_m_does_not_solve_s`, `s4_the_steps_of_m_do_not_solve_s`, `s4_a_cut_of_m_changes_only_the_extent_of_m`; im `impact_displacement_of_a_splay_host_gives_no_splay_solve` |
| OP4 | The default applies: no new reason text. A splay with a blocked main fault is in `not_built_events`. | us `s1_a_blocked_main_fault_blocks_the_splay` |
| OP5 | The default applies: a splay whose main fault is not loaded stays stale. | us `s5_a_fields_file_without_the_main_fault_leaves_s_and_f_stale` |
| OP6 | No row count. The spec edge case asks only for the FR-006 count. | us `s3_the_count_of_region_nodes_with_no_m_value_is_dropped` |

## Decisions and deviations (`run-state.json` "decisions")

- T016: the plan "Not verified" item 2 was false (see above). The managing session approved the
  `pending` change in `make_instruction_fixtures.py`, and the new `FAULT_CASES` entry that breaks
  the count assert of `test_there_is_one_file_for_each_fault` (15 to 16): the managing session
  approved the change of `tests/native/test_instruction_fixtures.py` (the count and what the test
  needs for `an_fault_splay` only).
- T017: the instruction golden rows do not compare `equality`, so the `fault_b` rows pass after T004
  alone. T018 checks the splay entry.
- T017 (fields loading): after T008 a splay needs a built main fault. So the instruction rows of
  `fault_b` load the case with `an_fault_splay__faults.fields.npz` (`CaseFolder`) when the fault has
  splays. This is an error of the plan.
- T009: the FR-006 test uses an abut of `M` on a fault `B` (y = 200) in place of `cut_by`: a cut
  makes all 3 frame members NaN, so the extent is NaN and no region node is dropped. The failed-solve
  test uses `maxiter` 1 (`NoConvergence S__0`) in place of a failing factory. 3 P2 tests are ignored
  (listed above).
- T012: a fault cannot take `cut_by` (the history derives it). The cut row uses an `erode` contact
  and a unit of group `H` after `M` and `S`, and the edit removes the contact
  (`HistoryEdit::Remove`).
- T006: no public chain index; the test asserts `host == 0` (history `M` then `S`). No
  `PanicFactory`: `Model::fault_instructions` takes no factory, and the read after `update` runs no
  solve.
- Format: `rustfmt` uses `--edition 2024` (the workspace edition); edition 2021 reorders imports.
  `cargo fmt --check` passes.
- Merge of spec 029 (managing session): the final commit of `feat/029-pli-orthogonal-weight` is in
  this branch (`e338722d`). The numbers of this file come from the merged commit.

## Open points for the maintainer

1. SC-009 tolerance. The limit is 1e-3 times 1000 = 1.0. The fault frame values are about 0.005 per
   unit length. A scratch check of the end review gave max |S0 - 1.25 * M0| = 1.47 with no splay rows
   and 5.4e-7 with them. So the check fails with no rows, but with a small margin; a limit that is
   relative to the frame values is stronger. The tolerance was not changed.
2. OP3 limit: a displacement edit of a fault that the main fault abuts still solves the splay.
3. The test `s3_a_faulted_fault_with_a_region_stays_blocked` repeats
   `s3_a_faulted_fault_that_has_regions_stays_blocked` (T003 rename).

## Pass rule

No new failed test and no new ruff error against `baseline.md`: pass. Failed tests now are
subsets of the base failures (1 of the 2 Rust tests, 29 of 29 `pytest` names, 7 of 8 `golden_slow`
names). Ruff has 50 errors, as in the base.

## What was not run

- Doc tests (`cargo test --doc`), as in the base.
- The 10 ignored Rust tests above, in particular the 3 P2 splay tests and the 7 P2 tests of
  `update_mesh_fault` (`-- --ignored` was not used).
- The P2 splay (FR-010, SC-006): no check ran. There is no Python reference for a PLI splay or a P2
  splay (limit above).
- `cargo test` with `--features parallel` for `packages/loop_interpolation_core`, and `cargo test`
  in the other packages (`loop_common_core`, the `_py` and `_wasm` packages): not run. `loop_model_core_py`
  has `cargo check --all-targets` only.
- `pytest packages/...` (the package tests of `packages/loop_interpolation` and others) outside
  the `testpaths` of `pyproject.toml` (`tests`): not run.
