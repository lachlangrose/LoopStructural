# Tasks: Build PLI and P2 fault frames in the Rust engine

**Input**: `specs/021-native-mesh-fault-frames/` (`spec.md`, `plan.md`)
**Prerequisites**: `plan.md` (required), `spec.md`, specs 013 to 020 and 019 built (branch `feat/019-native-fault`)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Orchestrator notes

- Run this file with the spec-orchestrator skill. It has the rules for the
  worktree, the sub agents, the checks and the commits.
- Waves: 12. Tiers: [S] = simple model, [M] = standard model.
- Do not start a task with "Blocked by".
- Build branch: `feat/021-native-mesh-fault-frames`, made from
  `feat/019-native-fault` (stacked specs: each spec branch starts from the
  previous spec branch). If the 021 documents on `docs/021-028-specs` are newer
  than on the build branch, take the newer files.
- Build commands: this repository has no cargo lock script and its `AGENTS.md`
  has no cargo rule. Use `.dev-tools/project.json`: run in the package folder
  `cargo check --all-targets`, `cargo test --release`, `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`. Run one cargo command at a time.
  From the repository root: `python3 packages/loop_common_core/tools/check_layers.py`,
  `pytest`, `ruff check LoopStructural packages`, `black --check <files>`.
- Known failures can exist on the base. The rule is "no new failure". T001
  records the base.
- Open points: OP1 to OP4 have recommended defaults (`plan.md`). No task is
  blocked. If the maintainer writes a different answer in "Answers", change the
  affected task (OP1: T016; OP2: T007; OP3: T012, T018; OP4: T004) before it
  starts.
- Tolerance rule (spec Risks): if a comparison with Python fails, do not change
  a tolerance. Measure, report the numbers and ask the maintainer.
- A task that finds a "Not verified" item of the plan to be false stops and
  reports.
- Hot files: `tests/update_mesh_fault.rs` (T005, T017, T019, T020, T021),
  `src/instructions/frame.rs` (T010, T011, T012) and
  `src/instructions/mod.rs` (T002, T004, T007, T010) are chains.

## Phase 1: Setup

- [x] T001 [Setup] [M] Record the test results of the base before the first change.
  - Files: `specs/021-native-mesh-fault-frames/baseline.md`
  - Needs: none
  - Wave: 1
  - Done when: `baseline.md` has the commit hash, the cargo test counts of `packages/loop_model_core` (also with `--features parallel`), the ruff error count, the layer check result, and the names of the failed tests of `pytest` and `pytest -m golden_slow`.
  - Context: Run in `packages/loop_model_core`: `cargo test --release`, `cargo test --release --features parallel`. From the repository root: `python3 packages/loop_common_core/tools/check_layers.py`, `ruff check LoopStructural packages`, `pytest`, `pytest -m golden_slow`.
    Compare with `specs/019-native-fault/verification.md`. Some golden values change from run to run: record names.
    Also record the result of each fault golden test of spec 019 by name (SC-011 compares with it at the end). If the Rust tests or the layer check fail, stop and report. Change no code.

## Phase 2: Stage S1, one settings check (US4)

- [x] T002 [Found] [M] Add `instructions/settings.rs` with the types and failing stubs.
  - Files: `packages/loop_model_core/src/instructions/settings.rs`, `packages/loop_model_core/src/instructions/mod.rs`, `packages/loop_model_core/src/instructions/rows.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo check --all-targets` passes in `packages/loop_model_core`.
  - Context: `pub(crate) struct SharedSettings<'a> { method: InterpolatorType, cgw, cpw, npw, gpw, tpw, ipw: Option<f64>, regularisation: &'a [f64], tol, nelements, buffer: Option<f64>, solver: Option<&'a str>, solver_kwargs: Option<&'a SolverKwargs>, position_tolerance: bool, model_position_tolerance: bool }` (Debug, Clone, Copy; all fields `pub`).
    `pub(crate) struct CheckedSettings { order: Option<Order>, weights: DataWeights, cgw: Option<f64>, regularisation: Vec<f64>, nelements: f64, buffer: f64 }` (Debug, Clone, PartialEq).
    `pub(crate) fn check_shared(feature: &str, s: &SharedSettings) -> Result<CheckedSettings, ModelError>` and `pub(crate) fn solve_settings(kwargs: Option<&SolverKwargs>, tol: Option<f64>, bbox: &BoundingBoxEntry, order: Option<Order>, nodes: usize) -> Vec<(String, SettingValue)>`: bodies `todo!()` with a `///` doc each.
    `mod.rs`: `mod settings;`. Move `mesh_order` into `settings.rs` as `pub(crate) fn mesh_order` and import it in `mod.rs`. `rows.rs`: `DataWeights` gets `#[derive(Debug, Clone, Copy, PartialEq)]` (keep the present derives).
    Do not change `make_job` or `fault_instructions` yet. Rules: `///` docs; `#[allow(dead_code)]` only on the stubs; clippy, fmt.

- [x] T003 [P] [US4] [M] Test: an FDI fault and an FDI foliation get the same check of each shared setting (FR-010, FR-011, SC-010 FDI part).
  - Files: `packages/loop_model_core/tests/instructions_settings.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo test --release --test instructions_settings fdi_` in `packages/loop_model_core` FAILS before T004, then passes after T004.
  - Context: One recipe (version 3, inline data) with 1 foliation `a` (values) and 1 fault `f` (value 0 rows of coordinate 0, a normal row). Give each row of the table to both, as `settings` keys: `nelements` 0, -5, `.nan`; `buffer` -0.1, `.inf`; `cpw`, `npw`, `gpw`, `tpw`, `ipw`, `tol` `.nan`; `regularisation` `.nan` (fault: scalar and `[1, .nan, 1]`); `solver: lu`; `position_tolerance: 1`; model `position_tolerance`; `solver_kwargs` `{maxiter: 7, rtol: 1e-5, atol: 1e-6}`; no settings.
    Compare `Model::instructions("a")` with `Model::fault_instructions("f")`: both `Err(ModelError::Instructions { reason, .. })` with the same `reason`, or both `Ok` with the same `inputs.settings` (fault: each of the 3 jobs).
    Expected texts (foliation rule): "the setting {name} = {v} is not valid", "the setting {name} is not supported", "the setting solver = lu is not valid". Default `max_iter` for FDI is `10 * grid nodes` (grids differ, so compare only names and the `tol`, `rtol`, `atol` values for that row).
    YAML is needed for `.nan`: use the parse helpers of `tests/instructions.rs`. Test names start with `fdi_`.

- [x] T004 [US4] [M] Implement `check_shared` and `solve_settings`, and use them in `make_job` and `fault_instructions` (plan D1).
  - Files: `packages/loop_model_core/src/instructions/settings.rs`, `packages/loop_model_core/src/instructions/mod.rs`, `packages/loop_model_core/src/instructions/fault.rs`
  - Needs: T002, T003
  - Wave: 3
  - Done when: `cargo test --release` passes in `packages/loop_model_core` (all of `instructions`, `instructions_fault`, `update_fault`, `update_foliation`, `unconformity` with no change of an expected value), and `cargo test --release --test instructions_settings fdi_` passes.
  - Context: Check order and texts = `make_job` of today (`mod.rs:236-284`): method (`mesh_order`, "the method {name} is not supported"); not supported (`cgw` with FDI, `ipw` with a mesh, `position_tolerance`, `position_tolerance of the model`); solver; weights `cpw`, `npw`, `gpw`, `tpw`, `ipw` finite, `cgw` finite and not negative, each `regularisation` value finite and not negative for a mesh with no `cgw`, `tol` finite; then `nelements` (finite, > 0) and `buffer` (finite, >= 0). Defaults: weights 1.0, regularisation 1.0, nelements 10000, buffer 0.2.
    `solve_settings`: `max_iter` = `maxiter`, else `10 * nodes` for FDI and P2, else none (PLI); `tol` = recipe, else `1e-10 *` largest side of the box; `rtol`, `atol` if given; order max_iter, tol, rtol, atol.
    `make_job`: replace lines 236-284 and 337-355 with the 2 calls. `fault_instructions`: replace `fault.rs:668-727` and `:813-833` with `check_shared` (regularisation `[v; 3]`, `cgw: None`) and `solve_settings(.., None, grid nodes)`. Keep the fault-only checks: `w1`, `w2`, `w3`, the 2 anisotropy weights (finite), `step >= 1`, `steps`, and `orthogonal_sample_rule` refused ("the setting orthogonal_sample_rule is not supported"). Until T016, a fault with PLI or P2 keeps "the setting interpolatortype = {method:?} is not supported for fault {fault}".
    A foliation result must not change (FR-011). Rules: `///` docs; clippy, fmt.

## Phase 3: Stage S2, frame fields on a mesh, build time, frame query

- [x] T005 [P] [US1] [M] Test: `UpdateReport::build_seconds` and `Model::evaluate_fault_frame` for an FDI fault (FR-015, FR-006).
  - Files: `packages/loop_model_core/tests/update_mesh_fault.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo test --release --test update_mesh_fault s2_` in `packages/loop_model_core` FAILS (does not compile) before T006, then passes after T006.
  - Context: New file. Copy the helpers `options`, `engine`, `built`, `fault`, `fault_at`, `layered` of `tests/update_fault.rs` (they make version 3 recipes).
    `s2_build_seconds_has_each_fault_coordinate`: a model with 1 fault `f` and 1 faulted foliation; after `update`, `report.build_seconds` has `f__0`, `f__1`, `f__2` and the foliation name, each with a finite time >= 0.
    `s2_frame_coordinate_0_is_the_fault_feature`: `evaluate_fault_frame("f", 0, pts)` equals `evaluate_feature("f", pts)` (NaN equals NaN); coordinates 1 and 2 give finite values inside the support and NaN far outside.
    `s2_frame_query_errors`: unknown name gives `UnknownFeature`; a foliation name gives `UnknownFeature`; coordinate 3 gives `UnknownFeature` with name `f__3`; a fault before `update` gives the not-built error (as `evaluate_fault_displacement`).
    Signature: `pub fn evaluate_fault_frame(&self, fault: &str, coordinate: usize, points: &[f64]) -> Result<Vec<f64>, ModelError>`; field `pub build_seconds: Vec<(String, f64)>`.

- [x] T006 [US1] [M] Add `UpdateReport::build_seconds` and `Model::evaluate_fault_frame` (plan D3).
  - Files: `packages/loop_model_core/src/api.rs`
  - Needs: T005
  - Wave: 3
  - Done when: `cargo test --release --test update_mesh_fault s2_` passes in `packages/loop_model_core`, and `cargo test --release` passes.
  - Context: `UpdateReport`: new field `/// For each solved job, its name and its build time in seconds, in build order.` `pub build_seconds: Vec<(String, f64)>` (update each struct literal and `Default` use).
    `Model::solve`: for each `BuildReport` `r` push `(r.name.clone(), r.seconds)` before the map to `SolveReport`.
    `evaluate_fault_frame`: the checks of `evaluate_fault_displacement` (same order and errors); a coordinate > 2 gives `ModelError::UnknownFeature { name: format!("{fault}__{coordinate}") }`; `let pts = to_points(points, fault)?;` then `self.run(|| chain.frame_value_batch(index, coordinate, &pts, &sides, &restored, self.threads))` with `sides = vec![Side::Free; n]`, `restored = vec![false; n]`, `n = chain.faults.len()`.
    Rules: `///` docs; clippy, fmt.

- [x] T007 [Found] [M] Change `Fault::frame` to `[SupportField; 3]` and all its users (plan D2, OP2).
  - Files: `packages/loop_model_core/src/fault/mod.rs`, `packages/loop_model_core/src/fault/restore.rs`, `packages/loop_model_core/src/mesh/field.rs`, `packages/loop_model_core/src/model/build.rs`, `packages/loop_model_core/src/model/fold.rs`, `packages/loop_model_core/src/extents.rs`, `packages/loop_model_core/src/instructions/mod.rs`, `packages/loop_model_core/src/api.rs`, `packages/loop_model_core/src/load.rs`, `packages/loop_model_core_py/src/lib.rs`, `packages/loop_model_core/tests/fault_gradient.rs`, `packages/loop_model_core/tests/fault_grid_field.rs`, `packages/loop_model_core/tests/fault_restore.rs`, `packages/loop_model_core/tests/fold_build.rs`, `packages/loop_model_core/tests/grid_field_frame.rs`, `packages/loop_model_core/tests/model_build.rs`, `packages/loop_model_core/tests/model_eval.rs`, `packages/loop_model_core/tests/unit_lookup.rs`
  - Needs: T004, T006
  - Wave: 4
  - Done when: `cargo test --release` and `cargo test --release --features parallel` pass in `packages/loop_model_core` with no change of an expected value, and `cargo check --all-targets` passes in `packages/loop_model_core_py`.
  - Context: `fault/mod.rs`: `pub frame: [SupportField; 3]` (`crate::mesh::field::SupportField`). `mesh/field.rs`: `impl From<GridField> for SupportField` gives `SupportField::Grid`.
    `restore.rs`: read the frame with `FieldEval::value` and `FieldEval::gradient` (import the trait); the behaviour of a grid does not change.
    `model/build.rs`: `frames: HashMap<usize, [Option<SupportField>; 3]>`; the grid member result goes in as `SupportField::Grid(grid_field)`; the previous field of a `FaultMember` is the old frame member only if it is `SupportField::Grid` (match), then `same_grid` as now.
    `api.rs`: the slot feature of a fault is `model.chain.faults[index].frame[0].clone()`; `solved_fields` uses `frame.clone()` (no `SupportField::Grid(..)` wrap); `fault.frame[0].value(p)` uses `FieldEval`.
    `load.rs`: wrap the loaded grids with `.into()` (meshes come in T022).
    Each `Fault { frame: [a, b, c], .. }` literal: `frame: [a.into(), b.into(), c.into()]`. A test that reads `frame[k].values` matches `SupportField::Grid(g)` first.
    Python binding: wrap its `GridField` members with `.into()`. Rules: `///` docs; clippy, fmt. Do not change a test expectation.

## Phase 4: Stage S3, mesh frame and mesh fault instructions (US1)

- [x] T008 [P] [US1] [M] Write the Python instruction references of the 8 mesh fault cases and the `gauss4` cases (SC-001, SC-012).
  - Files: `tests/native/make_mesh_fault_fixtures.py`, `tests/native/test_mesh_fault_fixtures.py`, `packages/loop_model_core/tests/data/mesh_faults/`
  - Needs: T001
  - Wave: 2
  - Done when: `pytest tests/native/test_mesh_fault_fixtures.py` passes (not skipped) and `tests/data/mesh_faults/` has one `<case>__<fault>__<method>.json` for each fault of the 8 cases and for `an_fault_throw__fault__PLI_gauss4` and `__P2_gauss4`. Report the Python support numbers (OP1) and the element order check in the task result.
  - Context: `MESH_CASES = ["an_fault_throw", "an_fault_tip", "ex_fault_1_fault_only", "ex_basic_7_fault_parameters_a"]`, `METHODS = ("PLI", "P2")`. Import helpers of `make_instruction_fixtures.py` (same folder). Copy the version 2 `recipe.yaml`, set `interpolatortype` of each fault to the method, build with the Python path (no native build).
    Before the build, wrap `add_gradient_orthogonal_constraints` of the P1 and P2 interpolator classes (`packages/loop_interpolation/src/loop_interpolation/_p1interpolator.py`, `_p2interpolator.py`) to record `name`, `points`, `vectors`, `w` of each call (local points).
    JSON keys: `feature`, `method`, `geometry` (as the spec 019 fault files), `support` (`origin`, `step`, `cells`, `n_nodes`, `n_elements`, `nodes`: nodes 0, n/2, n-1, all local), `barycentres` (first 10 elements), `jobs` (3 items: `coordinate`, `value`, `gradient`, `normal`, `tangent` tables in the local frame from the interpolator getters, `orthogonal`: list of `{reference, points, weight}`), `order`, `sample_rule`.
    Write nothing for a file that exists, unless `--force`. If Python fails for a case, write `<case>__<method>.failed.json` with the error and go on.
    The test: keys and sizes of each file; a new run of `an_fault_throw` PLI gives the same numbers within 1e-12. Rules: numpy docstrings, type hints, py39, `black`.

- [x] T009 [US1] [M] Write the Python solved references of the 8 mesh fault cases (SC-002, SC-003, SC-004).
  - Files: `tests/native/make_mesh_fault_fixtures.py`, `tests/native/test_mesh_fault_fixtures.py`, `packages/loop_model_core/tests/data/mesh_faults/`
  - Needs: T008
  - Wave: 3
  - Done when: `pytest tests/native/test_mesh_fault_fixtures.py` passes and there is one `<case>__<method>.npz` or `.failed.json` for each of the 8 cases. Report each failed case.
  - Context: For each built case: `points::<fault>` = cell centres of a (20, 20, 10) grid in the world box of the Python support of the fault, x slowest; `frame::<fault>::<c>` = `model[fault][c].evaluate_value(points)` for c in 0, 1, 2; `model_points` = cell centres of a (20, 20, 10) grid in the model box, x slowest; `displacement::<fault>` = `model[fault].evaluate_displacement(model_points)` (model units, spec 019 OP1); for `an_fault_throw`, `an_fault_tip`, `ex_basic_7_fault_parameters_a` also `ids` = `model.evaluate_model(model_points)`.
    Reuse the built model of T008 in the same run (one solve for each case and method). Some values must be finite and some displacement not 0; else report.
    The test: the arrays exist, their sizes agree, and the finite count is > 0. Rules: numpy docstrings, type hints, py39, `black`.

- [x] T010 [Found] [M] Add `instructions/frame.rs` with the types and failing stubs (plan D4).
  - Files: `packages/loop_model_core/src/instructions/frame.rs`, `packages/loop_model_core/src/instructions/mod.rs`
  - Needs: T007
  - Wave: 5
  - Done when: `cargo check --all-targets` passes in `packages/loop_model_core`.
  - Context: `pub(crate) struct FrameOrthogonality { w1, w2, w3: f64, step: usize, sample_rule: Option<crate::recipe::SampleRule>, scale: f64 }` (Debug, Clone, Copy, PartialEq; fields `pub`).
    `pub(crate) struct MeshFrame { support: Arc<TetraSupport>, extra: MeshExtra, orthogonal: [Vec<Orthogonal>; 3] }` (Debug, Clone; fields `pub`).
    Stubs (`todo!()`, `///` doc each): `pub(crate) fn frame_pairs(has_data: [bool; 3], w: &FrameOrthogonality) -> [Vec<(usize, f64)>; 3]`; `pub(crate) fn element_samples(support: &TetraSupport, step: usize, rule: Option<SampleRule>) -> (Vec<f64>, f64)`; `pub(crate) fn mesh_frame(grid: &StructuredGrid3D, order: Order, frame: Option<RigidTransform>, has_data: [bool; 3], settings: &FrameOrthogonality, reference: impl Fn(usize) -> Reference) -> Result<MeshFrame, ModelError>`.
    `mod.rs`: `mod frame;`. The module reads no fault type. Rules: `#[allow(dead_code)]` only on the stubs; clippy, fmt.

- [x] T011 [US1] [S] Test: `frame_pairs` and `element_samples` (FR-003, FR-017).
  - Files: `packages/loop_model_core/src/instructions/frame.rs`
  - Needs: T010
  - Wave: 6
  - Done when: `cargo test --release --lib instructions::frame` in `packages/loop_model_core` FAILS before T012, then passes after T012.
  - Context: Add `#[cfg(test)] mod tests` in `frame.rs`. `frame_pairs` table (w1 = 1, w2 = 2, w3 = 3): `[t, t, t]` gives `[[], [(0, 1.0), (2, 3.0)], [(0, 2.0)]]`; `[t, t, f]` gives `[[], [(0, 1.0)], []]`; `[t, f, t]` gives `[[], [], [(0, 2.0)]]`; w1 = 0 with `[t, t, t]` gives `[[], [(2, 3.0)], [(0, 2.0)]]`.
    `element_samples` on `TetraSupport::from_grid(&StructuredGrid3D::new([0.0; 3], [3; 3], [1.0; 3]), Order::P1, None)` (8 cells, 40 elements): step 1, `None`: 40 points, each the mean of the 4 corners of its element, factor 1.0; step 10: elements 0, 10, 20, 30; `Some(Centroid)`: as `None`; `Some(Gauss4)`, step 10: 16 points, grouped by element, point i = `0.5854101966249685 * corner_i + 0.1381966011250105 * (sum of the other 3 corners)`, factor 0.5. Same for `Order::P2` (corners are the first 4 nodes of an element).
    Values within 1e-12.

- [x] T012 [US1] [M] Implement `frame_pairs`, `element_samples` and `mesh_frame` (plan D4, OP3).
  - Files: `packages/loop_model_core/src/instructions/frame.rs`
  - Needs: T011
  - Wave: 7
  - Done when: `cargo test --release --lib instructions::frame` passes in `packages/loop_model_core`.
  - Context: `frame_pairs`: coordinate 2 against 0 with `w2` if `has_data[2] && w2 != 0`; coordinate 1 against 0 with `w1` if `has_data[1] && w1 != 0`, and against 2 with `w3` if `has_data[1] && has_data[2] && w3 != 0`; coordinate 0 none.
    `element_samples`: elements `(0..n).step_by(step)`; local points (the support nodes are local); `None` and `Centroid`: the barycentre of the 4 corners, factor 1.0; `Gauss4`: 4 points per element, in corner order, factor 0.5 (`sqrt(0.25)`).
    `mesh_frame`: `support::mesh_job(grid, order, frame, placeholder MeshWeights)`; keep `support` and `extra`; for each pair `(r, w)` of coordinate `c`: `Orthogonal { reference: reference(r), points, weight: w * factor, scale: settings.scale }` with the points of `element_samples(&support, settings.step, settings.sample_rule)`.
    Do not change `fault.rs` (T016 uses `frame_pairs` there). Rules: `///` docs; clippy, fmt.

- [x] T013 [P] [US1] [M] Test: the mesh fault instructions equal the Python references (SC-001, SC-012, SC-017, FR-003, FR-005).
  - Files: `packages/loop_model_core/tests/instructions_mesh_fault.rs`
  - Needs: T008
  - Wave: 3
  - Done when: `cargo test --release --test instructions_mesh_fault` in `packages/loop_model_core` FAILS before T016, then passes after T016.
  - Context: Load each golden recipe with `tests/common/v3.rs::v3_recipe`, set the fault `interpolatortype` to the method, and call `Model::fault_instructions(fault)`. For each `<case>__<fault>__<method>.json`: each job has `mesh: Some(..)`, the 3 jobs share one support (`Arc::ptr_eq`), `support.nodes().len()` and the element count equal `n_nodes` and `n_elements`, the 3 listed nodes within `1e-12 *` largest box side; data tables, orthogonal points and weights within `1e-12 * max(1, |x|)`; references and `order` equal. Copy the compare helpers of `tests/instructions_fault.rs`.
    SC-012: the 2 `gauss4` files: 4 points per sampled element, weight `0.5 * w`. FDI with `orthogonal_sample_rule` gives an error that names it.
    SC-017: 2 faults with different data and `force_mesh_geometry: true`: same node count and nodes, same orthogonal points, weights and references.
    FR-005: `P2Fold` gives `Instructions` that names the fault and `P2Fold`. A recipe with `interpolatortype: [PLI, FDI, FDI]` fails at the load with a text that names the fault; if the text does not name it, STOP and report.
    If a `.failed.json` exists for a case, skip that case with a message (the measurements list it).
    Wave 8 answers (plan "Answers"): `reference.fault` in the fixtures is the Python `feature_name_index`: map it to the chain index by fault name (general, also for models with several faults), then compare. For an orthogonal entry where Python has fewer points than Rust (`ex_fault_1_fault_only` PLI, job 1 against coordinate 2: 44 against 25410; Python filters invalid reference gradients at record time), check that each Python point is one of the Rust points within the tolerance, and print both counts.

- [x] T014 [P] [US1] [S] Change the spec 019 test of a PLI or P2 fault frame to the P2Fold case (FR-005, spec 019 US1 scenario 5).
  - Files: `packages/loop_model_core/tests/instructions_fault.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo test --release --test instructions_fault rules_fault_method` in `packages/loop_model_core` FAILS before T016, then passes after T016.
  - Context: Rename `rules_fault_method_pli_and_p2_give_an_error_with_the_fault_and_the_method` to `rules_fault_method_p2fold_gives_an_error_with_the_fault_and_the_method`. Use `json!("P2Fold")`; the failure text must contain "fault" and "P2Fold".
    Add `rules_fault_method_pli_and_p2_give_mesh_jobs`: for "PLI" and "P2", `built(&recipe)` (helper of the file) gives 3 jobs with `mesh.is_some()`; P2 jobs have `mesh.support.order() == Order::P2`.
    Use the helpers `base_recipe`, `set_setting`, `failure`, `built` of the file.

- [x] T015 [P] [US4] [M] Test: a PLI or P2 fault and a foliation of the same method get the same check of each shared setting (SC-010, mesh part).
  - Files: `packages/loop_model_core/tests/instructions_settings.rs`
  - Needs: T003
  - Wave: 3
  - Done when: `cargo test --release --test instructions_settings mesh_` in `packages/loop_model_core` FAILS before T016, then passes after T016.
  - Context: Add tests `mesh_` that repeat the table of the `fdi_` tests of the file with `interpolatortype` PLI and P2 on both features, plus `ipw: 1` (error "the setting ipw is not supported" for both) and `regularisation: -1` (error for both, mesh with no `cgw`).
    Default `max_iter`: PLI has no `max_iter` entry on both; P2 has `10 *` the mesh node count of its own job.
    `cgw` is not a fault key (OP4): add 1 test that a fault with `cgw` fails at the recipe load with a text that names `cgw`.
    Compare the `reason` of `ModelError::Instructions`, or the `inputs.settings` of each job.

- [x] T016 [US1] [M] Implement the mesh fault instructions and the mesh count of the fault support (plan D5, OP1).
  - Files: `packages/loop_model_core/src/instructions/fault.rs`, `packages/loop_model_core/src/instructions/support.rs`, `packages/loop_model_core/src/history/mod.rs`
  - Needs: T004, T012, T013, T014, T015
  - Wave: 8
  - Done when: `cargo test --release --test instructions_mesh_fault`, `--test instructions_fault` and `--test instructions_settings` pass in `packages/loop_model_core`, and `cargo test --release` passes.
  - Context: Remove the PLI/P2 refusal; `check_shared` gives `order`. Accept `orthogonal_sample_rule` for a mesh. `fault_support(.., order: Option<Order>)`: FDI no change; mesh (OP1 default, unless T008 found a different Python rule): `N0 = 5 *` cells of `G0`; step 5 counts the nodes of the method (P2: `TetraSupport::from_grid(&grid, Order::P2, None)` node count); step 6 compares `5 * cells` with `N0` and uses `s = cbrt(volume / N0)`.
    Mesh path: tables as FDI; `mesh_inputs(fault, &table)`; the no-data value row of spec 019 D4; `mesh_frame(&grid, order, frame, has_data, &FrameOrthogonality { w1, w2, w3, step, sample_rule, scale }, |c| Reference::FaultMember { fault: index, coordinate: c })`; anisotropy on coordinate 0 with `element_samples(&support, 1, None)` and `Reference::Direction`.
    Job c: `target: Target::FaultMember { fault: index, coordinate: c }`, `name: "<fault>__<c>"`, `grid: StructuredGrid3D::new([0.0; 3], [2; 3], [1.0; 3])`, `mesh: Some(MeshJob { support: shared Arc, extra, weights: MeshWeights { cgw: regularisation[c], cpw, npw, gpw, tpw, steepness: 0.01, quadrature_points: None }, fold: None })`, `inputs.settings = solve_settings(.., Some(order), mesh nodes)`, `ridge_factor = Some(1e-8)`, `warm_start: false`, `feature: None`.
    The FDI path uses `frame_pairs` for its pairs (no change of result). Rules: `///` docs; clippy, fmt.
    OP1 answer (plan "Answers", from T008): copy Python, not the default rule. PLI: box = the FDI fault box, cells about `N0 = 5 * cells of G0`. P2: box = the model box with buffer 0.2 (not the fault box), elements about `N0` (cells about the cells of `G0`). Match the support numbers of the `tests/data/mesh_faults/*.json` files (`origin`, `step`, `cells`, `n_nodes`, `n_elements`).
    Method list error (plan "Answers", option A; wave 8 answer: the text comes from `path_error` in `src/history/mod.rs`, so the change is there, not in `recipe.rs`; for the path `model.features[i]` read `name` and `kind` of entry i from the raw YAML value): change only the error text, so that a load error inside a feature entry names the feature, for example "recipe error at model.features[0] (fault 'fault'): ...". Keep the index and the serde detail. If the name is not known at that point, keep the index alone. Do not change what the reader accepts, the schema or the fixtures; if the change needs more than error text, or needs the v2 conversion file, stop and report. Test: `instructions_mesh_fault a_method_list_fails_at_the_load_with_the_fault_name`.

## Phase 5: Stage S4, build of a mesh fault (US1)

- [x] T017 [US1] [M] Test: a mesh fault builds from the recipe and agrees with Python (SC-002, SC-013, SC-014, SC-016, US1, edge cases).
  - Files: `packages/loop_model_core/tests/update_mesh_fault.rs`
  - Needs: T005, T006, T009
  - Wave: 4
  - Done when: `cargo test --release --test update_mesh_fault s4_` in `packages/loop_model_core` FAILS before T018, then passes after T018 (also with `--features parallel`).
  - Context: Tests `s4_`: SC-013 `an_fault_throw` with PLI from the recipe (`v3_recipe`) to values and ids, no Python. SC-002: for each case and method with a `.npz`, `evaluate_fault_frame(fault, c, points::<fault>)` against `frame::<fault>::<c>` within `1e-3 * (max - min)` of the finite references; fail if no point is compared. SC-014: `build_seconds` has `<fault>__0..2` for FDI, PLI and P2.
    SC-016: a mesh fault; points on a shared face and on a shared edge of 2 elements of the fault mesh: each value equals the value of one of the elements that share the point (`TetraSupport` shape functions); values equal with `make_engine(text, 1)` and `make_engine(text, 4)`.
    US1 scenario 3: `fault_instructions` with a factory that panics runs no solve. Edges: a point outside the mesh has displacement 0; a fault with no coordinate 2 data gives frame 2 = 0; the raw data fallback gives the warning "fault X: no trace length and no major axis".
    OP rule: a failed comparison: report the numbers; do not change a tolerance.

- [x] T018 [US1] [M] Build a fault member on a mesh (plan D6, OP3).
  - Files: `packages/loop_model_core/src/model/build.rs`, `packages/loop_model_core/src/model/constraints.rs`, `packages/loop_model_core/tests/update_mesh_fault.rs`, `packages/loop_interpolation_core/src/mesh_method/method.rs`, `packages/loop_interpolation_core/src/sparse/assembled.rs`, `packages/loop_interpolation_core/src/sparse.rs`
  - Needs: T016, T017
  - Wave: 9
  - Done when: `cargo test --release --test update_mesh_fault s4_` passes in `packages/loop_model_core` (also with `--features parallel`), and `cargo test --release` passes.
  - Context: `check_jobs`: a mesh job can target `Feature` or `FaultMember`; the 3 jobs of a fault are all grid or all mesh, and mesh members share one support (`Arc::ptr_eq`), else `Invalid` "the 3 coordinates of fault {index} need one support".
    `build_mesh_job(.., own: Option<&[Option<SupportField>; 3]>, cache: &mut GradientCache)`: for each `job.orthogonal` entry call `orthogonal_rows_cached` with the own member as the grid path does; make one `Observation::Tangent { points, vectors, weights }` from the 7-value rows (x y z vx vy vz w, local, unit vectors); no `tpw` factor; count left-out points in `excluded` as `("orthogonal", n)`.
    `solve_mesh(.., extra: Vec<Observation>, ..)`: add them after `mesh_observations`.
    New private `fn install_member(work: &mut ModelSnapshot, frames: &mut HashMap<usize, [Option<SupportField>; 3]>, faults: &[FaultShell], fault: usize, coordinate: usize, field: SupportField) -> Result<(), NativeBuildError>`; the grid path and the mesh path use it. A mesh member is `SupportField::Tetra(TetraField { support, search, values })`; no warm start.
    Change `constraints.rs` only if a small helper is needed. Rules: `///` docs; clippy, fmt.
    Wave 8 answer (plan "Answers"): add one new test (a new `s4_` test in `tests/update_mesh_fault.rs`; add only, do not change the existing tests) for `ex_fault_1_fault_only` PLI: the orthogonal rows that the build keeps for job `fault__1` against coordinate 2, after the invalid-reference filter, are the 44 points of the Python fixture `tests/data/mesh_faults/ex_fault_1_fault_only__fault__PLI.json` (same count, same samples within 1e-12 * max(1, |x|)). Read the kept rows through a public result of the build (for example the `excluded` count of the build report and the rows), or report which public item is missing.
    Convergence (plan "Answers", T018 convergence, option A): add a named mesh-method setting `"scaled_stop"`, off by default: a string constant in `mesh_method/method.rs` next to STEEPNESS_WEIGHT, added to `caps.settings` so that `set_setting` accepts it, with one doc comment (Python's stop rule, opt-in, for fault mesh jobs). No new `Settings` field; `solve(&Settings)` and every other caller stay as they are; no existing test changes. Start from the patch `/private/tmp/claude-1057853553/s/079440869178/scratchpad/t018_scaled_stop.patch` (drop its `Settings` field) and keep its 2 inline tests. When it is on, the P1 path (`sparse/assembled.rs`) and the P2 path (`sparse.rs` `SparseProblem::solve`) stop on the Jacobi-scaled residual: `||S r|| <= max(rtol * ||S rhs||, atol)` with `S = D^-1/2` (Python `||S r||` on `S N S`). One way with no change of `cg.rs`: run the same CG on `S N S` and `S b`, then `x = S y`. With the setting off, the code path must stay exactly the old one. In `loop_model_core/src/model/build.rs` `solve_mesh`, only `FaultMember` mesh jobs set it, with `atol = tol`, `rtol = 1e-8`, and P1 `max_iter = 10 * nodes` (P2 has it already); foliation and grid jobs do not change. Keep Jacobi PCG; no other preconditioner (AMG performs badly on constrained solves here). Tests in `loop_interpolation_core` (inline `#[cfg(test)]` in `sparse/assembled.rs`): an existing P1 case with the option off gives the same iterations and the same solution bit for bit as before; one case with the option on. Report a table: for each mesh fault case and each coordinate, the iterations, the scaled residual and converged yes or no. If a case other than `an_fault_tip` PLI fails, stop and report the numbers; do not widen a tolerance. If `an_fault_tip` PLI ends in NoConvergence at the limit, keep the error and report its numbers (the orchestrator marks that one test).
    A failed mesh solve gives `NoConvergence` or `Build` with the job name `<fault>__<c>` (plan line about "A failed mesh fault solve"), so that SC-015 (`s5_edit_a_failed_solve_of_a_mesh_fault_restores_the_model`) passes.
  - Result (plan "Answers", "T018: option B"; diagnosis: `side-session-notes/local_9edce66c-5f1d-4045-80cc-472acd5b9a1d/spec021_t018_stop_rule_diagnosis.md`). 4 runs (sonnet, sonnet, opus, opus). The code is done; these tests fail and are marked `[!]` (tolerances and assertions not changed):
    - [!] SC-002 PLI c1/c2, "the references are partial CG iterates": an_fault_throw c1 6.8e-15 vs limit 1.2e-15, c2 2.04e-5 vs 3.2e-7 (Rust 5065 vs Python 4438 iterations); ex_fault_1_fault_only c1 0.51 vs 8.3e-3; ex_basic_7_fault_parameters_a c1 1.29e-7 vs 2.6e-8. All c0, and all P2, pass.
    - [!] an_fault_tip PLI fault__2: NoConvergence at the limit (550800 iterations, ||S r|| = 1.17e-4); Python stopped at its limit with a warning. This fails `s4_frame_an_fault_tip_pli`, `s5_the_displacement_of_a_mesh_fault_is_the_python_displacement` and `s5_the_ids_of_a_model_with_a_mesh_fault_are_the_python_ids` (an_fault_throw PLI and P2: 0 of 4000 ids differ before the stop).
    - [!] s5 PLI geometry tests, "Python's PLI fault also does not move on this model: jump 2.4e-6 against throw 100; c1 stops at 0 iterations because ||S rhs|| ≈ 8.3e-8 < atol": the 9 pairs (9.6e-6 vs 100), the unconformity cut (9.5e-7), the foliation cut by a foliation with a mesh fault (shift 0), edit displacement and edit steps (no change), edit data (NoConvergence f__2).
    - [!] the order of an FDI fault and a PLI fault (the 2 orders give the same values, 600.00003); trace anisotropy 1 (NoConvergence f__2).
    - Fixed in this task (spec 020 ids rule, the basement id where no group has a value): `s4_an_fault_throw_pli_builds_from_the_recipe_to_values_and_ids` passes (4000 ids equal).

## Phase 6: Stage S5, mixed models and edits (US2, US3, US6)

- [x] T019 [US2] [M] Test: mixed methods, the cases of spec 019 and the Python references of ids and displacement (SC-003 to SC-007, FR-013, FR-016).
  - Files: `packages/loop_model_core/tests/update_mesh_fault.rs`
  - Needs: T017
  - Wave: 5
  - Done when: `cargo test --release --test update_mesh_fault s5_` in `packages/loop_model_core` FAILS before T018, then passes after T018. A failure that needs a code change outside `model/build.rs`: STOP and report.
  - Context: SC-005: the 9 pairs (fault FDI, PLI, P2 x foliation FDI, PLI, P2): flat layers, 1 vertical fault: at equal z away from the fault surface the 2 sides differ by the throw within `1e-2 *` throw; the test names the pair on failure.
    SC-006: foliation with 1 FDI fault and 1 PLI fault whose zones cross, lists `[a, b]` and `[b, a]`: the value at a stated point is the unfaulted field at the point restored in list order; the 2 values differ.
    SC-007 (1 test each): a mesh fault cut by an unconformity acts only where the cut keeps it; mesh fault with trace anisotropy 1.0 (coordinate 0 gradient `abs(dot) < 0.05` to the trace direction); a geometry update; a faulted base with a mesh fault (US2 scenario 4); a cubic profile; 2 independent mesh faults; a linked mesh fault stays blocked.
    SC-003: for the 3 foliation cases and both methods, `evaluate_ids(model_points)` against `ids` away from unit boundaries, cuts and faults (`1e-3 *` largest side; filter of `tests/update_fault.rs`). SC-004: `evaluate_fault_displacement` against `displacement::<fault>` within `1e-3 * |displacement|` away from the fault surface; fail if no point is compared.
    Skip a case with `.failed.json`. Tolerance rule: report; do not change it.

- [x] T020 [US3] [M] Test: edits of a model with a mesh fault and a failed mesh solve (SC-008, SC-015, US3).
  - Files: `packages/loop_model_core/tests/update_mesh_fault.rs`
  - Needs: T019
  - Wave: 6
  - Done when: `cargo test --release --test update_mesh_fault s5_edit_` in `packages/loop_model_core` FAILS before T018, then passes after T018.
  - Context: Model: 1 PLI fault `f`, faulted foliation `a`, unfaulted foliation `b`. Edits and `report.built` count: fault data (2), fault `interpolatortype` PLI to FDI and back to P2 with `Edit::Setting` (2 each), displacement (1), profile (1), steps (1), data of `b` (1). After the displacement edit the frame values do not change (no frame solve).
    SC-015: P2 fault with `solver_kwargs: {maxiter: 1}` (tight `tol`): `update` gives an error whose text names `f__` and a coordinate; after it the definition, `evaluate_feature`, `evaluate_ids` and `evaluate_fault_displacement` equal the values before the edit.
    Test names start with `s5_edit_`.

## Phase 7: Stage S6, save and load (US5)

- [x] T021 [US5] [M] Test: save and load of a model with a PLI fault and a P2 fault (SC-009, FR-012).
  - Files: `packages/loop_model_core/tests/update_mesh_fault.rs`
  - Needs: T020
  - Wave: 7
  - Done when: `cargo test --release --test update_mesh_fault s6_` in `packages/loop_model_core` FAILS before T022, then passes after T022.
  - Context: Build a model with a PLI fault, a P2 fault and a faulted foliation; `save_with_fields` to a temporary folder; load with `LoadOptions` whose factory panics. Expected: 0 solves, `is_stale` false for each feature, equal `evaluate_ids`, values and `evaluate_fault_displacement` within `1e-8 *` largest box side.
    A fields file without `<fault>__2` for a mesh fault loads with frame 2 = 0. A file where `__0` is a grid and `__1` is a mesh leaves the fault stale (not loaded).
    Use the save and load helpers of `tests/update_fault.rs` (`s6_` tests of spec 019).

- [x] T022 [US5] [M] Load mesh fault frames from the solved fields (plan D8).
  - Files: `packages/loop_model_core/src/load.rs`
  - Needs: T018, T021
  - Wave: 10
  - Done when: `cargo test --release --test update_mesh_fault s6_` and `cargo test --release` pass in `packages/loop_model_core`.
  - Context: In `model_from_fields`, read each member `<fault>__<k>` with `support_field(f, frame)` (it gives `SupportField::Grid` or `SupportField::Tetra`), not `grid_field`.
    A missing `__2` is a zero field on the support of `__0`: `Grid` with `values: vec![0.0; n]`, or `Tetra` with the same `support` and `search` and zeros.
    The 3 members must be all `Grid` or all `Tetra`; else `continue` (the fault stays stale). A `support_field` error stays an error as now.
    The slot feature of the fault is member 0. The load does not solve. Rules: `///` docs; clippy, fmt.

## Phase 8: Stage S7, measurements

- [x] T023 [US1] [M] Measure the frame build times of the 8 cases for FDI, PLI, P2 and Python (FR-015, SC-014).
  - Files: `packages/loop_model_core/examples/fault_frame_times.rs`, `scripts/mesh_fault_times.py`, `specs/021-native-mesh-fault-frames/measurements.md`
  - Needs: T018
  - Wave: 10
  - Done when: `measurements.md` has, for the 4 cases and FDI, PLI, P2 and Python, the time of each coordinate (median of 3 runs), the machine, the commit, and each case that Python cannot build; and `black --check scripts/mesh_fault_times.py` passes.
  - Context: Example `cargo run --release --example fault_frame_times -- <recipe.yaml> <METHOD>`: load the version 2 golden recipe converted to version 3 (as `tests/common/v3.rs`), set `interpolatortype` of each fault, update, print JSON `{"case", "method", "seconds": {"<fault>__<c>": s}}` from `UpdateReport::build_seconds`.
    Script: for `an_fault_throw`, `an_fault_tip`, `ex_fault_1_fault_only`, `ex_basic_7_fault_parameters_a` and FDI, PLI, P2: run the example; time Python `fault.builder.builders[c].update()` for each coordinate on the same recipe; 3 runs, median; print a Markdown table.
    No speed gate (spec Clarifications). Note spec 015 SC-004 (ratio 0.718) next to the table. Rules: numpy docstrings, type hints, py39, `black`; `///` docs, clippy, fmt.

## Phase 9: Finish

- [x] T024 [Finish] [S] Record the stage status in `ROADMAP.md`.
  - Files: `ROADMAP.md`
  - Needs: T022, T023
  - Wave: 11
  - Done when: `git diff ROADMAP.md` shows only the change of step 4 and a new item for spec 021.
  - Context: Step 4 line (about line 323, starts with "4. Fault (`specs/019-native-fault`)"): remove "PLI and P2 fault frames (spec 021), " from "Not built".
    After it add one line in the same form: "Mesh fault frames (`specs/021-native-mesh-fault-frames`). Built on branch `feat/021-native-mesh-fault-frames`. PLI and P2 fault frames, mixed methods, one settings check for faults and foliations, the save and load of mesh frames, and the frame build times (`specs/021-native-mesh-fault-frames/measurements.md`) are in `loop-model-core`."
    Simplified Technical English.

- [x] T025 [Finish] [M] Run the final checks and write `verification.md`.
  - Files: `specs/021-native-mesh-fault-frames/verification.md`
  - Needs: T024
  - Wave: 12
  - Done when: `verification.md` lists each command with its result, each FR and SC with its test, the FR-011 table with the golden effect of each case, and there is no new failure against `baseline.md`.
  - Context: In `packages/loop_model_core`: `cargo fmt --check`; `cargo clippy --all-targets -- -D warnings` (also `--features parallel`); `cargo test --release` (also `--features parallel`). In `packages/loop_model_core_py`: `cargo check --all-targets`. From the root: `python3 packages/loop_common_core/tools/check_layers.py`; `ruff check LoopStructural packages`; `black --check` on the new Python files; `pytest`; `pytest -m golden_slow`.
    SC-011: compare each foliation and fault golden test of specs 017, 018 and 019 with `baseline.md`; list each fault golden result that changed because of FR-011 (expected: none) and check it again against Python.
    FR-014: the Rust tests run with no Python. List the cases that Python could not build (SC-001) and the limits of the plan "Gaps and limits". Pass rule: no new failed test and no new ruff error. Say what was not run. Change no code.
    Open items (managing session, 2026-12-15): list (i) PLI parity against displacement, (ii) the element-size weight of the P1 orthogonal rows, (iii) the SC-002 floor for near-zero coordinates and (iv) the solve cost, with the numbers of the T018 "Result" block. Point (i) and (ii) to spec 029-pli-orthogonal-weight (draft, built after 023), not to "maintainer decision pending". Include: "Python's coordinate 1 and 2 references stop at a relative residual of about 0.15 to 0.21, so SC-002 measures parity with Python, not solve accuracy."

## Wave table

| Wave | Tasks | Tier [S] | Tier [M] |
|---|---|---|---|
| 1 | T001 | 0 | 1 |
| 2 | T002, T003, T005, T008, T014 | 1 | 4 |
| 3 | T004, T006, T009, T013, T015 | 0 | 5 |
| 4 | T007, T017 | 0 | 2 |
| 5 | T010, T019 | 0 | 2 |
| 6 | T011, T020 | 1 | 1 |
| 7 | T012, T021 | 0 | 2 |
| 8 | T016 | 0 | 1 |
| 9 | T018 | 0 | 1 |
| 10 | T022, T023 | 0 | 2 |
| 11 | T024 | 1 | 0 |
| 12 | T025 | 0 | 1 |

## Critical path

T001 -> T002 -> T004 -> T007 -> T010 -> T011 -> T012 -> T016 -> T018 -> T022 -> T024 -> T025

## Dependencies

- T001 first. No task waits for an open point or another spec.
- S1 (settings): T002, T003 -> T004.
- S2 (frame fields, report, query): T005 -> T006; T004, T006 -> T007.
- S3 (mesh instructions): T008 -> T009; T007 -> T010 -> T011 -> T012;
  T008 -> T013; T003 -> T015; T004, T012, T013, T014, T015 -> T016.
- S4 (build): T005, T006, T009 -> T017; T016, T017 -> T018.
- S5 (mixed, edits): T017 -> T019 -> T020 (tests; they pass after T018).
- S6 (save, load): T020 -> T021; T018, T021 -> T022.
- S7 (measurements): T018 -> T023.
- Finish: T022, T023 -> T024 -> T025.
