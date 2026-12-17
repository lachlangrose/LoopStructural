# Verification: spec 027, native surfaces and block model

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Conditions

- Final commit: `a8d7f18c` (branch `feat/027-native-surfaces-block-model`). This file is
  added in the commit after it. No code changed after `a8d7f18c`.
- Base: `cc56279b` (see `baseline.md`). Build start commit: `723ef283`.
- Date: 2026-12-18. Machine: Apple M2 Pro, 10 cores, 16 GB, macOS (Darwin 24.6).
- All commands ran in the spec worktree `/Users/lgrose/dev/LoopStructural-rs-027`.
- Another build (spec 026) shared the machine during the test runs, except during the
  timing runs (see "Times").
- Interruption: the first final serial run (03:03) stopped with exit code 144 after
  about 4 minutes. Cause (from the managing session): a build-026 worker ran
  `pkill -f "cargo test"; pkill -f "/target/release/deps"`, which also stopped the
  processes of this build. It was not a defect of this spec. The run was started again
  (03:08 to 03:25) and the results below are from that run. Build-026 now stops only its
  own processes, and the workers of this build stop only the processes that they start.

## Results

| Command | Result |
|---|---|
| `cargo fmt --check` in `packages/loop_io_core` | pass |
| `cargo fmt --check` in `packages/loop_model_core` | pass |
| `cargo clippy --all-targets -- -D warnings` in `packages/loop_io_core` | pass |
| `cargo clippy --all-targets -- -D warnings` in `packages/loop_model_core` | pass |
| `cargo clippy --all-targets --features parallel -- -D warnings` in `packages/loop_model_core` | pass |
| `cargo test --release` in `packages/loop_io_core` | 22 passed (5 + 17), 0 failed |
| `cargo test --release --no-fail-fast --lib --test <each file except update_mesh_fault>` in `packages/loop_model_core` (52 result lines) | 1122 passed, 1 failed, 13 ignored (16 min 29 s) |
| the same with `--features parallel` | 1125 passed, 1 failed (the same known test), 13 ignored (17 min 49 s) |
| `cargo test --release --features parallel --test golden_surfaces` | included in the line above (58 tests: SC-001 to SC-005, SC-013) |
| `cargo test --release --test update_mesh_fault` | not run (about 2 h; as the base) |
| `cargo check --all-targets` in `packages/loop_model_core_py` | pass |
| `python3 packages/loop_common_core/tools/check_layers.py` | pass (exit 0) |
| `ruff check LoopStructural packages` | 50 errors (8 fixable), the same as the base: no new error |
| `ruff check` and `black --check` of `tests/native/make_surface_references.py` and `tests/native/test_vtk_export.py` | pass |
| `.venv/bin/python -m pytest tests/native/test_vtk_export.py -rs` | 3 passed, 0 skipped (the second reader RAN, `vtk` 9.6.2 in the `.venv`) |
| `pytest` (full) and `pytest -m golden_slow` | not run: no Python production code changed (only the test script and the new test) |

The 1 failed Rust test is `update_fault` `gold_uncut_advanced_1_gives_the_reference_unit_ids`.
It is the known failure of the base. Pass rule: no new failed test and no new ruff error.
Result: PASS.

The 3 new ignored tests against the base are the timing tests of `surface_timing.rs`
(SC-006 to SC-008). They ran separately (see "Times").

## Times (from `measurements.md`)

1 run each, on a quiet machine (build-026 paused). `geoviewer-headless` (not part of this
build) used about 1.3 cores in each run, and `suggestd` about 0.8 core.

| Run | Commit | Load at start (Python / Rust) | Python | SC-006 | SC-007 | SC-008 |
|---|---|---|---|---|---|---|
| 1 (T019) | `fad5f2f7` | 2.73 / 3.07 | 0.296 s (recipe grid, not comparable) | 0.0153 s pass | 77.06 s FAIL | 2.38 FAIL (`ex_basic_4`) |
| 2 (T028) | `189475ad` | 5.17 / 4.49 | 16.288 s | 0.0201 s pass | 8.368 s FAIL (limit 8.144) | 1.016 pass |
| 3 (T031) | `ba35b122` | 3.92 / 3.93 | 16.375 s | 0.0202 s pass | 5.250 s pass (limit 8.188) | 1.022 pass |

- Run 1: the Python time was measured on the recipe grid (41 x 34 x 8 nodes), not on the
  100 x 100 x 50 nodes of SC-007 (fixed in T027). Build-026 says that one of its commands
  possibly ran in the first minutes of run 1. SC-008 used `ex_basic_4_multiple_groups`,
  which has no group in the engine (lookup 2 ms); T027 uses
  `ex_basic_6_unconformities_and_faults`.
- Like for like: the Python time covers `get_stratigraphic_surfaces()` and
  `get_fault_surfaces()`. Both evaluate the features on the grid and run marching cubes.
  The Rust test does the same steps, on the same grid, with 1 thread.
- Speed changes between the runs (T026, T029, T030) keep the meshes equal bit for bit
  (mesh hashes in the task results).
- The timing runs after `ba35b122`: none. T032 and T033 did not change the SC-007 path in
  a measurable way (a check run on a loaded machine gave 5.34 s).

## Open points and their answers

The user told the build session to take the recommended defaults. The managing session
checked the list. All defaults apply (plan, "Answers"), with these changes in the build:

| Id | Answer |
|---|---|
| OP1 | Own case table, made in code. Measure: SC-001 (the kernel on the Python node values gives the Python mesh) passes for all 16 cases at 1e-6 L. `ex_advanced_1` needed float64 reference vertices (T023). |
| OP2 | The SC-013 measure is the trilinear zero set of the node values in the cell. Measure: SC-013 passes for 4 cases (`an_fault_throw`, `an_fault_tip`, `ex_basic_6_unconformities_and_faults`, `an_erosional_unconformity`): 0 crossing triangles, kept side >= -1e-6 L, clip vertices within 1e-6 L of the zero set, tip edges on the box faces. |
| OP3 | Splay surface clipped to the side of each main fault that holds the splay centre. |
| OP4 | Colours: numbers to 8-bit, `#rrggbb[aa]` text, else grey. |
| OP5 | Second reader: the Python `vtk` package. The test RAN (3 passed, `vtk` 9.6.2). |
| OP6 | `surfaces.npz` for each of the 16 cases. Changed in the build: vertices are float64 (T023). |
| OP7 | Normals as skimage `descent`. |
| OP8 | CHANGED in the build: the Python order is the oldest group first, the lowest unit first, then the faults in recipe order (T022). The first reading was wrong. |
| OP9 | `Model::set_threads`. |
| OP10 | Stale features: the stale features that the request evaluates and their needs. |
| OP11 | `packages/loop_io_core`, crate `loop-io-core`, standard library only. |

Other decisions of the managing session in the build (plan, "Answers"): SC-002 matches by
(feature, value) and checks the order inside one feature; SC-004 uses the id rule of
spec 020 and counts only the compared cells farther than 1e-3 L from a surface; a surface
is not excluded by the cut or the fault that it defines; `ex_advanced_1` has fixed limits
for 8 surfaces (spec 020 field difference).

## Requirement coverage

| FR / SC | Test (all pass) |
|---|---|
| FR-001 | `surfaces_clip`: `clip_surfaces_evaluates_each_corner_one_time`, `clip_surfaces_equals_one_clip_for_each_iso`; `surfaces_model`: `us3_three_values_give_three_surfaces` |
| FR-002 | `us3_caller_nodes_change_the_surface_grid`, `surface_grid_fills_the_box` |
| FR-003 | `plane_has_exact_height_normals_and_orientation`, `us1_flat_layers_give_one_base_surface_for_each_unit` |
| FR-004 | `us1_*` tests (base, tops, unit list, Python order) |
| FR-005 | `us2_*` tests (names, recipe order, support edge, cut by an unconformity) |
| FR-006 | `surfaces_clip` (12 tests, with the 2 tests of the end review blocker), `isosurface_of_a_faulted_feature_has_no_triangle_where_it_has_no_value`, `us1_a_base_surface_is_not_cut_by_the_region_that_it_defines`, `sc013_*` (4) |
| FR-007 | `us3_mean_and_count_choose_the_values_as_python`, `choose_values_follows_python` |
| FR-008 | `us4_the_block_model_has_the_grid_the_unit_ids_and_the_value_map`, `us4_caller_cells_give_the_cells_of_the_caller` |
| FR-009 | `us4_features_and_the_displacement_are_cell_arrays` |
| FR-010 | `vtk_write` round-trip tests, the value map of `us4` |
| FR-011 | `us1_and_sc010_no_request_solves_again` |
| FR-012 | `edge_a_blocked_feature_*`, `edge_a_blocked_group_*` |
| FR-013 | `us6_a_pending_edit_gives_the_last_good_surfaces_and_names_the_stale_feature` |
| FR-014 | `sc005_*` (3, `parallel`), `clip_is_equal_for_one_and_four_threads` |
| FR-015 | `us3_a_value_out_of_range_is_skipped_and_named` |
| FR-016 | `sc012_an_erosional_unconformity_writes_files_with_library_calls` |
| FR-017 | `golden_surfaces` `sc001::*`, `sc002::*` (16 cases each) |
| FR-018 | `the_package_has_no_dependency` (`loop_io_core`) |
| FR-019 | `the_warning_names_*` (4), `sc009_*` |
| SC-001 | `sc001::*` (16) |
| SC-002 | `sc002::*` (16) |
| SC-003 | `sc003_an_flat_layers`, `sc003_an_fault_throw` |
| SC-004 | `sc004::*` (16) |
| SC-005 | `sc005_an_fault_throw`, `sc005_ex_basic_6_unconformities_and_faults`, `sc005_an_erosional_unconformity` |
| SC-006 to SC-008 | `surface_timing.rs` (`#[ignore]`), run 3 above: all pass |
| SC-009 | `sc009_*` (3) and `tests/native/test_vtk_export.py` (ran, 3 passed) |
| SC-010 | `us1_and_sc010_no_request_solves_again` |
| SC-011 | 10 `edge_*` tests, 1 for each edge case |
| SC-012 | `sc012_an_erosional_unconformity_writes_files_with_library_calls` |
| SC-013 | `sc013_*` (4) |
| SC-014 | `the_package_has_no_dependency` |

## Golden exceptions and gaps

- `NOTHING_FAR_FROM_A_CUT` (SC-001, SC-002 measure 0 vertices; the test fails if a listed
  case measures a vertex):
  - `ex_basic_5_using_stratigraphic_column` (SC-001): its only surface `unit1`
    (strati2 = 0) is within 2 cells (352.4) of the strati2 cut at 1.0 at all 704 vertices.
  - `ex_basic_7_fault_parameters_c` (SC-001, SC-002): grid 37 x 37 x 8; each vertex is
    within 2 cells of a cut that its surface does not define (strati, strati2, nconf at 0).
- `ex_basic_4_multiple_groups`: Python has no surface and all ids -1 (SC-001, SC-002 and
  SC-004 have nothing to compare).
- `ADVANCED_1_SPEC_020`: fixed limits for 8 surfaces of `ex_advanced_1` (max distance 35
  to 87, at most 2 to 16 vertices over 1e-3 L), and at most 72 far cells that differ in
  SC-004 (99.956 % of the far compared cells agree). SC-001 on the Python node values
  passes for these surfaces, so the cause is the field of spec 020, not the mesh code.
  `Bunjinah_Formation` (supergroup_0, 0) was measured first after T025 and is in this
  list by the decision of the managing session.
- SC-004 all compared cells (information only): `ex_basic_6` and `ex_basic_7_a` to `_c`
  97.31 %; `ex_advanced_1` 98.63 %. The 99.5 % rule counts the cells farther than 1e-3 L
  from a surface (100 % for these cases, 99.956 % for `ex_advanced_1`).

## Possible spec 020 defects (found by this spec; not fixed here)

The table "Changed references" of `specs/020-geological-history/verification.md` does not
explain these differences between the engine history and the Python column:

1. `an_erosional_unconformity`: the engine group `upper` has only `upper_1`, with its base
   at the erode value 300. Python has `upper` surfaces at 0 (319 vertices) and 100
   (784 vertices). SC-002 does not compare them (`CHANGED_BY_SPEC_020`).
2. `ex_basic_5_using_stratigraphic_column`: the engine `strati2` boundaries are [1, 9].
   Python has the `unit1` surface at `strati2 = 0` (704 vertices, z = -9166). SC-002 does
   not compare it (`CHANGED_BY_SPEC_020`).
3. `ex_basic_6_unconformities_and_faults` and `ex_basic_7_fault_parameters_a` to `_d`: the
   engine history has `strati` older than `strati2`. The Python column lists `strati2`
   first. The surfaces agree (SC-002 checks the order only inside one feature).
4. `ex_advanced_1_map_with_faults`: the field of `supergroup_0` differs from Python by up
   to 87 units at 8 surfaces (known spec 020 difference, `gold_uncut_advanced_1`).

## Engine defects found and fixed in the build

- T022: the stratigraphic and fault surfaces were not in Python order.
- T025: a surface at the value of its feature's own unconformity region had holes (NaN
  node values at the region boundary).
- T026, T029, T030: the surfaces of `ex_advanced_1` took 81 s (the clip repeated the
  crossed cells and the corner values for each isovalue; the own cut evaluated the grid
  2 more times). Now 5.25 s, with the same meshes bit for bit.
- T032 (end review blocker): the clip made triangles in a fault-crossed cell where the
  feature has no value (`ex_basic_6`, `isosurfaces("strati4", 20)`: 60 triangles, all with
  no value). The reviewer checked the fix with a probe of 4 features on 2 cases at values
  -100 to 600: no strip of triangles remains, and no surface area is lost.

## Reviews

- Wave reviews (sonnet): waves 2-6, 7-8, 9-10 and 11-12 passed. Findings fixed: T021,
  T024, the 3 minors of waves 11-12; open minors are below.
- End review (opus, range `723ef283..6bdd0ce5`): 1 blocker (fixed in T032, rechecked by
  the reviewer: fixed), 4 minor (3 fixed in T033).
- Open minor findings:
  - `xml_write` writes `inf` as text for an infinite value (VTK reads it).
  - The writer always gives 1 warning (the object name is not written): intended.
  - The plane fallback of the splay region has no test.
  - `own_cut_flags` checks the field identity with 9 sample nodes. The region holds a
    clone of the source field, so no identity test is possible. The values are equal by
    construction (same source, same fault order).
  - `emit` tests `NoValues` on the values with the own cut applied (an edge case with no
    known example).
  - No golden case has 2 surfaces with the same file name, so the suffix rule of the
    export example has no end-to-end test.

## Not run

- `cargo test --release --test update_mesh_fault` (about 2 h; not in the base either).
- `pytest` in full and `pytest -m golden_slow`: no Python production code changed.
- Doc tests.
