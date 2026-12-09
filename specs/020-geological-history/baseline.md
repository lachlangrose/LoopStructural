# Baseline: test results of the base (T001)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Conditions

- Commit: `4a3ecc4717ab09c70fb79ff8162436a274f75198` (HEAD of the worktree
  `LoopStructural.rs-020`). No code was changed.
- Date: 2026-12-09.
- rustc 1.95.0. Python 3.14.4 and ruff 0.15.22 (system Python; there is no
  `.venv`). The layer check ran with `python` (`python3` does not exist on
  this machine).
- The native modules of this repository (`loop_model_core_py` and
  `loop_common_core`) are not installed. The installed `LoopStructural`
  package is from another checkout.
- Spec 018 T020 is open. This baseline does not include its result.

## Results

All commands are for the repository root.

| Command | Result |
|---|---|
| `cargo test --workspace --release` | pass: 838 passed, 0 failed, 18 ignored |
| `python packages/loop_common_core/tools/check_layers.py` | pass: exit code 0 |
| `ruff check LoopStructural packages` (`python -m ruff`) | 38 errors (exit code 1), 17 fixable with `--fix` |
| `python -m pytest tests/native -q -rs -p no:cacheprovider` | did not run: collection stops with `ImportError: Error importing plugin "tests.fixtures.coordinate_frames": No module named 'loop_common_core'` |
| `pytest` | did NOT run (see below) |

## Compare with spec 018

The baseline of spec 018 (`specs/018-native-unconformity/baseline.md`, commit
`c9306bee`) had these results:

- `cargo test`: 778 passed, 0 failed, 18 ignored. Here: 838 passed (60 more),
  0 failed, 18 ignored.
- Layer check: pass. Here: pass.
- `ruff`: 50 errors. Here: 38 errors. The ruff version is different (0.17.6
  there, 0.15.22 here), so the counts do not compare directly.
- `pytest`: 5 failed, 3856 passed, 23 skipped (from 017 T025). Not run here.

## Why the full `pytest` did not run

The Python of this machine has no native module of this repository. A full
`pytest` run does not test this code. The orchestrator decided not to run it.
The run of `tests/native` also fails at collection, for the same reason. Thus
there are no names of failed tests for this base. The 5 failed tests of the 018
baseline (listed in its `baseline.md`) are the last known reference. Some golden
values change from run to run, so compare names, not only counts.

## Spec 018 T020

Task T020 of spec 018 is open.
