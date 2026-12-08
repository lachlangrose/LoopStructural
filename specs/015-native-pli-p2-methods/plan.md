# Implementation plan: Native PLI and P2 interpolation methods on a tetrahedral mesh

**Feature**: `015-native-pli-p2-methods`
**Date**: 2026-12-06
**Spec**: [spec.md](spec.md)

<!-- A plan says HOW. Write in ASD-STE100 Simplified Technical English. -->

## Start condition

This spec builds after spec 013 (stages S1 to S4: the common crate, the
`Interpolator` trait, `FdiMethod`) and spec 014 (the mesh object) are built
and merged. Spec 013 in turn starts after the branches of 007 and 009 to 012
are merged.

The planner read: the specs 013 and 014, the plans of 013 and 014 (D1, D4,
D6, open points, Handover), the Python P1 and P2 interpolators,
`_quadrature.py`, `_regularisation.py`, `get_quadrature_points` of
`_p2_structured_tetra.py`, the solver crate of `master` (`lib.rs`,
`problem.rs`, `par.rs`, `admm.rs` header) and, from the branch
`feat/011-native-folds-and-meshes` (read only), `sparse.rs` and
`model/mesh_rows.rs`.

Spec 014 is planned but not built. This plan uses the names of the 014
Handover. They differ from the 011 `TetraSupport` (the lookup takes world
points and gives barycentric coordinates; the shape calls take barycentric
coordinates; `Faces` has no quadrature and `faces` is not an `Option`). Every
mesh call is in one file (D2, OP1). Task T001 checks the names against the
built 014 code and changes only that file.

The planner did NOT read `model/build.rs`, `model/constraints.rs`,
`model/restore_data.rs`, `model/fold.rs` (only its item list) and the Python
base class `DiscreteInterpolator`. The model-crate part (D9) follows the
`move-list.md` of spec 013 (013 OP1), not this plan.

## Open points

Each open point has a default. The tasks use the default. No open point
blocks a task, except where a row says so. The maintainer can change a
default before the task starts. Task ids (T001 and later) are provisional.
The spec-tasks skill sets the real ids from the stages of D10 and the Files
lists.

| Id | Question | Default (used by the tasks) | Tasks that use it |
|---|---|---|---|
| OP1 | The mesh calls. Spec 014 is planned, not built. Its names may change in the build. | The `MeshView` of D2 uses the names of the 014 Handover: `locate_batch`, `shape`, `shape_gradients`, `bary_gradients`, `faces`, `neighbours`, `frame`, `nodes`, `element`, `barycentre`. T001 compares them with the built 014 code and changes `mesh_method/view.rs` only. No other file calls the mesh. | T001, T005 |
| OP2 | Coordinate frame of the method calls. 013 D2 gives `evaluate` world points. 013 D4 says the solver crate keeps world coordinates (`FdiMethod::new(grid, frame)` takes the frame). 014 `locate` takes world points. | All points that cross the `Interpolator` interface are WORLD points: `Observation` points, the locations that the method gives to an evaluator, and the points of `evaluate*`. All direction vectors of `Observation` (gradient, normal, tangent) are WORLD vectors. The method converts a vector to the local frame once (`vector_to_local`) before it builds a row, and a gradient back with `vector_to_world`. The mesh converts points inside `locate` (014 FR-013). If 013 is built with another rule, only `MeshView` and the vector calls in `points.rs` change. | T005, T009, T012 |
| OP3 | Interface constraints and inequality constraints have no Python reference on the mesh. Python P1 raises `NotImplementedError` for `add_interface_constraints` and ignores interface data. Python P2 ignores interface and both inequality kinds. Python P1 has value and pair inequality (through the base class and the ADMM solver). | Implement all 7 observation kinds in PLI and in P2 (FR-003, FR-013). Test them with analytic cases (D8), not with Python. The Python fixtures of SC-001 and SC-002 hold no interface and no inequality data. | T009, T010, T011 |
| OP4 | The 011 `SparseProblem` has no bound rows. FR-013 needs them. | Add `SparseProblem::add_bounds` and a bounded solve with ADMM (D6). The ADMM follows `admm.rs` (`z = clip(Qx + u, lower, upper)`, `u += Qx - z`, inner PCG) and the same `Settings` fields. As in FDI, the weight of a bound row is checked but not used. | T002, T003 |
| OP5 | The meaning of `SupportConstraint::GradientNorm` in 013 ("direction and norm that the vector gives") has two readings: three rows (`grad = v`) or one row. The fold normalisation of Python and of 011 is one row: `grad . d = t`. | One row: `(grad . v/|v|) = |v|`. The model passes `v = t * d` to get the fold row. The 013 owner confirms the reading. A change is one function (`gradient_norm_rows`). | T014 |
| OP6 | FR-011 and SC-004. The planner did not measure. The cost split of the Python P1 solve (point location, row build, solve) is unknown. | T001 measures: Python P1 and P2 on the claudius volume, the solve of the same constraints (median of 3, no profiler, reference computer, a stated commit). The measured time includes point location and row build, and excludes the build of the mesh and of its lookup table. It is written in `measurements.md`. SC-004 stays at 25 % (C-005). T017 compares with it and records a change request if the target fails. `Settings.tol` must be a relative residual: T001 reads `cg.rs` and records the rule. | T001, T017, T018 |
| OP7 | SC-005 needs a TetGen mesh of the claudius volume. TetGen is not in the build. | Use the fixture of spec 014 if it has one. If not, the maintainer runs TetGen once and commits the three files to `packages/loop_interpolation_core/tests/fixtures/mesh/claudius_tetgen/` (nodes, elements, neighbours; element count within 20 % of the split-grid mesh). T018 stops until the files exist. Other tasks do not wait. | T018 |
| OP8 | SC-007 needs a test in the model crate that uses the solver crate. | New test file `packages/loop_model_core/tests/golden_pli.rs`. It uses the solver crate as a dev-dependency (the same edge that 013 gives the example). The layer check of 013 reads normal dependencies only. | T022 |
| OP9 | Which Python options are not in the spec: `use_regularisation_weight_scale` and `regularisation_weight_sigma` (P1), `wtfunc` and `quadrature_points` (P2), and the P1 `vector_func`. | Not implemented. A setting that is not in `Capabilities.settings` gives `UnsupportedSetting`. The Python fixtures do not use them. | T008, T012 |
| OP10 | The Python P1 fold normalisation multiplies the target by the weight (`t * w`). P2 does not. | The methods do not copy this. The model keeps the freedom to scale `v`. SC-003 measures the cosine of the orthogonality rows, not the norm, so it does not depend on this. | T014, T015 |
| OP11 | Spec story 3, scenario 2 gives no tolerance for "the nodes in the region have the values of the reference field times the scale". | Test with weight `1e3` and a tolerance of `1e-4` of the value range. | T014 |
| OP12 | The "refolded-fold fixture" of SC-003. The generating geometry of the Laurent 2016 model is not in the repository (spec 008, OP1). | Use the analytic cylindrical fold `an_fold` of spec 008 (axis `(0,1,0)`, wavelength 500, amplitude 50) on a split-grid mesh. The vector fields are closures that Python (numpy) and Rust (`VectorEvaluator`) both define. | T015, T016 |

## Answers

- 2026-12-07 (maintainer): build this spec on the branch of pull request 12
  (`feat/014-native-tetmesh`, commit `ab61c266`). It holds specs 013 and 014,
  not merged. This frees the blockers "spec 013", "spec 014", "spec 008 golden
  suite" and "spec 013 move-list". OP7 stays open (T030).
- 2026-12-07 (maintainer): the base fails before any change. Build anyway. The
  gate is: no new test failure and no new ruff error. Baseline: 381 Rust tests
  pass; 17 pytest tests fail (3767 pass); `ruff check LoopStructural packages`
  reports 114 errors; `check_layers.py` fails on
  `loop_model_core/src/model/mesh_extra.rs`. T033 also deletes
  `mesh_extra.rs`.
- 2026-12-07 (orchestrator, OP2, from `api-check.md`): 013 is built with the
  LOCAL rule. `Observation` points and vectors, and the points and results of
  `evaluate*`, are in the frame of the support. `MeshView::locate_batch` takes
  local points and applies `to_world` before the mesh lookup. No
  `vector_to_local` on observations, no rotation of the gradient or of d2.
  Support-constraint evaluators stay WORLD (D4, no change). This replaces the
  "world" text of OP2, D5 and the Handover for observations and evaluation.
- 2026-12-07 (orchestrator, from `api-check.md`): the order of the second
  derivative is that of the Python code and of the built `shape_d2`:
  `[xx, xy, xz, yy, yz, zz]`. The order `[xx, xy, yy, xz, yz, zz]` in D1, D2
  and the tasks is wrong (SC-002 needs parity with Python). The maintainer can
  change this.
- 2026-12-07 (orchestrator, from T012): fixtures use `tol` 1e-14, not 1e-12 (P2
  solves at 1e-12 are only exact to about 5e-8 of range). The test tolerances
  of SC-001 and SC-002 do not change. On a P1 mesh the weight of a tangent row
  is data weight x element volume (as `tangent_rows` of 011 and Python). A
  split-grid P2 system is singular if no value point is in a box-corner
  element.
- 2026-12-07 (maintainer, T006): the bounded solve is converged only if the
  Boyd residuals pass AND the largest bound violation is within
  `VIOLATION_LIMIT * (max(x) - min(x))`, as `admm.rs` `end_outer`.
- 2026-12-07 (maintainer, T006): the ADMM penalty is scaled to the data:
  `rho = s.rho * mean(diag N) / mean(diag Q^T Q)`, both means over the
  unknowns that a bound row uses. This replaces `rho = s.rho` of D6.
- 2026-12-07 (maintainer, T033): delete `NativeModel.mesh_rows` with
  `mesh_rows.rs`, and the row tests that use it:
  `tests/native_folds/test_fold_rows.py`, the row test in
  `test_profiles.py` and the `rows_*` tests of `fold_build.rs`.
- 2026-12-07 (maintainer, end review): a bounded solve that stops at
  `max_iter` returns the last iterate with `converged = false` and a
  warning (spec edge case 6). `Infeasible` comes only from a stall test,
  as `admm.rs` `end_outer`. This replaces the "at the end" rule of D6.

## Summary

Add one Rust module tree `mesh_method` to the solver crate
`loop_interpolation_core`. It has one struct `MeshMethod` that implements the
`Interpolator` trait of spec 013 for a P1 mesh (PLI) and for a P2 mesh. The
method stores the observations, the support constraints and the settings. At
`solve` it builds weighted sparse rows (ports of the 011 `mesh_rows.rs`, plus
interface and bound rows), solves them with the sparse conjugate-gradient
solver, and keeps the solution for a warm start. Inequalities use a new
bounded solve (ADMM) on the same rows. The method evaluates value, gradient
and (P2) second derivative at world points through the mesh object of spec 014.
Two factories (`mesh_method::Factory` and `StandardFactory`) give the methods
to the model crate. The model crate then stops building mesh rows: its
`mesh_rows.rs` is deleted and the exception list of `check_layers.py` is
emptied (013 Handover).

## Technical context

- **Crates changed**: `loop_interpolation_core` (new modules, `sparse.rs`
  extended), `loop_model_core` (stage S5: delete `model/mesh_rows.rs`, switch
  mesh jobs to the `Interpolator`). `loop_common_core` is not changed.
- **New dependencies**: none in `[dependencies]`. `serde_json` 1 as a
  dev-dependency of the solver crate (fixture files; pure Rust).
- **Features**: `parallel` (existing). No new feature.
- **Solver reuse**: `sparse::SparseProblem` (from 011: `new`, `add_rows`,
  `set_ridge_factor`, `set_start`, `solve`), `cg::conjugate_gradient_preconditioned`,
  `par` shim (`into_par_iter`, `with_min_len`, `PAR_MIN_LEN = 200`),
  `Settings`, `admm::VIOLATION_LIMIT` (1e-4).
- **Python parity sources**: `_p1interpolator.py`, `_p2interpolator.py`,
  `_quadrature.py`, `_regularisation.py`, `_p2_fold_interpolator.py`,
  `_discrete_fold_interpolator.py`.
- **Performance target**: SC-004, 25 % of the Python P1 baseline (OP6).
- **Platforms**: Linux, macOS, Windows, `wasm32-unknown-unknown` (no host
  code; the crate has no thread use without `parallel`).

## Constitution check

Rows are the rules of `.specify/memory/constitution.md`.

| Rule | Result | How the plan agrees |
|---|---|---|
| Test: `pytest` | Pass | Python fixture scripts have a pytest test (`tests/native/test_mesh_fixtures.py`) that checks the fixture files are current. The Rust tests run in `native.yml` (`cargo test --release`). |
| Format: `black .` | Pass | The fixture scripts follow Black. Rust follows `cargo fmt`. |
| Lint: `ruff check LoopStructural packages` | Pass | Each task that changes Python ends with this command. |
| Merge gate: `pytest` and `ruff check` before merge | Pass | The last task of each stage runs both. |
| Code conventions: numpy docstrings, type hints, py39 | Pass | The new Python files have numpy docstrings, type hints and no syntax newer than py39. Rust items have `///` docs (clippy `-D warnings`). |
| `ROADMAP.md` is the source of truth; update it | Pass | The last task of S5 adds the mesh-method entry to `ROADMAP.md`. |
| Independent, reversible stages | Pass | Stages S1 to S5 (D10) each merge alone. S1 to S4 add code and change nothing that runs today. S5 is the only stage that changes the model crate. |
| `GeologicalModel` API is a hard boundary | Pass | No Python API changes. The model crate is a Rust crate behind the Python facade. |
| QGIS plugin in a separate repository | Pass | Not touched. The QGIS job of 013 stays a gate. |
| Features are under `specs/NNN-name/` | Pass | This file. |
| Releases use release-please per package path | Pass | The crates belong to the one Rust release unit of 013 (C-009). No new package path. |
| Amendments by pull request | Not needed | The plan does not change the constitution. |

## Design decisions

### D1 One method struct for PLI and P2 (FR-001, FR-002, FR-008, FR-012)

New folder `packages/loop_interpolation_core/src/mesh_method/`. PLI and P2 have
one code path. The mesh order (`Order::P1` or `Order::P2`) selects the rows.
Two names are kept for the 013 Handover.

```rust
// mesh_method/method.rs
pub struct MeshMethod { /* private: see D3 */ }

pub type PliMethod = MeshMethod;   // built with new_pli
pub type P2Method  = MeshMethod;   // built with new_p2

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SampleRule { Centroid, Gauss4 }        // names of _quadrature.py

impl MeshMethod {
    /// Error `InvalidInput { constraint: "mesh", .. }` if `mesh.order() != Order::P1`.
    pub fn new_pli(mesh: Arc<TetraSupport>) -> Result<MeshMethod, CoreError>;
    /// Error `InvalidInput { constraint: "mesh", .. }` if `mesh.order() != Order::P2`.
    pub fn new_p2(mesh: Arc<TetraSupport>) -> Result<MeshMethod, CoreError>;
    /// Second derivative at world points: 3n values in, 6n values out, order
    /// [dxx, dxy, dyy, dxz, dyz, dzz] (the order of Python `evaluate_d2`).
    /// NaN outside the mesh. Error `UnsupportedSetting { setting: "evaluate_d2",
    /// method: "pli" }` on a P1 method. Error `InvalidInput { constraint:
    /// "solution", .. }` before the first `solve` (as `evaluate`, D5).
    pub fn evaluate_d2(&self, points: &[f64]) -> Result<Vec<f64>, CoreError>;
}
impl Interpolator for MeshMethod { /* D3, D4, D5 */ }
```

`MeshMethod` stays one type, so the code for the two orders is not written
twice. `evaluate_d2` is a method of `MeshMethod`, not of the trait, so spec 013
does not change.

`Capabilities` (`method` is `"pli"` or `"p2"`):

| Field | PLI | P2 |
|---|---|---|
| `observations` | all 7 `ObservationKind` | all 7 |
| `support_constraints` | all 4 `SupportConstraintKind` | all 4 |
| `settings` | `tol`, `max_iter`, `ridge_factor`, `regularisation` | the 4 of PLI, plus `steepness_weight`, `sample_rule` |

The setting names are the constants of `loop_common_core::setting` for the
first four. The two P2 names are new constants in
`mesh_method/method.rs` (`pub const STEEPNESS_WEIGHT: &str = "steepness_weight";`
`pub const SAMPLE_RULE: &str = "sample_rule";`). The value types are:
`tol` Float, `max_iter` Int, `ridge_factor` Float, `regularisation` Float,
`steepness_weight` Float, `sample_rule` Text (`"centroid"` or `"gauss4"`).
A value of another type or an unknown text gives
`CoreError::InvalidInput { constraint: <name>, reason }`.

Defaults: `regularisation` 0.1 (Python `cgw`), `steepness_weight` 0.01
(Python `steepness_weight`), `sample_rule` `gauss4`, `tol`, `max_iter` and the
other fields of `Settings` from `Settings::default()`, `ridge_factor` not set
(the 1e-8 of `SparseProblem`). The weights `gpw`, `npw`, `cpw`, `tpw`, `ipw` of
Python are not settings: they are the weights inside each `Observation`
(013 D2).

Constant norm (FR-012, C-004): `set_setting("constant_norm", Bool(true))` gives
`UnsupportedSetting { setting: "constant_norm", method }`. `Bool(false)` is
accepted and does nothing. `constant_norm_iterations` always gives the error.
`precision` gives the error (the sparse solver is f64 only).

### D2 Mesh adapter `MeshView` (FR-009, OP1)

File `mesh_method/view.rs`. It is the only file that names the mesh type. It
wraps `Arc<TetraSupport>` of `loop_common_core::mesh` (the 014 API).

```rust
pub(crate) struct MeshView { mesh: Arc<TetraSupport> }
impl MeshView {
    pub fn new(mesh: Arc<TetraSupport>) -> MeshView;
    pub fn order(&self) -> Order;                 // mesh.order()
    pub fn width(&self) -> usize;                 // 4 (P1) or 10 (P2)
    pub fn n_nodes(&self) -> usize;               // all nodes, P2 edge nodes included
    pub fn n_elements(&self) -> usize;
    pub fn node(&self, i: usize) -> [f64; 3];     // local frame: mesh.nodes()[i]
    pub fn element(&self, e: usize) -> &[u32];    // `width` node indices
    pub fn barycentre(&self, e: usize) -> [f64; 3]; // local frame
    /// Batch lookup of WORLD points (3n values). `element[i] == NO_ELEMENT`: outside or not finite.
    pub fn locate_batch(&self, points: &[f64]) -> Located;
    pub fn shape(&self, bary: [f64; 4]) -> [f64; 10];                        // first `width` used
    pub fn shape_gradients(&self, e: usize, bary: [f64; 4]) -> [[f64; 3]; 10]; // [node][axis], local frame
    pub fn bary_gradients(&self, e: usize) -> [[f64; 3]; 4];                 // local frame
    pub fn faces(&self) -> &Faces;                // pairs, nodes (3 corner nodes), normals (cross product, not unit)
    pub fn n_shared_faces(&self, e: usize) -> usize; // count of `neighbours(e)` that are not NO_NEIGHBOUR
    pub fn to_world(&self, p: [f64; 3]) -> [f64; 3];          // frame.to_world, or identity
    pub fn vector_to_world(&self, v: [f64; 3]) -> [f64; 3];
    pub fn vector_to_local(&self, v: [f64; 3]) -> [f64; 3];
}
```

Two parts are built in this spec, not by the mesh (014 OP8). Both are in
`mesh_method/view.rs`, as functions of `MeshView`.

1. **Second derivatives of the P2 shape functions.** For an element `e` let
   `g_i = bary_gradients(e)[i]`. The result is `[component][node]` with the
   component order `[xx, xy, yy, xz, yz, zz]` (pairs `(0,0), (0,1), (1,1),
   (0,2), (1,2), (2,2)` of axes `(j, k)`). The matrix is constant in the
   element.
   - Corner node `i` (0 to 3): `4 * g_i[j] * g_i[k]`.
   - Edge node (positions 4 to 9 are the edges `(2,3), (0,3), (0,1), (1,2),
     (1,3), (0,2)` of the corner numbers, the order of 014 D6): for the
     edge `(a, b)`: `4 * (g_a[j] * g_b[k] + g_b[j] * g_a[k])`.
   `pub fn shape_d2(&self, e: usize) -> [[f64; 10]; 6]`.
2. **Face quadrature** (port of Python `get_quadrature_points`, 3 points; the
   1-point rule is not used, OP9). For each shared face `k` with the
   corner nodes `n0, n1, n2` (`Faces.nodes[k]`) the 3 points have the
   reference coordinates `(r, s)` = `(1/6, 1/6)`, `(2/3, 1/6)`, `(1/6, 2/3)`.
   The face barycentric weights are `(1 - r - s, r, s)` for `(n0, n1, n2)`.
   Every point has the weight `1/6` (the Python value; it is not an area).
   The barycentric coordinates of the point in an element are, for each corner
   `c` of the element (`element(e)[0..4]`): the face weight of `c` if `c` is
   one of `n0, n1, n2`, else 0.
   ```rust
   pub(crate) struct FaceSamples {
       pub q: usize,                // 3
       pub weight: f64,             // 1/6
       pub bary_a: Vec<[f64; 4]>,   // n_faces * q, in element pairs[k][0]; index k * q + i
       pub bary_b: Vec<[f64; 4]>,   // the same in element pairs[k][1]
       pub local: Vec<[f64; 3]>,    // the points, local frame (for a direction evaluator)
   }
   pub fn face_samples(&self) -> FaceSamples;   // P2 and the P2 directional term only
   ```
   `local` is `n0 * (1 - r - s) + n1 * r + n2 * s` on the node coordinates.
   *shortcut: the 1-point rule of Python (`npts = 1`) is not offered; add
   a setting `quadrature_points` only if a user needs it (OP9).*

The face centre (PLI directional term) is the mean of the 3 nodes of
`Faces.nodes[k]`: `pub fn face_centres(&self) -> Vec<[f64; 3]>` (local frame).

### D3 Stored state and the row assembly (FR-003, FR-004, FR-005, FR-013, FR-014)

```rust
// private fields of MeshMethod
mesh: MeshView, caps: Capabilities, cfg: MeshSettings,
observations: Vec<Observation>, supports: Vec<SupportConstraint>,
start: Option<Vec<f64>>, solution: Vec<f64>,

struct MeshSettings {
    solver: Settings,                  // tol, max_iter, rho, inner_*, admm_*
    ridge_factor: Option<f64>,
    regularisation: f64,               // Python cgw
    steepness_weight: f64,             // P2 only
    sample_rule: SampleRule,           // P2 only
}
```

`add_observation` and `add_support_constraint` check the kind against
`caps` first (013 D3 rule 1) and then check the lengths of the arrays
(`CoreError::InvalidInput`, the checks of `Problem::add_*`). They store the
item. They do not locate points. A second `solve` builds all rows again from
the stored items, so a changed setting takes effect.
*shortcut: rows are rebuilt at each solve, point location included; cache the
located data per observation if a profile shows it costs more than the solve.*

Row building is in `mesh_method/rows.rs` (shared types), `regularise.rs`,
`points.rs`, `support.rs`, `bounds.rs`. All functions are ports of the 011
`model/mesh_rows.rs`. The port changes the inputs (`Observation` arrays, not
`Table`) and the output (a count of dropped locations). The row maths is not
changed.

```rust
// rows.rs  (moved from the model crate; same fields)
#[derive(Debug, Clone)]
pub(crate) struct RowBlock { pub name: String, pub width: usize, pub cols: Vec<usize>,
    pub coefs: Vec<f64>, pub rhs: Vec<f64>, pub weights: Vec<f64> }
pub(crate) struct Row { /* n, cols[20], coefs[20], rhs, w */ }
pub(crate) fn block(name: &str, width: usize, rows: impl IntoIterator<Item = Row>) -> Option<RowBlock>;
pub(crate) fn par_map<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync + Send) -> Vec<T>;
    // (0..n).into_par_iter().with_min_len(PAR_MIN_LEN).map(f).collect(): the rows keep their order
pub(crate) fn contract(d: &[[f64; 3]; 10], v: [f64; 3], width: usize) -> [f64; 10];
pub(crate) fn strike_dip(n: [f64; 3]) -> ([f64; 3], [f64; 3]);   // copy of the 011 function
```

The 011 functions take a `threads` argument and a thread pool of the model
crate. The port drops them: `par_map` uses the global `rayon` pool, and a
test sets the size with `ThreadPoolBuilder::num_threads(k).build()?.install(..)`
(SC-008). The result does not depend on the pool: `collect` keeps the order of
the rows.

The assembly order (`fn assemble(&self) -> Assembly`), with
`pub(crate) struct Assembly { blocks: Vec<RowBlock>, bounds: Vec<BoundBlock>, dropped: Vec<DroppedCount>, warnings: Vec<String> }`:

1. **Regularisation** (FR-005), only if `regularisation > 0`:
   - P1: `edge_jumps_p1(w = regularisation, vectors = None, name = "edge jump")`.
     One row for each shared face: the jump of `normal . grad` between the
     two elements, with each gradient taken at the element barycentre
     (`shape_gradients(e, [0.25; 4])`).
   - P2: `edge_jumps_p2(w = regularisation)` (one block for each of the 3
     face quadrature points of D2: `shape_gradients(a, bary_a)` and
     `shape_gradients(b, bary_b)`; row weight `w * 1/6`) and then
     `steepness(w = steepness_weight)` (6 blocks `gradsteepness_i`, only the
     elements with `n_shared_faces(e) == 4`; the 6 components in the order
     of D2).
2. **Observations**, in the order of insertion. For each kind the rows are:

| Kind | Rows (port of the 011 function) | Block name |
|---|---|---|
| `Value` | `N . u = value`, `weight`, with `N = shape(bary)` of the located point | `value` |
| `Gradient` | all strike rows, then all dip rows: `grad . s = 0`, `grad . d = 0` with `(s, d) = strike_dip(vector_to_local(v))` (`gradient_rows`) | `gradient` |
| `Normal` | 3 rows for each point: `grad[k] . u = v[k]`, with `v = vector_to_local(v)` (`norm_rows`) | `norm` |
| `Tangent` | the rows of `tangent_rows` | `tangent` |
| `Interface` | star pairing, see below | `interface` |
| `ValueBound`, `PairBound` | bound rows, see D6 | `value_bound`, `pair_bound` |

   *Interface*: group the points by the bit pattern of `ids` (NaN id: dropped).
   Sort the groups by the lowest point index. In a group, pair each point with
   the first point: `N(p_j) . u - N(p_first) . u = 0`, weight `weight`. A
   group of 1 point gives no row. The rule is the one of the FDI method (the
   "star" pairing); the sort makes the row order the same in every run.
3. **Support constraints** (D4).
4. **Dropped locations.** A location is dropped when `locate` gives `None`
   (outside), or a value, a vector or a weight is not finite. The method adds
   the count to `Assembly.dropped` with `support_rules::drop_report(name, n)`.
   The name of an observation is the snake case of its `ObservationKind`
   (`"value"`, `"gradient"`, `"normal"`, `"tangent"`, `"interface"`,
   `"value_bound"`, `"pair_bound"`). A pair bound is dropped when point a or
   point b is dropped. An outside point is not an error (edge case 1). The
   points of one observation are located with one `locate_batch` call.
   `Tangent` also uses `vector_to_local`.

### D4 Support constraints (FR-004, FR-014)

File `mesh_method/support.rs`. The evaluation locations are the 011 sample
points. The method converts each local location to world with
`MeshView::to_world` before it calls an evaluator, and each returned vector to
local with `vector_to_local` (013 D3 rule 2). It never converts twice.

| Constraint | Locations | Rows |
|---|---|---|
| `FixedValues { reference, scale, region, weight }` | All nodes of the mesh (`node(i)` to world; P2 edge nodes included). Keep the nodes for which `region.contains(world)` is true. A node outside the region has no row and is not counted. | One row for each kept node: `u[i] = reference(world) * scale`, weight `weight`. A non-finite reference value is dropped and counted as `"fixed_values"`. |
| `GradientOrthogonal { vectors, weight }` | PLI: the barycentre of each element. P2: the points of `sample_rule` in each element (`centroid`: 1 point, barycentric `[0.25; 4]`, weight 1. `gauss4`: 4 points, `a = 0.1381966011250105` for 3 corners and `b = 0.5854101966249685` for the 4th, weight 0.25 each; the points of `_quadrature.py`; the point of an element is `sum_c bary[c] * corner_c`). | `shape_gradients(e, bary) . v_local = 0`. P2 row weight `weight * sqrt(rule weight)`. PLI row weight `weight`. A non-finite vector or gradient is dropped and counted as `"gradient_orthogonal"`. |
| `GradientNorm { vectors, weight }` | As `GradientOrthogonal`. | One row (OP5): `grad(p) . (v/|v|) = |v|`. A vector with `|v| = 0` or a non-finite vector is dropped and counted as `"gradient_norm"`. |
| `DirectionalRegularisation { directions, weight }` | PLI: the centre of each shared face (`face_centres`). P2: each face quadrature point (`FaceSamples.local`). | The rows of the edge jump with the face normal replaced by the evaluated direction (not normalised): PLI `edge_jumps_p1(weight, Some(vectors), "directional regularisation")`; P2 `edge_jumps_p2_with(vectors)`. A non-finite direction is dropped (the face has no row) and counted as `"directional_regularisation"`. The isotropic term of step 1 stays. |

The sample points of `GradientOrthogonal` and `GradientNorm` on P2 are the
quadrature points of each element. This matches the 011 port of
`P2FoldInterpolator.add_fold_constraints`. On PLI they are the element
barycentres, which matches `DiscreteFoldInterpolator`.

### D5 Evaluation (FR-007)

```text
evaluate(points)           3n -> n
evaluate_gradient(points)  3n -> 3n
evaluate_d2(points)        3n -> 6n   (inherent method, D1)
```

For the batch `locate_batch(points)` gives `element` and `bary` of each point.
If `element` is `NO_ELEMENT` (outside, or not finite), the result is NaN (all
entries). Else with `u` the values of the nodes of `element`: value `sum_i
N_i(bary) u_i`, gradient `vector_to_world(sum_i u_i * dN_i)` with `dN =
shape_gradients(e, bary)`, second derivative `R^T H R` of the local
`H = sum_i u_i * shape_d2(e)[.][i]`, written in the 6-component order. With
no frame, `R` is the identity. The loop over the points uses `par_map`. The
lookup is the mesh lookup (spec 014), so the lowest-index tie rule holds in
every run and for each thread count. Before the first `solve`, `values()` is
empty and the three calls return `Err(CoreError::InvalidInput { constraint:
"solution".into(), reason: "solve has not run".into() })`.

### D6 Solve and the bounded solve (FR-006, FR-013; OP4)

`MeshMethod::solve`:

1. `assemble()`. If there is no block and no bound and `regularisation == 0`,
   return `Err(CoreError::NoConstraints)`.
2. `SparseProblem::new(n_nodes)`. For each `RowBlock`, `add_rows(name, width,
   cols, coefs, rhs, weights)`. For each `BoundBlock`, `add_bounds(...)`.
3. `set_ridge_factor` if `cfg.ridge_factor` is set.
4. Start: `start` from `set_start` if present, else the last solution if
   present, else none. (`set_start` stores the vector; length `n_nodes`, else
   `InvalidInput { constraint: "start", .. }`.)
5. No bound rows: `sp.solve(&cfg.solver)`. Bound rows: `sp.solve_bounded(&cfg.solver)`.
6. Make the report: the report of the solver, plus `dropped`, plus the warnings
   of `assemble` and of the solver, plus, when `converged` is false, one
   warning in the form of the FDI method: `"cg did not converge: iterations={n}, residual={r:e}"`
   (plain) or `"admm did not converge: outer_iterations={n}"` (bounded). The
   result is the last iterate (spec edge case 6). Do not fail.
7. Disconnected parts: build the connected components of the elements from
   `faces().pairs` (union-find). For each component that has no data row in
   its nodes (a regularisation row does not count), push the warning
   `"mesh part {k} (first element {e}) has no constraint"`. Each part keeps its
   own regularisation (the face rows do not cross parts).
8. Keep the solution (`values()`), and as the next start.

Warm start (story 1, scenario 3): the second `solve` starts from the last
solution. A change of a setting or a weight keeps it.

New code in `sparse.rs` (the module of 011):

```rust
/// Bound rows: lower <= a_r . x <= upper. Not scaled by the row norm (the bounds
/// are in field units). Return the number of rows kept. A row with a value that is
/// not finite, a NaN bound, or lower > upper, is dropped with a warning. A bound of
/// minus or plus infinity is allowed (Python pair bounds use it).
pub fn add_bounds(&mut self, name: &str, width: usize, cols: &[usize], coefs: &[f64],
                  lower: &[f64], upper: &[f64]) -> Result<usize, CoreError>;
pub fn n_bounds(&self) -> usize;
/// Solve with the bounds by ADMM (OP4). Same result type as `solve`.
/// Error `Infeasible { worst }` if a bound is violated by more than
/// `admm::VIOLATION_LIMIT * (max(x) - min(x))` at the end (up to 20 rows).
pub fn solve_bounded(self, s: &Settings) -> Result<(Vec<f64>, SolveReport), CoreError>;
```

`solve_bounded` (file `src/sparse_admm.rs`, an `impl SparseProblem` block):
1. Build the normal operator `N` and its diagonal as `solve` does. The plan
   moves that code from `solve` to a private `struct NormalOperator`
   (`from_problem`, `apply`, `diag`, `rhs`) that both `solve` and
   `solve_bounded` use. The plain `solve` gives the same result (T002 tests it
   with the existing sparse tests).
2. Pre-solve `N x = rhs` by PCG from the start.
3. Outer loop up to `s.max_iter`: solve `(N + rho Q^T Q) x = rhs + rho Q^T (z - u)`
   by PCG (`s.inner_max_iter`, `s.inner_tol`), warm started from the last `x`;
   `z = clip(Q x + u, lower, upper)`; `u += Q x - z`. Stop when the primal
   and dual residuals are below `admm_abs_tol * sqrt(m) + admm_rel_tol * scale`
   (Boyd, section 3.3.1; the same stop rule as `admm.rs`).
4. `iterations` of the report is the sum of all CG iterations.

*shortcut: the ADMM here is a plain loop and not a state machine like
`admm.rs`; add a session or progress hook only if a caller needs it.*

Bound rows of the method (`bounds.rs`):
- `ValueBound`: `lower <= N(p) . u <= upper`.
- `PairBound`: `lower <= (N(p_a) - N(p_b)) . u <= upper`.
- `weights` are checked (finite, more than 0) and not used (FDI rule).
- `lower > upper` or a NaN bound: `InvalidInput` at `add_observation` (the
  checks of `Problem::add_value_bound`).

### D7 Factories (FR-001, FR-002, FR-008; SC-007)

```rust
// mesh_method/factory.rs
pub struct Factory;
impl MethodFactory for Factory {
    /// "pli" with `SupportSpec::Tetra` of order P1, "p2" with order P2.
    /// Any other name or support: Err(UnsupportedSetting { setting: "method", method: name }).
    fn create(&self, method: &str, support: &SupportSpec) -> Result<Box<dyn Interpolator>, CoreError>;
}

// src/factory.rs   (new file in the solver crate)
/// All methods of the solver crate: "fdi" (fdi_method::Factory), "pli" and "p2" (mesh_method::Factory).
pub struct StandardFactory;
impl MethodFactory for StandardFactory { /* route by `method` */ }
```

`lib.rs` adds `pub mod mesh_method; pub mod factory; mod sparse_admm;` and
`pub use mesh_method::{MeshMethod, PliMethod, P2Method, SampleRule}; pub use factory::StandardFactory;`.

### D8 Test fixtures (SC-001, SC-002, SC-003, SC-005)

Python writes the fixtures; Rust reads them. Script
`packages/loop_interpolation_core/fixtures/make_mesh_fixtures.py` (the pattern
of `make_fixture.py`). Each fixture is one JSON file in
`packages/loop_interpolation_core/fixtures/mesh/` with the keys:
`name`, `order` (1 or 2), `nodes` (n x 3), `elements` (m x 4 or 10),
`observations` (a list of `{kind, points, vectors|values|ids, weights}`),
`settings` (`regularisation`, `steepness_weight`, `sample_rule`, `tol`),
`eval_points` (10 000 x 3, seed 0), `expected_nodes`, `expected_values`,
`expected_gradients`, and for P2 `expected_d2`. The Python run uses
`P1Interpolator` and `P2Interpolator` on `UnStructuredTetMesh`/`TetMesh`
supports.

| Fixture | Mesh | Data |
|---|---|---|
| `cube_split` | split-grid cube, 6 x 6 x 6 cells | value, normal, gradient, tangent from a planar and a curved field |
| `box_delaunay` | `scipy.spatial.Delaunay` of 800 random nodes in a box | values and gradients |
| `box_split_long` | split-grid box, 10 x 6 x 4 cells | all four equality kinds, with noise-free data |

Each fixture is written for P1 and for P2 (P2 for both sample rules, for the
fold case only). The files hold no interface and no inequality data (OP3).
`tests/native/test_mesh_fixtures.py` regenerates each fixture in memory and
compares it with the file (an array comparison, `rtol 1e-12`).

Analytic tests (no Python): interface (three points with equal id on a known
planar field give equal values), value bound and pair bound (a field with a
violated value is moved inside the bounds; a pair `f(a) - f(b) <= 0`),
fixed values, and the capability errors.

The fold fixture (SC-003, OP12) is `fold_an_fold.json`: the `box_split_long`
mesh, the data of the `an_fold` case of spec 008, and the three analytic
vector fields (cylindrical fold, axis `(0,1,0)`). The Python reference runs
`DiscreteFoldInterpolator` (P1) and `P2FoldInterpolator` (P2) with the same
fields and records the misfit (RMS of the cosine between the field gradient
and the vector, at the 10 000 sample points, inside the mesh).

### D9 Model-crate switch (FR-009; 013 Handover; stage S5)

After the methods exist, the model crate stops building mesh rows:

- Delete `packages/loop_model_core/src/model/mesh_rows.rs`.
- `model/build.rs` makes a mesh job with `StandardFactory`-compatible calls
  only: `factory.create("pli" | "p2", &SupportSpec::Tetra(support))`, then
  `add_observation` for the data tables, `add_support_constraint` for a fold,
  `set_setting("regularisation", ..)`, `set_setting("steepness_weight", ..)`,
  `set_setting("sample_rule", ..)`, `set_start`, `solve`, `values`.
- The fold geometry stays in `model/fold.rs`. The model makes three
  `VectorEvaluator`s of it (orientation, axis, dip-isogon with the target norm
  as `|v|`) and passes them as `GradientOrthogonal` (orientation, axis) and
  `GradientNorm` (normalisation). The fold regularisation terms become three
  `DirectionalRegularisation` constraints. The model keeps the Python
  quirk of OP10 if a result test needs it.
- `ROW_EXCEPTIONS` in `packages/loop_common_core/tools/check_layers.py`
  becomes `[]` (013 D11 item 4).

The list of the functions to change is `specs/013-native-common-core/move-list.md`
(013 OP1). T020 reads it. A function that is not in the list is a question to
the maintainer.

### D10 Order of the stages

| Stage | Content | Gate |
|---|---|---|
| S1 | Measurements (OP6). `NormalOperator` refactor and `add_bounds`/`solve_bounded` in the sparse solver. | `cargo test -p loop-interpolation-core` (existing tests pass; new `tests/sparse_bounds.rs`) |
| S2 | `mesh_method` rows, `MeshMethod` for PLI (observations, regularisation, evaluate, warm start, capabilities), Python fixtures for P1 | SC-001, story 1 scenarios, SC-005, SC-008 for PLI |
| S3 | P2: rows, sample rules, `evaluate_d2` | SC-002, SC-008 for P2 |
| S4 | Support constraints and directional regularisation (D4); fold fixture | SC-003, story 3 scenarios |
| S5 | `Factory`, `StandardFactory`; model-crate switch (D9); speed check; `ROADMAP.md` | SC-004, SC-006, SC-007, `check_layers.py`, spec 008 golden suite |

Each stage merges alone. S1 to S4 add code only.

## Components and files

### C1 Sparse solver extension (D6; stage S1)

Files:
- change `packages/loop_interpolation_core/src/sparse.rs` (`NormalOperator`, `add_bounds`, `n_bounds`)
- create `packages/loop_interpolation_core/src/sparse_admm.rs`
- change `packages/loop_interpolation_core/src/lib.rs` (`mod sparse_admm;`)
- create `packages/loop_interpolation_core/tests/sparse_bounds.rs`
- create `specs/015-native-pli-p2-methods/measurements.md`
- create `scripts/native_mesh_baseline.py` (Python P1 and P2 baseline, the pattern of `scripts/native_claudius.py`)

### C2 Mesh method (D1 to D5; stages S2, S3, S4)

Files (all create unless noted):
- `packages/loop_interpolation_core/src/mesh_method/mod.rs`
- `packages/loop_interpolation_core/src/mesh_method/view.rs`
- `packages/loop_interpolation_core/src/mesh_method/rows.rs`
- `packages/loop_interpolation_core/src/mesh_method/regularise.rs`
- `packages/loop_interpolation_core/src/mesh_method/points.rs`
- `packages/loop_interpolation_core/src/mesh_method/support.rs`
- `packages/loop_interpolation_core/src/mesh_method/bounds.rs`
- `packages/loop_interpolation_core/src/mesh_method/method.rs`
- `packages/loop_interpolation_core/src/mesh_method/evaluate.rs`
- change `packages/loop_interpolation_core/src/lib.rs`
- change `packages/loop_interpolation_core/Cargo.toml` (`serde_json` dev-dependency)
- `packages/loop_interpolation_core/tests/mesh_constraints.rs` (stories 1 and 2 scenarios, edge cases, capabilities, FR-012)
- `packages/loop_interpolation_core/tests/mesh_bounds.rs` (FR-013, analytic)
- `packages/loop_interpolation_core/tests/mesh_pli_parity.rs` (SC-001)
- `packages/loop_interpolation_core/tests/mesh_p2_parity.rs` (SC-002, `evaluate_d2`)
- `packages/loop_interpolation_core/tests/mesh_fold.rs` (SC-003, story 3)
- `packages/loop_interpolation_core/tests/mesh_threads.rs` (SC-008, FR-015)
- `packages/loop_interpolation_core/tests/mesh_conditioning.rs` (SC-005)
- `packages/loop_interpolation_core/tests/mesh_speed.rs` (SC-004, `#[ignore]`, run with `cargo test --release -- --ignored`)
- `packages/loop_interpolation_core/tests/common/mesh_fixture.rs` (reads the JSON of D8)
- `packages/loop_interpolation_core/fixtures/make_mesh_fixtures.py`
- `packages/loop_interpolation_core/fixtures/mesh/*.json` (generated; 3 fixtures and `fold_an_fold.json`)
- `tests/native/test_mesh_fixtures.py`

### C3 Factories (D7; stage S5)

Files:
- `packages/loop_interpolation_core/src/mesh_method/factory.rs` (create)
- `packages/loop_interpolation_core/src/factory.rs` (create)
- change `packages/loop_interpolation_core/src/lib.rs`
- `packages/loop_interpolation_core/tests/standard_factory.rs` (create: names, wrong support, unknown name)

### C4 Model crate and checks (D9; stage S5)

Files:
- delete `packages/loop_model_core/src/model/mesh_rows.rs`
- change `packages/loop_model_core/src/model/build.rs`, `constraints.rs`, `fold.rs`, `mod.rs` (as T020 finds in `move-list.md`)
- create `packages/loop_model_core/tests/golden_pli.rs` (SC-007)
- change `packages/loop_common_core/tools/check_layers.py` (`ROW_EXCEPTIONS = []`)
- change `ROADMAP.md`

## Test strategy

- **Unit tests**: each row function against a hand-computed row on one
  element (value, gradient, normal, tangent, edge jump, steepness); the
  sample rules (point sums, weights sum to 1); `strike_dip`; interface
  grouping (order, NaN id, single point); union-find parts.
- **Parity (Python as the reference)**: SC-001 and SC-002 compare node values,
  values and gradients at 10 000 points, P2 second derivatives, for the 3
  fixtures and (P2) both rules. Tolerances of spec 008: positions `1e-8 *
  box size`, gradients `1e-6`.
- **Scenario tests**: outside point gives NaN and no panic; 3 outside points
  give `dropped = [{constraint, count: 3}]`; second solve with a warm start
  uses fewer iterations than from zero; unsupported kind and setting errors
  name the kind and the method; constant norm on gives the error and off does
  nothing; non-finite value dropped and counted; a point on a shared face is
  in the lowest element in every run; a mesh in two parts gives the warning;
  a solve with `max_iter = 3` gives `converged = false`, the last iterate and
  one warning.
- **Analytic tests**: interface, value and pair bounds, fixed values (OP11),
  `GradientNorm` row, directional regularisation lowers the jump along the
  field direction (story 3, scenario 3).
- **Threads**: SC-008 solves the fixtures in pools of 1 and 4 threads and
  compares to the SC-001 tolerance.
- **Performance check**: `tests/mesh_speed.rs` times the PLI solve of the
  claudius volume (3 runs, median) and writes the number; T017 compares it with
  `measurements.md`. SC-005 counts iterations on the two meshes at the relative
  residual `1e-8`.
- **Build checks**: `cargo build --target wasm32-unknown-unknown` (existing
  job `wasm`), `check_layers.py` (SC-006, SC-001 of 013), `cargo clippy` with
  and without `parallel`.
- **Regression**: `pytest` and the golden suite of spec 008 at S5.

## Requirement coverage

| Id | Covered by |
|---|---|
| FR-001 | D1 (`new_pli`, `Interpolator`), C2 |
| FR-002 | D1 (`new_p2`, `SampleRule`), D4 (sample points), C2 |
| FR-003 | D3 table (value, gradient, normal, tangent, interface), D2 (shape functions) |
| FR-004 | D4 (`FixedValues`, `GradientOrthogonal`, `GradientNorm`; evaluators at the mesh points) |
| FR-005 | D3 step 1 (PLI edge jumps; P2 edge jumps and steepness); weights are settings (D1) |
| FR-006 | D6 (warm start, report, `dropped`, warnings) |
| FR-007 | D5 (`evaluate`, `evaluate_gradient`, `evaluate_d2`; NaN outside) |
| FR-008 | D1 (`Capabilities`), D3 (kind check), D1 (setting errors) |
| FR-009 | D2 (`MeshView` is the only mesh call); `check_layers.py` (SC-006) |
| FR-010 | No host dependency; `par` shim; existing `wasm` job |
| FR-011 | OP6, C1 (`measurements.md`, `scripts/native_mesh_baseline.py`) |
| FR-012 | D1 (constant norm errors) |
| FR-013 | D3 (`ValueBound`, `PairBound`), D6 (`add_bounds`, `solve_bounded`). No Python reference (OP3). |
| FR-014 | D4 (`DirectionalRegularisation`), D3 step 1 and 3 |
| FR-015 | D3 (`par_map` with `parallel`), SC-008 test |
| SC-001 | `tests/mesh_pli_parity.rs`, fixtures (D8) |
| SC-002 | `tests/mesh_p2_parity.rs`, fixtures (D8) |
| SC-003 | `tests/mesh_fold.rs`, `fold_an_fold.json` (OP12) |
| SC-004 | `tests/mesh_speed.rs`, `measurements.md` (OP6) |
| SC-005 | `tests/mesh_conditioning.rs` (OP7) |
| SC-006 | `check_layers.py` of 013 (D11 item 2), existing `wasm` job |
| SC-007 | `packages/loop_model_core/tests/golden_pli.rs` (OP8), D9 |
| SC-008 | `tests/mesh_threads.rs` |

Gaps and notes:
- **G1**: OP3. FR-013 and the interface part of FR-003 have no Python
  reference. The tests are analytic.
- **G2**: OP11. Story 3, scenario 2 has no tolerance. The plan sets one.
- **G3**: OP12. The refolded-fold fixture is replaced by the analytic fold.
- **G4**: SC-004 and SC-005 depend on measurements and a TetGen fixture that
  the planner could not make (OP6, OP7).
- **G5**: FR-015 and SC-008 say "the same result for each thread count".
  The CG dot products add in a different order for each pool size. The
  results are equal to the SC-001 tolerance, not bit equal.

## Handover

Specs 009 to 011 and the model crate use these names.

**Solver crate (`loop_interpolation_core`).**
- `mesh_method::{MeshMethod, PliMethod, P2Method, SampleRule, Factory}`;
  `MeshMethod::{new_pli, new_p2, evaluate_d2}`; `impl Interpolator for MeshMethod`.
- `StandardFactory` (`"fdi"`, `"pli"`, `"p2"`).
- Setting names: `tol`, `max_iter`, `ridge_factor`, `regularisation` (all
  methods); `steepness_weight` and `sample_rule` (`"centroid"` | `"gauss4"`,
  P2 only). Not supported: `precision`, `constant_norm`,
  `constant_norm_iterations`.
- Constraint meaning that other specs rely on: all points and all direction
  vectors that cross the interface are world values (OP2); evaluators get
  world points;
  `GradientNorm` is one row `grad . (v/|v|) = |v|` (OP5);
  `GradientOrthogonal` and `GradientNorm` are sampled at element barycentres
  (PLI) or at the `sample_rule` points (P2); `DirectionalRegularisation` replaces
  the face normal of the edge jump by the direction (not normalised);
  `FixedValues` act on all mesh nodes in the region.
- Dropped names in `SolveReport.dropped`: `value`, `gradient`, `normal`,
  `tangent`, `interface`, `value_bound`, `pair_bound`, `fixed_values`,
  `gradient_orthogonal`, `gradient_norm`, `directional_regularisation`.
- `SparseProblem::{add_bounds, n_bounds, solve_bounded}` (generic; spec 002
  can use them).

**Model crate.** `model/mesh_rows.rs` is removed. A mesh job calls only the
`Interpolator` trait. `ROW_EXCEPTIONS` is empty.

**Python.** `_p1interpolator.py`, `_p2interpolator.py`, `_quadrature.py` and the
fold interpolators stay until the retire step of spec 013 (D12) after the
015 gate. This spec removes none of them.

## Change: caller element choice and face data (2026-12-08)

Decision of the maintainer, after pull request 12 moved to `e810508d`: model
code keeps the Python element choice and face data, and the mesh methods
accept them. This change replaces the parts of D9 and T033 that remove them.

- `loop_common_core` (mesh): `trait ElementSearch: Debug + Send + Sync` with
  `locate(&self, mesh: &TetraSupport, local: [f64; 3]) -> Option<Location>`;
  `struct FaceQuadrature { per_face, points, weights }` (points in the local
  frame); `struct MeshOverrides { search, faces, quadrature }`, all optional.
- `SupportSpec::TetraWith { mesh, overrides }`. `SupportSpec::Tetra` does not
  change.
- The mesh methods use an override when it is present. Without it, the
  behaviour of the common mesh does not change (C-006).
- With a search override, the element comes from the search and the shape
  functions come from the point, as `mesh_rows.rs` did.
- `loop_model_core`: `Search` implements `ElementSearch`; mesh jobs pass the
  recipe search, faces and quadrature. `mesh_rows.rs` stays deleted.

