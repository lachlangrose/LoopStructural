# Verification of spec 018

Commit checked: `327f26a1` (code). Date: 2026-12-09. No code was changed for this file.

## Final commands

| Command | Result |
|---|---|
| `cargo test --release --workspace --no-fail-fast` | pass: 837 passed, 0 failed, 18 ignored (baseline 778) |
| `cargo clippy --all-targets -- -D warnings` (loop_model_core, loop_model_core_py) | pass |
| `cargo fmt --check` (both crates) | pass |
| `python3 packages/loop_common_core/tools/check_layers.py` | pass |
| `ruff check LoopStructural packages` | 50 errors (equal to baseline) |
| `black --check` on the 2 changed Python files | pass |
| `pytest` | 5 failed, 3865 passed, 23 skipped, 117 deselected |
| `pytest -m golden_slow` | 31 failed, 56 passed, 4 skipped, 7 xfailed, 2 xpassed |

## Comparison with the baseline (`baseline.md`)

`pytest`: 4 of the 5 failures are the 4 stable failures of the baseline. The
unstable baseline failure `f2_u2` passed. One failure is NOT in the baseline:
`tests/native_model/test_changes.py::test_change_equals_fresh_build[unconformity_value]`
(surface distance `lower@1000.0` 5.4e-5, tolerance 1e-5).

**Open point.** This test passed in 18 of 18 reruns (10 alone, 8 with the folder
`tests/native_model`). It failed 1 time in the full run. The cause is not found.
This spec changes the type of `Region::Unconformity.field`, which this path can
use, so a link is not excluded. A person must decide if this blocks the merge.

`golden_slow`: 30 of the 31 failures are failures of the baseline. The extra
names, `basic_7_fault_parameters_b` and `advanced_3_local_weights_b`, are on the
list of unstable tests. `basic_7_fault_parameters_c` passed this time.

## Limits of the proof

- The golden comparison of the NaN pattern leaves out points within 1e-3 of the
  largest box side of a cut surface (`an_erosional_unconformity`: 0 points left
  out; `ex_advanced_1_map_processor`: 5662 of 500000). Each reference has both
  empty and non-empty points.
- No reference case has an onlap. No Python reference exists for a PLI or P2
  base.
- Skipped tests need packages that are not in `.venv` (see baseline).

## Open minor review findings

1. `tests/instructions.rs` `golden`: `if let Some(cuts)` skips the extents
   comparison if a file has no `cuts`.
2. `us1_a_blocked_base_stays_an_unsupported_event` uses a fixed temporary file name.
3. `check_left_out` fails if more than half of the points are left out (a limit
   added by the worker, not by the task).
4. `api.rs` `build()` ignores the names that `apply_extents` returns.
5. `load.rs`: with a chain of cuts, one pass drops only one level.
6. `extents.rs`: `Arc::make_mut` copies each target on each update.
7. `groups.rs`: the search for the lowest unit of a group repeats `group_rows`.
8. `tests/native/test_instruction_fixtures.py`: two tests repeat about 25 lines.
9. A JobSource model that is saved: the recipe is the authority for cuts (stated in the doc of `save_with_fields`).
