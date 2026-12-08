# Retire list (spec 013, FR-008, C-003)

Source: `plan.md`, section "D12 Retire list". Line counts: `wc -l` of the files
tracked by `git ls-files`. "Imported by": the result of `git grep -l <module name>`
(`*.py` files), without the module itself. The lists are names only. They show
the files that T043 must check before it removes a module.

Path prefixes: `LS/` = `LoopStructural/modelling/`;
`LI/` = `packages/loop_interpolation/src/loop_interpolation/`;
`LIT/` = `packages/loop_interpolation/tests/`; `T/` = `tests/`.

States:
- `gate passed`: the owner gate of spec 008 passed. T043 can remove the module.
- `waits for <owner spec>`: the owner spec did not remove the module yet. 013 does not remove it.

Only the rows of T043 are removed by this spec (state `gate passed`). If a kept
module imports a removed module, T043 stops and reports the pair.

## Modules to remove

| Module | Lines | Replaced by | Owner spec | State | Imported by |
|---|---|---|---|---|---|
| `LS/features/fault/_fault_function.py` | 591 | native fault restore and build | 009, 010 | gate passed (010 final gate 753/753) | `LS/core/_recipe_loader.py`, `LS/core/_recipe_writer.py`, `LS/features/_native_faults.py`, `LS/features/fault/__init__.py`, `LS/features/fault/_fault_segment.py`, `LoopStructural/utils/_fault_block.py`, `examples/3_fault/plot_3_define_fault_displacement.py`, `T/fault_evaluation/test_native_settings.py`, `T/fixtures/fault_models.py`, `T/integration/recipe_examples.py`, `T/model_golden/analytic.py`, `T/native_model/test_changes.py`, `T/native_model/test_native_sync.py`, `T/native_model/test_restore_points.py`, `T/native_model/test_revisions.py`, `T/unit/modelling/test_fault_block_extension.py`, `T/unit/modelling/test_fault_tip_ends.py` |
| `LS/features/fault/_fault_function_feature.py` | 137 | native fault restore and build | 009, 010 | gate passed | `LS/features/fault/__init__.py`, `LS/features/fault/_fault_segment.py` |
| `LS/features/_native_faults.py` (per-call native path of 007) | 257 | native fault restore and build | 009, 010 | gate passed | `LS/core/_native_build.py`, `LS/core/_native_model.py`, `T/fault_evaluation/test_native_field.py`, `T/fault_evaluation/test_native_settings.py`, `T/native_model/test_reload_safe.py` |
| `LI/_finite_difference_interpolator.py` | 1386 | `FdiMethod` and the native build | 010 (with 013) | gate passed; T043 removes it only if no kept module imports it | `LI/__init__.py`, `LI/_constant_norm.py`, `LI/_fd_fold_interpolator.py`, `LI/_native.py`, `LIT/test_solver_status.py` |
| `LI/_discrete_interpolator.py` | 1706 | `FdiMethod` and the native build | 010 (with 013) | gate passed; same rule | `LS/core/_native_build.py`, `benchmarks/fault_evaluation/instrumentation.py`, `LI/__init__.py`, `LI/_constant_norm.py`, `LI/_finite_difference_interpolator.py`, `LI/_p1interpolator.py`, `LI/_p2interpolator.py`, `LIT/test_p0_nan_constraints_skipped.py`, `LIT/test_p2_fold_interpolator.py`, `T/fault_evaluation/golden.py`, `T/fault_evaluation/test_benchmark_run.py`, `T/fault_evaluation/test_models.py`, `T/unit/interpolator/test_legacy_compat.py` |
| `LI/_solver_strategy.py` | 466 | `FdiMethod` and the native build | 010 (with 013) | gate passed; same rule | `LS/core/_native_build.py`, `LI/_discrete_interpolator.py`, `LIT/test_cg_position_tolerance.py`, `LIT/test_cg_tolerances.py`, `LIT/test_solver_strategy.py` |
| `LI/_solver_pipeline.py` | 208 | `FdiMethod` and the native build | 010 (with 013) | gate passed; same rule | `LS/core/_native_build.py`, `LI/_discrete_interpolator.py`, `LI/_native.py`, `LIT/test_solver_pipeline.py` |
| `LI/loopsolver/*` (4 files) | 608 | `FdiMethod` and the native build | 010 (with 013) | gate passed; same rule | `LI/_discrete_interpolator.py`, `LI/_solver_strategy.py`, `LIT/test_admm_matrix_free.py`, `LIT/test_native_no_rows.py`, `LIT/test_solver_strategy.py` |
| `LI/constraints.py` | 473 | `FdiMethod` and the native build | 010 (with 013) | gate passed; same rule | `LI/_geological_interpolator.py`, `LIT/test_constraints.py`, `LIT/test_geological_interpolator.py` (other files that use the word "constraints" import it through `LI/__init__.py` or not at all) |
| `LI/_operator.py` | 44 | `FdiMethod` and the native build | 010 (with 013) | gate passed; same rule | `LoopStructural/interpolators/__init__.py`, `LI/_finite_difference_interpolator.py`, `LIT/test_fdi_matrix_free_regularisation.py`, `T/unit/interpolator/test_legacy_compat.py`, `T/unit/interpolator/test_operator.py` |
| `LI/_regularisation.py` | 110 | `FdiMethod` and the native build | 010 (with 013) | gate passed; same rule | `LI/__init__.py`, `LI/_discrete_fold_interpolator.py`, `LI/_discrete_interpolator.py`, `LI/_fd_fold_interpolator.py`, `T/native_model/test_changes.py` |
| `LI/_native.py` | 848 | `FdiMethod` and the native build | 010 (with 013) | gate passed; same rule | `LS/core/_native_build.py`, `LI/_discrete_interpolator.py`, `LIT/test_equality_constraints.py`, `LIT/test_native_errors.py`, `LIT/test_native_inequality.py`, `LIT/test_native_no_rows.py`, `LIT/test_native_orthogonal_and_limits.py`, `LIT/test_native_parity.py`, `scripts/native_claudius.py` |
| `LI/_p1interpolator.py` | 296 | PLI method | 015 | waits for 015 (not removed by 013) | `LI/__init__.py`, `LI/_constant_norm.py`, `LI/_discrete_fold_interpolator.py`, `LIT/test_discrete_fold_interpolator.py`, `T/unit/interpolator/test_2d_p1_p2_support.py`, `T/unit/interpolator/test_legacy_compat.py` |
| `LI/_p2interpolator.py` | 313 | P2 method | 015 | waits for 015 (not removed by 013) | `LI/__init__.py`, `LI/_p2_fold_interpolator.py`, `T/unit/interpolator/test_2d_p1_p2_support.py` |
| `LI/_quadrature.py` | 75 | P2 method | 015 | waits for 015 (not removed by 013) | `LS/features/builders/_geological_feature_builder.py`, `LI/_p2_fold_interpolator.py`, `LIT/test_p2_fold_interpolator.py`, `LIT/test_quadrature.py`, `scripts/validation/fold_frame_coordinate1.py`, `T/unit/modelling/test_fold_constraint_frames.py`, `T/unit/modelling/test_reference_constraint_frames.py` |
| `LI/_fd_fold_interpolator.py` | 250 | fold constraints in the methods | 011, 015 | waits for 011, 015 (not removed by 013) | `LI/__init__.py`, `T/unit/modelling/test_fold_constraint_frames.py` |
| `LI/_discrete_fold_interpolator.py` | 242 | fold constraints in the methods | 011, 015 | waits for 011, 015 (not removed by 013) | `LI/__init__.py`, `LIT/test_discrete_fold_interpolator.py`, `T/unit/modelling/test_fold_constraint_frames.py` |
| `LI/_p2_fold_interpolator.py` | 160 | fold constraints in the methods | 011, 015 | waits for 011, 015 (not removed by 013) | `LI/__init__.py`, `LIT/test_p2_fold_interpolator.py`, `T/unit/modelling/test_fold_constraint_frames.py`, `T/unit/modelling/test_frame_copy_and_lifecycle.py` |
| `LI/_fold_norm_alignment.py` | 122 | fold constraints in the methods | 011, 015 | waits for 011, 015 (not removed by 013) | `LS/features/builders/_folded_feature_builder.py`, `LI/_discrete_fold_interpolator.py`, `LI/_fd_fold_interpolator.py`, `LI/_p2_fold_interpolator.py`, `LIT/test_p2_fold_interpolator.py` |
| `LI/_fold_setup.py` | 99 | fold constraints in the methods | 011, 015 | waits for 011, 015 (not removed by 013) | `LS/features/builders/_folded_feature_builder.py`, `LI/_discrete_fold_interpolator.py`, `LI/_fd_fold_interpolator.py`, `LI/_fold_norm_alignment.py`, `LI/_p2_fold_interpolator.py` |
| `LI/_constant_norm.py` | 238 | constant-norm setting of the methods | 015 (FR-012) | waits for 015 (not removed by 013) | `LI/__init__.py` |
| `LI/loopsolver/admm_constant_norm.py` | 118 | constant-norm setting of the methods | 015 (FR-012) | waits for 015 (not removed by 013) | none outside `LI/loopsolver/` (the file is part of the 608 lines of `LI/loopsolver/*`; T043 must not remove it) |

Note: the `loopsolver/*` row of the FDI group and the `admm_constant_norm.py`
row overlap. The line count of 608 for `loopsolver/*` includes the 118 lines of
`admm_constant_norm.py`. This file stays until spec 015.

Note on folds: the run state of spec 011 shows a failed gate re-solve. The fold modules stay.

## Kept

| Module | Lines | Replaced by | Owner spec | State | Imported by |
|---|---|---|---|---|---|
| `LoopStructural/modelling/core/geological_model.py` | 1788 | (facade) | none | kept: public API, recipe edits, export | not checked (public API) |
| `LoopStructural/modelling/core/_model_serializer.py` | 259 | (facade) | none | kept | not checked |
| `LoopStructural/modelling/core/_model_exporter.py` | 128 | (facade) | none | kept | not checked |
| `LoopStructural/modelling/core/stratigraphic_column.py` | 831 | (facade) | none | kept | not checked |
| recipe modules of spec 012 (`LS/core/_recipe_*.py`) | n/a | (facade) | none | kept | not checked |
| `LS/features/_lambda_geological_feature.py` | 165 | (Python-defined features, FR-007) | none | kept: they call back | not checked |
| `LS/features/_analytical_feature.py` | 123 | (Python-defined features, FR-007) | none | kept: they call back | not checked |
| `LS/features/_projected_vector_feature.py` | 111 | (Python-defined features, FR-007) | none | kept: they call back | not checked |
| `LS/features/fold/_svariogram.py` and the fold rotation angle modules | 220 (`_svariogram.py`) | (profile fit stays in Python, 011) | none | kept | not checked |
| `LoopStructural/modelling/intrusions/*`, `LoopStructural/modelling/input/*`, `LS/features/builders/*` | n/a | (not native) | Stage 6; read-only builders decision | kept: out of scope | not checked |
