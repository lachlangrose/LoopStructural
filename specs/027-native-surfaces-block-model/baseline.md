# Baseline: test results of the base (T001)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Conditions

- Commit: `cc56279b86e373a7ad593ecf5a648f6701c39261` (branch
  `feat/027-native-surfaces-block-model`; the spec 027 documents are added). No code was
  changed for this file. Date: 2026-12-17.
- All commands ran in the spec worktree `/Users/lgrose/dev/LoopStructural-rs-027`.
- Rust commands ran in `packages/loop_model_core` (serial, no `parallel` feature) with
  `cargo test --release --no-fail-fast`, `--lib` and one `--test <name>` for each of
  the 45 files in `tests/*.rs` except `update_mesh_fault`. `update_mesh_fault` was NOT
  run (it takes about 2 h). Doc tests were not run.
- `.venv` of this worktree: Python 3.13.2, made with
  `uv sync --extra native --extra tests --extra dev --extra export --extra inequalities`
  (2 min 25 s). `uv sync` changed only `uv.lock`; the change was undone with
  `git checkout uv.lock`. No other tracked file changed.
- Check of the `.venv`: `.venv/bin/python -c "import LoopStructural, skimage, vtk"`
  passes. Versions: LoopStructural 1.12.0, scikit-image (skimage) 0.26.0, vtk 9.6.2.
  `vtk` is present. The binding package `loop-model-core` is built from
  `packages/loop_model_core_py` of this worktree (`direct_url.json`).

## Results

| Command | Result | Time |
|---|---|---|
| `cargo test --release --no-fail-fast` (lib and 45 test targets, no `update_mesh_fault`; 46 result lines) | 1007 passed, 1 failed, 10 ignored | 17 min (22:42:52 to 23:00:01) |
| `cargo test --release --test update_mesh_fault` | not run (about 2 h). | - |
| `python3 packages/loop_common_core/tools/check_layers.py` | pass: exit code 0 | under 1 s |
| `ruff check LoopStructural packages` (`.venv/bin/ruff` 0.16.0) | 50 errors (8 fixable) | under 1 s |
| `pytest` | not run (no Python production code change). Count copied from `specs/024-native-splay-fault/verification.md`: 29 failed, 3788 passed, 127 skipped, 117 deselected. | - |
| `pytest -m golden_slow` | not run (no Python production code change). Count copied from `specs/024-native-splay-fault/verification.md`: 7 failed, 57 passed, 24 skipped, 8 xfailed, 2 xpassed, 3963 deselected. | - |

## The 1 failed Rust test

It is in `tests/update_fault.rs`: `gold_uncut_advanced_1_gives_the_reference_unit_ids`
(known: OP8; it failed in spec 022, 023 and 024 too).

## Pass rule of this spec

No new failed test and no new ruff error against this file. The known failure is the
1 Rust test above. The `update_mesh_fault` tests and the `pytest` runs are not part of
this base; use the counts of spec 024 for them (`update_mesh_fault`: 36 passed, 7 ignored, with `parallel`).
