# Measurements of spec 010

## Start

- `loop_model_core.NativeModel`: found
- `LoopStructural.modelling.core._native_model`: found
- `LoopStructural.modelling.core._change_tracking.mark_stale`: found
- `tests.model_golden.engines.register_engine`: found
- `benchmarks.fault_evaluation.many_faults.build`: found

Commit: `4c307fe0d55a811614140e2a7b4e847491463e5b`
CPU: 12th Gen Intel(R) Core(TM) i7-12700H
RAYON_NUM_THREADS: not set
OMP_NUM_THREADS: not set
Native build off (`_native_build_enabled = False`): yes

## Baselines

Median of 3 builds, no profiler. The claudius model is the data of `load_claudius`, the bounding box of the data and one FDI foliation `strati` (`nelements=1e4`, as `examples/1_basic/plot_2_surface_modelling.py`); `examples/claudius_fdi_comparison.py` does not exist. The solver is set on every feature build.

| Model | Solver | Median build time |
| --- | --- | --- |
| 94 faults | cg | 75.087 s |
| 94 faults | native | 78.494 s |
| claudius | cg | 0.999 s |
| claudius | native | 0.311 s |

## Targets

- SC-002 (94 faults): 0.05 x cg median = 3.754 s
- SC-003 (claudius): 1.3 x native median = 0.404 s

## Results

Native build on (default), median of 3, no profiler, same computer and threads as Baselines.

| SC | Measure | Target | Measured | Result |
| --- | --- | --- | --- | --- |
| SC-002 | 94-fault build from zero <= 0.05 x cg median | 3.754 s | 41.610 s | FAIL |
| SC-003 | claudius build <= 1.3 x native median | 0.404 s | 0.373 s | pass |
| SC-004 | update of `regularisation` x 1.1 <= 0.25 x native build from zero | 10.403 s | 6.269 s | pass |

Python part (`prepare_native_job`, total per build, median of 3): 94 faults 0.913 s, claudius 0.006 s.

### Profile SC-002 (cProfile, top 15, separate run)

```
47042463 function calls (45240492 primitive calls) in 51.180 seconds

   Ordered by: cumulative time
   List reduced from 1664 to 15 due to restriction <15>

   ncalls  tottime  percall  cumtime  percall filename:lineno(function)
        1    0.000    0.000   51.240   51.240 /home/lgrose/dev/LoopStructural-010/benchmarks/native_build/timing.py:214(build_94)
        1    0.001    0.001   51.240   51.240 /home/lgrose/dev/LoopStructural-010/benchmarks/fault_evaluation/many_faults.py:186(build)
  762/100    0.001    0.000   50.616    0.506 /home/lgrose/dev/LoopStructural-010/LoopStructural/utils/_api_registry.py:25(wrapper)
        1    0.000    0.000   46.684   46.684 /home/lgrose/dev/LoopStructural-010/LoopStructural/modelling/core/geological_model.py:1655(update)
        1    0.000    0.000   46.681   46.681 /home/lgrose/dev/LoopStructural-010/LoopStructural/modelling/core/geological_model.py:1662(_update)
        1    0.000    0.000   46.680   46.680 /home/lgrose/dev/LoopStructural-010/LoopStructural/modelling/core/geological_model.py:1696(_build_features)
        1    0.000    0.000   46.680   46.680 /home/lgrose/dev/LoopStructural-010/LoopStructural/modelling/core/_native_build.py:757(build)
        1    0.000    0.000   46.679   46.679 /home/lgrose/dev/LoopStructural-010/LoopStructural/modelling/core/_native_build.py:732(_walk)
        4    0.001    0.000   34.093    8.523 /home/lgrose/dev/LoopStructural-010/LoopStructural/modelling/core/_native_build.py:691(flush)
        2   34.076   17.038   34.076   17.038 {method 'build_features' of 'builtins.NativeModel' objects}
      285    0.006    0.000    8.515    0.030 /home/lgrose/dev/LoopStructural-010/LoopStructural/modelling/core/_native_build.py:281(_job)
        3    0.000    0.000    6.882    2.294 /home/lgrose/dev/LoopStructural-010/LoopStructural/modelling/features/builders/_geological_feature_builder.py:580(check_interpolation_geometry)
   1143/3    0.007    0.000    6.880    2.293 /home/lgrose/dev/LoopStructural-010/LoopStructural/utils/_fault_block.py:255(restore_through)
      282    0.311    0.001    6.808    0.024 /home/lgrose/dev/LoopStructural-010/LoopStructural/modelling/features/fault/_fault_segment.py:732(apply_to_points)
     3102    0.042    0.000    6.243    0.002 /home/lgrose/dev/LoopStructural-010/LoopStructural/modelling/features/fault/_fault_segment.py:367(_evaluate_frame)
```

## Gate

- Command: `python -m tests.model_golden.compare --engine-a python-build --engine-b native-build --tier re-solve --stage 010`
- Records: 753, pass: 753, fail: 0 (not_supported 0, error 0)
- Summary line: `{'pass': 753, 'fail': 0, 'not_supported': 0, 'error': 0}`
- `pytest -m golden_slow tests/native_build/test_golden_010.py -q`: 1 passed (5319 s, loaded machine)
- Commit: a935260e902c561ac0e05ed9343d720e05657fe6
- Five golden recipes use solver tol 1e-10 and rtol 1e-12 (an_fault_splay, ex_advanced_1_map_with_faults, ex_advanced_3_local_weights_b, ex_fault_1_faulted_intrusion, ex_basic_7_fault_parameters_d): the gate does not check them at the default solver tolerance. Comparison tolerances unchanged.
- ex_basic_7 unit thresholds moved off the grid layers (series1 thickness 2.0 -> 2.5), so the model id agreement no longer depends on a rounding sign.
- Eroding features now build natively. an_fault_splay was redesigned in T018 (wave 7).
