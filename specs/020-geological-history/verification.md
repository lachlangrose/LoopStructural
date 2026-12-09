# Verification of spec 020 (geological history)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Conditions

- Worktree: `LoopStructural.rs-020`, branch HEAD `1f3ee7b6` (after the fixes T056 to T058 of the spec end review). The base
  of `baseline.md` is `4a3ecc47`. No code was changed for this task. The commands ran again after T056, T057 and T058.
- Date: 2026-12-10.
- Computer: Intel Core i7-12700H (14 cores, 20 threads), 31.7 GB RAM, Windows 11.
- rustc 1.95.0. System Python (3.14). The native modules of this repository
  (`loop_model_core_py`, `loop_common_core`) are not installed (same as the
  baseline).
- All commands ran from the repository root.

## Commands and results

| Command | Result |
|---|---|
| `cargo fmt --all --check` | pass: no output, exit code 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | pass: no warning |
| `cargo clippy --workspace --all-targets --features parallel -- -D warnings` | pass: no warning |
| `cargo test --workspace --release` | pass: 1003 passed, 0 failed, 20 ignored (83 test binaries) |
| `cargo test --workspace --release --features parallel` | pass: 1003 passed, 0 failed, 20 ignored (83 test binaries) |
| `python packages/loop_common_core/tools/check_layers.py` | pass: exit code 0 |
| `cargo run -p loop-model-core --release --example convert_recipe -- tests/native/data/example.recipe.yaml <out>` | pass: exit code 0. One note: the feature `Group_0` is not a foliation, its group has no unit, and the unit `Basement` is dropped (R1 addition of the plan). The converter wrote `<out>` and `<out>.fields.npz` |
| `cargo run -p loop-model-core --release --example evaluate_recipe -- <out>` | pass: `feature fault: 8000 points, max difference 0e0, tolerance 1e-4: pass` |
| `cargo test -p loop-model-core --release --test observations --test unit_lookup -- --include-ignored --nocapture sc006_` | pass: 2 passed (times below) |
| `python -m ruff check LoopStructural packages` | 38 errors (exit code 1), 17 fixable. Same count as the baseline (38). No new error |
| `python -m ruff check tests/native/test_instruction_fixtures.py tests/native/test_recipe_model_fixtures.py` | pass: all checks passed (the two Python files that this spec changed) |
| `python -m black --check tests/native/test_instruction_fixtures.py tests/native/test_recipe_model_fixtures.py` | pass: 2 files unchanged |
| `python -m pytest tests/native -q -p no:cacheprovider` | not run, same as baseline: collection stops with `ImportError: ... No module named 'loop_common_core'` |
| `pytest` (full) | not run, same as baseline (no native module in the local Python; the orchestrator decided not to run it, see `baseline.md`) |

Compare with `baseline.md`: `cargo test` 838 passed, 0 failed, 18 ignored at the
base. Now 1003 passed (165 more), 0 failed, 20 ignored (the two SC-006 timed
tests are the 2 new ignored tests). Layer check: pass in both. Ruff: 38 errors in
both. There is no new failed test and no new ruff error.

### SC-006 timing (release, `--include-ignored`)

Computer: Intel Core i7-12700H, 31.7 GB RAM, Windows 11. One run.

| Test | Result |
|---|---|
| `observations.rs::sc006_constraints_of_a_million_observations` | constraints of 1 000 000 observations: 158.6 ms (test time 0.66 s) |
| `unit_lookup.rs::sc006_lookup_overhead` | group functions 154.7 ms, `evaluate_ids` 133.4 ms, ratio 0.862 (test time 0.89 s) |

The CI step prints these times only. It does not assert them.

## Requirement coverage

From "Requirement coverage" of `plan.md`. All test files are in
`packages/loop_model_core/tests/`. All of them passed in the runs above.

| Requirement | Test |
|---|---|
| FR-001 | `history_read.rs` |
| FR-002 | `history_read.rs` (version 2 refused), `save.rs` |
| FR-003 | `history_relations.rs` |
| FR-004 | `history_read.rs` (scenarios 13, 14) |
| FR-005 | `history_read.rs` |
| FR-006 | `history_read.rs`, `history_edit.rs` (scenario 15) |
| FR-007 | `observations.rs` |
| FR-008 | `observations.rs` (scenarios 10, 11) |
| FR-009 | `observations.rs` (scenario 3) |
| FR-010 | interfaces mode build test (scenario 5) |
| FR-011 | `unit_lookup.rs` |
| FR-012 | `unit_lookup.rs` |
| FR-013 | `unit_lookup.rs` (scenario 9) |
| FR-014 | `history_relations.rs` |
| FR-015 | `history_relations.rs` |
| FR-016 | the unit tests in `src/history/resolve.rs` prove it (the test model states no relation between faults) |
| FR-017 | `history_read.rs` |
| FR-018 | `history_relations.rs` (scenario 7) |
| FR-019 | `history_edit.rs` |
| FR-020 | `unit_lookup.rs` (scenario 8) |
| FR-021 | `history_read.rs` (scenario 16) |
| FR-022 | `convert_v2.rs` |
| FR-023 | all golden tests |
| FR-024 | `history_read.rs` |
| FR-025 | `history_relations.rs` |
| FR-026 | `history_relations.rs` |
| FR-027 | `history_relations.rs`, `unconformity.rs` (NaN comparison on converted cases) |
| FR-028 | `observations.rs` (scenario 12) |
| FR-029 | `history_read.rs` (function with data) |
| FR-030 | `observations.rs` |
| FR-031 | `observations.rs` |
| FR-032 | `history_edit.rs` |
| FR-033 | `observations.rs` |
| SC-001 | `convert_v2.rs::sc001_converted_golden_cases_have_the_prepared_data_of_python`, `instructions.rs` (golden cases) |
| SC-002 | `convert_v2.rs::sc002_converted_faulted_golden_cases_keep_the_relations` |
| SC-003 | `unit_lookup.rs::sc003_an_flat_layers_has_no_point_with_the_id_minus_one`, `sc003_an_erosional_unconformity_has_no_point_with_the_id_minus_one` |
| SC-004 | `history_relations.rs::relations_of_the_test_model` (spec 020 SC-004: the derived relations equal a hand-written list). `history_edit.rs::sc004_history_colour_edit_is_fast` replaces the timing test of spec 017 SC-004 |
| SC-005 | `history_edit.rs` (scenarios 1 to 5 and following tests) |
| SC-006 | `observations.rs::sc006_constraints_of_a_million_observations`, `unit_lookup.rs::sc006_lookup_overhead` (timed, ignored by default) |

## Changed references

From the table "Changed references" of `plan.md`. The tests below hold the
changed values. All passed.

| Test file | Change | Test that holds it now |
|---|---|---|
| `update_foliation.rs` | `an_flat_layers` ids (017 SC-002): reference -1 below `unit_0` is the basement id | `update_foliation.rs` |
| `update_foliation.rs` | hand cases that expected -1: top unit open above, basement below, `Blocked` for a group with no function field | `update_foliation.rs` |
| `unconformity.rs` | `an_erosional_unconformity` ids (018 SC-002): no change | `unconformity.rs` |
| `unconformity.rs` | `ex_advanced_1_map_processor` (018 SC-006): `Pyradie_Formation` is the basement; above 3200.5 is `Turee_Creek_Group` | `unconformity.rs`, `unit_lookup.rs` |
| `unconformity.rs` | disagreement tests (018 SC-004): removed | removed (no test) |
| `unconformity.rs` | list edits and `SetUnconformity`: replaced by history edits | `history_edit.rs` |
| `ex_basic_4`, `ex_basic_5` | basement id where no group has a value | no test (the golden test skips the ids) |
| `ex_basic_6`, `ex_basic_7_a` to `d` | `series4` is dropped (`strati4` is a free feature) | `convert_v2.rs` |
| `model_eval.rs`, `solved_fields.rs` | `Group` literals and `lookup_units` | `model_eval.rs`, `solved_fields.rs` |

## Spec end review

Review range `4a3ecc47..dddac9d8` (opus): 1 blocker, 2 major, 5 minor. Each fix
task adds its own test. All of them pass in the runs above (1003 tests).

| Finding | Fix task | New test |
|---|---|---|
| Blocker 1: unit ids change after a resolve (FR-006) | T056 | `history_edit.rs::edit_stable_ids_without_explicit_ids` |
| Major 2: basement rows are not data of the lowest group in the effect rules | T057 | `impact.rs::impact_basement_top_row_edit_names_the_lowest_group`, `impact.rs::impact_basement_event_replace_names_the_lowest_group` |
| Major 3: the resolve counts do not use the row rules of `group_data` | T058 | `observations.rs::us1_a_filter_that_removes_each_orientation_blocks_an_interfaces_group`, `us1_a_filter_that_removes_thickness_rows_changes_the_median`, `us1_the_top_of_the_top_unit_of_a_group_under_an_erode_is_excluded_in_interfaces_mode` |
| Minor 4: the row of `ex_basic_4` and `ex_basic_5` names tests that do not compare the ids | this file | fixed in "Changed references" |
| Minor 5: the SC-004 and FR-016 rows name the wrong tests | this file | fixed in "Requirement coverage" |
| Minor 6: a `truncates` list on an onlap is accepted and ignored | none | open (maintainer) |
| Minor 7: the SC-002 `faults` check does not fail when a feature with a `faults` list is missing | T057 | the check in `convert_v2.rs` (SC-002) now fails in this case |
| Minor 8: see major 3 (the counts of the resolve) | T058 | same tests as major 3 |

What stays open: minor 6 only. A `truncates` list on an onlap is accepted and
ignored.

## Gaps and limits

- OP10: the warning for "two faults of one level intersect with no stated
  relation" is not in this spec. Spec 019 adds it.
- FR-018: placeholders are events and are reported. Nothing builds them.
- On this branch `blocked_foliations` blocks each foliation that has a `faults`
  list. Faulted foliations stay blocked until spec 019.
- `pytest` (full and `tests/native`) did not run. The local Python has no native
  module. CI runs the Python tests with the wheel installed. The 5 failed tests
  of the 018 baseline are the last known Python reference.
- Not run: `cargo clippy` for `wasm32-unknown-unknown` (CI step "Clippy, wasm
  binding"), and the "Example with no Python" step with a clean `env -i`
  (the same two commands ran here with the normal environment).
- The SC-006 times are from one run on one computer. They are not asserted.

- FR-006, open limit (second recheck of the spec review): the id of a
  basement with no event stays the same in one session, but it is not saved.
  After a remove of the unit with the highest id, then a save and a load, that
  basement id can change. An insert of a basement event with no `id` also does
  not take the old basement id. Work-around: declare a basement event with an
  `id`. A fix changes the saved text or the format, so the maintainer decides.

## Decisions and open points

Orchestrator and maintainer decisions from "Answers" of `plan.md`:

- OP1 to OP14 take the recommended defaults. OP1: the observation kind `value`
  is added. OP3: the top unit of a group needs no thickness, except under an
  onlap. OP5 and OP6: free features are permitted, and the converter makes them
  and reports each change.
- T008: in `HistoryGroup::below` and `above`, the `String` is the name of the
  unconformity event.
- T015 (R1 addition, for maintainer review): a column group whose mapped feature
  is not a foliation or folded foliation is skipped, its units are dropped and a
  note names them (24 golden cases need this).
- T021: also owns the test modules of `instructions/mod.rs` and `save.rs` and the
  derives of `CutSlot` and `CutPlace`. T024: also owns the `ModelSnapshot` literal
  in `src/model/fold.rs`. T026: also owns `blocked_foliations` in `load.rs`.
  T029: also owns `examples/convert_recipe/convert.rs` (private copies of the
  version 2 column types). T039 owns `tests/fold_build.rs` and
  `tests/test_interpolator.rs` (`basement: None` only).
- T028/T027: the lib test `json_save_writes_null_for_a_missing_number_after_an_edit`
  failed from T028 until T027; it passes now.
- T046: `unit_of` fix. The top unit is open above (D7 step 2, OP3, FR-011);
  regression test `lookup_top_unit_with_no_top_boundary_is_open_above`.
- T036 (R4 addition): a column group with an `Erosional` entry and no group below
  gets an erode event below its units; an `Onlap` entry with no group above gets
  an onlap event above (case `ex_advanced_1_map_processor`).
- T048 and wave 18 review: the T047 test model has no faulted group (the fault is
  the oldest event). `update` keeps a fault stale, so the edit tests compare the
  stale list with the list before the edit. Scenario 3b moves the fault to the
  end of the history, and the impact names the new users with `NewSolve`.

Open minor points (`run-state.json`, `open_minor`):

- Allows kept by decision: `#[allow(clippy::large_enum_variant)]` on
  `HistoryEvent` (T005) and on `Edit` (T048); a `Box` would change the D2 and D12
  types. Wave 18 review 5: `Edit::History` could hold a `Box<HistoryEdit>`.
- Duplicated code: `examples/convert_recipe/main.rs` repeats `convert::is_json`
  (T012); `history/mod.rs` `at`/`recipe_error`/`yaml_error` repeat `recipe.rs`
  helpers (T007, T029 removes the old reader); two `use crate::recipe` lines in
  `edit.rs` (T027); `convert_table` duplicates an existing unit/kind column and
  truncates long rows with no note (T015).
- Resolve (`resolve.rs`): a trailing onlap with no group above makes the top unit
  need a thickness (T009); names of unconformities and placeholders are not
  checked against unit and fault names (T009); `groups_lowest_open_unit_becomes_the_basement`
  depends on `base_value` 0 (T013).
- Converter (`convert.rs`): the note text at line 347 has 26 spaces in "free
  feature" (T014); the `cut_by_mut` `None` branch is dead code (T014).
- Missing tests: R1 folded foliation to block feature, and settings (T013);
  observation with polarity, strike/dip, or non-default w/coord (T017);
  `check_model_table`, `recipe_with` and the group branch of `prepared_data`
  (T021); direct test of the new edit paths (T027); the T010 test
  `relations_abuts_an_earlier_level_is_accepted` does not prove the abuts edge is
  used.
- `definition.rs`: the nameless basement table key `Unit("basement")` can clash
  with a unit named basement (T021).
- Stale `#[allow(dead_code)]` and comment on `interface_boundaries`
  (`observations.rs:730`) (T024).
- `api.rs:1033`: a target blocked by a NaN `CutSlot` stays in `report.built` and
  `blocked` has no reason (T026); `report.groups` has no `GroupReport` for a
  blocked group (design note, matches D8).
- T046: the `sc003` helper uses `StandardFactory`, not the FDI factory that the
  Context names.
- T036, T035: the Mutex workarounds around `v3_recipe` in `instructions.rs` and
  `recipe_read.rs` are no longer needed after the T012 fix.
- Wave 16 review 1 (rejected): `build_order` has no `cut_by` edges, so
  `recipe_read` cannot assert cut sources first; the comment was fixed by T035.
- Wave 17 review 3 and 4: the T047 undo test needs a failing solve
  (`solver_kwargs` maxiter 1); `scenario_4` relies on the group defaults of a
  group with no block. Both were to be checked at T049.
- T048: a history edit resolves the source twice (`apply_history`, then `apply`).
- T047: `scenario_3` has no new user, and the unconformity `history_move` test
  keeps `base` blocked, because faulted foliations are blocked until spec 019.
- Wave 19 review 1: `Edit::Data` keeps the `edit_data` effect rules, not
  `history_effects`; the results agree. Review 2: the `impact.rs` split compares
  `cut_by` and regions through Debug strings.
