# Baseline: test results of the base (T001)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Conditions

- Commit: `51cb48c3` (spec 022 finished, all 19 tasks done, verification written).
  No code was changed for this file. Date: 2026-12-16.
- The Rust and Python code of `51cb48c3` is the code of `4c1fd193`:
  `git diff --stat 4c1fd193 51cb48c3` shows only 4 files in
  `specs/022-native-faulted-fault/`. The spec 022 `verification.md` ran all its Rust
  commands at `4c1fd193`. Its Python runs ran at `5b103a4a`; the commit `4c1fd193`
  changes only `Model::instructions` (not called by the binding) and Rust tests.
  Thus the results of the spec 022 `verification.md` are the results of this base,
  and the full suites were not run again here (each takes 10 to 60 minutes).
- Commands that ran at this base: `cargo test --release --no-run` in
  `packages/loop_model_core` (pass, all test targets compile), the layer check, and
  ruff.
- Python 3.13 from a `.venv` of this worktree, made with
  `uv sync --extra native --extra tests --extra dev --extra export --extra inequalities`.
  The binding packages are built from this worktree. `uv sync` changed `uv.lock`
  (revision line); the change was undone with `git checkout uv.lock`.
- The names of spec 021 and 022 exist: `src/history/closure.rs`;
  `Fault::frame: [crate::mesh::field::SupportField; 3]` (`fault/mod.rs` line 29);
  `link_faults` (`extents.rs` line 212) with a `positions` parameter.

## Results

| Command | Result | Source |
|---|---|---|
| `cargo test --release --no-fail-fast` (all targets except `update_mesh_fault`) in `packages/loop_model_core` | 919 passed, 2 failed, 6 ignored | spec 022 `verification.md` (same code) |
| `cargo test --release --no-fail-fast --features parallel` (same targets) | 919 passed, 2 failed (the same 2), 6 ignored | spec 022 `verification.md` |
| `cargo test --release --features parallel --test update_mesh_fault` | 26 passed, 14 failed (the 14 `[!]` tests of spec 021 T018, PLI weights, spec 029) | spec 022 `verification.md` |
| `cargo test --release --no-run` | pass | run at this base |
| `python3 packages/loop_common_core/tools/check_layers.py` | pass: exit code 0 | run at this base |
| `ruff check LoopStructural packages` | 50 errors | run at this base |
| `pytest` | 32 failed, 3778 passed, 127 skipped, 117 deselected | spec 022 `verification.md` |
| `pytest -m golden_slow` | 8 failed, 57 passed, 24 skipped, 7 xfailed, 2 xpassed | spec 022 `verification.md` |

The 2 failed Rust tests:

- `update_fault` `gold_uncut_advanced_1_gives_the_reference_unit_ids` (OP8, known).
- `update_faulted_fault` `s4_crossing_faults_of_pli_give_the_foliation_of_the_grid_method`
  (`[!]`, `NoConvergence { feature: "A__2" }`, PLI orthogonal weights, spec 029).

## Failed tests of `pytest` (32)

Each name is in the spec 021 `baseline.md` (the cause: no `NativeModel` binding,
see there).

`tests/fault_evaluation/test_native_faults.py` (6):
`test_native_off_by_variable`, `test_native_restore_matches_python[cutting_faults]`,
`test_native_restore_matches_python[f1_u0]`, `test_native_restore_matches_python[f4_u0]`,
`test_native_restore_matches_python[f4_u3]`, `test_native_used_by_default`.

`tests/fault_evaluation/test_native_field.py` (11):
`test_gradient_on_fault_is_nan_and_warns_once`,
`test_native_capture_matches_python[cutting_faults]`, `[f1_u0]`, `[f4_u0]`, `[f4_u3]`,
`[faulted_fold]`, `[onlap_domain]`, `[plugin]`, `[stopped_fault]`,
`test_native_feature_value_exists`, `test_unconformity_region_uses_native_path`.

`tests/fault_evaluation/test_native_safety.py` (9):
`test_bad_spec_raises_and_state_is_kept`, `test_changed_displacement_is_used`,
`test_empty_points`, `test_gil_is_released_during_restore`, `test_nan_coordinate`,
`test_native_path_is_used`, `test_one_thread_equals_all_threads`,
`test_second_call_reads_no_file_and_keeps_chain`, `test_two_threads_equal_single_thread`.

`tests/native/test_instruction_fixtures.py` (3):
`test_the_anisotropy_file_has_the_2_directions`,
`test_the_profile_file_has_the_python_profile`,
`test_there_is_one_fields_file_for_each_faulted_case`.

`tests/native_build/test_problem_inputs.py` (1): `test_solve_field_is_unchanged`.

`tests/unit/modelling/test_diagnostics_frames.py` (1):
`test_native_built_faulted_feature_has_no_assembled_residuals`.

`tests/unit/modelling/test_native_fault_frame.py` (1):
`test_the_native_fault_frame_is_the_cg_fault_frame`.

## Failed tests of `pytest -m golden_slow` (8)

The same 8 names as the spec 021 `baseline.md`. Some golden values change from
run to run, so only the names are recorded.

- `tests/integration/test_recipe_examples.py::test_example_round_trip[fold_3_p2_fold]`
- `tests/model_golden/test_example_cases.py::test_example_case_matches_reference[...]`:
  `ex_basic_6_unconformities_and_faults`, `ex_basic_7_fault_parameters_a`,
  `ex_basic_7_fault_parameters_b`, `ex_basic_7_fault_parameters_c`,
  `ex_basic_7_fault_parameters_d`, `ex_fold_1_folded_foliation`,
  `ex_fold_3_p2_fold`.

## `git grep -n abuts packages/loop_model_core/tests` (for T007 and T012)

Lines in `.rs` files (the data files with `abuts: []` and the instruction JSON
files are left out):

```text
packages/loop_model_core/tests/impact.rs:225:        fault("f", json!({"abuts": [{"fault": "h", "side": 1}]})),
packages/loop_model_core/tests/instructions.rs:745:        // The fault "lf" abuts "lg". Both are blocked (spec 019).
packages/loop_model_core/tests/instructions.rs:746:        r#"{"kind":"fault","name":"lf","displacement":1.0,"abuts":[{"fault":"lg","side":1}]}"#
packages/loop_model_core/tests/instructions.rs:803:    // The fault "f" abuts "g", so "f" is blocked.
packages/loop_model_core/tests/instructions.rs:805:        r#"{"kind":"fault","name":"f","displacement":1.0,"abuts":[{"fault":"g","side":1}]}"#
packages/loop_model_core/tests/instructions.rs:835:        r#"{"kind":"fault","name":"north_fault","displacement":1.0,"abuts":[{"fault":"south_fault","side":1}]}"#
packages/loop_model_core/tests/recipe_read.rs:79:/// frame, and the faults that it abuts or splays from.
packages/loop_model_core/tests/recipe_read.rs:93:    needs.extend(names_in(&value, "abuts", "fault"));
packages/loop_model_core/tests/relations.rs:144:        r#"{"kind":"fault","name":"h","displacement":1.0,"abuts":[{"fault":"f","side":-1}]}"#,
packages/loop_model_core/tests/relations.rs:514:            r#"{"kind":"fault","name":"first","displacement":1.0,"abuts":[{"fault":"second","side":1}]}"#,
packages/loop_model_core/tests/relations.rs:591:                r#"{"kind":"fault","name":"h","displacement":1.0,"abuts":[{"fault":"d","side":1}]}"#,
packages/loop_model_core/tests/solved_fields.rs:925:    r#"{"kind":"fault","name":"f","displacement":50.0,"abuts":[{"fault":"g","side":1}]}"#;
packages/loop_model_core/tests/unconformity.rs:557:        fault_with("f", r#","abuts":[{"fault":"g","side":1}]"#),
packages/loop_model_core/tests/unconformity.rs:614:        fault_with("f", r#","abuts":[{"fault":"g","side":1}]"#),
packages/loop_model_core/tests/update_fault.rs:668:        json!({"abuts": [{"fault": "g", "side": 1}]}),
packages/loop_model_core/tests/update_fault.rs:1047:// `ex_fault_2_fault_network` is not here: its fault_1 abuts fault_2, so D5 blocks it.
packages/loop_model_core/tests/update_fault.rs:2419:    let link = json!({"abuts": [{"fault": "g", "side": 1}]});
packages/loop_model_core/tests/update_faulted_fault.rs:342:fn s3_a_faulted_fault_that_abuts_stays_blocked() {
packages/loop_model_core/tests/update_faulted_fault.rs:343:    let text = crossing_a_keys(json!({"abuts": [{"fault": "G", "side": 1}]}), &[fault_g()]);
packages/loop_model_core/tests/update_faulted_fault.rs:385:    // B abuts the third fault G, so B is blocked. A has B in its list, so A is blocked too.
packages/loop_model_core/tests/update_faulted_fault.rs:390:                with_keys(b, json!({"abuts": [{"fault": "G", "side": 1}]})),
packages/loop_model_core/tests/update_foliation.rs:239:    let linked = fault_with("f", r#","abuts":[{"fault":"g","side":1}]"#);
```

## Pass rule of this spec

No new failed test and no new ruff error against this file. The known failures
are: OP8 (1 Rust test), the `[!]` PLI test of spec 022 T013, the 14 `[!]` tests of
`update_mesh_fault` (spec 021 T018, PLI weights, spec 029), the 32 pytest names and
the 8 golden_slow names above.
