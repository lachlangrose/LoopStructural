# Baseline: test results of the base (T001)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Conditions

- Commit: `171ecb5cb79a4d308bedf3cd4a6ad494cb674b6b` (spec 021 finished, all 25
  tasks done). No code was changed for this file.
- Date: 2026-12-15.
- The comparison is `specs/021-native-mesh-fault-frames/verification.md`.
- The names of spec 021 exist: `instructions/frame.rs` (`mesh_frame`),
  `instructions/settings.rs` (`check_shared`), `Fault::frame:
  [crate::mesh::field::SupportField; 3]` (`fault/mod.rs`), `install_member`
  (`model/build.rs`), `Model::evaluate_fault_frame` and
  `UpdateReport::build_seconds` (`api.rs`).
- Python 3.13.2 and ruff 0.16.0 from a `.venv` of this worktree, made with
  `uv sync --extra native --extra tests --extra dev --extra export --extra inequalities`.
  The 3 binding packages are built from this worktree. `uv.lock` did not change.
- The orchestrator ran the commands (no sub agent). The Rust runs ran first. The
  Python runs ran at the same time as the wave 2 workers. The pytest runs used
  `--ignore=tests/native/test_faulted_fault_fixtures.py` (the file did not exist
  at the base) and `-p no:cacheprovider`.
- The Rust runs leave out the test target `update_mesh_fault` (it takes more than
  1 hour with `--features parallel`). Its base state is in the spec 021
  `verification.md`: 26 passed, 14 failed (the `[!]` tests of spec 021 T018, PLI
  fault frames that barely displace; spec 029 will fix the weights). The command
  is `cargo test --release --no-fail-fast --lib --test <each other target>`.

## Results

| Command | Result | Spec 021 `verification.md` |
|---|---|---|
| `cargo test --release --no-fail-fast` (all targets except `update_mesh_fault`) in `packages/loop_model_core` | 866 passed, 1 failed (known, OP8), 6 ignored (39 result lines), 11 min 28 s | 866 passed, 1 failed (OP8), 6 ignored (39 result lines) |
| `cargo test --release --features parallel --no-fail-fast` (same targets) | 866 passed, 1 failed (known, OP8), 6 ignored (39 result lines), 8 min 44 s | same counts (without `update_mesh_fault`) |
| `python3 packages/loop_common_core/tools/check_layers.py` | pass: exit code 0 | pass |
| `ruff check LoopStructural packages` | 50 errors | 50 |
| `pytest` | 32 failed, 3773 passed, 127 skipped, 117 deselected (24 min) | 32 failed, 3773 passed, 127 skipped, 117 deselected |
| `pytest -m golden_slow` | 8 failed, 57 passed, 24 skipped, 7 xfailed, 2 xpassed, 3951 deselected (48 min) | 8 failed, 57 passed, 24 skipped, 7 xfailed, 2 xpassed |

The failed Rust test (both runs): `update_fault`
`gold_uncut_advanced_1_gives_the_reference_unit_ids`, "390 of 464829 ids are
different" (OP8 of the base, the same number as spec 021).

## Failed tests of `pytest` (32)

Each name is in the spec 021 `baseline.md` (the cause: no `NativeModel` binding,
see there).

`tests/fault_evaluation/test_native_faults.py` (6):
`test_native_off_by_variable`, `test_native_restore_matches_python[cutting_faults]`,
`test_native_restore_matches_python[f1_u0]`, `test_native_restore_matches_python[f4_u0]`,
`test_native_restore_matches_python[f4_u3]`, `test_native_used_by_default`.

`tests/fault_evaluation/test_native_field.py` (11):
`test_gradient_on_fault_is_nan_and_warns_once`,
`test_native_capture_matches_python[cutting_faults]`, `[f1_u0]`, `[f4_u0]`, `[f4_u3]`,
`[faulted_fold]`, `[onlap_domain]`, `[plugin]`, `[stopped_fault]`,
`test_native_feature_value_exists`, `test_unconformity_region_uses_native_path`.

`tests/fault_evaluation/test_native_safety.py` (9):
`test_bad_spec_raises_and_state_is_kept`, `test_changed_displacement_is_used`,
`test_empty_points`, `test_gil_is_released_during_restore`, `test_nan_coordinate`,
`test_native_path_is_used`, `test_one_thread_equals_all_threads`,
`test_second_call_reads_no_file_and_keeps_chain`, `test_two_threads_equal_single_thread`.

`tests/native/test_instruction_fixtures.py` (3):
`test_the_anisotropy_file_has_the_2_directions`,
`test_the_profile_file_has_the_python_profile`,
`test_there_is_one_fields_file_for_each_faulted_case`.

`tests/native_build/test_problem_inputs.py` (1): `test_solve_field_is_unchanged`.

`tests/unit/modelling/test_diagnostics_frames.py` (1):
`test_native_built_faulted_feature_has_no_assembled_residuals`.

`tests/unit/modelling/test_native_fault_frame.py` (1):
`test_the_native_fault_frame_is_the_cg_fault_frame`.

## Failed tests of `pytest -m golden_slow` (8)

The same 8 names as the spec 021 `baseline.md`. Some golden values change from
run to run, so only the names are recorded.

- `tests/integration/test_recipe_examples.py::test_example_round_trip[fold_3_p2_fold]`
- `tests/model_golden/test_example_cases.py::test_example_case_matches_reference[...]`:
  `ex_basic_6_unconformities_and_faults`, `ex_basic_7_fault_parameters_a`,
  `ex_basic_7_fault_parameters_b`, `ex_basic_7_fault_parameters_c`,
  `ex_basic_7_fault_parameters_d`, `ex_fold_1_folded_foliation`,
  `ex_fold_3_p2_fold`.

## Pass rule of this spec

No new failed test and no new ruff error against this file. The known failures
are: OP8 (1 Rust test), the 14 `[!]` tests of `update_mesh_fault` (spec 021 T018,
PLI weights, spec 029), the 32 pytest names and the 8 golden_slow names above.
