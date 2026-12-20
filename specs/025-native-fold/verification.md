# Verification: spec 025

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Conditions

- Commit: `6877039e48c1aa5c1e19e33a14027329777100e7` plus the test fix commit `e4fbbe31`
  (a test file and docs only) (branch `feat/025-native-fold`, HEAD after the end review). Date: 2026-12-17. The base is `f2eb962dbb94a70bdaaccd6d3a14eff1e450a7ea`
  (`baseline.md`).
- Every number below comes from a run of this task on this commit. No older result is copied,
  except the numbers that are marked "from T007" and "from T042" (they are the old/new
  differences of the reference files, which exist only at the moment of the regeneration).
- The Python bindings were built again from this commit with the command of `baseline.md`
  (`uv sync ... --reinstall-package ...`), then `git checkout uv.lock`.
- Pass rule: no new failed test and no new ruff error against `baseline.md`.

## Commands

| Command | Result |
|---|---|
| `cargo fmt --check` in `packages/loop_model_core` | pass (exit code 0) |
| `cargo fmt --check` in `packages/loop_interpolation_core` | pass (exit code 0) |
| `cargo clippy --all-targets -- -D warnings` in `packages/loop_model_core` | pass (0 warnings) |
| `cargo clippy --all-targets --features parallel -- -D warnings` in `packages/loop_model_core` | pass (0 warnings) |
| `cargo clippy --all-targets -- -D warnings` in `packages/loop_interpolation_core` | pass (0 warnings) |
| `cargo check --all-targets` in `packages/loop_model_core_py` | pass |
| `cargo check --all-targets` in `packages/loop_interpolation_core_py` | pass |
| `cargo test --release --no-fail-fast` in `packages/loop_interpolation_core` | 306 passed, 0 failed, 14 ignored (30 test targets). Baseline 304 passed, 0 failed, 14 ignored |
| `cargo test --release --no-fail-fast` in `packages/loop_model_core` | 1164 passed, 1 failed, 15 ignored (49 test targets). The failed test is the known OP8 test, see "Failed tests". Baseline 1004 passed, 1 failed, 14 ignored (46 test targets) |
| `cargo test --release --features parallel --no-fail-fast` in `packages/loop_model_core` | 1164 passed, 1 failed, 15 ignored (49 test targets). Same as the serial run: the failed test is the known OP8 test |
| `python3 packages/loop_common_core/tools/check_layers.py` | pass (exit code 0) |
| `ruff check LoopStructural packages` | 50 errors (8 fixable). Same number as the baseline; none of the 6 Python files changed by this spec has an error |
| `uvx black --check` on the 6 Python files of `git diff --name-only f2eb962d HEAD -- '*.py'` | pass (6 files unchanged) |
| `.venv/bin/python -m pytest packages/loop_interpolation/tests` | 744 passed, 34 skipped (263 s) |
| `.venv/bin/python -m pytest tests/model_golden -k "an_fold or ex_fold" -m "golden_slow or not golden_slow"` | 6 passed, 2 xfailed, 108 deselected (84 s). Baseline 1 failed, 5 passed, 2 xfailed |
| `.venv/bin/python -m pytest` (root, default options) | 29 failed, 3786 passed, 127 skipped, 117 deselected (1044 s). All 29 fail at the base too; no new failed test, see "Failed tests". Before the test fix: 41 failed, 3774 passed (12 new failures, group A) |

The numbers of passed tests are the sums of the lines `test result` of all test targets of the
package (unit tests, integration tests and doc tests). The `cargo test` commands ran to the
end (`--no-fail-fast`). The `update_mesh_fault` target has 36 passed, 0 failed, 7 ignored
(727 s); `update_fault` has 47 passed, 1 failed, 1 ignored (337 s).

`baseline.md` has no result of the root `pytest`. To find the new failures, the 41 failed
tests of the first run were run again on the base source tree (`git archive f2eb962d`, with the
Python code of the base and the same installed bindings): the 29 tests of group B below failed
there too, and the 12 tests of group A passed. Group A is now fixed (see below) and the root
`pytest` was run again: only the 29 tests of group B fail.

### Failed tests

Group A: 12 failures of this spec, fixed (the pass rule is met: no new failed test).
`tests/unit/modelling/test_fold_constraint_frames.py::test_fold_rows_follow_curved_directions_pli_p2[frame_case0..11-pli_fold]`.
Cause: FR-021 (plan OP9, task T003). The Python discrete fold rows have the measure weight on the
row weight (`w * element_volume_factors`) and no raw volume on `A`. The test still built the
expected rows of the `pli_fold` family as `volume * (direction . gradient)`. This was a gap of
the plan: the test file was in no task. The maintainer decided to fix the expected value of the
test and not the code. The change: the expected `A` is `direction . gradient` (no volume factor).
The test also checks the effective row: the recorded `A` multiplied by the recorded row weight
equals `10.0 * element_volume_factors(support) * (direction . gradient)` (10.0 is the default
`fold_orientation`), so the measure weight is still tested. The `p2_fold` family did not change.
The code was not changed. The test file passes (372 passed) and the root `pytest` has no new
failure.

Group B: failures that exist at the base (29 tests, not new). The cause is the same for all of
them: the Python code asks for the `NativeModel` of `loop_model_core` (the check
`NATIVE_MODEL_VERSION == 3` in `LoopStructural/modelling/core/_native_model.py`), and the
bindings have no `NativeModel` (removed by an earlier spec), so `restore_points` gives `None`.
Files: `tests/fault_evaluation/test_native_faults.py` (6), `test_native_field.py` (11),
`test_native_safety.py` (9), `tests/native_build/test_problem_inputs.py::test_solve_field_is_unchanged`,
`tests/unit/modelling/test_diagnostics_frames.py::test_native_built_faulted_feature_has_no_assembled_residuals`,
`tests/unit/modelling/test_native_fault_frame.py::test_the_native_fault_frame_is_the_cg_fault_frame`.

Rust (known, OP8, same as the baseline): `update_fault`
`gold_uncut_advanced_1_gives_the_reference_unit_ids`: `changed reference ids: below=304520 above=2150`.

Fold goldens: `ex_fold_3_p2_fold` in `test_example_case_matches_reference` failed at the base
(`surface_distance s0@-329.74: 21789.17 > 10.0`). It **passes now**, against the new reference of T007.

## Requirement coverage

Rust tests are in `packages/loop_model_core/tests/` unless a path says other.

| Requirement | Test (all pass in the run above) |
|---|---|
| FR-001 | `fold_build.rs` `s5_the_frame_is_the_analytic_frame_and_is_built_first`; `golden_fold.rs` `sc001_instructions_*` |
| FR-002 | `fold_build.rs` `s5_fold_instructions_have_the_weights_of_the_recipe`, `s5_instructions_run_no_solve`, `s5_the_mean_lineation_is_the_axis`, `s5_no_axis_gives_a_fitted_rotation_profile`, `s5_a_given_axis_is_in_the_report`; `sc001_instructions_*` |
| FR-003 | `golden_fold.rs` `sc001_*`, `sc002_*`, `sc003_*`; the geometry tests `geometry_*` of `fold_build.rs`; the differences from Python are in "Limits" |
| FR-004 | `fold_build.rs` `s5_p2fold_builds_with_both_sample_rules`, `s5_fdi_gives_the_method_change_warning`, `s5_p1_cn_is_an_instructions_error`, `s5_the_methods_name_their_errors` |
| FR-005 | `golden_fold.rs` `sc002_angles_*`; unit tests of `src/fold_fit/` |
| FR-006 | `golden_fold.rs` `sc003_fit_*`; unit tests of `src/fold_fit/` (`lm.rs`, `svariogram.rs`, `profile.rs`, `mod.rs`); `sc011_an_fold_evaluates_from_the_recipe` |
| FR-007 | `fold_history.rs` `profiles_load_and_round_trip`, `profiles_with_*_are_refused`; `update_fold.rs` `s6_a_supplied_limb_profile_is_not_fitted_and_the_job_uses_it` |
| FR-008 | `golden_fold.rs` `sc003_fit_*` |
| FR-009 | `update_fold.rs` (`fold_report` checks of the `s6_*` tests); `golden_fold.rs` `sc002_*`, `sc003_*` |
| FR-010 | `update_fold.rs` `s6_an_edit_of_*`, `s6_a_change_of_the_fold_frame_solves_the_folded_feature_again`, `s6_a_failed_fit_gives_instructions_and_keeps_the_values_before_the_edit` |
| FR-011 | `update_fold.rs` `s6_an_edit_of_*` (1 test for each edit) |
| FR-012 | `fold_build.rs` `s5_a_folded_fold_frame_is_built_between_its_frame_and_its_fold`; `golden_fold.rs` `sc001_*ex_fold_2_refolded_folds` |
| FR-013 | `fold_build.rs` `s5_the_lu_solver_is_for_fold_frames_only`; `golden_fold.rs` `gold_resolve_ex_fold_2_refolded_folds` |
| FR-014 | `fold_build.rs` `s5_a_pli_frame_is_the_analytic_frame`, `s5_a_p2_frame_is_the_analytic_frame`, `s5_a_frame_with_no_coordinate_2_data_builds`; `golden_fold.rs` `gold_resolve_ex_fold_1_folded_foliation` |
| FR-015 | `update_fold.rs` `s6_a_fault_on_the_frame_is_built_before_the_frame_and_the_folded_feature`, `s6_a_fault_on_the_folded_feature_leaves_the_angles_of_the_raw_data`, `s6_a_change_of_the_fault_displacement_builds_the_folded_feature`; `golden_fold.rs` `gold_faulted_*` |
| FR-016 | `update_fold.rs` `s7_*`; `fields_file.rs` (round trip of 1 `SavedFold`) |
| FR-017 | `fold_build.rs` `s5_the_folded_group_gives_the_stated_ids`, `s5_a_folded_function_with_no_type_is_a_mesh_function_in_interfaces_mode`; `unconformity.rs` (a folded foliation is a base, a cut by a frame is blocked); `instructions.rs` blocked test; `history_relations.rs` placeholders |
| FR-018 | `fold_history.rs` `fold_event_folds_the_older_foliation`, `own_fold_frame_wins_and_settings_merge`, `two_fold_events_need_an_own_frame`, `two_fold_events_with_an_own_frame_are_no_error`, `faults_and_fold_frames_are_not_folded`, `event_frame_must_be_a_fold_frame`, `event_with_no_frame_changes_no_feature`, `replace_of_a_fold_event_gives_a_new_solve_of_the_function_only` |
| FR-019 | `fold_build.rs` `s5_a_foliation_with_a_fold_block_has_the_same_instructions`, `s5_a_foliation_with_a_frame_block_is_blocked`; `fold_history.rs` `folded_foliation_with_no_type_is_a_mesh_function_of_its_group` |
| FR-020 | no Python in the Rust path: all Rust tests above run with no Python (`sc011_an_fold_evaluates_from_the_recipe`) |
| FR-021 | SC-013 tests; `packages/loop_interpolation/tests/test_discrete_fold_interpolator.py::test_rows_have_the_measure_weight`, `test_p2_fold_interpolator.py::test_rows_have_the_measure_weight`; the regenerated references (T007, T042) |
| FR-022 | `fold_history.rs` `recipe_with_no_new_key_loads_and_builds` |
| FR-023 | `ROADMAP.md`: the entry "Measure weight of the fold rows (spec 025)" and the step 8 status |
| SC-001 | `golden_fold.rs` `sc001_instructions_an_fold`, `_ex_fold_1_folded_foliation`, `_ex_fold_2_refolded_folds`, `_ex_fold_3_p2_fold`; `sc001_solve_order_an_fold`, `_ex_fold_1_folded_foliation`, `_ex_fold_2_refolded_folds`; `sc001_solve_order_ex_fold_3_p2_fold` is ignored (see "Ignored tests") |
| SC-002 | `golden_fold.rs` `sc002_angles_*` (4 cases) |
| SC-003 | `golden_fold.rs` `sc003_fit_*` (4 cases) |
| SC-004 | `golden_fold.rs` `gold_resolve_an_fold`, `gold_resolve_ex_fold_1_folded_foliation`, `gold_resolve_ex_fold_2_refolded_folds`, `gold_resolve_ex_fold_3_p2_fold` (re-solve tier; `an_fold` also the analytic check) |
| SC-005 | `golden_fold.rs` `gold_ids_an_fold`, `gold_ids_ex_fold_2_refolded_folds` |
| SC-006 | `update_fold.rs` `s6_an_edit_of_the_frame_data_builds_the_frame_and_the_folded_feature`, `s6_an_edit_of_a_fold_weight_builds_the_folded_feature_only`, `s6_an_edit_of_the_data_of_a_flat_foliation_builds_it_only` |
| SC-007 | `update_fold.rs` `s6_an_edit_of_fold_axis_`, `_av_fold_axis_`, `_limb_wl_`, `_limb_calculate_wavelength_`, `_limb_profile_type_`, `_axis_wl_`, `_axis_profile_type_`, `_each_fold_weight_`, `_invert_fold_norm_`, `_limb_profile_`, `_axis_profile_` (`..._builds_the_folded_feature_only`) |
| SC-008 | `update_fold.rs` `s6_a_supplied_limb_profile_is_not_fitted_and_the_job_uses_it` (source `Supplied`, no S-variogram; see "Limits": no fit counter) |
| SC-009 | `golden_fold.rs` `gold_faulted_builds_the_fault_before_the_fold_frame`, `gold_faulted_limb_angles_are_the_reference`, `gold_faulted_values_are_the_reference`, `gold_faulted_the_fault_displacement_moves_the_unit_back`; `update_fold.rs` `s6_a_fault_on_*` |
| SC-010 | `update_fold.rs` `s7_save_and_load_give_no_solve`, `s7_the_folds_key_has_the_python_keys`, `s7_no_folds_key_leaves_the_folded_feature_stale`, `s7_a_folded_fold_frame_with_no_fold_state_loads_stale`, `s7_a_loaded_faulted_fold_frame_has_the_fault_on_all_coordinates` |
| SC-011 | `golden_fold.rs` `sc011_an_fold_evaluates_from_the_recipe` |
| SC-012 | `golden_fold.rs` `sc012_history_fold_event_equals_the_explicit_fold` |
| SC-013 | `packages/loop_interpolation_core/tests/mesh_measure_weights.rs` `fold_rows_have_the_measure_weight_p1`, `fold_rows_have_the_measure_weight_p2`, `fold_frame_orthogonal_rows_have_the_measure_weight` (fixtures `row_weights_fold_split_p1.json`, `row_weights_fold_split_p2.json`) |

## Changed fold references (FR-021)

### T007: the 4 model golden references

Reason written in each `reference.json`: "spec 025 FR-021: fold rows have the measure weight".
The numbers are the largest old/new differences of the surface level values and of the misfit,
from T007 (the old files do not exist any more). The unit ids and the NaN masks are identical in
all cases. No case is insensitive.

| Case | Largest difference |
|---|---|
| `an_fold` | `s0` surface level 9.59. `s0` misfit, first value 16.24 -> 8.37, second 4.585 -> 4.624. `s1` frame less than 1e-7 |
| `ex_fold_1_folded_foliation` | `s0` level 229.9. `s0` misfit 5.274 -> 5.176. `s1` unchanged. The case was insensitive to spec 029 and is sensitive to spec 025 |
| `ex_fold_2_refolded_folds` | `s1__0` level 369.3, `s0` level 24.3. `s0` misfit 5.039 -> 5.431. `s1__0` misfit about 6e-3. `s2__0` less than 1e-8 |
| `ex_fold_3_p2_fold` | `s0` level 255.4. `s0` misfit 60.32 -> 41.61. `s1` less than 3e-8. The baseline failure of `test_example_case_matches_reference` is gone |

The regeneration also wrote new `uuid` values to `recipe.yaml` and a new float representation to
the `data.csv` of `ex_fold_3` (no change of a value, no change of code).

### T042: the 4 `loop_interpolation` fold goldens

Largest difference of the field, old/new, on a 15^3 probe grid (from T042):

| Golden | Value | Gradient |
|---|---|---|
| `fold_sparse__DFI` | 0.0996 | 0.2032 |
| `fold_sparse__P2Fold` | 0.0215 | 0.0731 |
| `refolded_sparse__DFI` | 0.0910 | 0.1849 |
| `refolded_sparse__P2Fold` | 0.0309 | 0.1261 |

Weight check: the json files hold only `w_min` and `w_max`. Each new weight is the old weight
times the measure factor, which is in [5/6, 5/3] (exact to float precision). The shape of `A`,
`nnz` and `A_fro` do not change; `WA_fro` is 1.05409 times the old value in all 12 fold
families. The files `FD` and `FDFold` were written again by `--update-golden` with float noise
only, and were restored from HEAD. `pytest packages/loop_interpolation/tests` passes (744 passed,
34 skipped, this run).

## Known failures

- `tests/model_golden/test_example_cases.py::test_example_case_matches_reference[ex_fold_3_p2_fold]`
  depends on the platform. The reference of T007 was made on macOS arm64. On macOS the case
  passes (`s0` orientation misfit 41.6). On Linux CI (x86_64), with the same code, it fails:
  `s0` orientation misfit 60.4 > 45.8 and `surface_distance s0@-74.33` 4909 > 10. Before this
  spec it was the other way round: the Linux reference passed on CI and the macOS build failed
  (`surface_distance s0@-329.74` 21789). The P2 fold solve does not settle on one answer, which
  is a P2 fold solve stability defect, not a reference error. The reference stays, and the case
  is `xfail(strict=False)` (CI fix of 2026-12-20).
- `ex_basic_7_fault_parameters_d` and `ex_fold_1_folded_foliation` of the same test are base
  defects (from spec 010) and are `xfail(strict=False)` from the 013 branch up.

## Ignored tests

15 ignored tests in `loop_model_core` (baseline: 14). 14 ignored tests in `loop_interpolation_core`
(same as the baseline: memory, timing and profile tests with `#[ignore]`, no fold test).

| Test | Reason |
|---|---|
| `golden_fold.rs` `sc001_solve_order_ex_fold_3_p2_fold` (new in this spec, P2) | "slow: the update solves a P2 fold". The same case is solved in `gold_resolve_ex_fold_3_p2_fold` (not ignored since f44b1cdf: supplied profile) and its instructions are compared in `sc001_instructions_ex_fold_3_p2_fold` |
| `update_mesh_fault.rs` 7 tests (`s4_frame_an_fault_throw_p2`, `s4_frame_an_fault_tip_p2`, `s4_frame_ex_fault_1_p2`, `s4_frame_ex_basic_7_p2`, `s5_the_ids_of_..._p2`, `s5_the_displacement_of_..._p2`, `s5_a_mesh_fault_with_trace_anisotropy_1_has_a_gradient_across_the_trace_p2`) | P2 mesh solves parked by spec 029 (too slow, 1 test fails at 029 with "dot 0.113 vs 0.05"); a later spec studies P2 speed |
| `update_fault.rs` `s3_a_faulted_foliation_differs_by_the_throw_across_the_fault_p2` | "fails at 029 (jump 99.98 vs throw 100, limit 1e-2); parked with slow P2 solves" |
| `instructions.rs` `golden_p2_builds_with_the_default_size` | slow: about 18 minutes in release |
| `instructions.rs` `rules_million_rows`, `data_read.rs` `million_rows_bad_last_row`, `observations.rs` `sc006_constraints_of_a_million_observations`, `history_edit.rs` `sc004_history_colour_edit_is_fast`, `unit_lookup.rs` `sc006_lookup_overhead` | 1 000 000 rows or timed tests: run with `--ignored` or `--include-ignored` |

## Tests that tasks changed

### T011 (supplied profiles, optional keys, positional folds)

`recipe_read.rs` and `history_read.rs` have no change: the new optional keys change no
expectation of them. The new file is `fold_history.rs` (15 tests).

### T028 (fold kinds are not blocked)

- `instructions.rs`: the blocked test no longer lists `folded` (a fold kind is not blocked; its
  instructions can give another error but not `Blocked`). New cases: a `fold_frame` with `regions`
  blocks itself, and the feature that it folds is blocked (`on_region_frame`). `framed` stays blocked.
- `history_relations.rs` and `observations.rs`: `fold_1` (a fold event with no frame) is no longer in
  `not_built_events`; `intrusion_1` stays.
- `unconformity.rs`: 2 new tests (a cut by a fold frame is blocked; a folded foliation as a base is
  not blocked). `update_foliation.rs`: no change.
- The case "a foliation with a `faults` name that is not a fault is blocked" was left out: the recipe
  load rejects such a recipe.

### T035 (fold state in the fields file)

`write_solved_fields` has a new argument (the folds map). The callers in `solved_fields.rs`,
`engine_update.rs`, `instructions_fault.rs`, `recipe_digest.rs`, `update_abutting_fault.rs`,
`update_faulted_fault.rs` and `update_mesh_fault.rs` pass `&Default::default()`. `solved_fields.rs`
still expects `{}` for a model with no fold. `fields_file.rs` has a new round-trip test of 1 `SavedFold`.

### Tests changed after their task

- The test fix commit: `test_fold_rows_follow_curved_directions_pli_p2` in
  `tests/unit/modelling/test_fold_constraint_frames.py` (the `pli_fold` expected rows, the measure
  weight is on the row weight, FR-021; see "Failed tests", group A).
- 7f9a6e05 (T033 triage): corrections of wrong tests in `fold_build.rs`, `unconformity.rs`,
  `observations.rs`, `golden_fold.rs` (the coordinate 2 with no data is the zero field, the
  `correct` alignment warning is in the `UpdateReport`, the SC-012 recipe needs unit rows for group
  `s0`). The code was right.
- The tolerance of `gold_faulted_limb_angles_are_the_reference`: 1e-8 -> 1e-4 degrees (the frame is
  solved by Rust; largest difference 2.17e-5, median 3.1e-7; FR-008 allows 0.1 degree).
- The tolerances of the 2 `lmdif` tests of T016: 1e-10 -> 1e-7 for the linear problem; the Fourier fit
  checks `nfev == 41`, `info == 1` and `x` within 1e-6 norm-relative (the forward-difference Jacobian
  limits scipy `leastsq` to about 3e-8 too).
- 3b5359bc (T039): the displacement check compares the faulted value with the unfaulted value at the
  restored point (`gold_faulted_the_fault_displacement_moves_the_unit_back`).
- f44b1cdf: `gold_resolve_ex_fold_3_p2_fold` re-solves with the supplied Python profile and is no
  longer ignored.
- d233ed1d: the alignment inversion check and the blocked `fold_report` test.
- 0c2d96cc and 6877039e (end review): the tests for the save and load fixes, the 4 small items and the
  group that uses the mesh rules.
- c290b987: the `faulted_fold` fixture and its Python reference were made again with `limb_wl 4500.0`
  (fixed, half of the coordinate range), because the old fixture had an ill-posed fit (see "Limits" 1).
  The Python fit of the new fixture: c0 -0.07854, c1 0.24699, c2 0.11158, w 4055.25. The tolerances
  (distance 10, angles 1e-4) did not change.

### Code outside the fold code that this spec changed

- `api.rs` `evaluate_gradients`: the start tetra size of the fault gradient is the Python
  `element_scale_parameter` (the smallest box step divided by 10). The largest box side gave NaN
  gradients far from a fault (5f3ad374; from an earlier fault spec). The fault tests pass.
- `load.rs` `buckets()` cell count (641bc951). The mesh fault instruction tests pass.

## "Not verified" items of the plan

Result from `baseline.md` (T001), and from the runs of this task:

| Item | Result |
|---|---|
| The `LoopStructural` and `loop_interpolation` copies of the fit code are equal | Differs (`_svariogram.py`, `fold_function/`). The port reference is the `LoopStructural` copy (the builder imports it); neither copy changed. `sc003_fit_*` pass against it |
| `data_tables` (gradient rows to normal rows) gives the Python interpolator tables | Agrees by the row counts of `baseline.md` (d). The rows of the 4 cases are equal to the Python rows (`sc001_instructions_*` pass) |
| The default `cgw` of a fold job is 0 and the buffer is 0.1 (OP14) | `cgw` 0.0 agrees. The buffer 0.1 is only the first growth: Python grows the box a second time (0.2, or the `buffer` of a folded fold frame). The engine copies the double buffer; `s5_the_support_has_the_double_buffer` passes (`an_fold` `s0` support origin -340) |
| A Fourier fit of the 4 golden cases converges in Python | Agrees: all 5 fits converge. `sc003_fit_*` compare the fit of the engine to them |

## Answers to the open points

OP1 to OP14: the managing session accepted the recommended default of each (plan "Answers").

| Id | Answer and result |
|---|---|
| OP1 | The angles and the fit use the raw data rows (not restored), as Python. FR-015 and story 6 scenario 2 were corrected in the spec. Test: `s6_a_fault_on_the_folded_feature_leaves_the_angles_of_the_raw_data` |
| OP2 | `FDI`, `PLI`, `P1`, `P2` and no type give `DFI` with the Python warning; `FDI_CN` and `P1_CN` give an `Instructions` error with the feature and the method. Tests: `s5_fdi_gives_the_method_change_warning`, `s5_p1_cn_is_an_instructions_error` |
| OP3 | `av_fold_axis` is read by presence, as Python. Test: `s5_the_mean_lineation_is_the_axis` |
| OP4 | `lu` is accepted for fold frames and folded features only; a foliation or a fault with `lu` keeps the spec 017 error. Test: `s5_the_lu_solver_is_for_fold_frames_only` |
| OP5 | `svario` has no effect; each top-level fold weight key gives 1 warning. Test: `s5_a_top_level_fold_weight_gives_a_warning` |
| OP6 | The trigonometric profile never fits (a Python defect, copied): the first guess is kept with a warning. No golden case uses it. See "Limits" |
| OP7 | MINPACK `lmdif` is ported to `fold_fit/lm.rs` (no new dependency). The T016 tolerances were changed (see above) |
| OP8 | FR-021 needs no code for the fold regularisation rows and the frame orthogonal rows (spec 029 did it); the code change is the orientation, axis and normalisation rows. The spec text was corrected. The tests of SC-013 check all kinds |
| OP9 | The measure factor goes on the row weight, not on `A`; `A *= vol` and `B *= vol` are removed; `B *= fold_normalisation` stays (the DFI target quirk). This causes the group A failure above (a test that expects the raw volume) |
| OP10 | A fold event with no `frame` folds no group and gives no error; a group older than 2 fold events gives the load error only if it has no own fold frame. Tests: `event_with_no_frame_changes_no_feature`, `two_fold_events_*` |
| OP11 | A history fold event uses the type `FoldSettings`, so it can carry `limb_profile` and `axis_profile`. No extra code |
| OP12 | `fold_axis`, then `av_fold_axis`, then the axis profile (Python order); a supplied `axis_profile` with the first two gives a warning and no error |
| OP13 | A fold frame takes 3 slots of `ModelSnapshot::features`; `Model::frame_slots` holds them; `evaluate_feature(name)` is coordinate 0. A coordinate 2 with no data is the zero field (spec 019 difference 6). Test: `s5_a_frame_with_no_coordinate_2_data_builds` |
| OP14 | Folded features: `cgw = settings.cgw.unwrap_or(0.0)`. The support is made from the model box grown by the first buffer (default 0.1) and then by the second buffer (0.2, or the `buffer` of a folded fold frame): the double buffer of Python. Test: `s5_the_support_has_the_double_buffer` |

Other decisions of the build: the T016 tolerances; the 1e-4 degree limb angle tolerance; the gradient
start scale of `evaluate_gradients`; the frame gradient rows stay gradient rows when the coordinate has
a normal row or 2 different values (as Python `add_data_to_interpolator`; else they become normal rows,
`ex_fold_2` `s2`); the S-variogram lag guard; the members of a fold frame may have different supports
when they load (`ex_fold_2`: `s1__0` a TetMesh, `s1__1` and `s1__2` grids); a folded fold frame saved
with no fold state stays stale on load; the T042 task for the `loop_interpolation` goldens; the choice
to regenerate the `faulted_fold` fixture with a fixed `limb_wl 4500`; `gold_resolve_ex_fold_3_p2_fold`
uses the supplied Python profile.

## Limits

Limits of the plan "Gaps and limits":

- OP1: the spec said that the angles use restored data. Python uses the raw data, and so does the engine.
- OP2: only the constant-norm methods (`FDI_CN`, `P1_CN`) give the FR-004 error; the other methods change
  to `DFI` with a warning, as Python.
- OP6: the trigonometric profile never fits (a Python defect, copied).
- OP8: FR-021 needs no code for the regularisation rows and the frame orthogonal rows.
- SC-008 has no fit counter (no fit hook). The test checks `limb.source == Supplied` and that the
  S-variogram is absent (0 fits is inferred, not counted).
- SC-009 has 1 Python reference (`faulted_fold`); a faulted folded fold frame has stated checks only.
- FR-009 gives no S-variogram for a loaded model (the Python fields file does not hold one).

Limits found during the build:

1. Ill-posed fixed limb wavelength (decision of the maintainer). With a fixed limb wavelength that is
   far too small for the frame coordinate, the Fourier fit aliases: the engine fit can differ from the
   Python fit away from the data, while both agree at the data (SC-003 holds). Two cases:
   - `ex_fold_3_p2_fold` (`limb_wl` 1 on a coordinate of about +-6850). Python: c0 -0.6031, c1 -1.0818,
     c2 -1.3858, w 1.000062. Rust: c0 -0.6029, c1 0.9381, c2 1.4866, w 0.999938. The angles are equal at
     the data to 0.005 degrees. With the Python profile supplied, the Rust `s0` equals the Python `s0`
     to a maximum of 0.0039 (median 0.0006). The shared golden of `tests/model_golden` did not change; the
     re-solve test uses the supplied profile.
   - The original `faulted_fold` (`limb_wl` 1.0 on about +-4500). Python: c1 -1.1397, c2 0.2946,
     w 1.000095. Rust: c1 0.2792, c2 -1.1436, w 0.999905. Rust-fit values against Python: median 8.35,
     maximum 32.5 (distance median 189, maximum 1899). With the Python profile supplied: median 0.095,
     maximum 2.97 (distance median 2.0, maximum 156). The fault rows agree at the 17550 barycentres
     (axis rows 0.0, dgz rows maximum 4.5e-7), so this is no fault defect. The fixture was made again
     with a fixed `limb_wl 4500.0`.
2. A loaded fold report always has the source `Fitted { converged: true }`, also for a supplied profile
   (the fields file has no source field).
3. With both `fold_axis` and `av_fold_axis` set, Python uses the mean lineation; the plan and the code
   use `fold_axis`.
4. The S-variogram uses the 2x range rule when the step guess gives more than 100000 lags (data points
   almost equal, for example 1e-6 apart on a range of 800). Python makes all the lags (about 4.5e8) and
   does not end in a useful time.
5. The group method rule (the mesh rules for fold kinds) has 2 copies: `instructions/mod.rs`
   `method_class` and `history/resolve.rs` `method_of`.
6. One faulted reference only (`faulted_fold`); no S-variogram after a load (see FR-009 above).
7. The `loop_interpolation` and `LoopStructural` copies of the fit code differ; only the
   `LoopStructural` copy is the port reference.

## What was not run

- `cargo test --release -- --ignored` (the 15 ignored tests of `loop_model_core`, the 14 of
  `loop_interpolation_core`). The slow P2 tests are parked (see "Ignored tests").
- `pytest -m example_gallery` and the `golden_slow` tests outside the 4 fold cases (they are not
  default options of `pyproject.toml`).
- `black --check` on all Python files of the repository: only the 6 files changed by this spec.
- The 12 failed tests of group A were not fixed (this task changes no code).
