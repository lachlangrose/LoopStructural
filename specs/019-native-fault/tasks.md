# Tasks: Build faults in the Rust engine

**Input**: `specs/019-native-fault/` (`spec.md`, `plan.md`)
**Prerequisites**: `plan.md` (required), `spec.md`, specs 016, 017, 018 and 020 built

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Orchestrator notes

- Run this file with the spec-orchestrator skill. It has the rules for the
  worktree, the sub agents, the checks and the commits.
- Waves: 20. Tiers: [S] = simple model, [M] = standard model.
- Do not start a task with "Blocked by".
- **Spec 020** (cascade, 2026-12-09): this file starts after spec 020 is
  built. Each task has "Blocked by: spec 020". Load the golden recipes
  converted to version 3 in each Rust test; the Python references stay made
  from version 2. Read the faults of a feature from the history. Review the
  Context of each task against the built code of spec 020 before the start.
- Build branch: do NOT use the default `git worktree add` of the orchestrator.
  Start from the branch that holds the build of spec 018. That branch sits on
  `docs/018-019-specs` and `feat/017-native-foliation-build` (pull request 16).
  If the 019 documents there are older than on `docs/018-019-specs`, take the
  newer files.
- **Spec 018**: T001 to T015 (setup, stage S1, stage S2) need no code of spec
  018. **T016 to T038 need spec 018 built.** Each has "Blocked by: spec 018".
  Remove these lines only when all tasks of `specs/018-native-unconformity` are
  done.
- If spec 018 is not complete, only T001 to T015 can start. They change files
  that spec 018 also changes (`instructions/mod.rs`, `api.rs`, `load.rs`,
  `model/build.rs`, the Python binding, `tests/instructions.rs`, the fixture
  script), so a merge is then necessary before T016.
- Names from spec 018 used here: `src/extents.rs` (`Extent`, `extents_of`,
  `apply_extents`), `Engine::extents`, `blocked_foliations(recipe)`,
  `Region::Unconformity { field: Arc<SupportField>, faults, value, sign }`.
  Spec 020 removes `UpdateReport::disagreements`. If a name differs in the built code, use the
  built name and record it.
- Build commands: as in `.dev-tools/project.json`, run in the package folder:
  `cargo check --all-targets`, `cargo test --release`, `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`. No cargo lock script: run one
  cargo command at a time. From the repository root:
  `python3 packages/loop_common_core/tools/check_layers.py`, `pytest`,
  `ruff check LoopStructural packages`.
- Known failures can exist on the base. The rule is "no new failure". T001
  records the base.
- Open points: OP1 to OP9 are accepted (`plan.md`, "Answers"). No task is
  blocked by an open point.
- OP8: if a golden comparison of SC-002 or SC-010 fails, do not change a
  tolerance. Measure the same case against a Python run with the fallback row
  multiplied by 4, report both numbers and ask the maintainer.
- A task that finds a "Not verified" item of the plan to be false stops and
  reports.
- Hot files: `src/api.rs` (T009, T015, T017, T023, T027, T030, T035) and
  `tests/update_fault.rs` (T018, T019, T028, T029, T032, T034) are chains.

## Phase 1: Setup

- [ ] T001 [Setup] [M] Record the test results of the base before the first change.
  - Files: `specs/019-native-fault/baseline.md`
  - Needs: none
  - Wave: 1
  - Blocked by: spec 020
  - Done when: `baseline.md` has the commit hash, the cargo test counts, the ruff error count, the layer check result, the names of the failed tests of `pytest` and `pytest -m golden_slow`, and says if spec 018 is in the base.
  - Context: Run from the repository root: `cargo test --workspace --release`, `python3 packages/loop_common_core/tools/check_layers.py`, `ruff check LoopStructural packages`, `pytest`, `pytest -m golden_slow`.
    Compare with `specs/018-native-unconformity/verification.md` if it exists, else with `specs/017-native-foliation-build/verification.md`. Some golden values change from run to run: record names.
    If the Rust tests or the layer check fail, stop and report. Change no code.

## Phase 2: Stage S1, `rtol` and `atol` (no spec 018)

- [ ] T002 [Found] [S] Add the setting names `rtol` and `atol` and the 2 `Settings` fields (no effect yet).
  - Files: `packages/loop_common_core/src/interpolator.rs`, `packages/loop_interpolation_core/src/settings.rs`
  - Needs: T001
  - Wave: 2
  - Blocked by: spec 020
  - Done when: `cargo check --all-targets` passes in `packages/loop_common_core` and in `packages/loop_interpolation_core`.
  - Context: In `pub mod setting` of `interpolator.rs`: `pub const RTOL: &str = "rtol";` and `pub const ATOL: &str = "atol";`, each with a `///` doc.
    In `pub struct Settings` of `settings.rs`: `pub rtol: Option<f64>` and `pub atol: Option<f64>`, each with a `///` doc, both `None` in `impl Default`.
    All struct literals of `Settings` in the repository use `..Settings::default()`. Change no other file.

- [ ] T003 [US1] [M] Test: the `rtol`/`atol` stop rule in all solve paths (FR-005, FR-002 difference 4).
  - Files: `packages/loop_interpolation_core/tests/cg_tolerance.rs`
  - Needs: T002
  - Wave: 3
  - Blocked by: spec 020
  - Done when: `cargo test --release --test cg_tolerance` in `packages/loop_interpolation_core` FAILS before T004, then passes after T004.
  - Context: Rule: with `rtol` and `atol` both `None`, stop at `norm(r)/norm(b) <= tol` (no change). Else stop at `norm(r) <= max(rtol*norm(b), atol)`, with `rtol = 1e-8` if absent and `atol = tol` if absent.
    Cases: FDI (`Problem::solve(Settings)`, see `tests/session_cg.rs`), `SparseProblem::solve` (the PLI and P2 path), and `set_setting("rtol"|"atol", SettingValue::Float(v))` of the FDI and PLI methods of `StandardFactory` (see `tests/standard_factory.rs`, `tests/mesh_constraints.rs`).
    A loose `rtol` gives fewer iterations than `tol = 1e-12`; a large `atol` stops at iteration 0 or near it; the f32 session accepts a residual below the limit.
    A negative or not finite value gives an error. A solve with inequality rows (ADMM, dense and sparse) gives a report with a warning that names `rtol` or `atol`, and the same values as with none.

- [ ] T004 [US1] [M] Implement the `rtol`/`atol` stop rule (plan D1).
  - Files: `packages/loop_interpolation_core/src/cg.rs`, `packages/loop_interpolation_core/src/session.rs`, `packages/loop_interpolation_core/src/sparse.rs`, `packages/loop_interpolation_core/src/sparse_admm.rs`, `packages/loop_interpolation_core/src/fdi_method.rs`, `packages/loop_interpolation_core/src/mesh_method/method.rs`
  - Needs: T003
  - Wave: 4
  - Blocked by: spec 020
  - Done when: `cargo test --release` passes in `packages/loop_interpolation_core`.
  - Context: In `cg.rs`: `pub(crate) fn relative_limit(tol: f64, rtol: Option<f64>, atol: Option<f64>, b_norm: f64) -> f64` = `match (rtol, atol) { (None, None) => tol, _ => rtol.unwrap_or(1e-8).max(atol.unwrap_or(tol) / b_norm.max(1e-300)) }`.
    `CgState::new` and `conjugate_gradient_preconditioned` keep their signatures: the caller gives the limit as `tol`.
    `session.rs`: compute the limit from the norm of `rhs` before `CgState::new`; keep it in `SolveSession.tol` (the f32 check `res <= self.tol`).
    `sparse.rs` `SparseProblem::solve`: the limit with `b = operator.rhs()`. This is the path of PLI and P2.
    ADMM (`Solver::Admm` of `session.rs`, `solve_bounded` of `sparse_admm.rs`) ignores them and adds a report warning if one is given.
    `fdi_method.rs`, `mesh_method/method.rs`: `set_setting` sets them; negative or not finite is an error; add them to the setting name lists. Rules: `///` docs; clippy, fmt.

- [ ] T005 [P] [US1] [S] Test: a foliation recipe with `rtol`/`atol` gives a job with these settings (FR-005).
  - Files: `packages/loop_model_core/tests/instructions.rs`
  - Needs: T001
  - Wave: 2
  - Blocked by: spec 020
  - Done when: `cargo test --release --test instructions rules_` in `packages/loop_model_core` FAILS before T006, then passes after T006.
  - Context: In `rules_settings_that_are_not_supported_give_an_error_with_the_name` remove the 4 `solver_kwargs.rtol`/`atol` rows (about lines 272 to 275).
    Add test `rules_rtol_and_atol_are_job_settings`: for methods `FDI`, `PLI`, `P2` with settings `{"solver_kwargs": {"rtol": 1e-5, "atol": 1e-6}}`, the job `inputs.settings` has `("rtol", SettingValue::Float(1e-5))` and `("atol", SettingValue::Float(1e-6))`. With neither given, the job has no `rtol` and no `atol` entry.
    Use the helpers of the file: `job(settings, rows)`, `setting(&job, name)`, `point_rows()`.

- [ ] T006 [US1] [S] Write `solver_kwargs.rtol` and `atol` into the foliation job settings.
  - Files: `packages/loop_model_core/src/instructions/mod.rs`
  - Needs: T004, T005
  - Wave: 5
  - Blocked by: spec 020
  - Done when: `cargo test --release --test instructions rules_` passes in `packages/loop_model_core`.
  - Context: In `make_job`: remove the 2 entries `solver_kwargs.rtol` and `solver_kwargs.atol` of the `unsupported` array.
    Where `inputs.settings` is made (it has `max_iter` and `tol`), add `("rtol".to_string(), SettingValue::Float(v))` and the same for `atol`, only when `kwargs.rtol` / `kwargs.atol` is `Some(v)`.
    This is for all methods. The method rejects a bad value. Rules: clippy, fmt. This changes spec 017, which rejected them (spec 019 FR-005).

## Phase 3: Stage S2, fault instructions and cubic profile (no spec 018)

- [ ] T007 [P] [US1] [M] Write the reference files of the faults of the 14 golden cases (SC-001).
  - Files: `tests/native/make_instruction_fixtures.py`, `tests/native/test_instruction_fixtures.py`, `packages/loop_model_core/tests/data/instructions/`
  - Needs: T001
  - Wave: 2
  - Blocked by: spec 020
  - Done when: `pytest tests/native/test_instruction_fixtures.py` passes (after `maturin develop`, not skipped) and there is one `<case>__<fault>.json` for each fault. If `make_fault_jobs` needs a solve or fails for a fault, STOP and report.
  - Context: `FAULT_CASES = {case: [fault names]}` for `an_fault_throw`, `an_fault_tip`, `ex_fault_1_fault_only`, `ex_fault_1_faulted_intrusion`, `ex_fault_3_default_displacement`, `ex_fault_3_drag_displacement`, `ex_fault_4_minor_axis_3`, `ex_fault_4_minor_axis_6`, `ex_advanced_1_map_with_faults` (6 faults), `ex_basic_6_unconformities_and_faults`, `ex_basic_7_fault_parameters_a` to `_d`. The present `CASES` do not change.
    Use `_native_build.make_fault_jobs(model[name], None, index)` (it returns the shell dict and 3 jobs). No solve.
    JSON keys: `feature`, `geometry` (`center`, `normal`, `slip`, `strike`, `major_axis`, `minor_axis`, `intermediate_axis`, from `FaultBuilder.fault_centre` and the other `fault_*` properties), `order` (solve order of the coordinates), `cuts` (`{source, value, keep}` from the member regions; then clear the member regions), `displacement`, `profile`, `steps` (from the shell), `scaled_fallback_row`, `jobs` (3 items with the keys of a foliation job file plus `orthogonal`: `coordinate`, `points`, `weight`, `scale`).
    FR-002 difference 2: if the raw data of the fault has no coordinate 0 `nx` row, multiply `nx, ny, nz` of that builder table by 4 before the job and set `scaled_fallback_row` true.
    Difference 4: add the recipe `solver_kwargs.rtol`/`atol` to the job `settings` (Python native jobs drop them).
    Rules: numpy docstrings, type hints, py39, `black`.

- [ ] T008 [US4] [M] Write the references of the profile, the anisotropy, the geometry updates and the unused settings (SC-004, SC-009).
  - Files: `tests/native/make_instruction_fixtures.py`, `tests/native/test_instruction_fixtures.py`, `packages/loop_model_core/tests/data/instructions/`
  - Needs: T007
  - Wave: 3
  - Blocked by: spec 020
  - Done when: `pytest tests/native/test_instruction_fixtures.py` passes with the new files. Report what Python does for a zero displacement fault and for a coordinate with no data (spec, Risks: not run before).
  - Context: Drag profile: Python profile of `ex_fault_3_drag_displacement` at `gx` in `linspace(-2, 2, 81)` times the displacement, plus stored numpy results of one rank deficient cubic constraint set (`CubicFunction`).
    Anisotropy: `an_fault_throw` with `fault_trace_anisotropy` 1.0 and `fault_dip_anisotropy` 0.5. Remove the 2 analytic entries from `_orthogonal_features` before the jobs; for each entry write `direction` (`evaluate_gradient` of that Python feature), `weight`, `scale`, `step`.
    Geometry updates: `ex_fault_4_minor_axis_3` with updates of the minor axis and the centre. Reference: a Python recipe with all derived geometry items as explicit settings, the 2 new values and anisotropy 0.
    2 inline fixtures: `points: true` with `fault_pitch`, and `force_mesh_geometry: true`. Store each inline recipe in its JSON file.
    Rules: numpy docstrings, type hints, py39, `black`.

- [ ] T009 [P] [Found] [M] Add the fault types, the `Reference::Direction` variant, the modules and failing stubs.
  - Files: `packages/loop_model_core/src/instructions/mod.rs`, `packages/loop_model_core/src/instructions/fault.rs`, `packages/loop_model_core/src/instructions/profile.rs`, `packages/loop_model_core/src/api.rs`, `packages/loop_model_core/src/lib.rs`, `packages/loop_model_core/src/model/build.rs`, `packages/loop_model_core/src/model/constraints.rs`, `packages/loop_model_core/src/model/fold.rs`, `packages/loop_model_core_py/src/lib.rs`
  - Needs: T001
  - Wave: 2
  - Blocked by: spec 020
  - Done when: `cargo test --release --lib` (with a new unit test of the `Direction` rows) and `cargo check --all-targets` pass in `packages/loop_model_core`, and `cargo check --all-targets` passes in `packages/loop_model_core_py`. Do not run `tests/instructions.rs`: T005 changes it in this wave.
  - Context: `pub struct FaultGeometry { center, normal, slip, strike: [f64; 3], major_axis, minor_axis, intermediate_axis: Option<f64> }` (derive Debug, Clone, PartialEq). `pub struct FaultInstructions { geometry: FaultGeometry, shell: FaultShell, jobs: [Job; 3], warnings: Vec<String> }` (Debug, Clone). All fields `pub`. Re-export both in `lib.rs`.
    `pub(crate) fn fault_instructions(def: &Definition, fault: &str, index: usize) -> Result<(FaultInstructions, usize /* excluded rows */), ModelError>` in `fault.rs`.
    `profile.rs`: `pub(crate) fn profile_of(entry: &FaultEntry) -> Result<Profile, ModelError>` (stub); `instructions/mod.rs` has `pub(crate) use profile::profile_of;` (`load.rs`, `extents.rs` and `edit.rs` use it later).
    `Engine::fault_instructions(&self, fault: &str) -> Result<FaultInstructions, ModelError>`; index = `model.chain.faults.len()`. Errors: `UnknownFeature`, `UnsupportedEvents` (not a fault).
    `Reference::Direction([f64; 3])` (world vector). `model/constraints.rs`: it is the gradient at each point. `model/build.rs`: no dependency, always valid. `model/fold.rs`: NaN. Python binding: passes through the index maps; do not parse it.
    Stubs return `ModelError::Instructions`, never panic. Rules: `///` docs; clippy, fmt; layer check.

- [ ] T010 [US1] [M] Test: the fault instructions of the golden cases and the cubic profile (FR-001, SC-001, SC-009).
  - Files: `packages/loop_model_core/tests/instructions_fault.rs`
  - Needs: T008, T009
  - Wave: 4
  - Blocked by: spec 020
  - Done when: `cargo test --release --test instructions_fault -- golden_ cubic_` in `packages/loop_model_core` FAILS with the stubs, then passes after T015.
  - Context: `#![cfg(feature = "recipe")]`. For each `<case>__<fault>.json` in `tests/data/instructions/` load `../../tests/model_golden/cases/<case>/recipe.yaml` and call `engine.fault_instructions(name)`. Helpers: copy those of `tests/instructions.rs` (`same_support`, `same_data`, `same_inputs`), tolerance `1e-12 * max(1, |x|)`; null equals NaN.
    Compare geometry, each of the 3 jobs (support, data, selections, regularisation, settings), the orthogonality entries (`Job::orthogonal`, `Reference::FaultMember { coordinate }`, points, weight, scale), the solve order 0, 2, 1 from these references, `shell.displacement`, `shell.profile`, `shell.steps`. Do NOT compare cuts here (T021).
    Test `golden_support_*` compares only the supports, so that a support error shows first.
    `scaled_fallback_row` is true only for the 6 faults of `ex_advanced_1_map_with_faults`.
    `cubic_`: `shell.profile.eval(gx, 0.0, 0.0) * displacement` equals the stored 81 values within `1e-8 * abs(displacement)`.

- [ ] T011 [US4] [M] Test: settings errors, listed differences, anisotropy, geometry updates and fallback (FR-002, FR-003, FR-005, FR-009, SC-004).
  - Files: `packages/loop_model_core/tests/instructions_fault.rs`
  - Needs: T010
  - Wave: 5
  - Blocked by: spec 020
  - Done when: `cargo test --release --test instructions_fault rules_` in `packages/loop_model_core` FAILS with the stubs, then passes after T015.
  - Context: Errors that name the setting: `interpolatortype` PLI or P2 (message also names the fault and the method), `position_tolerance`, `orthogonal_sample_rule`. Fewer than 3 cubic constraints is an error. A `MethodFactory` that panics is never called.
    Anisotropy: compare the `Reference::Direction` entries of job 0 with the T008 file (direction, weight, scale, step); weight 0 gives no entry; the default is 0.0, also after a geometry update.
    Geometry updates: equal to the T008 reference; 2 updates of one item: the last wins; a recipe anisotropy stays after an update; the support does not accumulate; `fault_strike_vector` has no effect and gives a warning that names the fault; a named `fault_major_axis` removes the fallback.
    No normal data: the largest component of the computed normal is positive.
    Fallback (1 normal row, no trace, no major axis): warning "no trace length and no major axis", raw rows only, coordinates 1 and 2 are jobs with 1 value row 0 and no orthogonality. Coordinate 0 with no data: error "no data". A value row with a normal stays in both tables.
    Also the 2 inline fixtures (`points` with `fault_pitch`, `force_mesh_geometry`).

- [ ] T012 [P] [US4] [M] Make the profile from the recipe, with the cubic solve (plan D2).
  - Files: `packages/loop_model_core/src/instructions/profile.rs`, `packages/loop_model_core/src/load.rs`
  - Needs: T010
  - Wave: 5
  - Blocked by: spec 020
  - Done when: `cargo test --release --lib instructions::profile` and `cargo test --release --lib load` pass in `packages/loop_model_core`, with unit tests for the drag constraints, the stored rank deficient numpy result and fewer than 3 constraints.
  - Context: Move `base_profile`, `part`, `cubic` and `profile_of` from `load.rs`. `profile_of(entry) -> Result<Profile, ModelError>`: no `profile` block gives `BaseFault`.
    `fn solve_cubic(constraints: &[CubicConstraint]) -> Result<[f64; 4], String>` returns `[x^3, x^2, x, 1]`. Value row `[x^3,x^2,x,1] = y`; gradient row `[3x^2,2x,1,0] = y`. Solve `(A^T A) w = A^T B`, least norm: Jacobi eigendecomposition of the 4 x 4 matrix, drop each eigenvalue with size at most `4 * f64::EPSILON * largest`. Fewer than 3 constraints is an error.
    Cubic part: `lim` default `[-1, 1]`, `max` 999999, `min` -99999, `value_points` = the value constraints.
    The load now gives `ModelError::Instructions` for a bad profile. No new dependency.

- [ ] T013 [P] [US1] [M] Make the fault support (plan D3, "Support").
  - Files: `packages/loop_model_core/src/instructions/support.rs`
  - Needs: T010
  - Wave: 5
  - Blocked by: spec 020
  - Done when: `cargo test --release --lib instructions::support` passes in `packages/loop_model_core`, with unit tests that compare `fault_support` with the support of at least 3 fault files of `tests/data/instructions/`. If the steps below do not give the Python support, STOP and report.
  - Context: `pub(crate) fn fault_support(bbox: &BoundingBoxEntry, frame: Option<&RigidTransform>, geometry_points: &[Vec<[f64; 3]>] /* edges, tips, depth, all data, in this order */, opts: &FaultSupportSettings /* buffer, nelements, fault_buffer, fault_bounding_box_buffer, force_mesh_geometry */) -> Result<StructuredGrid3D, ModelError>`.
    1. `G0` = the 017 grid of `buffer`, `nelements`, with NO domain growth; `N0` = its cell count.
    2. For each point set in order: `o = min(o, set)`, `m = max(m, set)`, then `o -= 0.1*(m-o)`, then `m += 0.1*(m-o)` (new `o`), then clip to the model box with buffer `fault_bounding_box_buffer`. `force_mesh_geometry` and the fallback use the model box instead.
    3. `L = max(m-o)`; `o -= L*fault_buffer`; `m += L*fault_buffer`; take the local box of the 8 corners.
    4. With the step of `G0`: set the origin (cells = `ceil((G0.max - o)/step - 1e-9)`), then the maximum (cells = `ceil((m - o)/step - 1e-9)`). A count 0 becomes 2; negative is an error.
    5. While fewer than 100 nodes: step *= 0.9, count again for the same extent.
    6. If the cell count differs from `N0`: `s = cbrt(volume/N0)`, `nodes = max(ceil(extent/s), 2)`, `step = extent/(nodes-1)`.
    One grid serves the 3 coordinates. Python reference: `_geological_feature_builder.py` `set_nelements` call.

- [ ] T014 [US1] [M] Infer the fault geometry and apply the geometry updates (plan D3, "Geometry").
  - Files: `packages/loop_model_core/src/instructions/fault.rs`
  - Needs: T011
  - Wave: 6
  - Blocked by: spec 020
  - Done when: `cargo test --release --lib instructions::fault` passes in `packages/loop_model_core`, with unit tests for each normal branch, the sign rule, the pitch, the fallback and the updates.
  - Context: Reference: `FaultBuilder.create_data_from_geometry`; `plan.md` D3 "Geometry" steps 1 to 7 give each formula: read them. World coordinates from `Definition::prepared_data` (`coord` default 0). Trace = XY of the rows with `coord 0` and `val 0`. A recipe value wins for each item.
    Order: normal (gradients, normals, smallest eigenvector if >= 3 points and `ev[1]/ev[2] > 0.05`, trace + `fault_dip` 90; `fault_pitch` gives the slip), slip, center (NaN mean), normalise and project, major, `minor = major/2`, `intermediate = major`, `strike = normalise(cross(normal, slip))`.
    Sign of an eigenvector: the largest component is positive.
    Updates in list order replace only the named items (`fault_centre`, `fault_normal_vector`, `fault_slip_vector`, `fault_minor_axis`, `fault_major_axis`, `fault_intermediate_axis`), then normalise, project, strike. `fault_strike_vector`: warning only.
    Errors (down or slip length below 1e-12) are `ModelError::Instructions` that name the fault. Rules: `///` docs; clippy, fmt.

- [ ] T015 [US1] [M] Make the data rows, the 3 jobs, the orthogonality and anisotropy rows and the shell (plan D3, D4).
  - Files: `packages/loop_model_core/src/instructions/fault.rs`, `packages/loop_model_core/src/instructions/rows.rs`, `packages/loop_model_core/src/api.rs`
  - Needs: T012, T013, T014
  - Wave: 7
  - Blocked by: spec 020
  - Done when: `cargo test --release --test instructions_fault` and `cargo test --release --test instructions` pass in `packages/loop_model_core`.
  - Context: `plan.md` D3 "Supported fault settings", "Data rows", "Orthogonality rows", "Anisotropy" and D4 give the exact values: read them. Added rows go to the end of the table of their coordinate. Fallback normal row length `2/minor` (difference 2).
    Tables and inputs: `data_tables` and `grid_inputs` of 017 per coordinate, `regularisation` 1 number or 3. Settings: `tol` `1e-10 * largest box side`, `maxiter`, `rtol`, `atol` as for foliations; `step` 10; `w1`,`w2`,`w3` 1.0.
    Job names `<fault>__<c>`, target `Target::FaultMember { fault: index, coordinate: c }`, `warm_start` false.
    Orthogonality only for a coordinate with data and weight != 0: 2 against 0 (`w2`); 1 against 0 (`w1`) and against 2 (`w3`) only if 2 has data.
    Empty coordinate 1 or 2: 1 value row 0, weight 1, at node `origin + (nsteps // 2) * step`, no orthogonality (a zero field, difference 6).
    Shell: `index`, empty `cutters` and `regions`, `profile_of`, `displacement`, `steps` (default 10).

**Checkpoint S2**: `cargo test --release --test instructions_fault` passes.

## Phase 4: Stage S3, update with uncut faults (needs spec 018)

- [ ] T016 [US1] [M] Write the Python fault fields files and the faulted foliation references (SC-001).
  - Files: `tests/native/make_instruction_fixtures.py`, `tests/native/test_instruction_fixtures.py`, `packages/loop_model_core/tests/data/instructions/`
  - Needs: T008
  - Wave: 4
  - Blocked by: spec 018, spec 020
  - Done when: `pytest tests/native/test_instruction_fixtures.py` passes, and a second run of the script changes no file.
  - Context: `FAULTED_CASES = {case: [foliation names]}`: each foliation with `faults` in the 13 cases of `FAULT_CASES` that have one (all except `ex_fault_1_fault_only`). For `basic_6`/`basic_7`: `strati`, `strati3`, `nconf`, `strati4`.
    `<case>__faults.fields.npz`: solve the faults and their cut sources in Python; write only their fields, in the format of `_recipe_io.save_solved_fields`, with the digest of the recipe. If the file exists, load it and do not solve.
    `<case>__<feature>.json`: `make_job` with those fields in the model, plus `order` (fault names) and `cuts` (clear the foliation regions as for the 018 cut cases). Keep the cut regions of the faults: the domain growth reads them.
    Add the `rtol`/`atol` recipe values to `settings`.
    Also 1 reference `an_fault_throw` with the foliation method PLI (checks the domain growth of a mesh support, "Not verified" in the plan).
    Rules: numpy docstrings, type hints, py39, `black`.

- [ ] T017 [Found] [M] Add the S3 names, signatures and failing stubs (plan D5, D6, D9).
  - Files: `packages/loop_model_core/src/instructions/mod.rs`, `packages/loop_model_core/src/extents.rs`, `packages/loop_model_core/src/api.rs`, `packages/loop_model_core/src/load.rs`, `packages/loop_model_core/src/fault/restore.rs`
  - Needs: T006, T015
  - Wave: 8
  - Blocked by: spec 018, spec 020
  - Done when: `cargo test --release` passes in `packages/loop_model_core` (no behaviour change). Report if `load_solved_fields` rejects a file with only some of the fields of the recipe (plan, "Not verified").
  - Context: Rename `blocked_foliations(recipe)` to `pub(crate) fn blocked_features(recipe: &Recipe) -> BTreeSet<String>` (same content for now); change the callers.
    `pub(crate) fn make_job(def, feature, slot, faults: Option<(&FaultChain, &[usize])>) -> Result<(Job, usize), ModelError>` (ignore `faults` for now).
    `extents.rs`: `pub(crate) fn refresh_faults(recipe, names: &[String], indices: &HashMap<String, usize>, fault_indices: &HashMap<String, usize>, model: &mut Model) -> Result<(), ModelError>` and `pub(crate) fn link_faults(recipe, indices, fault_indices, model: &mut Model)`.
    `Engine`, `Committed` and `load::Loaded` get `fault_indices: HashMap<String, usize>` (name to `Model::chain` index); `commit` and `undo` copy it.
    `UpdateReport::warnings: Vec<String>` (empty). `FaultChain::displacement(&self, fault: usize, world: &[[f64; 3]]) -> Vec<f64>` (stub).
    `Engine::evaluate_displacement(&self, points: &[f64])` and `evaluate_fault_displacement(&self, fault: &str, points: &[f64])`, both `Result<Vec<f64>, ModelError>`. Stubs return an error, never panic.

- [ ] T018 [US1] [M] Test: update with independent uncut faults (FR-004, FR-006, FR-007, SC-003, SC-006, SC-007, SC-008).
  - Files: `packages/loop_model_core/tests/update_fault.rs`
  - Needs: T017
  - Wave: 9
  - Blocked by: spec 018, spec 020
  - Done when: `cargo test --release --test update_fault s3_` in `packages/loop_model_core` FAILS with the stubs, then passes after T027.
  - Context: `#![cfg(feature = "recipe")]`, `StandardFactory`, no `JobSource`; see helpers of `tests/update_foliation.rs`. Names start with `s3_`.
    The first update builds each fault before the foliations it acts on; `report.built` has a fault name one time and `report.reports` has its 3 reports. Unit ids work (FR-013).
    SC-003: 1 faulted and 1 unfaulted foliation: an edit of fault data gives 2 names in `built`; an edit of the unfaulted one gives 1. An edit of faulted foliation data builds it only. Add or remove a fault of a foliation builds that foliation.
    SC-006: flat layers, 1 vertical fault, foliation PLI and P2: at equal z away from the surface, the 2 sides differ by the throw (within 1e-2 of it).
    SC-007: 2 faults with crossing zones, lists `[a, b]` and `[b, a]`: `instructions(..).order` follows the list; the value at a stated point is the unfaulted field at the point restored in that order (`FaultChain::restore`), and the 2 values differ.
    SC-008: `an_fault_throw` to values; they differ by the throw across the fault.
    `instructions` of a faulted foliation with an unbuilt or stale fault: error "fault X is not built; call update".

- [ ] T019 [US3] [M] Test: blocked faults, failures, edge cases and the displacement query (FR-008, FR-011, FR-013).
  - Files: `packages/loop_model_core/tests/update_fault.rs`
  - Needs: T018
  - Wave: 10
  - Blocked by: spec 018, spec 020
  - Done when: `cargo test --release --test update_fault s3_` in `packages/loop_model_core` FAILS with the stubs, then passes after T027.
  - Context: Blocked, with each dependent, while the rest builds: fault with `faults`, `abuts`, `splays` or `regions`; the other end of each such link; a domain fault; a fault cut by a non-foliation or by a blocked source; a fault cut by a surface that it moves. `fault_instructions` of one gives `Blocked`; `evaluate_ids` and the sum of displacement give `UnsupportedEvents`.
    A failed fault solve (`solver_kwargs.maxiter: 1`) restores definition, values and displacement; the error names `<fault>__<c>`.
    Removal of 1 of 2 faults works (index compaction). A fault that no foliation uses is built and evaluated. Displacement 0: frame built, in no `order`, values as with no fault. Zero field coordinate (fallback case): zero values, warning in `report.warnings`.
    `evaluate_displacement` = sum of `evaluate_fault_displacement` over faults with displacement != 0; model units; 0 where no fault acts; a known throw has the expected size and sign (per-fault quantity of Python). `instructions` calls no method factory.
    Point layout and errors as `evaluate_feature` (3n values).

- [ ] T020 [P] [US3] [M] Change the expectations of specs 017 and 018 that faults change.
  - Files: `packages/loop_model_core/tests/update_foliation.rs`, `packages/loop_model_core/tests/engine_update.rs`, `packages/loop_model_core/tests/instructions.rs`, `packages/loop_model_core/tests/solved_fields.rs`, `packages/loop_model_core/tests/unconformity.rs`
  - Needs: T017
  - Wave: 9
  - Blocked by: spec 018, spec 020
  - Done when: `cargo test --release --test update_foliation --test engine_update --test instructions --test solved_fields --test unconformity` in `packages/loop_model_core` fails only in the changed tests, then passes after T027.
  - Context: New behaviour: a faulted foliation is not blocked; a fault-only recipe builds its fault (`engine_update.rs` today expects nothing built and `fault` stale); a fault and a cut of a fault no longer make the model unsupported, unless the fault is blocked.
    A test that needs a blocked feature uses a linked fault (2 faults, one with `"faults": [other]`). A cut from a fault source stays blocked.
    A fault of a changed test needs data (a fault with no data now gives an error "no data").
    Names to look at: `us1_a_fault_blocks_its_foliation_and_the_report_names_both`, `us2_*` blocked tests, `rules_a_blocked_foliation_gives_blocked` (remove `faulted`), the fault cases of `engine_update.rs`.
    Keep the intent of each test. Report each changed expectation.

- [ ] T021 [P] [US1] [M] Test: faulted foliation jobs and fault cuts against Python (SC-001).
  - Files: `packages/loop_model_core/tests/instructions_fault.rs`
  - Needs: T016, T017
  - Wave: 9
  - Blocked by: spec 018, spec 020
  - Done when: `cargo test --release --test instructions_fault -- faulted_ extents_` in `packages/loop_model_core` FAILS with the stubs; then `extents_` passes after T023, the uncut `faulted_` tests after T027 and `faulted_cut_` after T030.
  - Context: `extents_`: `engine.extents(fault)` equals the `cuts` of each `<case>__<fault>.json`, in order, with no solve.
    `faulted_`: copy `recipe.yaml`, `data.csv` and `tests/data/instructions/<case>__faults.fields.npz` (as `<recipe stem>.fields.npz`) to a temporary folder, load with a factory that panics, call `instructions(feature)`, and compare with `<case>__<feature>.json`: support, data, selections, settings, and `order` (the fault names of `job.order`; `vector_order` and the shell order are the same). Tolerance as the `golden_` tests. `engine.extents(feature)` equals `cuts`.
    Names: `faulted_` for cases with no fault cut (and the PLI reference), `faulted_cut_` for `basic_6` and `basic_7` a to d.
    Test names must let a filter select each group. Without a built fault, `instructions` gives the "is not built" error.

- [ ] T022 [P] [US6] [M] Implement the displacement of one fault in the kernel (plan D9).
  - Files: `packages/loop_model_core/src/fault/restore.rs`
  - Needs: T017
  - Wave: 9
  - Blocked by: spec 018, spec 020
  - Done when: `cargo test --release --lib fault::restore` passes in `packages/loop_model_core`, with a unit test of a planar fault with a known throw, a point outside the frame and a point outside a region.
  - Context: `pub fn displacement(&self, fault: usize, world: &[[f64; 3]]) -> Vec<f64>` on `FaultChain`: evaluate the frame, use `displacement_fraction` with free sides (`Side::Free`), multiply by `Fault::displacement`.
    The result is 0 where the frame has no value (outside the support or outside a region of the fault). Model units. The sign is as in Python `FaultSegment.evaluate_displacement` (`LoopStructural/modelling/features/fault/_fault_segment.py:583`).
    Rules: `///` docs; clippy, fmt.

- [ ] T023 [US3] [M] Make the blocked rule, the unsupported event rule and the extents of a fault (plan D3, D5).
  - Files: `packages/loop_model_core/src/instructions/mod.rs`, `packages/loop_model_core/src/api.rs`, `packages/loop_model_core/src/extents.rs`
  - Needs: T019, T020
  - Wave: 11
  - Blocked by: spec 018, spec 020
  - Done when: `cargo test --release --test instructions_fault extents_` and `cargo test --release --lib instructions` pass in `packages/loop_model_core`.
  - Context: `blocked_features`, at start: a fault with `faults`, `abuts`, `splays` or `regions`; each fault that such an entry names; each domain fault, fold frame and other kind that 017/018 block; a fault with a cut whose source is not a foliation; a foliation as in 018, but a fault in `faults` is now allowed (a name that is not a fault still blocks); a fault with a cut whose source depends on that fault.
    Repeat until no change: a feature is blocked if a fault of its list or the source of one of its cuts is blocked.
    `unsupported_events`: also leave out the events of a fault that is not blocked and its cut events. A blocked fault stays an event.
    `Engine::extents` accepts a fault (`extents_of` already reads `cut_by`); a blocked fault gives `Blocked`. `fault_instructions` of a blocked fault gives `Blocked`.

- [ ] T024 [US1] [M] Make `refresh_faults` and `link_faults` for uncut faults (plan D6).
  - Files: `packages/loop_model_core/src/extents.rs`
  - Needs: T023
  - Wave: 12
  - Blocked by: spec 018, spec 020
  - Done when: `cargo test --release --lib extents` passes in `packages/loop_model_core`, with unit tests for the order, a displacement 0 and an unchanged fault (same `Arc`).
  - Context: `refresh_faults`: set profile (`profile_of`), displacement and steps of each named fault from the recipe. Replace the `Arc<Fault>` only if a value differs; clone the frame, never solve. Cut regions come in T030.
    `link_faults`: set `Feature::order` of each built foliation: the chain indices (`fault_indices`) of its `faults` list, in list order, without the faults with displacement 0 (as Python). A fault that is not in the chain is not in the order.
    A profile error is `ModelError::Instructions`. Rules: `///` docs; clippy, fmt.

- [ ] T025 [P] [US1] [M] Make the job of a faulted foliation (plan D6, "Foliation job").
  - Files: `packages/loop_model_core/src/instructions/mod.rs`, `packages/loop_model_core/src/instructions/support.rs`
  - Needs: T021, T023
  - Wave: 12
  - Blocked by: spec 018, spec 020
  - Done when: `cargo test --release --lib instructions` passes in `packages/loop_model_core`, with a unit test that gives `make_job` a hand made fault chain and checks `order` and the grown support.
  - Context: `make_job(def, feature, slot, Some((chain, order)))`: `Job::order`, `Job::vector_order` and `FeatureShell::order` are the chain indices.
    Domain growth with faults: use ALL points of the model box grown by buffer 0.3 on its `nsteps` grid, restored with `FaultChain::restore`, then made local (Python `check_interpolation_geometry`). With no fault, keep the 017 rule of 8 corners.
    `data_restored` stays false: `build_features` restores the rows. This is for FDI, PLI and P2.
    SC-001 compares the result with Python (T021 `faulted_`). If the mesh support of the PLI reference differs, stop and report.
    Rules: `///` docs; clippy, fmt.

- [ ] T026 [US1] [M] Load uncut faults from solved fields (plan D11, load).
  - Files: `packages/loop_model_core/src/load.rs`
  - Needs: T024
  - Wave: 13
  - Blocked by: spec 018, spec 020
  - Done when: `cargo test --release --lib load` and `cargo test --release --test fields_file --test recipe_digest` pass in `packages/loop_model_core`, with unit tests for a fault with and without `__2`.
  - Context: `model_from_fields`: use `blocked_features`; load each fault that is not blocked and has `<name>__0` and `<name>__1` on grids; a missing `__2` is a zero field on the grid of `__0` (a Python file of the fallback case). Profile from `profile_of`. The fault gets a slot in `features` (field of coordinate 0), an entry in `indices` and in `Loaded::fault_indices`.
    Load each foliation that is not blocked and whose faults are all loaded. A file with only some fields loads those; the others stay stale.
    Then call `refresh_faults`, `link_faults`, `apply_extents`; remove each returned (lost) name from `indices`; then `column_groups`.
    A cut fault is not loaded here: T030 adds it. The file is not trusted: an error, never a panic.

- [ ] T027 [US1] [M] Build faults and faulted foliations in `Engine::update` and add the displacement queries (plan D6, D8, D9).
  - Files: `packages/loop_model_core/src/api.rs`
  - Needs: T022, T025, T026, T028
  - Wave: 14
  - Blocked by: spec 018, spec 020
  - Done when: in `packages/loop_model_core`, `cargo test --release --test update_fault s3_`, `--test update_fault gold_uncut_`, `--test instructions_fault faulted_ -- --skip faulted_cut_` and `--test update_foliation --test engine_update --test instructions --test solved_fields --test unconformity` pass. For a golden failure, follow the OP8 note.
  - Context: With a `JobSource`: no change. Else, on a work model: (1) a new chain with the `Arc<Fault>` of each fault that has a field and is not stale, blocked or removed (compacts indices); (2) `link_faults`; (3) for each name of `self.order` that is not blocked and is stale or has no field: a fault: `fault_instructions(def, name, chain.len())`, `build_features(jobs, vec![shell], ..)`, a slot in `features` with coordinate 0; a foliation: `refresh_faults` for its faults, `make_job` with the work model, `build_features(vec![job], vec![], ..)`; (4) `refresh_faults` all, `link_faults`, `apply_extents`, `column_groups`. Run (4) also with 0 jobs.
    `self.model`, `indices`, `fault_indices` change only after all steps pass; `stale` drops only built names; no warm start for a fault. New slots are contiguous from `features.len()`.
    `built` has a fault one time, `reports` its 3; `report.warnings` gets the fault warnings. `NoConvergence`/`Build` name the job `<fault>__<c>`.
    `instructions` of a faulted foliation with a stale or unbuilt fault: `Instructions` "fault X is not built; call update".
    `evaluate_displacement`: sum over faults with displacement != 0; `UnsupportedEvents` if a fault is blocked.

- [ ] T028 [US6] [M] Test: golden displacements and unit ids of the uncut cases (SC-002, SC-010).
  - Files: `packages/loop_model_core/tests/update_fault.rs`
  - Needs: T019
  - Wave: 11
  - Blocked by: spec 018, spec 020
  - Done when: `cargo test --release --test update_fault gold_uncut_` in `packages/loop_model_core` FAILS with the stubs; T027 makes it pass.
  - Context: Names start with `gold_uncut_`. Cases with no fault cut: `an_fault_throw`, `an_fault_tip`, the 6 `ex_fault_*` of SC-001, `ex_advanced_1_map_with_faults`. Build from `../../tests/model_golden/cases/<case>/recipe.yaml` with no solved fields.
    SC-010: `evaluate_fault_displacement` at the cell centres of a (20, 20, 10) grid of the model box, x slowest, against the array `displacement::<fault>` of `reference.npz`, within `1e-3 * abs(displacement)`, for points farther than `1e-3 * largest side` from the surface of coordinate 0 (`abs(f)/norm(grad f)`). Fail if no point is compared or all compared references are 0. Skip a case that stores no displacement and report it.
    SC-002: `ex_advanced_1_map_with_faults`: 100 % of the unit ids equal the array `ids`, for points farther than the same distance from a unit boundary, a cut or a fault surface.
    Read npz with `zip` and `npyz` as `tests/update_foliation.rs` does. Never change a tolerance.

**Checkpoint S3**: `cargo test --release --test update_fault` (`s3_`, `gold_uncut_`) passes.

## Phase 5: Stage S4, cut faults and faulted bases (needs spec 018)

- [ ] T029 [US3] [M] Test: cut faults, faulted bases and the cut golden cases (FR-007, FR-014, SC-002, SC-010).
  - Files: `packages/loop_model_core/tests/update_fault.rs`
  - Needs: T027
  - Wave: 15
  - Blocked by: spec 018, spec 020
  - Done when: `cargo test --release --test update_fault -- s4_ gold_cut_` in `packages/loop_model_core` FAILS before T030, then passes after T030.
  - Context: `s4_`: a cut fault moves points only where the cut keeps it; displacement is 0 outside the cut. A data change of the cut source builds the source and the users of the fault, not the fault (`built`). A faulted foliation as a base: the cut foliation has NaN where the base, with the base faults applied, says so (flat layers with a known level and throw). A faulted foliation that is cut. A load of such a saved Python or fields file keeps the cuts. A cycle (fault cut by a surface that it moves) is blocked.
    `gold_cut_`: `ex_basic_6_unconformities_and_faults` and `ex_basic_7_fault_parameters_a` to `_d`: SC-002 unit ids and SC-010 displacements, with the rules of the `gold_uncut_` tests (also leave out points near a cut). These cases have faulted bases that cut (`strati`, `nconf`).
    `ex_basic_7_fault_parameters_b` failed a golden gate before: follow the OP8 note of `tasks.md`; do not change a tolerance.

- [ ] T030 [US3] [M] Apply the cuts of faults in the update and in the load (plan D7, D11 load).
  - Files: `packages/loop_model_core/src/extents.rs`, `packages/loop_model_core/src/load.rs`, `packages/loop_model_core/src/api.rs`
  - Needs: T029
  - Wave: 16
  - Blocked by: spec 018, spec 020
  - Done when: in `packages/loop_model_core`, `cargo test --release --test update_fault -- s3_ s4_ gold_`, `cargo test --release --test instructions_fault` and `cargo test --release --test update_foliation --test engine_update --test fields_file --test solved_fields --test unconformity` pass.
  - Context: `refresh_faults` sets the cut regions: `Region::Unconformity { field: Arc of the base field, faults: order of the base, value, sign: keep == Keep::Below }`, 3 equal lists in `Fault::regions` (and `FaultShell::regions`). Use the same region function as `apply_extents`.
    `refresh_faults` runs before each user job, because the data restore and the domain growth read the regions. A new solve of the base replaces the copy; the frame is not solved.
    A faulted base: `link_faults` runs before `apply_extents`, so the region restores with the faults of the base.
    Load: now also load a cut fault whose cut sources are loaded (the base field must exist before `refresh_faults`).
    If a cut source has no field, the fault is not loaded and stays stale.

**Checkpoint S4**: `cargo test --release --test update_fault -- s4_ gold_cut_` and `--test instructions_fault` pass.

## Phase 6: Stage S5, fault edits (needs spec 018)

- [ ] T031 [P] [US2] [S] Add the 4 fault `Edit` variants as stubs.
  - Files: `packages/loop_model_core/src/edit.rs`
  - Needs: T027
  - Wave: 15
  - Blocked by: spec 018, spec 020
  - Done when: `cargo test --release --test edit` passes in `packages/loop_model_core`.
  - Context: Add to `pub enum Edit`, each variant and field with a `///` doc:
    `FaultDisplacement { fault: String, value: f64 }`, `FaultProfile { fault: String, profile: Option<recipe::Profile> }`, `FaultSteps { fault: String, steps: Option<i64> }`, `GeometryUpdates { fault: String, updates: Option<Vec<GeometryUpdate>> }`.
    `GeometryUpdate` and `Profile` are in `crate::recipe`.
    In `apply`, the 4 arms return `Err(edit_error("not supported"))`. Change nothing else.

- [ ] T032 [US2] [M] Test: the fault edits and the features that they solve (FR-006, FR-015, SC-011).
  - Files: `packages/loop_model_core/tests/update_fault.rs`, `packages/loop_model_core/tests/edit.rs`
  - Needs: T029, T031
  - Wave: 16
  - Blocked by: spec 018, spec 020
  - Done when: `cargo test --release --test update_fault s5_` and `cargo test --release --test edit` in `packages/loop_model_core` FAIL in the new tests, then pass after T033.
  - Context: Model: 1 fault, 1 faulted foliation, 1 unfaulted foliation.
    1 test for each variant, with `report.built` and `report.reports.len()`: displacement, profile and steps solve only the features that the fault acts on, never the fault frame; geometry updates solve the frame and those features. New values and displacement follow the edit.
    Also: displacement 0 to nonzero and back; a fault that acts on nothing (no solve, `evaluate_displacement` changes); data and setting edits of a fault solve the fault and its users only.
    `edit.rs`: rejected edits leave the engine unchanged: unknown name, a name that is not a fault, a number that is not finite, `steps < 1`, a bad cubic profile (fewer than 3 constraints, `ModelError::Instructions`). `None` removes the entry.
    A failed update after an edit restores the definition and the displacement.

- [ ] T033 [US2] [M] Implement the 4 fault edits (plan D10).
  - Files: `packages/loop_model_core/src/edit.rs`
  - Needs: T032
  - Wave: 17
  - Blocked by: spec 018, spec 020
  - Done when: `cargo test --release --test update_fault s5_` and `cargo test --release --test edit --test impact` pass in `packages/loop_model_core`.
  - Context: Checks: the name is a fault; numbers are finite (`check_finite`); `steps >= 1`; a profile passes `crate::instructions::profile_of` (build a `FaultEntry` copy with the new profile).
    Direct effect: `(fault, Effect::ExtentOnly)` for displacement, profile and steps; `(fault, Effect::NewSolve)` for geometry updates. Do not change `impact.rs`: it gives `NewSolve` to each user, and an `ExtentOnly` source is not stale.
    Data and setting edits of a fault stay `NewSolve`.
    If a test needs a change of `api.rs`, stop and report.

**Checkpoint S5**: `cargo test --release --test update_fault s5_` passes.

## Phase 7: Stage S6, save and load (needs spec 018)

- [ ] T034 [US5] [M] Test: save and load of a faulted model (FR-010, FR-013, SC-005).
  - Files: `packages/loop_model_core/tests/update_fault.rs`, `packages/loop_model_core/tests/solved_fields.rs`
  - Needs: T030, T032
  - Wave: 17
  - Blocked by: spec 018, spec 020
  - Done when: `cargo test --release --test update_fault s6_` in `packages/loop_model_core` FAILS before T035, then passes after T035.
  - Context: `s6_`: build `../../tests/model_golden/cases/ex_basic_7_fault_parameters_a/recipe.yaml`, `save_with_fields`, load with a factory that panics: `stale()` empty, 0 solves, equal unit ids, each foliation value and `evaluate_displacement` within `1e-8 * largest box side`, equal NaN points.
    The fields file has `<fault>__0`, `__1`, `__2` for each fault, also a fault that no foliation uses.
    Refusals before any file changes, as in 017: pending edits or a stale fault that is not blocked (`PendingEdits`); a blocked fault (`Blocked` or `UnsupportedEvents`).
    A save after an edit of the displacement only, with an update, loads the new displacement.

- [ ] T035 [US5] [M] Write the fault fields in `save_with_fields` (plan D11, save).
  - Files: `packages/loop_model_core/src/api.rs`
  - Needs: T034
  - Wave: 18
  - Blocked by: spec 018, spec 020
  - Done when: `cargo test --release --test update_fault s6_` and `cargo test --release --test solved_fields --test fields_file` pass in `packages/loop_model_core`.
  - Context: `solved_fields`: for each built fault write the 3 grid fields of `model.chain.faults[fault_indices[name]].frame` as `<fault>__0`, `__1`, `__2`, with the writer of 017 grid fields. The slot of the fault in `features` is not written under the fault name.
    The `PendingEdits` check includes stale faults that are not blocked. The blocked check uses `blocked_features`.
    Python reads the fields of its builders and ignores an extra array. The format does not change.
    Rules: `///` docs; clippy, fmt.

- [~] T036 [US5] [M] Check that Python loads a saved faulted model (SC-005). Removed: spec 020 saves recipe version 3 only, and Python 1.x does not read it.
  - Files: `packages/loop_model_core/examples/build_recipe.rs`, `tests/native/test_instruction_fixtures.py`
  - Needs: T035
  - Wave: 19
  - Blocked by: spec 018
  - Done when: `pytest tests/native/test_instruction_fixtures.py` passes and the new test runs (does not skip). If Python cannot load the model or a value differs, STOP and report.
  - Context: `build_recipe`: add the key `displacement` to `<OUTPUT>.values.json`: for each fault in `report.built`, `evaluate_fault_displacement` at the same points. Put only foliations in the key `features` (the 017 tests compare it).
    New Python test for `ex_basic_7_fault_parameters_a`: run the example (as `test_python_loads_the_built_model`), `GeologicalModel.load_recipe`, with a build as a failure; compare each foliation value (NaN equals NaN) and `model[fault].evaluate_displacement(points)` within `1e-8 * size`. Some values must be finite and some displacement not 0.
    Skip only with no cargo. Rules: numpy docstrings, type hints, py39, `black`.

**Checkpoint S6**: `cargo test --release --test update_fault s6_` and the pytest file pass.

## Phase 8: Finish

- [ ] T037 [Finish] [S] Record the stage status in `ROADMAP.md`.
  - Files: `ROADMAP.md`
  - Needs: T033, T035
  - Wave: 19
  - Blocked by: spec 018, spec 020
  - Done when: `git diff ROADMAP.md` shows only the change of the 019 status in "One spec for each step".
  - Context: In the numbered list, change item 4 (Fault) to the form of items 1 and 2: `specs/019-native-fault`, "Built on branch `<the branch of this build>`". Content: FDI fault frames, independent and cut faults, faulted FDI, PLI and P2 foliations, displacement query, fault edits, solved fields. Not built: PLI and P2 fault frames (next spec), linked faults, splays, domain faults, `regions` entries. In the paragraph after the list, remove "(drafts, 2026-12-09)" for step 4 only. Simplified Technical English.

- [ ] T038 [Finish] [M] Run the final checks and write `verification.md`.
  - Files: `specs/019-native-fault/verification.md`
  - Needs: T037
  - Wave: 20
  - Blocked by: spec 018, spec 020
  - Done when: `verification.md` lists each command with its result and each FR and SC with its test, and there is no new failure against `baseline.md`.
  - Context: From the repository root: `cargo fmt --all --check`; `cargo clippy --workspace --all-targets -- -D warnings` (also `--features parallel`); `cargo test --workspace --release` (also `--features parallel`); `python3 packages/loop_common_core/tools/check_layers.py`; `ruff check LoopStructural packages`; `black --check` on the changed Python files; `pytest`; `pytest -m golden_slow`; `pytest tests/native/test_instruction_fixtures.py` (after `maturin develop`).
    FR-012: the Rust tests run with no Python.
    Record the golden results of SC-002 and SC-010 for each case, and the limits of the plan "Gaps and limits".
    Pass rule: no new failed test and no new ruff error. Say what was not run. Change no code.

## Wave table

| Wave | Tasks | Tier [S] | Tier [M] |
|---|---|---|---|
| 1 | T001 | 0 | 1 |
| 2 | T002, T005, T007, T009 | 2 | 2 |
| 3 | T003, T008 | 0 | 2 |
| 4 | T004, T010, T016 | 0 | 3 |
| 5 | T006, T011, T012, T013 | 1 | 3 |
| 6 | T014 | 0 | 1 |
| 7 | T015 | 0 | 1 |
| 8 | T017 | 0 | 1 |
| 9 | T018, T020, T021, T022 | 0 | 4 |
| 10 | T019 | 0 | 1 |
| 11 | T023, T028 | 0 | 2 |
| 12 | T024, T025 | 0 | 2 |
| 13 | T026 | 0 | 1 |
| 14 | T027 | 0 | 1 |
| 15 | T029, T031 | 1 | 1 |
| 16 | T030, T032 | 0 | 2 |
| 17 | T033, T034 | 0 | 2 |
| 18 | T035 | 0 | 1 |
| 19 | T037 | 1 | 0 |
| 20 | T038 | 0 | 1 |

## Critical path

T001 -> T007 -> T008 -> T010 -> T011 -> T014 -> T015 -> T017 -> T018 -> T019 -> T023 -> T024 -> T026 -> T027 -> T029 -> T030 -> T034 -> T035 -> T037 -> T038

## Dependencies

- T001 first. All tasks wait for spec 020 (and T016 to T038 for spec 018).
- S1: T002 -> T003 -> T004 -> T006; T005 -> T006.
- S2: T007 -> T008; T009; then T010 -> T011 -> T014 -> T015; T012, T013 -> T015.
- S3: T016 -> T021; T017 -> T018 -> T019 -> T023 -> T024 -> T026 -> T027;
  T020 -> T023; T021, T023 -> T025 -> T027; T022 -> T027; T019 -> T028 -> T027.
- S4: T029 -> T030.
- S5: T031 -> T032 -> T033.
- S6: T034 -> T035 (T036 removed by the cascade from spec 020).
- Finish: T037 -> T038.
