# Baseline test results for spec 028

This file records the test results of the base before the first change of spec 028.
No code was changed to make this file.

## Base

| Item | Value |
| --- | --- |
| Base commit of the build | `b6d966bc` (merge fix of the 027 surface cuts) |
| Commit of the test runs | `66a18611` (code equal to `1b38b5c0`) |
| HEAD when this file was written | `350d535d6916d99c32291d38d8ab930b47cb8191` |
| Source of the logs | `/private/tmp/claude-1057853553/s/945246794980/scratchpad/merge_tests/` |

The test runs were on the merge code before the fix commit `68b8ebbc`.
The runs use `--lib` and one `--test` for each `tests/*.rs`, except `update_mesh_fault`.
The `update_mesh_fault` test takes about 2 h. It was not run.

## Results

| Command | Result (raw count) | Log |
| --- | --- | --- |
| `cargo test` in `packages/loop_model_core`, serial (61 targets) | 1364 passed, 4 failed, 16 ignored | `model_serial.log` |
| `cargo test --features parallel` in `packages/loop_model_core` (61 targets) | 1368 passed, 3 failed, 16 ignored | `model_parallel.log` |
| `cargo test` in `packages/loop_model_core`, serial, after `68b8ebbc` (lib and 10 targets) | 423 passed, 0 failed, 1 ignored | `rerun_serial.log` |
| `cargo test --features parallel --test surfaces_model` after `68b8ebbc` | 31 passed, 0 failed | (build session) |
| `cargo test` in `packages/loop_interpolation_core` (30 targets) | 306 passed, 0 failed, 14 ignored | `interp.log` |
| `cargo test` in `packages/loop_io_core` (3 targets) | 22 passed, 0 failed, 0 ignored | `io.log` |
| `cargo clippy` in `packages/loop_model_core`, serial | exit 0 | `clippy_model.log` |
| `cargo clippy --features parallel` in `packages/loop_model_core` | exit 0 | `clippy_model_par.log` |
| `cargo clippy` in `packages/loop_interpolation_core` | exit 0 | `clippy_interp.log` |
| `cargo clippy` in `packages/loop_io_core` | exit 0 | `clippy_io.log` |
| `pytest` for `loop_interpolation` | 744 passed, 34 skipped, 0 failed (225 s) | `pytest_interp.log` |
| `ruff check LoopStructural packages` (run with `uvx ruff`, from the repository root) | 50 errors (8 fixable with `--fix`, unsafe fixes) | - |

## Failed tests in the raw runs

| Test | Serial | Parallel | Cause |
| --- | --- | --- | --- |
| `fault::region::tests::margin_agrees_with_contains` | failed | passed (region fix present) | merge of 026 and 027, fixed by `68b8ebbc` |
| `surfaces_model` `edge_a_blocked_group_skips_all_its_units_and_blocks_the_block_model` | failed | failed | merge, fixed by `68b8ebbc` |
| `surfaces_model` `edge_a_blocked_feature_gives_an_error_for_a_named_request_and_skips_for_all` | failed | failed | merge, fixed by `68b8ebbc` |
| `update_fault` `gold_uncut_advanced_1_gives_the_reference_unit_ids` | failed | failed | base failure, exists before the merge |

## Corrected state

The fix commit `68b8ebbc` fixed the 3 new failures.
The serial rerun (`rerun_serial.log`) has 423 passed and 0 failed.
The parallel `surfaces_model` run has 31 passed.
Only the base failure remains: `update_fault gold_uncut_advanced_1_gives_the_reference_unit_ids`.
Spec 028 must not make this test worse. It is not a regression of spec 028.

## Python environment (`.venv`)

| Item | Value |
| --- | --- |
| Tool | `uv venv` with Python 3.13 from miniconda (Python 3.13.2) |
| Editable installs | `.`, `packages/loop_common`, `packages/loop_interpolation`, `~/dev/loopsolver` |
| `maturin develop --release` | `packages/loop_common_core_py`, `packages/loop_interpolation_core_py`, `packages/loop_model_core_py` |
| Build settings | `CARGO_TARGET_DIR=target/py`, `CONDA_PREFIX` unset |
| Workspace note | The root `pyproject.toml` excludes `packages/loop_io_core` from the uv workspace. |
| `ruff` | Not installed in `.venv`. Use `uvx ruff`. |

Installed packages (from `uv pip list --python .venv/bin/python`):

| Package | Version |
| --- | --- |
| loopstructural | 1.12.0 |
| loop-common | 0.2.0 |
| loop-common-core | 0.1.0 |
| loop-interpolation | 0.3.0 |
| loop-interpolation-core | 0.1.0 |
| loop-model-core | 0.1.0 |
| loopsolver | 0.1.0 |
| maturin | 1.16.0 |
| numpy | 2.5.5 |
| pytest | 9.2.0 |
| pytest-benchmark | 5.3.1 |
