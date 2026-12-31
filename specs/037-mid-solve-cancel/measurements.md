# Measurements: Cancel an update in the middle of a solve

<!-- Written in ASD-STE100 Simplified Technical English. -->

Date: 2026-12-31. Code: `e29ebca0` with `examples/cancel_wait.rs`. Computer:
Mac with 10 cores, macOS 24.6, Rust 1.101.0, release build. Each wait is 1
run. The load of the computer was 2 to 6 from other programs.

The recipes are two examples of the documentation, saved as version 3
recipes: the fault network (`fault_2_fault_network`) and the map with faults
(`advanced_1_map_with_faults`). The multigrid case is the map with
`preconditioner: multigrid` in `solver_kwargs`. The runs that measure a wait
have 6 threads.

```sh
cargo run --release --example cancel_wait -- RECIPE 6 1000000 - wait 0.02 3
cargo run --release --example cancel_wait -- RECIPE 4 10000 - cost 8
```

## Wait after a cancel (SC-001, SC-002)

The time from the cancel to the end of the update. "Prepare" is a cancel
before the first iteration of a solve.

| Case | Elements | Part | Default features | Feature `parallel` | Limit |
|---|---|---|---|---|---|
| Grid | 1 000 000 | prepare | 54 ms | not measured | 100 ms |
| Grid | 1 000 000 | iterations | 1.3 ms | 3.3 ms | 100 ms |
| Grid, multigrid | 1 000 000 | prepare | 1 762 ms | 497 ms | 2 s |
| Grid, multigrid | 1 000 000 | iterations | 55 ms | not measured | 100 ms |
| PLI | 100 000 | prepare | 1 645 ms | 1 685 ms | 2 s |
| PLI | 100 000 | iterations | 35 ms | not measured | 250 ms |
| P2 | 20 000 | prepare | 250 ms | not measured | none |
| P2 | 20 000 | iterations | 33 ms | not measured | none |

Result: each limit of SC-001 and SC-002 is met. Two "prepare" values
are near 2 s: the setup of the multigrid levels, and the steps before the solve
of a mesh fault.

Some cancels came in the preparation of a later solve of the same feature:
multigrid 391 ms (408 ms with `parallel`), PLI 422 ms (114 ms with
`parallel`).

## Cost of the flag (SC-005)

The ratio of the update time with a flag that is never set to the time with
no flag. The best of some rounds that alternate.

| Features | Threads | Elements | Rounds | No flag | With a flag | Ratio |
|---|---|---|---|---|---|---|
| default | 1 | 10 000 | 8 | 1.004 s | 1.006 s | 1.002 |
| default | 4 | 10 000 | 8 | 1.004 s | 1.005 s | 1.001 |
| `parallel` | 4 | 10 000 | 8 | 0.619 s | 0.620 s | 1.002 |
| `parallel` | 6 | 100 000 | 2 | 10.580 s | 10.430 s | 0.986 |

Result: the limit of SC-005 (2 %) is met.

## Final checks (SC-006)

Run on the code of commit `a21e800a`, on macOS.

| Check | Result |
|---|---|
| `cargo test --release`, all crates but the 3 Python bindings | 2 064 passed, 0 failed, 40 ignored |
| The tests of the CI shard `threads`, feature `parallel`, and `tests/cancel.rs` | 514 passed, 0 failed, 4 ignored |
| `pytest`, with the bindings of this branch | no failure in the tests that ran |
| `cargo fmt`, `cargo clippy` with the feature sets of CI, also for wasm | pass |
| `ruff` and `black` on the changed Python files | pass |

Not run:

- `packages/map2loop/tests` and `packages/loop_link/tests`: their packages were
  not in the Python environment. This spec does not change them.
- The build of the browser package, its size limit and the browser tests: the
  computer had an old `wasm-bindgen` and no Node.
- The slow tests that CI also ignores by default.

`tests/native/test_engine_cli.py` has a test that sends an interrupt signal.
Run it in the foreground: a shell job with `&` ignores this signal, and the
test then fails.
