# Tasks: Separate direction and distance fields for structural frames

**Input**: `specs/035-native-frame-direction-distance/` (`spec.md`, `plan.md`)
**Prerequisites**: `plan.md` (required), `spec.md`, spec 036 merged, and the uncommitted changes of the main checkout landed (see the notes)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Orchestrator notes

- Run this file with the spec-orchestrator skill. It has the rules for the
  worktree, the sub agents, the checks and the commits.
- Waves: 14. Tiers: [S] = simple model, [M] = standard model.
- Do not start a task with "Blocked by".
- Build branch: `feat/035-native-frame-direction-distance`, made from
  `loopstructural2`.
- **Before T001**: on 2026-12-23 the main checkout had uncommitted changes in
  `api.rs`, `lib.rs`, `load.rs`, `fault/restore.rs`, `mesh/field.rs`,
  `model/build.rs` and `timer.rs` (new) of `packages/loop_model_core/src`. A
  worktree does not contain them. The user must commit them to
  `loopstructural2` first. If they are not there, stop and ask the user.
- Build commands (`.dev-tools/project.json`), in the package folder:
  `cargo check --all-targets`, `cargo test --release`, `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`. Run one cargo command at a time.
- Unless a task gives another folder, run its cargo command in
  `packages/loop_model_core`.
- Python tests of the engine need the current extension:
  `maturin develop --release -m packages/loop_model_core_py/Cargo.toml`.
- Known failures exist on the base. The rule is "no new failure" against T001.
- Test tasks come before the code, so their tests fail until the task that
  their `Done when` names. These are not new failures.
- Open points OP1 to OP10 of `plan.md` have defaults. No task waits for them.
- Hot files, changed in a chain: `src/api.rs` (T002, T003, T022, T023, T026,
  T028), `src/model/build.rs` (T003, T014, T026), `src/instructions/fold.rs`
  (T002, T003, T015, T016), `tests/frame_distance.rs` (T017, T019, T021, T024),
  `verification.md` (T001, T029, T031).
- The default model becomes active for faults in T015 and for folds in T016.
  T007 to T010 put the old-model setting in the existing tests before that.

## Phase 1: Setup

- [x] T001 [Setup] [P] [M] Record the base test results in `verification.md`.
  - Files: `specs/035-native-frame-direction-distance/verification.md`
  - Needs: none
  - Wave: 1
  - Done when: `verification.md` has a "Base" section with the pass and fail
    counts and the names of the failed tests of each command in Context.
  - Context: The file is new. Title:
    `# Verification: 035-native-frame-direction-distance`. Record the commit
    (`git rev-parse --short HEAD`), the date, the computer and the thread
    count. Do not change code. Commands:
    `cargo test --release --no-fail-fast` in `packages/loop_model_core` and in
    `packages/loop_model_cli`; then, from the root, after `maturin develop`:
    `pytest tests/native tests/native_model tests/native_build tests/native_folds tests/fault_evaluation tests/model_golden`,
    `pytest` and `ruff check LoopStructural packages`. Include the tests with
    the marker `golden_slow`. Rule: the merge gate is `pytest` and `ruff`.

## Phase 2: Foundation

- [x] T002 [Found] [M] Add the recipe keys `frame_model` and `start_surface` and their load checks (plan D1).
  - Files: `packages/loop_model_core/src/recipe.rs`, `packages/loop_model_core/src/history/mod.rs`, `packages/loop_model_core/src/history/resolve.rs`, `packages/loop_model_core/src/convert.rs`, `packages/loop_model_core/src/api.rs`, `packages/loop_model_core/src/instructions/fold.rs`, `packages/loop_model_core/tests/frame_recipe.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo test --release --test frame_recipe` passes with the tests
    `keys_round_trip` and `invalid_vectors_fail_at_load`, written first.
  - Context: In `recipe.rs`:
    `pub enum FrameModel { #[default] DirectionDistance, Scalar }` (serde
    `snake_case`; derive Debug, Clone, Copy, PartialEq, Eq, Default);
    `pub struct StartSurfaceEntry { pub point: [f64; 3], pub normal: [f64; 3] }`
    (`deny_unknown_fields`). Add `frame_model: Option<FrameModel>` to
    `ModelSection` and `HistorySection`, and
    `start_surface: Option<StartSurfaceEntry>` to `FrameSettings` and
    `FoldedFoldFrameSettings`, all with `skip_serializing_if`. `resolve.rs`
    copies `frame_model` as it copies `position_tolerance`; `convert.rs` sets
    `None`; `NO_FRAME_SETTINGS` and `NO_FOLDED_FOLD_FRAME_SETTINGS` in
    `instructions/fold.rs` get `None`. Add
    `pub(crate) fn check_frame_settings(&self) -> Result<(), ModelError>` to
    `Recipe`, with the rules of plan D1; call it before each `build_order()?`
    in `api.rs` (2) and `resolve.rs` (1). The recipe version does not change.

- [x] T003 [Found] [P] [M] Add the types, the new fields and the function stubs (plan D2, D4, D5, D7, D8, D9).
  - Files: `packages/loop_model_core/src/lib.rs`, `packages/loop_model_core/src/frame_direction.rs`, `packages/loop_model_core/src/frame_check.rs`, `packages/loop_model_core/src/model/mod.rs`, `packages/loop_model_core/src/model/build.rs`, `packages/loop_model_core/src/model/constraints.rs`, `packages/loop_model_core/src/model/eval.rs`, `packages/loop_model_core/src/model/fold.rs`, `packages/loop_model_core/src/fault/mod.rs`, `packages/loop_model_core/src/fault/region.rs`, `packages/loop_model_core/src/fault/restore.rs`, `packages/loop_model_core/src/fold_fit/mod.rs`, `packages/loop_model_core/src/region_frame.rs`, `packages/loop_model_core/src/history/closure.rs`, `packages/loop_model_core/src/extents.rs`, `packages/loop_model_core/src/api.rs`, `packages/loop_model_core/src/api/engine/surfaces.rs`, `packages/loop_model_core/src/load.rs`, `packages/loop_model_core/src/fields_file.rs`, `packages/loop_model_core/src/instructions/`, `packages/loop_model_core/tests/common/mod.rs`, `packages/loop_model_core/tests/fault_gradient.rs`, `packages/loop_model_core/tests/fault_restore.rs`, `packages/loop_model_core/tests/fault_restore_tets.rs`, `packages/loop_model_core/tests/fold_build.rs`, `packages/loop_model_core/tests/golden_fold.rs`, `packages/loop_model_core/tests/golden_pli.rs`, `packages/loop_model_core/tests/instructions.rs`, `packages/loop_model_core/tests/model_build.rs`, `packages/loop_model_core/tests/model_eval.rs`, `packages/loop_model_core/tests/solved_fields.rs`, `packages/loop_model_core/tests/test_interpolator.rs`, `packages/loop_model_core/tests/unit_lookup.rs`, `packages/loop_model_core_py/src/lib.rs`
  - Needs: T002
  - Wave: 3
  - Done when: `cargo check --all-targets` passes in `packages/loop_model_core`
    and `packages/loop_model_core_py`, and `cargo test --release` in
    `packages/loop_model_core` gives no new failure against T001.
  - Context: Copy the exact types and signatures of plan D2, D4, D5 (step list
    excluded), D7 and D8 into public modules `frame_direction` and
    `frame_check`. Function bodies are `unimplemented!("spec 035")`. New
    fields: `Fault::direction: Option<FrameDirection>`,
    `ModelSnapshot::frame_directions: HashMap<usize, FrameDirection>`,
    `Job::distance: Option<Distance>`,
    `BuildReport::frame_check: Option<FrameCheck>`,
    `UpdateReport::frames: Vec<FrameCheck>`,
    `SolvedFields::frames: BTreeMap<String, FrameHeading>`. Every literal gets
    `None` or an empty map, so nothing changes. The binding
    `loop_model_core_py/src/lib.rs` always sets `None`: this keeps
    `GeologicalModel` on the old model (FR-016, hard compatibility rule). Also
    add the stubs `Model::{evaluate_frame_direction, evaluate_frame_gradient,
    evaluate_fault_tip}` and `Fault::slip_direction`.

- [x] T004 [Found] [P] [M] Set the old model in the version 3 test helper.
  - Files: `packages/loop_model_core/tests/common/v3.rs`
  - Needs: T002
  - Wave: 3
  - Done when: `cargo test --release --test golden_surfaces` gives no new
    failure, and the recipes in the new `v3/<hash>` folder have
    `frame_model: scalar`.
  - Context: In `v3_recipe`, make `converted` mutable and set
    `converted.recipe.model.frame_model = Some(FrameModel::Scalar)` before
    `convert::write`. Add `include_str!("v3.rs").hash(&mut hasher)`, so an old
    cached recipe is not used. Add `pub fn scalar_frames(text: &str) -> String`:
    it returns the text of a version 3 recipe with `model.frame_model` set to
    `scalar`. If the first character that is not a space is `{`, read and
    write it with `serde_json`; else use `serde_yaml_ng`. Other test files
    include this module with different subsets of its functions, so add
    `#[allow(dead_code)]` to the function.

- [x] T005 [Found] [P] [S] Add the two keys to the Python recipe builder (plan D1).
  - Files: `packages/loop_model_core_py/python/loop_model_core/builder.py`, `tests/native/test_recipe_builder.py`
  - Needs: T002
  - Wave: 3
  - Done when: `pytest tests/native/test_recipe_builder.py -k frame_model`
    fails before the change and passes after it, and the full file passes.
  - Context: Add `"start_surface"` to the frozensets `_FRAME_SETTINGS` and
    `_FOLDED_FRAME_SETTINGS`. Add the keyword argument
    `frame_model: str | None = None` after `basement` in
    `RecipeBuilder.__init__`, with a numpy docstring entry. A value other than
    `None`, `"direction_distance"`, `"scalar"` raises `ValueError` with the text
    `RecipeBuilder: frame_model must be 'direction_distance' or 'scalar'`.
    `to_dict` sets `model["frame_model"]` only if the value is not `None`.
    Tests: `test_frame_model_is_written`, `test_frame_model_default_is_absent`,
    `test_frame_model_rejects_other_text`. Python 3.9 type hints
    (`from __future__ import annotations` is in the file).

- [x] T006 [Found] [P] [M] Write the analytic frame cases for the tests (plan D10).
  - Files: `packages/loop_model_core/tests/common/frames.rs`
  - Needs: none
  - Wave: 1
  - Done when: the file has the cases and helpers of Context, and
    `cargo fmt --check` passes. T017 compiles it.
  - Context: A test includes it with `#[path = "common/frames.rs"] mod frames;`.
    Cases: `planar_fault`, `curved_fault` (cylinder of radius 15, pitch 35°,
    displacement 3, 20 steps), `similar_fold`, `concentric_fold`, `full_ring`.
    Source: `git show 3a555ee9:docs/investigations/frame-direction-distance/REPORT.md`
    and `scripts/validation/direction_distance/` at that commit, in the
    repository `C:/Users/lachl/dev/LoopStructural` (read only). Each case gives
    functions for exact `f0`, `t`, `T` at a point, the box, and a recipe text
    (JSON, version 3) with the method (FDI, PLI, P2), the node counts, the
    seed of the heading noise (5°) and the data values as parameters. Helpers:
    `rate_cv(t, value, starts, step) -> f64` (coefficient of variation of
    `dT/ds` on RK4 streamlines), `rms(&[f64])`, and the exact displacement of
    a fault (exact frame, 2000 steps). No new dependency: write a small seeded
    generator. Ranges of `T`: 13.6 similar, 16.6 concentric, 25.7 curved.

- [x] T007 [Found] [P] [M] Set the old model in the golden and instruction tests.
  - Files: `packages/loop_model_core/tests/golden_abutting_fault.rs`, `packages/loop_model_core/tests/golden_domain_fault.rs`, `packages/loop_model_core/tests/golden_fold.rs`, `packages/loop_model_core/tests/golden_pli.rs`, `packages/loop_model_core/tests/golden_regions.rs`, `packages/loop_model_core/tests/golden_splay_fault.rs`, `packages/loop_model_core/tests/golden_surfaces.rs`, `packages/loop_model_core/tests/instructions.rs`, `packages/loop_model_core/tests/instructions_fault.rs`, `packages/loop_model_core/tests/instructions_faulted_fault.rs`, `packages/loop_model_core/tests/instructions_mesh_fault.rs`, `packages/loop_model_core/tests/instructions_settings.rs`
  - Needs: T003, T004
  - Wave: 4
  - Done when: `cargo test --release` with `--test` for each file gives no new
    failure against T001, and each recipe with a fault or a fold frame that a
    test builds has `frame_model: scalar`.
  - Context: `v3_recipe` of `tests/common/v3.rs` sets the key already. For an
    inline recipe or another recipe file, use `scalar_frames(&text)` of
    `v3.rs`, or put `"frame_model": "scalar"` in the `model` object. Change it
    in the helper that makes the recipe, not in each test. Do not change a
    tolerance, a reference or an assertion. A fields file in a test needs the
    digest of the changed recipe: write it again with `write_solved_fields`,
    as `golden_fold.rs` does. The key has no effect yet.

- [x] T008 [Found] [P] [M] Set the old model in the update tests.
  - Files: `packages/loop_model_core/tests/update_abutting_fault.rs`, `packages/loop_model_core/tests/update_domain_fault.rs`, `packages/loop_model_core/tests/update_fault.rs`, `packages/loop_model_core/tests/update_faulted_fault.rs`, `packages/loop_model_core/tests/update_fold.rs`, `packages/loop_model_core/tests/update_foliation.rs`, `packages/loop_model_core/tests/update_mesh_fault.rs`, `packages/loop_model_core/tests/update_splay_fault.rs`
  - Needs: T003, T004
  - Wave: 4
  - Done when: `cargo test --release` with `--test` for each file gives no new
    failure against T001, and each recipe with a fault or a fold frame that a
    test builds has `frame_model: scalar`.
  - Context: `v3_recipe` of `tests/common/v3.rs` sets the key already. For an
    inline recipe, use `scalar_frames(&text)` of `v3.rs`, or put
    `"frame_model": "scalar"` in the `model` object. Change it in the helper
    that makes the recipe (for example `engine(text)`), not in each test. Do
    not change a tolerance, a reference or an assertion. The key has no
    effect yet. The default changes in T015 and T016.

- [x] T009 [Found] [P] [M] Set the old model in the other engine tests.
  - Files: `packages/loop_model_core/tests/domain_fault.rs`, `packages/loop_model_core/tests/edit.rs`, `packages/loop_model_core/tests/edit_json.rs`, `packages/loop_model_core/tests/engine_progress.rs`, `packages/loop_model_core/tests/engine_update.rs`, `packages/loop_model_core/tests/export_surfaces.rs`, `packages/loop_model_core/tests/fold_build.rs`, `packages/loop_model_core/tests/fold_history.rs`, `packages/loop_model_core/tests/history_displaces.rs`, `packages/loop_model_core/tests/history_edit.rs`, `packages/loop_model_core/tests/history_relations.rs`, `packages/loop_model_core/tests/impact.rs`, `packages/loop_model_core/tests/regions.rs`, `packages/loop_model_core/tests/save.rs`, `packages/loop_model_core/tests/solved_fields.rs`, `packages/loop_model_core/tests/surface_timing.rs`, `packages/loop_model_core/tests/surfaces_model.rs`, `packages/loop_model_core/tests/unconformity.rs`, `packages/loop_model_core/tests/unit_lookup.rs`, `packages/loop_model_core/src/load.rs`
  - Needs: T003, T004
  - Wave: 4
  - Done when: `cargo test --release` gives no new failure against T001, and
    each recipe with a fault or a fold frame that a test of these files builds
    or loads has `frame_model: scalar`.
  - Context: `v3_recipe` of `tests/common/v3.rs` sets the key already. For an
    inline recipe, use `scalar_frames(&text)` of `v3.rs`, or put
    `"frame_model": "scalar"` in the `model` object. In `src/load.rs`, change
    only the recipes in `mod tests`. Change the helper that makes the recipe,
    not each test. Do not change a tolerance, a reference or an assertion. A
    fields file needs the digest of the changed recipe: write it again with
    `write_solved_fields`. The key has no effect yet.

- [x] T010 [Found] [P] [M] Set the old model in the CLI and Python engine tests.
  - Files: `packages/loop_model_cli/tests/cli.rs`, `tests/native/engine_fixtures.py`, `tests/native/test_builder_examples_golden.py`, `tests/native/test_recipe_builder_build.py`, `tests/native/test_engine_model.py`, `tests/native/test_engine_edits.py`, `tests/native/test_engine_cli.py`
  - Needs: T005
  - Wave: 4
  - Done when: `cargo test --release` in `packages/loop_model_cli` and
    `pytest tests/native` give no new failure against T001.
  - Context: CLI: the helper `v3_recipe(case)` in `cli.rs` calls
    `convert_file`; add `frame_model: scalar` to the YAML `model` section
    there. `engine_fixtures.py`: the fixture `v3_recipe` makes the recipes of
    the engine tests; set the key there. `test_builder_examples_golden.py`
    runs the scripts of `examples/v2` with `runpy`: do not change the
    examples; use `monkeypatch` to make `RecipeBuilder.to_dict` (or its
    caller `build`) add `model["frame_model"] = "scalar"`.
    `test_recipe_builder_build.py`: give `frame_model="scalar"` where the test
    builds a fault or a fold and compares with Python or golden results. Change
    the other listed files only if they make a recipe with no fixture. Do not
    change a tolerance.

- [x] T011 [Found] [P] [M] Implement `FrameDirection` (plan D2).
  - Files: `packages/loop_model_core/src/frame_direction.rs`
  - Needs: T003
  - Wave: 4
  - Done when: `cargo test --release --lib frame_direction` fails with the
    stubs, then passes.
  - Context: `direction(&self, coordinate: usize, g0: [f64; 3]) -> [f64; 3]`:
    `n0 = g0/|g0|`; `s = axis − (axis·n0) n0`; NaN if `|g0| < min_gradient` or
    `|s| < MIN_SINE` (0.05); `s = s/|s|`;
    `t1 = cos(p)(s × n0) + sin(p) s`; `t2 = n0 × t1`. Remove the part of `t1`
    along `n0` again and normalise. Coordinate 0 gives `n0`, with only the
    gradient gate. `new(heading, f0: &SupportField)`: `min_gradient` is
    `MIN_GRADIENT` (0.1) times the median of `|∇f0|` at the cell centres
    (grid) or element centroids (tets), finite values only.
    `in_frame(frame: Option<&RigidTransform>)` turns the axis to local axes
    (`vector_to_local`). Unit tests: pitch 90° gives the projected axis; pitch
    0 gives `s × n0`; `t1·n0`, `t2·n0`, `t1·t2` below 1e-14 for 1000 seeded
    gradients; the 2 gates give NaN; `in_frame` agrees with the turned result.

- [x] T012 [Found] [P] [M] Implement `flag_nodes` and `trace_data` (plan D8).
  - Files: `packages/loop_model_core/src/frame_check.rs`
  - Needs: T003
  - Wave: 4
  - Done when: `cargo test --release --lib frame_check` fails with the stubs,
    then passes.
  - Context: Follow "Upwind pass" and "Data" of plan D8. `flag_nodes` does two
    passes (against `t`, along `t`): evaluate `t` one time for each node; go to
    the first cell face; a segment that crosses `Σ` makes a seed; leaving the
    box makes an exit; else depend on the face nodes with a weight above 1e-9;
    then a Kahn queue that carries the weighted mean (seed 1, exit 0,
    connected above 0.5). `Closed`: connected in both passes, or cyclic in one
    pass and not connected in the other. `Connected`: connected in one pass.
    NaN `t`: `Undefined`. `trace_data`: RK4, step half the smallest cell,
    maximum 4 box diagonals, both senses, shorter path to `Σ`; signed length
    times `rate`; sort by absolute difference, no path last; partner search
    for the first 20 entries only. Unit tests on a 21³ grid: constant `t` (all
    connected, exact path values within 1e-9), a hole of NaN, a circular `t`
    (closed), one wrong value is first.

- [x] T013 [Found] [P] [M] Implement `FrameVectors`, `start_points` and `distance_rows` (plan D5, steps 1 to 5).
  - Files: `packages/loop_model_core/src/frame_direction.rs`
  - Needs: T011
  - Wave: 5
  - Done when: `cargo test --release --lib distance_rows` and
    `cargo test --release --lib start_points` fail with the stubs, then pass.
  - Context: `FrameVectors` implements
    `VectorEvaluator::vectors(&self, points: &[f64]) -> Vec<f64>` (3n in, 3n
    out, world): `direction(coordinate, ∇f0(p)) · rate`, NaN if not defined.
    No restore of the sample points: the grid is in the restored space.
    `start_points(grid, point, normal)`: square lattice on the plane, spacing
    the smallest cell size, contains `point` if it is in the box, only points
    in the box, local frame. `distance_rows`: restore the start point, normal
    and axis with one `restore_data` call (a `Data` with `normal` rows at the
    start point, job `order`, `vector_order` and `frame`); make the
    `FrameDirection`; return the restored normal in `DistanceRows::start_normal`
    (`start`, `start_point` and `start_normal` are in the local frame of the grid,
    as `flag_nodes` and `trace_data` need; say this in the doc comments);
    no `start_normal` means `t2` at the start point, or the
    mean `t2` at the cell centres if that is NaN, or the restored axis if that is
    NaN too. Add `pub slip: Option<[f64; 3]>` to `Distance` (the unit slip of a
    fault at the start point, world, not restored); if given, compute the pitch
    again after the restore (plan D5 step 3). No point in the box gives the
    error "the start surface does not cross the support". The constraint is
    `SupportConstraint::GradientNorm { vectors, weight: 1.0 }`, whose row is
    `(v/|v|)·∇T = |v|`.

- [x] T014 [Found] [P] [M] Solve a distance job on grids and meshes (plan D5).
  - Files: `packages/loop_model_core/src/model/build.rs`, `packages/loop_model_core/tests/model_build.rs`
  - Needs: T012, T013
  - Wave: 6
  - Done when: the new test `distance_job_gives_a_unit_rate` in
    `model_build.rs` fails first, then passes for FDI, PLI and P2, and
    `cargo test --release` gives no new failure.
  - Context: For a job with `distance: Some(d)`: read `f0` from `frames` (own
    fault) or `work.features`; call `distance_rows`; if `d.fit_offset`,
    subtract the median of (value − path value) of `trace_data` from the value
    rows; add the start points as `Observation::Value` with value 0 and weight
    `d.start_weight`; add the `GradientNorm` constraint; P2 gets `sample_rule`
    `gauss4`; name the dropped `gradient_norm` rows `("distance", n)` in
    `excluded` (a fold job keeps "fold normalisation"). After the solve,
    subtract the value at the start point from all nodes. `dependencies` and
    `check_jobs` treat `d.reference` as an `Orthogonal` reference. Keep the
    `FrameDirection` of the coordinate 1 job with the solved member;
    `install_member` sets `Fault::direction` from it; for a fold frame, set
    `work.frame_directions[slot of coordinate 0]`. Test: planar `f0 = z`, axis
    x, 1 job for each coordinate, rate 1 within 1e-6, value 0 at the start
    point. Also test `fit_offset`: values with a constant offset of +5 give the
    same field and `data_offset` = +5 within 1e-6. A job with `distance: None` must not change.

- [x] T015 [Found] [P] [M] Make distance jobs for faults (plan D3, D4).
  - Files: `packages/loop_model_core/src/instructions/fault.rs`, `packages/loop_model_core/src/instructions/rows.rs`, `packages/loop_model_core/src/instructions/fold.rs`, `packages/loop_model_core/src/instructions/mod.rs`
  - Needs: T007, T008, T009, T010, T014
  - Wave: 7
  - Done when: `cargo test --release --lib instructions::fault` passes with the
    new tests, written first, and `cargo test --release` gives no new failure.
    If an existing test fails because its recipe has no `frame_model`, stop
    and report the test.
  - Context: `fault_heading(g: &FaultGeometry) -> FrameHeading`: `a = z × n`;
    axis `a/|a|`, or `g.strike` if `|a| < 1e-6`;
    `pitch = atan2(slip·axis, slip·(axis × n))`. Do not use `g.strike` in
    general: it is `normal × slip`, not the horizontal strike. If
    `model.frame_model` is not `Scalar`: jobs 1 and 2 get empty `orthogonal` and
    `distance: Some(..)` with the point, normal and rate of the plan D3 table
    (rate `1/intermediate_axis`, `1/major_axis`), `fit_offset: false`,
    `start_weight` = `cpw`, `slip: Some(g.slip)` for the two jobs. Tables from the raw rows: keep value, interface and
    inequality rows, remove vector rows and the `geometry_rows` rows (these
    still give the support). Regularisation 0.1 if the recipe has none.
    `grid_inputs` and `mesh_inputs` get `allow_empty: bool`, which skips
    `check_not_empty` and "no data in the grid"; `fold.rs` and `mod.rs` pass
    `false`. Warning (plan OP8) if `w1`, `w2`, `w3`, `step` or
    `orthogonal_sample_rule` is given. Tests: `t1` at the centre is the slip;
    `Scalar` gives the same jobs as before.

- [x] T016 [Found] [P] [M] Make distance jobs for fold frames (plan D3, D4, OP2, OP3).
  - Files: `packages/loop_model_core/src/instructions/fold.rs`
  - Needs: T015
  - Wave: 8
  - Done when: `cargo test --release --lib instructions::fold` passes with the
    new tests, written first, and `cargo test --release` gives no new failure.
    If an existing test fails because its recipe has no `frame_model`, stop
    and report the test.
  - Context: `fold_heading(def, frame, data) -> Result<(FrameHeading, Option<String>), ModelError>`,
    pitch 90°, first source that exists: (1) mean unit vector of the coordinate
    1 rows; (2) `fold_axis` of the first feature that uses the frame (not the
    own key of a folded fold frame); (3) `m2 × m0` from the mean vectors of
    coordinates 2 and 0; (4) `m0 × x`, or `m0 × y`, with a warning that names
    the frame. Vector rows: finite `nx ny nz` or `gx gy gz`; a mean below 1e-6
    is no source. In `frame_instructions` and `folded_instructions`, if
    `frame_model` is not `Scalar`: coordinates 1 and 2 as in T015 (empty
    `orthogonal`, no vector rows, `allow_empty`, regularisation 0.1, OP8
    warning), rate 1, start point the box centre or `start_surface.point`,
    normal the axis or `start_surface.normal` for coordinate 1 and `None` for
    coordinate 2. `slip` is `None`. `fit_offset` is `true` only with no `start_surface`. Do not
    add the "value 0 at the middle node" row. Tests: one for each source, the
    two start surfaces, and `Scalar` gives the same jobs as before.
    First give the recipe helper of `mod tests` in `fold.rs` the key
    `frame_model: scalar`: the existing tests `a_fdi_frame_has_3_jobs_with_the_buffer_and_the_orthogonal_rows`,
    `a_frame_setting_that_is_not_valid_gives_an_error` and
    `a_pli_frame_has_3_mesh_jobs_with_the_regularisation` test the old model.

## Phase 3: User story 1 (a curved fault moves points along its slip)

- [x] T017 [US1] [P] [M] Test: write the fault cases of `tests/frame_distance.rs` (plan D10).
  - Files: `packages/loop_model_core/tests/frame_distance.rs`
  - Needs: T003, T006
  - Wave: 4
  - Done when: `cargo test --release --test frame_distance` compiles and fails.
    The tests pass after T018.
  - Context: Include `#[path = "common/frames.rs"] mod frames;`. Tests:
    `curved_fault_default` (recipe with default settings, rms displacement
    error ≤ 0.4, `Model::evaluate_fault_displacement`);
    `curved_fault_true_f0` (rms ≤ 0.01: put the analytic `f0` at the nodes in a
    `SupportField`, solve coordinates 1 and 2 with `build_features` and
    `Distance { reference: Reference::Feature(0), .. }`, make a `Fault`);
    `planar_fault_equals_the_old_model` (FDI, PLI, P2: difference ≤ 1e-6
    against `frame_model: scalar`);
    `length_unit_does_not_change_the_result` (scale 1 and 1000);
    `cut_fault_uses_the_restored_heading` (a younger planar fault displaces
    the fault; `t1` at the restored centre is the slip of the data). Keep each
    test below about 30 s. If a limit fails after T018, report it; do not
    change the limit.

- [x] T018 [US1] [P] [M] Move points along `t1` (plan D6, fault part).
  - Files: `packages/loop_model_core/src/fault/mod.rs`, `packages/loop_model_core/src/fault/restore.rs`
  - Needs: T015, T017
  - Wave: 8
  - Done when: the 5 tests of T017 pass, and `cargo test --release` gives no
    new failure.
  - Context: `Fault::slip_direction(&self, q: [f64; 3]) -> [f64; 3]`: with a
    `direction`, `direction(1, ∇frame[0](q))`; else the gradient of
    `frame[1]`, not normalised, as today. Euler loop: use it at `q`, and at `p`
    in the fallback for a cut frame (#425). With a `direction` and a NaN
    result, stop the loop for that point; never add NaN to the point.
    `integrate_cells`: with a direction, `field` is `members[0]` and the
    vector is `direction.in_frame(field.frame).direction(1, g)`, or `None` if
    NaN, with `g` the smoothed gradient of `members[0]`: central differences at
    the 8 nodes of the cell (one-sided at the border), trilinear in the cell
    (`cell_gradient` jumps at the faces and misses the limit of
    `curved_fault_true_f0`; plan D6). `integrate_tets`: the same with the interpolated
    `members[0].node_gradients()`, so the path is continuous (OP7). With no
    direction, do exactly the same operations as today (bit-equal results).

## Phase 4: User story 2 (a fold axis follows the data along the fold)

- [x] T019 [US2] [P] [M] Test: write the fold cases (plan D10).
  - Files: `packages/loop_model_core/tests/frame_distance.rs`, `packages/loop_model_core/tests/frame_direction.rs`
  - Needs: T017
  - Wave: 5
  - Done when: `cargo test --release --test frame_distance fold_rates` and
    `cargo test --release --test frame_direction` compile and fail. The tests
    pass after T020.
  - Context: In `frame_distance.rs`: `fold_rates` (similar and concentric fold,
    12 value points, 5° heading noise, 3 seeds, CV of `dT1/ds` ≤ 0.05;
    concentric: not the core of 2 cells) and `t2_distance_without_data` (no
    coordinate 2 values: `T2` finite at all nodes where `t2` is defined, mean
    rate 1, CV ≤ 0.05). Also give `cut_fault_uses_the_restored_heading` a second
    case with an oblique slip `(0, 1, -1)/√2` (limit 1°; plan D5 step 3). New file `frame_direction.rs`: `fold_axis_uses_t1`
    (a folded foliation on a snapshot with `frame_directions` set and a
    coordinate 1 whose gradient is not parallel to `t1`: the fold-axis
    orientation follows `t1`; a snapshot with no entry gives the result of
    today). Use `tests/fold_build.rs` as the example for a `FoldSpec` with
    `FoldAxis::Rotation`.

- [x] T020 [US2] [P] [M] Use `t1` in the fold orientation and in the axis fit (plan D6, fold part).
  - Files: `packages/loop_model_core/src/model/fold.rs`, `packages/loop_model_core/src/fold_fit/mod.rs`
  - Needs: T016, T019
  - Wave: 9
  - Done when: the 3 tests of T019 pass, and `cargo test --release` gives no
    new failure.
  - Context: `deformed_orientation` in `model/fold.rs`: if
    `view.frame_directions` has the feature slot of `fold.frame[0]`, then
    `dy = direction(1, dgx)`, else the gradient of `f1` as today.
    `axis_rotation_angles` in `fold_fit/mod.rs`: the same rule, with `t1` from
    the gradient `g0` in place of `g1`. `intersection_lineations` and
    `limb_rotation_angles` use only coordinate 0: do not change them. A NaN
    direction follows the path of a NaN gradient of today. Rule: no code uses
    the gradient of coordinate 1 or 2 as a direction.

## Phase 5: User story 3 (the frame queries give the correct quantity)

- [x] T021 [US3] [P] [M] Test: write the query and tip tests (plan D7, D10).
  - Files: `packages/loop_model_core/tests/frame_direction.rs`, `packages/loop_model_core/tests/frame_distance.rs`
  - Needs: T019
  - Wave: 6
  - Done when: `cargo test --release --test frame_direction` compiles and the
    new tests fail. They pass after T022 and T023.
  - Context: In `frame_direction.rs`: `direction_is_in_the_level_set` (planar
    and curved fault, both folds, FDI, PLI and P2: angle of `t1`, `t2` to the
    level set of `f0` < 1e-6°, `t2` normal to `t1`, unit length; constant axis
    `a`: `t1` parallel to projected `a`); `direction_and_gradient_are_different`
    (gradient query equals the gradient of the field of `T1` within 1e-6
    relative; similar fold: median angle to `t1` > 30°); `tip_gradient` (the
    gradient of `evaluate_fault_tip` and a finite difference of its value agree
    within 1e-4 relative, inside a cell; and `D · p'(g1) · ∇g1` agrees with a
    finite difference of the displacement along the profile). In
    `frame_distance.rs`: `constant_direction_has_rate_one` (FDI, PLI, P2, rate 1
    within 1e-3). Signatures:
    `evaluate_frame_direction(&self, frame: &str, coordinate: usize, points: &[f64]) -> Result<Vec<[f64; 3]>, ModelError>`,
    `evaluate_frame_gradient` (the same),
    `evaluate_fault_tip(&self, fault: &str, points: &[f64]) -> Result<(Vec<f64>, Vec<[f64; 3]>), ModelError>`.

- [x] T022 [US3] [P] [M] Implement the direction and gradient queries (plan D7).
  - Files: `packages/loop_model_core/src/api.rs`
  - Needs: T016, T021
  - Wave: 9
  - Done when: `cargo test --release --test frame_direction direction_` passes,
    and `cargo test --release --test frame_distance constant_direction` passes.
  - Context: `frame` is a fault, a fold frame or a folded fold frame. Errors:
    as `evaluate_fault_frame` and `evaluate_fold_frame` (unknown name, blocked,
    not built, coordinate above 2, bad point count). Gradient: a fold frame
    uses `feature_gradients` of its slot; a fault uses the field gradient if it
    has no cutters, else `fault::gradient::feature_gradient` through the
    cutters. Move the scale of `evaluate_gradients` to the private function
    `gradient_scale(&self) -> f64` and use it in both. Direction:
    `FrameDirection::direction(coordinate, ∇f0)`; in the old model, the
    normalised gradient of the coordinate. The gradient is that of the stored
    coordinate (a fault stores `T / L`). These queries are Rust only: do not
    change the Python binding.

- [x] T023 [US3] [M] Implement the fault tip value and gradient (plan D7).
  - Files: `packages/loop_model_core/src/fault/profile.rs`, `packages/loop_model_core/src/fault/restore.rs`, `packages/loop_model_core/src/api.rs`
  - Needs: T018, T022
  - Wave: 10
  - Done when: `cargo test --release --test frame_direction tip_gradient` and
    `cargo test --release --lib tip_ends` pass.
  - Context: `Profile1::tip_ends(&self) -> Vec<f64>`: `SmoothPeak` `[1, −1]`;
    `Cubic` each limit at ±1 where the clamped value is 0; `Ones` and `Zeros`
    empty; `Composite` 1 of the positive part and −1 of the negative part. Add
    a unit test for each. `FaultChain::tip(&self, fault, points, scale) -> (Vec<f64>, Vec<[f64; 3]>)`
    is a port of `FaultSegment._evaluate_tip` in
    `LoopStructural/modelling/features/fault/_fault_segment.py` (read only). For
    coordinates 1 (`gy`) and 2 (`gz`) with a tip, the part is `1 − |g|` (2
    ends) or `1 − e·g` (1 end `e`). The value is the minimum; the gradient is
    `sign · ∇g` of that coordinate, the true gradient, not the direction. No
    tip: infinity and a zero gradient. The values have no region.
    `Model::evaluate_fault_tip` calls it with `gradient_scale()`.
    Also (review of wave 8), in `restore.rs`: in the second Heun stage of
    `integrate_tets`, a NaN `t1` must use the first direction `u`, as
    `integrate_cells` does, not zero. The old model keeps zero (bit-equal). Add
    unit tests: a gate (NaN direction) stops the point in the grid path, the
    tetrahedron path and the Euler loop, and adds no NaN; `smooth_gradient` is
    exact for a linear field at the border and with anisotropic cells.

## Phase 6: User story 4 (the start surface)

- [x] T024 [US4] [P] [M] Test: write the start surface tests (plan D10; also US6-7).
  - Files: `packages/loop_model_core/tests/frame_distance.rs`
  - Needs: T021
  - Wave: 7
  - Done when: `cargo test --release --test frame_distance start_surface`
    compiles and fails. The tests pass after T016.
  - Context: `start_surface_of_a_fault` (analytic curved fault, default
    settings, `Model::evaluate_fault_frame`): coordinate 1 at the centre is 0
    within 1e-6 of its range; the rms on the plane normal to the slip through
    the centre is ≤ 1 % of the range; coordinate 0 is bit-equal to the result
    with `frame_model: scalar`. `start_surface_of_a_fold` (planar `f0`,
    `Model::evaluate_fold_frame`): with no key, `T1` is 0 within 1e-6 of its
    range on the plane normal to the axis through the box centre; with
    `settings.start_surface: {point, normal}`, on that plane. For a curved `f0`
    use 1 % (plan OP4). A fault stores `T / intermediate_axis`.

## Phase 7: User story 5 (the modeller sees where the frame is not reliable)

- [x] T025 [US5] [P] [M] Test: write `tests/frame_check.rs` (plan D8, D10; also US6-5).
  - Files: `packages/loop_model_core/tests/frame_check.rs`
  - Needs: T003, T006
  - Wave: 4
  - Done when: `cargo test --release --test frame_check` compiles and fails.
    The tests pass after T026.
  - Context: Read `UpdateReport::frames: Vec<FrameCheck>` and
    `UpdateReport::warnings` of `Model::update()`. Tests: `wrong_value_is_first`
    (similar fold, 12 values, one wrong by 0.5 to 2, 20 seeds: `data[0]` is that
    datum with value, path value, difference and partner, 20 of 20; use a small
    grid so the test stays below about 60 s); `unconnected_nodes` (finite `T` at
    all nodes, `NodeFlag::Unconnected`, count above 0);
    `full_ring_gives_a_warning` (the warning names the frame and the percentage
    of the nodes; the similar fold gives `closed == 0`); `undefined_direction`
    (axis parallel to `n0` at more than 50 % of the nodes: finite `T`, NaN
    direction, a warning that names the frame; good data give no warning).

- [x] T026 [US5] [M] Put the frame check in the build report (plan D8).
  - Files: `packages/loop_model_core/src/model/build.rs`, `packages/loop_model_core/src/api.rs`, `packages/loop_model_core/src/report_json.rs`, `packages/loop_model_cli/tests/cli.rs`
  - Needs: T023, T025
  - Wave: 11
  - Done when: `cargo test --release --test frame_check` passes, and the new
    CLI test `update_report_has_the_frames_key` passes in
    `packages/loop_model_cli`.
  - Context: In `build.rs`, for each distance job call `flag_nodes` and
    `trace_data` with the grid of the job, and set `BuildReport::frame_check`
    (`data_offset` is the median offset of T014). `Model::solve` moves it to
    `UpdateReport::frames` and adds these warnings, each with the frame and the
    coordinate: `closed > 0` (percentage on closed streamlines or streamlines
    that cross the start surface two times); a difference above 0.1 % of the
    range of the solved values (count, and the first datum with value, path
    value, difference); `undefined` above 50 % of the nodes;
    `unconnected > 0` (count). `report_json.rs` `update_report` adds `"frames"`:
    `[{"frame", "coordinate", "nodes", "unconnected", "closed", "undefined", "data_offset", "data": [{"row", "point", "value", "path_value", "difference", "partner"}]}]`,
    without the flags. With the old model the list is empty. Evaluate `t` one
    time for each node: the check must be ≤ 10 % of the build time (SC-007).
    The counts and the flags use only the nodes in the model box
    (`ModelSnapshot::bounds`); see "Answers" in plan.md.

## Phase 8: User story 6 (old recipes and the old model)

- [x] T027 [US6] [P] [M] Test: add the recipe and fields file tests (plan D9, D10).
  - Files: `packages/loop_model_core/tests/frame_recipe.rs`
  - Needs: T003
  - Wave: 4
  - Done when: `cargo test --release --test frame_recipe` compiles and the new
    tests fail. They pass after T028.
  - Context: `old_recipe_uses_the_new_model`: a recipe with a fault and one with
    a fold frame, with no new key, loads and updates with no error, and
    `UpdateReport::frames` is not empty; with `frame_model: scalar` it is empty.
    `fields_of_the_old_model_are_stale`: write a fields file with
    `write_solved_fields` (no metadata key `frames`) for a recipe with the new
    model: the load gives no error, the fault or fold frame and its dependents
    are in `stale()`, and `update()` builds them. A saved new-model file loads
    with nothing stale, with equal frame values and directions
    (`evaluate_frame_direction`). A file of the old model has no `frames` key.
    A heading that is not finite in the file gives an error.

- [x] T028 [US6] [P] [M] Save and load the heading of each frame (plan D9).
  - Files: `packages/loop_model_core/src/fields_file.rs`, `packages/loop_model_core/src/load.rs`, `packages/loop_model_core/src/api.rs`
  - Needs: T026, T027
  - Wave: 12
  - Done when: `cargo test --release --test frame_recipe` passes, and
    `cargo test --release` gives no new failure.
  - Context: `SolvedFields::frames: BTreeMap<String, FrameHeading>` is the
    restored heading of each fault and fold frame of the new model. Metadata
    key: `"frames": {"<name>": {"axis": [x, y, z], "pitch": p}}`, written only
    if the map is not empty, so an old-model file does not change. Missing key:
    empty map. A value that is not finite: the `bad(path, ..)` error. The file
    `version` stays 1. `api.rs` `solved_fields` fills the map from
    `Fault::direction` and `ModelSnapshot::frame_directions`. `load.rs`
    `model_from_fields`: with the new model, a fault or fold frame with no
    entry is not loaded and stays stale, and its dependents too; with an entry,
    set the direction with `FrameDirection::new(heading, f0)`.
    `api.rs` `solve` empties the feature slots that are not used (`*slot = None`):
    also remove their `frame_directions` entries, so an old direction is not saved.

## Phase 9: Finish

- [x] T029 [Finish] [P] [M] Timing test of the frame check and the build (SC-007, SC-008).
  - Files: `packages/loop_model_core/tests/frame_timing.rs`, `specs/035-native-frame-direction-distance/verification.md`
  - Needs: T026
  - Wave: 12
  - Done when: `cargo test --release --test frame_timing -- --ignored --nocapture`
    passes, and `verification.md` has a "Timing" section with the 3 medians.
  - Context: `#[ignore]` test `frame_times`: analytic curved fault, FDI,
    57×57×57 nodes (about 185 000), median of 5 runs, no other work on the
    computer. Measure the build with the new model, the build with
    `frame_model: scalar`, and `flag_nodes` plus `trace_data` alone. Assert:
    check ≤ 0.10 × new build; new build ≤ 1.5 × old build. Record the computer
    and the thread count. If a limit fails, record the numbers and report; do
    not change the limit.

- [x] T030 [Finish] [S] Record the decision and the two recipe keys in the documents.
  - Files: `ROADMAP.md`, `packages/loop_model_core_py/README.md`
  - Needs: T028
  - Wave: 13
  - Done when: `git diff --stat` shows only the two files, and
    `git grep -n "spec 035" ROADMAP.md` gives the decision and the status line.
  - Context: ASD-STE100 English. `ROADMAP.md`: add
    `### Separate direction and distance for frames (spec 035)` as the last
    decision before `## Stage sequence`, with the decision date and these
    points: a unit direction `t` (axis and pitch) and a distance `T`
    (`t·∇T = 1`) are the default in the engine; `model.frame_model: scalar`
    gives the old model; `GeologicalModel` uses the old model; a fault stores
    `T / L`; the gradient of coordinate 1 or 2 is not a direction; an axis
    profile that was fitted for the old coordinate 1 needs a new fit. Add a
    status line at the end of the file, in the form of the line of spec 033.
    README: document `model.frame_model` (`direction_distance`, `scalar`) and
    `settings.start_surface: {point, normal}` of a fold frame, where the
    recipe keys are described.

- [ ] T031 [Finish] [M] Do the full checks and record each success criterion.
  - Files: `specs/035-native-frame-direction-distance/verification.md`
  - Needs: T020, T024, T029, T030
  - Wave: 14
  - Done when: all commands of T001 give no new failure against the base,
    `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass in
    `packages/loop_model_core`, `packages/loop_model_cli` and
    `packages/loop_model_core_py`, and `verification.md` has a "Final" section
    with a row for SC-001 to SC-009.
  - Context: Run `maturin develop` again before `pytest`. A new failure stops
    the task: record it and report; do not change a tolerance. Map: SC-001
    `curved_fault_default`, `curved_fault_true_f0`; SC-002 `fold_rates`, `fold_rates_true_f0`; SC-003
    `direction_is_in_the_level_set`; SC-004
    `planar_fault_equals_the_old_model`; SC-005 `wrong_value_is_first`; SC-006
    the golden tests with `scalar`; SC-007 and SC-008 `frame_times`; SC-009
    the parity tests. US6-6 (`GeologicalModel` within 1e-10): `tests/native_*`
    and `tests/fault_evaluation`; also confirm with `git diff` that the
    binding sets only `None` for the new fields and that no file under
    `LoopStructural/` changed.

## Wave table

| Wave | Tasks | Tier [S] | Tier [M] |
|---|---|---|---|
| 1 | T001, T006 | 0 | 2 |
| 2 | T002 | 0 | 1 |
| 3 | T003, T004, T005 | 1 | 2 |
| 4 | T007, T008, T009, T010, T011, T012, T017, T025, T027 | 0 | 9 |
| 5 | T013, T019 | 0 | 2 |
| 6 | T014, T021 | 0 | 2 |
| 7 | T015, T024 | 0 | 2 |
| 8 | T016, T018 | 0 | 2 |
| 9 | T020, T022 | 0 | 2 |
| 10 | T023 | 0 | 1 |
| 11 | T026 | 0 | 1 |
| 12 | T028, T029 | 0 | 2 |
| 13 | T030 | 1 | 0 |
| 14 | T031 | 0 | 1 |

## Critical path

T001 -> T002 -> T003 -> T011 -> T013 -> T014 -> T015 -> T016 -> T022 -> T023 -> T026 -> T028 -> T030 -> T031

## Dependencies

- T001 (base) comes first. T006 (analytic cases) can run with it.
- T002 (keys) and T003 (types and stubs) open the parallel work: the old-model
  setting (T007 to T010), the direction (T011, T013), the check (T012) and the
  test files.
- T014 (solve) needs T012 and T013. T015 and T016 make the new model the
  default, so they need T007 to T010.
- After T016: T018 (slip), T020 (fold users), then the `api.rs` chain T022,
  T023, T026, T028.
- T029 to T031 finish. T031 runs all checks last.
