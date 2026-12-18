# Measurements: frame build times of the mesh fault cases (T023, FR-015, SC-014)

## Setup

- Machine: Apple M2 Pro, 10 cores, 16 GiB memory, macOS 15.6.1 (Darwin 24.6.0).
- Commit: `d7a46b1bd2241b2a279bfc9a1e8e0f4cf8e2a39a`. The uncommitted change of T022 in
  `packages/loop_model_core/src/load.rs` does not affect the builds.
- Rust: release build, 1 thread, example `fault_frame_times` (time of each job from
  `UpdateReport::build_seconds`).
- Python: `model[fault].builder.builders[c].update()` in the order 0, 2, 1 (the builder of
  coordinate 1 builds coordinate 2 first, so this order gives the time of each coordinate).
  The loading of the model is not in the time.
- Each value is the median of 3 runs, in seconds. One measurement ran at a time.
- Command: `.venv/bin/python scripts/mesh_fault_times.py`.
- There is no speed limit (spec Clarifications). The numbers are for the record only.

## Table (seconds)

| case | method | Rust c0 | Rust c1 | Rust c2 | Python c0 | Python c1 | Python c2 |
|---|---|---|---|---|---|---|---|
| an_fault_throw | FDI | 0.254 | 0.125 | 0.215 | 0.292 | 0.214 | 0.339 |
| an_fault_throw | PLI | 8.887 | 0.189 | 5.929 | 8.431 | 2.323 | 5.394 |
| an_fault_throw | P2 | 1089.310 | 60.645 | 341.687 | 246.828 | 16.356 | 78.653 |
| an_fault_tip | FDI | 0.247 | 0.124 | 0.185 | 0.313 | 0.195 | 0.303 |
| an_fault_tip | PLI | NoConvergence (fault__2 at the limit) | - | - | 6.760 | 8.759 | 410.610 |
| an_fault_tip | P2 | 1088.081 | 60.702 | 389.675 | 246.596 | 16.442 | 89.421 |
| ex_fault_1_fault_only | FDI | 0.287 | 0.088 | 0.170 | 0.379 | 0.193 | 0.294 |
| ex_fault_1_fault_only | PLI | 9.050 | 525.246 | 0.150 | 7.773 | 355.268 | 1.783 |
| ex_fault_1_fault_only | P2 | 1512.104 | 64.695 | 841.058 | 409.578 | 20.796 | 225.197 |
| ex_basic_7_fault_parameters_a | FDI | 0.314 | 0.114 | 0.168 | 0.451 | 0.198 | 0.298 |
| ex_basic_7_fault_parameters_a | PLI | 10.039 | 2.164 | 168.913 | 9.507 | 4.311 | 129.354 |
| ex_basic_7_fault_parameters_a | P2 | 2152.876 | 67.354 | 382.230 | 455.115 | 17.375 | 84.273 |

Each case has one fault, named `fault`. Jobs are `fault__0`, `fault__1` and `fault__2`.

## Cases that do not build

- Rust, `an_fault_tip` PLI: NoConvergence (fault__2 at the limit). The failed update gives
  no report, so no times exist for `fault__0` and `fault__1`. Python stops at its limit with
  a warning and builds (410.610 s for coordinate 2).
- Python builds all 12 cases. No Python error.

## Notes

- FDI: Rust and Python times are of the same size (all under 0.5 s).
- PLI and P2: Rust is close to Python for PLI c0 and c2 of most cases. Rust is slower
  for P2 (c0 about 4 times, c1 about 4 times, c2 about 4 times the Python time) and for PLI
  c1 of `ex_fault_1_fault_only` (525 s against 355 s).
- Slowest Rust cases: `ex_basic_7_fault_parameters_a` P2 c0 (2153 s), `ex_fault_1_fault_only`
  P2 c0 (1512 s) and c2 (841 s), `an_fault_throw` P2 c0 (1089 s), `ex_fault_1_fault_only`
  PLI c1 (525 s).
- Spec 015 SC-004 recorded the ratio 0.718 for its native PLI and P2 methods. The table
  above is the reference for the spec 021 builds of the fault frames.
