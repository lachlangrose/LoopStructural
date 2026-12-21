# Verification: 033-fdi-gradient-rate-rows

## Base

Commit: 6d651623
Date: 2026-12-21

Command: `cargo test --release`, run in each package folder. One command ran at a time. No code was changed.

### packages/loop_interpolation_core

| Test binary | Result |
| --- | --- |
| unittests | ok. 106 passed; 0 failed; 4 ignored; 0 measured; 0 filtered out; finished in 0.33s |
| tests/cg_tolerance.rs | ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.20s |
| tests/class_stencil.rs | ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.48s |
| tests/constraint_families.rs | ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s |
| tests/dropped_report.rs | ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s |
| tests/edge_cases.rs | ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s |
| tests/fdi_method.rs | ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s |
| tests/input_validation.rs | ok. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s |
| tests/memory.rs | ok. 3 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 0.29s |
| tests/memory_estimate.rs | ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.05s |
| tests/mesh_bounds.rs | ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.12s |
| tests/mesh_constraints.rs | ok. 30 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.88s |
| tests/mesh_fold.rs | ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 34.59s |
| tests/mesh_measure_weights.rs | ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.23s |
| tests/mesh_overrides.rs | ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.24s |
| tests/mesh_p2_parity.rs | ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 29.45s |
| tests/mesh_pli_parity.rs | ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.09s |
| tests/mesh_speed.rs | ok. 0 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s |
| tests/mesh_threads.rs | ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s |
| tests/parity_fixture.rs | ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.15s |
| tests/precision_f32.rs | ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 7.97s |
| tests/reference_problems.rs | ok. 3 passed; 0 failed; 5 ignored; 0 measured; 0 filtered out; finished in 1.76s |
| tests/scale_inequality.rs | ok. 2 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 3.39s |
| tests/session_admm.rs | ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.49s |
| tests/session_cg.rs | ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.31s |
| tests/sparse.rs | ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s |
| tests/sparse_bounds.rs | ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s |
| tests/standard_factory.rs | ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s |
| tests/warm_start_ridge.rs | ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 7.45s |
| Doc-tests | ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s |

Totals: passed=307, failed=0, ignored=14.

### packages/loop_model_core

Command: `cargo test --release --no-fail-fast` (the plain command stops at the
first failed binary; this run gives the results of all binaries).

| Test binary | Result |
| --- | --- |
| unittests src/lib.rs | ok. 272 passed; 0 failed; 0 ignored |
| tests/convert_v2.rs | ok. 41 passed; 0 failed; 1 ignored |
| tests/data_prepare.rs | ok. 7 passed; 0 failed; 0 ignored |
| tests/data_read.rs | ok. 17 passed; 0 failed; 1 ignored |
| tests/domain_fault.rs | ok. 12 passed; 0 failed; 0 ignored |
| tests/edit.rs | ok. 49 passed; 0 failed; 0 ignored |
| tests/edit_json.rs | ok. 23 passed; 0 failed; 0 ignored |
| tests/engine_callback.rs | ok. 11 passed; 0 failed; 0 ignored |
| tests/engine_isolation.rs | ok. 2 passed; 0 failed; 0 ignored |
| tests/engine_progress.rs | ok. 4 passed; 0 failed; 0 ignored |
| tests/engine_update.rs | ok. 17 passed; 0 failed; 0 ignored |
| tests/export_surfaces.rs | ok. 4 passed; 0 failed; 0 ignored |
| tests/fault_gradient.rs | ok. 3 passed; 0 failed; 0 ignored |
| tests/fault_grid_field.rs | ok. 4 passed; 0 failed; 0 ignored |
| tests/fault_nearest.rs | ok. 3 passed; 0 failed; 0 ignored |
| tests/fault_profile.rs | ok. 2 passed; 0 failed; 0 ignored |
| tests/fault_restore.rs | ok. 11 passed; 0 failed; 0 ignored |
| tests/fields_file.rs | ok. 17 passed; 0 failed; 0 ignored |
| tests/fold_build.rs | ok. 46 passed; 0 failed; 0 ignored |
| tests/fold_history.rs | ok. 15 passed; 0 failed; 0 ignored |
| tests/golden_abutting_fault.rs | ok. 3 passed; 0 failed; 0 ignored |
| tests/golden_domain_fault.rs | ok. 3 passed; 0 failed; 1 ignored |
| tests/golden_fold.rs | ok. 27 passed; 0 failed; 1 ignored |
| tests/golden_pli.rs | ok. 1 passed; 0 failed; 0 ignored |
| tests/golden_regions.rs | ok. 2 passed; 0 failed; 0 ignored |
| tests/golden_splay_fault.rs | FAILED. 4 passed; 1 failed; 0 ignored |
| tests/golden_surfaces.rs | FAILED. 53 passed; 2 failed; 0 ignored |
| tests/grid_field_frame.rs | ok. 2 passed; 0 failed; 0 ignored |
| tests/history_displaces.rs | ok. 6 passed; 0 failed; 0 ignored |
| tests/history_domain.rs | ok. 22 passed; 0 failed; 0 ignored |
| tests/history_edit.rs | ok. 29 passed; 0 failed; 1 ignored |
| tests/history_read.rs | ok. 10 passed; 0 failed; 0 ignored |
| tests/history_relations.rs | ok. 7 passed; 0 failed; 0 ignored |
| tests/impact.rs | ok. 27 passed; 0 failed; 0 ignored |
| tests/instructions.rs | ok. 41 passed; 0 failed; 2 ignored |
| tests/instructions_fault.rs | ok. 118 passed; 0 failed; 0 ignored |
| tests/instructions_faulted_fault.rs | ok. 4 passed; 0 failed; 0 ignored |
| tests/instructions_mesh_fault.rs | ok. 13 passed; 0 failed; 0 ignored |
| tests/instructions_settings.rs | ok. 20 passed; 0 failed; 0 ignored |
| tests/mesh_eval.rs | ok. 8 passed; 0 failed; 0 ignored |
| tests/model_build.rs | ok. 16 passed; 0 failed; 0 ignored |
| tests/model_eval.rs | ok. 9 passed; 0 failed; 0 ignored |
| tests/observations.rs | ok. 19 passed; 0 failed; 1 ignored |
| tests/recipe_digest.rs | ok. 3 passed; 0 failed; 0 ignored |
| tests/recipe_read.rs | ok. 7 passed; 0 failed; 0 ignored |
| tests/regions.rs | ok. 15 passed; 0 failed; 0 ignored |
| tests/relations.rs | ok. 22 passed; 0 failed; 0 ignored |
| tests/save.rs | ok. 24 passed; 0 failed; 0 ignored |
| tests/solved_fields.rs | ok. 16 passed; 0 failed; 0 ignored |
| tests/surface_timing.rs | ok. 0 passed; 0 failed; 3 ignored |
| tests/surfaces_clip.rs | ok. 12 passed; 0 failed; 0 ignored |
| tests/surfaces_kernel.rs | ok. 10 passed; 0 failed; 0 ignored |
| tests/surfaces_model.rs | ok. 31 passed; 0 failed; 0 ignored |
| tests/test_interpolator.rs | ok. 2 passed; 0 failed; 0 ignored |
| tests/unconformity.rs | ok. 33 passed; 0 failed; 0 ignored |
| tests/unit_lookup.rs | ok. 15 passed; 0 failed; 1 ignored |
| tests/update_abutting_fault.rs | ok. 31 passed; 0 failed; 0 ignored |
| tests/update_domain_fault.rs | ok. 9 passed; 0 failed; 0 ignored |
| tests/update_fault.rs | ok. 47 passed; 0 failed; 2 ignored |
| tests/update_faulted_fault.rs | ok. 33 passed; 0 failed; 0 ignored |
| tests/update_fold.rs | ok. 27 passed; 0 failed; 0 ignored |
| tests/update_foliation.rs | ok. 24 passed; 0 failed; 0 ignored |
| tests/update_mesh_fault.rs | ok. 36 passed; 0 failed; 7 ignored |
| tests/update_splay_fault.rs | ok. 30 passed; 0 failed; 3 ignored |
| Doc-tests | ok. 0 passed; 0 failed; 0 ignored |

Totals: passed=1431, failed=3, ignored=24.

### Failed tests on the base

- `loop_model_core` `tests/golden_splay_fault.rs`:
  `splay_ids_and_displacements_are_the_reference` ("2 of 497183 ids differ").
- `loop_model_core` `tests/golden_surfaces.rs`: `sc004::an_fault_splay`
  (3 far cells differ, 0 allowed).
- `loop_model_core` `tests/golden_surfaces.rs`:
  `sc002::ex_advanced_1_map_with_faults` (surface distance over the limit).
- `loop_interpolation_core`: none.

### Format and lint on the base

Run on commit 6d651623 in a temporary detached worktree (rustc 1.95.0).

| Package | `cargo fmt --check` | `cargo clippy --all-targets -- -D warnings` |
| --- | --- | --- |
| `loop_interpolation_core` | pass | fail: `clippy::large_enum_variant` on `enum Solver`, `src/session.rs:16` |
| `loop_common_core` | pass | pass |
| `loop_model_core` | fail: `src/api.rs:65`, `src/api.rs:103` (order of `use std::borrow::Cow`), `src/model/build.rs:1218` (line break) | fail: stops at the `loop_interpolation_core` error above |

These failures are on the base. Spec 033 does not change these files.

## SC-006

Command, in `packages/loop_interpolation_core`:
`cargo test --release --test gradient_rate -- --ignored fdi_rate_rows_time --nocapture`

Grid 57x57x57 nodes, step 1, `Constant([1, 0, 0])`, 56^3 cell centres.
The solve uses the default solver settings of the method.

| Measure | Time |
| --- | --- |
| Time 1: `Problem::add_gradient_rate` (all cell centres) | 19.4854 ms |
| Time 2: `FdiMethod::solve` (GradientNorm and one value row) | 1.4515868 s |
| Ratio (time 1 / time 2) | 0.0134 (limit 0.2) |

Result: pass.

- Computer: lachlan-pgn
- Threads: 20 logical CPUs (`nproc`); RAYON_NUM_THREADS not set
- Commit: 3ade4408 (the test was then committed in 54444142; the code under test is the same)

## Final

Commit: 54444142 (code of all tasks). Date: 2026-12-21. rustc 1.95.0.
Commands ran in each package folder, one at a time.
`cargo test --release --no-fail-fast` gives the results of all binaries.

| Package | Tests: passed / failed / ignored | Base | `cargo fmt --check` | `cargo clippy --all-targets -- -D warnings` |
| --- | --- | --- | --- | --- |
| `loop_interpolation_core` | 316 / 0 / 15 | 307 / 0 / 14 | pass | fail: base error only (`src/session.rs:16`, `large_enum_variant`) |
| `loop_common_core` | 88 / 0 / 0 | not recorded (doc change only) | pass | pass |
| `loop_model_core` | 1431 / 3 / 24 | 1431 / 3 / 24 | fail: base diffs only (`src/api.rs:65`, `src/api.rs:103`, `src/model/build.rs:1218`) | fail: base error only (stops at `loop_interpolation_core` `src/session.rs:16`) |

- `loop_interpolation_core`: 9 new tests pass (8 in `tests/gradient_rate.rs`,
  1 unit test `gradient_rate_sets_the_derivative`). The new ignored test is
  `fdi_rate_rows_time`. `tests/fdi_method.rs` still has 5 tests (one renamed).
- `loop_model_core`: the same 3 tests fail as on the base:
  `golden_splay_fault::splay_ids_and_displacements_are_the_reference`,
  `golden_surfaces::sc004::an_fault_splay`,
  `golden_surfaces::sc002::ex_advanced_1_map_with_faults`.
- With only `-A clippy::large_enum_variant` on the command line (a check, no
  code change), `cargo clippy --all-targets -- -D warnings` in
  `loop_interpolation_core` gives no warning. Thus spec 033 adds no lint
  failure.

Result: no new failure against the base (SC-005).

### Success criteria

| SC | Test | Result |
| --- | --- | --- |
| SC-001 | `gradient_rate::fdi_rate_equals_vector_length` | pass |
| SC-002 | `gradient_rate::all_supports_give_the_same_rate` | pass |
| SC-003 | `gradient_rate::rate_does_not_change_with_the_length_unit` | pass |
| SC-004 | `gradient_rate::concentric_fold_rate_is_constant` | pass |
| SC-005 | full `cargo test --release` of the three packages (table above) | pass: no new failure |
| SC-006 | `gradient_rate::fdi_rate_rows_time` (ignored; section SC-006) | pass: ratio 0.013, limit 0.2 |
