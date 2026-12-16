# Baseline: test results of the base (T001)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Conditions

- Commit: `5a211934d4ba5ff329b2f8e1e2ecbfddc978755c` (branch `feat/029-pli-orthogonal-weight`,
  tasks of spec 029 added). No code was changed for this file. Date: 2026-12-16.
- The CPU was shared with other sessions, so the runs were slow (about 2.5 hours in all).
- Python 3.13.2 from a `.venv` of this worktree, made with (repository root):
  `uv sync --extra native --extra tests --extra dev --extra export --extra inequalities`.
  The binding packages `loop-common-core`, `loop-interpolation-core` and `loop-model-core`
  are built from this worktree. `uv sync` changed `uv.lock`; each change was undone with
  `git checkout uv.lock`. `uv.lock` is unchanged now.
- `.venv/bin/python -c "import loop_model_core, loop_interpolation_core, loop_common_core"`
  works.
- Command to rebuild the bindings after a Rust change (it was run and it works; the
  rebuild uses the cargo cache and takes a few seconds when the Rust code is built):

```text
uv sync --extra native --extra tests --extra dev --extra export --extra inequalities \
  --reinstall-package loop-model-core --reinstall-package loop-interpolation-core \
  --reinstall-package loop-common-core --refresh-package loop-model-core \
  --refresh-package loop-interpolation-core --refresh-package loop-common-core
git checkout uv.lock
```

  The `--refresh-package` options are there because the packages have no `cache-keys`:
  without them, `uv` can use a cached build that does not contain the new Rust code.
  Run the `pytest` commands as `.venv/bin/python -m pytest`.

## Results

| Command | Result |
|---|---|
| `cargo test --release --no-fail-fast` in `packages/loop_interpolation_core` | 297 passed, 0 failed, 14 ignored |
| `cargo test --release --no-fail-fast --features parallel` in `packages/loop_interpolation_core` | 303 passed, 0 failed, 14 ignored |
| `cargo test --release --no-fail-fast` in `packages/loop_model_core` | 992 passed, 17 failed, 6 ignored |
| `cargo test --release --no-fail-fast --features parallel` in `packages/loop_model_core` | 992 passed, 17 failed (the same 17), 6 ignored |
| `python3 packages/loop_common_core/tools/check_layers.py` | pass: exit code 0 |
| `ruff check LoopStructural packages` | 50 errors (8 fixable) |
| `pytest` | 31 failed, 3784 passed, 127 skipped, 117 deselected (17 min 58 s) |
| `pytest -m golden_slow` | 8 failed, 57 passed, 24 skipped, 7 xfailed, 2 xpassed (39 min 50 s) |

The numbers of passed tests are the sums of the lines `test result` of all test targets
of the package (unit tests, integration tests and doc tests).

## Failed Rust tests of `packages/loop_model_core` (17)

The same 17 tests fail with and without `--features parallel`. The numbers of the failed
PLI tests are different in a parallel run (the order of the sums changes the last digits),
but each failure has the same kind. The numbers below are from the run with no feature.

The 3 known failures outside `update_mesh_fault`:

- `update_fault` `gold_uncut_advanced_1_gives_the_reference_unit_ids` (OP8, known):
  `390 of 464829 ids are different` (below=304520, above=2150).
- `update_faulted_fault` `s4_crossing_faults_of_pli_give_the_foliation_of_the_grid_method`
  (`[!]`, spec 022 T013): `update: NoConvergence { feature: "A__2" }`.
- `update_abutting_fault` `s4_the_abut_works_with_a_pli_fault_a` (`[!]`, spec 023):
  `first update: NoConvergence { feature: "A__2" }`.

The 14 `[!]` tests of `update_mesh_fault` (spec 021 T018, PLI weights, spec 029):

| Test | Failure output |
|---|---|
| `s4_frame_an_fault_throw_pli_agrees_with_python` | c1: worst error 6.8e-15 (limit 1.2e-15, the values are about 1e-13); c2: worst error 2.04e-5 (Rust -1.0135e-4, Python -8.097e-5, limit 3.2e-7) |
| `s4_frame_ex_basic_7_pli_agrees_with_python` | `ex_basic_7_fault_parameters_a` c1: worst error 1.29e-7 (Rust 8.614e-6, Python 8.485e-6, limit 2.6e-8) |
| `s4_frame_ex_fault_1_pli_agrees_with_python` | `ex_fault_1_fault_only` c1: worst error 0.5102 (Rust -1.7315, Python -2.2417, limit 0.00825) |
| `s4_frame_an_fault_tip_pli_agrees_with_python` | `an_fault_tip PLI: update: the solve of feature fault__2 did not converge` |
| `s5_the_displacement_of_a_mesh_fault_is_the_python_displacement` | same text, feature `fault__2` (`an_fault_tip` PLI) |
| `s5_the_ids_of_a_model_with_a_mesh_fault_are_the_python_ids` | same text, feature `fault__2` (`an_fault_tip` PLI) |
| `s5_a_mesh_fault_with_trace_anisotropy_1_has_a_gradient_across_the_trace` | `first update: NoConvergence { feature: "f__2" }` |
| `s5_edit_the_data_of_a_mesh_fault_builds_the_fault_and_its_user` | `PLI: update: the solve of feature f__2 did not converge` |
| `s5_a_mesh_fault_cut_by_an_unconformity_acts_only_where_the_cut_keeps_it` | `PLI, z = 250: jump 9.45e-7` |
| `s5_the_9_pairs_of_fault_and_foliation_methods_differ_by_the_throw` | `fault PLI, foliation FDI, z = 300: the 2 sides differ by 9.65e-6, the throw is 100` |
| `s5_a_foliation_that_is_cut_by_a_foliation_with_a_mesh_fault_follows_the_fault` | `PLI: shift 0` (the foliation does not move) |
| `s5_edit_the_displacement_of_a_mesh_fault_builds_only_its_user_and_not_its_frame` | `PLI: a is equal` |
| `s5_edit_the_steps_of_a_mesh_fault_builds_only_its_user` | `PLI: a is equal` |
| `s5_the_order_of_an_fdi_fault_and_a_pli_fault_is_the_order_of_the_list` | `the 2 orders give the same values: [[600.000033274194, 600.0000425209143], [600.000033274194, 600.0000425209143]]` |

In a parallel run, `update_mesh_fault` has 26 passed and 14 failed (the same 14 tests).
Other numbers of the parallel run: the jump of the `z = 250` test is 9.32e-7.

## Failed tests of `pytest` (31)

Compared with `specs/023-native-abutting-fault/baseline.md` (32 failed): the 29 names of
groups 1 to 5 below are the same names. The 3 failed tests of
`tests/native/test_instruction_fixtures.py` of that file pass now. Two other tests fail
now (group 6): the data file `packages/loop_model_core/tests/data/recipe_model/an_abutting_fault.json`
does not exist in this checkout (`FileNotFoundError`), and the list of files of that folder
starts with `an_dipping_plane.json`, not `an_abutting_fault.json`. Both are in
`tests/native/test_recipe_model_fixtures.py`. They are not caused by spec 029.

1. `tests/fault_evaluation/test_native_faults.py` (6): `test_native_off_by_variable`,
   `test_native_restore_matches_python[cutting_faults]`, `[f1_u0]`, `[f4_u0]`, `[f4_u3]`,
   `test_native_used_by_default`.
2. `tests/fault_evaluation/test_native_field.py` (11): `test_gradient_on_fault_is_nan_and_warns_once`,
   `test_native_capture_matches_python[cutting_faults]`, `[f1_u0]`, `[f4_u0]`, `[f4_u3]`,
   `[faulted_fold]`, `[onlap_domain]`, `[plugin]`, `[stopped_fault]`,
   `test_native_feature_value_exists`, `test_unconformity_region_uses_native_path`.
3. `tests/fault_evaluation/test_native_safety.py` (9): `test_bad_spec_raises_and_state_is_kept`,
   `test_changed_displacement_is_used`, `test_empty_points`, `test_gil_is_released_during_restore`,
   `test_nan_coordinate`, `test_native_path_is_used`, `test_one_thread_equals_all_threads`,
   `test_second_call_reads_no_file_and_keeps_chain`, `test_two_threads_equal_single_thread`.
4. `tests/native_build/test_problem_inputs.py` (1): `test_solve_field_is_unchanged`.
5. `tests/unit/modelling/test_diagnostics_frames.py` (1):
   `test_native_built_faulted_feature_has_no_assembled_residuals`;
   `tests/unit/modelling/test_native_fault_frame.py` (1):
   `test_the_native_fault_frame_is_the_cg_fault_frame`.
6. `tests/native/test_recipe_model_fixtures.py` (2): `test_there_is_one_file_for_each_case`,
   `test_recipe_model_fixture_is_current[an_abutting_fault]`.

## Failed tests of `pytest -m golden_slow` (8)

The same 8 names as `specs/023-native-abutting-fault/baseline.md`.

- `tests/integration/test_recipe_examples.py::test_example_round_trip[fold_3_p2_fold]`
- `tests/model_golden/test_example_cases.py::test_example_case_matches_reference[...]`:
  `ex_basic_6_unconformities_and_faults`, `ex_basic_7_fault_parameters_a`,
  `ex_basic_7_fault_parameters_b`, `ex_basic_7_fault_parameters_c`,
  `ex_basic_7_fault_parameters_d`, `ex_fold_1_folded_foliation`,
  `ex_fold_3_p2_fold`.

## `git grep -n -w scaled_stop` (for T014)

Run before this file existed. 49 lines: 15 in code and 34 in `specs/`. The 15 code lines:

```text
packages/loop_interpolation_core/src/mesh_method/method.rs:26:pub const SCALED_STOP: &str = "scaled_stop";
packages/loop_interpolation_core/src/mesh_method/method.rs:236:    scaled_stop: bool,
packages/loop_interpolation_core/src/mesh_method/method.rs:305:            scaled_stop: false,
packages/loop_interpolation_core/src/mesh_method/method.rs:430:            self.scaled_stop = on;
packages/loop_interpolation_core/src/mesh_method/method.rs:505:        problem.set_scaled_stop(self.scaled_stop);
packages/loop_interpolation_core/src/sparse.rs:41:    scaled_stop: bool,
packages/loop_interpolation_core/src/sparse.rs:155:/// Solve `N x = rhs` on the Jacobi-scaled system (the mesh setting `scaled_stop`).
packages/loop_interpolation_core/src/sparse.rs:281:            scaled_stop: false,
packages/loop_interpolation_core/src/sparse.rs:429:            scaled_stop: false,
packages/loop_interpolation_core/src/sparse.rs:478:        self.scaled_stop = on;
packages/loop_interpolation_core/src/sparse.rs:514:        let cg = if self.scaled_stop {
packages/loop_interpolation_core/src/sparse/assembled.rs:126:        let scaled_stop = self.scaled_stop;
packages/loop_interpolation_core/src/sparse/assembled.rs:129:        let cg = if scaled_stop {
packages/loop_interpolation_core/src/sparse/assembled.rs:220:        assert!(!problem.scaled_stop);
packages/loop_model_core/src/model/build.rs:471:        method.set_setting("scaled_stop", SettingValue::Bool(true))?;
```

The 34 lines in `specs/` are in the documents of specs 021 and 029
(`specs/021-native-mesh-fault-frames/{plan.md,tasks.md,run-state.json,verification.md}`,
`specs/029-pli-orthogonal-weight/{spec.md,plan.md,tasks.md}`, `specs/README.md`).

## `git grep -n "Observation::Tangent"` (for T004)

Run before this file existed. 36 lines: 16 in code and 20 in `specs/`. The 16 code lines
(T004 sets the field `element_weighted` in each literal; the lines of `observation.rs`
that match with `..` are patterns and need no new field):

```text
packages/loop_common_core/src/observation.rs:103:            Observation::Tangent { .. } => ObservationKind::Tangent,
packages/loop_common_core/src/observation.rs:116:            | Observation::Tangent { points, .. }
packages/loop_common_core/tests/observation.rs:35:    let tangent = Observation::Tangent {
packages/loop_interpolation_core/src/fdi_method.rs:454:                Observation::Tangent {
packages/loop_interpolation_core/src/mesh_method/method.rs:121:        | Observation::Tangent {
packages/loop_interpolation_core/src/mesh_method/points.rs:89:        Observation::Tangent {
packages/loop_interpolation_core/src/mesh_method/points.rs:351:                Observation::Tangent {
packages/loop_interpolation_core/tests/common/mesh_fixture.rs:99:        "tangent" => Observation::Tangent {
packages/loop_interpolation_core/tests/mesh_constraints.rs:597:        m.add_observation(Observation::Tangent {
packages/loop_interpolation_core/tests/mesh_constraints.rs:745:        Observation::Tangent {
packages/loop_interpolation_core_py/src/interpolator.rs:191:                _ => Observation::Tangent {
packages/loop_model_core/src/model/build.rs:411:        out.push(Observation::Tangent {
packages/loop_model_core/src/model/build.rs:831:            extra.push(Observation::Tangent {
packages/loop_model_core/src/model/build.rs:1061:                        _ => Observation::Tangent {
packages/loop_model_core/src/model/build.rs:1142:                        Observation::Tangent {
packages/loop_model_core/tests/update_mesh_fault.rs:775:        if let loop_common_core::observation::Observation::Tangent { points, .. } = &o {
```

## Pass rule of this spec

No new failed test and no new ruff error against this file. The known failures
are: OP8 (1 Rust test), the 2 `[!]` PLI tests of specs 022 T013 and 023, the 14 `[!]`
tests of `update_mesh_fault` (spec 021 T018, PLI weights), the 31 pytest names and the 8
golden_slow names above.

## After the merge of spec 023 (`14498c65`, merge commit `cb58715f`)

The merge adds `packages/loop_model_core/tests/data/recipe_model/an_abutting_fault.json`.
It fixes the 2 pytest failures of `tests/native/test_recipe_model_fixtures.py`
(`test_there_is_one_file_for_each_case`, `test_recipe_model_fixture_is_current[an_abutting_fault]`).
The pytest baseline of this spec is thus 29 failed (the names of the 023 baseline).
