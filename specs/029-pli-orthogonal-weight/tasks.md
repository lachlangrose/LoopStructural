# Tasks: One measure weight for the PLI and P2 mesh terms

**Input**: `specs/029-pli-orthogonal-weight/` (`spec.md`, `plan.md`)
**Prerequisites**: `plan.md` (required), `spec.md`, specs 013 to 023 built (branch `feat/023-native-abutting-fault`, commit `ee3e89f5`)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Orchestrator notes

- Run this file with the spec-orchestrator skill. It has the rules for the
  worktree, the sub agents, the checks and the commits.
- Waves: 14. Tiers: [S] = simple model, [M] = standard model.
- Do not start a task with "Blocked by".
- Build branch: `feat/029-pli-orthogonal-weight`, made from spec 023 commit
  `ee3e89f5`.
- Build commands: use `.dev-tools/project.json`. In the package folder:
  `cargo check --all-targets`, `cargo test --release`, `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`. Run one cargo command at a time.
  From the repository root: `python3 packages/loop_common_core/tools/check_layers.py`,
  `pytest`, `ruff check LoopStructural packages`, `black --check <files>`.
- Python: use the `.venv` of this worktree (T001 makes it with
  `uv sync --extra native --extra tests --extra dev --extra export --extra inequalities`).
  If `uv.lock` changes, undo it with `git checkout uv.lock`. After a change in a Rust
  crate that a binding uses, build the binding again from this worktree (for example
  `uv run maturin develop --release -m packages/loop_interpolation_core_py/Cargo.toml`
  and the same for `packages/loop_model_core_py` or the package that T001 names) before
  `pytest`.
- Known failures exist on the base. The rule is "no new failure". T001 records the
  base. This spec must make the PLI `[!]` tests of specs 021, 022 and 023 pass.
- Python parity: expected values come from Python runs, not from hand work. Before a
  task makes a golden or reference file again, the file is in the "Changed
  references" list of `verification.md` with the old and the new values (T009).
- Tolerance rule: do not change a tolerance, except the SC-003 tolerance of
  `check_frame` for PLI and P2 (T014), with the value and the reason recorded.
- Do not use AMG. With `--features parallel`, CG results differ by about 1e-9 between
  thread counts: do not assert bit-equality of solved values across thread counts.
- A task that finds a "Not verified" item of the plan to be false stops and reports.
- Hot files: `packages/loop_interpolation_core/src/mesh_method/method.rs` (T004, T005,
  T006, T014) and `packages/loop_model_core/tests/update_mesh_fault.rs` (T004, T013,
  T014) are chains. `fixtures/make_mesh_fixtures.py` changes in T006 only; T011 runs it.
- Timing: T017 runs alone in wave 13. Start it only when no other build or test runs
  on the machine.

## Phase 1: Setup

- [x] T001 [Setup] [M] Make the environment and record the test results of the base before the first change.
  - Files: `specs/029-pli-orthogonal-weight/baseline.md`
  - Needs: none
  - Wave: 1
  - Done when: `baseline.md` has the commit hash, the cargo test counts of `packages/loop_interpolation_core` and `packages/loop_model_core` (also with `--features parallel`), the ruff error count, the layer check result, and the names of the failed tests of `pytest` and `pytest -m golden_slow`.
  - Context: Make `.venv` in this worktree (see the orchestrator notes); do not reuse the `.venv` of another worktree. Undo a `uv.lock` change. Build the bindings from this worktree.
    Run in `packages/loop_interpolation_core` and `packages/loop_model_core`: `cargo test --release --no-fail-fast`, then with `--features parallel`. From the root: layer check, `ruff check LoopStructural packages`, `pytest`, `pytest -m golden_slow`.
    Expected known failures (compare with `specs/023-native-abutting-fault/verification.md` and `baseline.md`): the 14 `[!]` tests of `tests/update_mesh_fault.rs` (spec 021 T016), `update_faulted_fault` `s4_crossing_faults_of_pli_give_the_foliation_of_the_grid_method`, `update_abutting_fault` `s4_the_abut_works_with_a_pli_fault_a`, `update_fault` `gold_uncut_advanced_1_gives_the_reference_unit_ids` (OP8), about 29 `pytest` failures, 8 `golden_slow` failures. Record each name and the numbers of each PLI `[!]` test (jump, residual or error text).
    Record the output of `git grep -n -w scaled_stop` and `git grep -n "Observation::Tangent"`. Record how the bindings were built. Change no code.

## Phase 2: Stage S2, Python measure factor (US2)

- [x] T002 [P] [US2] [M] Test: the Python measure factors and the row weights of P1 and P2 (FR-001, FR-002, FR-009).
  - Files: `packages/loop_interpolation/tests/test_measure_weight.py`
  - Needs: T001
  - Wave: 2
  - Done when: `pytest packages/loop_interpolation/tests/test_measure_weight.py` FAILS before T003 (`_measure` is missing), then passes after T003 and T008 (the `_add_extra_rows` tests pass after T008).
  - Context: Functions of the new module `loop_interpolation._measure` (plan D1): `reference_volume(support) -> float`, `element_volume_factors(support, elements=None) -> np.ndarray`, `face_area_factors(support) -> np.ndarray`. Reference volume = volume of the axis-aligned box of `support.nodes` / element count. Reference area = reference volume ** (2/3). Measure <= 0 or not finite: `ValueError` with "element {i}" or "face {k}".
    Tests (no solve; read the row blocks after `setup_interpolator`, as the present tests of the package do): split grid: mean of `element_volume_factors` is 1. Graded unstructured mesh (Delaunay of non-uniform points): P1 edge jump weights `w * area / reference_area`; with `use_regularisation_weight_scale`, `edge_scale * w * area factor`; P1 orthogonal rows with `element_weighted=True` give `w * volume factor` of the element of each point, with the default `False` give `w`. P2: `gradsteepness_i` weights `w * volume factor`; with `wtfunc`, `wtfunc * volume factor`; `shared element jump cp{i}` weights `w * weight[:, i] * area factor`; orthogonal with `element_weighted=True`: `w * volume factor`.
    `test_p1_tangent_data_rows_have_the_weight_w` (and P2): tangent block weight = `tpw * data weight`, no element size. Value, norm, gradient, interface and inequality rows: `w`, no factor. FDI accepts `element_weighted` and gives the same rows for both values. A fault frame on P1 (builder `install_gradient_constraint`) has orthogonal weights `w * volume factor`.
    `_add_extra_rows` (`_native.py`): a mock problem records the kinds: `"orthogonal"` for `element_weighted=True`, `"tangent"` for `False` and for an old 3-tuple. Element of volume 0 and face of area 0: `ValueError` that names them.
    Rules: numpy docstrings, type hints, py39, `black` line length 100.

- [x] T003 [US2] [M] Add `_measure.py` and the measure factor in the Python P1 and P2 rows (plan D1, D2).
  - Files: `packages/loop_interpolation/src/loop_interpolation/_measure.py`, `packages/loop_interpolation/src/loop_interpolation/_p1interpolator.py`, `packages/loop_interpolation/src/loop_interpolation/_p2interpolator.py`, `packages/loop_interpolation/src/loop_interpolation/_discrete_interpolator.py`, `packages/loop_interpolation/src/loop_interpolation/_finite_difference_interpolator.py`, `LoopStructural/modelling/features/builders/_geological_feature_builder.py`, `packages/loop_interpolation/tests/test_native_orthogonal_and_limits.py`, `tests/unit/interpolator/test_2d_p1_p2_support.py`, `tests/unit/validation/test_fold_frame_coordinate1.py`
  - Needs: T002
  - Wave: 3
  - Done when: `pytest packages/loop_interpolation/tests/test_measure_weight.py -k "not extra_rows"` passes; `ruff check LoopStructural packages` has no new error; `black --check` passes on the changed files.
  - Context: `_measure.py` as plan D1 (`from __future__ import annotations`; `np.asarray(support.element_size, dtype=float)`, a scalar is used for each element; dimension `d = support.dimension`, face reference = reference volume ** ((d - 1) / d), OP8). If the P2 support has no `shared_element_size`, compute it from `nodes` and `shared_elements` (check `LoopStructural/common/supports/_3d_p2_tetra.py` first).
    Keyword `element_weighted: bool = False` as the last parameter of `add_gradient_orthogonal_constraints` in `_discrete_interpolator.py` (abstract, about line 469), `_finite_difference_interpolator.py` (about 500; ignored, docstring says so), `_p1interpolator.py` (about 249), `_p2interpolator.py` (about 120). `_record_native_orthogonal(..., element_weighted=False)` stores the 4-tuple `(points, vectors, weight, element_weighted)`.
    P1: `minimise_edge_jumps` weight `w * face_area_factors(support)`, times `edge_scale` with the scale; orthogonal `size = element_volume_factors(support, elements[inside]) if element_weighted else 1.0`; remove the comment lines about the face size (about 135-137). P2: orthogonal `wt *= element_volume_factors(...)` if `element_weighted`; `minimise_grad_steepness`: `w * factors`, `wtfunc(...) * factors` (no `element_size`); `minimise_edge_jumps`: `w * weight[:, i] * area`, `wtfunc(tri_cp) * area`.
    Builder line about 406 (`install_gradient_constraint`): pass `element_weighted=True`. `add_tangent_constraints` and the FD fold interpolator: no change. The 3 test files change only if they fail; list each change in the task result.
    Commit type `feat(loop_interpolation)` with the body "PLI and P2 results change: element and face terms have the weight w * measure / reference measure" (OP9). Rules: numpy docstrings, type hints, py39.

## Phase 3: Stage S3, Rust measure factor (US2)

- [x] T004 [P] [Found] [M] Add the field `element_weighted` to `Observation::Tangent` and the binding kind `"orthogonal"` (plan D4), with no change of the weights.
  - Files: `packages/loop_common_core/src/observation.rs`, `packages/loop_common_core/tests/observation.rs`, `packages/loop_interpolation_core_py/src/interpolator.rs`, `packages/loop_interpolation_core/src/fdi_method.rs`, `packages/loop_interpolation_core/src/mesh_method/method.rs`, `packages/loop_interpolation_core/src/mesh_method/points.rs`, `packages/loop_interpolation_core/tests/common/mesh_fixture.rs`, `packages/loop_interpolation_core/tests/mesh_constraints.rs`, `packages/loop_model_core/src/model/build.rs`, `packages/loop_model_core/tests/update_mesh_fault.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo check --all-targets` passes in `packages/loop_common_core`, `packages/loop_interpolation_core`, `packages/loop_interpolation_core_py` and `packages/loop_model_core`; `cargo test --release` passes in `packages/loop_common_core`; the binding unit test for the kinds passes.
  - Context: New last field of `Tangent { points, vectors, weights, element_weighted: bool }` with the `///` doc of plan D4. Set it at each place that makes the variant: `build.rs` about 411 (tangent data, grid) `false`, about 831 (frame orthogonal, mesh) `true`, about 1061 (tangent data, `k = 2`) `false`, about 1142 (frame orthogonal, grid) `true`; tests: `false` for data, `true` for frame rows. Patterns that read the variant: add `..` (`fdi_method.rs` about 454, `mesh_method/method.rs` about 121). `points.rs`: only its unit test literal changes in this task; the row weight stays as today.
    Binding `interpolator.rs` about 175: `"tangent"` gives `false`; new kind `"orthogonal"` (same fields) gives `true`. Add it to the list of kinds of the error text if there is one. Add a unit test that maps both kinds.
    Use the `git grep -n "Observation::Tangent"` list of `baseline.md`; set the field in each literal it finds. Results do not change in this task. Rules: `///` docs; clippy, fmt. Commit scopes `loop_common_core`, `loop_interpolation_core`, `loop_model_core`.

- [x] T005 [US2] [M] Add the reference volume and the volume and area factors to `MeshView` (plan D3, FR-009).
  - Files: `packages/loop_interpolation_core/src/mesh_method/view.rs`, `packages/loop_interpolation_core/src/mesh_method/method.rs`
  - Needs: T004
  - Wave: 3
  - Done when: `cargo test --release --lib mesh_method::view` in `packages/loop_interpolation_core` has the new tests and passes; `cargo check --all-targets` passes.
  - Context: Fields `reference_volume: f64`, `volume_factors: Vec<f64>`, `area_factors: Vec<f64>`; methods `reference_volume()`, `reference_area()` (= reference volume ^ (2/3)), `volume_factor(e)`, `area_factor(k)` (k = index of the face in `faces()`); private `fn triangle_area(x: [[f64; 3]; 3]) -> f64` and `fn area_factors(faces: &Faces, nodes: &[[f64; 3]], reference_area: f64) -> Result<Vec<f64>, String>` (plan D3).
    Reference volume: volume of the axis-aligned box of all mesh nodes in the local frame (min and max of each axis, edge nodes included) / element count (OP1). Volumes: `mesh.volume(e).abs()`. Faces: the 3 corner nodes of each face of `faces()` (the P1 corners also for P2). `new` stays infallible (`expect("a face of a valid mesh has an area")`).
    `set_overrides` returns `Result<(), String>`; with caller faces it computes `area_factors` from them; area <= 0 or not finite: `"faces: face {k} (elements {a} and {b}) has an area of {area}"`. `MeshMethod::with_overrides` maps the text with `invalid("support", &reason)`.
    Unit tests: 2 tetrahedra of known volume (reference volume, volume factors, area factors); a split grid has a mean volume factor of 1; caller faces with an area of 0 give the error that names the face. Rules: `///` docs; clippy, fmt.

- [x] T006 [US2] [M] Test: the Rust row weights agree with Python for each row kind (SC-005, FR-003, plan D5).
  - Files: `packages/loop_interpolation_core/src/mesh_method/method.rs`, `packages/loop_interpolation_core/fixtures/make_mesh_fixtures.py`, `packages/loop_interpolation_core/fixtures/mesh/row_weights_box_delaunay_p1.json`, `packages/loop_interpolation_core/fixtures/mesh/row_weights_box_delaunay_p2.json`, `packages/loop_interpolation_core/tests/mesh_measure_weights.rs`
  - Needs: T005, T003
  - Wave: 4
  - Done when: `cargo test --release --test mesh_measure_weights` in `packages/loop_interpolation_core` FAILS before T007 (Rust rows have no factor), then passes after T007.
  - Context: `MeshMethod::row_weights(&self) -> Result<Vec<(String, Vec<f64>)>, CoreError>`, `#[doc(hidden)] pub`: calls `assemble`, returns `(block.name, block.weights)` of each block in assembly order.
    `make_mesh_fixtures.py`: `build_row_weights(name: str) -> dict` for `box_delaunay`, order 1 and 2: a Python interpolator with the value, gradient, normal and tangent data of `_observations` (tangent with `add_tangent_constraints`), regularisation, and one orthogonal entry at the element barycentres, weight 2.0, `element_weighted=True`. No solve. Write `{"nodes", "elements", "faces": [[a, b], ...] (shared_element_relationships), "blocks": {name: {"keys": [[i, j], ...], "weights": [...]}}, "observations", "settings"}`. Keys: face row = the 2 elements sorted; element row (orthogonal, steepness) = `[e, e]`; point data row = `[i, i]`. Do not regenerate the other 8 fixture files in this task.
    Rust test: make the method from the same arrays and data (orthogonal = `Observation::Tangent { element_weighted: true, .. }`, tangent data `false`), call `row_weights`, map rows to keys (face rows: `TetraSupport::faces().pairs` sorted; element rows: the element of each point from `locate`, or the inner elements in order), compare `|a - b| <= 1e-12 * |b|` by block name and key. Each point data kind has the data weight with no factor. Also `p1_tangent_data_rows_have_the_weight_w_in_both_engines`.
    If a block name differs between the engines, map the names in the test and list the map in the task result.

- [x] T007 [US2] [M] Put the measure factor on the Rust mesh rows (plan D4).
  - Files: `packages/loop_interpolation_core/src/mesh_method/regularise.rs`, `packages/loop_interpolation_core/src/mesh_method/points.rs`, `packages/loop_interpolation_core/src/mesh_method/support.rs`
  - Needs: T006
  - Wave: 5
  - Done when: `cargo test --release --test mesh_measure_weights` and `cargo test --release --lib` pass in `packages/loop_interpolation_core`; `cargo clippy --all-targets -- -D warnings` passes. The parity tests with the old fixtures can fail until T010 and T011; list them in the task result.
  - Context: `regularise.rs`: `edge_jumps_p1` row weight `w * v.area_factor(k)`; `edge_jumps_p2` `w * fs.weight_at(p) * v.area_factor(k)`; `steepness` `w * v.volume_factor(e)`. Signatures do not change.
    `points.rs`, `Observation::Tangent`: P1 keeps the unit vector. Weight `weights[i] * v.volume_factor(e)` if `element_weighted`, else `weights[i]`, for P1 and P2. Remove the private function `volume`. Other observation kinds do not change (FR-002).
    `support.rs`: `gradient_rows` gets `measure: bool` after `weight`; row weight `weight * factor * if measure { v.volume_factor(e) } else { 1.0 }`; `GradientOrthogonal` passes `true`, `GradientNorm` `false`.
    Update the unit tests of the 3 files: present weight asserts get the factor; a tangent row with `element_weighted: false` has `w` (P1 and P2); with `true`, `w * volume factor`. Rules: `///` docs; clippy, fmt. Commit scope `loop_interpolation_core`; the body says that PLI and P2 results change and that P1 tangent data rows lose the element volume.

- [x] T008 [US2] [M] Send the frame rows of the Python native path with the kind `"orthogonal"` (plan D2).
  - Files: `packages/loop_interpolation/src/loop_interpolation/_native.py`
  - Needs: T004, T003
  - Wave: 4
  - Done when: after the binding of `packages/loop_interpolation_core_py` is built again from this worktree, `pytest packages/loop_interpolation/tests/test_measure_weight.py` passes; `ruff check LoopStructural packages` has no new error.
  - Context: `_add_extra_rows` (about lines 744-760) reads the tuples of `self._native_orthogonal[name]`. A 4-tuple `(points, vectors, weight, element_weighted)`: kind `"orthogonal"` if `element_weighted`, else `"tangent"`. A 3-tuple (old setup): `"tangent"`. Use a length check. The binding kind `"orthogonal"` exists after T004.
    Rules: numpy docstrings, type hints, py39, `black`.

## Phase 4: Stage S4, references (US3)

- [x] T009 [US3] [M] List each changed reference with its old and new value (FR-007, FR-008, plan D6 step 1, OP5).
  - Files: `specs/029-pli-orthogonal-weight/verification.md`
  - Needs: T007, T008
  - Wave: 6
  - Done when: `verification.md` has the section "Changed references": for each file or case, the old and the new value (or the failed test with its numbers), and the mark "tangent data change" where it applies.
  - Context: Build the bindings again first. Run with the new rule and write no reference file: `pytest tests/native/test_mesh_fixtures.py tests/native/test_mesh_fault_fixtures.py`, `pytest packages/loop_interpolation/tests` (golden cases of `golden/golden_files/`, `test_gradient_and_weight_columns.py`, `test_native_interpolator.py`), `pytest -m golden_slow`, the model golden cases `tests/model_golden/cases/{ex_fold_1_folded_foliation, ex_fold_1_foliation, ex_fold_3_p2_fold}`, and in `packages/loop_interpolation_core`: `cargo test --release --test mesh_pli_parity --test mesh_p2_parity --test mesh_fold --test mesh_overrides --test mesh_constraints`; in `packages/loop_model_core`: `cargo test --release --test golden_pli`.
    To get new values, run each generator into the scratch folder, not over the present file. Candidates (OP5): the 8 `fixtures/mesh/*.json`, the 8 `tests/data/mesh_faults/*.npz` (the `.json` instruction files must not change), the PLI and P2 golden files, `golden_pli.rs` data, the 3 model golden cases, and each case with P1 tangent data.
    Mark each file of a spec other than 015, 017, 021, 022 or 023 in a separate list "Other specs" (the orchestrator tells the managing session). Change no code and no reference.

- [x] T010 [P] [US3] [M] Add the convergence check to the mesh fault fixture script and make the 8 `.npz` references again (FR-007, SC-002, OP7).
  - Files: `tests/native/make_mesh_fault_fixtures.py`, `tests/native/test_mesh_fault_fixtures.py`, `packages/loop_model_core/tests/data/mesh_faults/`
  - Needs: T009
  - Wave: 7
  - Done when: `python tests/native/make_mesh_fault_fixtures.py --force` (all 4 cases, PLI and P2) ends with no error, `git diff --stat packages/loop_model_core/tests/data/mesh_faults/` shows no `.json` change, and `pytest tests/native/test_mesh_fault_fixtures.py` passes.
  - Context: Read `packages/loop_interpolation/src/loop_interpolation/_solver_strategy.py` lines 64-75 and 306-313 first. Wrap its solve function in the script and record `converged` and `iterations` for each coordinate. Raise an error if a coordinate does not converge or uses more than `10 * nodes` iterations: a reference that does not converge is an error, not a reference (FR-007). Write `iterations::<fault>::<c>` and `nodes::<fault>` into each `.npz`.
    The test checks each `iterations::<fault>::<c> <= 10 * nodes::<fault>`.
    Only the files of the T009 list change. If a solve does not converge, stop and report the iterations and the residual of each coordinate.

- [x] T011 [P] [US3] [M] Make the 8 mesh fixtures again (FR-007, FR-008, plan D6 step 3).
  - Files: `packages/loop_interpolation_core/fixtures/mesh/box_delaunay_p1.json`, `packages/loop_interpolation_core/fixtures/mesh/box_delaunay_p2.json`, `packages/loop_interpolation_core/fixtures/mesh/box_split_long_p1.json`, `packages/loop_interpolation_core/fixtures/mesh/box_split_long_p2.json`, `packages/loop_interpolation_core/fixtures/mesh/cube_split_p1.json`, `packages/loop_interpolation_core/fixtures/mesh/cube_split_p2.json`, `packages/loop_interpolation_core/fixtures/mesh/fold_an_fold_p1.json`, `packages/loop_interpolation_core/fixtures/mesh/fold_an_fold_p2.json`
  - Needs: T009
  - Wave: 7
  - Done when: `pytest tests/native/test_mesh_fixtures.py` passes, and in `packages/loop_interpolation_core` `cargo test --release --test mesh_pli_parity --test mesh_p2_parity --test mesh_fold --test mesh_overrides --test mesh_constraints` passes.
  - Context: Run `packages/loop_interpolation_core/fixtures/make_mesh_fixtures.py` (it has `build_row_weights` from T006; the 2 `row_weights_*.json` files must not change). Only the files of the T009 list change. Do not change a tolerance. If a parity test fails, report the numbers (max difference, tolerance, case) and stop.

- [x] T012 [P] [US3] [M] Make the other changed goldens again (FR-008, plan D6 step 4).
  - Files: `packages/loop_interpolation/tests/golden/golden_files/`, `packages/loop_interpolation/tests/golden/test_golden.py`, `packages/loop_model_core/tests/golden_pli.rs`, `tests/model_golden/cases/ex_fold_1_folded_foliation/`, `tests/model_golden/cases/ex_fold_1_foliation/`, `tests/model_golden/cases/ex_fold_3_p2_fold/`, `packages/loop_interpolation/tests/test_gradient_and_weight_columns.py`, `packages/loop_interpolation/tests/test_native_interpolator.py`
  - Needs: T009
  - Wave: 7
  - Done when: the tests of the T009 list in these files pass (`pytest packages/loop_interpolation/tests`, `pytest -m golden_slow` with no new failure against `baseline.md`, `cargo test --release --test golden_pli` in `packages/loop_model_core`).
  - Context: Use the generator of each golden (see the `README.md` of `packages/loop_interpolation/tests/golden/` and the script named in each model golden case). Change only the files of the T009 list; leave a file of this list with no change if T009 does not list it. Expected values come from Python runs, not from hand work. Do not change a tolerance. A golden outside this list (or a file of the "Other specs" list): stop and report.
    Answers (plan "Answers", build answers): regenerate the 18 changed PLI and P2 pairs of `golden_files/` and record old and new differences in `verification.md`. Do NOT regenerate `ex_fold_1_foliation` or `ex_fold_1_folded_foliation` (diagnosis first). In `test_golden.py`, `test_p2_normal_weight_has_effect`: lower the limit from 1e-4 to 5e-5 with a one-line reason (npw effect 7.98e-5 with the spec 029 measure weight; the test checks only that npw has an effect). Do not change the npw contrast.

- [x] T019 [US2] [M] Make the reference area the mean face area in Python and Rust (FR-001 as changed on 2026-12-16, plan "Answers": fold decision B).
  - Files: `packages/loop_interpolation/src/loop_interpolation/_measure.py`, `packages/loop_interpolation/tests/test_measure_weight.py`, `packages/loop_interpolation_core/src/mesh_method/view.rs`, `packages/loop_interpolation_core/fixtures/mesh/row_weights_box_delaunay_p1.json`, `packages/loop_interpolation_core/fixtures/mesh/row_weights_box_delaunay_p2.json`
  - Needs: T010, T011, T012
  - Wave: 8
  - Done when: `pytest packages/loop_interpolation/tests/test_measure_weight.py` passes; in `packages/loop_interpolation_core` `cargo test --release --lib mesh_method::view` and `cargo test --release --test mesh_measure_weights` pass; clippy and fmt pass.
  - Context: Reference area = mean of the face areas over the same faces whose factors are computed, so the mean area factor is exactly 1. Python `face_area_factors(support)`: `area / area.mean()` (after the check of each measure); 2D the same (edge lengths). Rust `MeshView`: `area_factors` divides by the mean area of `faces()` (or of the caller faces of `set_overrides`); `reference_area()` returns that mean. The reference volume does not change. Change nothing else.
    Tests: the mean area factor is 1.0 within 1e-12 on the box Delaunay mesh and on a split grid (Python and Rust); update the present expected values that use refvol^(2/3). Regenerate the 2 `row_weights_*.json` files with `make_mesh_fixtures.py row_weights_box_delaunay_p1 row_weights_box_delaunay_p2` (rebuild nothing else). Rules: numpy docstrings, `///` docs; format only your files.

- [x] T020 [US3] [M] Make the references of T009 to T012 again with the mean face area, and check `ex_fold_1_foliation` (FR-007, FR-008).
  - Files: `packages/loop_interpolation_core/fixtures/mesh/box_delaunay_p1.json`, `packages/loop_interpolation_core/fixtures/mesh/box_delaunay_p2.json`, `packages/loop_interpolation_core/fixtures/mesh/box_split_long_p1.json`, `packages/loop_interpolation_core/fixtures/mesh/box_split_long_p2.json`, `packages/loop_interpolation_core/fixtures/mesh/cube_split_p1.json`, `packages/loop_interpolation_core/fixtures/mesh/cube_split_p2.json`, `packages/loop_interpolation_core/fixtures/mesh/fold_an_fold_p1.json`, `packages/loop_interpolation_core/fixtures/mesh/fold_an_fold_p2.json`, `packages/loop_model_core/tests/data/mesh_faults/`, `packages/loop_interpolation/tests/golden/golden_files/`, `packages/loop_interpolation/tests/golden/test_golden.py`, `specs/029-pli-orthogonal-weight/verification.md`, `tests/model_golden/cases/ex_fold_1_foliation/`, `tests/model_golden/cases/ex_fold_1_folded_foliation/`
  - Needs: T019
  - Wave: 9
  - Done when: `pytest tests/native/test_mesh_fixtures.py tests/native/test_mesh_fault_fixtures.py packages/loop_interpolation/tests` passes; in `packages/loop_interpolation_core` `cargo test --release --test mesh_pli_parity --test mesh_p2_parity --test mesh_fold --test mesh_overrides --test mesh_constraints --test mesh_measure_weights` passes; the golden_slow cases `ex_fold_1_foliation` and `ex_fold_1_folded_foliation` pass with their regenerated files; `verification.md` "Changed references" has the new values.
  - Context: Use the same generators and commands as T010 (`tests/native/make_mesh_fault_fixtures.py --force`, convergence check in at most 10 * nodes), T011 (`make_mesh_fixtures.py` with the 8 names) and T012 (`--update-golden` for the PLI, P2, DFI and P2Fold pairs only). Rebuild the bindings first. Do not regenerate `tests/model_golden/cases/`.
    Acceptance (changed by fold decision C, 2026-12-16): regenerate only the 2 cases `ex_fold_1_foliation` and `ex_fold_1_folded_foliation` with `python -m tests.model_golden.regenerate --case ex_fold_1_foliation ex_fold_1_folded_foliation --write --reason "<text>"`. Before, record the old and new orientation_misfit and surface distances of each. After, both cases pass. Do not regenerate any other case in `tests/model_golden/cases/`.
    `test_p2_normal_weight_has_effect`: keep the limit 5e-5 only if the npw effect is still below 1e-4; else restore 1e-4 and remove the comment.
    In `verification.md`, replace the T009 and T012 values with the new values (keep the old column = values before spec 029). Do not change a tolerance.

## Phase 5: Stage S5, faults with the default stop rule (US1, US3)

- [x] T013 [US1] [M] Test: the iteration limit of each frame job and coordinate 1 of the tilted PLI fault (SC-002, SC-004, US1 scenario 3).
  - Files: `packages/loop_model_core/tests/update_mesh_fault.rs`
  - Needs: T020
  - Wave: 10
  - Done when: `cargo test --release --test update_mesh_fault` in `packages/loop_model_core` compiles; the new asserts are in the test file; the result of each test before T014 is in the task result.
  - Context: `check_frame` (about line 342): also assert that each of the 3 jobs of the fault reports `iterations <= 10 * n_nodes` (from the job report of the update; check first that `model/build.rs` about line 268 gives `iterations` to the report, else stop and report). Keep the tolerance `1e-3 * (max - min)` of the finite reference values.
    `s5_the_order_of_an_fdi_fault_and_a_pli_fault_is_the_order_of_the_list`: assert that coordinate 1 of fault "b" has a range of more than `1e-3 * side` at the probe points (`evaluate_fault_frame`).
    Do not change other tests.

- [x] T014 [US1] [M] Remove `scaled_stop` and run the fault checks of specs 021 to 023 (FR-010, SC-001 to SC-004, plan D7, OP6).
  - Files: `packages/loop_model_core/src/model/build.rs`, `packages/loop_interpolation_core/src/mesh_method/method.rs`, `packages/loop_interpolation_core/src/sparse.rs`, `packages/loop_interpolation_core/src/sparse/assembled.rs`, `packages/loop_interpolation_core/src/cg.rs`, `packages/loop_model_core/tests/update_mesh_fault.rs`
  - Needs: T013
  - Wave: 11
  - Done when: `git grep -n -w scaled_stop` gives no match; in `packages/loop_model_core` `cargo test --release --test update_mesh_fault --test update_faulted_fault --test update_abutting_fault` passes (also with `--features parallel`); `cargo test --release` passes in `packages/loop_interpolation_core`; clippy and fmt pass in both.
  - Context: `build.rs` about 466-488, block for `Target::FaultMember`: remove `scaled_stop`, `RTOL`, `ATOL` and the comment about the Python stop rule. Keep `MAX_ITER = 10 * nodes` for P1, comment "the SC-002 limit of spec 029". P2 keeps its limit.
    `loop_interpolation_core`: remove `SCALED_STOP`, the field, its `set_setting` branch and the `set_scaled_stop` call (`method.rs` about 26, 236, 305, 426-430, 505); the field, `set_scaled_stop`, the scaled CG branch and the scaled solve function (`sparse.rs` about 41, 155, 281, 429, 477-478, 514; `sparse/assembled.rs` about 126-129) and the tests `scaled_stop_off_keeps_the_old_iterations_and_solution` and `scaled_stop_on_stops_on_the_scaled_residual`. Change `cg.rs` only if `git grep` shows no other user of a CG function.
    First, with `scaled_stop` still on, then off: if SC-002 fails with the default stop rule, stop, keep `scaled_stop`, and report the iterations and residuals of each coordinate (FR-010, FR-005).
    SC-003: if a PLI or P2 `check_frame` comparison fails and both solves converged, widen the tolerance for PLI and P2 only; write the value and the reason (the 2 stop rules) at the constant and in the task result.
    Answers from T013 (orchestrator, 2026-12-16): (1) the T013 assert in `s5_the_order_of_an_fdi_fault_and_a_pli_fault_is_the_order_of_the_list` uses `side = 1000` (model units), but the fault frame coordinates are in the scaled frame (Python coordinate range about 0.8 over the model); use the side of the scaled box (limit 1e-3 when the scaled side is 1; read the scale from the case, do not guess). At T013 the range was 0.032. (2) `s4_the_kept_orthogonal_rows_of_ex_fault_1_pli_are_the_python_points` asserts 44 points; the agreed fixture now has 25410 points (build answer d): change `44` to the count of the fixture. (3) `s5_the_displacement_of_a_mesh_fault_is_the_python_displacement` and `s5_the_ids_of_a_model_with_a_mesh_fault_are_the_python_ids` ran more than 1 hour at T013 (baseline: NoConvergence on `fault__2` of an_fault_tip PLI, fast). Run each alone first; if one runs more than 15 minutes, stop it and report the solve that is slow (feature, nodes, iterations); do not change a limit to make it fast.
    T014 decisions (2026-12-17, plan "Answers"): `an_fault_tip` displacement gets the limit 1e-2 * max|python displacement| over the case (PLI and P2); `trace_anisotropy_1` P2 stays `[!]` (the Done when accepts that one failure); the coordinate-1 limit of `s5_the_order_...` is the absolute 1e-3 in frame units.
    Report each spec 021, 022 and 023 PLI `[!]` test that still fails, with its numbers. A default weight changes only if one of them fails with the present defaults (FR-005); do not change one without a report to the orchestrator.

## Phase 6: Finish

- [x] T015 [P] [Finish] [M] Check the old saved fields and the parallel feature with the final code.
  - Files: `packages/loop_model_core/tests/solved_fields.rs`
  - Needs: T014
  - Wave: 12
  - Done when: in `packages/loop_model_core` `cargo test --release --test fields_file --test solved_fields` passes with no change of these files, and `cargo test --release --features parallel` has no new failure against `baseline.md`.
  - Context: Edge case of the spec: a saved solved field from before this spec loads and evaluates with no new solve. The load tests must pass with no change. If one fails, change no expected value: report it. `solved_fields.rs` is in `Files` only as a lock; leave it with no change.
    Run in `packages/loop_interpolation_core` also `cargo test --release --features parallel`. Do not assert bit-equality of solved values across thread counts.

- [x] T016 [P] [Finish] [S] Record the decision and the stage in `ROADMAP.md` (FR-006, constitution: `ROADMAP.md` is the source of truth).
  - Files: `ROADMAP.md`
  - Needs: T014
  - Wave: 12
  - Done when: `ROADMAP.md` has the decision "Measure weight of PLI and P2 mesh terms (spec 029)" and the stage line of spec 029; `git diff --stat` shows only `ROADMAP.md`.
  - Context: Decision text: a PLI or P2 row integrated over an element or a face has the weight `w * measure / reference measure`; reference volume = volume of the axis-aligned node box / element count; reference area = mean area of the faces of the mesh (fold decision B; the mean area factor is 1); point data rows (tangent data included) have `w`; frame and fold orthogonal rows ask for the factor (`element_weighted=True` in Python, `Observation::Tangent { element_weighted: true, .. }` in Rust, kind `"orthogonal"` in the binding); no opt-out; minor change, no major-version note; `scaled_stop` removed (if T014 removed it). Copy the layout of the spec 023 entries.

- [ ] T017 [Finish] [M] Measure the build time of `an_fault_throw` PLI (SC-006, plan D8).
  - Files: `specs/029-pli-orthogonal-weight/measurements.md`
  - Needs: T015, T016
  - Wave: 13
  - Done when: `measurements.md` has the machine, the commit, the date, the 3 runs, the median, the limit 30.01 s and the result.
  - Context: Run `packages/loop_model_core/examples/fault_frame_times.rs` (spec 021) for `an_fault_throw` PLI, release, 1 thread, in the background. No other build or test may run on the machine while it measures (do not start it while another worktree builds). Median of 3 runs if a run is less than 60 s, else 1 run (record it).
    Limit: sum of the 3 coordinates <= 2 * 15.005 s = 30.01 s (spec 021 wave 9 time, Apple M2 Pro, read from `specs/021-native-mesh-fault-frames/measurements.md`; do not measure it again). If the machine differs, record it; the ratio cannot be checked. Do not time Python; write that the spec 021 Python PLI and P2 times are now stale.

- [ ] T018 [Finish] [M] Run the final checks and write `verification.md`.
  - Files: `specs/029-pli-orthogonal-weight/verification.md`
  - Needs: T001, T002, T004, T005, T003, T006, T007, T008, T009, T010, T011, T012, T013, T014, T015, T016, T017, T019, T020
  - Wave: 14
  - Done when: `verification.md` has the result of each command below at the final commit, each FR and SC with its evidence, the "Changed references" list of T009, and each PLI `[!]` test of specs 021 to 023 with its new state.
  - Context: Commands: in `packages/loop_interpolation_core` and `packages/loop_model_core`: `cargo test --release` (also `--features parallel`), `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`; `cargo check --all-targets` in `packages/loop_common_core`, `packages/loop_interpolation_core_py`, `packages/loop_model_core_py`; from the root: layer check, `pytest`, `pytest -m golden_slow`, `ruff check LoopStructural packages`, `black --check` on the changed Python files; `git grep -n -w scaled_stop`.
    Compare each result with `baseline.md`: no new failure. Record the SC-003 tolerance if T014 changed it, with its reason. Record the limits of plan "Gaps and limits" (fold frames: spec 025; OP11).

## Wave table

| Wave | Tasks | Tier [S] | Tier [M] |
|---|---|---|---|
| 1 | T001 | 0 | 1 |
| 2 | T002, T004 | 0 | 2 |
| 3 | T003, T005 | 0 | 2 |
| 4 | T006, T008 | 0 | 2 |
| 5 | T007 | 0 | 1 |
| 6 | T009 | 0 | 1 |
| 7 | T010, T011, T012 | 0 | 3 |
| 8 | T019 | 0 | 1 |
| 9 | T020 | 0 | 1 |
| 10 | T013 | 0 | 1 |
| 11 | T014 | 0 | 1 |
| 12 | T015, T016 | 1 | 1 |
| 13 | T017 | 0 | 1 |
| 14 | T018 | 0 | 1 |

## Critical path

T001 -> T002 -> T003 -> T006 -> T007 -> T009 -> T010 -> T019 -> T020 -> T013 -> T014 -> T015 -> T017 -> T018

## Dependencies

- T001 first. No task waits for an open point or another spec.
- S2 (Python): T002 -> T003.
- S3 (Rust): T004 -> T005; T005, T003 -> T006 -> T007; T004, T003 -> T008.
- S4 (references): T007, T008 -> T009 -> T010, T011, T012.
- Redo (fold decision B): T010, T011, T012 -> T019 -> T020.
- S5 (faults): T020 -> T013 -> T014.
- Finish: T014 -> T015, T016 -> T017 (timing, alone) -> T018.
