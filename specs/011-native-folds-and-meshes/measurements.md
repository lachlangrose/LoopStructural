# Measurements of spec 011

## Start

- `loop_model_core.NativeModel.build_features`: found
- `loop_model_core.NATIVE_MODEL_VERSION == 2`: found
- `LoopStructural.modelling.core._native_build.make_job`: found
- `LoopStructural.modelling.core._native_build.write_back`: found
- `LoopStructural.modelling.features.builders._geological_feature_builder.prepare_native_job`: found
- `tests.model_golden.engines "python-build" engine`: found

## Fault supports (OP7)

| Case | Fault | Frame members |
| --- | --- | --- |
| an_fault_splay | fault_a | StructuredGrid, StructuredGrid, StructuredGrid |
| an_fault_splay | fault_b | StructuredGrid, StructuredGrid, StructuredGrid |
| an_fault_throw | fault | StructuredGrid, StructuredGrid, StructuredGrid |
| an_fault_tip | fault | StructuredGrid, StructuredGrid, StructuredGrid |
| ex_advanced_1_map_with_faults | Fault_2997 | StructuredGrid, StructuredGrid, StructuredGrid |
| ex_advanced_1_map_with_faults | Fault_3496 | StructuredGrid, StructuredGrid, StructuredGrid |
| ex_advanced_1_map_with_faults | Fault_3498 | StructuredGrid, StructuredGrid, StructuredGrid |
| ex_advanced_1_map_with_faults | Fault_7439 | StructuredGrid, StructuredGrid, StructuredGrid |
| ex_advanced_1_map_with_faults | Fault_12647 | StructuredGrid, StructuredGrid, StructuredGrid |
| ex_advanced_1_map_with_faults | Fault_12658 | StructuredGrid, StructuredGrid, StructuredGrid |
| ex_basic_6_unconformities_and_faults | fault | StructuredGrid, StructuredGrid, StructuredGrid |
| ex_basic_7_fault_parameters_a | fault | StructuredGrid, StructuredGrid, StructuredGrid |
| ex_basic_7_fault_parameters_b | fault | StructuredGrid, StructuredGrid, StructuredGrid |
| ex_basic_7_fault_parameters_c | fault | StructuredGrid, StructuredGrid, StructuredGrid |
| ex_basic_7_fault_parameters_d | fault | StructuredGrid, StructuredGrid, StructuredGrid |
| ex_fault_1_fault_only | fault | StructuredGrid, StructuredGrid, StructuredGrid |
| ex_fault_1_faulted_intrusion | fault | StructuredGrid, StructuredGrid, StructuredGrid |
| ex_fault_2_fault_network | fault_1 | StructuredGrid, StructuredGrid, StructuredGrid |
| ex_fault_2_fault_network | fault_2 | StructuredGrid, StructuredGrid, StructuredGrid |
| ex_fault_3_default_displacement | fault | StructuredGrid, StructuredGrid, StructuredGrid |
| ex_fault_3_drag_displacement | fault | StructuredGrid, StructuredGrid, StructuredGrid |
| ex_fault_4_minor_axis_3 | fault | StructuredGrid, StructuredGrid, StructuredGrid |
| ex_fault_4_minor_axis_6 | fault | StructuredGrid, StructuredGrid, StructuredGrid |

## Baselines

Commit: `ed8ea1413c97b1064f902c9ae81fe5a890c30cc6`
CPU: 12th Gen Intel(R) Core(TM) i7-12700H
RAYON_NUM_THREADS: not set
OMP_NUM_THREADS: not set

Median of 3, no profiler, native model on (default).
Evaluation: 500000 points in the box, `default_rng(0)`.

| Measure | Median time |
| --- | --- |
| Build of `plot_2_refolded_folds.py` model | 1.410 s |
| evaluate_value s2[0] | 0.083 s |
| evaluate_value s2[1] | 0.046 s |
| evaluate_value s2[2] | 0.000 s |
| evaluate_value s1[0] | 1.815 s |
| evaluate_value s1[1] | 0.052 s |
| evaluate_value s1[2] | 0.000 s |
| evaluate_value s0 | 1.725 s |

## Targets (OP9)

- SC-002: 0.25 x build = 0.352 s
- SC-003 s2[0]: 0.15 x 0.083 s = 0.012 s
- SC-003 s2[1]: 0.15 x 0.046 s = 0.007 s
- SC-003 s2[2]: 0.15 x 0.000 s = 0.000 s
- SC-003 s1[0]: 0.15 x 1.815 s = 0.272 s
- SC-003 s1[1]: 0.15 x 0.052 s = 0.008 s
- SC-003 s1[2]: 0.15 x 0.000 s = 0.000 s
- SC-003 s0: 0.15 x 1.725 s = 0.259 s
