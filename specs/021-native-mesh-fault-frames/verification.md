# Verification of spec 021

<!-- Written in ASD-STE100 Simplified Technical English. -->

Commit checked: `60d259c9` (HEAD of the worktree, branch
`feat/021-native-mesh-fault-frames`). Date: 2026-12-15. No code was changed for
this file. The base is `041f0e8d` (`baseline.md`). Rust commands ran in
`packages/loop_model_core` (and `packages/loop_model_core_py` for the check).
Python commands ran from the repository root with the worktree `.venv`
(Python 3.12, ruff 0.16.0). The logs are in the scratchpad of the session
(`t025/`), not in the repository.

Result in one line: there is no new failed Rust test that T018 does not
cover. The test `s4_values_on_a_shared_face_and_edge_come_from_a_sharing_element`
(SC-016) failed with `--features parallel`. It is fixed (see "New failure"). The 14
failed tests of `update_mesh_fault` are the `[!]` tests of T018. Python has no new failure
against `baseline.md`.

## Commands

| Command | Result |
|---|---|
| `cargo fmt --check` | pass |
| `cargo clippy --all-targets -- -D warnings` | pass |
| `cargo clippy --all-targets --features parallel -- -D warnings` | pass |
| `cargo test --release` (all targets except `update_mesh_fault`, with `--no-fail-fast`) | 866 passed, 1 failed (known, OP8), 6 ignored (39 result lines) |
| `cargo test --release --doc` | pass (0 doc tests) |
| `cargo test --release --features parallel --no-fail-fast` (all targets, with `update_mesh_fault`) | 891 passed, 16 failed, 6 ignored (41 result lines). The 16 failed: OP8 (1), `[!]` tests of T018 (14), SC-016 (1, new). `update_mesh_fault`: 25 passed, 15 failed, 3682 s. After the fix of SC-016 (rerun alone, see below) the counts are: 892 passed, 15 failed (OP8 (1), `[!]` tests of T018 (14)); `update_mesh_fault`: 26 passed, 14 failed. |
| `cargo test --release --features parallel --test update_mesh_fault s4_values_on_a_shared` (rerun) | fail again (85 s), same assertion |
| `cargo test --release --test update_mesh_fault s4_values_on_a_shared` (no `parallel`) | pass (55 s) |
| `cargo test --release --features parallel --test update_mesh_fault s4_values_on_a_shared_face_and_edge_come_from_a_sharing_element` (after the fix, rerun alone) | pass (1 passed, 16.27 s) |
| `cargo test --release --test update_mesh_fault s4_values_on_a_shared_face_and_edge_come_from_a_sharing_element` (after the fix, rerun alone) | pass (1 passed, 15.68 s) |
| `cargo check --all-targets` in `packages/loop_model_core_py` | pass |
| `python3 packages/loop_common_core/tools/check_layers.py` | pass (exit code 0) |
| `ruff check LoopStructural packages` | 50 errors (equal to baseline, 50) |
| `ruff check` on the 3 Python files of this spec | pass |
| `uvx black --check scripts/mesh_fault_times.py tests/native/make_mesh_fault_fixtures.py tests/native/test_mesh_fault_fixtures.py` | pass (3 files unchanged) |
| `pytest` | 32 failed, 3773 passed, 127 skipped, 117 deselected (25 min). The 32 names are the 32 names of `baseline.md`. |
| `pytest -m golden_slow` | 8 failed, 57 passed, 24 skipped, 7 xfailed, 2 xpassed, 3951 deselected (46 min). The 8 names are the 8 names of `baseline.md`. |

The Python files that this spec adds or changes since `041f0e8d` are
`scripts/mesh_fault_times.py`, `tests/native/make_mesh_fault_fixtures.py` and
`tests/native/test_mesh_fault_fixtures.py`.

The tests of `update_mesh_fault` without `parallel` are NOT run again at the end.
Their last runs are from wave 9: T018 run 4 and the run of the `s5_` group by the
orchestrator (commit `a8783bae`). The `s6_` tests ran in wave 10 (3 passed). In
this final run, only the parallel run of `update_mesh_fault` is new, and the
single test of SC-016 without `parallel`.

The known failed tests, by name:

- OP8 (base): `update_fault` `gold_uncut_advanced_1_gives_the_reference_unit_ids`,
  `390 of 464829 ids are different`. The same number as the baseline.
- The `[!]` tests of T018 (14), in `tests/update_mesh_fault.rs`. Each test and the
  T018 "Result" line that covers it:

| Failed test | T018 line |
|---|---|
| `s4_frame_an_fault_throw_pli_agrees_with_python` (c1 6.8e-15 against 1.2e-15, c2 2.04e-5 against 3.2e-7) | 1: SC-002 PLI c1/c2 |
| `s4_frame_ex_fault_1_pli_agrees_with_python` (c1 0.68 against 8.3e-3) | 1 |
| `s4_frame_ex_basic_7_pli_agrees_with_python` (c1 2.87e-7 against 2.6e-8) | 1 |
| `s4_frame_an_fault_tip_pli_agrees_with_python` | 2: an_fault_tip PLI `fault__2` NoConvergence |
| `s5_the_displacement_of_a_mesh_fault_is_the_python_displacement` | 2 |
| `s5_the_ids_of_a_model_with_a_mesh_fault_are_the_python_ids` | 2 |
| `s5_the_9_pairs_of_fault_and_foliation_methods_differ_by_the_throw` | 3: PLI geometry, the 9 pairs |
| `s5_a_mesh_fault_cut_by_an_unconformity_acts_only_where_the_cut_keeps_it` | 3: unconformity cut |
| `s5_a_foliation_that_is_cut_by_a_foliation_with_a_mesh_fault_follows_the_fault` | 3: cut by a foliation with a mesh fault |
| `s5_edit_the_displacement_of_a_mesh_fault_builds_only_its_user_and_not_its_frame` | 3: edit displacement |
| `s5_edit_the_steps_of_a_mesh_fault_builds_only_its_user` | 3: edit steps |
| `s5_edit_the_data_of_a_mesh_fault_builds_the_fault_and_its_user` | 3: edit data (NoConvergence `f__2`) |
| `s5_the_order_of_an_fdi_fault_and_a_pli_fault_is_the_order_of_the_list` | 4: order |
| `s5_a_mesh_fault_with_trace_anisotropy_1_has_a_gradient_across_the_trace` | 4: trace anisotropy 1 (NoConvergence `f__2`) |

The numbers of lines 1 for `ex_fault_1_fault_only` c1 and `ex_basic_7_fault_parameters_a`
c1 differ from the T018 numbers (0.51 and 1.29e-7 in T018; 0.68 and 2.87e-7 here).
The wave 9 numbers are from runs without `parallel`; this run has `parallel`. A
partial CG iterate changes with the order of the sums. The test and the cause are
the same. The `an_fault_throw` numbers are equal to those of T018. All c0, all P2
and every other coordinate pass.

## New failure

FIXED. `s4_values_on_a_shared_face_and_edge_come_from_a_sharing_element` (SC-016)
failed with `--features parallel` and passed without it. The test built
`an_fault_throw` PLI with 1 thread and with 4 threads (2 solves) and asserted that
the two lists are equal bit for bit. With `parallel` the lists differed by about
1e-9 (for example 0.03294618478610326 against 0.03294618479517826). The cause was
the order of the sums in the parallel solve, not the point location.

The managing session decided on 2026-12-15 to use option A: a change of the test
only. The test now solves once. It evaluates the points with the built engine (1
thread). It saves the solved fields, loads them with 4 threads and no solve, and
evaluates the same points. It asserts bit equality with `assert_same` (no
tolerance). The check that each value is the value of a sharing element is kept.
No source file changed. Results after the fix: pass with `--features parallel`
(16.27 s) and pass without `parallel` (15.68 s). Both were run alone.

## Requirements and tests

Test files are in `packages/loop_model_core/tests/`. "imf" is
`instructions_mesh_fault.rs`, "umf" is `update_mesh_fault.rs`, "iset" is
`instructions_settings.rs`, "ifault" is `instructions_fault.rs`.
"pass" is a pass in the run of this file. "fail [!]" is a `[!]` test of T018.

| Item | Tests | Result |
|---|---|---|
| FR-001 | imf `golden_*` (8 cases), `gauss4_gives_4_points_with_half_weight` | pass |
| FR-002 | imf `golden_*` (support: node count, element count, 3 nodes) | pass |
| FR-003 | imf `golden_*`, `gauss4_gives_4_points_with_half_weight`, `fdi_with_a_sample_rule_gives_an_error_with_the_name`; ifault `rules_fault_orthogonal_sample_rule_gives_an_error_with_the_name` | pass |
| FR-004 | imf `golden_*` (equal to Python, with the differences of spec 019 FR-002) | pass |
| FR-005 | imf `p2fold_gives_an_error_with_the_fault_and_the_method`, `a_method_list_fails_at_the_load_with_the_fault_name`; ifault `rules_fault_method_p2fold_gives_an_error_with_the_fault_and_the_method` (changed from the PLI and P2 test of spec 019) | pass |
| FR-006 | umf `s2_frame_coordinate_0_is_the_fault_feature`, `s2_frame_query_errors`, `s4_frame_*_p2_agrees_with_python` (4); `s4_frame_*_pli_agrees_with_python` (4) | P2: pass; PLI: fail [!] (c1 and c2 only, c0 passes) |
| FR-007 | umf `s5_the_9_pairs_of_fault_and_foliation_methods_differ_by_the_throw` | fail [!] (PLI parts) |
| FR-008 | umf `s5_a_mesh_fault_cut_by_an_unconformity_...` (fail [!]), `s5_a_mesh_fault_with_trace_anisotropy_1_...` (fail [!]), `s5_a_geometry_update_of_a_mesh_fault_...`, `s5_a_mesh_fault_with_a_cubic_profile_...`, `s5_2_independent_mesh_faults_...`, `s5_a_linked_mesh_fault_stays_blocked`, `s5_a_foliation_that_is_cut_by_a_foliation_with_a_mesh_fault_...` (fail [!]) | 4 pass, 3 fail [!] |
| FR-009 | umf `s5_edit_*` (7 tests) | `s5_edit_the_interpolator_type_...`, `s5_edit_the_profile_...`, `s5_edit_the_data_of_an_unfaulted_foliation_...` pass; data, displacement and steps fail [!] |
| FR-010 | iset: 20 tests with `fdi_`, `mesh_` and `mesh_fault_with_cgw_...` names | pass |
| FR-011 | iset (same tests); the golden tests of the next section | pass |
| FR-012 | umf `s6_a_saved_model_with_a_pli_fault_and_a_p2_fault_loads_with_no_solve_and_the_same_values`, `s6_a_fields_file_without_coordinate_2_...`, `s6_a_fields_file_with_a_grid_for_frame_0_and_a_mesh_for_frame_1_...` | pass |
| FR-013 | umf `s5_the_displacement_of_a_mesh_fault_is_the_python_displacement`, `s4_a_point_outside_the_mesh_has_displacement_0`, `s5_a_mesh_fault_with_a_cubic_profile_...` | the first fails [!]; the other 2 pass |
| FR-014 | all Rust tests run with no Python (see "FR-014") | pass |
| FR-015 | umf `s2_build_seconds_has_each_fault_coordinate`, `s4_build_seconds_has_each_coordinate_for_each_method`; `measurements.md` | pass |
| FR-016 | umf `s5_the_order_of_an_fdi_fault_and_a_pli_fault_is_the_order_of_the_list`, `s5_2_independent_mesh_faults_...` | order test fails [!]; the other passes |
| FR-017 | imf `two_faults_with_one_forced_box_share_the_mesh_and_the_points` | pass |
| SC-001 | imf `golden_an_fault_throw_pli`, `_p2`, `golden_an_fault_tip_pli`, `_p2`, `golden_ex_fault_1_fault_only_pli`, `_p2`, `golden_ex_basic_7_a_pli`, `_p2` (8 cases) | pass (8 of 8) |
| SC-002 | umf `s4_frame_*_agrees_with_python` (8 tests) | 4 P2 pass; 4 PLI fail [!] (see the table above) |
| SC-003 | umf `s5_the_ids_of_a_model_with_a_mesh_fault_are_the_python_ids` | fail [!] (an_fault_tip PLI NoConvergence; an_fault_throw PLI and P2: 0 of 4000 ids differ before the stop) |
| SC-004 | umf `s5_the_displacement_of_a_mesh_fault_is_the_python_displacement` | fail [!] (same stop) |
| SC-005 | umf `s5_the_9_pairs_of_fault_and_foliation_methods_differ_by_the_throw` | fail [!] |
| SC-006 | umf `s5_the_order_of_an_fdi_fault_and_a_pli_fault_is_the_order_of_the_list` | fail [!] |
| SC-007 | umf: cut (fail [!]), anisotropy (fail [!]), geometry update (pass), faulted base (fail [!]), cubic profile (pass), independent faults (pass), linked fault blocked (pass) | 4 pass, 3 fail [!] |
| SC-008 | umf `s5_edit_the_data_of_a_mesh_fault_...` (fail [!]), `s5_edit_the_interpolator_type_...` (pass), `s5_edit_the_displacement_...` (fail [!]), `s5_edit_the_data_of_an_unfaulted_foliation_...` (pass) | 2 pass, 2 fail [!] |
| SC-009 | umf `s6_a_saved_model_with_a_pli_fault_and_a_p2_fault_loads_with_no_solve_and_the_same_values` | pass |
| SC-010 | iset: `fdi_*` (9 tests), `mesh_*` (10 tests), `mesh_fault_with_cgw_fails_at_the_recipe_load`, with the 3 methods | pass |
| SC-011 | the golden tests of specs 017, 018 and 019 (next sections) | pass, except OP8 (base) |
| SC-012 | imf `gauss4_gives_4_points_with_half_weight` (PLI and P2), `fdi_with_a_sample_rule_gives_an_error_with_the_name` | pass |
| SC-013 | umf `s4_an_fault_throw_pli_builds_from_the_recipe_to_values_and_ids` | pass |
| SC-014 | umf `s4_build_seconds_has_each_coordinate_for_each_method`; `measurements.md` (11 of 12 case and method pairs) | pass |
| SC-015 | umf `s5_edit_a_failed_solve_of_a_mesh_fault_restores_the_model` | pass |
| SC-016 | umf `s4_values_on_a_shared_face_and_edge_come_from_a_sharing_element` | pass with and without `parallel` (fixed by option A, see "New failure") |
| SC-017 | imf `two_faults_with_one_forced_box_share_the_mesh_and_the_points` | pass |

Other tests that pass and belong to the spec: umf
`s4_the_instructions_of_a_mesh_fault_run_no_solve` (US1 scenario 3),
`s4_the_raw_data_fallback_of_a_mesh_fault_gives_a_warning`,
`s4_a_mesh_fault_with_no_coordinate_2_data_has_frame_2_zero`,
`s4_the_kept_orthogonal_rows_of_ex_fault_1_pli_are_the_python_points`.

## FR-011: the cases and their golden effect

The table is the table of plan D1. The "Result" column is the result of the
golden tests in this run.

| Case | Foliation before | Fault before | Both after | Golden effect | Result |
|---|---|---|---|---|---|
| Default `max_iter` | FDI `10 * grid nodes`; P2 `10 * mesh nodes`; PLI none | always `10 * grid nodes` | foliation rule | none: FDI faults keep `10 * grid nodes` | no golden result changed |
| `cgw` with FDI | error "not supported" | no key: recipe load error | no change (OP4) | none | no golden result changed |
| `ipw` with a mesh | error "not supported" | no mesh fault | error for a mesh fault too | none | no golden result changed |
| `nelements` not valid | "the setting nelements = v is not valid" | "the support (nelements = ...): ..." | foliation text | none (golden values are valid) | no golden result changed |
| `buffer` not valid | "the setting buffer = v is not valid" | no check | foliation text | none | no golden result changed |
| `regularisation` not valid | the value; not negative on a mesh with no `cgw` | the sum of the 3 values | each value, foliation rule | none | no golden result changed |
| Method not supported | "the method P2Fold is not supported" | "the setting interpolatortype = P2Fold is not supported for fault F" | foliation text; the error names the fault | none | no golden result changed |
| `cpw` to `ipw`, `tol`, `solver`, `position_tolerance`, `rtol`, `atol`, default `tol` | as now | same rule, same text | no change | none | no golden result changed |
| `orthogonal_sample_rule` | not a foliation key | error for each method | error for FDI only (FR-003) | none | no golden result changed |

Each golden case of specs 017, 018 and 019 and its effect (all tests in the
list passed in this run, except OP8):

| Spec | Golden tests (Rust) | Effect of FR-011 |
|---|---|---|
| 017 | `instructions.rs`: `golden_an_dipping_plane`, `golden_an_flat_layers`, `golden_ex_advanced_1_map_foliation`, `golden_ex_advanced_3_local_weights_a`, `golden_ex_basic_2_surface_modelling`, `golden_ex_fold_1_foliation`, `golden_rotated_box`, `golden_p2_job`, `golden_p2_builds`; `golden_pli.rs` `golden_case_builds_with_fdi_and_with_pli` | none |
| 018 | `instructions.rs`: `golden_cuts_an_erosional_unconformity_lower`, `_upper`, `golden_cuts_ex_advanced_1_map_processor_supergroup_0`, `golden_cuts_ex_basic_4_multiple_groups_strati`, `_strati2`, `golden_cuts_ex_basic_5_using_stratigraphic_column_strati`, `_strati2`; `unconformity.rs`: `golden_an_erosional_unconformity`, `golden_ex_basic_4_multiple_groups`, `golden_ex_basic_5_using_stratigraphic_column`, `golden_ex_advanced_1_map_processor` | none |
| 019 (instructions) | `instructions_fault.rs`: `golden_*` and `golden_support_*` for the 18 fault cases: `an_fault_throw`, `an_fault_tip`, `ex_advanced_1_fault_2997`, `_3496`, `_3498`, `_7439`, `_12647`, `_12658`, `ex_basic_6_unconformities_and_faults`, `ex_basic_7_a` to `_d`, `ex_fault_1_fault_only`, `ex_fault_3_default_displacement`, `ex_fault_3_drag_displacement`, `ex_fault_4_minor_axis_3`, `ex_fault_4_minor_axis_6` | none |
| 019 (solve) | `update_fault.rs`: `gold_uncut_displacements_are_the_reference`, `gold_cut_displacements_are_the_reference`, `gold_cut_cases_give_the_reference_unit_ids`, `gold_uncut_advanced_1_gives_the_reference_unit_ids` | none. The last one fails as in the baseline (OP8, 390 of 464829, same numbers) |

Result: each fault golden result that changed because of FR-011: none. For this
reason no golden result needed a new check against Python. The Rust results are
the same as in `baseline.md` (same pass list, same OP8 numbers).

## SC-011: comparison with `baseline.md`

- Rust: the same failure as the baseline (OP8) and no other failure outside
  `update_mesh_fault`. 866 passed here for all targets except `update_mesh_fault`;
  with the 25 passed of `update_mesh_fault`, 891 passed (baseline: 825 passed). The
  6 ignored tests are the same kind as in the baseline (slow and timed tests):
  `million_rows_bad_last_row`, `sc004_history_colour_edit_is_fast`,
  `golden_p2_builds_with_the_default_size`, `rules_million_rows`,
  `sc006_constraints_of_a_million_observations`, `sc006_lookup_overhead`.
- `pytest`: 32 failed, 3773 passed, 127 skipped (baseline: 32 failed, 3768 passed,
  127 skipped). The 32 failed names are the 32 names of `baseline.md` (the
  `NativeModel` binding of spec 020 is not in the extension). No new failure. 5 more
  tests pass than in the baseline.
- `pytest -m golden_slow`: 8 failed, 57 passed, 24 skipped, 7 xfailed, 2 xpassed
  (baseline: 8, 57, 24, 7, 2). The 8 failed names are the 8 of the baseline:
  `test_example_case_matches_reference` for `ex_basic_6_unconformities_and_faults`,
  `ex_basic_7_fault_parameters_a` to `_d`, `ex_fold_1_folded_foliation` and
  `ex_fold_3_p2_fold`, and `test_example_round_trip[fold_3_p2_fold]`. The 5 fault
  cases fail in the baseline and here for the same reason (the removed
  `NativeModel` binding of spec 020), so no Python golden result of a fault changed
  because of FR-011 and no new check against Python was needed. The
  other fault golden tests of the baseline table (round trips, `test_examples_011`,
  stage tests) are not in the failed list here, as in the baseline. No test
  of this list is new.
- `ruff check LoopStructural packages`: 50 errors, equal to the baseline.
- Layer check: pass, as in the baseline.

## FR-014

The Rust tests run with no Python. No Rust test of this package starts Python or
reads a Python module: the references are files in `tests/data/mesh_faults/`
(JSON and `.npz`) that `tests/native/make_mesh_fault_fixtures.py` made once.
SC-013 (`s4_an_fault_throw_pli_builds_from_the_recipe_to_values_and_ids`) builds a
PLI fault from the recipe to values and ids in Rust only. The `cargo` commands of
this file ran before the Python commands, one at a time, and they pass or fail with
no Python process.

## Cases that Python could not build (SC-001)

None. Python built all 8 reference cases (4 cases, PLI and P2). There is no
`.failed.json` file in `tests/data/mesh_faults/` and `measurements.md` has no
Python error ("Python builds all 12 cases"). Python stops at its iteration limit
with a warning for `an_fault_tip` PLI coordinate 2 (410.610 s) and builds; the
Rust build of this case stops with NoConvergence (see "Open items").

## Gaps and limits (plan)

- OP4: `cgw` is not a fault key. The edge case "cgw on an FDI fault gives the
  error of a foliation" is met only as "an error that names `cgw`" at the recipe
  load (iset `mesh_fault_with_cgw_fails_at_the_recipe_load`).
- No Python reference for a gradient of a mesh frame. No criterion compares a
  gradient.
- SC-017 uses 2 faults with `force_mesh_geometry: true`, so that the box is the
  same. A real fault box always depends on the geometry.
- The time of the restore through a mesh frame is not a gate. Each coordinate
  locates the point again in the mesh (3 searches for each frame read).
- The Python references of PLI are partial CG iterates for some coordinates (see
  open item (iii)). A comparison with them measures parity with Python, not
  accuracy of the solve.
- The references come from the Python path, not from the Python native jobs, so a
  defect of the Python mesh fault path is a defect of the reference (spec Risks).
- `scaled_stop` is accepted by `set_setting` before the caps check and is not in
  `caps.settings` (deviation accepted by the managing session, plan "Answers").
- The wave 9 results of `update_mesh_fault` without `parallel` are not run again
  (see "Not run").

## Open items

The managing session decided on 2026-12-15 to build the code as in option B (plan
"Answers"): PLI fault frames match Python and, like Python, do not displace on
small models. Python's coordinate 1 and 2 references stop at a relative residual
of about 0.15 to 0.21, so SC-002 measures parity with Python, not solve accuracy.

(i) PLI parity against displacement. A PLI fault frame that equals Python gives
no displacement on the small test models: the jump is 2.4e-6 against a throw of
100 (the 9 pairs: 9.6e-6 against 100; the unconformity cut: 9.5e-7; a foliation cut
by a foliation with a mesh fault: shift 0). Cause: coordinate 1 stops at 0
iterations, because `||S rhs||` is about 8.3e-8, which is less than `atol`. The
tests that show it are the `[!]` tests of T018 line 3. The decision belongs to
spec `029-pli-orthogonal-weight` (draft, built after spec 023), not to a
maintainer decision of this spec.

(ii) The element-size weight of the P1 orthogonal rows. The P1 orthogonal weight
`w` times the element size makes `||S rhs||` about equal to `atol` (item (i)).
Spec 029 gives one measure weight for the PLI and P2 element and face terms, new
PLI references, fixes the marked PLI tests and removes `scaled_stop`. Spec 021
keeps its code and its tests as they are.

(iii) The SC-002 floor for near-zero coordinates. SC-002 gives a limit of 1e-3 of
the range of a coordinate. For a coordinate whose reference is near zero the limit
is too small: `an_fault_throw` PLI c1 has values of about 1e-13 and a limit of
1.2e-15 (the difference is 6.8e-15); `ex_basic_7_fault_parameters_a` PLI c1 has
values of about 1e-5 and a limit of 2.6e-8 (2.87e-7 in this run). A floor for this
case is a change of the spec. The tolerance did not change (T018, run 3).

(iv) The solve cost. T018 numbers: `an_fault_throw` PLI c2 needs 5065 Rust
iterations against 4438 for Python. `an_fault_tip` PLI `fault__2` stops with
NoConvergence at the limit (550800 iterations, `||S r||` = 1.17e-4), where Python
stops at its limit with a warning and keeps the iterate. This one case fails 3
tests (`s4_frame_an_fault_tip_pli_agrees_with_python`, the displacement and ids
tests). The error stays (SC-015). `measurements.md` has the times: P2 is about 4
times the Python time (for example `ex_basic_7_fault_parameters_a` P2 c0: 2153 s
against 455 s), PLI c1 of `ex_fault_1_fault_only` is 525 s against 355 s. Spec 015
SC-004 (ratio 0.718) is not met.

(v) With `parallel`, the CG solve is not bit-reproducible across thread counts
(about 1e-9, another summation order). This is out of the scope of spec 021. The
solver does not change.

## Not run

- `update_mesh_fault` without `--features parallel` in this run. The last runs are
  from wave 9 (T018 run 4, and the orchestrator run of the `s5_` group, commit
  `a8783bae`), and the `s6_` tests ran in wave 10 (3 passed). Only the SC-016 test
  ran again without `parallel` (pass). This is "not rerun at the end without
  parallel".
- The 6 ignored Rust tests (slow or timed tests: 1 000 000 rows, timed checks,
  `golden_p2_builds_with_the_default_size`, about 18 minutes).
- `cargo clippy` and `cargo test` for the other crates of the workspace. This file
  uses the commands of the task list, which are for `packages/loop_model_core` and
  `packages/loop_model_core_py`.
- `maturin develop` and a rebuild of the Python extension. The extension has no
  `NativeModel` (spec 020), so the 32 failed names of `pytest` are the base.
- No run measured the speed. `measurements.md` is from T023.
