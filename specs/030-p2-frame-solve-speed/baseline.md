# Baseline of spec 030 (T001)

<!-- Written in ASD-STE100 Simplified Technical English. -->

The rule of this spec is "no new failure" against this file.

## Run

| Item | Value |
|---|---|
| Commit | `2c12337f` (spec 029 tip `7fd53bb6` plus the spec 030 documents) |
| Date | 2026-12-17 |
| Machine | Intel Core i7-12700H (14 cores, 20 threads), 15 GiB RAM visible to WSL2, Ubuntu 24.04.1 LTS on WSL2 (kernel 6.6.87.2-microsoft-standard-WSL2) |
| Build | release (`cargo test --release`), default thread count |
| Python | `.venv` from `uv sync --extra native --extra tests --extra dev --extra export --extra inequalities` (bindings built by `uv sync`) |

The machine is not the development Mac of spec 029. The wall times below are
not comparable with the spec 029 times. Other work (pytest, a Python study
script) ran on the machine at the same time, so these times are not timing
results.

## `update_mesh_fault` (Rust)

Command (in `packages/loop_model_core`):
`cargo test --release --test update_mesh_fault -- --include-ignored --nocapture`.
`--include-ignored` runs the 7 P2 tests that spec 029 marked `#[ignore]`.

Result: 42 passed, 1 failed, 0 ignored. Wall time 5 h 34 min (20055 s of
tests). Peak memory 6.3 GiB.

The one failure is the spec 029 T014 failure:

- `s5_a_mesh_fault_with_trace_anisotropy_1_has_a_gradient_across_the_trace_p2`:
  "P2 at [500.0, 350.0, 450.0]: the gradient is not across the trace, dot
  0.11344712497162213" (limit 0.05).

This is the spec 029 T014 result. The iterations below are the same as the
spec 029 T014 table, for all 24 coordinates.

### Frame iterations (`check_frame`, c0 / c1 / c2)

| Case | PLI | PLI sum | P2 | P2 sum |
|---|---|---|---|---|
| `an_fault_throw` | 7437 / 1490 / 3788 | 12715 | 92185 / 6654 / 52886 | 151725 |
| `an_fault_tip` | 7035 / 1519 / 3894 | 12448 | 92185 / 7577 / 31165 | 130927 |
| `ex_fault_1_fault_only` | 7727 / 1155 / 3368 | 12250 | 95623 / 5732 / 75466 | 176821 |
| `ex_basic_7_fault_parameters_a` | 8307 / 1331 / 3288 | 12926 | 145339 / 6412 / 32519 | 184270 |

All 24 coordinates converge. The `10 * n_nodes` limits are PLI 564480,
550800, 550800, 570400 and P2 804100, 804100, 804100, 830540.

## Python

| Command | Result |
|---|---|
| `pytest packages/loop_interpolation` | 744 passed, 34 skipped, 0 failed (2 h 47 min, machine loaded) |
| `pytest` (repository root, `testpaths = tests`) | see "Root pytest" |
| `ruff check LoopStructural packages` | 50 errors before any change of this spec (known; the rule is no new error) |

Note: `black` is not installed in the `.venv`. The format commands of this
spec use `uvx black` (line length 100 from `pyproject.toml`).

### Root pytest

Result: 30 failed, 3785 passed, 127 skipped, 117 deselected (12 h 45 min, machine loaded).
The run started after the T002 and T003 Python files were in the tree, and before any
change of the Rust bindings (the installed bindings are the ones from `uv sync` at
`2c12337f`). The new files are not in the collected test paths of the root run
(`testpaths = tests`; the study script is not a test file). These 30 failures are the
baseline of the root suite:

- `tests/fault_evaluation/test_native_faults.py::test_native_restore_matches_python[f1_u0]`
- `tests/fault_evaluation/test_native_faults.py::test_native_restore_matches_python[f4_u0]`
- `tests/fault_evaluation/test_native_faults.py::test_native_restore_matches_python[f4_u3]`
- `tests/fault_evaluation/test_native_faults.py::test_native_restore_matches_python[cutting_faults]`
- `tests/fault_evaluation/test_native_faults.py::test_native_used_by_default`
- `tests/fault_evaluation/test_native_faults.py::test_native_off_by_variable`
- `tests/fault_evaluation/test_native_field.py::test_native_feature_value_exists`
- `tests/fault_evaluation/test_native_field.py::test_native_capture_matches_python[f1_u0]`
- `tests/fault_evaluation/test_native_field.py::test_native_capture_matches_python[f4_u0]`
- `tests/fault_evaluation/test_native_field.py::test_native_capture_matches_python[f4_u3]`
- `tests/fault_evaluation/test_native_field.py::test_native_capture_matches_python[cutting_faults]`
- `tests/fault_evaluation/test_native_field.py::test_native_capture_matches_python[plugin]`
- `tests/fault_evaluation/test_native_field.py::test_native_capture_matches_python[stopped_fault]`
- `tests/fault_evaluation/test_native_field.py::test_native_capture_matches_python[faulted_fold]`
- `tests/fault_evaluation/test_native_field.py::test_native_capture_matches_python[onlap_domain]`
- `tests/fault_evaluation/test_native_field.py::test_gradient_on_fault_is_nan_and_warns_once`
- `tests/fault_evaluation/test_native_field.py::test_unconformity_region_uses_native_path`
- `tests/fault_evaluation/test_native_safety.py::test_native_path_is_used`
- `tests/fault_evaluation/test_native_safety.py::test_second_call_reads_no_file_and_keeps_chain`
- `tests/fault_evaluation/test_native_safety.py::test_changed_displacement_is_used`
- `tests/fault_evaluation/test_native_safety.py::test_gil_is_released_during_restore`
- `tests/fault_evaluation/test_native_safety.py::test_two_threads_equal_single_thread`
- `tests/fault_evaluation/test_native_safety.py::test_one_thread_equals_all_threads`
- `tests/fault_evaluation/test_native_safety.py::test_empty_points`
- `tests/fault_evaluation/test_native_safety.py::test_nan_coordinate`
- `tests/fault_evaluation/test_native_safety.py::test_bad_spec_raises_and_state_is_kept`
- `tests/native/test_mesh_fixtures.py::test_mesh_fixture_is_current[box_delaunay_p1]`
- `tests/native/test_mesh_fixtures.py::test_mesh_fixture_is_current[box_delaunay_p2]`
- `tests/unit/modelling/test_diagnostics_frames.py::test_native_built_faulted_feature_has_no_assembled_residuals`
- `tests/unit/modelling/test_native_fault_frame.py::test_the_native_fault_frame_is_the_cg_fault_frame`

## Rust lint and format

The toolchain is `stable-x86_64-unknown-linux-gnu`, clippy 1.100. `rustfmt` and
`clippy` were added with `rustup component add rustfmt clippy` on 2026-12-17.

| Package | `cargo fmt --check` | `cargo clippy --all-targets -- -D warnings` |
|---|---|---|
| `loop_interpolation_core` | pass | 1 error before this spec: `needless_range_loop` in `src/mesh_method/view.rs:471` (test code; a lint of the newer clippy). The rule is no new error. |
| `loop_model_core` | pass | pass (2 manifest warnings about an unused dependency) |
