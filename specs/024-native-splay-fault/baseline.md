# Baseline: test results of the base (T001)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Conditions

- Commit: `79c3b94d139bedcefeb01303ceb4d5a9e8e429d4` (spec 029 is built; the spec 024
  documents are added). No code was changed for this file. Date: 2026-12-17.
- All commands ran in the detached worktree `/Users/lgrose/dev/LoopStructural-rs-024-base`
  (same commit), not in the spec worktree.
- Spec 029 is built: `src/model/build.rs` has `pub struct Equality` (line 128) and
  `build_mesh_job` sets `element_weighted: true` (line 821); `src/model/constraints.rs`
  has `pub fn splay_constraint` (line 224); `src/impact.rs` has `propagate` (line 35).
- Rust commands ran in `packages/loop_model_core` with
  `cargo test --release --no-fail-fast` and `--lib` plus one `--test <name>` for each of
  the 43 files in `tests/*.rs` except `update_mesh_fault`. `update_mesh_fault` was NOT
  run (it takes about 1 h 50 min). Doc tests were not run.
- Python 3.13 from a `.venv` of the base worktree, made with
  `uv sync --extra native --extra tests --extra dev --extra export --extra inequalities`.
  The binding packages `loop-model-core` and `loop-interpolation-core` are built from
  the base worktree (`direct_url.json` names the base path). `uv sync` changed `uv.lock`;
  the change was undone with `git checkout uv.lock`.

## Results

| Command | Result | Time |
|---|---|---|
| `cargo test --release --no-fail-fast` (lib and 43 test targets, no `update_mesh_fault`) | 967 passed, 2 failed, 6 ignored (44 result lines) | 17 min |
| `cargo test --release --no-fail-fast --features parallel` (same targets) | 967 passed, 2 failed (the same 2), 6 ignored | 15 min |
| `cargo test --release --features parallel --test update_mesh_fault` | not run. Last result (spec 023 `verification.md`, code of spec 023): 26 passed, 14 failed. Spec 029 `verification.md` (after spec 029): 13 of the 14 `[!]` tests pass, 1 stays failed (`s5_a_mesh_fault_with_trace_anisotropy_1_has_a_gradient_across_the_trace`, P2 only). Run time about 1 h 50 min. | - |
| `python3 packages/loop_common_core/tools/check_layers.py` | pass: exit code 0 | - |
| `ruff check LoopStructural packages` | 50 errors (8 fixable) | - |
| `pytest` | 29 failed, 3786 passed, 127 skipped, 117 deselected | 18 min |
| `pytest -m golden_slow` | 8 failed, 57 passed, 24 skipped, 7 xfailed, 2 xpassed | 43 min |

## The 2 failed Rust tests (serial and `parallel`, the same)

Both are in `tests/update_fault.rs`.

- `gold_uncut_advanced_1_gives_the_reference_unit_ids`: 390 of 464829 ids are
  different (OP8, known; failed in spec 022 and spec 023 too).
- `s3_a_faulted_foliation_differs_by_the_throw_across_the_fault`: panic at line 462:
  "P2 at z = 300: the 2 sides differ by 99.98066777553123, the throw is 100".
  This test is NOT in the failed list of spec 023 `verification.md` (3 failed there:
  OP8, the PLI test `s4_crossing_faults_of_pli_give_the_foliation_of_the_grid_method`
  and one more). It is a failure that exists at this base, before any change of spec
  024. The PLI test `s4_crossing_faults_of_pli_...` passes now (spec 029).

## Failed tests of `pytest` (29)

Spec 029 does not give a list of names. The names are the same as the list of spec
023 `baseline.md` (cause: no `NativeModel` binding), less the 3 names of
`tests/native/test_instruction_fixtures.py`, which pass now.

`tests/fault_evaluation/test_native_faults.py` (6):
`test_native_restore_matches_python[f1_u0]`, `[f4_u0]`, `[f4_u3]`, `[cutting_faults]`,
`test_native_used_by_default`, `test_native_off_by_variable`.

`tests/fault_evaluation/test_native_field.py` (11):
`test_native_feature_value_exists`,
`test_native_capture_matches_python[f1_u0]`, `[f4_u0]`, `[f4_u3]`, `[cutting_faults]`,
`[plugin]`, `[stopped_fault]`, `[faulted_fold]`, `[onlap_domain]`,
`test_gradient_on_fault_is_nan_and_warns_once`, `test_unconformity_region_uses_native_path`.

`tests/fault_evaluation/test_native_safety.py` (9):
`test_native_path_is_used`, `test_second_call_reads_no_file_and_keeps_chain`,
`test_changed_displacement_is_used`, `test_gil_is_released_during_restore`,
`test_two_threads_equal_single_thread`, `test_one_thread_equals_all_threads`,
`test_empty_points`, `test_nan_coordinate`, `test_bad_spec_raises_and_state_is_kept`.

`tests/native_build/test_problem_inputs.py` (1): `test_solve_field_is_unchanged`.

`tests/unit/modelling/test_diagnostics_frames.py` (1):
`test_native_built_faulted_feature_has_no_assembled_residuals`.

`tests/unit/modelling/test_native_fault_frame.py` (1):
`test_the_native_fault_frame_is_the_cg_fault_frame`.

## Failed tests of `pytest -m golden_slow` (8)

Some golden values change from run to run, so only the names are recorded.

- `tests/integration/test_recipe_examples.py::test_example_round_trip[fold_3_p2_fold]`
- `tests/model_golden/test_example_cases.py::test_example_case_matches_reference[...]`:
  `ex_basic_6_unconformities_and_faults`, `ex_basic_7_fault_parameters_a`,
  `ex_basic_7_fault_parameters_b`, `ex_basic_7_fault_parameters_c`,
  `ex_basic_7_fault_parameters_d`, `ex_fold_3_p2_fold`.
- `tests/model_golden/test_regularisation_sensitivity.py::test_regularisation_x10_fails[ex_fold_1_folded_foliation]`
  (this name is not in the spec 023 list; `ex_fold_1_folded_foliation` itself passes
  now, after the new goldens of spec 029).

## `git grep -n splays` (for T003)

Command: `git grep -n splays -- 'packages/loop_model_core/tests/*.rs' packages/loop_model_core/src/instructions/mod.rs`
(paths are shown relative to `packages/loop_model_core`).

```text
src/instructions/mod.rs:105:/// A fault is blocked if it has `splays` or `regions`, or a cut whose source is not
src/instructions/mod.rs:107:/// `splays` or `regions` names is blocked too, so both ends of such a link are
src/instructions/mod.rs:148:                !regions.is_empty() || e.splays.as_ref().is_some_and(|s| !s.is_empty())
src/instructions/mod.rs:160:            let named = e.splays.iter().flatten();
src/instructions/mod.rs:439:            fault("B", r#""splays":["C"],"#),
tests/impact.rs:262:        fault("s", json!({"splays": ["h"]})),
tests/impact.rs:568:        fault("s", json!({"splays": ["h"]})),
tests/instructions.rs:745:        // The fault "lf" splays from "lg". Both are blocked (spec 019).
tests/instructions.rs:746:        r#"{"kind":"fault","name":"lf","displacement":1.0,"splays":["lg"]}"#.to_string(),
tests/instructions.rs:802:    // The fault "f" splays from "g", so "f" is blocked.
tests/instructions.rs:804:        r#"{"kind":"fault","name":"f","displacement":1.0,"splays":["g"]}"#.to_string(),
tests/instructions.rs:833:        r#"{"kind":"fault","name":"north_fault","displacement":1.0,"splays":["south_fault"]}"#
tests/recipe_read.rs:79:/// frame, and the faults that it abuts or splays from.
tests/recipe_read.rs:92:    needs.extend(strings("splays"));
tests/relations.rs:163:        r#"{"kind":"fault","name":"h","displacement":1.0,"splays":["f"]}"#,
tests/relations.rs:515:            r#"{"kind":"fault","name":"second","displacement":1.0,"splays":["first"]}"#,
tests/relations.rs:604:            r#"{"kind":"fault","name":"h","displacement":1.0,"splays":["d"]}"#,
tests/solved_fields.rs:924:const LINKED_FAULT: &str = r#"{"kind":"fault","name":"f","displacement":50.0,"splays":["g"]}"#;
tests/unconformity.rs:557:        fault_with("f", r#","splays":["g"]"#),
tests/unconformity.rs:613:    let features = [fault_with("f", r#","splays":["g"]"#), fault("g")];
tests/update_abutting_fault.rs:302:        json!({"splays": ["E"]}),
tests/update_abutting_fault.rs:331:    let text = recipe_with(json!({"splays": ["B"]}), json!({}), &[]);
tests/update_fault.rs:668:        json!({"splays": ["g"]}),
tests/update_fault.rs:2418:    let link = json!({"splays": ["g"]});
tests/update_faulted_fault.rs:342:fn s3_a_faulted_fault_that_splays_stays_blocked() {
tests/update_faulted_fault.rs:343:    let text = crossing_a_keys(json!({"splays": ["G"]}), &[fault_g()]);
tests/update_faulted_fault.rs:379:    // B splays from the third fault G, so B is blocked. A has B in its list, so A is blocked too.
tests/update_faulted_fault.rs:381:        let text = crossing_with(|a, b| (a, with_keys(b, json!({"splays": ["G"]}))));
tests/update_foliation.rs:239:    let linked = fault_with("f", r#","splays":["g"]"#);
```

## Pass rule of this spec

No new failed test and no new ruff error against this file. The known failures are:
the 2 Rust tests above, the `update_mesh_fault` tests that failed before (not run
here), the 29 pytest names and the 8 golden_slow names above.
