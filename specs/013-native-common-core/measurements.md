# Measurements of spec 013

## Start

All items exist on the base branch:

- `packages/loop_model_core/src/model/build.rs`: found (`Job` at line 130, `Grid` at line 92)
- `packages/loop_model_core/src/mesh/mod.rs`: found (`TetraSupport` at line 50)
- `packages/loop_model_core/src/fault/grid_field.rs`: found (`GridField` at line 5)
- `LoopStructural/modelling/core/_native_model.py`: found
- `tests/model_golden/`: found

## Baseline

Benchmark: the claudius case of spec 010 FR-010. It is `build_claudius` of `benchmarks/native_build/timing.py`:
data of `load_claudius`, the bounding box of the data, one FDI foliation `strati` (`nelements=1e4`), solver `native` forced on every feature build,
`_native_build_enabled = False`. `scripts/native_claudius.py` is the interactive script of the same case.
One warm-up build, not counted. Then 3 builds, no profiler. Two rounds (base, head, base, head), each round one warm-up and 3 builds.

Note (2026-12-07): the first baseline numbers were recorded with a wrong CPU line (Intel i7-12700H).
The machine was not confirmed. The numbers are not used. Both sides were measured again on one machine in one session.

- CPU: Apple M2 Pro, 10 logical CPUs, arm64, macOS 15.6.1
- Thread count: default (`RAYON_NUM_THREADS` not set, `OMP_NUM_THREADS` not set, run with `env -u RAYON_NUM_THREADS -u OMP_NUM_THREADS`).
- Commit: `ce827d3229b675bd054a638d93e9ad40938b5047` (the base of the branch, `git archive`, native modules built with `maturin develop --release` as `native.yml` does).

| Round | Build 1 | Build 2 | Build 3 | Median |
| --- | --- | --- | --- | --- |
| 1 | 0.5308 s | 0.5289 s | 0.5225 s | 0.5289 s |
| 2 | 0.5171 s | 0.5239 s | 0.5328 s | 0.5239 s |
| Median of 6 | | | | 0.5264 s |

Spread between the two rounds: 0.95 %.

Old numbers (machine not confirmed): 0.510 0.427 0.409 s

T036 limit: 1.05 x 0.5264 s = 0.553 s.

## After the split

- Commit: `5fbb292c3755f227b07e91e693c9552b1cd17cf0`
- Same machine, thread setting and command as the Baseline. Native modules built with `maturin develop --release` from `loop_common_core_py`, `loop_interpolation_core_py` and `loop_model_core_py`.

| Round | Build 1 | Build 2 | Build 3 | Median |
| --- | --- | --- | --- | --- |
| 1 | 0.5244 s | 0.5286 s | 0.5296 s | 0.5286 s |
| 2 | 0.5195 s | 0.5239 s | 0.5284 s | 0.5239 s |
| Median of 6 | | | | 0.5264 s |

Ratio to the new baseline: 0.5264 / 0.5264 = 1.000. Limit: 1.05. Result: PASS.

The spread between the two base rounds is 0.95 %, below 3 %, so a 5 % limit is meaningful.
