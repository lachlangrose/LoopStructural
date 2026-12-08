# Tasks: Build foliations from the recipe model in Rust

**Input**: `specs/017-native-foliation-build/` (`spec.md`, `plan.md`)
**Prerequisites**: `plan.md` (required), `spec.md`, spec 016 built on the build branch

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Orchestrator notes

- Run this file with the spec-orchestrator skill. It has the rules for the
  worktree, the sub agents, the checks and the commits.
- Waves: 15. Tiers: [S] = simple model, [M] = standard model.
- Do not start a task with "Blocked by".
- **All tasks of this file depend on spec 016 being built.** T001 has the
  "Blocked by: spec 016" and every other task needs it. Remove that line only
  when all tasks of `specs/016-rust-recipe-model/tasks.md` are done.
- Build branch: do NOT use the default `git worktree add` of the
  orchestrator. Start `feat/017-native-foliation-build` from the branch that
  has the built spec 016 (`feat/016-rust-recipe-model`, or its base after the
  merge). That branch gets the 017 documents with the step in the
  Orchestrator notes of the 016 tasks. If `plan.md` or `tasks.md` of 017 there
  is older than on `worktree-spec-016`, take the newer files:
  `git checkout worktree-spec-016 -- specs/017-native-foliation-build`.
- Build commands: as in `.dev-tools/project.json` of the build branch, run in
  `packages/loop_model_core`: `cargo check --all-targets`,
  `cargo test --release`, `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`. No cargo lock script
  (`lock: none`). From the repository root:
  `python3 packages/loop_common_core/tools/check_layers.py`, `pytest`,
  `ruff check LoopStructural packages`.
- Known failures exist on the base
  (`specs/015-native-pli-p2-methods/verification.md`). The rule is "no new
  failure". T001 records the base.
- Open points: OP1 to OP4 are accepted (`plan.md`, "Answers").
- `plan.md` has the section "Corrections found by spec-tasks". The tasks use it.
- T002 to T005 check the "Not verified" items of the plan. If one is false,
  its task stops and reports: do not continue with the tasks that need it.
- The plan does not list `src/mesh/` or `src/model/`. If a task needs a change
  there, it stops and reports (T005 checks this early).
- Hot files: `src/api.rs` is a chain (T006, T011, T014, T016, T021).

## Phase 1: Setup and checks of the assumptions

- [x] T001 [Setup] [M] Record the test results of the base before the first change.
  - Files: `specs/017-native-foliation-build/baseline.md`
  - Needs: none
  - Wave: 1
  - Done when: `baseline.md` has the commit hash, the cargo test counts, the ruff error count, the layer check result and the names of the failed tests of `pytest` and `pytest -m golden_slow`.
  - Context: Run from the repository root: `cargo test --workspace --release`, `python3 packages/loop_common_core/tools/check_layers.py`, `ruff check LoopStructural packages`, `pytest`, `pytest -m golden_slow`.
    Compare with `specs/016-rust-recipe-model/verification.md`. Some golden values change from run to run: record names.
    If the Rust tests or the layer check fail, stop and report. Change no code.

- [x] T002 [P] [Setup] [M] Write the reference jobs from Python and check `make_job` on a never-built model (SC-001).
  - Files: `tests/native/make_instruction_fixtures.py`, `tests/native/test_instruction_fixtures.py`, `packages/loop_model_core/tests/data/instructions/`
  - Needs: T001
  - Wave: 2
  - Done when: `pytest tests/native/test_instruction_fixtures.py` passes and there is one job JSON for each of the 6 cases. If `make_job` fails on a never-built model, or gives no job for a case, STOP and report.
  - Context: Cases: `an_flat_layers`, `an_dipping_plane`, `ex_basic_2_surface_modelling`, `ex_advanced_1_map_foliation`, `ex_advanced_3_local_weights_a` (FDI), `ex_fold_1_foliation` (PLI), in `tests/model_golden/cases/`.
    For each: `model_from_recipe` (base path = case folder), then `_native_build.make_job(feature, None, index)` (`LoopStructural/modelling/features/_native_build.py`). No build first.
    JSON: `method` (`fdi` or `pli`), `settings`, support type, `origin`, `step`, `cells`, `rotation`, each data table (`cols`, `values`), each selection (`rows`, `weights`), regularisation, border, mesh weights. NaN is null. Do not write the slot index or the evaluation shell.
    Also write `rotated_box.json`: the support grid of a Python FDI interpolator for a box with a rotation in `local_rotation`.
    The native Python packages may be necessary (`maturin develop --release -m packages/loop_*_core_py/Cargo.toml`, see `.github/workflows/native.yml`). The test skips only if they are not importable, and must run here.
    The test makes the files again and compares (1e-12). Rules: numpy docstrings, type hints, py39, `black`.

- [x] T003 [P] [Setup] [M] Check the Python assumptions of the plan: zero vectors, support geometry, rotation, P2 `support_json`.
  - Files: `specs/017-native-foliation-build/probes.md`, `packages/loop_model_core/tests/data/instructions/p2_support.json`
  - Needs: T002
  - Wave: 3
  - Done when: `probes.md` has one section for each of the 4 checks with the command, the output and "true" or "false". If check 2 is false, or an answer changes plan D3, D4 or D7, STOP and report.
  - Context: 1. The rule for a zero vector in each setter (gradient, normal, tangent): read `_validation.py:26-60`, `constraints.py`, `_native.py:384-533` of `loop_interpolation`; write the rule for each.
    2. Domain growth of a `TetMesh` support: apply D4 to the box of `ex_fold_1_foliation` (grow by `buffer * largest side`; `step = (volume/nelements)^(1/3)`, `cells = ceil(side/step)`; scale to the local enclosure with `cells = max(ceil(cells*local_side/side - 1e-9), 1)`; grow with the model box grown by 0.3, cell rules of `_structured_grid_3d.py:110-177`) and compare origin, step and cells with the T002 job. Do the same for one FDI case.
    3. The `rotation_xy` value of an unrotated Python support in a saved fields file.
    4. `to_dict` of the Python P2 support (`_3d_p2_tetra.py`): the `type` number and which of `type, nodes, elements, neighbours, origin, step_vector, nsteps_cells` are optional. Save the dict of a small support (2 x 2 x 2 cells) as `p2_support.json`.
    Keep no probe script in the repository.

- [x] T004 [P] [Setup] [M] Check that `Search::Cells` locates P2 elements correctly (plan D4).
  - Files: `packages/loop_model_core/tests/instructions.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo test --release --test instructions probe_` in `packages/loop_model_core` passes. If the located elements differ, STOP and report; do not add a new search kind.
  - Context: This is a check, not a test-first task. Test name `probe_p2_cells_search`.
    `TetraSupport::from_grid(&grid, Order::P2, None)` (`loop_common_core::mesh`), grid `StructuredGrid3D::new(origin, nodes, step)` with different node counts on each axis. `loop_model_core::mesh::search::Search::Cells { origin: grid.origin, nsteps_cells: nodes - 1, step_vector: grid.step_vector }` (see `src/mesh/search.rs`).
    For 10 000 points inside the box (fixed generator), the element of the search must be the element of `support.locate_batch`, or contain the point (all barycentric values >= -1e-9). Also compare P1 and P2 corner elements: same order. `tests/golden_pli.rs` shows the P1 use.
    First line `#![cfg(feature = "recipe")]`.

- [x] T005 [Setup] [M] Check the Rust assumptions of the save and the update: P2 support from arrays, mesh field access, new model slot.
  - Files: `packages/loop_model_core/tests/solved_fields.rs`
  - Needs: T003
  - Wave: 4
  - Done when: `cargo test --release --test solved_fields probe_` in `packages/loop_model_core` passes. If one check is not possible with the public API or the plan files, STOP and report which source file must change.
  - Context: This is a check, not a test-first task. Names start with `probe_`.
    1. Make a `TetraSupport` P2 from the arrays `nodes`, `elements`, `neighbours` of `tests/data/instructions/p2_support.json` (see `loop_common_core/src/mesh/`), with the Python node numbering.
    2. After a PLI build (copy the job of `tests/golden_pli.rs`, small grid), read from `engine.model().features[0]` the node values and the mesh data that a fields file needs: `origin`, `step_vector`, node counts (see `src/mesh/field.rs`). Report if `src/api.rs` or `src/load.rs` (same crate) can read them.
    3. `common::FlatJobs` gives target `Target::Feature(i)` = list position. Check that `update` accepts a target index that is larger than `model().features.len()` after an earlier update with fewer features (a new feature of spec 017), and keeps the old slots. Hint: extra names before a feature in the `FlatJobs` list give a large index.
    First line `#![cfg(feature = "recipe")]`.

## Phase 2: Foundation

- [x] T006 [Found] [M] Add the error variants, modules and failing stubs (plan D4 to D7).
  - Files: `packages/loop_model_core/src/error.rs`, `packages/loop_model_core/src/instructions/`, `packages/loop_model_core/src/groups.rs`, `packages/loop_model_core/src/api.rs`, `packages/loop_model_core/src/lib.rs`
  - Needs: T004, T005
  - Wave: 5
  - Done when: `cargo test --release` in `packages/loop_model_core` passes (no behaviour change).
  - Context: `ModelError` adds `Instructions { feature: String, reason: String }`, `UnsupportedEvents { events: Vec<String> }`, `NoConvergence { feature: String }`, `PendingEdits`, `Blocked { features: Vec<String> }`, with `Display`. Keep `NoJobSource` (T014 removes it).
    `instructions/{mod,rows,support}.rs`: `pub(crate) fn support_geometry(bbox: &BoundingBoxEntry, buffer: f64, nelements: f64) -> Result<StructuredGrid3D, ModelError>`; `pub(crate) fn make_job(def: &Definition, feature: &str, slot: usize) -> Result<(Job, usize), ModelError>` (the number is the excluded rows).
    `groups.rs`: `pub(crate) fn column_groups(recipe: &Recipe, indices: &HashMap<String, usize>) -> Result<Vec<Group>, ModelError>` (`Group` is in `src/model/`).
    `Engine`: `pub fn instructions(&self, feature: &str) -> Result<Job, ModelError>`, `pub fn evaluate_gradients(&self, feature: &str, points: &[[f64; 3]]) -> Result<Vec<[f64; 3]>, ModelError>`, `pub fn save_with_fields(&self, path: &Path) -> Result<(), ModelError>`.
    `UpdateReport` adds `not_built_events: Vec<String>`, `blocked: Vec<String>`, `excluded_rows: Vec<(String, usize)>` (empty for now).
    Stubs return an `Instructions` error, never panic. Behind feature `recipe`. Rules: `///` docs; clippy, fmt; no `static` and no `add_rows(`, `Problem::`, `SparseProblem`, `loop_interpolation_core` in `src/` (layer check).

## Phase 3: User story 1, instructions and build (P1)

- [x] T007 [US1] [M] Test: methods, settings and data rows (FR-002, FR-003, FR-004, FR-006).
  - Files: `packages/loop_model_core/tests/instructions.rs`
  - Needs: T006
  - Wave: 6
  - Done when: `cargo test --release --test instructions rules_` in `packages/loop_model_core` FAILS with the stubs, then passes after T011.
  - Context: `engine.instructions(name) -> Result<Job, ModelError>`; use inline data in the recipe. All names start with `rules_`.
    Methods `FDI`, `PLI`, `P1` (same job as PLI), `P2`. `P2Fold`, `DFI`, `FDI_CN`, `P1_CN`: `Instructions` error with the name. Errors that name the setting: FDI `cgw`; PLI/P2 `ipw`; `solver_kwargs.rtol`/`atol`; `position_tolerance` (setting or model); `solver` other than `cg`, `native`.
    Each family: value, gradient, normal, tangent, interface, inequality, pairs. Gradient rows become normal rows. Excluded: not finite, zero vector (rule in `specs/017-native-foliation-build/probes.md`), weight 0; NaN weight is 1.0. PLI/P2 interface or inequality: error that names the kind. More than 100 000 pair rows: error. No row: error "no data".
    A `MethodFactory` that panics is not called (FR-004). A blocked foliation: `Blocked`. A fault: `UnsupportedEvents`. Unknown name: `UnknownFeature`.
    Weights: value `cpw*w`, gradient `gpw*w`, normal `(npw/3)*w`, tangent `tpw*w`.
    One `#[ignore]` test `rules_million_rows`: 1 000 000 rows; the job holds all rows (spec edge case).
    `mod common;` gives helpers.
    Added during the build, priority over the text above: D3 step 3 (from T003): a weight that is not finite (NaN or infinity) is 1.0. A value, gradient, normal, tangent or interface row that is not finite is excluded. A row is in the inequality family only if `l` and `u` are not NaN, and in the pair family only if `pair_id` is not NaN; a row that is not a member is not an excluded row. A member row with a position that is not finite, or an infinite `l`, `u` or `pair_id`, or `l >= u`, gives an `Instructions` error. A vector with norm below 1e-14 (world frame) is excluded.

- [x] T008 [US1] [M] Test: support geometry, the 6 golden jobs and the P2 job (FR-001, SC-001).
  - Files: `packages/loop_model_core/tests/instructions.rs`
  - Needs: T002, T007
  - Wave: 7
  - Done when: `cargo test --release --test instructions golden_` in `packages/loop_model_core` FAILS with the stubs, then passes after T011.
  - Context: All names start with `golden_`. For each JSON of `tests/data/instructions/` (6 cases): load `../../tests/model_golden/cases/<case>/recipe.yaml`, `instructions(feature)`, compare method, settings, support type, origin, step, cells, rotation, each data table, each selection and weight, in order, within `1e-12 * max(1, |x|)`; null equals NaN. Do not compare the slot or the evaluation shell. `Job` and `MeshJob` fields are public (`tests/golden_pli.rs`).
    `rotated_box.json`: the FDI grid for a rotated box.
    P2: a small case with stated expected values: placeholder `grid` (origin 0, 2 nodes, step 1), `mesh.support` of order P2, `Search::Cells`, faces with `quadrature` 3 points per face at barycentric (1/6,1/6), (2/3,1/6), (1/6,2/3), weight 1/6; weights `cgw cpw npw gpw tpw`, `steepness` 0.01. Also build it with `loop_interpolation_core::StandardFactory` after T014 (mark that part in a separate test `golden_p2_builds`).
    Added during the build (review of wave 2): also compare `local_origin` (that is, `Job.frame`), `ridge_factor`, an empty `directional`, and the `data` of `rotated_box.json`.

- [x] T009 [P] [US1] [M] Make the support geometry and the mesh part of a job (plan D4).
  - Files: `packages/loop_model_core/src/instructions/support.rs`
  - Needs: T008
  - Wave: 8
  - Done when: `cargo test --release --lib instructions::support` in `packages/loop_model_core` passes, with unit tests that compare `support_geometry` with `tests/data/instructions/an_flat_layers.json` and `rotated_box.json`.
  - Context: Port `_support_factory.py:38-80`, `_bounding_box.py:409-433,551-582`, `_geological_feature_builder.py:580-606`:
    1. Grow the box by `buffer * largest side` on each side. 2. `step = (volume/nelements)^(1/3)`, `cells = ceil(side/step)`. 3. Local enclosure (8 corners in the local frame): `cells = max(ceil(cells*local_side/side - 1e-9), 1)`, `step = local_side/cells`. 4. Local corners of the model box grown by 0.3: origin and maximum are the componentwise min and max with the support; apply origin, then maximum, with the cell rules of `_structured_grid_3d.py:110-177`. The grid has `cells + 1` nodes.
    Mesh: `TetraSupport::from_grid(&grid, Order::P1|P2, frame)`; `Search::Cells { origin, nsteps_cells, step_vector }`; faces from `support.faces()`; P2 only: `quadrature` = 3 points per face at barycentric (1/6,1/6), (2/3,1/6), (1/6,2/3), weight 1/6 (private function).
    `specs/017-native-foliation-build/probes.md` has priority if it differs. Rules: `///` docs; clippy, fmt.

- [x] T010 [P] [US1] [M] Make the data rows and weights (plan D3, OP2, OP3).
  - Files: `packages/loop_model_core/src/instructions/rows.rs`
  - Needs: T008
  - Wave: 8
  - Done when: `cargo test --release --lib instructions::rows` in `packages/loop_model_core` passes, with unit tests for each family and each exclusion.
  - Context: From `PreparedData`, keep the row order. Families: value `(X,Y,Z,val,w)`, gradient `(...,gx,gy,gz,w)`, normal `(...,nx,ny,nz,w)`, tangent `(...,tx,ty,tz,w)`, interface `(X,Y,Z,interface,w)`, inequality `(X,Y,Z,l,u)`, pairs `(X,Y,Z,pair_id)` (`_geological_feature_builder.py:202-360`).
    All gradient rows become normal rows, always. Checks as `_validation.py:26-60` and `constraints.py`: NaN weight = 1.0; a row not finite is excluded; zero vector as in `specs/017-native-foliation-build/probes.md`. Return the excluded count.
    Local frame: `R (p - local_origin)`, `R v` (`RigidTransform`). Selections as `_native.py:384-533`: value `cpw*w`, gradient `gpw*w`, normal `(npw/3)*w`, tangent `tpw*w`; weight 0 or zero norm not selected; regularisation `dxy,dxz,dyz` divided by 4 (`:553-590`), border 1.0.
    More than 100 000 pair rows: `Instructions` error (no sample). Mesh method with interface or inequality: error that names the kind. FDI with no row in the grid, or no row at all: "no data".
    `try_reserve_exact`; failure = `CoreError::OutOfMemory`. Rules: `///` docs; clippy, fmt; layer check words of T006.
    Added during the build: for a mesh method (PLI), the Python job has empty selections and zero regularisation and border (see `tests/data/instructions/ex_fold_1_foliation.json`).
    Added during the build, priority over the text above: D3 step 3 (from T003): a weight that is not finite (NaN or infinity) is 1.0. A value, gradient, normal, tangent or interface row that is not finite is excluded. A row is in the inequality family only if `l` and `u` are not NaN, and in the pair family only if `pair_id` is not NaN; a row that is not a member is not an excluded row. A member row with a position that is not finite, or an infinite `l`, `u` or `pair_id`, or `l >= u`, gives an `Instructions` error. A vector with norm below 1e-14 (world frame) is excluded.

- [x] T011 [US1] [M] Assemble the job and add `Engine::instructions` (plan D2, D4).
  - Files: `packages/loop_model_core/src/instructions/mod.rs`, `packages/loop_model_core/src/api.rs`
  - Needs: T009, T010
  - Wave: 9
  - Done when: `cargo test --release --test instructions` in `packages/loop_model_core` passes (except `golden_p2_builds`).
  - Context: Settings and defaults: `interpolatortype` FDI; `nelements` 10000; `buffer` 0.2; `tol` `1e-10 * max(maximum - origin)`; `regularisation`, `cpw`, `npw`, `gpw`, `tpw`, `ipw` 1.0; `cgw` (mesh only) from `regularisation`, an explicit value wins (`_native.py:257-340`); `solver` `cg` or `native`; FDI `max_iter` = `10 * n_nodes`, mesh not set; `solver_kwargs.maxiter` wins. Ridge factor 1e-8. Error list: see plan D2; each is `Instructions { feature, reason }` with the setting name.
    Job: `target` = slot of the feature (`indices`; for a new feature the next free index, plan "Corrections"); `order`, `vector_order`, `orthogonal`, `equality` empty; `frame` from `RigidTransform::from_optional`; `warm_start` false; `data_restored` false; `feature: Some(FeatureShell { order: [], regions: [] })`. PLI/P2: placeholder `grid` and `mesh: Some(MeshJob)` with `fold: None`.
    Blocked: a foliation with a fault, cut, region, `frame` block or `fold` block, base of an unconformity event, or with a source that is blocked: `Blocked`. Not a foliation: `UnsupportedEvents`. Put the blocked rule in one `pub(crate)` function.
    Added during the build: for a mesh method (PLI), the Python job has empty selections and zero regularisation and border (see `tests/data/instructions/ex_fold_1_foliation.json`).
    Added during the build (probes of T005): `update` accepts new slot indices only if they are contiguous from `model().features.len()`: in one update give new features consecutive indices from that length, give no index to a blocked or unbuilt feature, and do not reuse the slot of a removed feature.
    Added during the build (T009): `support_geometry` and `mesh_job` give `ModelError::Core`; map each to `Instructions { feature, reason }` that names the setting. Also reject a `buffer` or `nelements` that is not finite, a negative `buffer` and `nelements <= 0` as `Instructions` errors.

- [x] T012 [P] [US1] [M] Test: update, groups, unit ids, evaluation and blocked report (FR-005, FR-007, SC-002).
  - Files: `packages/loop_model_core/tests/update_foliation.rs`
  - Needs: T006
  - Wave: 6
  - Done when: `cargo test --release --test update_foliation us1_` in `packages/loop_model_core` FAILS with the stubs, then passes after T014.
  - Context: Factory `loop_interpolation_core::StandardFactory`; no `JobSource`. Names start with `us1_`.
    First update builds each foliation that is not blocked; a second update builds nothing. `report.blocked`, `report.not_built_events`, `report.excluded_rows`.
    Groups: `group_mapping["Group_<i>"]`, else the feature `Group_<i>`; a missing feature gives id -1; unit `min` = `min_value` or 0, `max` = `max_value` or infinity; unit with no `id` is an error. A foliation that no group names is built and gives no id. A point outside the support has no value.
    `evaluate_feature` and `evaluate_gradients(feature, &points)`. With an unsupported event, `evaluate_ids` gives `UnsupportedEvents` with the names.
    SC-002: build `../../tests/model_golden/cases/an_flat_layers/recipe.yaml`; compare ids with the array `ids` of `reference.npz` (the grid and point order are in `tests/model_golden/measures.py`), for points farther than 1e-3 x largest box side from z = a unit boundary (from the column of the recipe). 100 % must agree. Read the npz with `zip` and `npyz`.

- [x] T013 [US1] [M] Make the stratigraphic groups from the recipe column (plan D5).
  - Files: `packages/loop_model_core/src/groups.rs`
  - Needs: T012
  - Wave: 7
  - Done when: `cargo test --release --lib groups` in `packages/loop_model_core` passes, with unit tests for two groups, a missing feature and a unit with no id.
  - Context: `column_groups(recipe, indices)`. Use the 016 group rule: `crate::edit::column_group_units(&ColumnEntry) -> Vec<(String, Vec<&UnitEntry>)>` (keys `Group_<i>`, top first). If it does not exist or is private, stop and report; do not copy the rule.
    Return the groups in reverse order (`_native_model.py:824-839`). Feature = `group_mapping["Group_<i>"]`, else the feature named `Group_<i>`; missing: `feature: None`, no units. Unit `min` = `min_value` or 0, `max` = `max_value` or infinity; no `id` is an error. `Group` and its unit type are in `src/model/`.
    Rules: `///` docs; clippy, fmt.

- [x] T014 [US1] [M] Build with the engine's own instructions in `update` (plan D5, D6).
  - Files: `packages/loop_model_core/src/api.rs`, `packages/loop_model_core/src/error.rs`, `packages/loop_model_core/tests/engine_update.rs`
  - Needs: T011, T013
  - Wave: 10
  - Done when: `cargo test --release --test update_foliation us1_`, `cargo test --release --test engine_update --test engine_callback --test engine_isolation --test golden_pli` and `cargo test --release --test instructions golden_p2_builds` pass in `packages/loop_model_core`.
  - Context: With a `JobSource`: NO change (no blocked slots set to None, no new groups, 016 stale rule). Without: build set = each foliation that is not blocked and is in `stale` or has no entry in `indices`; jobs from `make_job`. At load, `stale` has each foliation with no solved field. After success remove only built features from `stale`.
    Also: set each blocked slot, and each slot with no entry in `indices`, to None; set `Model::bounds`; make `Model::groups` with `column_groups`. With only column edits, make no job and prepare no data. `edit` adds only `NewSolve` features to `stale`.
    `evaluate_ids`: `UnsupportedEvents` when the definition has events that are not `Foliation` and there is no `JobSource`. `evaluate_gradients`: `Model::feature_gradients`, `scale` = largest box side.
    `UpdateReport.not_built_events`, `blocked`, `excluded_rows`. Remove `NoJobSource`; keep the `NoCallback` check before any build.
    `engine_update.rs`: `a_stale_feature_with_no_job_source_is_an_error` now expects `Instructions` for `other` ("no data"), snapshot and stale unchanged. The example recipe test now expects `Ok`, nothing built, `not_built_events` has the fault event, and `stale()` still `["fault"]`.
    Added during the build (probes of T005): `update` accepts new slot indices only if they are contiguous from `model().features.len()`: in one update give new features consecutive indices from that length, give no index to a blocked or unbuilt feature, and do not reuse the slot of a removed feature.
    Added during the build, priority over the build set above (plan D6): the build set also has each foliation that is not blocked and whose slot in `model().features` is None (a foliation that was blocked and is not blocked now can keep its `indices` entry); it is built in that slot.
    Added during the build (review of wave 7): give `column_groups` only the `indices` entries of features that have a field in the model. A group whose foliation is blocked or not built then has no feature (id -1); `evaluate_ids` must not fail for it.

**Checkpoint US1**: `cargo test --release --test instructions --test update_foliation us1_` and `golden_` pass.

## Phase 4: User story 2, edit and partial update (P1)

- [x] T015 [US2] [M] Test: partial update and undo (FR-008, FR-009, SC-003, SC-004).
  - Files: `packages/loop_model_core/tests/update_foliation.rs`
  - Needs: T012
  - Wave: 7
  - Done when: `cargo test --release --test update_foliation us2_` in `packages/loop_model_core` FAILS before T016, then passes after T016.
  - Context: Names start with `us2_`. Two independent foliations A and B; no `JobSource`.
    Data edit of A: `report.built == ["A"]`, values of B bit-equal; instructions of A equal those of a new engine of the saved edited recipe. Unit value edits: nothing built, new ids. Added foliation: only it is built. Removed foliation of a group: its points have id -1. Box edit: both built. Removed last cut: the foliation is built.
    A blocked foliation is not a failure and has no values, also if it was built before.
    Failures, each undoes all pending edits and names the feature: bad setting, no data, `solver_kwargs.maxiter: 1` (`NoConvergence`). After the failure: `definition()` equals the clone of the last success, values equal, and a feature that a pending edit removed can be evaluated again.
    SC-004: `us2_unit_edit_is_fast`, `#[ignore]`, release: time `update` after a unit value edit, print it, assert < 10 ms. Reference computer: Apple M2 Pro. Also assert in a normal test that it solves 0 features.

- [x] T016 [US2] [M] Keep the committed definition and undo on failure (plan D6).
  - Files: `packages/loop_model_core/src/api.rs`
  - Needs: T014, T015
  - Wave: 11
  - Done when: `cargo test --release --test update_foliation` (also `-- --ignored us2_unit_edit_is_fast`) and `cargo test --release --test engine_update` pass in `packages/loop_model_core`.
  - Context: `Engine` adds `committed: Definition` (at load: the loaded one), `edited: BTreeSet<String>` (names that pending edits added to `stale`), and a copy of `indices` and `revisions` of the last success. "Pending edits" = `definition != committed`.
    A build report with `converged: false` is a failure: `ModelError::NoConvergence { feature }`.
    On any error of `update`, if edits are pending: `definition = committed.clone()`, remove `edited` from `stale`, restore `indices` and `revisions`, compute `order` and `needs` again. The snapshot does not change. A mark of `mark_changed` stays.
    On success: `committed = definition.clone()`, clear `edited`, save the copies. `built` names each solved feature.
    An error of `update` names the feature (map a build or core error to it). Rules: `///` docs; clippy, fmt.
    Added during the build (review of wave 10), priority over the text above:
    - `mark_changed` removes the marked names from `edited`, so the mark stays after an undo.
    - `edited` has only the names that `edit` newly put into `stale`. A foliation that was stale before (at load, or marked) stays stale.
    - `edit` also removes a removed feature from `stale`: the undo gives back a stale mark that it had before.
    - Keep external features that `add_external_feature` added after the last success (their revisions, order and needs). If one depends on a feature that the undo removes, no later call may panic or fail because of it; report what you did.
    - Each error exit of `update` undoes (also `NoCallback`, the job source, `make_job`, `build_features`, `BoundingBox::new`, `column_groups`) and names the feature where one is known. Do all checks before any change of `self`.
    - `NoConvergence` applies only when the engine makes the jobs (no `JobSource`); take the name from `BuildReport.name`.
    - "Pending edits" is `definition != committed`: make sure that a recipe with a NaN value does not look pending for ever (T021 refuses to save then). Test it.

**Checkpoint US2**: `cargo test --release --test update_foliation` passes.

## Phase 5: User story 3, save the built model (P2)

- [x] T017 [P] [US3] [M] Add `FieldSupport` and a writer stub (plan D7).
  - Files: `packages/loop_model_core/src/fields_file.rs`, `packages/loop_model_core/src/load.rs`, `packages/loop_model_core/src/lib.rs`, `packages/loop_model_core/tests/fields_file.rs`
  - Needs: T006
  - Wave: 6
  - Done when: `cargo test --release --test fields_file --test recipe_digest` passes in `packages/loop_model_core`.
  - Context: `pub enum FieldSupport { Grid(FieldGrid), Tet(FieldGrid), P2 { support_json: String } }`; `pub struct SolvedField { pub name: String, pub support: FieldSupport, pub values: Vec<f64> }` (replaces the field `grid`).
    `pub fn write_solved_fields(path: &Path, digest: &str, fields: &[SolvedField]) -> Result<(), ModelError>`: stub that returns an error.
    The reader behaves as now (grid only) and returns `FieldSupport::Grid`. `load.rs` `grid_field` reads the grid from the support.
    `tests/fields_file.rs`: change `f.grid.x` to a match on `FieldSupport::Grid`; no other expectation changes. Re-export in `lib.rs`.

- [x] T018 [US3] [M] Test: write, read, save and load solved fields (FR-010, SC-005, story 3).
  - Files: `packages/loop_model_core/tests/solved_fields.rs`, `packages/loop_model_core/tests/fields_file.rs`
  - Needs: T005, T017
  - Wave: 7
  - Done when: `cargo test --release --test solved_fields --test fields_file` in `packages/loop_model_core` FAILS (probe tests pass), then passes after T021.
  - Context: Keep the `probe_` tests. Round trip of `write_solved_fields` / `load_solved_fields` for `Grid`, `Tet` (`support_type` "TetMesh") and `P2` ("P2UnstructuredTetMesh", `support_json`).
    `save_with_fields` for 1 FDI, 1 PLI, 1 P2 model (`StandardFactory`): load gives no stale foliation and no solve (a factory that panics), equal unit ids, values within `1e-8 * largest box side`, groups present.
    Refusals before any file changes: pending edits or a stale foliation that is not blocked = `PendingEdits` (text says to update first); a blocked foliation = `Blocked { features }`; an unsupported event with no blocked foliation = `UnsupportedEvents`. `engine.save` of the definition still succeeds.
    In `fields_file.rs`, `other_support_type_is_an_error` keeps an unknown type as an error; change only the expected text.

- [x] T019 [US3] [M] Write and read solved fields of the three supports (plan D7).
  - Files: `packages/loop_model_core/src/fields_file.rs`
  - Needs: T018
  - Wave: 8
  - Done when: `cargo test --release --test fields_file` and the round-trip tests of `--test solved_fields` (filter `file_`) pass in `packages/loop_model_core`.
  - Context: Format of `_recipe_io.py:194-259`: zip (deflate); `__metadata__.npy` = 0-d UTF-32LE string of JSON `schema "LoopStructural.SolvedFields"`, `version 1`, `recipe_sha256`, `fields`, `folds {}`; `<name>.npy` float64.
    `Grid`/`Tet` info: `support_type`, `origin`, `step_vector`, `nsteps` (node counts), `rotation_xy`, `dof`. P2: `support_type`, `support_json`, `dof`; keys of `to_dict` (`_3d_p2_tetra.py`); see `probes.md` for the `type` number, optional keys and `rotation_xy` of an unrotated support.
    Write the metadata npy by hand (short header + UTF-32LE); `npyz` for numbers. No new dependency. Keep the size limits of the reader (`METADATA_CAP`, `MAX_NODES`) for the new types: the file is not trusted.
    Rules: `///` docs; clippy, fmt.
    The round-trip tests of T018 start with `file_`.
    Added during the build (probes of T005): A P2 field that has `Search::Buckets` is written with no `origin`, `step_vector` or `nsteps_cells` (the bucket grid is not the mesh grid); with `Search::Cells` write them. The grid keys are optional for the reader.

- [x] T020 [US3] [M] Load mesh fields and make the groups on load (plan D7).
  - Files: `packages/loop_model_core/src/load.rs`
  - Needs: T013, T019
  - Wave: 9
  - Done when: `cargo test --release --test recipe_digest --test fields_file --test engine_update` and `cargo test --release --lib load` pass in `packages/loop_model_core`, with a unit test that loads a `Tet` and a `P2` field of a foliation.
  - Context: `model_from_fields`: accept `FieldSupport::Tet` (support from `TetraSupport::from_grid`, P1, `Search::Cells`) and `P2` (support from the explicit arrays of `support_json`, as the probe `tests/solved_fields.rs` `probe_` does). Set `model.groups = Arc::new(column_groups(recipe, &indices)?)`.
    A loaded field is not stale; a foliation with no field is stale. Blocked foliations and non-foliations stay as before.
    A bad `support_json` is `ModelError::Recipe`, never a panic. Rules: `///` docs; clippy, fmt; layer check.
    Added during the build (probes of T005): For a P2 field, make the support from `nodes` and `elements` with neighbours `None` (the Python neighbour order differs and is rejected), and always search with `Search::Buckets` made in `load.rs` (the grid keys are optional; see `python_buckets` in `tests/solved_fields.rs`). A `-1` neighbour is `NO_NEIGHBOUR`.

- [ ] T021 [US3] [M] Add `Engine::save_with_fields` (plan D7, OP4).
  - Files: `packages/loop_model_core/src/api.rs`
  - Needs: T016, T020
  - Wave: 12
  - Done when: `cargo test --release --test solved_fields --test fields_file` passes in `packages/loop_model_core`.
  - Context: First all checks, before any file changes: `PendingEdits` when `definition != committed` or a foliation that is not blocked is stale; `Blocked { features }` when a foliation is blocked; `UnsupportedEvents` when the definition has an event that is not a foliation.
    Then the 016 `save(path)` (it removes the old fields file), then the digest of the recipe text that was written (`recipe_digest(text, json)`), then write `<stem>.fields.npz` to a temporary file and rename it. If the fields write fails, the definition stays saved with no fields file.
    The node values and geometry come from `model.features[indices[name]]`. If they are not readable without a change of `src/mesh/` or `src/model/`, stop and report.
    Rules: `///` docs; clippy, fmt.
    Added during the build (probes of T005): A P2 field that has `Search::Buckets` is written with no `origin`, `step_vector` or `nsteps_cells` (the bucket grid is not the mesh grid); with `Search::Cells` write them. The grid keys are optional for the reader.
    Added during the build (review of wave 8): `write_solved_fields` copies `support_json` unchanged, so this task makes its content: the `to_dict` keys of the Python P2 support with `type` 11 (`probes.md` section 4), `nodes`, `elements`, `neighbours` (-1 for none), and the grid keys only with `Search::Cells`. Python rejects a dict with no `type`.

- [ ] T022 [US3] [M] Check that Python loads the saved FDI and PLI models (SC-005).
  - Files: `packages/loop_model_core/examples/build_recipe.rs`, `packages/loop_model_core/Cargo.toml`, `tests/native/test_instruction_fixtures.py`
  - Needs: T002, T021
  - Wave: 13
  - Done when: `pytest tests/native/test_instruction_fixtures.py` passes and the new tests run (do not skip). If Python cannot load a saved model or the values differ, STOP and report.
  - Context: Example `build_recipe INPUT OUTPUT`: `Engine::from_recipe_file` with `solved_fields: false` and `loop_interpolation_core::StandardFactory`, `update`, `save_with_fields`; exit code 2 on an error. `[[example]]` with `required-features = ["recipe"]`.
    Python: for `an_flat_layers` (FDI) and `ex_fold_1_foliation` (PLI): run `cargo run --release -p loop-model-core --example build_recipe`, `GeologicalModel.load_recipe(out)`, no solve; compare values at fixed points with a run of the example's engine values written to JSON (print them as a second output file `<OUTPUT>.values.json`), within `1e-8 * largest box side`.
    Skip only with no cargo. Rules: numpy docstrings, type hints, py39, `black`.

**Checkpoint US3**: `cargo test --release --test solved_fields` and the pytest file pass.

## Phase 6: Finish

- [ ] T023 [P] [Finish] [S] Run the new pytest file in CI.
  - Files: `.github/workflows/native.yml`
  - Needs: T022
  - Wave: 14
  - Done when: `python -I -c "import yaml; yaml.safe_load(open('.github/workflows/native.yml'))"` exits 0 and the file has the new command.
  - Context: Job `wheel`, step "Install, build and test", after the 016 line `python -m pytest tests/native/test_recipe_model_fixtures.py -q`, add `python -m pytest tests/native/test_instruction_fixtures.py -q`. Change nothing else.

- [ ] T024 [P] [Finish] [S] Record the stage status in `ROADMAP.md`.
  - Files: `ROADMAP.md`
  - Needs: T022
  - Wave: 14
  - Done when: `git diff ROADMAP.md` shows only the 017 status of the Rust-only workflow sequence as "built".
  - Context: In the sequence of specs 016, 017 and later, change the status of 017: foliation instructions (FDI, PLI, P2), build, unit ids, partial update, undo and solved fields are in `loop-model-core`; faults, folds and unconformities are later specs. Simplified Technical English.

- [ ] T025 [Finish] [M] Run the final checks and write `verification.md`.
  - Files: `specs/017-native-foliation-build/verification.md`
  - Needs: T023, T024
  - Wave: 15
  - Done when: `verification.md` lists each command with its result and each FR and SC with its test, and there is no new failure against `baseline.md`.
  - Context: From the repository root: `cargo fmt --all --check`; `cargo clippy --workspace --all-targets -- -D warnings` (also `--features parallel`); `cargo test --workspace --release` (also `--features parallel`); `cargo test -p loop-model-core --release --test update_foliation -- --ignored us2_unit_edit_is_fast` (report the time and the computer); `cargo test -p loop-model-core --release --test instructions -- --ignored rules_million_rows`; `python3 packages/loop_common_core/tools/check_layers.py`; `ruff check LoopStructural packages`; `black --check` on the new Python files; `pytest`; `pytest -m golden_slow`; the `evaluate_recipe` example on `tests/native/data/example.recipe.yaml`.
    Pass rule: no new failed test and no new ruff error. Say what was not run and what a test does not check. Change no code.

## Wave table

| Wave | Tasks | Tier [S] | Tier [M] |
|---|---|---|---|
| 1 | T001 | 0 | 1 |
| 2 | T002, T004 | 0 | 2 |
| 3 | T003 | 0 | 1 |
| 4 | T005 | 0 | 1 |
| 5 | T006 | 0 | 1 |
| 6 | T007, T012, T017 | 0 | 3 |
| 7 | T008, T013, T015, T018 | 0 | 4 |
| 8 | T009, T010, T019 | 0 | 3 |
| 9 | T011, T020 | 0 | 2 |
| 10 | T014 | 0 | 1 |
| 11 | T016 | 0 | 1 |
| 12 | T021 | 0 | 1 |
| 13 | T022 | 0 | 1 |
| 14 | T023, T024 | 2 | 0 |
| 15 | T025 | 0 | 1 |

## Critical path

T001 -> T002 -> T003 -> T005 -> T006 -> T007 -> T008 -> T009 -> T011 -> T014 -> T016 -> T021 -> T022 -> T023 -> T025

## Dependencies

- All tasks need spec 016. T001 first.
- Checks of the assumptions: T002 -> T003 -> T005; T004. Then the stubs T006.
- Instructions: T007 -> T008 -> (T009, T010) -> T011.
- Update: T012 -> T013 -> T014 -> T016; tests T012 -> T015.
- Solved fields: T017 -> T018 -> T019 -> T020 -> T021 -> T022.
- Finish: T023, T024 -> T025.
