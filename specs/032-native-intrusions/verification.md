# Verification (T018)

Record only. No code was changed.

- Date: 2026-12-20
- Machine: Apple M2 Pro, arm64, Darwin 24.6.0
- Commit: `c7071d5b46d43f7e9fc76afe21b50ca5d075c786` (branch `feat/032-native-intrusions`)
- Baseline: `baseline.md` (commit `85d6c8be`)

## Final run after spec 031 (T021)

- Merge of spec 031: commit `4c192d47`.
- Story 3 commits: `48f98ece` (T015), `74046818` (T016), `235f5a42` (T017), `939128fe` and `eaeeb15c` (review fixes).
- `cargo test --release --no-fail-fast` in `packages/loop_model_core` at `939128fe` (no Rust change after it): 70 binaries, 1497 passed, 0 failed, 26 ignored.
- The baseline failure `gold_uncut_advanced_1_gives_the_reference_unit_ids` no longer fails. Spec 031 changed `tests/update_fault.rs` in the merge: the test now has `#[ignore]` (known failure OP8 of spec 019). So it does not run in the default run.
- `cargo clippy --all-targets -- -D warnings`: pass. `cargo fmt --check`: pass.
- `ruff check` on the story 3 files: pass. `ruff check LoopStructural packages` gives 50 errors, all in files that spec 032 did not change.
- Story 3 Python tests: `tests/native/test_builder_intrusion.py` and `tests/native/test_v2_intrusion_example.py`: 21 passed (20 + 1).
- pytest (full run):

`.venv/bin/python -m pytest -q -rfE -p no:cacheprovider` at `eaeeb15c` (Python extensions rebuilt after the merge): 4012 passed, 2 failed, 159 skipped, 161 deselected, 1 xfailed (25 min 47 s). The 2 failures (`tests/unit/modelling/test_diagnostics_frames.py::test_native_built_faulted_feature_has_no_assembled_residuals`, `tests/unit/modelling/test_native_fault_frame.py::test_the_native_fault_frame_is_the_cg_fault_frame`) are in the 30 failures of `baseline.md`. No new failure. 28 baseline failures pass or do not run now (spec 031 merge).

## FR and SC coverage

Crate tests are in `packages/loop_model_core/tests/`. "Unit" means the unit tests in `packages/loop_model_core/src/intrusion.rs`.

| ID | Requirement (short) | Test or evidence | Result |
| --- | --- | --- | --- |
| FR-001 | Engine builds the intrusion event; recipe accepts the settings; old recipes load unchanged | `intrusion.rs::us1_the_sill_is_built_and_is_not_an_event_that_is_not_built`; `intrusion_load.rs::load_a_valid_intrusion`, `placeholder_intrusion_is_still_not_built`; SC-003 (old recipes) | pass |
| FR-002 | Frame: 0 is the host gradient, 1 and 2 are orthogonal | Unit `centre_frame_is_orthonormal`, `centre_frame_z`, `gradient_of_a_flat_host_points_across_the_layering`; `intrusion_story2.rs::dyke_the_gradient_at_the_centre_is_along_x` | pass |
| FR-003 | Host is an older foliation or fault | Foliation: `intrusion.rs` sill tests. Fault: the dyke tests of `intrusion_story2.rs` (host `host_fault`, for example `dyke_the_gradient_at_the_centre_is_along_x`) and `intrusion_load.rs::load_a_host_that_is_an_older_fault_event`. | pass |
| FR-004 | Tabular and ellipsoid shapes; sign; world distances; host-gradient scale | Unit `tabular_sign_at_the_centre_and_outside_each_face`, `tabular_plan_faces`, `tabular_is_zero_on_the_margin`, `ellipsoid_sign_and_margin`, `coords_use_the_host_scale`; `intrusion.rs::us1_the_thickness_at_the_centre_is_50_metres`; `intrusion_story2.rs::ellipsoid_inside_points_are_negative_and_outside_points_are_positive` | pass |
| FR-005 | Data rows: contact, inside, outside, orientation; one unit; kind errors on other units | `intrusion_load.rs::rows_contact_gives_a_value_row_of_zero`, `rows_inside_gives_an_inequality_row_below_zero`, `rows_outside_gives_an_inequality_row_above_zero`, `rows_orientation_gives_a_normal_row`, `load_error_contact_row_on_a_unit_that_is_not_an_intrusion`, `load_error_outside_row_on_a_unit_that_is_not_an_intrusion`, `load_error_intrusion_has_no_contact_row`; `intrusion_cut.rs::unit_the_centre_has_the_id_of_the_intrusion` | pass |
| FR-006 | Residual fit; value = shape + residual; gradient = sum | `intrusion.rs::us1_the_contacts_have_a_mean_misfit_of_at_most_2_5_metres`, `us1_inside_points_are_negative_and_outside_points_are_positive`. No test of the gradient sum alone. | pass (gradient sum: no direct test) |
| FR-007 | FDI, directional regularisation, screening weight | `intrusion_weights.rs::scan_the_default_weights` (ignored scan, run with `--ignored`); `measurements.md` | pass (evidence: scan run in T013; the test is ignored by default) |
| FR-008 | FDI takes a screening weight; other features keep the default | Spec text (plan OP1: `ridge_factor`); SC-003 (no change on other features); `intrusion_load.rs::load_error_screening_is_negative` | pass |
| FR-009 | PLI or P2 gives the unsupported error | `intrusion_load.rs::load_error_method_pli_is_not_supported`. No test for P2. | pass (P2: no direct test) |
| FR-010 | Intrusion cuts older features and faults; own unit | `intrusion_cut.rs::cut_the_foliation_has_no_value_at_the_centre`, `cut_the_intrusion_has_a_value_everywhere`, `unit_the_centre_has_the_id_of_the_intrusion`, `unit_outside_the_intrusion_is_the_unit_of_the_foliation`, `faults_an_older_fault_has_no_value_and_no_displacement_inside`, `faults_an_empty_truncates_list_keeps_the_value_of_the_fault`, `a_younger_intrusion_cuts_the_older_intrusion` | pass |
| FR-011 | Younger fault displaces the intrusion | `intrusion_cut.rs::faults_a_younger_fault_moves_the_contacts_on_both_sides`, `faults_the_younger_fault_is_in_the_faults_of_the_intrusion`; `intrusion_story2.rs::faulted_the_contacts_on_both_sides_of_the_fault_have_a_mean_misfit_of_at_most_2_5_metres`, `faulted_the_faces_are_inside_and_outside_by_the_tolerance_on_both_sides` | pass |
| FR-012 | Edit solves only the intrusion and its dependents | `intrusion_cut.rs::impact_an_edit_of_a_contact_row_solves_only_the_intrusion`, `impact_an_edit_of_the_host_solves_the_host_and_the_intrusion` | pass |
| FR-013 | Surfaces and block model include the intrusion | `intrusion_cut.rs::block_model_has_the_id_of_the_intrusion_at_the_cell_centres_with_a_negative_value`, `surfaces_have_a_surface_and_a_value_map_entry_of_the_intrusion_unit` | pass |
| FR-014 | Build report gives the largest contact misfit | `intrusion.rs::us1_the_report_misfit_is_the_largest_value_at_the_contacts` | pass |
| FR-015 | Builder `add_intrusion`; old Python arguments rejected with a named error | `tests/native/test_builder_intrusion.py`: `test_hand_written_recipe_builds`, `test_to_dict_has_feature_and_event_in_call_order`, `test_frame_argument_is_not_supported`, `test_unknown_argument_is_a_type_error`, `test_host_can_be_a_handle`, `test_options_go_to_the_feature_entry_and_the_event` | pass |
| FR-016 | v2 gallery has an intrusion example | `tests/native/test_v2_intrusion_example.py::test_sill_example_builds_the_sill` | pass |
| FR-017 | Python `create_and_add_intrusion` unchanged; its tests pass | `tests/unit/modelling/intrusions/test_intrusions.py` (9 tests, 9 passed in T018); `git diff` shows no change in `LoopStructural/` model code | pass |
| FR-018 | Host older in history; direction named | `intrusion_load.rs::load_error_host_is_younger_than_the_event`, `load_error_host_is_unknown`, `load_error_direction_is_zero`, `load_error_event_feature_is_not_declared` | pass |
| FR-019 | Default screening and anisotropy weights, recorded | `measurements.md` (scan of 54 cases; default screening 0.05, anisotropy [0.1, 1, 1]); `intrusion_weights.rs::scan_the_default_weights` | pass (evidence: document) |
| FR-020 | Recipe can set each weight | `measurements.md` (weights set per case in the scan through the recipe `screening` and `anisotropy`); `intrusion_load.rs::load_error_anisotropy_is_negative`, `load_error_screening_is_negative`. No test that a set value reaches the solver. | pass (no direct test) |
| FR-021 | Domain fault list can name the intrusion | `intrusion_cut.rs::domain_a_domain_fault_list_can_name_the_intrusion` | pass |
| SC-001 | Mean abs f at contacts at most 0.1 of the cell size (2.5 m on a 25 m cell) | `intrusion.rs::us1_the_contacts_have_a_mean_misfit_of_at_most_2_5_metres` (sill 0.59 m; thickness 49.92 m); `intrusion_story2.rs::ellipsoid_the_contacts_have_a_mean_misfit_of_at_most_2_5_metres` (0.155 m), `dyke_the_contacts_have_a_mean_misfit_of_at_most_2_5_metres` (0.678 m), `faulted_the_contacts_on_both_sides_of_the_fault_have_a_mean_misfit_of_at_most_2_5_metres` (0.41 m west, 0.48 m east) | pass |
| SC-002 | 0 isosurface closed (0 open edges) | `intrusion.rs::us1_the_zero_surface_is_closed_away_from_the_box_faces`; `intrusion_story2.rs::ellipsoid_the_zero_surface_is_closed_away_from_the_box_faces`, `dyke_the_zero_surface_is_closed_away_from_the_box_faces` | pass |
| SC-003 | No change with no intrusion (difference 0) | All crate tests and golden tests: 1497 passed, 0 failed. `baseline.md` and T018 comparison: no new failure. The test `gold_uncut_advanced_1_gives_the_reference_unit_ids` is ignored (OP8, spec 019). | pass |
| SC-004 | Gradient finite at 100 % of points | `intrusion.rs::us1_the_gradient_is_finite_at_10000_random_points` (sill). Unit `nan_node_is_filled_from_the_nearest`, `all_bad_nodes_give_an_error`. No gradient test for the ellipsoid. | pass (ellipsoid: no direct test) |
| SC-005 | Builder model equals recipe model (difference 0) | `tests/native/test_builder_intrusion.py::test_builder_model_equals_recipe_model` | pass |
| SC-006 | Build time: no limit; record the time | Sill test `us1_the_sill_is_built_and_is_not_an_event_that_is_not_built`: 6.17 s (upper bound of the build time, measured in T018). `measurements.md` has the build times of the scan. | pass (recorded) |

## Commands

| Command | Directory | Result |
| --- | --- | --- |
| `cargo test --release --no-fail-fast` (run at `11a27626`, end of wave 6) | `packages/loop_model_core` | 68 test binaries, 1484 passed, 1 failed, 24 ignored. The one failure is in the baseline. |
| `cargo test --release --no-fail-fast --test intrusion_story2 --test intrusion_weights --test intrusion --test intrusion_cut --test intrusion_load` (run at HEAD) | `packages/loop_model_core` | `intrusion` 7 passed, 1 ignored. `intrusion_cut` 13 passed. `intrusion_load` 20 passed. `intrusion_story2` 9 passed. `intrusion_weights` 0 passed, 1 ignored. 0 failed. |
| `cargo clippy --all-targets -- -D warnings` | `packages/loop_model_core` | Pass, no warning. |
| `cargo fmt --check` | `packages/loop_model_core` | Pass, no difference. |
| `maturin develop --release` | `packages/loop_model_core_py` | Pass. The Python extension is built from HEAD. |
| `.venv/bin/python -m pytest -q -rfE -p no:cacheprovider` | repository root | 3850 passed, 30 failed, 130 skipped, 117 deselected (27 min 22 s). |
| `.venv/bin/python -m pytest -q tests/unit/modelling/intrusions/` | repository root | 9 passed, 0 failed. |

Between `11a27626` and HEAD only these changed: the new test files `tests/intrusion_story2.rs` and `tests/intrusion_weights.rs`, two doc-comment lines in `src/instructions/mod.rs`, and documents. The intrusion test binaries were run again at HEAD.

## Comparison with baseline.md

### Cargo

| Item | Baseline | Now |
| --- | --- | --- |
| Test binaries | 65 | 68 |
| Passed | 1432 | 1484 |
| Failed | 1 | 1 |
| Ignored | 23 | 24 |

The one failure is `gold_uncut_advanced_1_gives_the_reference_unit_ids` in `tests/update_fault.rs`. It is also in the baseline. The passed count is 52 higher and the ignored count is 1 higher, because of the new intrusion tests.

### Pytest

| Item | Baseline | Now |
| --- | --- | --- |
| Passed | 3850 | 3850 |
| Failed | 30 | 30 |
| Skipped | 130 | 130 |
| Deselected | 117 | 117 |

The 30 names of the failing tests are the same as the 30 names in `baseline.md`. A script compared the two lists. It found no name that is only in the new run.

## New failures

None.

## Results

- SC-003 (no new failure on the full suite): met. Cargo and pytest show the same failures as `baseline.md` and no other.
- FR-017 (the Python intrusion path does not change): met. The 9 tests in `tests/unit/modelling/intrusions/` pass.

## SC-006: sill build time

The command `cargo test --release --test intrusion us1_the_sill_is_built -- --nocapture` ran the test `us1_the_sill_is_built_and_is_not_an_event_that_is_not_built`. It passed in 6.17 s on the machine above. The test does not print a separate build time. The 6.17 s covers the build of the sill and the checks of the test, so the build time is below 6.17 s.
