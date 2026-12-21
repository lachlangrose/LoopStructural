# Measurements

## SC-003: load time with 1 000 000 rows

| Item | Value |
|---|---|
| Baseline median (old layout) | 7.742539084 s |
| Baseline commit | 38964e80bd769c68d06acacb5323434dc4bd953a |
| New median (new layout) | 1.735719625 s |
| New commit | b4c36104 (the run used the uncommitted tree of this commit; its non-test code is the same) |
| Ratio new/baseline | 0.224 |
| Limit | 1.10 at most |
| Result | **PASS** |
| Machine | Darwin arm64 (same as baseline) |
| Date | 2026-12-20 |

Command (in `packages/loop_model_cli`):
`cargo run --release --example vector_columns_timing -- --layout new --rows 1000000`

The 5 times (s): 1.735689958, 1.72949825, 1.744073084, 1.747255167, 1.735719625.

Notes:
- The release build was done before the run, so the compile is not in the time.
- No other cargo, rustc or pytest process ran before the run or just after it.
- The old layout was not timed again by this task. The baseline comes from `benchmarks/vector_columns/baseline.json`.
- The reader fix (`packages/loop_model_core/src/data.rs`) also makes the old layout faster, because the old and new layouts share the reader. The ratio is against the recorded base baseline (7.742539084 s), as SC-003 defines it. A back-to-back run of the base code today gave 7.84 s for the old layout.
- The like-for-like ratio (the old layout with the new reader) is not measured: the engine now rejects the old columns. So the ratio 0.224 shows the speed-up of the shared reader. It does not show the cost of the new layout alone.

## First run (before the reader fix)

| Item | Value |
|---|---|
| New median | 9.147207125 s |
| Commit | 96c3b40b240ac65c714ab49b02468681c3cd3c47 |
| Ratio new/baseline | 1.181 |
| Result | FAIL |

The 5 times (s): 9.022483791, 9.187253625, 9.007000084, 9.331298083, 9.147207125.

Reason: the untagged `CellValue` reader made a serde error for each failed variant of each text cell of `vector_type`.
