# Measurements: spec 029 (T017, SC-006)

Build time of the fault frame of `an_fault_throw` with PLI.

## Setup

- Date: 2026-12-17.
- Machine: 12th Gen Intel Core i7-12700H, 10 cores (20 threads), 16 GiB memory
  (15.5 GiB visible), Ubuntu 24.04.1 LTS on WSL2 (Linux 6.6.87.2-microsoft-standard-WSL2).
- Toolchain: rustc 1.100.1 (20ddd0171 2026-11-25), gcc 13.3.0.
- New code: commit `40fdb6044c5de5896b04395a63b563922e181df7` (branch
  `feat/029-pli-orthogonal-weight`).
- Old code: commit `07fe4fcf8e63197415279cd07038278a0e9d40ff` (spec 021 wave 10, the code
  of the 15.005 s baseline), in a separate worktree. The example
  `packages/loop_model_core/examples/fault_frame_times.rs` is the same file in both commits.
- Example `fault_frame_times`, release, 1 thread (`LoadOptions { threads: 1 }`). The time of
  each coordinate comes from `UpdateReport::build_seconds`.
- No other build or test ran on the machine while it measured. Both examples were built
  before the first run. The runs were one after the other: the 3 new runs, then the 3 old runs.
- Each run was less than 60 s, so each side has 3 runs and the median of the sum.

## Commands

In each checkout (the new one, then the worktree of `07fe4fcf`):

```bash
cd packages/loop_model_core && cargo build --release --example fault_frame_times
```

then, from the root of the checkout, 3 times:

```bash
target/release/examples/fault_frame_times tests/model_golden/cases/an_fault_throw/recipe.yaml PLI
```

## Runs (seconds)

Sum = `fault__0` + `fault__1` + `fault__2`. `strati` is not in the sum.

| code | run | fault__0 | fault__1 | fault__2 | sum | strati |
|---|---|---|---|---|---|---|
| new `40fdb604` | 1 | 17.202 | 3.976 | 7.609 | 28.788 | 0.513 |
| new `40fdb604` | 2 | 14.760 | 3.301 | 7.447 | 25.509 | 0.490 |
| new `40fdb604` | 3 | 14.546 | 3.584 | 7.296 | 25.426 | 0.497 |
| old `07fe4fcf` | 1 | 15.849 | 0.389 | 10.308 | 26.546 | 0.392 |
| old `07fe4fcf` | 2 | 15.822 | 0.443 | 10.120 | 26.386 | 0.412 |
| old `07fe4fcf` | 3 | 16.509 | 0.467 | 10.020 | 26.996 | 0.444 |

All 6 runs finished the update (exit code 0). The old code converged on each coordinate.

## Result

- Median sum, new: 25.509 s.
- Median sum, old: 26.546 s.
- Ratio = new / old = 25.509 / 26.546 = 0.961.
- SC-006 limit: ratio <= 2.0. Result: **pass**.
- The absolute limit of the task (2 * 15.005 s = 30.01 s, spec 021 wave 9, Apple M2 Pro) is
  not checked: this machine is not the spec 021 machine. The old code takes 26.546 s here,
  not 15.005 s, so the check uses the ratio on the same machine.
- Per coordinate, the new code is slower on `fault__1` (about 3.6 s against 0.4 s) and faster
  on `fault__2` (about 7.4 s against 10.1 s).

## Python times

Python was not timed. The spec 021 Python PLI and P2 times in
`specs/021-native-mesh-fault-frames/measurements.md` are now stale: spec 029 changes the
row weights of PLI and P2 (measure factors) and removes `scaled_stop`.
