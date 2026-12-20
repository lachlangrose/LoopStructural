# Baseline test results (T001)

Record only. No code was changed. The rule for later tasks is "no new failure" against this file.

- Commit: `85d6c8be9b884f3df5e363eaacfe8937facb5469` (branch `feat/032-native-intrusions`)
- Date: 2026-12-20
- Machine: `Darwin MU00155573X 24.6.0 Darwin Kernel Version 24.6.0: Mon Jul 14 11:30:30 PDT 2025; root:xnu-11417.140.69~1/RELEASE_ARM64_T6020 arm64`

## Cargo

Directory: `packages/loop_model_core`.

1. `cargo test --release` stopped after the first failing test binary (`update_fault`). The test binaries after it did not run.
2. `cargo test --release --no-fail-fast` ran all test binaries. The numbers below are from this run.

| Item | Passed | Failed | Ignored |
| --- | --- | --- | --- |
| Total (65 test binaries, including doc-tests) | 1432 | 1 | 23 |
| `tests/update_fault.rs` | 47 | 1 | 1 |
| All other 64 binaries | 1385 | 0 | 22 |

Failing test:

- `gold_uncut_advanced_1_gives_the_reference_unit_ids` in `tests/update_fault.rs` (line 1371). Message: `390 of 464829 ids are different`.

The same test failed in both runs.

## Pytest

The first attempt did not start: no environment had the Python extensions.
The orchestrator then made `.venv` in the worktree (Python 3.13, the
packages of the spec 028 `.venv`, the repository and `loop_common`,
`loop_interpolation` editable, and `maturin develop --release` of
`loop_common_core_py`, `loop_interpolation_core_py`, `loop_model_core_py`
at the base commit).

Command: `.venv/bin/python -m pytest -q -rfE -p no:cacheprovider` in the
repository root (the `addopts` of `pyproject.toml` deselect
`golden_slow` and `example_gallery`).

Result: 3850 passed, 30 failed, 130 skipped, 117 deselected (29 min 46 s).
This is the same count as the spec 028 verification (P1).

Failing tests:

- `tests/fault_evaluation/test_native_faults.py::test_native_off_by_variable`
- `tests/fault_evaluation/test_native_faults.py::test_native_restore_matches_python[cutting_faults]`
- `tests/fault_evaluation/test_native_faults.py::test_native_restore_matches_python[f1_u0]`
- `tests/fault_evaluation/test_native_faults.py::test_native_restore_matches_python[f4_u0]`
- `tests/fault_evaluation/test_native_faults.py::test_native_restore_matches_python[f4_u3]`
- `tests/fault_evaluation/test_native_faults.py::test_native_used_by_default`
- `tests/fault_evaluation/test_native_field.py::test_gradient_on_fault_is_nan_and_warns_once`
- `tests/fault_evaluation/test_native_field.py::test_native_capture_matches_python[cutting_faults]`
- `tests/fault_evaluation/test_native_field.py::test_native_capture_matches_python[f1_u0]`
- `tests/fault_evaluation/test_native_field.py::test_native_capture_matches_python[f4_u0]`
- `tests/fault_evaluation/test_native_field.py::test_native_capture_matches_python[f4_u3]`
- `tests/fault_evaluation/test_native_field.py::test_native_capture_matches_python[faulted_fold]`
- `tests/fault_evaluation/test_native_field.py::test_native_capture_matches_python[onlap_domain]`
- `tests/fault_evaluation/test_native_field.py::test_native_capture_matches_python[plugin]`
- `tests/fault_evaluation/test_native_field.py::test_native_capture_matches_python[stopped_fault]`
- `tests/fault_evaluation/test_native_field.py::test_native_feature_value_exists`
- `tests/fault_evaluation/test_native_field.py::test_unconformity_region_uses_native_path`
- `tests/fault_evaluation/test_native_safety.py::test_bad_spec_raises_and_state_is_kept`
- `tests/fault_evaluation/test_native_safety.py::test_changed_displacement_is_used`
- `tests/fault_evaluation/test_native_safety.py::test_empty_points`
- `tests/fault_evaluation/test_native_safety.py::test_gil_is_released_during_restore`
- `tests/fault_evaluation/test_native_safety.py::test_nan_coordinate`
- `tests/fault_evaluation/test_native_safety.py::test_native_path_is_used`
- `tests/fault_evaluation/test_native_safety.py::test_one_thread_equals_all_threads`
- `tests/fault_evaluation/test_native_safety.py::test_second_call_reads_no_file_and_keeps_chain`
- `tests/fault_evaluation/test_native_safety.py::test_two_threads_equal_single_thread`
- `tests/native/test_instruction_fixtures.py::test_there_is_one_file_for_each_name`
- `tests/native_build/test_problem_inputs.py::test_solve_field_is_unchanged`
- `tests/unit/modelling/test_diagnostics_frames.py::test_native_built_faulted_feature_has_no_assembled_residuals`
- `tests/unit/modelling/test_native_fault_frame.py::test_the_native_fault_frame_is_the_cg_fault_frame`
