# Implementation plan: Build PLI and P2 fault frames in the Rust engine

**Feature**: `021-native-mesh-fault-frames` | **Date**: 2026-12-10 | **Spec**: [spec.md](spec.md)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Start condition

Specs 013 to 020 and 019 are built on the branch `feat/019-native-fault`. This
plan is made against that code (worktree on `docs/021-028-specs`, which is
stacked on `feat/019-native-fault`). The build branch is
`feat/021-native-mesh-fault-frames`, made from `feat/019-native-fault`.

The spec has no open `[NEEDS CLARIFICATION]` item. The decisions of the spec
(Clarifications, 2026-12-10) are not open points here:

- PLI and P2 fault frames accept `orthogonal_sample_rule`; FDI refuses it.
- No speed gate. Measure FDI, PLI, P2 and Python on the 8 reference cases.
- The 8 reference cases and the new tolerance of SC-002.
- The mesh frame instructions are generic. The fault gives only the box.
- The foliation rule wins where the 2 settings checks differ.
- A case that Python cannot build gets a stated expected result.

## Open points

| Id | Question | Recommended default | Blocks |
|---|---|---|---|
| OP1 | How does Python count the mesh of a fault support? The FDI rule of spec 019 D3 (steps 5 and 6) counts grid nodes (the `dof < 100` loop) and grid cells (the compare with `nelements`). For PLI and P2, Python reads `interpolator.dof` (P2: vertices and edge nodes) and `support.n_elements` (5 tetrahedra for each cell). The FDI numbers can give a different mesh. | Copy Python. `fault_support` gets the mesh order (D5 step 4): step 5 counts the nodes of the method; step 6 uses the element count of the method (`5 * cells`), so a mesh fault has about 5 times the cells of an FDI fault. T008 records the Python support of the 8 cases first. If Python differs from this rule, copy Python and record it in "Answers". | T016 (the default applies; no task waits) |
| OP2 | The fault kernel holds the 3 coordinates as `GridField` (spec 007). A mesh frame needs a field on a tetrahedral mesh. | `Fault::frame: [SupportField; 3]`, with `impl From<GridField> for SupportField`. `SupportField` exists, implements `FieldEval` and has the writer of the solved fields. This breaks code with a `Fault` struct literal (tests and the Python binding). The alternative (a second field `Fault::mesh_frame`) gives 2 paths in each kernel function. | T007 (the default applies) |
| OP3 | The gradient orthogonal constraint of spec 015 samples **all** elements. Python samples each `step`-th element (`_geological_feature_builder.py`, `install_gradient_constraint`). | Do not use the support constraint for frames. Give the orthogonality rows to the mesh method as `Observation::Tangent` rows at the sample points of the instructions (D4, D6). The rows of the method agree with Python: P1 uses a unit vector and the element volume, P2 uses the weight as given. The support constraint stays for folds. | T012, T018 (the default applies) |
| OP4 | `FaultSettings` of the recipe has no key `cgw` (it is generated from the schema with `deny_unknown_fields`). The spec edge case asks for "the same error as for a foliation" for `cgw` on an FDI fault. A change of the recipe format is out of scope. | No recipe change. A mesh fault uses `cgw = regularisation` of each coordinate, as a foliation with no `cgw`. `cgw` on any fault gives the recipe load error, which names the key. SC-010 lists `cgw` as "not a fault setting". Record this as a limit in the FR-011 table. | T004, T015 (the default applies) |

## Answers

<!-- The maintainer writes the answers to OP1 to OP4 here. -->

- OP1: default accepted by the orchestrator, 2026-12-10.
- OP1, result of T008 (2026-12-14): Python differs from the default rule, so
  copy Python (rule of OP1). Elements are always `5 * cells`. PLI: the
  support box is the FDI fault box; the cell count is about `N0 = 5 *` the
  cells of `G0` (elements about 25 times the FDI cells). P2: the support box is
  the model box with the buffer 0.2 (not the fault box; the `origin` attribute
  of the Python P2 support is stale, node 0 is the real origin); the element
  count is about `N0`, thus the cells are about the cells of `G0`. Numbers
  (FDI cells; PLI cells; P2 cells): an_fault_throw 10368, 41x41x31, 25x25x17;
  an_fault_tip 9500, 44x35x33, 25x25x17; ex_fault_1_fault_only 9880,
  44x33x35, 25x25x17; ex_basic_7_fault_parameters_a 10166, 45x39x30, 29x29x13.
  The element order of the Python mesh: cell by cell, x fastest, 5 tetrahedra
  for each cell, the centre tetrahedron first. The fixtures in
  `tests/data/mesh_faults/` are the reference.
- Not verified item (method list error names the fault): option A, decided by
  the managing session for the maintainer, 2026-12-14. T013 found that the load
  error for `interpolatortype: [PLI, FDI, FDI]` gives only the index
  ("recipe error at model.features[0]: ..."). T016 changes the error text only
  in `src/recipe.rs` (and the v2 conversion file only if the v2 path cannot
  carry the name without it): a load error inside a feature entry names the
  feature, for example "recipe error at model.features[0] (fault 'fault'):
  ...". The index and the serde detail stay in the text. If the name is not
  known at that point, the index alone stays. No change of what the reader
  accepts, of the schema or of the fixtures.
- Wave 8 (T016), decided by the managing session for the maintainer,
  2026-12-15:
  - Method list error: the text comes from `path_error` in
    `src/history/mod.rs` (serde_path_to_error), not from `src/recipe.rs`. The
    change of the error text lands in `src/history/mod.rs`: for the path
    `model.features[i]` it reads `name` and `kind` of entry i from the raw YAML
    value and adds them; with no name the index alone stays. `src/recipe.rs`
    is not changed.
  - `reference.fault` in the `tests/data/mesh_faults/*.json` fixtures is the
    Python `feature_name_index`, not the chain index. The T013 test maps it to
    the chain index by fault name. The fixtures and the generator stay.
  - Not verified item (points before the `inside` filter) is false for one
    entry: `ex_fault_1_fault_only` PLI, job 1 against coordinate 2, has 44
    points in Python and 25410 in Rust. Cause, confirmed in the source:
    `LoopStructural/modelling/features/builders/_geological_feature_builder.py`
    line 392 keeps only the samples whose reference gradient is finite and not
    zero (`valid`), and line 406 passes only `points[valid]` to
    `add_gradient_orthogonal_constraints`. Python filters at record time; Rust
    keeps all samples in the instructions and filters at build time
    (`orthogonal_rows_cached`, counted in `excluded`). The T013 test checks that
    the Python points are a subset of the Rust points; a T018 test checks that
    the rows that Rust keeps after its filter are the 44 Python points.
- T018 convergence: option A (opt-in Jacobi-scaled stop rule for fault mesh
  jobs, matching Python), decided by the managing session for the maintainer,
  2026-12-15. Python's coordinate 1 and 2 references stop at a relative
  residual of about 0.15 to 0.21, so SC-002 measures parity with Python, not
  solve accuracy. Details: Python runs CG on the column-scaled system and stops
  at `||S r|| <= max(1e-8 * ||S rhs||, atol)` with `atol` = the model tol and
  `maxiter` = 10 * n, and only warns at the limit
  (`_discrete_interpolator.py:120, 963-967`, `_solver_strategy.py:64-75,
  306-313`). Rust stopped at `||r|| / ||rhs|| <= tol` on the unscaled
  residual. The new rule is a named mesh-method setting (`"scaled_stop"` in
  `mesh_method/method.rs`), not a `Settings` field; it is off by default, so
  grid solves, foliation mesh solves and every other caller take the old path
  (a test shows the same iterations and the same solution bit for bit with the
  option off). Only fault mesh jobs set it (`model/build.rs` `solve_mesh`):
  `atol = tol`, `rtol = 1e-8`, P1 `max_iter = 10 * nodes`. Jacobi PCG stays;
  no other preconditioner. NoConvergence at the limit stays an error (SC-015).
- T018 run 3 result (managing session, 2026-12-15): option A. The flag
  "scaled_stop" is accepted in `set_setting` before the caps check (like
  `constant_norm`); it is not in `caps.settings`, because an existing test
  checks the exact list. This deviation is accepted. The SC-002 tolerance
  (1e-3 of the range) does not change; a floor for a coordinate whose
  reference is near zero is a spec change for the maintainer (open item).
  `check_frame` reports all 3 coordinates before it fails. The recipe test
  compares ids with the reference ids (the an_fault_throw PLI reference ids are
  all -1). The SC-002 comparisons that still fail, and the an_fault_tip PLI c2
  NoConvergence at the limit (550800 iterations, ||S r|| = 1.17e-4), are
  marked `[!]` with their numbers. Slow tests of T022 and T023 run once in the
  wave and once at the end.
- T018: option B, decided by the managing session 2026-12-15. PLI fault frames
  match Python exactly, and like Python they do not displace on small models
  (the P1 orthogonal weight w x element_size makes ||S rhs|| about atol). The
  maintainer settled this with spec 029-pli-orthogonal-weight (draft, built
  after 023): one measure weight for the PLI and P2 element and face terms,
  new PLI references, the marked PLI tests fixed and `scaled_stop` removed.
  Spec 021 keeps option B with no change to code or tests; verification.md
  points open items (i) and (ii) to spec 029. Diagnosis report:
  `side-session-notes/local_9edce66c-5f1d-4045-80cc-472acd5b9a1d/spec021_t018_stop_rule_diagnosis.md`
  (in the Claude application support folder). No "keep the last iterate" rule
  and no relative 1e-6 rule; NoConvergence at the limit stays. The 2 ids tests
  follow the spec 020 rule (the basement id where no group has a value,
  `specs/020-geological-history/verification.md` "Changed references").
- SC-016 test (T025 result), option A, decided by the managing session
  2026-12-15: the test solves once, then evaluates the same solved field with
  1 thread and with 4 threads, and asserts bit-equal values (plan D2:
  `Search::locate` is a pure function of the point). With `parallel`, the CG
  solve is not bit-reproducible across thread counts (about 1e-9, another
  summation order). This is a minor open item, out of the scope of 021. The
  solver does not change.
- OP2: default accepted by the orchestrator, 2026-12-10.
- OP3: default accepted by the orchestrator, 2026-12-10.
- OP4: default accepted by the orchestrator, 2026-12-10.


## Summary

Stage S1 merges the 2 copies of the settings check into one module. The
foliation rule wins. Stage S2 changes the fault kernel so that a frame
coordinate can be a mesh field, and adds a build time for each job and a query
of one frame coordinate. Stage S3 adds generic frame instructions on a mesh
(one mesh, the orthogonality entries, the solve order) and uses them for PLI and
P2 faults. Stage S4 lets the build solve a fault member on a mesh. Stages S5 and
S6 test mixed models and edits, and add the save and load of mesh frames. Stage
S7 measures the time of the frame builds.

New numerical code: the element samples of the orthogonality (`centroid` and
`gauss4`) and the mesh count of the fault support (OP1). The mesh, the PLI and
P2 solves, the restore and the displacement exist.

## Facts confirmed in the code

All paths are under `packages/loop_model_core/src/` unless the path has a
package name.

- The 2 settings checks are copies. Solver name: `instructions/fault.rs:689-694`
  and `instructions/mod.rs:251-256`. Unsupported settings: `fault.rs:675-688`
  and `mod.rs:239-250`. Weights: `fault.rs:695-727` and `mod.rs:257-275`. Solve
  settings (`max_iter`, `tol`, `rtol`, `atol`): `fault.rs:813-833` and
  `mod.rs:337-355`. The fault check also refuses each method other than FDI
  (`fault.rs:668-674`).
- `mesh_order` (`mod.rs:200`) maps PLI and P1 to `Order::P1`, P2 to
  `Order::P2`, and names `P2Fold`, `DFI`, `FDI_CN` and `P1_CN` as not supported.
- `fault_support` (`instructions/support.rs`) makes one grid for the 3
  coordinates. `mesh_job(grid, order, frame, weights)` makes a `MeshJob` from a
  grid with `TetraSupport::from_grid` and `Search::Cells`.
- `Fault::frame` is `[GridField; 3]` (`fault/mod.rs`). `restore.rs` reads it with
  `value` and `gradient`. `model/constraints.rs` reads it as `&dyn FieldEval`.
  `SupportField` and `TetraField` are in `mesh/field.rs`.
- `ModelSnapshot::check_jobs` (`model/build.rs`) refuses a mesh job that builds
  a fault member ("a mesh job builds a feature"). `build_mesh_job` does not read
  `Job::orthogonal`. The grid path collects the 3 members in
  `frames: HashMap<usize, [Option<GridField>; 3]>` and installs the `Fault` when
  all 3 exist.
- The mesh method of spec 015 adds `Observation::Tangent` rows as Python adds a
  gradient orthogonal row: P1 makes the vector a unit vector and multiplies the
  weight by the element volume; P2 uses the vector and the weight as given
  (`loop_interpolation_core/src/mesh_method/points.rs`).
- `SupportConstraint::GradientOrthogonal` samples each element at its centre
  (PLI) or at the `sample_rule` points (P2), with no `step`
  (`mesh_method/support.rs`).
- Python samples each `step`-th element at its barycentre. With a sample rule it
  uses `tet_quadrature_points` and the weight `w * sqrt(q)`; `gauss4` has
  `q = 0.25`, so the weight is `0.5 * w`. The `gauss4` points are the
  barycentric points with `0.5854101966249685` at corner `i` and
  `0.1381966011250105` at the other 3 corners, in corner order. The anisotropy
  entries use `step = 1` and no sample rule (`_fault_builder.py`).
- Python evaluates the reference gradient with `ignore_regions=True` and makes it
  a unit vector. It leaves out a point with a gradient that is not finite or is
  0. `orthogonal_rows_cached` (`model/constraints.rs`) does the same.
- `FaultSettings` has `orthogonal_sample_rule: Option<SampleRule>`
  (`recipe::SampleRule::{Centroid, Gauss4}`) and no `cgw` (OP4).
- `solved_field` (`api.rs`) writes a `SupportField::Tetra` field for P1 and P2.
  `load.rs` has `support_field` for foliations and `grid_field` for faults.
- `UpdateReport` has no build time. `BuildReport::seconds` exists.
- The Python native build rejects a fault on a mesh. The references must come
  from the Python solve.

## Technical context

- Rust 2021. Crates `loop_model_core` (feature `recipe`),
  `loop_interpolation_core`, `loop_common_core`, `loop_model_core_py`.
- No new dependency. The recipe format and the `.fields.npz` format do not
  change. No Python production code changes.
- Layer rules (`packages/loop_common_core/tools/check_layers.py`) do not change.
- This repository has no cargo lock script. Run the commands of
  `.dev-tools/project.json` in the package folder, one cargo command at a time.

## Constitution check

| Rule | Status |
|---|---|
| Test: `pytest` | Met. The fixture script has a test in `tests/native/`. |
| Format: `black .` | Met for the new Python files. |
| Lint: `ruff check LoopStructural packages` | Met. No production Python changes. |
| Merge gate | Met: `pytest` and `ruff` before merge. |
| Numpy docstrings, type hints, py39 | Met in the new Python scripts. |
| `ROADMAP.md` is the source of truth | Update step 4 when the stage completes (T024). |
| Independent, reversible stages | Met: S1 to S7 below. |
| `GeologicalModel` API boundary | Met: no change. |
| QGIS plugin separate | Not affected. |
| Specs under `specs/NNN-name/` | Met. |
| release-please per path | 2 Rust packages change (`loop_model_core`, `loop_model_core_py`). Use one conventional commit scope for each. |
| Amendments by pull request | No amendment. |

## Design decisions

### Stage order

| Stage | Content | Test on its own | Needs |
|---|---|---|---|
| S1 | One settings check for faults and foliations (D1) | FDI fault and FDI foliation table (SC-010, FDI part); all 017 to 019 tests | none |
| S2 | Frame fields on a mesh, build time, frame query (D2, D3) | all present tests; FDI fault time and frame query | S1 (shared files), OP2 |
| S3 | Generic mesh frame instructions and mesh fault instructions (D4, D5) | fixtures of the 8 cases; no solve | S2, OP1, OP3 |
| S4 | Build of a mesh fault member (D6, D7) | `an_fault_throw` PLI to values; frame values against Python | S3 |
| S5 | Mixed models, cases of spec 019, edits (D7) | SC-003 to SC-008, SC-015 | S4 |
| S6 | Save and load of mesh frames (D8) | SC-009 | S4 |
| S7 | Measurements (D9) and finish | SC-014 | S4 |

### D1. One settings check (FR-010, FR-011; S1)

New `instructions/settings.rs`. `make_job` and `fault_instructions` call it. The
fault keeps the checks of the settings that only a fault has.

```rust
/// The settings that a foliation and a fault share, as the recipe gives them.
#[derive(Debug, Clone, Copy)]
pub(crate) struct SharedSettings<'a> {
    pub method: InterpolatorType,          // default FDI
    pub cgw: Option<f64>,                  // always None for a fault (OP4)
    pub cpw: Option<f64>,
    pub npw: Option<f64>,
    pub gpw: Option<f64>,
    pub tpw: Option<f64>,
    pub ipw: Option<f64>,
    /// 1 value for a foliation, 3 for a fault. Empty: not given.
    pub regularisation: &'a [f64],
    pub tol: Option<f64>,
    pub nelements: Option<f64>,
    pub buffer: Option<f64>,
    pub solver: Option<&'a str>,
    pub solver_kwargs: Option<&'a SolverKwargs>,
    pub position_tolerance: bool,          // the setting of the feature
    pub model_position_tolerance: bool,    // the key of the model
}

/// The result of a check that passed.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CheckedSettings {
    /// `None`: FDI.
    pub order: Option<Order>,
    pub weights: DataWeights,   // cpw, npw, gpw, tpw, ipw; default 1.0
    pub cgw: Option<f64>,
    /// Default 1.0 for each given place.
    pub regularisation: Vec<f64>,
    pub nelements: f64,         // default 10000
    pub buffer: f64,            // default 0.2
}

/// Check the shared settings. The error is `ModelError::Instructions` with the
/// name of `feature` and the text of the foliation rule.
pub(crate) fn check_shared(feature: &str, s: &SharedSettings) -> Result<CheckedSettings, ModelError>;

/// The solve settings: `max_iter` (if any), `tol`, then `rtol` and `atol` (if given).
/// `nodes`: the grid nodes for FDI, the mesh nodes for P2, not used for PLI.
pub(crate) fn solve_settings(
    kwargs: Option<&SolverKwargs>,
    tol: Option<f64>,
    bbox: &BoundingBoxEntry,
    order: Option<Order>,
    nodes: usize,
) -> Vec<(String, SettingValue)>;
```

The check order and the texts are those of `make_job` today:

1. Method: `mesh_order`; error "the method {name} is not supported".
2. Not supported, first that applies: `cgw` with FDI, `ipw` with a mesh,
   `position_tolerance`, `position_tolerance of the model`; error "the setting
   {name} is not supported".
3. Solver: other than `cg` and `native`; error "the setting solver = {s} is not
   valid".
4. Weights, in this order: `cpw`, `npw`, `gpw`, `tpw`, `ipw` (finite), `cgw`
   (finite, not negative), each value of `regularisation` (finite; not negative
   for a mesh with no `cgw`), `tol` (finite); error "the setting {name} = {v} is
   not valid".
5. `nelements` finite and above 0; `buffer` finite and not negative; error "the
   setting {name} = {v} is not valid".

`solve_settings`: `max_iter` = `kwargs.maxiter`, else `10 * nodes` for FDI and
P2, else none for PLI. `tol` = the recipe value, else `1e-10` times the largest
side of the model box. `rtol` and `atol` only if given.

`DataWeights` (`instructions/rows.rs`) gets `#[derive(Debug, Clone, Copy,
PartialEq)]` if it does not have it.

**Fault after S1.** `fault_instructions` calls `check_shared` with the 3 values
of `regularisation` (`[v; 3]` for a scalar) and `cgw: None`. Then it checks its
own settings: `w1`, `w2`, `w3`, `fault_trace_anisotropy`,
`fault_dip_anisotropy` (finite), `step >= 1`, `steps >= 0`, and
`orthogonal_sample_rule` with FDI ("the setting orthogonal_sample_rule is not
supported"). Until S3, a fault with PLI or P2 keeps its error "the setting
interpolatortype = {method:?} is not supported for fault {fault}".

**The cases of FR-011 and their result after this spec:**

| Case | Foliation before | Fault before | Both after | Golden effect |
|---|---|---|---|---|
| Default `max_iter` | FDI `10 * grid nodes`; P2 `10 * mesh nodes`; PLI none | always `10 * grid nodes` | foliation rule | none: FDI faults keep `10 * grid nodes` |
| `cgw` with FDI | error "not supported" | no key: recipe load error | no change (OP4) | none |
| `ipw` with a mesh | error "not supported" | (no mesh fault) | error for a mesh fault too | none |
| `nelements` not valid | "the setting nelements = v is not valid" | "the support (nelements = ...): ..." | foliation text | none (golden values are valid) |
| `buffer` not valid | "the setting buffer = v is not valid" | no check (grid error later) | foliation text | none |
| `regularisation` not valid | the value; not negative on a mesh with no `cgw` | the sum of the 3 values | each value, foliation rule | none |
| Method not supported | "the method P2Fold is not supported" | "the setting interpolatortype = P2Fold is not supported for fault F" | foliation text; the error names the fault in `feature` | none |
| `cpw` to `ipw`, `tol`, `solver`, `position_tolerance`, `rtol`, `atol`, default `tol` | as now | same rule, same text | no change | none |
| `orthogonal_sample_rule` | not a foliation key | error for each method | error for FDI only (FR-003) | none |

Thus no foliation result and no FDI fault result changes. T025 runs the fault
golden tests and lists each result that changes (expected: none).

### D2. Frame fields on a mesh (FR-006; S2; OP2)

- `fault/mod.rs`: `Fault::frame: [SupportField; 3]`.
- `mesh/field.rs`: `impl From<GridField> for SupportField` (gives
  `SupportField::Grid`).
- `fault/restore.rs`: read the frame through `FieldEval::value` and
  `FieldEval::gradient`. A `TetraField` gives NaN outside the mesh, as a grid.
  So a point outside the mesh has no frame value, and the fault does not move it
  (spec edge case).
- `model/build.rs`: `frames: HashMap<usize, [Option<SupportField>; 3]>`. The
  previous field of a grid fault member is the `SupportField::Grid` of the old
  frame; a `Tetra` member has no previous field.
- `api.rs`: the slot feature of a fault is `frame[0].clone()`; `solved_fields`
  writes `frame[k].clone()` with no `SupportField::Grid(..)` wrap.
- `load.rs`: the fault members are `SupportField::Grid` in S2 (S6 adds meshes).
- Each `Fault { frame: [a, b, c], .. }` literal becomes
  `frame: [a.into(), b.into(), c.into()]`. Files: `extents.rs`,
  `instructions/mod.rs`, `load.rs`, `model/fold.rs`, `fault/restore.rs` (tests),
  `packages/loop_model_core_py/src/lib.rs`, and the tests `fault_gradient.rs`,
  `fault_grid_field.rs`, `fault_restore.rs`, `fold_build.rs`,
  `grid_field_frame.rs`, `model_build.rs`, `model_eval.rs`, `unit_lookup.rs`.
  A test that reads `frame[k].values` matches `SupportField::Grid`.

Evaluation on a face or an edge: `Search::locate` is a pure function of the
point, so the result does not depend on the thread count (SC-016).

### D3. Build time and frame query (FR-015, FR-006; S2)

`api.rs`:

```rust
pub struct UpdateReport {
    // ... the fields of today ...
    /// For each solved job, its name and its build time in seconds, in build order.
    /// A fault gives 3 entries, `<fault>__0`, `__1` and `__2`.
    pub build_seconds: Vec<(String, f64)>,
}
```

`Model::solve` pushes `(r.name.clone(), r.seconds)` for each `BuildReport`.

```rust
/// The value of one frame coordinate of a built fault at world points (x y z for
/// each point). NaN where the frame has no value (outside the support or outside
/// a region of the member).
pub fn evaluate_fault_frame(&self, fault: &str, coordinate: usize, points: &[f64])
    -> Result<Vec<f64>, ModelError>;
```

Errors as `evaluate_fault_displacement`: `UnknownFeature` (not a fault of the
model), `UnsupportedEvents` (a blocked fault), the "not built" error (a fault
with no field). A coordinate above 2 gives `UnknownFeature` with the name
`<fault>__<coordinate>`. The points pass `to_points`. It reads
`FaultChain::frame_value_batch(index, coordinate, &pts, &sides, &restored,
threads)` with `Side::Free` for each fault, `false` for each fault, and the
thread count of the model, inside `self.run`.

### D4. Generic mesh frame instructions (FR-001, FR-003, FR-017; S3; OP3)

New `instructions/frame.rs`. It does not read a fault. Spec 025 uses it for
PLI and P2 fold frames.

```rust
/// The orthogonality settings of a frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FrameOrthogonality {
    pub w1: f64,
    pub w2: f64,
    pub w3: f64,
    /// Sample each `step`-th element (at least 1).
    pub step: usize,
    /// `None`: the barycentre, weight factor 1.
    pub sample_rule: Option<SampleRule>,   // crate::recipe::SampleRule
    /// The element scale of a faulted reference (spec 019: min model step / 10).
    pub scale: f64,
}

/// The parts of a frame on a mesh that do not depend on the feature.
#[derive(Debug, Clone)]
pub(crate) struct MeshFrame {
    /// One mesh for the 3 coordinates.
    pub support: Arc<TetraSupport>,
    pub extra: MeshExtra,
    /// The orthogonality entries of the coordinates 0, 1 and 2.
    pub orthogonal: [Vec<Orthogonal>; 3],
}

/// The pairs of the orthogonality, as Python `StructuralFrameBuilder.build`:
/// coordinate 2 against 0 (`w2`); coordinate 1 against 0 (`w1`) and against 2
/// (`w3`) if coordinate 2 has data. Only a coordinate with data and a weight
/// other than 0. Return (reference coordinate, weight) for each coordinate.
pub(crate) fn frame_pairs(has_data: [bool; 3], w: &FrameOrthogonality) -> [Vec<(usize, f64)>; 3];

/// The local sample points of each `step`-th element, in element order, and the
/// weight factor: barycentre and 1.0 for `None` and `Centroid`; the 4 `gauss4`
/// points of each element (grouped by element) and 0.5 for `Gauss4`.
pub(crate) fn element_samples(support: &TetraSupport, step: usize, rule: Option<SampleRule>)
    -> (Vec<f64>, f64);

/// Make the mesh of `grid` and the orthogonality entries. `reference(c)` gives
/// the reference of coordinate `c` (a fault gives `Reference::FaultMember`).
pub(crate) fn mesh_frame(
    grid: &StructuredGrid3D,
    order: Order,
    frame: Option<RigidTransform>,
    has_data: [bool; 3],
    settings: &FrameOrthogonality,
    reference: impl Fn(usize) -> Reference,
) -> Result<MeshFrame, ModelError>;
```

- The mesh is `support::mesh_job(grid, order, frame, weights)` with placeholder
  weights; `mesh_frame` keeps its `support` and `extra`.
- Each entry: `Orthogonal { reference: reference(c), points, weight: w *
  factor, scale }`, with the points of `element_samples`.
- The solve order comes from the references, as for FDI: 0, then 2, then 1.
- The FDI fault uses `frame_pairs` too, so the pairing rule is in one place.

### D5. Mesh fault instructions (FR-001 to FR-005; S3; OP1)

`fault_instructions` (`instructions/fault.rs`):

1. The method: `check_shared` gives `order`. `None` is the FDI path of spec 019
   (no change). `Some(order)` is the mesh path. Other methods give the error of
   D1 step 1 (FR-005, US1 scenario 6).
2. `orthogonal_sample_rule` is accepted for a mesh (FR-003).
3. The geometry and the data rows: no change (spec 019 D3).
4. The support grid: `fault_support(bbox, frame, &sets, &opts, order)`. OP1
   default: for `Some(order)`, `N0` is the element count of `G0` for the
   method (`5 * cells of G0`, the Python `n_elements` of a `TetMesh` or a
   `P2TetMesh`). Step 5 counts the nodes of the method (P1: the grid nodes; P2:
   `TetraSupport::from_grid(grid, Order::P2, None).nodes().len()`, the vertices
   and the edge nodes). Step 6: if `5 * cells != N0`, then `s = cbrt(volume /
   N0)` and the node rule of spec 019. Thus a mesh fault has about 5 times the
   cells of the FDI fault, as Python `set_nelements` gives. The FDI path does
   not change. The fallback of spec 019 (the model box with the buffer) applies
   to a mesh too. New signature:
   `fault_support(bbox, frame, geometry_points, opts, order: Option<Order>)`.
5. The tables: `data_tables_with(.., true)` as for FDI, then
   `mesh_inputs(fault, &table)` per coordinate. A coordinate 1 or 2 with no data
   gets the value row 0 of spec 019 D4 at the same node.
6. `mesh_frame(grid, order, frame, has_data, settings, |c| Reference::FaultMember
   { fault: index, coordinate: c })`.
7. Anisotropy (coordinate 0, FDI rule of spec 019 D3): points are
   `element_samples(support, 1, None)`, weight = the setting, reference
   `Reference::Direction`.
8. Each job: `Job { target: Target::FaultMember { fault: index, coordinate: c },
   name: "<fault>__<c>", grid: StructuredGrid3D::new([0.0; 3], [2; 3], [1.0; 3]),
   frame, mesh: Some(MeshJob { support: frame.support.clone(), extra:
   frame.extra.clone(), weights, fold: None }), orthogonal, .. }`. `weights` is
   `MeshWeights { cgw: regularisation[c], cpw, npw, gpw, tpw, steepness: 0.01,
   quadrature_points: None }` (OP4). `inputs.settings` = `solve_settings(..,
   order, support.nodes().len())`; `ridge_factor = Some(1e-8)`.
9. A recipe cannot give a method for each coordinate: `interpolatortype` is one
   value. A list fails at the recipe load. T013 checks that this error names
   the fault (see "Not verified").

### D6. Build of a mesh fault member (FR-006, FR-001; S4; OP3)

`model/build.rs`:

- `check_jobs`: a mesh job can build a `Target::Feature` or a
  `Target::FaultMember`. The 3 jobs of a fault are all grid jobs or all mesh
  jobs, and mesh members share one support (`Arc::ptr_eq`). Else `Invalid` "the 3
  coordinates of fault {index} need one support".
- `build_mesh_job` gets 2 new parameters: `own: Option<&[Option<SupportField>; 3]>`
  (the members of the fault that is in progress) and `cache: &mut GradientCache`.
  For each entry of `job.orthogonal` it calls `orthogonal_rows_cached` with the
  own member as the grid path does, and makes one `Observation::Tangent {
  points, vectors, weights }` from the 7-value rows. The weights are the row
  weights (no `tpw`). The count of left-out points goes to
  `BuildReport::excluded` as `("orthogonal", n)`.
- `solve_mesh` gets `extra: Vec<Observation>` and adds them after the data
  observations.
- A `Target::FaultMember` result is `SupportField::Tetra(TetraField { support,
  search, values })`. New private helper, used by the grid path and the mesh
  path:

```rust
/// Put one solved member in `frames`. When the 3 members exist, install the
/// fault in `work.chain` with its shell.
fn install_member(
    work: &mut ModelSnapshot,
    frames: &mut HashMap<usize, [Option<SupportField>; 3]>,
    faults: &[FaultShell],
    fault: usize,
    coordinate: usize,
    field: SupportField,
) -> Result<(), NativeBuildError>;
```

- A mesh fault member has no warm start (spec 019: a new solve of a fault uses
  no warm start).

### D7. Update, mixed models and edits (FR-007 to FR-009, FR-013, FR-016; S4, S5)

No new code is expected. The parts are generic after D2 and D6:

- `Model::build_native` builds a mesh fault with `fault_instructions` and
  `solve`, as an FDI fault.
- `refresh_faults`, `link_faults` and `apply_extents` do not read the frame
  type. The restore order of a foliation with faults of 2 methods is the order of
  spec 020 (FR-016).
- The support of a faulted foliation grows through `FaultChain::restore`, which
  reads the frames through `FieldEval`.
- An edit of `interpolatortype` of a fault is `Edit::Setting`, so its effect is
  `NewSolve` of the fault and the users (FR-009). The edits of spec 019 D10 keep
  their effects.
- A failed mesh fault solve gives `NoConvergence` or `Build` with the job name
  `<fault>__<c>`, and the update undoes all pending edits (spec 017).
- If a test of S5 fails because of code other than D2 and D6, the task stops and
  reports.

### D8. Save and load (FR-012; S6)

- `api.rs`, `solved_fields`: no change after D2 (the writer of spec 017 writes
  `Tetra` fields for P1 and P2).
- `load.rs`, `model_from_fields`: read each member `<fault>__<k>` with
  `support_field` (the function of foliations), not `grid_field`. A missing
  `__2` is a zero field on the support of `__0` (`Grid` or `Tetra`). The 3
  members must have the same support kind, else the fault is not loaded and
  stays stale. The load does not solve. Each loaded member has its own
  `Arc<TetraSupport>` (3 copies of one mesh); this is correct, and a shared
  mesh after a load is not in this spec.

### D9. Measurements (FR-015, SC-014; S7)

- New example `packages/loop_model_core/examples/fault_frame_times.rs`:
  arguments `<recipe> <method>`; it loads the recipe (version 2 converted to
  version 3 as the tests do), sets `interpolatortype` of each fault to the
  method, updates, and prints JSON `{"case", "method", "seconds": {"<fault>__<c>":
  s}}` from `UpdateReport::build_seconds`.
- New script `scripts/mesh_fault_times.py`: for the 4 cases and FDI, PLI and P2,
  it runs the example (release build) and the Python build of the same recipe.
  Python time: `fault.builder.builders[c].update()` (wall time) for each
  coordinate. 3 runs, the median. It writes a Markdown table.
- `specs/021-native-mesh-fault-frames/measurements.md`: the table, the machine,
  the commit, the cases that Python cannot build (SC-001).

## Components and files

Rust paths without a prefix are under `packages/loop_model_core/`.

| File | Change | Stage |
|---|---|---|
| `src/instructions/settings.rs` (new) | D1 | S1 |
| `src/instructions/mod.rs` | D1 (`make_job`), module lines, test literals (D2) | S1, S2, S3 |
| `src/instructions/fault.rs` | D1, D5 | S1, S3 |
| `src/instructions/rows.rs` | `DataWeights` derives (D1) | S1 |
| `src/instructions/frame.rs` (new) | D4 | S3 |
| `src/instructions/support.rs` | `fault_support` with the order (D5, OP1) | S3 |
| `src/fault/mod.rs`, `src/fault/restore.rs`, `src/mesh/field.rs` | D2 | S2 |
| `src/model/build.rs` | D2, D6 | S2, S4 |
| `src/model/constraints.rs` | D6 (read only, if a helper is needed) | S4 |
| `src/model/fold.rs`, `src/extents.rs` | D2 (test literals) | S2 |
| `src/api.rs` | D2, D3 | S2 |
| `src/load.rs` | D2, D8 | S2, S6 |
| `packages/loop_model_core_py/src/lib.rs` | D2 | S2 |
| `tests/{fault_gradient, fault_grid_field, fault_restore, fold_build, grid_field_frame, model_build, model_eval, unit_lookup}.rs` | D2 literals | S2 |
| `tests/instructions_settings.rs` (new) | SC-010 | S1, S3 |
| `tests/instructions_mesh_fault.rs` (new) | SC-001, SC-012, SC-017, US1 errors | S3 |
| `tests/instructions_fault.rs` | spec 019 US1 scenario 5 becomes P2Fold (FR-005) | S3 |
| `tests/update_mesh_fault.rs` (new) | D3 tests, SC-002 to SC-009, SC-013 to SC-016 | S2 to S6 |
| `tests/data/mesh_faults/` (new) | references | S3 |
| `tests/native/make_mesh_fault_fixtures.py` (new), `tests/native/test_mesh_fault_fixtures.py` (new) | references | S3 |
| `examples/fault_frame_times.rs` (new), `scripts/mesh_fault_times.py` (new) | D9 | S7 |
| `specs/021-native-mesh-fault-frames/{baseline.md, measurements.md, verification.md}` | records | first, S7, last |
| `ROADMAP.md` | step 4 line | last |

## Test strategy

**References from Python** (SC-001 to SC-004, SC-012). New script
`tests/native/make_mesh_fault_fixtures.py`. It imports the helpers of
`make_instruction_fixtures.py` (same folder). For each case of
`MESH_CASES = ["an_fault_throw", "an_fault_tip", "ex_fault_1_fault_only",
"ex_basic_7_fault_parameters_a"]` and each method of `("PLI", "P2")`:

1. Copy the version 2 recipe and set `interpolatortype` of each fault to the
   method. Build the model with the Python path (no native build). Before the
   build, wrap `add_gradient_orthogonal_constraints` of the P1 and P2
   interpolator classes, so that each call records `name`, `points`, `vectors`
   and `w`.
2. Instruction file `<case>__<fault>__<method>.json` in
   `packages/loop_model_core/tests/data/mesh_faults/`: `geometry` (as spec
   019), `support` (`origin`, `step`, `cells`, `n_nodes`, `n_elements`, and the
   nodes `0`, `n/2` and `n-1`), for each coordinate the data tables (local
   frame, from the interpolator getters) and the `orthogonal` entries
   (`reference` coordinate, `points`, `weight`), and `order`.
3. Solved file `<case>__<method>.npz`: for each fault, `frame::<fault>::<c>`
   at the cell centres of a (20, 20, 10) grid in the world box of the Python
   support, x slowest, with the points `points::<fault>`; `displacement::<fault>`
   and, for the 3 cases with a foliation, `ids` at the cell centres of a
   (20, 20, 10) grid in the model box (`model_points`).
4. If Python cannot build a case, write `<case>__<method>.failed.json` with the
   error text. The test uses a stated expected result and the measurements list
   the case.

Plus `an_fault_throw` with `orthogonal_sample_rule: gauss4` for PLI and P2
(instruction files only, SC-012). The script writes nothing for a file that
exists, unless `--force`. `test_mesh_fault_fixtures.py` checks the keys and the
sizes of each file, and that a new run of one case gives the same numbers (1e-12).

**Equality** (SC-001): support numbers and the 3 nodes within `1e-12 * side`;
data tables and orthogonal points and weights within `1e-12 * max(1, |x|)`; the
same references and order. The differences of spec 019 FR-002 apply.

**Solved values** (SC-002, SC-003, SC-004): engine from the recipe with the
method; `evaluate_fault_frame` at `points::<fault>` against
`frame::<fault>::<c>` within `1e-3 * (max - min)` of the finite references;
`evaluate_ids` against `ids` away from boundaries, cuts and faults (spec 019
filter); `evaluate_fault_displacement` within `1e-3 * |displacement|` away from
the fault surface. A failure: keep the tolerance, measure, report, ask the
maintainer (spec Risks).

**Stated cases** in `tests/update_mesh_fault.rs`, with names that start with
the stage (`s4_`, `s5_`, `s6_`):

- SC-005: 9 tests (or one test with 9 parts that names the pair): flat layers,
  1 vertical fault, fault method x foliation method.
- SC-006: a foliation with 1 FDI and 1 PLI fault in both list orders.
- SC-007: a cut mesh fault, anisotropy, geometry update, faulted base, cubic
  profile, 2 independent mesh faults, a linked mesh fault that stays blocked.
- SC-008 and US3: edits of data, method (FDI to PLI and back), displacement,
  profile, steps; `built` and `reports.len()`.
- SC-013: `an_fault_throw` with PLI from the recipe to values, no Python.
- SC-014: `build_seconds` has `<fault>__0..2` for FDI, PLI and P2.
- SC-015: `solver_kwargs.maxiter: 1` on a P2 fault: error names `<fault>__<c>`;
  the definition, the values and the displacement do not change.
- SC-016: points on a face and on an edge of a fault mesh: each value is the
  value of one of the tetrahedra that share the point; equal with 1 and 4
  threads.
- SC-009: save and load with a factory that panics; 0 solves; equal ids;
  values and displacement within `1e-8 * side`.
- Edge cases: a point outside the mesh (no displacement); coordinate 2 with no
  data (zero field); the raw data fallback (warning).

**Settings** (SC-010) in `tests/instructions_settings.rs`: one table of
settings. Each row is given to a fault and to a foliation of FDI, PLI and P2 in
the same recipe. The test compares the error `reason` text, or the job
`inputs.settings` (`max_iter`, `tol`, `rtol`, `atol`).

**Commands**: in `packages/loop_model_core`: `cargo test --release` (also
`--features parallel`), `cargo clippy --all-targets -- -D warnings`,
`cargo fmt --check`; `cargo check --all-targets` in
`packages/loop_model_core_py`; from the root:
`python3 packages/loop_common_core/tools/check_layers.py`, `pytest`,
`ruff check LoopStructural packages`.

## Requirement coverage

| Requirement | Design | Test |
|---|---|---|
| FR-001 | D4, D5 | SC-001 fixtures |
| FR-002 | D5 (OP1) | SC-001 support numbers |
| FR-003 | D4, D5 | SC-001, SC-012, FDI refusal |
| FR-004 | D5 | SC-001 |
| FR-005 | D1, D5 | P2Fold error; spec 019 test changed |
| FR-006 | D2, D6 | SC-002, SC-016 |
| FR-007 | D7 | SC-005 |
| FR-008 | D7 | SC-007 |
| FR-009 | D7 | SC-008 |
| FR-010 | D1 | SC-010 |
| FR-011 | D1 table | SC-010, SC-011 |
| FR-012 | D8 | SC-009 |
| FR-013 | D2, D7 | SC-004 |
| FR-014 | all | Rust tests run with no Python; SC-013 |
| FR-015 | D3, D9 | SC-014, measurements |
| FR-016 | D7 | SC-006 |
| FR-017 | D4 | SC-017 |
| SC-001 | D4, D5 | `instructions_mesh_fault.rs` |
| SC-002 | D6 | frame values |
| SC-003 | D7 | unit ids |
| SC-004 | D7 | displacement |
| SC-005 | D7 | 9 pairs |
| SC-006 | D7 | order |
| SC-007 | D7 | 7 cases |
| SC-008 | D7 | edits |
| SC-009 | D8 | save, load |
| SC-010 | D1 | settings table |
| SC-011 | D1 | golden runs in T025 |
| SC-012 | D4 | `gauss4` and FDI refusal |
| SC-013 | D6 | `an_fault_throw` PLI |
| SC-014 | D3, D9 | report and measurements |
| SC-015 | D7 | failed solve |
| SC-016 | D2 | face and edge |
| SC-017 | D4 | 2 faults, one box |

Gaps and limits:

- OP4: `cgw` is not a fault key. The spec edge case "cgw on an FDI fault gives
  the error of a foliation" is met only as "an error that names `cgw`" (the
  recipe load).
- No Python reference for a gradient of a mesh frame. No criterion compares a
  gradient.
- SC-017 uses 2 faults with `force_mesh_geometry: true`, so that the box is the
  same. A real fault box always depends on the geometry.
- The time of the restore through a mesh frame is not a gate. Each coordinate
  locates the point again in the mesh (3 searches for each frame read). The
  measurements show the cost.

Not verified, the build must check early:

- OP1: the mesh count of the Python fault support (T008 records it, T016 uses
  it).
- The element order of `TetraSupport::from_grid` is the order of the Python
  `TetMesh` and `P2TetMesh`. If not, the `step`-th samples differ. T008 compares
  the barycentres of the first 10 elements.
- The P1 `element_size` of Python is the volume that the Rust tangent rows use.
- The Python wrap of `add_gradient_orthogonal_constraints` gets the points
  before the `inside` filter, as `Orthogonal::points`.
- The recipe load error for a list in `interpolatortype` names the fault. If
  not, T013 stops and reports (a recipe reader change needs the maintainer).
- Python builds all 8 cases. A P2 case that fails gets a stated result.

## Cascade

- Spec 019: FR-003, US1 scenario 5 and Out of scope: a PLI or P2 fault frame
  builds. T014 changes the test
  `rules_fault_method_pli_and_p2_give_an_error_with_the_fault_and_the_method`.
- ROADMAP step 4: remove "PLI and P2 fault frames (spec 021)" from "Not
  built" (T024).

## Handover

For spec 022 (faulted fault), 023, 024 and 025 (fold frames on a mesh):

- **Settings check.** `instructions::settings::{SharedSettings,
  CheckedSettings, check_shared, solve_settings}`. Each new feature kind calls
  `check_shared` and then checks only its own settings. Do not copy a check.
- **Mesh frame instructions.** `instructions::frame::{FrameOrthogonality,
  MeshFrame, mesh_frame, frame_pairs, element_samples}`. A fold frame gives
  `Reference::Feature` in `reference(c)` and its own box.
- **Mesh fault instructions.** `fault_instructions` gives 3 mesh jobs on one
  `Arc<TetraSupport>` for PLI and P2. `fault_support(.., order)` gives the box
  of the fault for each method.
- **Frame fields.** `Fault::frame: [SupportField; 3]`. Read a frame only
  through `FieldEval` or `FaultChain::frame_value*`. A faulted fault (spec 022)
  restores through a mesh frame with no extra code.
- **Build.** A mesh job can build a fault member. `install_member` installs a
  fault when its 3 members exist. Orthogonality on a mesh is a set of
  `Observation::Tangent` rows at the instruction points (OP3), not the support
  constraint.
- **Report and query.** `UpdateReport::build_seconds`,
  `Model::evaluate_fault_frame(fault, coordinate, points)`.
- **References.** `tests/native/make_mesh_fault_fixtures.py` makes Python
  references of mesh faults with the Python solve.
