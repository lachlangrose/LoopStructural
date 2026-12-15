# Verification of spec 022

<!-- Written in ASD-STE100 Simplified Technical English. -->

Commit checked: `4c1fd193` (the end review fix, on branch
`feat/022-native-faulted-fault`) for all Rust commands. The Python commands ran at
`5b103a4a` (see "Not run"). Dates: 2026-12-15 and 2026-12-16. No code was changed
for this file. The base is `171ecb5c` (`baseline.md`). Rust commands ran in
`packages/loop_model_core` (and `packages/loop_model_core_py` for the check).
Python commands ran from the repository root with the worktree `.venv`.

Result in one line: there is no new failed test and no new ruff error against
`baseline.md`. Two Rust tests fail in the run. One is the known failure OP8 (base).
The other is the `[!]` PLI test of T013 (SC-009, PLI part), which waits for spec 029.

## Commands

| Command | Result |
|---|---|
| `cargo fmt --check` (`packages/loop_model_core`) | pass |
| `cargo clippy --release --all-targets -- -D warnings` | pass |
| `cargo clippy --release --all-targets --features parallel -- -D warnings` | pass |
| `cargo check --all-targets` (`packages/loop_model_core_py`) | pass |
| `cargo test --release --no-fail-fast` (all targets except `update_mesh_fault`; 42 result lines, with the new targets `history_displaces`, `update_faulted_fault`, `instructions_faulted_fault`) | 919 passed, 2 failed, 6 ignored (about 13 min) |
| `cargo test --release --no-fail-fast --features parallel` (same targets) | 919 passed, 2 failed (the same 2), 6 ignored (about 13 min) |
| `cargo test --release --features parallel --test update_mesh_fault` | 26 passed, 14 failed (56 min). The 14 failed tests are the 14 `[!]` tests of spec 021 T018 (PLI weights, spec 029), the same as the baseline. At `5b103a4a` the result was 25 passed, 15 failed; see "Spec 019 tests that T011 changed" for the spec 021 test that this spec changed. |
| `python3 packages/loop_common_core/tools/check_layers.py` | pass (exit code 0) |
| `ruff check LoopStructural packages` | 50 errors (baseline: 50, no new error) |
| `ruff format --check` on `tests/native/make_faulted_fault_fixtures.py` and `tests/native/test_faulted_fault_fixtures.py` | pass (used in place of `black`, see "Not run") |
| `pytest` | 32 failed, 3778 passed, 127 skipped, 117 deselected (17 min). The 32 names are the 32 names of `baseline.md`. 3778 - 3773 = 5 new passes: the 5 tests of `tests/native/test_faulted_fault_fixtures.py`. |
| `pytest -m golden_slow` | 8 failed, 57 passed, 24 skipped, 7 xfailed, 2 xpassed, 3956 deselected (57 min). The 8 names are the 8 names of `baseline.md`. |

The 2 failed Rust tests (both runs):

- `update_fault` `gold_uncut_advanced_1_gives_the_reference_unit_ids`: OP8, known, in
  the baseline.
- `update_faulted_fault` `s4_crossing_faults_of_pli_give_the_foliation_of_the_grid_method`:
  the `[!]` test of T013. `update` gives `NoConvergence { feature: "A__2" }`. The
  cause is the element-size weight of the PLI orthogonal rows
  (`specs/029-pli-orthogonal-weight`, the same cause as the spec 021 T018 `[!]`
  tests). No tolerance and no stop rule changed.

Other facts of the runs:

- The test of SC-014 (65 faults) passes in about 360 s.
- With `--features parallel`, the CG results differ by about 1e-9 between thread
  counts (known, spec 021 open item (v)). No test of this spec asserts bit equality
  across thread counts.
- The counts are 919 passed in both runs. The baseline has 866 passed and 1 failed
  for the same targets. The new targets add 53 passed tests (52, and 1 test of the
  end review fix) and the 1 new failed test. 866 + 53 = 919.

## Requirements and tests

Test files are in `packages/loop_model_core/tests/`. "hd" is
`history_displaces.rs`, "uff" is `update_faulted_fault.rs`, "iff" is
`instructions_faulted_fault.rs`. "closure" is the `tests` module of
`src/history/closure.rs`. "resolve" is the `tests` module of
`src/history/resolve.rs`. "py" is `tests/native/test_faulted_fault_fixtures.py`
(at the repository root). "pass" is a pass in the run of this file. The `s4_`
to `s6_` names are shortened with `...` where the name is long; the full name is in
the file.

| Item | Tests | Result |
|---|---|---|
| FR-001 | uff `s4_a_faulted_fault_is_built_after_its_displacing_fault`, `s3_instructions_after_the_update_have_the_chain_order` | pass |
| FR-002 | uff `s4_a_faulted_fault_is_built_after_its_displacing_fault` (`built` order), `s4_a_chain_of_one_level_has_the_closure_as_cutters` | pass |
| FR-003 | uff `s3_instructions_after_the_update_have_the_chain_order` (the geometry equals the geometry with no `faults`); iff `sc001_instructions_equal_the_reference` | pass |
| FR-004 | iff `sc001_instructions_equal_the_reference` (`support` and `support_unfaulted`); the OP1 answer below | pass |
| FR-005 | closure `the_closure_of_a_chain_follows_each_fault_and_puts_the_displacing_fault_first`, `a_chain_of_3_faults_restores_a_point_of_a_through_c_then_b_then_a`; uff `s4_a_chain_of_one_level_has_the_closure_as_cutters`, `s4_the_instructions_of_a_foliation_use_the_closure` (end review fix) | pass |
| FR-006 | uff `s4_the_slot_feature_of_a_fault_is_restored_through_its_cutters`, `s4_the_displacement_of_a_faulted_fault_is_a_part_of_the_sum` | pass |
| FR-007 | uff `s3_instructions_before_the_update_name_the_displacing_fault` | pass |
| FR-008 | uff `s4_crossing_faults_of_fdi_and_p2_give_the_foliation_of_the_grid_method`, `s4_crossing_faults_of_pli_give_the_foliation_of_the_grid_method` | FDI and P2: pass; PLI: fail [!] |
| FR-009 | hd `sc010_older_fault_displacing_a_younger_fault_is_an_error`, `sc010_two_faults_of_one_level_are_accepted`, `sc015_edit_that_breaks_the_level_rule_fails`; resolve `relations_error_displaces_a_fault_of_a_later_level`, `relations_displaces_a_fault_of_the_same_level_is_accepted` | pass |
| FR-010 | uff `s5_an_edit_of_the_data_of_the_displacing_fault_builds_the_whole_chain`, `s5_a_setting_edit_of_the_displacing_fault_builds_the_whole_chain`, `s5_a_geometry_updates_edit_of_the_displacing_fault_builds_the_whole_chain` | pass |
| FR-011 | uff `s5_a_displacement_edit_of_the_displacing_fault_builds_its_users`, `s5_a_profile_edit_of_the_displacing_fault_builds_its_users`, `s5_a_steps_edit_of_the_displacing_fault_builds_its_users` | pass |
| FR-012 | uff `s5_an_edit_of_the_data_of_the_faulted_fault_does_not_build_the_displacing_fault` | pass |
| FR-013 | hd `sc015_edit_that_breaks_the_level_rule_fails`, `sc015_edit_that_makes_a_cycle_fails`; uff `s5_the_relationship_of_a_faulted_fault_adds_and_removes_its_build` | pass |
| FR-014 | uff `s5_check` (used by each `s5_` test: stale list and impact report), `s5_an_edit_of_the_data_of_the_first_fault_of_a_chain_builds_the_chain`, `s5_a_failed_solve_of_a_faulted_fault_restores_the_model` | pass |
| FR-015 | uff `s6_a_saved_model_with_a_faulted_fault_loads_with_no_solve_and_the_same_values`, `s6_a_fields_file_without_the_fields_of_the_displacing_fault_leaves_the_users_stale` | pass |
| FR-016 | all tests of this spec run with no Python: the references are files in `tests/data/faulted_faults/`; SC-011 | pass |
| FR-017 | uff `s3_a_faulted_fault_that_abuts_stays_blocked`, `s3_a_faulted_fault_that_splays_stays_blocked`, `s3_a_faulted_fault_that_has_regions_stays_blocked`, `s3_a_domain_fault_stays_blocked`, `s3_a_blocked_displacing_fault_blocks_the_faulted_fault` | pass |
| FR-018 | iff `sc001_instructions_equal_the_reference`, `sc001_restored_rows_equal_the_reference` (`restored`) | pass |
| FR-019 | iff `sc001_restored_rows_equal_the_reference` (vector rows) | pass |
| FR-020 | iff `sc001_instructions_equal_the_reference` (job `order` and `vector_order`) | pass |
| FR-021 | closure `the_closure_of_a_chain_follows_each_fault_and_puts_the_displacing_fault_first`, `added_faults_with_no_relation_keep_the_order_found`; uff `s4_two_added_faults_of_one_level_put_the_later_event_first`, `s4_two_named_faults_of_one_level_keep_the_list_order` | pass |
| FR-022 | closure `a_chain_of_65_faults_has_65_names_each_one_time`, `a_name_that_is_not_a_fault_is_not_followed`, `a_fault_with_displacement_0_is_still_followed`; uff `s4_a_chain_of_65_faults_builds`, `s4_a_displacing_fault_with_displacement_0_is_not_a_cutter`, `s4_the_instructions_of_a_foliation_use_the_closure` (end review fix) | pass |
| FR-023 | uff `s4_a_list_that_does_not_name_a_displacing_fault_gives_a_warning`, `s4_a_list_that_names_the_whole_chain_gives_no_warning` | pass |
| FR-024 | uff `s4_the_displacement_of_a_faulted_fault_is_a_part_of_the_sum`; iff `sc003_displacements_equal_the_reference` | pass |
| SC-001 | iff `sc001_instructions_equal_the_reference`, `sc001_restored_rows_equal_the_reference` (2 cases: `cutting_faults`, `an_crossing_faults`); py (5 tests of the references) | pass |
| SC-002 | iff `sc002_unit_ids_equal_the_reference` | pass |
| SC-003 | iff `sc003_displacements_equal_the_reference` | pass |
| SC-004 | closure `a_chain_of_3_faults_restores_a_point_of_a_through_c_then_b_then_a` (hand-made chain, exact linear fields) | pass |
| SC-005 | uff `s5_an_edit_of_the_data_of_the_displacing_fault_builds_the_whole_chain` (3 solved), `s5_a_displacement_edit_of_the_displacing_fault_builds_its_users` (2), `s5_an_edit_of_the_data_of_the_faulted_fault_does_not_build_the_displacing_fault` (2) | pass |
| SC-006 | the 10 `s5_` tests of uff (one for each row of FR-010 to FR-013) | pass |
| SC-007 | uff `s6_a_saved_model_with_a_faulted_fault_loads_with_no_solve_and_the_same_values` | pass |
| SC-008 | hd `sc008_cycle_of_three_names_the_three_faults`, `sc008_a_fault_with_its_own_name_in_its_list_is_an_error` | pass |
| SC-009 | uff `s4_crossing_faults_of_fdi_and_p2_give_the_foliation_of_the_grid_method` (pass: P2 at most 0.249 from FDI, tolerance 0.8); `s4_crossing_faults_of_pli_give_the_foliation_of_the_grid_method` | FDI and P2: pass; PLI: fail [!] (see "Decisions") |
| SC-010 | hd `sc010_older_fault_displacing_a_younger_fault_is_an_error`, `sc010_two_faults_of_one_level_are_accepted` | pass |
| SC-011 | iff `sc002_unit_ids_equal_the_reference` (builds from `recipe.v3.yaml` to values with no Python) | pass |
| SC-012 | uff `s3_a_faulted_fault_that_abuts_stays_blocked`, `..._splays_stays_blocked`, `..._has_regions_stays_blocked`, `s3_a_domain_fault_stays_blocked` (4 tests) | pass |
| SC-013 | uff `s4_a_list_that_does_not_name_a_displacing_fault_gives_a_warning`, `s4_a_list_that_names_the_whole_chain_gives_no_warning` | pass |
| SC-014 | uff `s4_a_chain_of_65_faults_builds` (about 360 s); closure `a_chain_of_65_faults_has_65_names_each_one_time` | pass |
| SC-015 | hd `sc015_edit_that_breaks_the_level_rule_fails`, `sc015_edit_that_makes_a_cycle_fails` | pass |

Other tests that belong to the spec and pass: closure
`a_list_with_no_relation_keeps_the_order_of_the_list`,
`a_cycle_of_relations_gives_a_recipe_error`; resolve
`relations_displaces_sets_the_restore_order`; uff
`s4_a_fault_with_all_data_outside_the_zone_of_its_displacing_fault_builds`,
`s4_an_erode_after_a_faulted_fault_cuts_it`.

## Answers to OP1 to OP3

The full text is in `plan.md`, section "Answers". T005 recorded the Python facts.

- OP1 (the support of a faulted fault): the default applies. Python does not grow
  the support of a faulted fault. `support` equals `support_unfaulted` for
  `fault_1` (`cutting_faults`) and `fault_a` (`an_crossing_faults`). The engine uses
  the support of spec 019 and spec 021 with no change. FR-004 is met as "the same
  support as Python". Note: `build_model("cutting_faults")` and its reloaded recipe
  have different supports, for a reason that is not the `faults` list.
- OP2 (the order of added faults): the default applied first. The managing session
  then decided (wave 6, question 3) that the closure follows the Python discovery
  order (`with_cutters`, then `cutters_first`). This replaces the position rule of
  D2. Faults that a list names keep their list order. Added faults come in the
  order of the breadth-first search. The tests take the expected orders from Python
  builds where possible.
- OP3 (a displacing fault with displacement 0): the default applies. With
  `fault_b` displacement 0 (`zero_b/`), Python `order` of `fault_a` is `[]` and the
  restored rows equal the raw rows. The closure keeps `fault_b`, the caller removes
  it from the chain indices, and the engine order is `[]` too. Limit: for a chain
  C, B, A with B displacement 0, Python probably does not follow B to C (not run);
  the engine restores A through C. No reference case has this chain.

## Decisions

All decisions are in `plan.md`, section "Answers". Summary:

- Spec 019 FR-002 difference 2: `geometry_rows` writes the fallback coordinate 0
  normal row as `2/minor`; Python writes `0.5/minor`. The maintainer accepted this
  difference. A change of `src/instructions/fault.rs` made 6 spec 019 goldens of
  `ex_advanced_1_map_with_faults` fail, so the change was reverted. The
  `cutting_faults` fixtures scale the fallback row by 4 before they make the jobs
  and the fields (as `tests/native/make_instruction_fixtures.py` does).
- `an_crossing_faults` fixture: the centre row of `fault_a` lay on the surface of
  `fault_b`, so solver noise chose the side. The fixture moves the centre off the
  plane of `fault_b`. Rule: no constraint row of a faulted fault lies within about
  1 model unit of the surface of a fault in its restore order. The crossing
  helpers of `update_faulted_fault.rs` had the same error and reversed throw signs;
  both were fixed.
- SC-009 is split into an FDI and P2 test (pass) and a PLI test (`[!]`, spec 029).
- SC-012 domain fault test: a recipe cannot name a domain fault in the `faults`
  list of a fault (the loader refuses it). The test puts the domain fault `d` in
  the crossing model as an extra feature, and shows that `d` stays blocked while
  the faulted fault builds.

## Spec 019 tests that T011 changed

T011 changed 9 tests of 5 files (commit `5622f44d`, wave 2). The "faults" link of a
fault became an "abuts" link to the same target, because a fault with a `faults`
list is not blocked any more (plan D3). Each expectation is the same.

| File | Test | Change |
|---|---|---|
| `tests/instructions.rs` | `rules_a_blocked_foliation_gives_blocked` | `"faults":["lg"]` and `["g"]` of `lf` and `f` became `"abuts":[{"fault":..,"side":1}]` (2 places) |
| `tests/instructions.rs` | `rules_extents_errors` | the fault `f` abuts `g` (the comment too) |
| `tests/instructions.rs` | `rules_a_fault_and_an_unknown_name_give_their_errors` | `north_fault` abuts `south_fault` |
| `tests/solved_fields.rs` | `refuse_to_save_a_model_with_pending_edits` | the constant `LINKED_FAULT` abuts `g` |
| `tests/unconformity.rs` | `us1_a_blocked_base_blocks_a_chain_of_2_cuts` | `fault_with("f", ..)` abuts `g` |
| `tests/unconformity.rs` | `us1_a_cut_of_a_fault_stays_an_unsupported_event` | `fault_with("f", ..)` abuts `g` |
| `tests/update_fault.rs` | `s3_a_fault_with_a_link_is_blocked_with_the_other_end_and_the_dependents` | the `{"faults": ["g"]}` row of the link list is removed |
| `tests/update_fault.rs` | `s6_a_save_with_a_blocked_fault_is_refused` | the link is `{"abuts": [{"fault": "g", "side": 1}]}` |
| `tests/update_foliation.rs` | `us1_a_fault_blocks_its_foliation_and_the_report_names_both` | `fault_with("f", ..)` abuts `g` |

All these tests pass in this run.

Spec 021 test that spec 022 changed (manager decision, commit `4c1fd193`): the
final run of `update_mesh_fault` at `5b103a4a` gave 25 passed and 15 failed. The 15th
failure was `s5_a_linked_mesh_fault_stays_blocked`. It asserted that a PLI fault
`f` with `faults: ["g"]` stays blocked. FR-001 removes this rule, so the update
now builds all 5 features. The test is now
`s5_a_linked_mesh_fault_is_built_after_its_displacing_fault`: it asserts that the 5
features build, that `blocked` is empty, that `fault_instructions("f")` is Ok, and
that the cutters of `f` include `g`.

The golden tests of specs 017 to 021 have no change against
`baseline.md` (the same names fail in `pytest -m golden_slow`; the Rust golden
tests pass, except OP8).

## Gaps and limits (plan)

- OP1: FR-004 is met as "the same support as Python", not as "a support that holds
  each restored row". A restored row outside the support follows the spec 017 rule.
- OP2: the order of 2 added faults with no relation follows the Python discovery
  order, not the history position (see "Open items for the user").
- SC-009 compares PLI and P2 with the FDI engine result and the throws, not with
  Python. The PLI part fails (`[!]`).
- SC-004 uses a hand-made chain (exact linear fields), not solved frames.
- No criterion compares a frame gradient of a faulted fault with Python.
- The time of an update grows with the length of a chain (spec Risks). No time
  gate. SC-014 uses a small `nelements` (500).
- OP3: the chain C, B, A with B displacement 0 is not compared with Python.

## "Not verified" items of the plan

| Item | Result |
|---|---|
| `_native_build.make_fault_jobs` accepts a faulted fault | Yes, when `pending` holds the fault and its cutters. `jobs_from: native` in the 3 reference files (T005). |
| `build_model("cutting_faults")` builds with the Python path and gives a version 2 recipe that the converter accepts | Yes (T005). The converter puts the 2 faults of each case in one level. |
| The converter puts `fault_1` and `fault_0` in one level | Yes (T005). D1 does not refuse the recipe. |
| `model/eval.rs` restores a point through `Feature::order` before it reads the field | Yes. `uff` `s4_the_slot_feature_of_a_fault_is_restored_through_its_cutters` passes. |
| Python gives the restored rows through the `builder.builders[c].interpolator` getters after `add_data_to_interpolator` | Yes, with `data_added = False` first (T005). |
| OP3: Python result for displacement 0 | Done: Python `order` is `[]` (see "Answers to OP1 to OP3"). |

## Open items for the user

- Spec 020 FR-016 ("the stated relations, then the order of the history") reads as a
  position tie-break. The build follows the Python discovery order
  (`with_cutters` and `cutters_first`). The alignment of the spec text is the
  user's decision. It is not part of spec 022.
- `fault_closure` "before" also counts `abuts` and `splays` as relations. Python
  `cutters_first` reads only the `faults` lists. Example: A abuts B with no `faults`
  relation: Rust puts A before B, Python keeps the found order (plan D2, spec 020
  FR-016).
- The PLI part of SC-009 (`s4_crossing_faults_of_pli_give_the_foliation_of_the_grid_method`)
  fails with NoConvergence of `A__2`. Spec 029 (`specs/029-pli-orthogonal-weight`)
  fixes the PLI orthogonal weight. The test stays as it is until then.

## Code review

Review mode: wave. Each wave with code had a wave review (sonnet). The end review
(opus, range `171ecb5c..5b103a4a`) gave "changes needed" with 1 major and 2 minor
findings:

1. Major, fixed in `4c1fd193`: `Model::instructions` of a foliation took its order
   from the explicit `faults` list. `update` uses the closure of the list
   (FR-005, FR-022). Now `instructions` uses the closure, and a fault that only the
   closure adds with displacement 0 is skipped. New test
   `s4_the_instructions_of_a_foliation_use_the_closure` (it failed with `[i_a]`
   before the fix).
2. Minor, fixed in `4c1fd193`: the test name
   `s4_two_added_faults_of_one_level_put_the_later_event_first` stated the old
   position rule. It is now `s4_two_added_faults_of_one_level_keep_the_order_found`.
3. Minor, open: `instructions` checks a listed fault with `has_field`, but
   `fault_instructions` checks only `fault_indices` and `stale`. This can differ
   only after a partial load.

The recheck of `4c1fd193` (sonnet, new worktree) gave "pass", with 2 minor items
(open): a long doc comment line in `Model::instructions` (and no note on the
error mapping), and the local `index` helper of the changed spec 021 test, which
reads the chain index from the build order of a new engine.

The other open minor findings of the wave reviews are in `run-state.json`
(`findings.open_minor`).

## Not run

- `black --check`: black is not installed in the `.venv`. `ruff format --check` ran
  on the 2 Python files of this spec instead (pass).
- `cargo test` without `--features parallel` for `update_mesh_fault` (spec 021 test
  target): the command list has only the run with `parallel`.
- The 6 ignored Rust tests (slow or timed tests, the same 6 as in `baseline.md`).
- `cargo clippy` and `cargo test` for the other crates of the workspace.
- `pytest` and `pytest -m golden_slow` ran at `5b103a4a`, with the extension
  built from that commit. The fix commit `4c1fd193` changes only
  `Model::instructions` and Rust tests. The binding
  (`packages/loop_model_core_py`) does not call `Model::instructions`, so the
  Python runs were not done again.
- No run measured speed.

## Pass rule

There is no new failed test and no new ruff error against `baseline.md`.

The known failures are:

- OP8 (base): 1 Rust test, `update_fault`
  `gold_uncut_advanced_1_gives_the_reference_unit_ids`.
- The `[!]` test of T013 (this spec): `update_faulted_fault`
  `s4_crossing_faults_of_pli_give_the_foliation_of_the_grid_method` (PLI weights,
  spec 029).
- The 14 `[!]` tests of `update_mesh_fault` (spec 021 T018, PLI weights, spec 029).
  The baseline and this run both give 26 passed and 14 failed.
- The 32 `pytest` names and the 8 `pytest -m golden_slow` names of `baseline.md`.
