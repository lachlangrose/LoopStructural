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

## Gate (T024)

Commit: `e12f773fb0251b9c164ac8ce7978f3eb3f8cef00` (worktree HEAD at the re-solve run; the same-field run printed `96bb8f77cfcf89a449d4d5b15c2d57d1459cb5ae`). NATIVE_MODEL_VERSION 3.
Result: FAILED. No tolerance and no code was changed. The pytest `golden_slow` run was not started.

### re-solve (`/tmp/report_011_resolve.json`)

Counts: pass 750, fail 1, not_supported 0, error 0.

- ex_basic_7_fault_parameters_b surface_distance strati4@0.0: inf > 1.0 (None). value_a, value_b, difference are null.

### same-field (`/tmp/report_011_same.json`)

Counts: pass 1008, fail 19, not_supported 0, error 0.

- an_fault_splay surface_distance strati@250.0: 0.0203 > 1e-05; strati@350.0: 0.000188 > 1e-05; strati@450.0: 0.0766 > 1e-05
- ex_advanced_1_map_with_faults surface_distance supergroup_0 (tolerance 3.24e-04): @236.0 0.000718; @472.0 0.000396; @1072.0 0.00227; @1224.0 0.00960; @1460.0 0.000492; @1684.5 0.00367; @2241.5 0.000785; @2483.0 0.000769; @2872.0 0.000581
- ex_basic_7_fault_parameters_b surface_distance (tolerance 1e-05): strati3@-92.88 0.00328; strati4@0.0 0.0229
- ex_basic_7_fault_parameters_d surface_distance strati3@-74.03: 0.0149 > 1e-05
- ex_fault_1_faulted_intrusion surface_distance (tolerance 1e-04): strati@-2.777 0.000467; strati@-1.969 0.00171; strati@-1.060 0.467. This case is an intrusion (FR-010 stop).
- ex_fold_1_folded_foliation gradient s1__2: 1.20e-05 > 1e-06

### Gate analysis (orchestrator)

- re-solve fail, `ex_basic_7_fault_parameters_b` `strati4@0.0` (no surface on one side): the same case fails with the 010 engines at the 010 head `921b960b` (32 pass, 1 fail). Not caused by spec 011.
- same-field: 18 of 19 failures (`an_fault_splay` 3, `ex_advanced_1_map_with_faults` 9, `ex_basic_7_fault_parameters_b` 2, `_d` 1, `ex_fault_1_faulted_intrusion` 3) fail with the same counts with the 010 engines at the 010 head. They are fault cases, not folds.
- same-field, new in 011: `ex_fold_1_folded_foliation` gradient `s1__2`: 1.2038856e-05 > 1e-06 at 92 points (x = 750, 1250, 1750, 2250, 3250, 3750). `s1__2` is the cross product of `s1__0` and `s1__1`. `s1__1` has a gradient of 1e-20 to 1e-52 on that grid (0 at 6562 points), so `|grad s1__2|` is 1.6e-78 to 3.9e-29. The P1 gradient of member 0 differs from Python by about 1e-15 (summation order), and the cross product turns it into 1.2e-5 relative. Values of `s1__2` agree (both 0). No tie, element or masking defect was found. No tolerance and no measure was changed.
- `pytest -m golden_slow` was not run: it asserts the same reports and fails on the same records.

## Baselines (re-measured)

Commit: `9a46390c1b31fddb7f182df7e256c1268885b41a`
CPU: 12th Gen Intel(R) Core(TM) i7-12700H
RAYON_NUM_THREADS: not set
OMP_NUM_THREADS: not set
Load average (1, 5, 15 min): 14.66, 11.01, 17.21

Median of 3, no profiler. Native fold build and native model off (the Python
path). The fault-support listing is not run.
Evaluation: 500000 points in the box, `default_rng(0)`.

| Measure | Median time |
| --- | --- |
| Build of `plot_2_refolded_folds.py` model (with `model.update()`) | 20.857 s |
| evaluate_value s2[0] | 0.173 s |
| evaluate_value s2[1] | 0.172 s |
| evaluate_value s2[2] | 0.000 s |
| evaluate_value s1[0] | 0.909 s |
| evaluate_value s1[1] | 0.169 s |
| evaluate_value s1[2] | 0.000 s |
| evaluate_value s0 | 0.906 s |

## Results

Commit: `9a46390c1b31fddb7f182df7e256c1268885b41a`
CPU: 12th Gen Intel(R) Core(TM) i7-12700H
RAYON_NUM_THREADS: not set
OMP_NUM_THREADS: not set
Load average (1, 5, 15 min): 22.84, 14.22, 17.81

Median of 3, no profiler. Native fold build on (default). Same points and
thread settings as the re-measured baselines. Targets use the re-measured baselines.

| Measure | Baseline | Factor | Target | Measured | Result |
| --- | --- | --- | --- | --- | --- |
| SC-002 build | 20.857 s | 0.25 | 5.214 s | 10.519 s | fail |
| SC-003 s2[0] | 0.173 s | 0.15 | 0.026 s | 0.004 s | pass |
| SC-003 s2[1] | 0.172 s | 0.15 | 0.026 s | 0.004 s | pass |
| SC-003 s2[2] | 0.000 s | 0.15 | 0.000 s | 0.000 s | not measurable (baseline about 0) |
| SC-003 s1[0] | 0.909 s | 0.15 | 0.136 s | 0.012 s | pass |
| SC-003 s1[1] | 0.169 s | 0.15 | 0.025 s | 0.005 s | pass |
| SC-003 s1[2] | 0.000 s | 0.15 | 0.000 s | 0.000 s | not measurable (baseline about 0) |
| SC-003 s0 | 0.906 s | 0.15 | 0.136 s | 0.012 s | pass |

Python part of one native build (median of 3):

- prepare_native_job (total): 0.033 s
- profile fit (`fit`): 0.003 s
- av_fold_axis (`calculate_intersection_lineation`): 0.006 s

Failed: SC-002 build

cProfile, top 15 rows (separate run):

`build`:

```
   ncalls  tottime  percall  cumtime  percall filename:lineno(function)
        1    0.000    0.000   11.021   11.021 /home/lgrose/dev/LoopStructural-011/benchmarks/native_folds/timing.py:312(<lambda>)
        1    0.000    0.000   11.021   11.021 /home/lgrose/dev/LoopStructural-011/benchmarks/native_folds/timing.py:115(_build)
     23/5    0.000    0.000   11.017    2.203 /home/lgrose/dev/LoopStructural-011/LoopStructural/utils/_api_registry.py:25(wrapper)
        1    0.000    0.000   10.324   10.324 /home/lgrose/dev/LoopStructural-011/LoopStructural/modelling/core/geological_model.py:1655(update)
        1    0.000    0.000   10.324   10.324 /home/lgrose/dev/LoopStructural-011/LoopStructural/modelling/core/geological_model.py:1662(_update)
        1    0.000    0.000   10.324   10.324 /home/lgrose/dev/LoopStructural-011/LoopStructural/modelling/core/geological_model.py:1696(_build_features)
        1    0.000    0.000   10.324   10.324 /home/lgrose/dev/LoopStructural-011/LoopStructural/modelling/core/_native_build.py:1043(build)
        1    0.000    0.000   10.324   10.324 /home/lgrose/dev/LoopStructural-011/LoopStructural/modelling/core/_native_build.py:1012(_walk)
        3    0.000    0.000   10.169    3.390 /home/lgrose/dev/LoopStructural-011/LoopStructural/modelling/core/_native_build.py:950(flush)
        3   10.168    3.389   10.168    3.389 {method 'build_features' of 'builtins.NativeModel' objects}
        3    0.000    0.000    5.499    1.833 /home/lgrose/dev/LoopStructural-011/LoopStructural/modelling/core/_native_build.py:873(_flush_for_fold)
        1    0.000    0.000    5.318    5.318 /home/lgrose/dev/LoopStructural-011/LoopStructural/modelling/core/_native_build.py:908(add_feature)
        3    0.000    0.000    0.692    0.231 /home/lgrose/dev/LoopStructural-011/LoopStructural/modelling/core/geological_model.py:774(create_and_add_feature)
        3    0.000    0.000    0.692    0.231 /home/lgrose/dev/LoopStructural-011/LoopStructural/modelling/core/_feature_registry.py:19(create)
        7    0.000    0.000    0.671    0.096 /home/lgrose/dev/LoopStructural-011/LoopStructural/modelling/features/builders/_geological_feature_builder.py:59(__init__)
```

## Final gates (T027)

Worktree HEAD at the start: `793c406b`. The T027 doc changes were not committed.

| Gate | Result |
| --- | --- |
| `ruff check LoopStructural packages` | 35 errors (base 34). The new one is `I001` in `LoopStructural/modelling/core/_native_build.py:9` (import block not sorted; fixable). Not fixed: the file is not in the T027 scope. |
| `cargo test --release` (loop_interpolation_core) | pass |
| `cargo test --release --features parallel` (loop_model_core) | pass, 63 tests, 0 failed |
| `cargo fmt --check`, both crates | pass |
| `cargo clippy --all-targets -- -D warnings` (loop_interpolation_core) and `--features python` (loop_model_core) | pass |
| pytest, native model on, by directory | see below |
| `LOOPSTRUCTURAL_NATIVE_MODEL=off`, by directory | pass for the 5 directories run (see below) |
| `qgis-compat.yml` | not run (see below) |

pytest, native model on (default markers, so `golden_slow` and `example_gallery` are deselected):

- tests/native_folds: 40 passed, 4 skipped.
- tests/native_model: 93 passed.
- tests/native_build: 24 passed.
- tests/fault_evaluation: 436 passed.
- tests/model_golden: 64 passed (50 deselected).
- tests/integration: 25 passed (25 deselected).
- tests/examples: 1 passed (20 deselected).
- tests/unit: 2 failed, 2973 passed, 20 skipped (18 min 32 s).
  - `tests/unit/modelling/test_native_fault_frame.py::test_the_native_fault_frame_is_the_cg_fault_frame`: `assert 0.00093741 <= (0.001 * 0.6248)`. Known failure at base.
  - `tests/unit/modelling/test_frame_copy_and_lifecycle.py::test_fault_restoration_uses_current_frame[PLI]`: `Failed: DID NOT RAISE StaleFrameError`. It fails alone with the native model on and passes with `LOOPSTRUCTURAL_NATIVE_MODEL=off` (50 passed). It is probably caused by spec 011: a PLI (P1 mesh) fault now builds natively, and the native path does not raise the stale-frame error. Not fixed (code outside T027 scope). Needs a decision.

With `LOOPSTRUCTURAL_NATIVE_MODEL=off`: tests/native_model 93 passed; tests/native_folds 40 passed, 4 skipped; tests/native_build 24 passed; tests/model_golden 64 passed; tests/integration 25 passed. Not run with the switch off: tests/unit (except the file `test_frame_copy_and_lifecycle.py`, 50 passed), tests/fault_evaluation, tests/examples, the `golden_slow` tests. The `packages/*/tests` folders were not run.

`qgis-compat.yml`: the job checks out `Loop3D/plugin_loopstructural` from GitHub and runs its non-QGIS unit tests against this branch. The plugin is not in this worktree, so the job was not run and it is not claimed to pass. The first step of the job, `tests/unit/test_stable_api_surface.py`, was run locally: 13 passed. This branch changes no public API (COMPAT.md has no public change), but the branch does change `LoopStructural/__init__.py` and `geological_model.py`, so a CI run is needed.
