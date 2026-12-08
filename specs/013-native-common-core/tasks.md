# Tasks: Native common core and the Rust-only end state

**Input**: `specs/013-native-common-core/` (`spec.md`, `plan.md`)
**Prerequisites**: `plan.md` (required), `spec.md` (required for the user stories), pull request 431 (spec 007) and specs 009 to 012 merged, golden suite of spec 008 passing

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Orchestrator notes

- Run this file with the spec-orchestrator skill. It has the rules for the
  worktree, the sub agents, the checks and the commits.
- Waves: 22. Tiers: [S] = simple model, [M] = standard model.
- Do not start a task with "Blocked by".
- Start condition: T001 checks that the 007 and 009 to 012 code is on the base branch. The task ids in the Open points table of `plan.md` are provisional; this file has the real ids.
- Constitution rules for every task: numpy-style docstrings and type hints in new Python code; lint target py39; the public `GeologicalModel` API does not change in 1.x (stages S1 to S5 change no 1.x Python behaviour); merge gate `pytest` and `ruff check LoopStructural packages`. Rust: `///` doc comments on public items; `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass.
- Rust commands run from the repository root (root workspace from T003) with `-p <crate>`. Python tests that need a binding first run `maturin develop --release -m packages/<binding crate>/Cargo.toml`.
- Parallel work: T032, T033 and T034 (binding crates) run together; the hot files (root `Cargo.toml`, `native.yml`, the solver `Cargo.toml` and `lib.rs`) are each edited by one task (T003, T004 and T035, T032). The Python tasks T037 to T039, T042 and T044 need no Rust and start in wave 1 or 2, beside the Rust chain. T040 and T041 need the binding of T034. The CI steps for the layer check and the example are added by T035, so they run in CI only after stage S5.
- Stage S6 (T037 to T046) runs on the 2.0 branch (OP9); its Python tasks work on that branch while stages S1 to S5 are built on the 1.x branch, and the Rust stages are merged into the 2.0 branch before T040. Stages S1 to S5 each merge alone; the golden suite of spec 008 is the gate of each stage. Do not change a tolerance of spec 008: stop and report.
- The open points OP1 to OP11 of `plan.md` have defaults. The tasks use the defaults. T043 waits for spec 010 (its gate passed). Gap G1 (Rust build with no solved-field file) has no task: it needs a new spec.

## Phase 1: Setup and baseline

- [x] T001 [P] [Setup] [M] Check the start condition and measure the SC-004 baseline (OP10).
  - Files: `specs/013-native-common-core/measurements.md`
  - Needs: none
  - Wave: 1
  - Done when: `measurements.md` has the sections "Start" and "Baseline"; or the task stops and reports what is missing.
  - Context: Start check: these must exist on the base branch: `packages/loop_model_core/src/model/build.rs` (`Job`, `Grid`),
    `packages/loop_model_core/src/mesh/mod.rs` (`TetraSupport`), `packages/loop_model_core/src/fault/grid_field.rs` (`GridField`),
    `LoopStructural/modelling/core/_native_model.py`, `tests/model_golden/`. If one is missing, write nothing and stop.
    Baseline: run the claudius benchmark of spec 010 FR-010 (see `specs/010-native-model-build/measurements.md` for the command and the case;
    `scripts/native_claudius.py` is the script), median of 3 runs, no profiler, same thread count as T036 will use. Write CPU, thread count,
    commit hash, the three times and the median. T036 compares with 1.05 x the median.

- [x] T002 [P] [Setup] [M] Read the unread model-crate modules and write the move list (OP1, FR-016, FR-017).
  - Files: `specs/013-native-common-core/move-list.md`
  - Needs: none
  - Wave: 1
  - Done when: `move-list.md` has a table with one row for each function of the five modules and a target for each row.
  - Context: Read `packages/loop_model_core/src/model/build.rs`, `constraints.rs`, `mesh_rows.rs`, `restore_data.rs` and `fold.rs`.
    For each function write: name, file, target, reason. Targets: `solver: fdi_method` (builds rows of a matrix, or calls `Problem`),
    `stays` (restores points through faults, chooses constraints, builds evaluators), `exception: spec 015` (mesh and fold rows),
    `common` (uses a copy of grid, mesh, transform or bounds, see the plan "Move list").
    Also list each use of `Grid`, `GridField`, `Bounds`, `local_origin`, `local_rotation` and `loop_interpolation_core::` with file and line.
    A function that fits no target: write the question in a section "Questions" and stop the task.
    Rule FR-016: the model crate builds no matrix rows. Rule FR-017: geology that changes data stays in the model crate.

## Phase 2: Stage S1, workspace and common crate

- [x] T003 [P] [Found] [M] Make the root workspace and the common crate; move `CoreError`, `SolveReport` and `StructuredGrid3D` into it (FR-001, FR-003, FR-011).
  - Files: `Cargo.toml`, `Cargo.lock`, `packages/loop_common_core/Cargo.toml`, `packages/loop_common_core/src/lib.rs`, `packages/loop_common_core/src/error.rs`, `packages/loop_common_core/src/report.rs`, `packages/loop_common_core/src/grid.rs`, `packages/loop_interpolation_core/Cargo.toml`, `packages/loop_interpolation_core/Cargo.lock`, `packages/loop_interpolation_core/src/lib.rs`, `packages/loop_interpolation_core/src/error.rs`, `packages/loop_interpolation_core/src/grid.rs`, `packages/loop_interpolation_core/src/report.rs`, `packages/loop_interpolation_core/src/field.rs`, `packages/loop_interpolation_core/src/problem.rs`, `packages/loop_interpolation_core/src/interpolator.rs`, `packages/loop_interpolation_core/src/session.rs`, `packages/loop_interpolation_core/src/memory.rs`, `packages/loop_model_core/Cargo.toml`, `packages/loop_model_core/Cargo.lock`, `.dev-tools/project.json`, `packages/loop_interpolation_core_py/Cargo.toml`, `packages/loop_interpolation_core_py/src/lib.rs`, `packages/loop_interpolation_core_wasm/Cargo.toml`, `packages/loop_interpolation_core_wasm/src/lib.rs`, `packages/loop_model_core_py/Cargo.toml`, `packages/loop_model_core_py/src/lib.rs`, `packages/loop_common_core_py/Cargo.toml`, `packages/loop_common_core_py/src/lib.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo test --workspace --release` passes (all solver and model tests), and `cargo build -p loop-interpolation-core --release --features python` and `--features wasm --target wasm32-unknown-unknown` build.
  - Context: Root `Cargo.toml`: `[workspace] resolver = "3"`, members: ALL seven crates now: `packages/loop_common_core`, `packages/loop_interpolation_core`, `packages/loop_model_core`, `packages/loop_interpolation_core_py`, `packages/loop_interpolation_core_wasm`, `packages/loop_model_core_py`, `packages/loop_common_core_py` (hot file: no later task edits it);
    `[workspace.package] version = "0.1.0" edition = "2024"`; `[workspace.dependencies]` `loop-common-core`, `loop-interpolation-core`, `loop-model-core` (paths), `rayon = "1.10"`, `pyo3 = { version = "0.29", features = ["extension-module", "abi3-py39"] }`, `numpy = "0.29"`, `wasm-bindgen = "0.2"`;
    the 4 binding crates are stubs: `Cargo.toml` (`name` = `loop-interpolation-core-py`, `loop-interpolation-core-wasm`, `loop-model-core-py`, `loop-common-core-py`; `version.workspace = true`, `edition.workspace = true`; `[lib] name` = the folder name, `crate-type = ["cdylib"]`; no dependencies) and `src/lib.rs` holding one comment `// stub: filled by T032, T033 or T034`;
    move `[profile.wasm-size]` here from the solver `Cargo.toml` (same keys). Delete the two per-crate `Cargo.lock` files.
    New crate `loop-common-core` (lib `loop_common_core`, edition and version from the workspace, feature `parallel = ["dep:rayon"]`, no other dependency).
    Move unchanged: `src/error.rs` (`CoreError`, `BoundKind`, `ViolatedConstraint`), `StructuredGrid3D` (all methods) from the solver `grid.rs`,
    and `SolveReport` from `report.rs` (solver keeps `Progress`, `Stage`, `Step`, `MemoryEstimate`). Solver `lib.rs` re-exports the moved names with `pub use loop_common_core::...`.
    No logic change. Solver and model crates depend on `loop-common-core.workspace = true`; keep the solver `python` and `wasm` features (T032 and T033 move them).
    Make `pub` the solver items that the model crate used through `pub(crate)` if the compiler asks. `.dev-tools/project.json`: add build packages `packages/loop_common_core`
    and `packages/loop_model_core` with the commands of `packages/loop_interpolation_core` (cargo check, cargo test --release, cargo fmt --check, cargo clippy --all-targets -- -D warnings).

- [x] T004 [P] [Found] [M] Update CI and the wasm script for the workspace (D9).
  - Files: `.github/workflows/native.yml`, `.github/workflows/core-wheels.yml`, `packages/loop_interpolation_core/scripts/build_wasm.sh`
  - Needs: T003
  - Wave: 3
  - Done when: `bash packages/loop_interpolation_core/scripts/build_wasm.sh` builds the wasm package from the root workspace, and `native.yml` names no `packages/loop_interpolation_core/Cargo.lock`.
  - Context: `native.yml`: replace `MANIFEST: packages/loop_interpolation_core/Cargo.toml` by the root manifest (`Cargo.toml`) and use `--workspace` in fmt, clippy (features default, `parallel`)
    and `cargo test --release` (default and `--features parallel`). Keep the `python` and `wasm` clippy steps with `-p loop-interpolation-core --features python|wasm`.
    Cache key and the wasm-bindgen version read use the root `Cargo.lock`. Add `packages/loop_common_core/**`, `packages/loop_model_core/**`, `Cargo.toml`, `Cargo.lock` to the path filters.
    `build_wasm.sh`: `cargo build --profile wasm-size --target wasm32-unknown-unknown -p loop-interpolation-core --features wasm`; the target dir comes from `cargo metadata` of the root.
    `core-wheels.yml`: keep `-m packages/loop_interpolation_core/Cargo.toml` (maturin accepts a workspace member). Do not change the wasm test.

## Phase 3: Stage S2, common types and rules (story 1)

- [x] T005 [P] [Found] [M] Add the stubs of the new common modules and the two error variants (D2).
  - Files: `packages/loop_common_core/src/lib.rs`, `packages/loop_common_core/src/error.rs`, `packages/loop_common_core/src/report.rs`, `packages/loop_common_core/src/bbox.rs`, `packages/loop_common_core/src/transform.rs`, `packages/loop_common_core/src/observation.rs`, `packages/loop_common_core/src/evaluate.rs`, `packages/loop_common_core/src/support_constraint.rs`, `packages/loop_common_core/src/interpolator.rs`, `packages/loop_common_core/src/factory.rs`, `packages/loop_common_core/src/support_rules.rs`
  - Needs: T003
  - Wave: 3
  - Done when: `cargo check -p loop-common-core --all-targets` and `cargo check -p loop-common-core --target wasm32-unknown-unknown` pass, and `cargo test --workspace --release --no-run` builds.
  - Context: Write the items exactly as in the "Common crate" block (D2) of `plan.md`: `BoundingBox`, `RigidTransform` (private fields `origin`, `rotation`; `IDENTITY`, `new`, `from_optional`,
    `to_local`, `to_world`, `vector_to_local`, `vector_to_world`), `Observation` (7 variants) and `ObservationKind`, `ScalarEvaluator`, `VectorEvaluator`, `RegionEvaluator`,
    `SupportConstraint` (4 variants, `Arc<dyn ...>`) and `SupportConstraintKind`, `SettingValue`, `setting::{TOL, MAX_ITER, PRECISION, RIDGE_FACTOR, REGULARISATION, CONSTANT_NORM, CONSTANT_NORM_ITERATIONS}`,
    `Capabilities { method: &'static str, observations: Vec<ObservationKind>, support_constraints: Vec<SupportConstraintKind>, settings: Vec<&'static str> }`, trait `Interpolator`
    (`capabilities, add_observation, add_support_constraint, set_setting, set_start, solve, values, evaluate, evaluate_gradient`), `SupportSpec::{Grid{grid,frame}, Tetra(Arc<TetraSupportPlaceholder>)}` and trait `MethodFactory`.
    `TetraSupportPlaceholder` is `pub struct TetraSupportPlaceholder;` in `factory.rs`; T023 replaces it by the real mesh type.
    Function bodies: `todo!()`. In `error.rs` add `UnsupportedConstraint { kind: String, method: String }` and `UnsupportedSetting { setting: String, method: String }` to `CoreError`;
    their `Display` arms write an empty string for now (T015 writes them). In `report.rs` add `DroppedCount { constraint: String, count: usize }` and the field `dropped: Vec<DroppedCount>` to `SolveReport`
    (fix each place in the solver crate that builds a `SolveReport` with `dropped: Vec::new()`). `lib.rs` declares all modules `pub`. `///` doc comment on each public item.

- [x] T006 [P] [US1] [S] Test: `RigidTransform` rules (FR-002, spec 005 contract).
  - Files: `packages/loop_common_core/tests/transform.rs`
  - Needs: T005
  - Wave: 4
  - Done when: `cargo test -p loop-common-core --release --test transform` fails (`todo!()` panics) before T010 and passes after it.
  - Context: API: `RigidTransform::new(origin: [f64;3], rotation: [[f64;3];3]) -> Result<Self, CoreError>`, `IDENTITY`, `to_local(p)`, `to_world(q)`, `vector_to_local(v)`, `vector_to_world(v)`,
    `from_optional(Option<[f64;3]>, Option<[[f64;3];3]>) -> Result<Option<Self>, CoreError>` (both None gives `Ok(None)`).
    Tests: (1) `R = [[0,1,0],[-1,0,0],[0,0,1]]`, origin `[1,2,3]`: `to_local([2,2,3]) == [0,-1,0]` to 1e-12;
    (2) `to_world(to_local(p)) == p` for 100 fixed points to 1e-12; (3) `vector_to_local` ignores the origin; (4) a matrix with determinant -1, and a matrix with a row of length 2, give `Err(CoreError::InvalidInput{..})`;
    (5) `IDENTITY.to_local(p) == p`; (6) `from_optional(Some(o), None)` and `(None, Some(r))` use zero origin and identity rotation for the missing value.

- [x] T007 [P] [US1] [S] Test: `BoundingBox` rules.
  - Files: `packages/loop_common_core/tests/bbox.rs`
  - Needs: T005
  - Wave: 4
  - Done when: `cargo test -p loop-common-core --release --test bbox` fails before T011 and passes after it.
  - Context: API: `BoundingBox::new(origin: [f64;3], maximum: [f64;3]) -> Result<Self, CoreError>`, `contains(&self, p: [f64;3]) -> bool`, `extent(&self) -> [f64;3]`.
    Tests: `new([0,0,0],[1,2,3])` is Ok and `extent == [1,2,3]`; `maximum` equal to `origin` on one axis gives `Err(CoreError::InvalidInput{..})`;
    a NaN in `origin` gives Err; `contains` is true on the corners and false for `[1.0001, 0, 0]` and for a NaN point.

- [x] T008 [P] [US1] [S] Test: `support_rules` (FR-023).
  - Files: `packages/loop_common_core/tests/support_rules.rs`
  - Needs: T005
  - Wave: 4
  - Done when: `cargo test -p loop-common-core --release --test support_rules` fails before T012 and passes after it.
  - Context: API: `finite_locations(values: &[f64]) -> (Vec<usize>, usize)` returns the indices of the finite values and the count of non-finite values;
    `drop_report(name: &str, dropped: usize) -> Option<DroppedCount>` returns None for 0, else `Some(DroppedCount{constraint: name.to_string(), count: dropped})`.
    Test: `[1.0, NaN, 2.0, f64::INFINITY, NaN]` gives `(vec![0,2], 3)`; `drop_report("fixed_values", 3)` has count 3; `drop_report("x", 0)` is None.

- [x] T009 [P] [US1] [S] Test: `Observation` kind and length.
  - Files: `packages/loop_common_core/tests/observation.rs`
  - Needs: T005
  - Wave: 4
  - Done when: `cargo test -p loop-common-core --release --test observation` fails before T013 and passes after it.
  - Context: API: `Observation::kind(&self) -> ObservationKind`, `Observation::len(&self) -> usize` (number of points: `points.len() / 3`; `PairBound`: `points_a.len() / 3`).
    Variants (fields): `Value{points,values,weights}`, `Gradient{points,vectors,weights}`, `Normal{points,vectors,weights}`, `Tangent{points,vectors,weights}`,
    `Interface{points,ids,weight:f64}`, `ValueBound{points,lower,upper,weights}`, `PairBound{points_a,points_b,lower,upper,weights}`. `ObservationKind` has the same 7 names.
    Test: one value of each variant with 2 points: `kind()` is the matching kind and `len() == 2`.

- [x] T010 [P] [US1] [S] Implement `RigidTransform` (FR-002).
  - Files: `packages/loop_common_core/src/transform.rs`
  - Needs: T006
  - Wave: 5
  - Done when: `cargo test -p loop-common-core --release --test transform` passes.
  - Context: `to_local(p) = R (p - origin)`: `out[i] = sum_j R[i][j] * (p[j] - origin[j])`. `to_world(q) = R^T q + origin`: `out[j] = sum_i R[i][j] * q[i] + origin[j]`.
    `vector_to_local(v) = R v`; `vector_to_world(v) = R^T v`. `IDENTITY` has origin zero and the identity matrix.
    `new` checks that every entry is finite, `max |R R^T - I| <= 1e-10` and `|det R - 1| <= 1e-10` (the rule of Python `validate_rigid_rotation`, atol 1e-10).
    Error: `CoreError::InvalidInput { constraint: "rotation".into(), reason }`. `from_optional`: missing origin is zero, missing rotation is the identity; both None gives `Ok(None)`.
    `///` doc comment on each public item.

- [x] T011 [P] [US1] [S] Implement `BoundingBox` (FR-002).
  - Files: `packages/loop_common_core/src/bbox.rs`
  - Needs: T007
  - Wave: 5
  - Done when: `cargo test -p loop-common-core --release --test bbox` passes.
  - Context: `new`: all six numbers finite and `maximum[i] > origin[i]` on each axis, else `CoreError::InvalidInput { constraint: "bounding_box".into(), reason }`.
    `contains(p)`: `origin[i] <= p[i] <= maximum[i]` on each axis (false for NaN). `extent() = maximum - origin`.

- [x] T012 [P] [US1] [S] Implement `support_rules` (FR-023).
  - Files: `packages/loop_common_core/src/support_rules.rs`
  - Needs: T008
  - Wave: 5
  - Done when: `cargo test -p loop-common-core --release --test support_rules` passes.
  - Context: `finite_locations`: indices `i` with `values[i].is_finite()`, and the count of the others. `drop_report`: None when `dropped == 0`, else `Some(DroppedCount { constraint: name.to_string(), count: dropped })`.

- [x] T013 [P] [US1] [S] Implement `Observation::kind` and `Observation::len` (FR-013).
  - Files: `packages/loop_common_core/src/observation.rs`
  - Needs: T009
  - Wave: 5
  - Done when: `cargo test -p loop-common-core --release --test observation` passes.
  - Context: `kind`: match each variant to the `ObservationKind` of the same name. `len`: `points.len() / 3`; for `PairBound` use `points_a.len() / 3`.

- [x] T014 [P] [US1] [S] Test: error text of the unsupported kind and setting (FR-015).
  - Files: `packages/loop_common_core/tests/error_text.rs`
  - Needs: T005
  - Wave: 4
  - Done when: `cargo test -p loop-common-core --release --test error_text` fails before T015 and passes after it.
  - Context: `CoreError::UnsupportedConstraint { kind: "gradient_norm".into(), method: "fdi".into() }.to_string() == "method fdi does not support the constraint kind gradient_norm"`.
    `CoreError::UnsupportedSetting { setting: "constant_norm".into(), method: "fdi".into() }.to_string() == "method fdi does not support the setting constant_norm"`.

- [x] T015 [P] [US1] [S] Write the `Display` text of the two new error variants (FR-015).
  - Files: `packages/loop_common_core/src/error.rs`
  - Needs: T014
  - Wave: 5
  - Done when: `cargo test -p loop-common-core --release --test error_text` passes.
  - Context: In `impl fmt::Display for CoreError`: `UnsupportedConstraint { kind, method }` writes `method {method} does not support the constraint kind {kind}`;
    `UnsupportedSetting { setting, method }` writes `method {method} does not support the setting {setting}`.

## Phase 4: Stage S3, FDI method and the model without row code (story 1)

- [x] T016 [P] [US1] [S] Add the stub of `FdiMethod` and `Factory` (D7).
  - Files: `packages/loop_interpolation_core/src/fdi_method.rs`, `packages/loop_interpolation_core/src/lib.rs`
  - Needs: T005
  - Wave: 4
  - Done when: `cargo check -p loop-interpolation-core --all-targets` passes.
  - Context: `pub struct FdiMethod { grid: StructuredGrid3D, frame: Option<RigidTransform>, caps: Capabilities }`; `impl FdiMethod { pub fn new(grid: StructuredGrid3D, frame: Option<RigidTransform>) -> Result<Self, CoreError> }`;
    `impl Interpolator for FdiMethod` (all methods `todo!()`); `pub struct Factory;` `impl MethodFactory for Factory { fn create(&self, method: &str, support: &SupportSpec) -> Result<Box<dyn Interpolator>, CoreError> }` with `todo!()`.
    `lib.rs`: `pub mod fdi_method;`. Imports from `loop_common_core::{interpolator::*, factory::*, transform::RigidTransform, grid::StructuredGrid3D, error::CoreError}`.

- [x] T017 [US1] [M] Test: `FdiMethod` capabilities, errors, observations, warm start and the dropped count (FR-014, FR-015, FR-023).
  - Files: `packages/loop_interpolation_core/tests/fdi_method.rs`, `packages/loop_interpolation_core/tests/dropped_report.rs`
  - Needs: T010, T012, T016
  - Wave: 6
  - Done when: `cargo test -p loop-interpolation-core --release --test fdi_method --test dropped_report` fails (`todo!()`) before T018 and passes after T019.
  - Context: Tests in `fdi_method.rs`: (1) `capabilities().method == "fdi"` and the observations list has all 7 kinds; (2) `add_support_constraint(GradientNorm{..})` returns `Err(CoreError::UnsupportedConstraint{kind:"gradient_norm", method:"fdi"})`;
    (3) `set_setting("constant_norm", Bool(true))` returns `UnsupportedSetting`; (4) a 6x6x6 grid, 20 `Value` points of the plane `z`, `solve()`, `evaluate` at the same points within 1e-4 of the values, and the same field as a direct `Problem` call with the same inputs (1e-12);
    (5) after `solve()`, `set_start(values().to_vec())` then `solve()` again needs at most 2 iterations. Tests in `dropped_report.rs`: a `FixedValues` constraint with a `ScalarEvaluator` that returns NaN at 3 nodes
    gives `report.dropped == [DroppedCount{constraint:"fixed_values", count:3}]` (spec acceptance scenario 4). Use small test structs that implement the evaluator traits.

- [x] T018 [US1] [M] Implement `FdiMethod` observations, settings, solve and evaluate; implement `Factory` (D7, FR-014, FR-016).
  - Files: `packages/loop_interpolation_core/src/fdi_method.rs`
  - Needs: T017
  - Wave: 7
  - Done when: `cargo test -p loop-interpolation-core --release --test fdi_method` passes the tests (1) to (5) that do not use support constraints.
  - Context: Each `Observation` maps to the `Problem::add_*` method of the same name (`Value`->`add_value`, `Gradient`->`add_gradient`, `Normal`->`add_normal`, `Tangent`->`add_tangent`, `Interface`->`add_interface`, `ValueBound`->`add_value_bound`, `PairBound`->`add_pair_bound`).
    Capabilities: all 7 observation kinds; settings `tol`, `max_iter`, `precision` (Text `f64`|`f32`), `ridge_factor`, `regularisation`. `GradientNorm` is not listed. A kind not in the list gives `UnsupportedConstraint` before any row is added.
    Keep the added observations in a `Vec<Observation>` so a second `solve` can rebuild the `Problem` (`Problem::solve` consumes it); `set_start` stores the start vector and calls `Problem::set_start`.
    `solve` returns the `SolveReport` of `Problem::solve`; keep the `Field`; `values()` is the field values as f64; `evaluate` and `evaluate_gradient` call `Field::evaluate` and `Field::evaluate_gradient`.
    The `Problem` uses the world frame of the grid. The `frame` is used only by the support constraints (T019). `Factory::create("fdi", SupportSpec::Grid{..})` returns `FdiMethod`; any other name or support gives `CoreError::UnsupportedSetting{setting:"method", method: name}`.

- [x] T019 [US1] [M] Move the row code of the splay, the orthogonal rows and the directional regularisation into `FdiMethod` (FR-016, FR-021, FR-023).
  - Files: `packages/loop_interpolation_core/src/`
  - Needs: T002, T018
  - Wave: 8
  - Done when: `cargo test -p loop-interpolation-core --release --test fdi_method --test dropped_report` passes.
  - Context: Read `specs/013-native-common-core/move-list.md`: the rows with target `solver: fdi_method`. Copy that row-building code from the model crate into `fdi_method.rs` (the model crate is not changed here; T020 removes it).
    Support constraints of FDI: `FixedValues` (the equality rows of a splay: nodes in the region fixed to `reference * scale`), `GradientOrthogonal` (the orthogonal rows), `DirectionalRegularisation`
    (evaluate the `VectorEvaluator` at each node and call `Problem::add_directional_regularisation`). Add them to `capabilities().support_constraints`; `GradientNorm` stays unsupported.
    Rule D3: the method evaluates at its nodes; local node position -> world with `RigidTransform::to_world` (grid origin + index * step first), call the evaluator, drop non-finite locations with `support_rules::finite_locations`,
    and add `drop_report(kind_name, n)` to `SolveReport.dropped` (names `fixed_values`, `gradient_orthogonal`, `directional_regularisation`). A node outside the region has no row and is not counted.
    Make `pub(crate)` items of `Problem` or `interpolator.rs` visible to `fdi_method.rs` only as needed.
    Binding prep (so that T032 and T033 can run in parallel): list the solver items that `src/python.rs` and `src/wasm.rs` use through `crate::` paths, and make each of them `pub` (and re-export it from `lib.rs`). T032 and T033 must not edit the solver `src/` files except `lib.rs`, `python.rs` and `wasm.rs`.

- [x] T020 [P] [US1] [M] Make the model build use only the `Interpolator` trait; remove the row code and the solver dependency (FR-014, FR-016, FR-017).
  - Files: `packages/loop_model_core/Cargo.toml`, `packages/loop_model_core/src/model/build.rs`, `packages/loop_model_core/src/model/constraints.rs`, `packages/loop_model_core/src/model/restore_data.rs`, `packages/loop_model_core/src/model/mod.rs`, `packages/loop_model_core/src/python.rs`, `packages/loop_model_core/src/lib.rs`, `packages/loop_model_core/src/model/mesh_rows.rs`, `packages/loop_model_core/src/fault/grid_field.rs`, `packages/loop_model_core/tests/`, `packages/loop_interpolation_core/src/fdi_method.rs` (plan Answers A8 to A10)
  - Needs: T019
  - Wave: 9
  - Done when: `cargo test -p loop-model-core --release` passes, and `cargo tree -p loop-model-core -e normal --prefix none` does not list `loop-interpolation-core`.
  - Context: Read `move-list.md`. `build_features` takes a `MethodFactory` (`Arc<dyn MethodFactory>`) and calls only `Interpolator`: `add_observation` for the data, `add_support_constraint` for splays and orthogonal rows
    (wrap a built feature as `ScalarEvaluator`, a region rule as `RegionEvaluator`; these small adapter structs stay in the model crate), `set_setting`, `set_start` (the digest check stays here), `solve`, `values`.
    Remove the row-building code that T019 copied. `mesh_rows.rs` and `fold.rs` stay (exception, spec 015). `Cargo.toml`: `loop-interpolation-core` becomes `optional = true` and the feature `python` enables it
    (the Python binding passes `loop_interpolation_core::fdi_method::Factory`; T034 moves this to the binding crate), and a `[dev-dependencies]` entry `loop-interpolation-core` for tests.
    The mesh path (spec 011) still calls the solver `SparseProblem` from `mesh_rows.rs`: keep it behind the optional dependency until spec 015 (D6); a mesh test uses the dev-dependency.
    Do not change a tolerance of spec 008. If a golden result changes, stop and report.

- [x] T021 [P] [US1] [M] Test: a test interpolator builds a golden case with no change in the model crate (SC-006).
  - Files: `packages/loop_model_core/tests/test_interpolator.rs`
  - Needs: T020
  - Wave: 10
  - Done when: `cargo test -p loop-model-core --release --test test_interpolator` passes, and the task changes no file in `packages/loop_model_core/src`.
  - Context: `TestMethod` implements `Interpolator` and a `TestFactory` implements `MethodFactory` (method name `"test"`). It supports `Value` and `Normal` only, builds the dense normal equations on a 5x5x5 grid (trilinear weights from `StructuredGrid3D::trilinear_coeffs`) with a small ridge term, and solves with Gauss-Jordan elimination.
    Any other observation or support constraint gives `UnsupportedConstraint`. Choose one analytic case of spec 008 with value and normal data only and no fault (see `tests/model_golden/cases/`) and build it through `build_features` with `TestFactory`;
    compare with the stored reference at the loose tier of spec 008 (read the tier file in `tests/model_golden/`). Write the case id in a comment. The task changes no file in `src/`.

- [x] T022 [P] [US1] [M] Write the layer check script and run it in CI (D11, SC-001, SC-002; OP11).
  - Files: `packages/loop_common_core/tools/check_layers.py`, `tests/native/test_check_layers.py`
  - Needs: T020
  - Wave: 10
  - Done when: `pytest tests/native/test_check_layers.py` passes (the test first fails with a missing script) and `python3 packages/loop_common_core/tools/check_layers.py` exits 0.
  - Context: Python 3.9, standard library only, numpy docstrings and type hints. The script fails (exit 1, one line per problem) when: (1) a name of `SHARED = ["StructuredGrid3D","BoundingBox","RigidTransform","TetraSupport","Observation","CoreError","SolveReport","Interpolator","ScalarEvaluator","VectorEvaluator","RegionEvaluator"]`
    is defined (`struct|enum|trait|type NAME`) in a `.rs` file of `loop_interpolation_core/src` or `loop_model_core/src`; (2) `cargo tree -p P -e normal --prefix none` lists `pyo3`, `numpy` or `wasm-bindgen` for P in `loop-common-core`, `loop-interpolation-core`, `loop-model-core`
    (until T032 to T034 the `python` and `wasm` features are optional, so `cargo tree` with default features must pass); (3) `cargo tree -p loop-model-core -e normal` lists `loop-interpolation-core`;
    (4) a file of `loop_model_core/src` not in `ROW_EXCEPTIONS = ["model/mesh_rows.rs","model/fold.rs"]` contains `SparseProblem`, `Problem::`, `add_rows(` or `loop_interpolation_core`; (5) `static `, `lazy_static`, `thread_local` or `OnceLock` in `loop_model_core/src`.
    The script takes `--root PATH` (default: the repository root). The test makes a temporary tree with one violation of each kind and checks the exit code and the message. Do not edit `native.yml`: T035 adds the CI step.

## Phase 5: Stage S4, moves to the common crate and the model API (stories 1 and 2)

- [x] T023 [US1] [M] Move the mesh module to the common crate; `TetraSupport` gets `frame: Option<RigidTransform>` (FR-002, FR-003, D4).
  - Files: `packages/loop_common_core/src/mesh/mod.rs`, `packages/loop_common_core/src/mesh/tetra.rs`, `packages/loop_common_core/src/mesh/p2.rs`, `packages/loop_common_core/src/lib.rs`, `packages/loop_common_core/src/factory.rs`, `packages/loop_model_core/src/mesh/mod.rs`, `packages/loop_model_core/src/mesh/tetra.rs`, `packages/loop_model_core/src/mesh/p2.rs`, `packages/loop_model_core/src/mesh/field.rs`, `packages/loop_model_core/src/lib.rs`, `packages/loop_model_core/src/model/mesh_rows.rs`, `packages/loop_model_core/src/model/restore_data.rs`, `packages/loop_model_core/src/model/build.rs`, `packages/loop_model_core/src/model/fold.rs`, `packages/loop_model_core/src/python.rs`
  - Needs: T010, T021, T022
  - Wave: 11
  - Done when: `cargo test -p loop-model-core --release` passes and `cargo check -p loop-common-core --target wasm32-unknown-unknown` passes.
  - Context: Move `Order`, `Search`, `Faces`, `TetraSupport`, `Location` and the functions of `tetra.rs` and `p2.rs` unchanged to `loop_common_core::mesh`; the model `mesh/mod.rs`, `tetra.rs`, `p2.rs` are deleted.
    Replace the two fields `local_origin: Option<[f64;3]>` and `local_rotation: Option<[[f64;3];3]>` by `frame: Option<RigidTransform>` (build it with `RigidTransform::from_optional`; the Python dict form keeps the old keys and `python.rs` converts).
    `TetraField::locate` uses `frame.to_local(p)`. `mesh/field.rs` keeps `FieldEval`, `TetraField`, `SupportField` and imports the moved types.
    In `factory.rs` replace `TetraSupportPlaceholder` (T005) by `loop_common_core::mesh::TetraSupport`. `digest` and every search rule stay as they are. Spec 014 rewrites the module later: do not improve it.
    Layer check (T022) additions: also MOVE the mesh job code that `build.rs` still holds (`mesh_settings`, `build_mesh_job` and every use of `SparseProblem`, `Problem::`, `add_rows(` or `loop_interpolation_core::` in `build.rs`) into `model/mesh_rows.rs` (a listed row exception, D6), so that `build.rs` names no solver item. After this task `check_layers.py` rule 1 (`TetraSupport`) and the `static` tables of `mesh/p2.rs` (rule 5) are clean.

- [x] T024 [US1] [M] Move the `GridField` geometry, `Grid` and `Bounds` to the common crate; test the frame rule (FR-003, D4).
  - Files: `packages/loop_model_core/src/fault/grid_field.rs`, `packages/loop_model_core/src/fault/mod.rs`, `packages/loop_model_core/src/fault/region.rs`, `packages/loop_model_core/src/fault/restore.rs`, `packages/loop_model_core/src/model/mod.rs`, `packages/loop_model_core/src/model/build.rs`, `packages/loop_model_core/src/model/eval.rs`, `packages/loop_model_core/src/python.rs`, `packages/loop_model_core/tests/grid_field_frame.rs`
  - Needs: T023
  - Wave: 12
  - Done when: `cargo test -p loop-model-core --release` passes, including `grid_field_frame`, and a search for `local_origin`, `local_rotation` and `struct Bounds` in `packages/loop_model_core/src` finds only dict keys in `python.rs`.
  - Context: `GridField` becomes `{ grid: StructuredGrid3D, frame: Option<RigidTransform>, values: Vec<f64> }`; `value(p)` and `gradient(p)` apply `frame.to_local` (rule `R (p - origin)`) and then the trilinear code of `StructuredGrid3D`.
    Replace `model::build::Grid` by `StructuredGrid3D` plus `Option<RigidTransform>`, and `Bounds` by `BoundingBox` (use `BoundingBox::new` where it is built; keep the Python dict keys in `python.rs`).
    Test `grid_field_frame.rs`: keep a copy of the OLD `GridField::value` and `gradient` code in the test, and compare with the new code for 10 000 random points of a grid rotated about two axes: equal to 1e-12, NaN at the same positions.
    If the edge tolerance (`EPS = 1e-9` of `cell_and_local_coords`) differs from the old `GridField` code, keep the common one and add a line to `move-list.md` under "Differences".

- [x] T025 [US2] [M] Add the stubs of the model API, the error type, the recipe reader and the fields file (D5, OP6).
  - Files: `packages/loop_model_core/Cargo.toml`, `packages/loop_model_core/src/lib.rs`, `packages/loop_model_core/src/error.rs`, `packages/loop_model_core/src/api.rs`, `packages/loop_model_core/src/recipe.rs`, `packages/loop_model_core/src/fields_file.rs`
  - Needs: T024
  - Wave: 13
  - Done when: `cargo check -p loop-model-core --all-targets` passes.
  - Context: `Cargo.toml`: feature `recipe` (default on) with optional `serde = { version = "1", features = ["derive"] }`, `serde_json = "1"`, `serde_yaml_ng = "0.10"`, `zip = { version = "2", default-features = false, features = ["deflate"] }`, `npyz = "0.8"`.
    `error.rs`: `ModelError` with variants `Recipe{path:String,reason:String}`, `RecipeVersion{found:u32,supported:u32}`, `NoCallback{feature:String}`, `Callback{feature:String,reason:String}`, `NoJobSource{feature:String}`, `UnknownFeature{name:String}`, `Core(CoreError)`, `Build(NativeBuildError)`; `Display`, `std::error::Error`, `From<CoreError>`, `From<NativeBuildError>` (real code, not stubs).
    `api.rs`: traits `FeatureCallback` (`fn evaluate(&self, feature: &str, points: &[f64]) -> Result<Vec<f64>, String>`), `JobSource` (`fn job(&self, feature: &str, model: &Model) -> Result<Job, ModelError>`), structs `LoadOptions { solved_fields: bool, threads: usize }` (Default: true, 1), `UpdateReport { built: Vec<String>, reports: Vec<SolveReport> }`,
    and `Engine` with the methods of the plan block D5 (`from_recipe_file`, `from_recipe_str`, `set_callback`, `set_job_source`, `model`, `stale`, `mark_changed`, `update`, `evaluate_feature`, `evaluate_ids`), bodies `todo!()`.
    `recipe.rs`: `pub struct Recipe;` (empty), `pub fn parse(text: &str, json: bool) -> Result<Recipe, ModelError>` and `Recipe::build_order(&self) -> Result<Vec<String>, ModelError>` as `todo!()`. `fields_file.rs`: `pub struct SolvedFields;` and `pub fn load_solved_fields(path: &std::path::Path, recipe_digest: &str) -> Result<SolvedFields, ModelError>` as `todo!()`.
    `NativeBuildError` is the error type of spec 010 in `model/build.rs`.

- [x] T026 [P] [US2] [M] Test: read the recipe examples of spec 012 and compare the build order with Python (OP5, OP7).
  - Files: `packages/loop_model_core/tests/recipe_read.rs`, `tests/native/make_build_orders.py`, `tests/native/data/build_orders.json`
  - Needs: T025
  - Wave: 14
  - Done when: `cargo test -p loop-model-core --release --test recipe_read` fails (`todo!()`) before T027 and passes after it.
  - Context: `make_build_orders.py` (Python 3.9, numpy docstrings): for each recipe example of spec 012 (the files that `tests/integration/test_recipe_examples.py` reads) it loads the recipe dict and writes `{file name: _recipe_loader.build_order(validate_recipe(dict))}` to `tests/native/data/build_orders.json`. Run it once and commit the file.
    Rust tests: (1) every example recipe file parses (`recipe::parse(text, json)`); (2) `build_order()` equals the list in `build_orders.json` for each file; (3) a recipe with `version: 3` gives `ModelError::RecipeVersion{found:3,supported:2}`; version 1 gives `RecipeVersion{found:1,supported:2}`;
    (4) an unknown key in a map gives `ModelError::Recipe` that names the key; (5) invalid YAML gives `ModelError::Recipe`, no panic.

- [x] T027 [P] [US2] [M] Implement the `Recipe` reader and `build_order` (FR-005, OP5).
  - Files: `packages/loop_model_core/src/recipe.rs`
  - Needs: T026
  - Wave: 15
  - Done when: `cargo test -p loop-model-core --release --test recipe_read` passes.
  - Context: One Rust struct or enum for each definition of `LoopStructural/modelling/core/recipe_v2.schema.json` (spec 012). Field names equal the JSON keys; `#[serde(deny_unknown_fields)]` on every struct;
    a key that the schema does not require is `Option<T>`; a closed list is a Rust `enum` with `#[serde(rename_all = "snake_case")]` unless the schema text needs `rename`; numbers are `i64` or `f64` as the schema says.
    `parse(text, json)`: read `schema` and `version` first (use `serde_json::Value` for this one step). A bad `version` gives `ModelError::RecipeVersion{found, supported: 2}`; a bad schema name gives `ModelError::Recipe`. YAML through `serde_yaml_ng`, JSON through `serde_json`.
    `build_order`: Kahn's algorithm on the build edges; smallest file index first among the ready entries; each unconformity directly after its base feature; a cycle gives `ModelError::Recipe` that names the features. Edge lists: see spec 012 plan D3 and D4 (`faults`, `fold_frame`, `fold.fold_frame`, `abuts`, `splays`, `unconformities[].feature`).
    Never panic on bad input. Wrap serde errors in `ModelError::Recipe{path, reason}` with the key path.

- [x] T028 [P] [US2] [M] Read the solved-field file; test it (FR-005).
  - Files: `packages/loop_model_core/src/fields_file.rs`, `packages/loop_model_core/tests/fields_file.rs`, `tests/native/make_fields_fixture.py`, `tests/native/data/example.recipe.fields.npz`
  - Needs: T027
  - Wave: 16
  - Done when: `cargo test -p loop-model-core --release --test fields_file` fails before the code is written and passes after it.
  - Context: Format: spec 012 plan D6 (`<recipe stem>.fields.npz`, `LoopStructural.SolvedFields` version 1; it records `recipe_digest`). `load_solved_fields(path, recipe_digest)` reads the npz with `zip` and the arrays with `npyz`; returns `SolvedFields` (one `Vec<f64>` of node values for each feature name, plus the grid geometry as the file stores it).
    A digest that differs gives `ModelError::Recipe{path, reason: "solved fields do not match the recipe"}`. A missing file or a bad array gives `ModelError::Recipe`. Structured-grid supports only.
    `make_fields_fixture.py` (Python 3.9): loads one example recipe of spec 012, builds it, and writes `tests/native/data/example.recipe.yaml` and `tests/native/data/example.recipe.fields.npz` with `save_solved_fields`. Run it once and commit both files.
    Test: the load, the digest error and a truncated file.

- [x] T029 [US2] [M] Test: `Engine` update, isolation and callback (FR-007, FR-019, FR-020).
  - Files: `packages/loop_model_core/tests/engine_update.rs`, `packages/loop_model_core/tests/engine_isolation.rs`, `packages/loop_model_core/tests/engine_callback.rs`, `packages/loop_model_core/tests/common/mod.rs`
  - Needs: T021, T028
  - Wave: 17
  - Done when: `cargo test -p loop-model-core --release --test engine_update --test engine_isolation --test engine_callback` fails (`todo!()`) before T030 and passes after it.
  - Context: Use `TestFactory` of `tests/test_interpolator.rs` (copy the small helper into `tests/common/mod.rs`). Recipe: `tests/native/data/example.recipe.yaml` with its solved-field file.
    `engine_update`: after `mark_changed("f1")`, `stale()` lists `f1` and its descendants only; a `JobSource` mock counts calls; `update()` calls it once for each stale feature; an unchanged feature has the same `Arc` (`Arc::ptr_eq` on `model().features[i]`); a stale feature with no job source gives `ModelError::NoJobSource`.
    `engine_isolation`: two engines from two recipes in one process; `update()` of the first does not change `evaluate_feature` of the second (equal values before and after); both can run in two threads.
    `engine_callback`: a recipe with a Python-defined feature (kind of spec 012) and no callback gives `ModelError::NoCallback{feature}` from `update()` and the old snapshot stays (`evaluate_feature` of another feature gives the old values); a callback that returns `Err` gives `ModelError::Callback`; a working callback gives its values.

- [x] T030 [US2] [M] Implement `Engine` (FR-005, FR-007, FR-019, FR-020).
  - Files: `packages/loop_model_core/src/api.rs`, `packages/loop_model_core/src/fault/pool.rs` (and the files that call `pool()`; list them in the report), `packages/loop_model_core/src/load.rs`, `packages/loop_model_core/src/lib.rs`, `packages/loop_model_core/Cargo.toml`, `packages/loop_model_core/tests/recipe_digest.rs`, `tests/native/make_recipe_digests.py`, `tests/native/data/recipe_digests.json`
  - Needs: T029
  - Wave: 18
  - Done when: `cargo test -p loop-model-core --release --test engine_update --test engine_isolation --test engine_callback` passes.
  - Context: `Engine` holds `Recipe`, the `Model` snapshot as `Arc<Model>`, a revision number for each feature, `Arc<dyn MethodFactory>`, `Option<Arc<dyn FeatureCallback>>`, `Option<Arc<dyn JobSource>>`. No `static`, no `thread_local`, no `OnceLock` (check_layers rule 5).
    `from_recipe_*`: parse (T027); if `opts.solved_fields` and the `<stem>.fields.npz` file exists, load it (T028) and make the snapshot with no solve; else the model is empty and every feature is stale.
    `mark_changed(name)`: unknown name gives `UnknownFeature`; bump the revision of the feature and mark its descendants stale by the relation edges of the recipe (rule of spec 009 `mark_stale`). `stale()` returns names in `build_order` order.
    `update()`: for each stale feature call `JobSource::job` (none: `NoJobSource`); a Python-defined feature with no callback: `NoCallback`; run `Model::build_features` once with all jobs and `threads`; swap the snapshot only when every step succeeded (last good state, C-008).
    Python-defined features (plan Answer A13): a recipe has no such kind. Implement `add_external_feature(name, depends_on)` as the answer A13 says; the stub exists in `api.rs` from T029's rework and the tests in `engine_callback.rs` call it.
    `evaluate_feature` and `evaluate_ids` use `model::eval`; a Python-defined feature calls the callback and wraps its error in `ModelError::Callback`; unknown name gives `UnknownFeature`.
    Layer check (T022) addition (FR-020): `fault/pool.rs` holds `static POOLS: OnceLock<Mutex<HashMap<..>>>`, the only global state of the model crate. Remove it: the `Engine` owns its thread pools (one `Arc<rayon::ThreadPool>` for each thread count, in the engine value), and the callers get the pool from the engine or from a parameter. Two engines must not share a pool. `check_layers.py` rule 5 must find no `static`, `OnceLock`, `lazy_static` or `thread_local` in `loop_model_core/src` after this task.

- [x] T031 [US2] [M] Write the example program and run it in CI with no Python (FR-006, SC-003).
  - Files: `packages/loop_model_core/examples/evaluate_recipe.rs`, `tests/native/data/example.reference.json`
  - Needs: T030
  - Wave: 19
  - Done when: `cargo run -p loop-model-core --release --example evaluate_recipe -- tests/native/data/example.recipe.yaml` prints the max difference to the stored reference and exits 0 when it passes the tier of spec 008.
  - Context: At most 100 lines. Steps: read the recipe path from `argv[1]` (its `.fields.npz` sits next to it, files of T028), `Engine::from_recipe_file(path, Arc::new(loop_interpolation_core::fdi_method::Factory), LoadOptions::default())`,
    evaluate the first feature on a 20x20x20 grid of the model bounds, read the reference values from `tests/native/data/example.reference.json` (this task writes it from the Python model of the same recipe with `GeologicalModel.load_recipe` and `evaluate_feature_value`; keep the one-off script in the task report) and compare with the tolerance tier of spec 008 (read the tier file in `tests/model_golden/`).
    The solver crate is a `[dev-dependencies]` entry, so the example is the only place that names it. Do not edit `native.yml`: T035 adds the CI step that runs the example with only the cargo bin dir on the PATH (no `python`).
    SC-002: `cargo tree -p loop-model-core -e normal` has no `pyo3`, `numpy`, `wasm-bindgen` (check_layers).

## Phase 6: Stage S5, binding crates and release (story 2)

- [x] T032 [P] [US2] [M] Create the binding crate `loop_interpolation_core_py`; remove the `python` feature from the solver crate (FR-004, OP3).
  - Files: `packages/loop_interpolation_core/Cargo.toml`, `packages/loop_interpolation_core/src/lib.rs`, `packages/loop_interpolation_core/src/python.rs`, `packages/loop_interpolation_core/pyproject.toml`, `packages/loop_interpolation_core_py/`
  - Needs: T003, T019
  - Wave: 9
  - Done when: `maturin develop --release -m packages/loop_interpolation_core_py/Cargo.toml` then `pytest tests packages/loop_interpolation -k native` passes, and `python3 -c "import loop_interpolation_core"` works.
  - Context: Move the code of `src/python.rs` to the new crate (`[lib] name = "loop_interpolation_core_py"`, `crate-type = ["cdylib"]`, `pyo3` and `numpy` from `[workspace.dependencies]`, depends on `loop-interpolation-core` and `loop-common-core`).
    The `#[pymodule]` name stays `loop_interpolation_core`. `pyproject.toml` moves here: `[tool.maturin] module-name = "loop_interpolation_core"`, `dynamic = ["version"]` (the workspace version). The crate is already a workspace member (T003): do not edit the root `Cargo.toml`.
    This task owns ALL edits of the solver `Cargo.toml` and `lib.rs` for both bindings: remove the features `python` and `wasm`, the optional `pyo3`, `numpy` and `wasm-bindgen` dependencies, `#[cfg(feature = "python")] mod python;` and `#[cfg(feature = "wasm")] mod wasm;`. T033 moves the file `src/wasm.rs` and must not edit these two files.
    Items that `python.rs` needs are already `pub` (T019). If the compiler still shows a private solver item, stop and report; do not edit other solver `src/` files.
    The Python import names and the Python API do not change. Add a `README.md` of 5 lines to the new crate. Runs in parallel with T033 and T034.

- [x] T033 [P] [US2] [M] Create the binding crate `loop_interpolation_core_wasm` and move the web files (FR-012).
  - Files: `packages/loop_interpolation_core/src/wasm.rs`, `packages/loop_interpolation_core_wasm/`, `packages/loop_interpolation_core/web/`, `packages/loop_interpolation_core/tests_web/`, `packages/loop_interpolation_core/scripts/`
  - Needs: T003, T004, T019
  - Wave: 9
  - Done when: `bash packages/loop_interpolation_core_wasm/scripts/build_wasm.sh` builds, and `cd packages/loop_interpolation_core_wasm/tests_web && npm ci && npx playwright test` passes (the suite: `fixture.spec.js`, `reference.spec.js`, `responsiveness.spec.js`).
  - Context: Move `src/wasm.rs` to `packages/loop_interpolation_core_wasm/src/lib.rs`, and `web/`, `tests_web/`, `scripts/build_wasm.sh`, `scripts/check_wasm_size.py` with `git mv`. `[lib] crate-type = ["cdylib"]`, `wasm-bindgen` from `[workspace.dependencies]`; the crate is already a workspace member (T003): do not edit the root `Cargo.toml`.
    Update the paths inside `build_wasm.sh` (`NAME`, `-p loop-interpolation-core-wasm`, `cd` to the new folder), `tests_web/` (the harness paths to `pkg/`) and `web/README.md`. Do NOT edit the solver `Cargo.toml` and `lib.rs`: T032 removes the `wasm` feature and the `mod wasm` line (runs in parallel).
    The size check (`check_wasm_size.py`) keeps its limit. The package name and the JS API stay as they are.

- [x] T034 [P] [US2] [M] Create the binding crates `loop_model_core_py` and `loop_common_core_py` (FR-004, OP3).
  - Files: `packages/loop_model_core/Cargo.toml`, `packages/loop_model_core/src/lib.rs`, `packages/loop_model_core/src/python.rs`, `packages/loop_model_core/pyproject.toml`, `packages/loop_model_core_py/`, `packages/loop_common_core_py/`
  - Needs: T003, T024, T025
  - Wave: 14
  - Done when: `maturin develop --release -m packages/loop_model_core_py/Cargo.toml` and `maturin develop --release -m packages/loop_common_core_py/Cargo.toml` work, `pytest tests -k "native_model or fault"` passes, and `python3 packages/loop_common_core/tools/check_layers.py` exits 0.
  - Context: Model binding: move `python.rs` to `packages/loop_model_core_py/src/lib.rs` (lib name `loop_model_core_py`, `#[pymodule]` name `loop_model_core`, `pyproject.toml` with `module-name = "loop_model_core"`); it depends on `loop-model-core` and `loop-interpolation-core` and passes `fdi_method::Factory`.
    Remove the `python` feature and the optional dependencies (`pyo3`, `numpy`, and the optional solver dependency of T020) from the model `Cargo.toml`; the solver stays only a dev-dependency.
    Common binding: `packages/loop_common_core_py` with `#[pyclass]` `BoundingBox` (`new(origin, maximum)`, `origin`, `maximum`, `contains`), `RigidTransform` (`new(origin, rotation)`, `to_local`, `to_world`, `vector_to_local`, `vector_to_world`) and `StructuredGrid3D`
    (`new(origin, nsteps, step_vector)`, `trilinear_coeffs(point) -> Optional[(list[int], list[float])]`), module name `loop_common_core`. Errors map to `ValueError` with the `CoreError` text. Both crates are already workspace members (T003): do not edit the root `Cargo.toml`. Runs in parallel with T032 and T033.
    Layer check (T022) note: `python.rs` names `loop_interpolation_core` (rule 4); moving it to `loop_model_core_py` clears this. The task is done only when `check_layers.py` exits 0 (T023 and T030 clear the other findings; if a line is left, stop and report it).

- [x] T035 [US2] [M] Release unit, wheels and CI for the binding crates (FR-011, OP4).
  - Files: `.release-please-config.json`, `.release-please-manifest.json`, `.github/workflows/native.yml`, `.github/workflows/core-wheels.yml`, `.dev-tools/project.json`, `packages/loop_common_core/CHANGELOG.md`, `packages/loop_interpolation_core/CHANGELOG.md`
  - Needs: T004, T022, T031, T032, T033, T034
  - Wave: 20
  - Done when: `python3 -c "import json; json.load(open('.release-please-config.json'))"` passes, and each path named in the CI files and in `.release-please-config.json` exists (the task lists the check in its report).
  - Context: `.release-please-config.json`: remove the entry `packages/loop_interpolation_core` (and `packages/loop_model_core` if present); add `packages/loop_common_core` with `component: "loopstructural-native"`, `release-type: "simple"`, `extra-files: [{"type":"toml","path":"/Cargo.toml","jsonpath":"$.workspace.package.version"}]`.
    Add `packages/loop_interpolation_core_py`, `packages/loop_model_core_py`, `packages/loop_common_core_py`, `packages/loop_interpolation_core_wasm` to the `exclude-paths` of the `.` entry. Keep the manifest version of the old component for the new one. Move the text of `packages/loop_interpolation_core/CHANGELOG.md` into `packages/loop_common_core/CHANGELOG.md` (the old file is deleted).
    `native.yml` (the only task after T004 that edits it) and `core-wheels.yml`: maturin builds for the three Python binding crates (`-m packages/<crate>/Cargo.toml`); the wasm job paths of T033; a step that runs `python3 packages/loop_common_core/tools/check_layers.py` (T022); a step that runs the example of T031 with only the cargo bin dir on the PATH (no `python`) and fails on a non-zero exit; `cargo clippy --workspace --all-targets -- -D warnings` for the default and `parallel` features only (the `python` and `wasm` features are gone from the engine crates).
    `.dev-tools/project.json`: add the binding crates with cargo commands (`cargo check --all-targets`).
    Wave 9 review additions: `native.yml` still has clippy steps `-p loop-interpolation-core --features python` and `--features wasm` (lines about 68 to 70, 108, 159 to 168, 215 to 217): remove them. `core-wheels.yml` has `MANIFEST: packages/loop_interpolation_core/Cargo.toml` (line about 25): point it at the binding crates. Both workflows fail until this task runs.

- [x] T036 [P] [Finish] [M] Check SC-004: the solver benchmark after the split.
  - Files: `specs/013-native-common-core/measurements.md`
  - Needs: T001, T035
  - Wave: 21
  - Done when: `measurements.md` has a section "After the split" with the median of 3 and the ratio to the baseline, and the ratio is at most 1.05; else the task is marked failed with the numbers.
  - Context: Run the same benchmark, the same thread count and the same machine as T001 (see its section for the command). Median of 3. If the ratio is more than 1.05, do not change the target: record the numbers and mark the task `[!]`.

## Phase 7: Stage S6, Python facade, shim, retire and ROADMAP (story 3)

- [x] T037 [P] [US3] [M] Test: the `loop_common` shim and the new `LoopStructural.common` paths (FR-009, C-010).
  - Files: `tests/test_loop_common_shim.py`
  - Needs: none
  - Wave: 1
  - Done when: `pytest tests/test_loop_common_shim.py` fails before T038 and passes after it.
  - Context: Python 3.9, numpy docstrings and type hints. The test lists the old module paths from `git ls-files packages/loop_common/src` (strip the prefix and `.py`, `__init__` gives the package). For each path it imports the module in a clean `sys.modules`, with `warnings.catch_warnings(record=True)` and `simplefilter("always")`.
    Check: a `DeprecationWarning` is raised whose text contains the new path `LoopStructural.common.<same sub-path>` (message `"{old} moved to {new}; the old path is removed in 3.0"`); the public names of the old module equal those of the new module; `loop_common.geometry.BoundingBox is LoopStructural.common.geometry.BoundingBox`.
    Skip a module that has no public name.

- [x] T038 [P] [US3] [M] Move `loop_common` into `LoopStructural.common` and make the shim (FR-009, OP8).
  - Files: `LoopStructural/common/`, `packages/loop_common/src/loop_common/`, `packages/loop_common/pyproject.toml`, `pyproject.toml`, `tests/test_loop_common_shim.py`, `tests/unit/utils/test_transformation.py`
  - Needs: T037
  - Wave: 2
  - Done when: `pytest tests/test_loop_common_shim.py` passes and `ruff check LoopStructural packages` passes.
  - Context: `git mv` each module of `packages/loop_common/src/loop_common/` (`geometry/`, `supports/`, `observations/`, `math/`, `logging/`, `io/`, `interfaces/`, `base.py`, `observer.py`, `utils.py`) to `LoopStructural/common/` (same sub-paths; fix relative imports).
    Write `packages/loop_common/src/loop_common/_shim.py`: `def deprecated_module(old: str, new: str) -> None` imports `new`, issues `warnings.warn(f"{old} moved to {new}; the old path is removed in 3.0", DeprecationWarning, stacklevel=3)`, and copies the public names (and `__all__`) of `new` into `sys.modules[old]`.
    Each old module file becomes two lines: `from loop_common._shim import deprecated_module` and `deprecated_module(__name__, "LoopStructural.common.<same sub-path>")`. `loop_common` does not get a dependency on `LoopStructural` (plan Answers A2); the test skips old modules with no new counterpart, for example `_shim` (A1); importers outside Files stay (A3); the root `pyproject.toml` has the package list of `LoopStructural.common`.

- [x] T039 [P] [US3] [M] Change the importers of `loop_common` to the new path.
  - Files: `LoopStructural/`, `packages/loop_interpolation/`, `packages/loop_link/`, `packages/map2loop/`, `packages/loopstructural_visualisation/`, `tests/`
  - Needs: T038
  - Wave: 3
  - Done when: A search for `loop_common` in `LoopStructural`, `packages/loop_interpolation`, `packages/loop_link`, `packages/map2loop` and `packages/loopstructural_visualisation` finds nothing, and `pytest` passes with no `DeprecationWarning` from `loop_common` (the shim test is the only user).
  - Context: Run `git grep -l "loop_common"` first and change each `loop_common.X` import to `LoopStructural.common.X` (same sub-path). Do not change `packages/loop_common/` and `tests/test_loop_common_shim.py`. Add `LoopStructural` to the dependencies of the packages that now import it, if their `pyproject.toml` lacks it.
    Watch for import cycles: `LoopStructural.common` must import nothing from `LoopStructural.modelling` or `LoopStructural.interpolators`. If a cycle appears, stop and report the two modules.

- [x] T040 [P] [US3] [M] Test: the Python objects are views of the Rust objects (FR-009, D10).
  - Files: `tests/test_common_views.py`
  - Needs: T034, T039
  - Wave: 15
  - Done when: `pytest tests/test_common_views.py` fails before T041 and passes after it.
  - Context: Tests: (1) `BoundingBox` of `LoopStructural.common.geometry` has the same `origin` and `maximum` as `loop_common_core.BoundingBox` built from the same numbers, and a bad box raises the same error text as Rust; (2) `validate_rigid_rotation` accepts a rotation and rejects a reflection with the Rust `RigidTransform.new` error text;
    (3) the weights of `BaseStructuredSupport` `position_to_cell_corners` equal `loop_common_core.StructuredGrid3D.trilinear_coeffs` for 1000 random points of a grid (1e-12); (4) existing public attributes and methods of the three classes are unchanged (compare `dir()` with the list in the test).

- [x] T041 [P] [US3] [M] Make `BoundingBox`, the rigid-rotation check and the structured grid geometry views of the Rust objects (FR-009).
  - Files: `LoopStructural/common/geometry/_bounding_box.py`, `LoopStructural/common/geometry/_rigid.py`, `LoopStructural/common/supports/_3d_base_structured.py`, `LoopStructural/common/supports/_3d_structured_grid.py`, `pyproject.toml`
  - Needs: T038, T040
  - Wave: 16
  - Done when: `pytest tests/test_common_views.py` passes and `pytest` passes.
  - Context: Each class keeps its public API and numpy types; it holds a `_native` object (`loop_common_core.BoundingBox`, `RigidTransform`, `StructuredGrid3D`) and takes validation and the trilinear weights from it. Keep the numpy index helpers in Python.
    `validate_rigid_rotation(matrix, dimensions, atol)` calls `RigidTransform.new` for 3 dimensions and keeps the Python check for 2 dimensions. `loop_common_core` is a required dependency in the root `pyproject.toml` (2.0 branch only, OP9).
    Tetra supports and observations are NOT changed (plan D10).
    Flat boxes (T040 finding): the Python `BoundingBox` accepts a box with maximum equal to origin on an axis (2D use); Rust `BoundingBox::new` rejects it. Keep the public behaviour: call `_native` only when every axis has positive extent, and keep the Python check for flat boxes. Name the attribute `_native` on all three classes (the T040 test reads it). `position_to_cell_corners` returns node indices only; the weights come from `position_to_dof_coefs`.

- [x] T042 [P] [US3] [M] Write the retire list (FR-008, C-003).
  - Files: `specs/013-native-common-core/retire.md`
  - Needs: T002
  - Wave: 2
  - Done when: `retire.md` has one table with the columns module, lines, replaced by, owner spec, state, imported by; and the "Kept" table.
  - Context: Copy the table of the plan, section "D12 Retire list" (`specs/013-native-common-core/plan.md`) and check each path with `git ls-files`; a path that no longer exists is marked `already removed`.
    Add the column "imported by": for each module to remove, the result of `git grep -l <module name>` outside its own folder (names only).
    State is `gate passed` or `waits for <owner spec>`. The owner specs are 010 (fault and FDI build), 011 (folds), 015 (PLI, P2, constant norm). This spec removes only the rows of T043.

- [ ] T043 [P] [US3] [M] Remove the Python modules whose owner gate has passed (FR-008).
  - Files: `packages/loop_interpolation/`, `LoopStructural/modelling/features/fault/`, `tests/test_retired_modules.py`
  - Needs: T039, T042
  - Wave: 4
  - Done when: `pytest tests/test_retired_modules.py` passes (it checks that each removed module is gone and that no file imports it), and `pytest` (the golden suite included) passes.
  - Blocked by: a migration that no task of this spec does (orchestrator analysis 2026-12-07, see run-state.json `t043_blockers`): kept modules import every 'gate passed' row: `_native_build.py`, `_native_model.py` (import `_native_faults`, `_discrete_interpolator`, `_solver_strategy`, `_solver_pipeline`, `_native`), `_recipe_loader.py`, `_recipe_writer.py`, `fault/__init__.py`, `_fault_segment.py` (import `_fault_function`, `_fault_function_feature`), `loop_interpolation/__init__.py`, `_geological_interpolator.py`, `_constant_norm.py`, `_p1interpolator.py`, `_p2interpolator.py`, `_fd_fold_interpolator.py`, `_discrete_fold_interpolator.py`, `loopsolver/admm_constant_norm.py`, `LoopStructural/interpolators/__init__.py`. The set that can go without a change of a kept module is empty.
  - Context: Remove only the modules of `retire.md` whose state is `gate passed` (the 010 and 011 native gates of spec 008 passed on the base branch; read the run state of `specs/010-native-model-build/` and `specs/011-native-folds-and-meshes/`). A module of another state stays.
    Python-defined features and the facade stay (the "Kept" table). Write `tests/test_retired_modules.py` first: it lists the removed paths and asserts `not Path(p).exists()` and that no `.py` file imports the module name.
    If a kept module imports a removed one, stop and report the pair.

- [x] T044 [P] [US3] [M] Test: the 1.x `GeologicalModel` API listing still works or is in the `ROADMAP.md` list (SC-007, FR-010).
  - Files: `tests/test_api_compat.py`, `tests/data/geological_model_api_1x.json`, `scripts/list_model_api.py`
  - Needs: T039
  - Wave: 4
  - Done when: `pytest tests/test_api_compat.py` fails before T045 (a name is missing from the list) and passes after it.
  - Context: `scripts/list_model_api.py` (Python 3.9, standard library): writes the sorted public names (no leading underscore) of `GeologicalModel`, classes and properties, with `inspect`, to `tests/data/geological_model_api_1x.json`. Run it ONCE on a checkout of the 1.x base commit (the commit before T003) and commit the file; do not run it again on the 2.0 branch.
    The test reads the JSON, and for each name checks that the attribute exists on `GeologicalModel` OR that the name appears in a section "Removed in 2.0" of `ROADMAP.md` (the section is written by T045). A name that exists but gives a `DeprecationWarning` is accepted.
    A call that works only through a shim must warn with `DeprecationWarning` that names the new path.

- [x] T045 [P] [Finish] [M] Update `ROADMAP.md`: Rust-only end state, common crate, 2.0 break list (FR-010, FR-024).
  - Files: `ROADMAP.md`
  - Needs: T035, T042, T044
  - Wave: 21
  - Done when: `pytest tests/test_api_compat.py` passes and `grep -n "loop_common_core" ROADMAP.md` finds the new section.
  - Context: Add a section with the decision date 2026-12-06 (spec 013, C-010): the Rust-only end state, the crate list (`loop_common_core`, `loop_interpolation_core`, `loop_model_core`, the binding crates), the single release unit, the boundary between model and interpolation, the `loop_common` fold and shim (warning text of D10), and the 2.0 plan.
    Add the section "Removed in 2.0": one line for each name of `tests/data/geological_model_api_1x.json` that has no shim, with a major-version note. If there is none, write `none`.
    Mark Stage 5 text: the Python modelling code is removed one stage after each gate; list the owner specs of `retire.md`. Do not change other sections.

- [x] T046 [Finish] [M] Final check: merge gates and the coverage note.
  - Files: `specs/013-native-common-core/verification.md`
  - Needs: T007, T009, T011, T013, T014, T015, T022, T031, T036, T041, T043, T045
  - Wave: 22
  - Done when: `verification.md` lists the result of `cargo test --workspace --release`, `python3 packages/loop_common_core/tools/check_layers.py`, `ruff check LoopStructural packages`, `pytest`, the wasm test and the QGIS-plugin compatibility job (SC-005), each with pass or fail.
  - Context: Run the commands of the constitution: `ruff check LoopStructural packages && pytest`; the Rust commands `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --release`.
    Write one line for each SC-001 to SC-008 with the evidence (command, file). Write the open gaps G1 to G5 of `plan.md` unchanged. Do not hide a failure.

## Wave table

| Wave | Tasks | Tier [S] | Tier [M] |
|---|---|---|---|
| 1 | T001, T002, T037 | 0 | 3 |
| 2 | T003, T038, T042 | 0 | 3 |
| 3 | T004, T005, T039 | 0 | 3 |
| 4 | T006, T007, T008, T009, T014, T016, T043, T044 | 6 | 2 |
| 5 | T010, T011, T012, T013, T015 | 5 | 0 |
| 6 | T017 | 0 | 1 |
| 7 | T018 | 0 | 1 |
| 8 | T019 | 0 | 1 |
| 9 | T020, T032, T033 | 0 | 3 |
| 10 | T021, T022 | 0 | 2 |
| 11 | T023 | 0 | 1 |
| 12 | T024 | 0 | 1 |
| 13 | T025 | 0 | 1 |
| 14 | T026, T034 | 0 | 2 |
| 15 | T027, T040 | 0 | 2 |
| 16 | T028, T041 | 0 | 2 |
| 17 | T029 | 0 | 1 |
| 18 | T030 | 0 | 1 |
| 19 | T031 | 0 | 1 |
| 20 | T035 | 0 | 1 |
| 21 | T036, T045 | 0 | 2 |
| 22 | T046 | 0 | 1 |

## Critical path

T001 -> T003 -> T005 -> T006 -> T010 -> T017 -> T018 -> T019 -> T020 -> T021 -> T023 -> T024 -> T025 -> T026 -> T027 -> T028 -> T029 -> T030 -> T031 -> T035 -> T036 -> T046

## Dependencies

- S1: T001 (baseline) -> T003 (workspace with all 7 members, common crate, 4 stub binding crates) -> T004 (CI).
- S2: T005 (stubs) -> tests T006 to T009, T014 -> code T010 to T013, T015 (story 1, all [S]).
- S3: T016 (FDI stub) -> T017 (tests) -> T018, T019 (`FdiMethod`; T019 also makes the binding items `pub`) -> T020 (model uses the trait) -> T021 (SC-006), T022 (layer check).
- S4: T023 (mesh) -> T024 (grid, bounds) -> T025 to T030 (API, recipe, fields file, `Engine`) -> T031 (example).
- S5: T032 (Python binding of the solver; owns the solver `Cargo.toml` and `lib.rs`), T033 (wasm binding) after T019; T034 (model and common bindings) after T025 -> T035 (the only task that edits `native.yml` after T004, plus release config) -> T036 (SC-004).
- S6 (2.0 branch): T037 -> T038 -> T039 and T042 -> T043 (blocked by spec 010), T044 start in wave 1 or 2 and need no Rust. T040 -> T041 need T034. T045 needs T035, T042, T044. T046 needs all.
- Open points that block a task: none. T043 waits for spec 010. Gap G1 of `plan.md` has no task.
