# Verification: spec 026

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Conditions

- Final code commit: `0e291dc0` (branch `feat/026-native-domain-faults-regions`). It changes
  only 2 test files after `2a14629b` (the end-review fixes), see "Failed tests". Date: 2026-12-18.
  The base is `97408bd39bd6848784c6455205bbe04b4411d991` (`baseline.md`).
- The `loop_model_core` results (fmt, clippy, both `cargo test` runs) were measured at
  `2a14629b`. The results marked "measured at 29c9b87e" were measured in run 1. Only
  `loop_model_core` Rust changed between `29c9b87e` and `2a14629b`
  (`src/history/resolve.rs`, `src/recipe.rs`, `src/instructions/mod.rs`, `src/load.rs`),
  so they stay valid. The Python test of `packages/loop_interpolation/tests` ran at `2a14629b`.
- The Python native extension in `.venv` was built at the start of the spec. The Python tests
  that call native code do not test the 026 Rust changes.
- Pass rule: no new failed test and no new ruff error against `baseline.md`.

## Commands

| Command | Result |
|---|---|
| `cargo fmt --check` in `packages/loop_model_core` | pass (exit code 0) |
| `cargo clippy --all-targets -- -D warnings` in `packages/loop_model_core` | pass |
| `cargo clippy --all-targets --features parallel -- -D warnings` in `packages/loop_model_core` | pass |
| `cargo test --release --no-fail-fast` in `packages/loop_model_core` | At `2a14629b`: 1286 passed, 3 failed, 20 ignored (57 test targets). Baseline 1203 passed, 1 failed, 18 ignored (51 targets). The 2 new failures are fixed in `0e291dc0` (see "Failed tests"), so 1288 passed, 1 failed (the baseline failure) |
| `cargo test --release --features parallel --no-fail-fast` in `packages/loop_model_core` | At `2a14629b`: 1286 passed, 3 failed, 20 ignored (57 test targets). Same 3 failures as the serial run, same fix |
| `cargo test --release --no-fail-fast` in `packages/loop_interpolation_core` | 306 passed, 0 failed, 14 ignored (30 targets); measured at 29c9b87e. Equal to the baseline |
| `.venv/bin/python -m pytest tests/model_golden` | 66 passed, 0 failed, 50 deselected; measured at 29c9b87e. Equal to the baseline |
| `.venv/bin/python -m pytest packages/loop_interpolation/tests` | 744 passed, 34 skipped (181 s). Equal to the baseline |
| `.venv/bin/ruff check LoopStructural packages` | 50 errors; measured at 29c9b87e. Equal to the baseline. None in `_recipe_loader.py` or `utils/regions.py`. `tests/model_golden/analytic.py` has about 2 more UP006 errors (`List` annotations) |
| `black --check` | measured at 29c9b87e: only `cases.py` fails, and it failed before this spec |

The 6 new test targets are `history_domain`, `domain_fault`, `regions`, `update_domain_fault`,
`golden_domain_fault` and `golden_regions`. The model core runs went to the end
(`--no-fail-fast`).

## Failed tests

Known baseline failure (same in both runs): `tests/update_fault.rs`
`gold_uncut_advanced_1_gives_the_reference_unit_ids`.

Failures at `2a14629b` (2, in both runs), fixed in `0e291dc0`. They were caused by the end-review fix of `2a14629b`
("a sign entry with no feature is a load error"). Both tests used a `positive` region entry with
a point and a vector and no `feature` to make the fold frame blocked. This now gives the load
error `a positive or negative region entry has no source feature`.
- `tests/fold_build.rs` `s5::s5_regions_on_the_frame_block_the_frame_and_its_fold`
  (line 850: `engine: Recipe { path: "model.features[1] (s1).regions[0].feature", ... }`).
- `tests/update_fold.rs` `s6_a_blocked_folded_feature_gives_blocked_and_not_the_old_fold`
  (line 548: `add the region: Recipe { path: "model.features[0] (s1).regions[0].feature", ... }`).

Fix (`0e291dc0`): the entry gets the foliation `g` as its source, so the test still checks that
a region on a fold frame blocks the frame and its fold. After the fix,
`cargo test --release --test fold_build --test update_fold` gives 46 and 27 passed, 0 failed;
`cargo fmt --check` and `cargo clippy --release --all-targets -- -D warnings` pass. The full
suites were not run again after this test-only change.

Python, not caused by this spec:
`tests/fault_evaluation/test_native_field.py::test_unconformity_region_uses_native_path` fails at
the start commit `97408bd3` and at HEAD with the same assertion (`feature_value` returns `None`).
It is not in `baseline.md`.

## End review

The end review (opus) gave 2 major and 3 minor findings. Fixed in `2a14629b`:
- the unit after a domain fault event with no unconformity is an error (FR-020);
- the default group name in a list is found by that name (FR-019);
- a sign entry with no feature is a load error (edge case);
- a frame that cannot be set leaves the holder stale.

Recorded, not changed: every fold event younger than the first domain fault event is an error,
also one that cannot fold it (plan D1 item 5, cascade row 11 A).

## Requirement coverage

Rust tests are in `packages/loop_model_core/tests/`.

| Requirement | Test |
|---|---|
| FR-001 | `domain_fault.rs` `s2_the_instructions_of_a_domain_fault_are_ok`, `s2_a_domain_fault_with_no_data_rows_gives_an_error_that_names_it`; `golden_domain_fault.rs` `domain_fault_instructions_are_the_reference` |
| FR-002 | `golden_domain_fault.rs` `domain_fault_instructions_are_the_reference`; `instructions` fixtures `an_domain_fault.json`, `onlap_domain__domain_surface.json` |
| FR-003 | `domain_fault.rs` `s2_the_faults_and_the_cut_by_of_a_domain_fault_act_as_for_a_foliation`, `sc011_a_pli_domain_fault_gives_the_unit_ids_of_each_side`, `sc011_a_p2_domain_fault_gives_the_unit_ids_of_each_side` |
| FR-004 | `domain_fault.rs` `s2_a_free_domain_fault_with_crops_builds_before_the_cropped_features`, `s2_a_cropped_foliation_has_no_value_on_the_other_side`, `sc011_*` |
| FR-005 | `history_domain.rs` `s1_event_with_both_lists_loads`, `s1_group_function_gets_the_crop_of_its_side`, `s1_explicit_domain_crop_replaces_the_derived_crop`, `s1_nested_event_gives_both_crops_outer_first` |
| FR-006 | `domain_fault.rs` `s2_the_domain_fault_displaces_no_point`, `sc009_the_unit_ids_follow_the_side_of_the_domain_fault` |
| FR-007 | `regions.rs` `s4_everywhere_gives_the_values_of_no_entry`, `s4_a_foliation_source_gives_the_positive_and_negative_side`, `s4_a_domain_fault_source_gives_the_positive_and_negative_side`, `s4_a_fault_source_gives_the_positive_and_negative_side`. Difference 1: `s4_a_region_with_no_point_and_no_vector_has_the_same_sides`. Difference 2: `s4_outside_the_support_the_side_is_the_sign_of_the_clamped_source_value` |
| FR-008 | `regions.rs` `s4_a_fold_frame_as_a_source_blocks_the_holder_and_the_report_names_it`, `s4_a_region_on_a_fold_kind_stays_blocked`, `s4_a_region_on_a_splay_main_fault_stays_blocked` |
| FR-009 | `regions.rs` `s4_the_default_point_is_the_row_with_the_smallest_value_and_the_default_vector_its_gradient`, `s4_a_gradient_of_length_0_is_an_error_that_names_the_feature_and_the_entry`, `s4_where_a_crop_removes_the_source_value_the_distance_gives_the_side`, `s4_a_sign_entry_with_no_feature_is_a_load_error_that_names_the_entry` |
| FR-010 | `regions.rs` `s4_a_fault_with_a_negative_region_displaces_0_outside_it`; `update_domain_fault.rs` `s3_a_region_edit_of_a_fault_solves_the_features_that_it_acts_on` |
| FR-011 | `update_domain_fault.rs` `s3_a_data_edit_of_the_domain_fault_solves_only_the_domain_fault`, `s3_a_setting_of_the_domain_fault_solves_only_the_domain_fault`, `s3_a_crop_edit_of_a_foliation_starts_no_solve`, `s3_a_region_edit_of_a_foliation_starts_no_solve`, `s3_a_new_solve_of_the_domain_fault_that_crops_a_fault_solves_what_the_fault_acts_on` |
| FR-012 | `update_domain_fault.rs` `s5_a_saved_model_loads_with_no_solve_and_the_same_values`, `s5_a_fields_file_with_no_regions_key_sets_the_frame_from_the_loaded_fields`, `s5_a_holder_whose_region_source_is_not_loaded_stays_stale` |
| FR-013 | `regions.rs` (all `s4_*` build and report no block); `domain_fault.rs` `s2_a_free_domain_fault_with_crops_builds_before_the_cropped_features`; the changed tests of T013 (`unconformity.rs`, `instructions.rs`, `update_fault.rs` and others) |
| FR-014 | `golden_domain_fault.rs` and `golden_regions.rs` (no Python in the Rust path) |
| FR-015 | `history_domain.rs` `s1_older_fault_acts_only_on_its_side`, `s1_acts_on_item_on_the_other_side_is_an_error`; `domain_fault.rs` `sc010_an_older_fault_of_the_positive_list_has_no_displacement_on_the_negative_side` |
| FR-016 | `domain_fault.rs` `s2_a_zero_surface_outside_the_box_gives_the_crossing_error`, `s2_a_free_domain_fault_with_a_zero_surface_outside_the_box_still_builds` |
| FR-017 | `history_domain.rs` `s1_no_event_loads_as_before`; `domain_fault.rs` `s2_a_free_domain_fault_with_crops_builds_before_the_cropped_features` |
| FR-018 | `ROADMAP.md`: the decision entry of spec 026 (T021) |
| FR-019 | `history_domain.rs` `s1_older_event_in_no_list_is_an_error`, `s1_older_event_in_both_lists_is_an_error`, `s1_item_that_is_not_older_is_an_error`, `s1_lists_name_groups_and_units`, `s1_group_with_a_default_name_is_found_by_that_name` |
| FR-020 | `history_domain.rs` `s1_list_that_is_not_consecutive_is_an_error`, `s1_end_of_a_list_ends_a_group`, `s1_unit_after_the_event_with_no_unconformity_is_an_error` |
| FR-021 | `history_domain.rs` `s1_younger_fault_acts_on_both_sides_and_on_the_domain_fault`, `s1_younger_erode_truncates_the_domain_fault`, `s1_fold_event_younger_than_the_event_is_an_error`, `s1_fold_event_folds_only_its_side`, `s1_fold_in_the_other_list_does_not_count` |
| FR-022 | `domain_fault.rs` `sc009_the_unit_ids_follow_the_side_of_the_domain_fault`; `golden_domain_fault.rs` `domain_fault_ids_are_the_reference` |
| FR-023 | `convert_v2.rs` `domain_crops_two_cropped_groups_stay_two_groups`, `domain_crops_with_the_same_keep_do_not_keep_the_group`, `domain_crops_of_a_fault_stay_on_the_declared_fault` |
| SC-001 | `golden_domain_fault.rs` `domain_fault_instructions_are_the_reference`; `golden_regions.rs` (the `an_regions` case); `onlap_domain_ids_and_values_are_the_reference` is ignored (see "Possible spec 020 defects") |
| SC-002 | `golden_domain_fault.rs` `domain_fault_ids_are_the_reference`; `golden_regions.rs` `region_ids_are_the_reference` |
| SC-003 | `golden_domain_fault.rs` `domain_fault_values_and_nan_points_are_the_reference`; `golden_regions.rs` `region_values_and_nan_points_are_the_reference` (points inside the support of each source only) |
| SC-004 | `update_domain_fault.rs` `s3_*` (see FR-011 and FR-010) |
| SC-005 | `regions.rs` `s4_everywhere_*`, `s4_a_foliation_source_*`, `s4_a_domain_fault_source_*`, `s4_a_fault_source_*` |
| SC-006 | `regions.rs` `s4_the_same_points_in_reverse_order_give_the_same_values` |
| SC-007 | `update_domain_fault.rs` `s5_a_saved_model_loads_with_no_solve_and_the_same_values` |
| SC-008 | `golden_domain_fault.rs` (builds from the recipe to unit ids; no Python call) |
| SC-009 | `domain_fault.rs` `sc009_the_unit_ids_follow_the_side_of_the_domain_fault` |
| SC-010 | `domain_fault.rs` `sc010_an_older_fault_of_the_positive_list_has_no_displacement_on_the_negative_side`, `s2_a_zero_surface_outside_the_box_gives_the_crossing_error` |
| SC-011 | `domain_fault.rs` `sc011_a_pli_domain_fault_gives_the_unit_ids_of_each_side`, `sc011_a_p2_domain_fault_gives_the_unit_ids_of_each_side` |

Python tests of T023: `tests/unit/utils/test_regions.py` (`test_region_everywhere_can_be_constructed`)
and `tests/unit/modelling/test_region_loader_026.py`
(`test_region_entry_with_point_and_vector_evaluates`, `test_region_everywhere_without_feature`).

## Ignored tests

20 ignored tests in `loop_model_core` (baseline 18). The 2 new ones are a spec 020 converter
defect:
`golden_domain_fault.rs` `onlap_domain_ids_and_values_are_the_reference` and `convert_v2.rs`
`groups_onlap_entry_of_the_younger_group_gives_an_onlap`.
The 14 ignored tests of `loop_interpolation_core` are the same as the baseline.

## Possible spec 020 defects

`onlap_domain` is ignored. The converter returns no error but gives the note "group group_0 has no
unconformity to the group below: it becomes a free feature and its units are dropped: unit_0_high,
unit_0_low". Cause: `age_order` (rule R3) makes `group_1` older from its cut `keep: below` of
`group_0`. `keep_groups` (rule R5, `examples/convert_recipe/convert.rs` about line 870,
`entry_of(&below.feature, Onlap)`) accepts an onlap entry only on the lower group. But the entry
is on `group_0`, the younger group. 59 of 158 compared ids differ at the 166 points. A recipe with
the same onlap pattern and no domain fault fails the same way: the ignored test
`groups_onlap_entry_of_the_younger_group_gives_an_onlap` in `tests/convert_v2.rs` waits for the fix.

## Other records

- Python fixes (T023, commit `daf87ae5`): `_region` converts `point` and `vector` with
  `np.asarray(..., dtype=float)`; `RegionEverywhere` has `feature=None`; `an_regions` was made
  again with no patch and with an `everywhere` entry.
- Engine fixes found by T019 that match Python: a domain fault support has no domain growth
  (Python has no `domain` build argument), and a domain fault with no `tol` gets no `tol` solver
  setting.
- Why the `an_regions` source dips (T020): with the flat source (value `z - 250`),
  `Model::update` failed with `Instructions { feature: "top", reason: "regions[0]: the gradient of
  the source source at the point has the length 0" }`. The entry of `top` (positive on `source`,
  no point, no vector) needs the horizontal gradient of FR-009. A flat source has none, and the
  spec edge case requires this error. Python passed because it takes the vector from the first
  query point (FR-007 difference 1). The source is now `z - 250 - 0.2 (x - 500)`. Coverage kept:
  `upper` and `fault` still have a stated point and vector; the golden test compares only the
  points inside the support of each source (FR-007 difference 2); the zero-gradient error stays
  covered by `regions.rs` `s4_a_gradient_of_length_0_is_an_error_that_names_the_feature_and_the_entry`.
- The v3 recipe cache of `tests/common/v3.rs` is keyed by the converter hash and the case name
  only: a changed v2 recipe needs its cache folder in `target/tmp/v3` removed.

## Tasks marked [!]

None.
