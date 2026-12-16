# Verification of spec 023

<!-- Written in ASD-STE100 Simplified Technical English. -->

Commits checked:

- `ee3e89f5` (the last code commit) for all the full Rust runs, `ruff`, the layer
  check and `pytest -m golden_slow`.
- `92e17d54` (the final test commit) for the full `pytest` run, and for the 3 Rust
  targets that read the new file. `92e17d54` adds only one data file:
  `packages/loop_model_core/tests/data/recipe_model/an_abutting_fault.json`. Only
  `relations.rs`, `data_prepare.rs` and `convert_v2.rs` (Rust) and
  `tests/native/test_recipe_model_fixtures.py` (Python) read that folder. Thus the
  other results of `ee3e89f5` are the results of `92e17d54`.

Date: 2026-12-16. The base is `51cb48c3` (`baseline.md`). Rust commands ran in
`packages/loop_model_core` (and `packages/loop_model_core_py` for the check). Python
commands ran from the repository root with the `.venv` of this worktree. The binding
was built from this worktree before the Python runs.

Result in one line: there is no new failed test and no new ruff error against
`baseline.md`. Three Rust tests fail in each full run: OP8 (base), the `[!]` PLI test
of spec 022 T013 (base), and the new `[!]` PLI test of this spec (T010,
`specs/029-pli-orthogonal-weight`). `pytest` has 3 fewer failures than the base.

## Commands

| Command | Commit | Result |
|---|---|---|
| `cargo fmt --check` | `ee3e89f5` | pass |
| `cargo clippy --release --all-targets -- -D warnings` | `ee3e89f5` | pass |
| `cargo clippy --release --all-targets --features parallel -- -D warnings` | `ee3e89f5` | pass |
| `cargo check --all-targets` (`packages/loop_model_core_py`) | `ee3e89f5` | pass |
| `cargo test --release --no-fail-fast` (all targets except `update_mesh_fault`) | `ee3e89f5` | 966 passed, 3 failed, 6 ignored (18 min) |
| `cargo test --release --no-fail-fast --features parallel` (same targets) | `ee3e89f5` | 966 passed, 3 failed (the same 3), 6 ignored (15 min) |
| `cargo test --release --features parallel --test update_mesh_fault` | `ee3e89f5` | 26 passed, 14 failed (77 min). The 14 names are the 14 `[!]` tests of spec 021 T018 (table of the spec 021 `verification.md`), the same as the base. |
| `cargo test --release --no-fail-fast --test relations --test data_prepare --test convert_v2` | `92e17d54` | 67 passed, 0 failed (38 + 7 + 22) |
| the same, with `--features parallel` | `92e17d54` | 67 passed, 0 failed |
| `python3 packages/loop_common_core/tools/check_layers.py` | `ee3e89f5` | pass (exit code 0) |
| `ruff check LoopStructural packages` | `ee3e89f5` | 50 errors (base: 50, no new error) |
| `ruff format --check` on `tests/native/make_instruction_fixtures.py`, `tests/native/test_instruction_fixtures.py`, `tests/model_golden/analytic.py`, `tests/model_golden/cases.py`, `tests/model_golden/test_analytic.py`, `tests/model_golden/test_cases.py` | `ee3e89f5` | pass (6 files already formatted). Used in place of `black`, see "Not run". |
| `pytest` | `ee3e89f5` | 31 failed, 3784 passed, 127 skipped, 117 deselected (24 min). 29 names are base names. The 2 other names were new: `tests/native/test_recipe_model_fixtures.py::test_there_is_one_file_for_each_case` and `::test_recipe_model_fixture_is_current[an_abutting_fault]`. Cause: T017 added the golden case but not its recipe model file. `92e17d54` adds the file (made by `make_recipe_model_fixtures.py` for this case only). |
| `pytest` | `92e17d54` | 29 failed, 3786 passed, 127 skipped, 117 deselected (39 min). The 29 names are base names: the 32 names of `baseline.md` less the 3 names of `tests/native/test_instruction_fixtures.py`, which now pass. |
| `pytest -m golden_slow` | `ee3e89f5` | 8 failed, 57 passed, 24 skipped, 7 xfailed, 2 xpassed, 3961 deselected (70 min). The 8 names are the 8 names of `baseline.md`. |

The 3 failed Rust tests (both full runs):

- `update_fault` `gold_uncut_advanced_1_gives_the_reference_unit_ids` (390 of 464829
  ids are different): OP8, known, in the base.
- `update_faulted_fault` `s4_crossing_faults_of_pli_give_the_foliation_of_the_grid_method`:
  the `[!]` test of spec 022 T013, in the base.
- `update_abutting_fault` `s4_the_abut_works_with_a_pli_fault_a` (new, `[!]` in T010):
  the first `update` gives `NoConvergence { feature: "A__2" }`. Coordinate 2 of the
  PLI fault frame `A` does not converge. This is the cause of spec 029 (the
  element-size weight of the PLI orthogonal rows), the same cause as the spec 022
  `[!]` test. The abut does not change the solve of a frame (FR-005), so the abut is
  not the cause. The FDI and P2 tests of SC-007 pass. Option B stays: no stop rule,
  weight or tolerance was changed. See `specs/029-pli-orthogonal-weight`.

## Comparison with `baseline.md`

| Item | Base | Now | Change |
|---|---|---|---|
| Rust, all targets except `update_mesh_fault` | 919 passed, 2 failed, 6 ignored | 966 passed, 3 failed, 6 ignored | +47 passed (new tests of this spec, less the test that T007 removed); +1 failed, the `[!]` PLI test above |
| Rust, the same with `parallel` | 919 / 2 / 6 | 966 / 3 / 6 | as above |
| `update_mesh_fault` (`parallel`) | 26 passed, 14 failed | 26 passed, 14 failed | none |
| ruff | 50 errors | 50 errors | none |
| `pytest` | 32 failed, 3778 passed | 29 failed, 3786 passed | -3 failed, +8 passed, no new failure |
| `pytest -m golden_slow` | 8 failed, 57 passed | 8 failed, 57 passed | none |

`pytest`: 3 base failures of `tests/native/test_instruction_fixtures.py` now pass.
T016 added `import numpy as np` to that file (the test used `np` with no import) and
the fixtures of the 2 faults of `ex_fault_2_fault_network`. The new passes are these 3
tests and the new tests of the golden case `an_abutting_fault` in
`tests/model_golden/test_analytic.py` and `test_cases.py`.

The golden tests of specs 017 to 022: no case of them has an abut, and each of them
passes as in the base (the full Rust runs and `pytest`). The 8 `golden_slow` failures
are the base names.

## Requirement coverage

Test files: `ua` = `tests/update_abutting_fault.rs`, `ga` = `tests/golden_abutting_fault.rs`,
`if` = `tests/instructions_fault.rs`, `im` = `tests/impact.rs`, `rg` =
`src/fault/region.rs` (unit tests), `hi` = `src/history/mod.rs` (unit tests), `in` =
`src/instructions/mod.rs` (unit tests). Each test passes, except where the row says
`[!]`.

| Item | Tests |
|---|---|
| FR-001 | ua `s3_an_abut_blocks_no_fault`, `s4_the_mask_of_the_abut_keeps_the_chosen_side_of_b`, ga `gold_abutting_fault_is_the_reference` |
| FR-002 | rg `abut_region_masks_the_frame_of_the_fault`; ua `s4_the_mask_of_the_abut_keeps_the_chosen_side_of_b`; ga `gold_fault_network_masks_are_the_reference` |
| FR-003 | rg `abut_region_takes_the_side_inside_the_support`, `abut_region_has_no_side_at_a_nan_point`, `abut_region_forces_the_side`; hi `abut_with_no_side_names_the_faults_yaml`, `_json`, `abut_with_side_2_keeps_the_present_error`; ua `s3_an_abut_with_no_side_is_a_load_error`, `s4_side_1_gives_the_horizon_of_python_on_the_4_blocks`, `s4_side_minus_1_gives_the_horizon_of_python_on_the_4_blocks` |
| FR-004 | rg `abut_region_takes_the_side_outside_the_support`; ua `s4_a_point_outside_the_support_of_b_takes_the_side_of_the_plane`, `s4_an_abut_chain_uses_the_plane_where_the_abutted_fault_has_no_value` |
| FR-005 | ua `s3_instructions_do_not_change_with_an_abut`; if `golden_ex_fault_2_fault_1`, `golden_ex_fault_2_fault_2` |
| FR-006 | ua `s4_the_abut_works_with_a_pli_fault_a` (`[!]`, spec 029), `s4_the_abut_works_with_a_p2_fault_b`; FDI in all other `s4_` tests |
| FR-007 | ua `s4_the_abut_works_with_a_pli_foliation`, `s4_the_abut_works_with_a_p2_foliation`, `s4_side_1_gives_the_horizon_of_python_on_the_4_blocks` (FDI) |
| FR-008 | ua `s5_a_new_side_replaces_the_side_and_gives_an_extent_only_effect`, `s5_the_removal_and_the_add_of_an_abut_give_an_extent_only_effect`, `s5_the_data_of_b_gives_a_new_solve_of_b_and_its_users`; im `impact_abut_gives_the_abutting_fault_an_extent_only` |
| FR-009 | ua `s5_a_new_side_replaces_the_side_and_gives_an_extent_only_effect`, `s5_the_removal_and_the_add_of_an_abut_give_an_extent_only_effect` |
| FR-010 | ua `s4_one_warning_names_a_side_that_has_no_data_of_the_fault` |
| FR-011 | ua `s4_a_displaced_abutted_fault_is_read_through_its_displacing_fault`, `s4_a_displaced_abutted_fault_blocks_no_fault` |
| FR-012 | ua `s6_a_saved_model_with_an_abut_loads_with_no_solve_and_the_same_values`, `s6_a_fields_file_without_the_abutted_fault_leaves_a_and_f_stale` |
| FR-013 | ua `s4_the_displacement_sum_includes_a_displacement_of_b`, `s4_an_abutting_fault_with_no_displacement_applies_its_mask_and_moves_nothing`; ga `gold_abutting_fault_is_the_reference` (displacement) |
| FR-014 | all Rust tests above run with no Python |
| FR-015 | ua `s3_an_abut_on_a_blocked_fault_blocks_the_abutting_fault`; in `an_abut_on_a_blocked_fault_gives_one_block_reason` |
| FR-016 | ua `s3_a_splay_stays_blocked`, `s3_a_domain_fault_stays_blocked`; the T007 tests (see below) |
| FR-017 | ua `s4_a_displaced_abutting_fault_keeps_its_mask_and_its_displacement` |
| SC-001 | if `golden_support_ex_fault_2_fault_1`, `golden_ex_fault_2_fault_1`, `golden_support_ex_fault_2_fault_2`, `golden_ex_fault_2_fault_2` |
| SC-002 | ga `gold_fault_network_masks_are_the_reference` |
| SC-003 | ga `gold_fault_network_surface_of_fault_1` |
| SC-004 | ua `s4_side_1_...`, `s4_side_minus_1_...`, `s4_a_displacement_of_b_gives_the_horizon_of_python_on_the_4_blocks`, `s4_unit_ids_differ_across_a_for_side_1_and_agree_for_side_minus_1`, `s4_the_displacement_sum_includes_a_displacement_of_b`; ga `gold_abutting_fault_is_the_reference` (masks, displacement, `strati` values, unit ids) |
| SC-005 | ua the 6 `s5_` tests |
| SC-006 | ua `s4_a_displaced_abutted_fault_is_read_through_its_displacing_fault`, `s4_an_abut_on_2_faults_keeps_the_part_between_them`, `s4_an_abut_chain_uses_the_plane_where_the_abutted_fault_has_no_value` |
| SC-007 | ua `s4_the_abut_works_with_a_pli_fault_a` (`[!]`, spec 029), `s4_the_abut_works_with_a_p2_fault_b`, `s4_the_abut_works_with_a_pli_foliation`, `s4_the_abut_works_with_a_p2_foliation` |
| SC-008 | ua `s6_a_saved_model_with_an_abut_loads_with_no_solve_and_the_same_values` |
| SC-009 | ua `s5_a_new_side_replaces_the_side_and_gives_an_extent_only_effect` |
| SC-010 | rg `abut_region_takes_the_side_outside_the_support`; ua `s4_a_point_outside_the_support_of_b_takes_the_side_of_the_plane` (side 1 and side -1) |
| SC-011 | ua `s4_one_warning_names_a_side_that_has_no_data_of_the_fault` |
| SC-012 | ua `s4_a_displaced_abutting_fault_keeps_its_mask_and_its_displacement` |
| SC-013 | ua `s3_an_abut_on_a_blocked_fault_blocks_the_abutting_fault`, `s3_a_splay_stays_blocked`, `s3_a_domain_fault_stays_blocked` |

FR-006 and SC-007 are not fully proven for a PLI abutting fault frame: its test is
`[!]` (spec 029). The PLI foliation and the P2 frame and foliation pass.

## "Not verified" items of the plan

| Item | Result |
|---|---|
| `FaultGeometry::center` is in world coordinates | Yes. T010 uses it with no conversion. SC-010 and the golden case pass with points in world coordinates. |
| `make_instruction_fixtures.py` writes the 2 faults of `ex_fault_2_fault_network` with no change of its fault code | False. The script read the attribute `value` of each region of a fault, and a `NegativeRegion` has none. T016 builds the cuts only from regions with a `value` attribute (also in `_field_builders`), and sets the scaled flag from the data (`nx`). |
| The Python support of `fault_b` in D10 has grid cells outside it | False with the D10 axes (0 cells). The maintainer answered: shrink only `fault_b`. The final axes and counts are in "T017 counts". |
| The spec 022 names exist on the base | Yes (T001, `baseline.md`). |

## Tests that T007 and T012 changed

T007: each test that used an abut only as an example of a blocked link now uses
`"splays": ["g"]`, because an abut no longer blocks a fault:

- `tests/update_fault.rs`: the blocked-link test near line 668, the `UNCUT_CASES`
  comment (`ex_fault_2_fault_network` is no longer blocked by D5), and the save test
  near line 2419.
- `tests/instructions.rs`: `rules_a_blocked_foliation_gives_blocked` area (faults
  `lf`/`lg` and `f`/`g`) and the `rules_extents_errors` area (`north_fault`).
- `tests/solved_fields.rs`: the fault text near line 925.
- `tests/update_foliation.rs`: the linked fault near line 239.
- `tests/unconformity.rs`: the 2 tests near lines 557 and 614.
- `tests/update_faulted_fault.rs`: `s3_a_faulted_fault_that_abuts_stays_blocked` is
  removed (its splay twin exists), and the test near line 385 uses a splay.

T012: `tests/impact.rs` `impact_abut_gives_the_target_a_new_solve` is now
`impact_abut_gives_the_abutting_fault_an_extent_only` (OP4, D7), with a foliation
`layer` that the abutting fault acts on.

## T017 counts

`fault_b` axes: major 400, minor 100, intermediate 300 (centre, normal and slip as
D10). `fault_b` value rows at x = 500, y in {100, 300, 500, 700, 900}, z in {100, 175,
250, 325, 400}, with 5 normal rows. `fault_a` value rows at y = 600, x in {600, 750,
900}, z in {100, 175, 250, 325, 400}. Python support of `fault_b`: (97.49, -173.6,
-376.2) to (937.49, 1226.4, 894.39). Of 500000 cells, 80000 have `nan::fault_b__0`;
`fault_a` has a value in 50000 of them (Python keeps the other side there, FR-004).
Where `fault_b` has a value, `fault_a` has a value in all 220000 cells of the positive
side and in none of the 200000 cells of the negative side. The minimum distance of a
constraint row to the other fault surface is 100. Horizon 250 depths: (550, 800) 310,
(550, 400) 250, (300, 800) 250. The golden test leaves out the 1200 points of the
check grid where `fault_b` has no value (6800 compared), as SC-004 says.

## Answers to OP1 to OP4

The maintainer used the defaults of the plan (plan "Answers"):

- OP1: an add of an abut on the same fault with the other side replaces the side.
- OP2 and OP3: the median rule of Python gives only a warning; the side stays
  required.
- OP4: an abut edit, or a new solve of the abutted fault, gives the abutting fault an
  extent-only effect. An edit of the displacement of B gives a new solve of each
  feature that only A acts on.

## OP3 check (the median warning against Python)

For each fixture of this spec with an abut, the warning of the engine and the side
that the Python median rule infers from `fault[0].builder.data`:

| Fixture | Stated side | Python rows, median, inferred side | Stated side = inferred side | Engine warning |
|---|---|---|---|---|
| `ex_fault_2_fault_network` (`fault_1` abuts `fault_2`) | -1 | 9 rows, -0.004337, -1 | yes (no warning expected) | none |
| `an_abutting_fault` (`fault_a` abuts `fault_b`) | 1 | 18 rows, 5.0, 1 | yes (no warning expected) | none |
| `ua` `s4_one_warning_names_a_side_that_has_no_data_of_the_fault` | 1 / -1 | all data of A on side 1 of B, so 1 | yes / no | none / 1 warning |

Python does not warn: it uses the median only to infer a missing side. The check is thus that the engine warns only when the stated side is not the side that Python infers. All fixtures agree. No row was changed. The `ex_fault_2_fault_network` median is near
0 (-0.0043): this is the case of the "Gaps and limits" item for OP3. Both sides agree
here, but a small change of the data can change the result on one side only. The
engine values came from a scratch test (`Model::from_recipe_file`, `update`, the
warnings that contain "median"), deleted after the run.

## Gaps and limits

From the plan, all still true:

- SC-002 and SC-003 on `ex_fault_2_fault_network` cannot show the plane sign (0
  points outside the support). SC-010 and `an_abutting_fault` cover it.
- The golden case compares with Python only where Python and the engine agree by
  design. The points where `fault_b` has no value (the FR-004 zone) and the points
  near the faults are left out of the value checks.
- OP3: the median uses the prepared rows, not the rows that the Python builder adds.
  The warning can differ from Python near a median of 0 (see the OP3 check).
- OP4: an edit of the displacement of B gives a new solve of each feature that only A
  acts on.
- Each update copies the `Fault` of each kept abutting fault once, to remove its old
  abut regions (`api.rs`). No time gate.
- SC-007 compares PLI and P2 with stated depths, not with Python. The PLI fault frame
  test is `[!]` (spec 029).

Found in the build:

- Python reads the plane with the opposite sign of the field (FR-004, item 7 of spec
  019 FR-002). The golden test of `an_abutting_fault` gives Rust 0 and Python 60
  displacement in the FR-004 zone, as expected; these points are left out.
- The Rust closure counts `abuts` and `splays` as relations, but Python
  `cutters_first` reads only `faults`. No test or reference of this spec depends on
  this difference.
- With no job source, `api.rs` computes no abut planes. No binding uses a job source
  now (open minor of wave 4).

## Open minor findings

From `run-state.json` (not fixed, accepted):

- W2: `cases.py` and `test_analytic.py` have hunks from a `black` reformat (T017).
- W2: the provenance of `an_abutting_fault/reference.json` says `dirty=true` (made
  before the commit `163dfce1`).
- W4: with a job source, the planes are empty; a fault with abuts in `fault_indices`
  would give an error. No binding uses a job source.
- W4: a loaded A with an unloaded B fails `refresh_faults`; the T015 load rule
  prevents this case.
- W4 and END: the removal of the old abut items makes a new `Arc<Fault>` for each kept
  abutting fault at each update.
- W4: the slot feature of a kept fault keeps old abut indices until `apply_extents`
  (no reader in the loop).
- W5: 2 long doc comment lines in `impact.rs`.
- W5: `s6_a_fields_file_without_the_abutted_fault_leaves_a_and_f_stale` passed before
  T015 (a guard test).
- END: the check of the new mask of A in `s5_the_data_of_b_...` is weak (the edit
  does not move B).
- END recheck: `golden_abutting_fault.rs` computes the margin a second time.

## Not run

- `black --check`: `black` is not installed in the `.venv`. `ruff format --check` ran
  on the same files and on `tests/native/test_instruction_fixtures.py`.
- `pytest -m golden_slow` and the full Rust runs did not run again at `92e17d54`. The
  reason: that commit adds only one data file, which those runs do not read, except
  the 3 Rust targets that ran again (see "Commands").
