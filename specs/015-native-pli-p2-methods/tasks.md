# Tasks: Native PLI and P2 interpolation methods on a tetrahedral mesh

**Input**: `specs/015-native-pli-p2-methods/` (`spec.md`, `plan.md`)
**Prerequisites**: `plan.md` (required), `spec.md`, specs 013 (stages S1 to S4) and 014 built and merged

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Orchestrator notes

- Run this file with the spec-orchestrator skill. It has the rules for the
  worktree, the sub agents, the checks and the commits.
- Waves: 15. Tiers: [S] = simple model, [M] = standard model.
- Do not start a task with "Blocked by".
- Start condition: specs 013 and 014 are built and merged. T002 checks the names; T003 and T002 carry the "Blocked by". The task ids of the Open points table of `plan.md` are provisional; this file has the real ids.
- Constitution rules for every task: numpy-style docstrings and type hints in new Python code; py39 syntax; merge gate `pytest` and `ruff check LoopStructural packages`; the public `GeologicalModel` API does not change; no change of a tolerance of spec 008 (stop and report). Rust: `///` docs on public items; `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings`.
- Rust commands run in `packages/loop_interpolation_core` (until the root workspace of spec 013 changes this: then use `-p loop-interpolation-core` from the root). The model-crate tasks run from the repository root.
- Open points: OP1 and OP2 are checked by T002. OP7 blocks only T030. OP3 (no Python reference for interface and inequality) means T019 and T022 use analytic cases. OP5, OP6, OP10, OP11, OP12 have defaults that the tasks use.
- Gaps: story 1 scenario 4 (a kind that the method does not support) has no real case, because both methods list every kind; T010 tests the kind check with a reduced `Capabilities`. FR-015 and SC-008 hold to the SC-001 tolerance, not bit for bit (plan G5).
- Parallel work: the Python fixture tasks (T012, T024), the baseline (T001) and the sparse solver chain (T003 to T006) need no mesh code and run beside T002.
- Hot files: `mesh_method/method.rs` is changed in a chain (T009, T011, T018); the other module files are filled by one task each (T007 makes all of them).

## Phase 1: Setup and measurements

- [x] T001 [P] [Setup] [M] Measure the Python P1 and P2 baselines (FR-011, OP6).
  - Files: `scripts/native_mesh_baseline.py`, `specs/015-native-pli-p2-methods/measurements.md`
  - Needs: none
  - Wave: 1
  - Done when: `python scripts/native_mesh_baseline.py` prints the 3 times and the median for P1 and for P2, and `measurements.md` has the sections "Python P1", "Python P2" and "Tolerance rule".
  - Context: Case: the claudius volume (`LoopStructural/datasets/data/claudius.csv`, `claudiusbb.txt`; `scripts/native_claudius.py` shows how to load them). Split-grid tetra mesh, P1 and P2 (`packages/loop_common/src/loop_common/supports`).
    Solver: `P1Interpolator` and `P2Interpolator` (`packages/loop_interpolation/src/loop_interpolation/_p1interpolator.py`, `_p2interpolator.py`) with value and normal constraints.
    Time the setup and solve of the same constraints: point location, row build and solve. Do not time the build of the mesh or of its lookup table. Median of 3 runs, no profiler, reference computer.
    Write in `measurements.md`: CPU, thread count, commit hash, the 3 times, the median. SC-004 target = 0.25 x the P1 median (C-005).
    Also read `packages/loop_interpolation_core/src/cg.rs` and write in section "Tolerance rule" whether `Settings.tol` is a relative residual (needed by SC-005, OP6).
    Python: numpy docstrings, type hints, py39 syntax; `ruff check LoopStructural packages` and `black` pass.

- [x] T002 [P] [Setup] [M] Check the 013 and 014 names against the built code (OP1, OP2).
  - Files: `specs/015-native-pli-p2-methods/api-check.md`
  - Needs: none
  - Wave: 1
  - Done when: `api-check.md` has a table with one row for each name of the Context and no row marked "missing" without a listed fix; or the task stops and reports.
  - Blocked by: none
  - Context: Write a table: name | planned | built (file, signature) | change for this plan. Section "Changes for view.rs and rows.rs" lists each difference.
    014 names (plan 014 Handover): `TetraSupport::{new, from_grid, order, width, n_nodes, n_elements, nodes, element, neighbours, faces, frame, volume, barycentre, locate_batch, bary_gradients, shape, shape_gradients}`, `Located { element: Vec<u32>, bary: Vec<[f64;4]> }`, `NO_ELEMENT`, `NO_NEIGHBOUR`, `Faces { pairs, nodes, normals }`.
    013 names: `CoreError::{InvalidInput { constraint, reason }, NoConstraints, Infeasible { worst }, UnsupportedConstraint { kind, method }, UnsupportedSetting { setting, method }}`, `DroppedCount`, `SolveReport.dropped`, `Capabilities`, `SettingValue`, `setting::*`, `Observation`, `ObservationKind`, `SupportConstraint`, `SupportConstraintKind`, `ScalarEvaluator`, `VectorEvaluator`, `RegionEvaluator`, `Interpolator`, `MethodFactory`, `SupportSpec`, `support_rules::drop_report`, `RigidTransform::{to_world, vector_to_world, vector_to_local}`, `fdi_method::Factory`.
    Solver crate: `sparse::SparseProblem::{new, add_rows, set_ridge_factor, set_start, solve}`, `admm::VIOLATION_LIMIT`, `par` shim, `Settings` fields (`tol, max_iter, rho, inner_max_iter, inner_tol, admm_abs_tol, admm_rel_tol`).
    Check the rule of OP2: all points and direction vectors that cross `Interpolator` are WORLD values. If 013 is built with another rule, write it in the section "OP2".
    Check that `CoreError` has no `NoSolution` variant (the plan uses `InvalidInput { constraint: "solution", .. }`).

## Phase 2: Stage S1, bounded sparse solver (FR-013)

- [x] T003 [P] [Found] [M] Move the normal operator of `SparseProblem::solve` into a private `NormalOperator` (D6 step 1).
  - Files: `packages/loop_interpolation_core/src/sparse.rs`
  - Needs: none
  - Wave: 1
  - Done when: `cargo test --release` in `packages/loop_interpolation_core` passes with no change to an existing test.
  - Blocked by: none
  - Context: Pure refactor, no change of results. Private `struct NormalOperator` in `sparse.rs` with `from_problem(&SparseProblem) -> NormalOperator`, `apply(&self, x: &[f64], out: &mut [f64])` (`out = A^T W^2 A x + ridge^2 x`), `diag(&self) -> &[f64]`, `rhs(&self) -> &[f64]`.
    Move the CSC build, the `diag`, the `rhs` and the `apply` closure of `solve` into it. `solve` calls it. The plain solve gives bit-equal results (compare with the existing tests of `sparse`).
    `sparse.rs` comes from spec 011 (branch `feat/011-native-folds-and-meshes`, now on the base branch).
    Rust: `///` docs on public items; `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass (run in `packages/loop_interpolation_core`).

- [x] T004 [P] [Found] [M] Add the stubs `add_bounds`, `n_bounds` and `solve_bounded` (D6).
  - Files: `packages/loop_interpolation_core/src/sparse.rs`, `packages/loop_interpolation_core/src/sparse_admm.rs`, `packages/loop_interpolation_core/src/lib.rs`
  - Needs: T003
  - Wave: 2
  - Done when: `cargo check --all-targets` in `packages/loop_interpolation_core` passes.
  - Context: In `sparse.rs` add private fields `bound_ptr: Vec<usize>, bound_cols: Vec<u32>, bound_coefs: Vec<f64>, lower: Vec<f64>, upper: Vec<f64>` (initial values empty, `bound_ptr = vec![0]`) and:
    `pub fn add_bounds(&mut self, name: &str, width: usize, cols: &[usize], coefs: &[f64], lower: &[f64], upper: &[f64]) -> Result<usize, CoreError>` and `pub fn n_bounds(&self) -> usize`.
    `sparse_admm.rs`: `impl SparseProblem { pub fn solve_bounded(self, s: &Settings) -> Result<(Vec<f64>, SolveReport), CoreError> }`. Stub body: `Err(CoreError::Unsupported { setting: "bounds".into() })`. `add_bounds` stub: same error.
    `lib.rs`: add `mod sparse_admm;` next to `pub mod sparse;`.
    Rust: `///` docs on public items; `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass (run in `packages/loop_interpolation_core`).

- [x] T005 [P] [Found] [M] Test: bounded sparse solve on analytic cases (FR-013, OP4).
  - Files: `packages/loop_interpolation_core/tests/sparse_bounds.rs`
  - Needs: T004
  - Wave: 3
  - Done when: `cargo test --release --test sparse_bounds` in `packages/loop_interpolation_core` FAILS with the stub of T004, then passes after T006.
  - Context: Use `SparseProblem::new(3)`, `add_rows(name, width, cols, coefs, rhs, weights)`, `add_bounds`, `solve` and `solve_bounded`, `Settings::default()` with `tol = 1e-10`.
    Case 1: rows `x_i = [5, 1, 0]` (3 rows, width 1, weight 1), bound `x0 <= 2` (`lower = -inf`, `upper = 2`). Expect `x = [2, 1, 0]`, each within 2e-3.
    Case 2: rows `x0 = 1`, `x1 = 0`, `x2 = 0`; pair bound `x0 - x1 <= 0` (width 2, cols `[0,1]`, coefs `[1,-1]`, `lower = -inf`, `upper = 0`). Expect `x0` and `x1` equal within 2e-3 and `x0 + x1` near 1.
    Case 3: no bound rows: `solve_bounded` equals `solve` within 1e-9.
    Case 4: `add_bounds` with `lower > upper` returns `Ok(0)` and `warnings()` is not empty. A NaN bound is dropped the same way.
    Case 5: contradictory bounds `x0 >= 3` and `x0 <= 1` in two rows: `solve_bounded` returns `Err(CoreError::Infeasible { .. })`.
    Rust: `///` docs on public items; `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass (run in `packages/loop_interpolation_core`).

- [x] T006 [P] [Found] [M] Implement `add_bounds` and the ADMM `solve_bounded` (D6, OP4).
  - Files: `packages/loop_interpolation_core/src/sparse.rs`, `packages/loop_interpolation_core/src/sparse_admm.rs`
  - Needs: T005
  - Wave: 4
  - Done when: `cargo test --release --test sparse_bounds` and `cargo test --release` in `packages/loop_interpolation_core` pass.
  - Context: `add_bounds`: like `add_rows` but rows are NOT scaled by their norm and have no weight. A row with a non-finite coefficient, a NaN bound, or `lower > upper` is dropped with one warning (name and count). Bounds of -inf or +inf are allowed. Columns must be less than `dof`, else `InvalidInput`. Return the number of rows kept.
    `solve_bounded`: if `n_bounds() == 0` call the plain solve. Else: (1) `NormalOperator` of T003; (2) pre-solve `N x = rhs` with `conjugate_gradient_preconditioned` from the start; (3) outer loop up to `s.max_iter`: solve `(N + rho Q^T Q) x = rhs + rho Q^T (z - u)` by PCG (`s.inner_max_iter`, `s.inner_tol`, warm start from last `x`, Jacobi diagonal `diag + rho * diag(Q^T Q)`), then `z = clip(Q x + u, lower, upper)`, `u += Q x - z`; `rho = s.rho`.
    Stop when primal residual `|Qx - z|` and dual residual `rho |Q^T (z - z_old)|` are below `s.admm_abs_tol * sqrt(m) + s.admm_rel_tol * scale` (Boyd, section 3.3.1; `scale` = the larger of `|Qx|`, `|z|`, or of `rho |Q^T u|`). Report `iterations` = sum of all CG iterations; `converged` = stop rule met.
    End check: if a bound is violated by more than `crate::admm::VIOLATION_LIMIT * (max(x) - min(x))`, return `Err(CoreError::Infeasible { worst })` with up to 20 `ViolatedConstraint { index, kind: BoundKind::Value, violation }`. If not converged add the warning `"admm did not converge: outer_iterations={n}"`.
    `par` shim: use `crate::par::*` as `sparse.rs` does. f64 only (`s.precision != F64` gives `Unsupported`, as `solve`).
    Rust: `///` docs on public items; `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass (run in `packages/loop_interpolation_core`).
    ANSWER (maintainer, 2026-12-07; replaces the stop rule above): converged only if the Boyd residuals pass AND the largest bound violation is within `crate::admm::VIOLATION_LIMIT * (max(x) - min(x))` of the current iterate, as `admm.rs` `end_outer`.
    ANSWER (maintainer, 2026-12-07; replaces `rho = s.rho`): rho = s.rho * (mean of the data normal diagonal) / (mean of diag Q^T Q), both means over the unknowns with diag Q^T Q > 0; use s.rho if either mean is 0 or not finite.

## Phase 3: Stage S2, mesh method foundation and PLI (user story 1)

- [x] T007 [P] [Found] [M] Make the `mesh_method` module tree with shared row types (D3).
  - Files: `packages/loop_interpolation_core/src/mesh_method/mod.rs`, `packages/loop_interpolation_core/src/mesh_method/rows.rs`, `packages/loop_interpolation_core/src/mesh_method/view.rs`, `packages/loop_interpolation_core/src/mesh_method/regularise.rs`, `packages/loop_interpolation_core/src/mesh_method/points.rs`, `packages/loop_interpolation_core/src/mesh_method/support.rs`, `packages/loop_interpolation_core/src/mesh_method/bounds.rs`, `packages/loop_interpolation_core/src/mesh_method/method.rs`, `packages/loop_interpolation_core/src/mesh_method/evaluate.rs`, `packages/loop_interpolation_core/src/mesh_method/factory.rs`, `packages/loop_interpolation_core/src/lib.rs`, `packages/loop_interpolation_core/Cargo.toml`
  - Needs: T002, T004
  - Wave: 3
  - Done when: `cargo check --all-targets` and `cargo test --release mesh_method::rows` in `packages/loop_interpolation_core` pass.
  - Context: `mod.rs`: `pub mod method; pub mod factory; pub(crate) mod view, rows, regularise, points, support, bounds, evaluate;` and `pub use method::{MeshMethod, PliMethod, P2Method}; pub use rows::SampleRule;`. Every file except `rows.rs` holds only a `//!` doc line now (stubs; later tasks fill them). `lib.rs`: `pub mod mesh_method;` and `pub use mesh_method::{MeshMethod, PliMethod, P2Method, SampleRule};`. `Cargo.toml`: `serde_json = "1"` in `[dev-dependencies]`. `method.rs` stub: `pub struct MeshMethod; pub type PliMethod = MeshMethod; pub type P2Method = MeshMethod;`. Two stubs have a signature and an empty body (`#[allow(unused)]`): `bounds.rs`: `pub(crate) fn bound_rows(v: &MeshView, o: &Observation, asm: &mut Assembly) {}`; `support.rs`: `pub(crate) fn support_rows(v: &MeshView, cfg: &MeshSettings, c: &SupportConstraint, asm: &mut Assembly) {}`.
    `rows.rs` (real code, port of `packages/loop_model_core/src/model/mesh_rows.rs` lines 8-135 on the base branch; read it): `pub(crate) struct RowBlock { name: String, width: usize, cols: Vec<usize>, coefs: Vec<f64>, rhs: Vec<f64>, weights: Vec<f64> }`, `struct Row` (max 20 entries) with `Row::new(parts: &[(&[u32], &[f64])], rhs, w)`, `fn block(name, width, rows) -> Option<RowBlock>`, `fn contract(d: &[[f64;3];10], v: [f64;3], width: usize) -> [f64;10]`, `fn strike_dip(n: [f64;3]) -> ([f64;3],[f64;3])` (copy), `fn par_map<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync + Send) -> Vec<T>` = `(0..n).into_par_iter().with_min_len(crate::PAR_MIN_LEN).map(f).collect()` with `crate::par::*` (no thread argument).
    Also in `rows.rs`: `pub enum SampleRule { Centroid, Gauss4 }` (derive Debug, Clone, Copy, PartialEq); `pub(crate) struct BoundBlock { name: String, width: usize, cols: Vec<usize>, coefs: Vec<f64>, lower: Vec<f64>, upper: Vec<f64> }`; `pub(crate) struct Assembly { blocks: Vec<RowBlock>, bounds: Vec<BoundBlock>, dropped: Vec<DroppedCount>, warnings: Vec<String> }` (Default); `pub(crate) struct MeshSettings { solver: Settings, ridge_factor: Option<f64>, regularisation: f64, steepness_weight: f64, sample_rule: SampleRule }` with `Default` = `Settings::default()`, `None`, 0.1, 0.01, `Gauss4`.
    Unit tests (write first): `block` returns `None` for no rows; `contract` of a gradient matrix with `v`; `strike_dip` of `[0,0,1]` gives two vectors orthogonal to it and to each other; `par_map` keeps the order.
    Rust: `///` docs on public items; `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass (run in `packages/loop_interpolation_core`). Mesh and 013 names: use `specs/015-native-pli-p2-methods/api-check.md` (T002); plan names are in `specs/015-native-pli-p2-methods/plan.md` D2.
    ANSWER: `serde_json` is already in `[dev-dependencies]` (T013 added it). The stub fields of T004 give one known `dead_code` clippy error in `sparse.rs` until T006; ignore only that one.

- [x] T008 [P] [Found] [M] Write the mesh adapter `MeshView`, the P2 second derivatives and the face samples (D2).
  - Files: `packages/loop_interpolation_core/src/mesh_method/view.rs`
  - Needs: T007
  - Wave: 4
  - Done when: `cargo test --release mesh_method::view` in `packages/loop_interpolation_core` passes (tests written first).
  - Context: `view.rs` is the only file that names the mesh type. `pub(crate) struct MeshView { mesh: Arc<TetraSupport> }` with: `new, order, width, n_nodes, n_elements, node(i) -> [f64;3] (local), element(e) -> &[u32], barycentre(e), locate_batch(&[f64]) -> Located (world points), shape(bary) -> [f64;10], shape_gradients(e, bary) -> [[f64;3];10] ([node][axis], local), bary_gradients(e) -> [[f64;3];4], faces() -> &Faces, n_shared_faces(e) -> usize (count of neighbours(e) that are not NO_NEIGHBOUR), to_world, vector_to_world, vector_to_local` (frame None = identity).
    `shape_d2(&self, e) -> [[f64;10];6]`, `[component][node]`, component order `[xx, xy, yy, xz, yz, zz]` = axis pairs (0,0),(0,1),(1,1),(0,2),(1,2),(2,2). With `g_i = bary_gradients(e)[i]`: corner `i<4`: `4 g_i[j] g_i[k]`; edge node at position 4..9 = edge `(2,3),(0,3),(0,1),(1,2),(1,3),(0,2)`; for edge `(a,b)`: `4 (g_a[j] g_b[k] + g_b[j] g_a[k])`. P2 only.
    `face_samples(&self) -> FaceSamples` with `pub(crate) struct FaceSamples { q: usize (=3), weight: f64 (=1/6), bary_a: Vec<[f64;4]>, bary_b: Vec<[f64;4]>, local: Vec<[f64;3]> }`, index `k*3+i` for face `k`. Face nodes `n0,n1,n2 = faces().nodes[k]`; reference `(r,s)` = (1/6,1/6), (2/3,1/6), (1/6,2/3); face weights `(1-r-s, r, s)` for `(n0,n1,n2)`; `local = n0*(1-r-s) + n1*r + n2*s`. Element bary: for each corner `c` of `element(e)[0..4]`: the face weight of `c` if `c` is one of `n0,n1,n2`, else 0. `bary_a` for element `pairs[k][0]`, `bary_b` for `pairs[k][1]`. `face_centres(&self) -> Vec<[f64;3]>` = mean of the 3 face nodes (local).
    Tests: `shape_d2` equals a central difference (step 1e-5, tolerance 1e-6) of `shape_gradients` along each axis on a unit corner tetrahedron P2; each node column sums to 0 over `shape`-partition (sum over nodes of `shape_d2` = 0); `face_samples` bary sums to 1 and `sum bary_a * corner = local`.
    Rust: `///` docs on public items; `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass (run in `packages/loop_interpolation_core`). Mesh and 013 names: use `specs/015-native-pli-p2-methods/api-check.md` (T002); plan names are in `specs/015-native-pli-p2-methods/plan.md` D2.
    ANSWER (replaces the text above where it differs): observation points and vectors and the points and results of `evaluate*` are in the LOCAL frame of the support (`api-check.md`, OP2). `MeshView::locate_batch` takes local points and applies `to_world` before `TetraSupport::locate_batch`. The second-derivative component order is `[xx, xy, xz, yy, yz, zz]` = axis pairs (0,0),(0,1),(0,2),(1,1),(1,2),(2,2) (not the order written above).
    ANSWER: one known `dead_code` clippy error in `sparse.rs` exists until T006 (same wave).

- [x] T009 [P] [US1] [M] Write the stubs of `MeshMethod`: struct, constructors, `Interpolator` with `todo!()` (D1).
  - Files: `packages/loop_interpolation_core/src/mesh_method/method.rs`
  - Needs: T007
  - Wave: 4
  - Done when: `cargo check --all-targets` in `packages/loop_interpolation_core` passes.
  - Context: `pub struct MeshMethod { mesh: MeshView, caps: Capabilities, cfg: MeshSettings, observations: Vec<Observation>, supports: Vec<SupportConstraint>, start: Option<Vec<f64>>, solution: Vec<f64> }`; `pub type PliMethod = MeshMethod; pub type P2Method = MeshMethod;`.
    `pub fn new_pli(mesh: Arc<TetraSupport>) -> Result<MeshMethod, CoreError>` (error `InvalidInput { constraint: "mesh".into(), reason }` if `mesh.order() != Order::P1`), `new_p2` (the same for P2). Build `caps` now (D1 table): method `"pli"`/`"p2"`; observations all 7 kinds; support constraints all 4; settings `[tol, max_iter, ridge_factor, regularisation]` plus for P2 `[steepness_weight, sample_rule]` (`pub const STEEPNESS_WEIGHT: &str = "steepness_weight"`, `pub const SAMPLE_RULE: &str = "sample_rule"`; the first 4 from `loop_common_core::setting`).
    `impl Interpolator for MeshMethod`: every method has the signature of the trait (013 D2) and the body `todo!()`. `pub fn evaluate_d2(&self, points: &[f64]) -> Result<Vec<f64>, CoreError>` with `todo!()`. `capabilities()` returns `&self.caps` (real).
    Do not remove the stubs of the other files of `mesh_method/`.
    Rust: `///` docs on public items; `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass (run in `packages/loop_interpolation_core`). Mesh and 013 names: use `specs/015-native-pli-p2-methods/api-check.md` (T002); plan names are in `specs/015-native-pli-p2-methods/plan.md` D2.
    ANSWER: one known `dead_code` clippy error in `sparse.rs` exists until T006 (same wave).

- [x] T010 [P] [US1] [M] Test: settings, capabilities and input checks of the methods (FR-008, FR-012; story 1 scenario 4).
  - Files: `packages/loop_interpolation_core/tests/mesh_constraints.rs`
  - Needs: T009, T013
  - Wave: 5
  - Done when: `cargo test --release --test mesh_constraints` in `packages/loop_interpolation_core` FAILS (todo!/missing behaviour), then passes after T011.
  - Context: Build a small P1 and a small P2 mesh with the helper of `tests/common/mesh_fixture.rs` (T013) or `TetraSupport::from_grid` (3x3x3 cells).
    `new_pli(p2_mesh)` and `new_p2(p1_mesh)` give `InvalidInput`. `capabilities().method` is `"pli"` / `"p2"`; the settings lists equal D1 (PLI 4 names, P2 6 names); all 7 observation kinds and 4 support kinds are listed.
    `set_setting("steepness_weight", Float(0.02))` on PLI: `Err(UnsupportedSetting { setting: "steepness_weight", method: "pli" })`. `constant_norm` `Bool(true)`: `UnsupportedSetting`; `Bool(false)`: `Ok`. `constant_norm_iterations`, `precision`: `UnsupportedSetting`.
    Wrong value type (`regularisation` with `Text`) and `sample_rule` `Text("bogus")`: `InvalidInput { constraint: <name> }`. `sample_rule` `"centroid"` and `"gauss4"`: `Ok` on P2.
    `set_start` of the wrong length: `InvalidInput { constraint: "start" }`. Before `solve`: `values()` is empty; `evaluate`, `evaluate_gradient`, `evaluate_d2` give `InvalidInput { constraint: "solution" }`. `Observation::Value` with arrays of unequal length: `InvalidInput`.
    The error text of `UnsupportedSetting` names the setting and the method (`Display`).
    Kind check without a kind that is missing: also test the private `check_kind` of `method.rs` in a unit test with a `Capabilities` that lacks `Tangent` (story 1 scenario 4; both real methods list every kind).
    Rust: `///` docs on public items; `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass (run in `packages/loop_interpolation_core`). Mesh and 013 names: use `specs/015-native-pli-p2-methods/api-check.md` (T002); plan names are in `specs/015-native-pli-p2-methods/plan.md` D2.
    ANSWER: do not write the `check_kind` unit test (it is in method.rs, not in your Files); T011 writes it.

- [x] T011 [P] [US1] [M] Implement capabilities checks, settings, `add_*` checks, `set_start` and `values` (D1, D3).
  - Files: `packages/loop_interpolation_core/src/mesh_method/method.rs`
  - Needs: T010
  - Wave: 6
  - Done when: `cargo test --release --test mesh_constraints` in `packages/loop_interpolation_core` passes.
  - Context: Private `fn check_kind(caps: &Capabilities, kind: &str, method: &str, listed: bool) -> Result<(), CoreError>`: error `UnsupportedConstraint { kind: kind.into(), method: method.into() }` when not listed. `kind` = snake case of the variant (`"gradient_norm"`, `"value_bound"`).
    `add_observation` / `add_support_constraint`: check the kind, check the array lengths with the rules of `Problem::add_*` (`InvalidInput { constraint, reason }`; points 3n, vectors 3n, weights n, bounds `lower <= upper`, no NaN bound, weights finite and > 0), then store. Nothing is stored on error. No location is built here.
    `set_setting(name, value)`: names and value types of D1 (`tol` Float, `max_iter` Int > 0, `ridge_factor` Float >= 0, `regularisation` Float >= 0, `steepness_weight` Float >= 0 (P2), `sample_rule` Text `centroid`|`gauss4` (P2)). `constant_norm` `Bool(false)` is `Ok` and does nothing; `Bool(true)` and every other name give `UnsupportedSetting { setting, method }`. Wrong type or value: `InvalidInput { constraint: name, reason }`.
    `set_start(x0)`: length must be `n_nodes`, else `InvalidInput { constraint: "start".into(), reason }`; store in `start`. `values()` returns `&self.solution`.
    Rust: `///` docs on public items; `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass (run in `packages/loop_interpolation_core`).
    ANSWER: also add the unit test of `check_kind` in method.rs, with a `Capabilities` that lacks `Tangent` (story 1 scenario 4).
    ANSWER: also add the before-solve error to `evaluate`, `evaluate_gradient` and `evaluate_d2` (`InvalidInput { constraint: "solution", reason: "solve has not run" }` when no solution exists; the rest of their bodies can stay `todo!()` for T018), so that all tests of `mesh_constraints.rs` pass.
    ANSWER: T019 runs at the same time and adds tests to `mesh_constraints.rs` that need `solve` (T016, T018). Your tests are the ones that do not need a solve; the others stay red until T018.

- [x] T012 [P] [US1] [M] Python fixtures: make the 3 equality fixtures for P1 and P2 and a test that they are current (D8).
  - Files: `packages/loop_interpolation_core/fixtures/make_mesh_fixtures.py`, `packages/loop_interpolation_core/fixtures/mesh/`, `tests/native/test_mesh_fixtures.py`
  - Needs: none
  - Wave: 1
  - Done when: `pytest tests/native/test_mesh_fixtures.py` passes and `ruff check LoopStructural packages` passes.
  - Context: Script in the style of `packages/loop_interpolation_core/fixtures/make_fixture.py`. One JSON file per fixture and order: `cube_split_p1.json`, `cube_split_p2.json`, `box_delaunay_p1.json`, `box_delaunay_p2.json`, `box_split_long_p1.json`, `box_split_long_p2.json`.
    Keys: `name`, `order` (1|2), `nodes` (n x 3), `elements` (m x 4 or 10, Python order), `observations` (list of `{kind: value|gradient|normal|tangent, points, vectors|values, weights}`), `settings` {`regularisation` 0.1, `steepness_weight` 0.01, `sample_rule` gauss4, `tol` 1e-12, `max_iter` 100000}, `eval_points` (10 000 x 3, seed 0, inside the box), `expected_nodes`, `expected_values`, `expected_gradients`, and for P2 `expected_d2` (6 columns, Python order `d2x, dxdy, d2y, dxdz, dydz, d2z`).
    Meshes: `cube_split` = split-grid cube 6x6x6 cells; `box_delaunay` = `scipy.spatial.Delaunay` of 800 random nodes in a box (P2 via `P2UnstructuredTetMesh`); `box_split_long` = split-grid 10x6x4 cells. Python: `P1Interpolator`, `P2Interpolator` (`packages/loop_interpolation/src/loop_interpolation/`), supports in `packages/loop_common/src/loop_common/supports/`. Solve with cg to rtol 1e-12.
    Data: planar and curved fields, noise free, `cube_split` and `box_split_long` with all 4 equality kinds, `box_delaunay` with value and gradient. No interface and no inequality data (OP3).
    `tests/native/test_mesh_fixtures.py`: regenerate each fixture in memory and compare with the file (`np.allclose`, rtol 1e-12). Add `fixtures/mesh/` to the folder only (not `.gitignore`).
    Python: numpy docstrings, type hints, py39 syntax; `ruff check LoopStructural packages` and `black` pass.

- [x] T013 [P] [US1] [M] Write the Rust fixture reader and mesh builder for the tests.
  - Files: `packages/loop_interpolation_core/tests/common/mesh_fixture.rs`, `packages/loop_interpolation_core/tests/common/mod.rs`
  - Needs: T002, T012
  - Wave: 2
  - Done when: `cargo test --release --test mesh_pli_parity` in `packages/loop_interpolation_core` compiles (T014 uses the reader); the unit test of the reader in `mesh_fixture.rs` passes.
  - Context: `pub struct MeshFixture { name: String, order: Order, nodes: Vec<[f64;3]>, elements: Vec<u32>, observations: Vec<Observation>, settings: FixtureSettings, eval_points: Vec<f64>, expected_nodes: Vec<f64>, expected_values: Vec<f64>, expected_gradients: Vec<f64>, expected_d2: Option<Vec<f64>> }`, `pub fn load(name: &str) -> MeshFixture` (reads `fixtures/mesh/<name>.json` with `serde_json::Value`), `impl MeshFixture { pub fn mesh(&self) -> Arc<TetraSupport> }` (builds with `TetraSupport::new` of 014; names from `api-check.md`), `pub fn method(&self) -> MeshMethod` (`new_pli` or `new_p2`, observations added, settings set).
    `FixtureSettings { regularisation, steepness_weight, sample_rule: String, tol, max_iter }`. JSON keys: see T012. `Observation` flat arrays have 3n values for points and vectors (013 D2). Add `pub mod mesh_fixture;` to `tests/common/mod.rs`.
    Unit test: `load("cube_split_p1")` has `nodes.len() == expected_nodes.len()` and `eval_points.len() == 30000`.
    Rust: `///` docs on public items; `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass (run in `packages/loop_interpolation_core`). Mesh and 013 names: use `specs/015-native-pli-p2-methods/api-check.md` (T002); plan names are in `specs/015-native-pli-p2-methods/plan.md` D2.
    ANSWER (fixtures): all JSON arrays are nested except `expected_nodes` and `expected_values` (flatten the others). Build the mesh with `Orientation::Any` (about half of the elements have negative volume); elements are in Python node order. Take `tol` and `max_iter` from the fixture (`tol` is 1e-14).
    ANSWER (correction): observation `values` and `weights` are also flat arrays, like `expected_nodes` and `expected_values`.

- [x] T014 [P] [US1] [M] Test: PLI parity with Python P1 on 3 fixtures (SC-001).
  - Files: `packages/loop_interpolation_core/tests/mesh_pli_parity.rs`
  - Needs: T009, T013
  - Wave: 5
  - Done when: `cargo test --release --test mesh_pli_parity` in `packages/loop_interpolation_core` FAILS (`todo!`), then passes after T018.
  - Context: For `cube_split_p1`, `box_delaunay_p1`, `box_split_long_p1`: `fixture.method()`, `solve()`, `values()` against `expected_nodes`; `evaluate(eval_points)` against `expected_values`; `evaluate_gradient` against `expected_gradients`.
    Tolerances (SC-001, spec 008): values within `1e-8 * (max - min of expected)`; gradients within `1e-6 * max|g|`. If a check fails by less than 100 x, report it; do not widen a tolerance.
    Assert `report.converged`.
    Rust: `///` docs on public items; `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass (run in `packages/loop_interpolation_core`).
    ANSWER: use `tol` and `max_iter` of the fixture settings (`tol` 1e-14).

- [x] T015 [P] [US1] [M] Write the regularisation rows: P1 edge jumps, P2 edge jumps and steepness (D3 step 1, FR-005).
  - Files: `packages/loop_interpolation_core/src/mesh_method/regularise.rs`
  - Needs: T008
  - Wave: 5
  - Done when: `cargo test --release mesh_method::regularise` in `packages/loop_interpolation_core` passes (unit tests written first).
  - Context: Ports of `edge_jumps_p1`, `edge_jumps_p2`, `steepness` in `packages/loop_model_core/src/model/mesh_rows.rs` (base branch; read lines 198-270). Names: `pub(crate) fn edge_jumps_p1(v: &MeshView, w: f64, vectors: Option<&[[f64;3]]>, name: &str) -> Option<RowBlock>`; `pub(crate) fn edge_jumps_p2(v: &MeshView, fs: &FaceSamples, w: f64, vectors: Option<&[[f64;3]]>, name: &str) -> Vec<RowBlock>`; `pub(crate) fn steepness(v: &MeshView, w: f64) -> Vec<RowBlock>`; `pub(crate) fn regularisation_rows(v: &MeshView, cfg: &MeshSettings) -> Vec<RowBlock>` (P1: edge jumps with `cfg.regularisation`; P2: edge jumps and steepness with `cfg.steepness_weight`; nothing if `cfg.regularisation <= 0`).
    P1: for each face `k` with elements `a, b = faces().pairs[k]`: normal `nv` = `faces().normals[k]` or `vectors[k]`; `dt = shape_gradients(a, [0.25;4])`, `dn = shape_gradients(b, [0.25;4])`; row = `contract(dt, nv)` over `element(a)` and `-contract(dn, nv)` over `element(b)`, rhs 0, weight `w`.
    P2: for each face and each sample `i` of 3: gradients at `bary_a[k*3+i]` in `a` and `bary_b[k*3+i]` in `b`; `nv` = normal, or `vectors[k*3+i]`; one `RowBlock` per `i` named `"shared element jump cp{i}"`, weight `w * fs.weight`. Steepness: for every element `e` with `n_shared_faces(e) == 4`, 6 blocks `"gradsteepness_{i}"` (component `i` of `shape_d2(e)`), row over `element(e)`, rhs 0, weight `w`.
    Use `par_map` for the loops over faces. Unit tests: one P1 mesh of two tetrahedra: the jump row of a linear field is 0 (apply row to the node values); a P2 quadratic field has jump rows 0 and steepness row `xx` = 2 * coefficient.
    Rust: `///` docs on public items; `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass (run in `packages/loop_interpolation_core`). Mesh and 013 names: use `specs/015-native-pli-p2-methods/api-check.md` (T002); plan names are in `specs/015-native-pli-p2-methods/plan.md` D2.

- [x] T016 [US1] [M] Write the point-constraint rows: value, gradient, normal, tangent, interface (D3, FR-003).
  - Files: `packages/loop_interpolation_core/src/mesh_method/points.rs`
  - Needs: T008, T019
  - Wave: 7
  - Done when: `cargo test --release mesh_method::points` and `cargo test --release --test mesh_constraints` in `packages/loop_interpolation_core` pass.
  - Context: `pub(crate) fn observation_rows(v: &MeshView, o: &Observation, asm: &mut Assembly)` for the kinds Value, Gradient, Normal, Tangent, Interface (bound kinds are `bounds.rs`). Ports of `value_rows`, `gradient_rows`, `norm_rows`, `tangent_rows` in `packages/loop_model_core/src/model/mesh_rows.rs` (base branch; read lines 272-352) with `Observation` arrays instead of `Table`.
    Locate all points of the observation with one `v.locate_batch(points)`. A point with `NO_ELEMENT`, or a non-finite value, vector or weight, is dropped. Count the dropped points: `asm.dropped.push(drop_report(name, n))` (013 `support_rules::drop_report(name, n) -> Option<DroppedCount>`), `name` = `"value"`, `"gradient"`, `"normal"`, `"tangent"`, `"interface"`.
    Rows: Value `shape(bary) . u = value` over `element(e)`, block `"value"`. Gradient: all strike rows then all dip rows, `shape_gradients(e, bary) . s_local = 0` and `. d_local = 0` with `(s, d) = strike_dip(v.vector_to_local(vec))`, block `"gradient"`. Normal: 3 rows per point `grad[k] . u = vec_local[k]`, block `"norm"`. Tangent: as the port. All direction vectors are WORLD vectors: convert with `vector_to_local` once before the row (OP2). Weight = `weights[i]`.
    Interface: group points by `ids[i].to_bits()` (NaN id dropped); sort groups by the lowest point index; for each point `j` after the first of a group: row `shape_j . u - shape_first . u = 0` over `element(e_j)` and `element(e_first)` (width 2*width), weight `weight`; a group of 1 point gives no row; a point of the group that is outside is dropped and counted. Block `"interface"`.
    Rust: `///` docs on public items; `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass (run in `packages/loop_interpolation_core`). Mesh and 013 names: use `specs/015-native-pli-p2-methods/api-check.md` (T002); plan names are in `specs/015-native-pli-p2-methods/plan.md` D2.
    ANSWER (replaces the text above where it differs): observation points and vectors and the points and results of `evaluate*` are in the LOCAL frame of the support (`api-check.md`, OP2). Do NOT call `vector_to_local` on observation vectors.
    ANSWER: on a P1 mesh the weight of a tangent row is data weight x element volume (as `tangent_rows` of the base branch; keep it). P2 has no volume factor.
    ANSWER: `--test mesh_constraints` needs `solve` (T018). Your check is `cargo test --release mesh_method::points` only (write unit tests first), plus clippy.

- [x] T017 [P] [US1] [M] Write the evaluation functions (value, gradient, second derivative) (D5, FR-007).
  - Files: `packages/loop_interpolation_core/src/mesh_method/evaluate.rs`
  - Needs: T008
  - Wave: 5
  - Done when: `cargo test --release mesh_method::evaluate` in `packages/loop_interpolation_core` passes (unit tests written first).
  - Context: `pub(crate) fn values(v: &MeshView, u: &[f64], points: &[f64]) -> Vec<f64>` (n values), `gradients(...) -> Vec<f64>` (3n), `second_derivatives(...) -> Vec<f64>` (6n, P2 only).
    `let loc = v.locate_batch(points)`. For point `i` with `loc.element[i] == NO_ELEMENT`: all outputs NaN. Else `e`, `bary`: value `sum_k shape(bary)[k] * u[element(e)[k]]`; gradient `v.vector_to_world(sum_k u[..k] * shape_gradients(e, bary)[k])`; second derivative: local `H` from `shape_d2(e)` (component order xx, xy, yy, xz, yz, zz), then `R^T H R` with `R` the rotation of the frame (identity if none; get `R` columns through `vector_to_world` of the 3 unit vectors), output in the same 6-order.
    Loop over points with `par_map`. Non-finite input gives NaN (locate gives no element).
    Unit tests on a P1 and a P2 mesh with a linear and a quadratic node field: value and gradient exact; second derivative of `x*x` is `[2,0,0,0,0,0]`; a point outside gives NaN; a mesh with a 90 degree frame rotation gives rotated gradient and `d2`.
    Rust: `///` docs on public items; `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass (run in `packages/loop_interpolation_core`). Mesh and 013 names: use `specs/015-native-pli-p2-methods/api-check.md` (T002); plan names are in `specs/015-native-pli-p2-methods/plan.md` D2.
    ANSWER (replaces the text above where it differs): observation points and vectors and the points and results of `evaluate*` are in the LOCAL frame of the support (`api-check.md`, OP2). Do not rotate the gradient or d2. The frame unit test: with a rotated frame, local evaluation points give the same results as with no frame. The second-derivative component order is `[xx, xy, xz, yy, yz, zz]` = axis pairs (0,0),(0,1),(0,2),(1,1),(1,2),(2,2) (not the order written above).

- [x] T018 [US1] [M] Implement `assemble`, `solve`, warm start, report and the part warning (D3, D6, FR-006).
  - Files: `packages/loop_interpolation_core/src/mesh_method/method.rs`
  - Needs: T011, T014, T015, T016, T017, T019, T006
  - Wave: 8
  - Done when: `cargo test --release --test mesh_pli_parity --test mesh_p2_parity --test mesh_constraints` in `packages/loop_interpolation_core` pass.
  - Context: Private `fn assemble(&self) -> Assembly`: (1) `regularisation_rows`; (2) for each stored observation in insertion order: Value, Gradient, Normal, Tangent, Interface -> `points::observation_rows`; ValueBound, PairBound -> `bounds::bound_rows(&self.mesh, o, &mut asm)`; (3) each support constraint -> `support::support_rows(&self.mesh, &self.cfg, c, &mut asm)`. `bound_rows` and `support_rows` are stubs (empty bodies, made by T007) until T023 and T026.
    `solve`: `assemble`; if no block, no bound and `cfg.regularisation <= 0`: `Err(CoreError::NoConstraints)`. `SparseProblem::new(n_nodes)`; `add_rows(&b.name, b.width, &b.cols, &b.coefs, &b.rhs, &b.weights)` for each block; `add_bounds` for each bound block; `set_ridge_factor` if set; start = `self.start.take()` or the last solution (if it has `n_nodes` values) else none (`set_start`); `sp.solve(&cfg.solver)` or, with bounds, `sp.solve_bounded(..)`.
    Report: the solver report, `dropped` = `asm.dropped`, warnings = assemble warnings + solver warnings. If not `converged`: warning `"cg did not converge: iterations={n}, residual={r:e}"` (bounded: `"admm did not converge: outer_iterations={n}"` is made by `solve_bounded`). Keep the last iterate; never fail on non-convergence. Store the solution (it is the next start).
    Parts: union-find of the elements over `faces().pairs`. For each part with no data row on any of its nodes (rows of `regularise` do not count; data rows = blocks that are not regularisation blocks and all bound blocks) push `"mesh part {k} (first element {e}) has no constraint"` (k counts parts from 0 in order of the first element).
    `Interpolator::evaluate`, `evaluate_gradient`, `MeshMethod::evaluate_d2`: call `evaluate.rs` with `self.solution`; before the first solve: `InvalidInput { constraint: "solution".into(), reason: "solve has not run".into() }`.
    Rust: `///` docs on public items; `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass (run in `packages/loop_interpolation_core`). Mesh and 013 names: use `specs/015-native-pli-p2-methods/api-check.md` (T002); plan names are in `specs/015-native-pli-p2-methods/plan.md` D2.
    ANSWER (replaces the text above where it differs): observation points and vectors and the points and results of `evaluate*` are in the LOCAL frame of the support (`api-check.md`, OP2). 
    ANSWER (from T017): `evaluate::{values, gradients, second_derivatives}(v: &MeshView, u: &[f64], points: &[f64]) -> Vec<f64>`. Before each call: check "solve has run" first, then that `points.len()` is a multiple of 3 (else `InvalidInput`; the lookup panics). `evaluate_d2` on a P1 method returns `UnsupportedSetting { setting: "evaluate_d2", method: "pli" }`. Remove the `#[allow(dead_code)]` on `mesh_method` in lib.rs only if no warning stays (bounds/support stubs may still need `#[allow(unused)]`); lib.rs may be changed for this.
    ANSWER (from T016): `observation_rows` pushes one `dropped` entry per observation; add up the counts of entries with equal names in the report (as `FdiMethod::solve`).

- [x] T019 [P] [US1] [M] Test: story 1 scenarios and edge cases (outside points, dropped counts, warm start, ties, parts, non-convergence).
  - Files: `packages/loop_interpolation_core/tests/mesh_constraints.rs`
  - Needs: T010, T013
  - Wave: 6
  - Done when: `cargo test --release --test mesh_constraints` in `packages/loop_interpolation_core` FAILS on the new tests, then passes after T018 and T016.
  - Context: Mesh: `from_grid` P1 4x4x4 cells over `[0,4]^3`; field `f = x + 2y - z`; 30 value observations inside. Add tests to the file of T010:
    Outside points: `evaluate` of a point outside gives NaN (value) and 3 NaN (gradient); no panic. 3 value points outside: `report.dropped` has `{ constraint: "value", count: 3 }`. A NaN value: dropped and counted.
    Warm start: solve twice; change `regularisation` 0.1 to 0.05; second `report.iterations` is less than a solve from zero on a fresh method with the same settings.
    Tie: a point on a shared face (for example `[1.0, 1.0, 1.0]`-type node) is in the element with the lowest index: `evaluate` of it equals the value of that element, and two runs give equal results.
    Interface (analytic): 3 points with id 1 on the plane `x = 2` plus value data on both sides: solved values at the 3 points are equal within 1e-6. Gradient/normal/tangent: a normal observation `[1,2,-1]` at 10 points gives `evaluate_gradient` near `[1,2,-1]` (1e-3).
    Parts: two disjoint cubes (nodes and elements of 2 meshes joined, no shared node) with data only in the first: `report.warnings` contains `"mesh part 1"`. Non-convergence: `max_iter = 3`: `converged == false`, the values are finite and a warning with `"did not converge"` exists.
    Stories: 1 (scenarios 2, 3, 5), edge cases 1 to 4 and 6.
    Rust: `///` docs on public items; `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass (run in `packages/loop_interpolation_core`).
    ANSWER: a split-grid P2 system is singular if no value point is in a box-corner element (an element with 1 neighbour). Keep this in mind for each P2 case on a split grid.
    ANSWER (review of wave 5): also add tests that after `solve` a different `regularisation` gives different `values()` (P1), a different `steepness_weight` gives different `values()` (P2), and a large `ridge_factor` changes `values()`. These settings must have an effect (FR-005).

- [x] T020 [P] [US1] [M] Test: thread count does not change the result (SC-008, FR-015).
  - Files: `packages/loop_interpolation_core/tests/mesh_threads.rs`
  - Needs: T018, T014
  - Wave: 9
  - Done when: `cargo test --release --features parallel --test mesh_threads` in `packages/loop_interpolation_core` passes.
  - Context: For fixtures `box_delaunay_p1`, `box_split_long_p1`, `box_delaunay_p2`, `box_split_long_p2`: solve in `rayon::ThreadPoolBuilder::new().num_threads(k).build().unwrap().install(|| ..)` for `k = 1` and `k = 4`; compare `values()` and `evaluate` / `evaluate_gradient` of `eval_points` between the two runs with the SC-001 tolerance of T014 (values `1e-8 * range`, gradients `1e-6 * max|g|`).
    Without the feature `parallel` the file has no test (`#![cfg(feature = "parallel")]`). `rayon` is already an optional dependency; add it to `[dev-dependencies]` only if the build needs it (edit `Cargo.toml` then and say so).
    This test passes at first run (it cannot fail first); say so in the report.
    Rust: `///` docs on public items; `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass (run in `packages/loop_interpolation_core`).

## Phase 4: Stage S3, P2 (user story 2)

- [x] T021 [P] [US2] [M] Test: P2 parity with Python P2 for both sample rules, and the second derivative (SC-002, story 2).
  - Files: `packages/loop_interpolation_core/tests/mesh_p2_parity.rs`
  - Needs: T009, T013
  - Wave: 5
  - Done when: `cargo test --release --test mesh_p2_parity` in `packages/loop_interpolation_core` FAILS (`todo!`), then passes after T018.
  - Context: For `cube_split_p2`, `box_delaunay_p2`, `box_split_long_p2` and for `sample_rule` in `centroid`, `gauss4` (set with `set_setting(SAMPLE_RULE, Text(..))`): `solve`, compare `values()`, `evaluate`, `evaluate_gradient` as in T014 (same tolerances), and `evaluate_d2` of `eval_points` against `expected_d2` (6 columns, order `d2x, dxdy, d2y, dxdz, dydz, d2z`; tolerance `1e-6 * max|d2|`).
    The plain P2 solve does not use the sample rule: both rules give the same field (story 2 scenario 2 holds with Python's field for each rule). The rule matters in T027.
    If the d2 order differs from Python, report it (do not reorder silently); the plan fixes the order as `[xx, xy, yy, xz, yz, zz]`.
    Rust: `///` docs on public items; `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass (run in `packages/loop_interpolation_core`).
    ANSWER: The second-derivative component order is `[xx, xy, xz, yy, yz, zz]` = axis pairs (0,0),(0,1),(0,2),(1,1),(1,2),(2,2) (not the order written above). Python and the fixtures use this order.

## Phase 5: Stage S4, support constraints and folds (user story 3)

- [x] T022 [P] [US3] [M] Test: value and pair bounds with the mesh methods (FR-013).
  - Files: `packages/loop_interpolation_core/tests/mesh_bounds.rs`
  - Needs: T009, T013, T006
  - Wave: 5
  - Done when: `cargo test --release --test mesh_bounds` in `packages/loop_interpolation_core` FAILS (bound rows are empty), then passes after T023.
  - Context: Mesh: `from_grid` 4x4x4 cells over `[0,4]^3`, P1 and P2. Field data: 30 values of `f = x` inside.
    Value bound: add `ValueBound` at 5 points with `lower = -inf`, `upper = 1.0` where the data wants about 3: after the solve, `evaluate` at those points is `<= 1.0 + 1e-3 * range`; without the bound it is near 3.
    Pair bound: two points `a`, `b` with data 1 and 0; `PairBound` `lower = -inf`, `upper = 0` on `f(a) - f(b)`: `evaluate(a) - evaluate(b) <= 1e-3 * range`.
    Infeasible: `lower = 3, upper = 1` is rejected at `add_observation` (`InvalidInput`). Outside point in a bound: dropped and counted as `"value_bound"` / `"pair_bound"` (a pair is dropped when a or b is outside).
    Weights of bounds are checked (finite, > 0; else `InvalidInput`) and not used.
    Rust: `///` docs on public items; `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass (run in `packages/loop_interpolation_core`).

- [x] T023 [P] [US1] [M] Write the bound rows (D6, FR-013).
  - Files: `packages/loop_interpolation_core/src/mesh_method/bounds.rs`
  - Needs: T022, T018
  - Wave: 9
  - Done when: `cargo test --release --test mesh_bounds` in `packages/loop_interpolation_core` passes.
  - Context: `pub(crate) fn bound_rows(v: &MeshView, o: &Observation, asm: &mut Assembly)` for `ValueBound { points, lower, upper, weights }` and `PairBound { points_a, points_b, lower, upper, weights }`.
    ValueBound: locate points (`locate_batch`); row `shape(bary) . u` over `element(e)`, bounds `lower[i]`, `upper[i]`, one `BoundBlock` named `"value_bound"`. PairBound: row `shape_a . u - shape_b . u` over `element(ea)` then `element(eb)` (width 2*width), block `"pair_bound"`. Rows are not scaled.
    Dropped: outside or non-finite point (pair: a or b), counted with `drop_report("value_bound" | "pair_bound", n)` into `asm.dropped`.
    Rust: `///` docs on public items; `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass (run in `packages/loop_interpolation_core`).

- [x] T024 [P] [US3] [M] Python fixture: the analytic fold fixture and its Python misfit (D8, SC-003, OP12).
  - Files: `packages/loop_interpolation_core/fixtures/make_mesh_fixtures.py`, `packages/loop_interpolation_core/fixtures/mesh/fold_an_fold_p1.json`, `packages/loop_interpolation_core/fixtures/mesh/fold_an_fold_p2.json`
  - Needs: T012
  - Wave: 2
  - Done when: `pytest tests/native/test_mesh_fixtures.py` passes (T012 test extended in the same task: add the file `tests/native/test_mesh_fixtures.py` to the change) and `ruff check LoopStructural packages` passes.
  - Context: Extends the script of T012. Also change `tests/native/test_mesh_fixtures.py` (add the two files to its list).
    Mesh: split-grid box `[0,0,0]` to `[1000,1000,500]`, 10 x 10 x 5 cells (P1 and P2). Data: the `an_fold` case of spec 008 (cylindrical fold `z = z0 + A sin(2 pi x / L)`, `L = 500`, `A = 50`, axis `(0,1,0)`): value or normal data for 3 horizons, noise free.
    Vector fields (analytic, same formulas in Python and in the Rust test T025): fold axis `a(x,y,z) = (0,1,0)`; fold direction `d(x,y,z) = (cos t, 0, -sin t)` with `t = atan( A * 2 pi / L * cos(2 pi x / L) )`; dip-isogon direction `g = (sin t, 0, cos t)`.
    Python reference: `DiscreteFoldInterpolator` (P1) and `P2FoldInterpolator` (P2), files `packages/loop_interpolation/src/loop_interpolation/_discrete_fold_interpolator.py`, `_p2_fold_interpolator.py`, with orientation weight 1, axis weight 1, normalisation weight 1, `sample_rule` `gauss4` and `centroid` (P2), regularisation 0.1.
    Extra keys: `fold` {`rule`, `weights`}, `misfit_python` (RMS of the cosine of the angle between the field gradient and the vector (orientation field `d` and axis `a`) at 10 000 `eval_points` inside the mesh), one value for each rule. Keys of T012 stay.
    Python: numpy docstrings, type hints, py39 syntax; `ruff check LoopStructural packages` and `black` pass.

- [x] T025 [P] [US3] [M] Test: support constraints and the fold misfit (SC-003, story 3).
  - Files: `packages/loop_interpolation_core/tests/mesh_fold.rs`
  - Needs: T009, T013, T024
  - Wave: 5
  - Done when: `cargo test --release --test mesh_fold` in `packages/loop_interpolation_core` FAILS (support rows are empty), then passes after T026.
  - Context: Implement the 3 analytic fields of T024 as `struct FoldAxis; struct FoldDir; struct DipIsogon;` that implement `VectorEvaluator` (`vectors(&self, points: &[f64]) -> Vec<f64>`, 3n values, world; NaN allowed), plus a `ScalarEvaluator` and a `RegionEvaluator` for the fixed-value test.
    SC-003: load `fold_an_fold_p1` and `_p2` (both sample rules for P2); add the data observations, `GradientOrthogonal { vectors: axis, weight: 1 }`, `GradientOrthogonal { vectors: dir, weight: 1 }`, `GradientNorm { vectors: dip isogon scaled by 1.0, weight: 1 }`, `DirectionalRegularisation` is not used here. Solve. Misfit = RMS of `cos(angle)` between `evaluate_gradient` and the vector at `eval_points`. Assert `misfit <= 1.1 * misfit_python`.
    Story 3 scenario 1: gradient orthogonal to the axis at the sample points (centroids for P1): `|g . a| / |g| <= 1e-2` RMS. Scenario 2: `FixedValues { reference, scale: 2.0, region = x < 300, weight: 1e3 }`: nodes in the region have `values()[i]` = `2 * reference` within `1e-4 * range`. Scenario 3: `DirectionalRegularisation { directions: dir, weight: 1.0 }` lowers the RMS jump of the gradient along `dir` across shared faces versus no directional term.
    `GradientNorm` analytic: `v = 2 * g` (norm 2): the solved gradient has component `2 +- 1e-2` along `g` at the sample points. Dropped: a vector evaluator that returns NaN at 3 points gives `dropped` with `"gradient_orthogonal"` count 3 (PLI: points are element centres; make the NaN at 3 element centres).
    Closed shape: tests may use `fixture.method()` and then `add_support_constraint`. Rust: `///` docs on public items; `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass (run in `packages/loop_interpolation_core`).
    ANSWER (replaces the formulas and file text above where they differ): the fields are a = (0,1,0), fold direction d = (cos t, 0, sin t), dip isogon g = (-sin t, 0, cos t), t = atan(A k cos kx), k = 2 pi / 500, A = 50 (the old signs were the mirrored fold). `misfit_python` is an object keyed by rule ("centroid" for P1; "centroid" and "gauss4" for P2): ONE RMS over both sets of cosines together, sqrt(mean of cos(grad,d)^2 and cos(grad,a)^2, 20000 values). Set `sample_rule` explicitly for the centroid run. Settings: regularisation 0.1, P2 steepness 0.01, support weights 1, tol and max_iter from the fixture. Evaluators are WORLD; observations and evaluate are LOCAL (no frame here).

- [x] T026 [P] [US3] [M] Write the support-constraint rows (D4, FR-004, FR-014).
  - Files: `packages/loop_interpolation_core/src/mesh_method/support.rs`
  - Needs: T025, T018
  - Wave: 9
  - Done when: `cargo test --release --test mesh_fold` in `packages/loop_interpolation_core` passes.
  - Context: `pub(crate) fn support_rows(v: &MeshView, cfg: &MeshSettings, c: &SupportConstraint, asm: &mut Assembly)`. Local locations go to world with `v.to_world`; evaluators take WORLD points (3n flat); returned vectors go to local with `v.vector_to_local` (013 D3 rule 2). Non-finite results are dropped and counted with `drop_report(name, n)` (`"fixed_values"`, `"gradient_orthogonal"`, `"gradient_norm"`, `"directional_regularisation"`). A node outside the region has no row and is not counted.
    FixedValues: locations = all nodes (`v.node(i)`); keep `region.contains(world)`; `ref = reference.values(world kept) * scale`; row `u[i] = ref`, weight `weight`, width 1, block `"fixed_values"`.
    Sample points of GradientOrthogonal and GradientNorm: PLI (`v.order() == P1`): each element, bary `[0.25;4]`, point `v.barycentre(e)`, weight `weight`. P2: each element and each point of `cfg.sample_rule`: `Centroid` = `[0.25;4]` weight 1; `Gauss4` = 4 points, bary = `a = 0.1381966011250105` for 3 corners and `b = 0.5854101966249685` for the 4th (point `i` has `b` at corner `i`), rule weight 0.25; row weight `weight * sqrt(rule weight)`. Point = `sum_c bary[c] * node(element(e)[c])`.
    GradientOrthogonal: row `shape_gradients(e, bary) . v_local = 0` over `element(e)`. GradientNorm (OP5): one row `shape_gradients(e, bary) . (v_local/|v_local|) = |v_local|`; `|v| = 0` or non-finite: dropped. Blocks named `"gradient_orthogonal"`, `"gradient_norm"`.
    DirectionalRegularisation: PLI: vectors at `v.face_centres()` (to world, evaluate, to local), `edge_jumps_p1(v, weight, Some(&vectors), "directional regularisation")`. P2: vectors at `v.face_samples().local`, `edge_jumps_p2(v, &fs, weight, Some(&vectors), ..)`. A non-finite direction: that face (P2: that sample) gets no row, counted. The isotropic term stays (it is in `regularisation_rows`). Vectors are not normalised.
    Use `par_map`. Rust: `///` docs on public items; `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass (run in `packages/loop_interpolation_core`). Mesh and 013 names: use `specs/015-native-pli-p2-methods/api-check.md` (T002); plan names are in `specs/015-native-pli-p2-methods/plan.md` D2.
    ANSWER: evaluators stay WORLD in and WORLD out, as written. `MeshView::locate_batch` takes local points.
    ANSWER (review of wave 5): `edge_jumps_p1` and `edge_jumps_p2` make a row for each face or sample even for a non-finite direction. Remove those rows yourself (or give the functions only finite rows) and count them as `directional_regularisation`; no NaN row may reach `add_rows`. regularise.rs may be changed for this.
    ANSWER (from T018): the part warning of `solve` treats every block that `support_rows` adds as data. `DirectionalRegularisation` is a regularisation, not data: keep its blocks out of that test (method.rs may be changed for this). Remove the `#[allow(dead_code)]` on `mesh_method` in lib.rs if possible; delete truly unused `MeshView` methods (view.rs and lib.rs may be changed for this).

## Phase 6: Stage S5, factories, model crate, speed (SC-004, SC-005, SC-007)

- [x] T027 [P] [US2] [M] Test: the standard factory (D7).
  - Files: `packages/loop_interpolation_core/tests/standard_factory.rs`
  - Needs: T018, T002
  - Wave: 9
  - Done when: `cargo test --release --test standard_factory` in `packages/loop_interpolation_core` FAILS (`StandardFactory` missing), then passes after T028.
  - Context: `StandardFactory.create("pli", &SupportSpec::Tetra(p1_mesh))` gives a method with `capabilities().method == "pli"`; `"p2"` with a P2 mesh likewise; `"fdi"` with `SupportSpec::Grid { grid, frame: None }` gives `"fdi"`.
    `"pli"` with a P2 mesh, `"p2"` with a P1 mesh, `"pli"` with `SupportSpec::Grid`, `"fdi"` with `SupportSpec::Tetra`, and `"rbf"`: each gives `Err(CoreError::UnsupportedSetting { setting: "method", .. })` (013 D2 rule for `MethodFactory`).
    Use `Arc<dyn MethodFactory>` to check the trait object.
    Rust: `///` docs on public items; `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass (run in `packages/loop_interpolation_core`).

- [x] T028 [US2] [M] Write the factories `mesh_method::Factory` and `StandardFactory` (D7).
  - Files: `packages/loop_interpolation_core/src/mesh_method/factory.rs`, `packages/loop_interpolation_core/src/factory.rs`, `packages/loop_interpolation_core/src/lib.rs`
  - Needs: T027
  - Wave: 10
  - Done when: `cargo test --release --test standard_factory` in `packages/loop_interpolation_core` passes.
  - Context: `mesh_method::factory::Factory` (unit struct) implements `MethodFactory`: `create(method, support)`: `"pli"` + `SupportSpec::Tetra(m)` -> `Box::new(MeshMethod::new_pli(m.clone())?)`, `"p2"` -> `new_p2`. Anything else: `Err(UnsupportedSetting { setting: "method".into(), method: method.into() })`.
    `src/factory.rs`: `pub struct StandardFactory;` implements `MethodFactory`: `"fdi"` -> `crate::fdi_method::Factory.create(..)`; `"pli"` and `"p2"` -> `crate::mesh_method::factory::Factory.create(..)`; other: the same error.
    `lib.rs`: `pub mod factory; pub use factory::StandardFactory;`. Mismatch of order and method gives the error from `new_pli` / `new_p2` (`InvalidInput`); the test of T027 expects `UnsupportedSetting` for it: make `Factory` check `m.order()` first and return `UnsupportedSetting { setting: "method", .. }`.
    Rust: `///` docs on public items; `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass (run in `packages/loop_interpolation_core`).

- [x] T029 [P] [US1] [M] Test: the PLI speed on the claudius volume (SC-004).
  - Files: `packages/loop_interpolation_core/tests/mesh_speed.rs`, `specs/015-native-pli-p2-methods/measurements.md`
  - Needs: T018, T001
  - Wave: 9
  - Done when: `cargo test --release --test mesh_speed -- --ignored --nocapture` in `packages/loop_interpolation_core` prints the median of 3 solve times and `measurements.md` has a section "Native PLI" with it and the ratio to the Python P1 median.
  - Context: `#[ignore]` test. Build the claudius split-grid P1 mesh with `TetraSupport::from_grid` over the box of `LoopStructural/datasets/data/claudiusbb.txt`, with the same cell count as `scripts/native_mesh_baseline.py` (T001), and value + normal observations from `LoopStructural/datasets/data/claudius.csv` (read the header; use the rows that T001 uses).
    Time `MeshMethod::solve` (row build, point location and solve; not the mesh build). 3 runs, median, all threads (`--features parallel`). Compare with 0.25 x the Python P1 median of `measurements.md`.
    Assert only that the solve converged; print the ratio. If the ratio is over 0.25, write the numbers in `measurements.md`, section "Native PLI", and a line "SC-004 target missed: change request" (OP6, C-005); do not fail the test.
    Rust: `///` docs on public items; `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass (run in `packages/loop_interpolation_core`).
    ANSWER: use `cargo test --release --features parallel` for the timed run.
    ANSWER (see measurements.md): `from_grid` with nsteps [38, 55, 27] (node counts) and step [100, 100, 2610/26], 21023 value and 25 normal constraints, all weights 1. Python P1 median 2.016 s; target 0.504 s. The Rust default max_iter is 5000: set a larger value if the solve does not converge, and report the iteration count.

- [ ] T030 [P] [US1] [M] Test: PLI on a split-grid mesh and on a TetGen mesh needs no more iterations on the TetGen mesh (SC-005).
  - Files: `packages/loop_interpolation_core/tests/mesh_conditioning.rs`
  - Needs: T018, T001
  - Wave: 9
  - Done when: `cargo test --release --test mesh_conditioning` in `packages/loop_interpolation_core` passes, or the task stops because the TetGen files are missing.
  - Blocked by: OP7
  - Context: Files `packages/loop_interpolation_core/tests/fixtures/mesh/claudius_tetgen/` (nodes, elements, neighbours; spec 014 `read_tetgen_paths`). The same claudius observations as T029, and the claudius split-grid mesh `from_grid`. Element counts within 20 % of each other (assert).
    Settings: `tol = 1e-8` relative residual (see `measurements.md`, section "Tolerance rule"), `max_iter` 100000. Assert `report_tetgen.iterations <= report_split.iterations` and both `converged`. Print both numbers.
    Observations must be in the world frame of both meshes (same frame, `frame: None`).
    ANSWER: same case numbers as T029 (see its ANSWER line).

- [x] T031 [P] [US1] [M] Test: a golden build case runs with FDI and with PLI and no model line changes (SC-007).
  - Files: `packages/loop_model_core/tests/golden_pli.rs`
  - Needs: T028
  - Wave: 11
  - Done when: `cargo test --release -p loop-model-core --test golden_pli` (run in the repository root) FAILS now (the model crate builds mesh rows itself), then passes after T033.
  - Blocked by: none
  - Context: Take one golden build case of spec 008 (`specs/008-model-golden-suite/plan.md` names the cases; choose a stratigraphic case with one feature). Run it twice through the `Engine` of 013 (`Engine::from_recipe_file(path, Arc::new(StandardFactory), opts)`): once with the recipe interpolator `fdi`, once with `pli` on a P1 mesh support (the recipe key of spec 012).
    Assert: both runs build, the evaluated unit ids agree on at least 90 % of 10 000 random points (the methods differ), and the model crate `src` is not changed by this task (SC-007: no model line changes between the two runs).
    Uses `loop-interpolation-core` as a `[dev-dependencies]` entry of `packages/loop_model_core/Cargo.toml` (edit it only if missing; the 013 example already needs it; OP8).
    Read `specs/013-native-common-core/move-list.md` and `specs/008-model-golden-suite/plan.md` for the case names and recipe keys. The `pli` run fails until T033 (the model crate builds mesh rows itself today); that is the failing start.

- [x] T032 [US3] [M] Model crate: build the fold evaluators (fold geometry to `VectorEvaluator`) (D9).
  - Files: `packages/loop_model_core/src/model/fold.rs`
  - Needs: T031
  - Wave: 12
  - Done when: `cargo test --release -p loop-model-core fold` (run in the repository root) passes.
  - Context: Read `specs/013-native-common-core/move-list.md` first (013 OP1) and the fold code in `fold.rs` (`deformed_orientation`, `fold_norm_target`).
    Add `pub struct FoldEvaluator { /* owned data: Arc of the fold geometry and the frame features */ kind: FoldField }` with `pub enum FoldField { Orientation, Axis, DipIsogon { target: f64 } }` implementing `VectorEvaluator` (013): `vectors(points)` = the world vectors of `deformed_orientation` for `kind`; `DipIsogon` returns `target * dgz` so that `|v|` is the fold norm target (OP5). NaN for a point where the fold is not defined. Unit vectors via the existing `unit_finite_rows`.
    The evaluator owns its data (`Send + Sync`, no borrow of `Model`). The fold norm target `t` comes from `fold_norm_target` (stays in the model crate).
    No row maths here. Python P1 multiplies the target by the weight (OP10): the model does not copy it unless a test of spec 008 needs it.

- [x] T033 [US1] [M] Model crate: switch the mesh jobs to the `Interpolator`; delete `mesh_rows.rs` (D9, FR-009).
  - Files: `packages/loop_model_core/src/model/build.rs`, `packages/loop_model_core/src/model/constraints.rs`, `packages/loop_model_core/src/model/mod.rs`, `packages/loop_model_core/src/model/mesh_rows.rs`, `packages/loop_model_core/src/model/fold.rs`, `packages/loop_model_core/src/model/mesh_extra.rs`
  - Needs: T032
  - Wave: 13
  - Done when: `cargo test --release -p loop-model-core` (run in the repository root) passes, and `cargo test --release -p loop-model-core --test golden_pli` passes.
  - Blocked by: none
  - Context: Read `specs/013-native-common-core/move-list.md` and the `move-list` rows for `mesh_rows.rs` (target `exception: spec 015`). That list is the list of functions to change; a function that is not in it is a question to the maintainer: stop and write it in the report.
    A mesh job calls: `factory.create("pli"|"p2", &SupportSpec::Tetra(support))`; `add_observation` for the data tables (convert a table to `Observation::{Value, Gradient, Normal, Tangent}`; points and vectors in WORLD frame, OP2); fold: `add_support_constraint(GradientOrthogonal { vectors: Arc<FoldEvaluator::Orientation>, weight })` and the same for `Axis`; `GradientNorm` with `DipIsogon { target }` for the normalisation; each fold regularisation term (3 weights) -> `DirectionalRegularisation`; `set_setting("regularisation", cgw)`, `"steepness_weight"`, `"sample_rule"`; `set_start` (warm start; the digest check of the support stays); `solve`; `values`.
    Also delete `mesh_extra.rs` (face quadrature and second derivative of spec 014; the solver crate has its own in `mesh_method/view.rs`) and its `mod` line.
    Delete `mesh_rows.rs` and its `mod` line. No `SparseProblem`, `add_rows(` or `loop_interpolation_core` name may remain in `loop_model_core/src` (013 D11 item 4).
    Weights `gpw`, `npw`, `cpw`, `tpw` multiply the per-point weights inside the `Observation` (the method has no such settings).
    Do not change a tolerance of spec 008. If a golden case changes by more than its tolerance, stop and report.
    ANSWER (replaces the text above where it differs): observation points and vectors and the points and results of `evaluate*` are in the LOCAL frame of the support (`api-check.md`, OP2). Pass the `restore_data` output with no change.
    ANSWER (from T016): the method uses only the per-point weights and rejects weights <= 0, so multiply gpw/npw/cpw/tpw into the data weights, and do not add an observation whose family factor is 0 (or drop points with weight 0, as the old code did).
    ANSWER (from T031): `tests/golden_pli.rs` builds `MeshJob { support, extra, weights, fold }` and names `model::mesh_extra::MeshExtra`. If your change removes or moves these, you may edit only the mesh-job setup of that test. Do not change an assertion.
    ANSWER (maintainer, 2026-12-07): also in Files: `packages/loop_model_core_py/src/lib.rs`, `packages/loop_model_core/tests/fold_build.rs`, `tests/native_folds/test_fold_rows.py`, `tests/native_folds/test_profiles.py`. Delete `NativeModel.mesh_rows` and only the tests that read rows from it (`rows_*` in fold_build.rs).

- [x] T034 [P] [Finish] [S] Empty `ROW_EXCEPTIONS` in the layer check (013 D11).
  - Files: `packages/loop_common_core/tools/check_layers.py`
  - Needs: T033
  - Wave: 14
  - Done when: `python packages/loop_common_core/tools/check_layers.py` (run in the repository root) exits 0.
  - Context: In `check_layers.py` the list `ROW_EXCEPTIONS = ["model/mesh_rows.rs", "model/fold.rs"]` becomes `ROW_EXCEPTIONS = []`. The comment above it says "until spec 015": change it to "empty since spec 015".
    Rule: a file of `loop_model_core/src` that contains `SparseProblem`, `Problem::`, `add_rows(` or `loop_interpolation_core` is an error.
    Python: numpy docstrings, type hints, py39 syntax; `ruff check LoopStructural packages` and `black` pass.

## Phase 7: Finish

- [x] T035 [P] [Finish] [S] Add the mesh-method section to the crate README.
  - Files: `packages/loop_interpolation_core/README.md`
  - Needs: T028
  - Wave: 11
  - Done when: `grep -n "## Mesh methods" packages/loop_interpolation_core/README.md` finds the heading.
  - Context: Add a section `## Mesh methods` with: one paragraph (PLI on P1 meshes, P2 on P2 meshes, both implement `Interpolator`, mesh from spec 014); a table of the settings (`tol`, `max_iter`, `ridge_factor`, `regularisation` default 0.1; P2 only `steepness_weight` default 0.01, `sample_rule` `centroid`|`gauss4` default `gauss4`); a list of the unsupported settings (`precision`, `constant_norm`, `constant_norm_iterations`); one example `StandardFactory.create("pli", &SupportSpec::Tetra(mesh))` then `add_observation`, `solve`, `evaluate`.
    All points and direction vectors are world values. A point outside the mesh gives NaN.
    ANSWER: observations, evaluation points, results and observation direction vectors are in the LOCAL frame of the support (not world). Only the support-constraint evaluators are WORLD. Write the README so.

- [x] T036 [P] [Finish] [S] Add the mesh-method entry to `ROADMAP.md`.
  - Files: `ROADMAP.md`
  - Needs: T033
  - Wave: 14
  - Done when: `grep -n "native PLI and P2" ROADMAP.md` finds the new line.
  - Context: Constitution: `ROADMAP.md` is the source of truth; update it when a stage completes.
    Add one entry in the native stages list (next to the entries of specs 009 to 014): `native PLI and P2 methods (spec 015): mesh interpolation in loop_interpolation_core on the mesh of spec 014; the model crate builds no mesh rows.` Keep the style of the entries around it.

- [x] T037 [Finish] [M] Final checks: fmt, clippy, tests (default and `parallel`), wasm build, layer check, Python gate (SC-006, FR-010).
  - Files: `specs/015-native-pli-p2-methods/verification.md`
  - Needs: T001, T003, T005, T006, T014, T020, T021, T023, T025, T026, T028, T029, T030, T033, T034, T035, T036
  - Wave: 15
  - Done when: `specs/015-native-pli-p2-methods/verification.md` lists each command below with its result, and each result is "pass".
  - Context: In `packages/loop_interpolation_core`: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo clippy --all-targets --features parallel -- -D warnings`, `cargo test --release`, `cargo test --release --features parallel`.
    `cargo build --release --target wasm32-unknown-unknown` for the crate (the `wasm` job of `native.yml` does the same); `cargo tree -p loop-interpolation-core -e normal` lists none of `pyo3`, `numpy`, `wasm-bindgen` (SC-006).
    In the repository root: `python packages/loop_common_core/tools/check_layers.py`, `ruff check LoopStructural packages`, `pytest`, and the golden suite of spec 008.
    For each SC (001 to 008) write the test file and the result. SC-004 and SC-005 may be "target missed" or "waiting for OP7": write the number and say so. A command that is not set in the project: write "not set".

## Wave table

| Wave | Tasks | Tier [S] | Tier [M] |
|---|---|---|---|
| 1 | T001, T002, T003, T012 | 0 | 4 |
| 2 | T004, T013, T024 | 0 | 3 |
| 3 | T005, T007 | 0 | 2 |
| 4 | T006, T008, T009 | 0 | 3 |
| 5 | T010, T014, T015, T017, T021, T022, T025 | 0 | 7 |
| 6 | T011, T019 | 0 | 2 |
| 7 | T016 | 0 | 1 |
| 8 | T018 | 0 | 1 |
| 9 | T020, T023, T026, T027, T029, T030 | 0 | 6 |
| 10 | T028 | 0 | 1 |
| 11 | T031, T035 | 1 | 1 |
| 12 | T032 | 0 | 1 |
| 13 | T033 | 0 | 1 |
| 14 | T034, T036 | 2 | 0 |
| 15 | T037 | 0 | 1 |

## Critical path

T003 -> T004 -> T007 -> T009 -> T010 -> T019 -> T016 -> T018 -> T027 -> T028 -> T031 -> T032 -> T033 -> T034 -> T037

## Dependencies

- Sparse solver chain: T003 -> T004 -> T005 -> T006. The method `solve` (T018) needs T006.
- Mesh method: T002 -> T007 -> T008 -> (T015, T016, T017); stubs T009 -> tests T010, T014, T019, T021 -> T011, T018.
- Fixtures (Python, no mesh code): T012 -> T013 -> parity tests T014, T021, thread test T020. T024 -> T025 -> T026.
- Bounds: T022 -> T023. Factories: T027 -> T028. Model crate: T031 -> T032 -> T033 -> T034.
- Measurements: T001 -> T029, T030 (T030 also waits for OP7). T037 needs the leaves.
