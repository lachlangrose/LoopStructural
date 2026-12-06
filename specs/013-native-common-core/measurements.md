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
One warm-up build, not counted. Then 3 builds, no profiler.

- CPU: 12th Gen Intel(R) Core(TM) i7-12700H (20 logical CPUs)
- Thread count: default (`RAYON_NUM_THREADS` not set, `OMP_NUM_THREADS` not set). T036 must use the same setting.
- Commit: `ce827d3229b675bd054a638d93e9ad40938b5047`
- Native modules built with `maturin develop --release` from this worktree.

| Run | Time |
| --- | --- |
| 1 | 0.510 s |
| 2 | 0.427 s |
| 3 | 0.409 s |
| Median | 0.427 s |

T036 limit: 1.05 x 0.427 s = 0.448 s.
