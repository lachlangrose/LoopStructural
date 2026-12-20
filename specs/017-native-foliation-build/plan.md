# Implementation plan: Build foliations from the recipe model in Rust

**Feature**: `017-native-foliation-build` | **Date**: 2026-12-08 | **Spec**: [spec.md](spec.md)

## Start condition

Build after spec 016 is on the build branch. That branch starts from
`origin/feat/015-native-pli-p2-methods`; the plan of 016, "Start condition",
says how the spec documents get there. All `file:line` references are to that
branch. This plan uses the "Handover" of the 016 plan.

## Open points

| Id | Question | Recommended default | Blocks |
|---|---|---|---|
| OP1 | Is the base feature of an unconformity a blocked foliation? It has no `cut_by`, but 016 records its restriction as a cut and Python gives it a region (`_model_relationships.py`, `add_explicit_unconformity`). Its solve does not change; its values are limited. | Yes, blocked. | The blocked rule (D5). |
| OP2 | FR-003 says the engine MUST NOT drop data. Python (and so SC-001) excludes rows with a position or vector that is not finite, a zero vector, or a weight of 0 (`_validation.py:26-60`, `_native.py:392-404`). | Do as Python, and report the count of excluded rows for each feature in `UpdateReport`. Maintainer confirms that this is not "drop". | The data rows (D3). |
| OP3 | Python limits inequality pair rows to 100 000 with a random sample (`_native.py:464-533`, `numpy.random.default_rng(0)`). Rust cannot make the same sample, and a sample drops data. | Above the limit, give an error that names the data kind. | The inequality rows (D3). |
| OP4 | A model can have an unsupported event but no blocked foliation (for example a fault that acts on nothing). The Rust engine has no field for it, and the Python load needs a field for each interpolated feature (`_recipe_io.py:273-361`). FR-010 does not forbid this save. | Refuse the save of solved fields and name the events. | `save_with_fields` (D7). |

## Answers

2026-12-08, maintainer: the recommended default of each open point is accepted.

- OP1: accepted. The spec definition of a blocked foliation says this.
- OP2: accepted. This is not a drop of data (FR-003).
- OP3: accepted (FR-003).
- OP4: accepted (FR-010).

2026-12-08, maintainer, during the build: take the recommended answer for each
later question.

- T001: `pytest` and the golden runs were not repeated. The code equals the code
  that spec 016 T026 tested; `baseline.md` takes those names.
- T019: the P2 `support_json` is UTF-32 text inside `__metadata__`, so a real
  mesh does not fit 1 MiB. A metadata entry that is a text array has a limit of
  128 MiB (`METADATA_TEXT_CAP`); other entries keep 1 MiB.
- T010: the 100 000 pair row limit is a total over all id pairs (the text of
  FR-003). Python applies it to each id pair, so with 3 or more ids Rust refuses
  some data that Python builds. A maintainer can change this in `select_pairs`.
- T020: limits for a fields file that is not trusted, in `load.rs`: a linear
  mesh has at most 2^22 nodes; a P2 mesh whose elements touch more than 256
  cells each on average is rejected; the bucket search has at most 64 entries
  for each element. A mesh with very stretched cells can be rejected.
- Review of wave 9: the P2 cell limit of `load.rs` did not bound the real
  lookup table. The fix is in `loop_common_core/src/mesh/lookup.rs`, a file that
  the plan does not list: the lookup makes its cells larger until the table has
  a bounded number of entries for each element. The `load.rs` limit is removed.
  A mesh below the limit does not change.
- T014: with no job source, a successful update also removes external features
  from `stale` (as the job source path does).
- T016: a solve that does not converge is an error only when the engine makes
  the jobs. The job source path does not change.
- T016 also added tests to `tests/engine_update.rs`. A dependency of an external
  feature on a feature that an undo removes is dropped.
  `add_external_feature` refuses a name that a pending edit removed.
- T021 and the end review, P2 convergence: with the default `nelements` and no
  `max_iter` a P2 solve stops at 5000 iterations, so a default P2 foliation did
  not build. This replaces D2 for P2 only: when `solver_kwargs.maxiter` is not
  set, a P2 job has `max_iter` = `10 * n_nodes`. PLI keeps no `max_iter`
  (its reference job from Python has none). The default P2 case builds
  (132022 nodes, 56153 iterations) but takes about 18 minutes on a busy
  machine. OPEN for the maintainer: a smaller default `nelements` for P2 or a
  better preconditioner. A P2 job that cannot converge now runs up to
  `10 * n_nodes` iterations (hours at the default size) before the error.
- T025: `test_fault_model_recipe_round_trip[f2_u2]` is not in `baseline.md`. It
  is accepted as unstable: 2 failures in 20 runs here and on the start commit.
- T021, points on element faces: the bucket search of `src/mesh/search.rs` (a
  file that the plan does not list) takes an element within 1e-10 only when no
  element passes the strict test, so a loaded field has values on shared faces.
- T022, manual check (not a test): Python loads a P2 model that Rust saved and
  the values agree. The Rust P2 support has more degrees of freedom than the
  Python one (1377 against 772 for `an_flat_layers`, `nelements` 50). Closed by
  the end review: Rust applies the domain growth of D4 to the P2 mesh; Python
  changes only `origin` and `maximum` of its P2 mesh and does not make the mesh
  again. The Rust support is as for PLI. No change.

## Summary

`loop-model-core` makes the `Job` of each foliation from the `Definition` of
016, as the Python native build does. `Engine::update` uses these jobs, makes
the stratigraphic groups, builds only what needs a solve, and undoes pending
edits on failure. Solved fields of FDI, PLI and P2 are written and read in the
present `.fields.npz` format.

## Technical context

- Rust 2021, crate `packages/loop_model_core`, feature `recipe`. No Python at
  build time or run time.
- Existing: `Job`, `Inputs`, `Data`, `MeshJob`, `Model::build_features`
  (`src/model/build.rs`); `Search`, `TetraField` (`src/mesh/`);
  `TetraSupport::from_grid` and `faces()` (`loop_common_core/src/mesh/`);
  `load_solved_fields` (`src/fields_file.rs`, grid fields only, no writer).
- The application gives the `MethodFactory`, as today. It is the method
  registry, not a part of the instructions (FR-001).
- `loop-model-core` gets no dependency on the solver crate and no row assembly
  (`tools/check_layers.py` rules 3 and 4). It makes data rows and weights only.
- No new dependency. `zip` and `npyz` are present.
- Targets do not change.

## Constitution check

| Rule | Status |
|---|---|
| Test: `pytest` | Met. Fixture and Python-load tests are in `tests/native/`. |
| Format: `black .` | Met for the new Python files. |
| Lint: `ruff check LoopStructural packages` | Met. No production Python changes. |
| Merge gate | Met: `pytest` and `ruff` before merge. |
| Numpy docstrings, type hints, py39 | Met in the new Python scripts. |
| `ROADMAP.md` is the source of truth | Update it when the stage completes. |
| Independent, reversible stages | Met: S1 to S4 below. |
| `GeologicalModel` API boundary | Met: no change. |
| QGIS plugin separate | Not affected. |
| Specs under `specs/NNN-name/` | Met. |
| release-please per path | Not affected. |
| Amendments by pull request | No amendment. |

## Design decisions

### D1. Stage order

| Stage | Content | Needs |
|---|---|---|
| S1 | FDI instructions (D2 to D4) | 016, OP2, OP3 |
| S2 | Groups, update, partial update, undo, evaluation (D5, D6) | S1, OP1 |
| S3 | PLI and P2 instructions (D4) | S1 |
| S4 | Solved fields write and read (D7) | S2, S3, OP4 |

### D2. Methods and settings (FR-002, FR-006)

Method names: `FDI`, `PLI`, `P1` (Python makes the same interpolator as `PLI`,
`loop_interpolation/__init__.py:107-116`) and `P2`. `P2Fold`, `DFI`, `FDI_CN`
and `P1_CN` give an error.

| Recipe setting | FDI | PLI, P2 | Default |
|---|---|---|---|
| `interpolatortype` | yes | yes | `FDI` |
| `nelements` | yes | yes | 10000 (`LoopStructural/__init__.py:83`) |
| `buffer` | yes | yes | 0.2 |
| `tol` | yes | yes | `1e-10 * max(maximum - origin)` |
| `regularisation` | yes | yes | 1.0 (builder default) |
| `cpw`, `npw` | yes | yes | 1.0, 1.0 |
| `gpw`, `tpw` | yes | yes | 1.0 |
| `ipw` | yes | error | 1.0 |
| `cgw` | error | yes | from `regularisation`; an explicit value wins |
| `solver` | `cg` or `native` | same | `cg` |
| `solver_kwargs.maxiter` | yes | yes | FDI and P2: `10 * n_nodes`; PLI: not set |
| `solver_kwargs.rtol`, `.atol` | error | error | |
| `position_tolerance` (setting) | error | error | |

An "error" is `ModelError::Instructions { feature: String, reason: String }`
with the setting name. Python ignores `rtol` and `atol`; FR-006 does not permit
this. A `position_tolerance` of the model section that is not null is also an
error. Defaults of `cgw` follow `mesh_inputs` (`_native.py:257-340`): the
isotropic `regularisation` sets `cgw`, then an explicit `cgw` replaces it.
Ridge factor 1e-8 (`_discrete_interpolator.py:121-122`).

### D3. Data rows (`src/instructions/rows.rs`, FR-003)

From `PreparedData` (016), port these steps in this order and keep the row
order:

1. Families (`_geological_feature_builder.py:202-360`): value `(X,Y,Z,val,w)`,
   gradient `(...,gx,gy,gz,w)`, normal `(...,nx,ny,nz,w)`, tangent
   `(...,tx,ty,tz,w)`, interface `(X,Y,Z,interface,w)`, inequality
   `(X,Y,Z,l,u)`, pairs `(X,Y,Z,pair_id)`.
2. On a first build Python makes **all gradient rows normal rows** (the flag
   `constrained` reads interpolator data that is empty). Always do this, so that
   an update and a full build give equal instructions (story 2, scenario 2).
3. Checks and exclusions of `constraints.py` and `_validation.py` (OP2): a NaN
   weight is 1.0; a row that is not finite is excluded; follow the same rule as
   Python for a zero vector.
4. Change points and vectors to the local frame: `R (p - local_origin)` and
   `R v` (`RigidTransform`).
5. Row selections and weights as `_native.py:384-462` and `:464-533`: value
   `cpw * w`; gradient `gpw * w`; normal `(npw / 3) * w`; tangent `tpw * w`;
   weight 0 and zero norm not selected; interface and inequality as the Python
   functions; regularisation `dxy, dxz, dyz` divided by 4 (`:553-590`), border
   1.0.
6. Mesh methods: an interface or inequality row gives an `Instructions` error
   that names the data kind.
7. No row in any family, or (FDI) no row inside the grid, gives an
   `Instructions` error "no data".

Reserve memory with `try_reserve_exact`; a failure gives
`CoreError::OutOfMemory`.

### D4. Support and job (`src/instructions/support.rs`, `mod.rs`)

```rust
pub(crate) fn support_geometry(bbox: &BoundingBoxEntry, buffer: f64, nelements: f64)
    -> Result<StructuredGrid3D, ModelError>;

impl Engine {
    pub fn instructions(&self, feature: &str) -> Result<Job, ModelError>; // no solve (FR-004)
}
```

Geometry, as `_support_factory.py:38-80`, `_bounding_box.py:409-433,551-582`
and `_geological_feature_builder.py:580-606`:

1. Grow the box by `buffer * largest side` on each side.
2. `step = (volume / nelements)^(1/3)`, `cells = ceil(side / step)`.
3. Take the local enclosure (8 corners changed to the local frame). Scale the
   cell counts: `cells = max(ceil(cells * local_side / side - 1e-9), 1)`;
   `step = local_side / cells`.
4. Domain growth: local corners of the model box grown by 0.3; new origin and
   maximum are the componentwise minimum and maximum with the support. Apply
   the origin, then the maximum, with the cell rules of
   `_structured_grid_3d.py:110-177`. The grid then has `cells + 1` nodes.

Job fields: `target` is the model slot of the feature; `name`; `order`,
`vector_order`, `orthogonal`, `equality` empty; `frame` from
`RigidTransform::from_optional`; `warm_start: false`; `data_restored: false`;
`feature: Some(FeatureShell { order: [], regions: [] })`.

- FDI: `grid` is the support; `mesh: None`; `inputs` as D3; `settings`:
  `max_iter`, `tol`.
- PLI and P2: `grid` is the placeholder of Python (`origin 0`, `nsteps 2`,
  `step 1`, `_native_build.py:441-447`). `mesh: Some(MeshJob)`:
  - `support`: `TetraSupport::from_grid(&grid, Order::P1 or P2, frame)`. Same
    5-tetrahedron split and masks as `_3d_structured_tetra.py:33-39`.
  - `extra.search`: `Search::Cells { origin, nsteps_cells, step_vector }`. P2
    has the same corner elements in the same order, so no new search kind and no
    table from Python is necessary. A test confirms it.
  - `extra.faces`: from `support.faces()`. For P2 add `quadrature`: 3 points on
    each face at barycentric `(1/6,1/6)`, `(2/3,1/6)`, `(1/6,2/3)`, weight 1/6
    each (`_3d_p2_tetra.py`, `get_quadrature_points`). A new private function;
    `MeshJob::check` needs it when `cgw > 0`.
  - `weights`: `cgw, cpw, npw, gpw, tpw`, `steepness` 0.01, `quadrature_points`
    None.

Python makes no job for plain P2 (`_native_build.py:528-532`). The P2 test
states the expected job (SC-001, last sentence).

### D5. Blocked foliations, groups and evaluation

- Unsupported events: each event of 016 that is not of kind `Foliation`.
- Blocked: a `Foliation` with a fault, a cut, a region, a frame block or a fold
  block (OP1: also an unconformity base), or with a relationship to a blocked
  foliation.
- Groups (`src/groups.rs`, `pub(crate) fn column_groups(recipe, indices) ->
  Result<Vec<Group>, ModelError>`): the groups of the 016 column rule, in
  reverse order (`_native_model.py:824-839`). A group takes the feature
  `group_mapping["Group_<i>"]`, else the feature named `Group_<i>`. A missing
  feature gives `feature: None` and no units, so its points have id -1. Unit
  `min` is `min_value` or 0, `max` is `max_value` or infinity. A unit with no
  `id` gives an error.
- Engine:

```rust
pub fn evaluate_gradients(&self, feature: &str, points: &[[f64; 3]])
    -> Result<Vec<[f64; 3]>, ModelError>;
```

  It calls `Model::feature_gradients` with the largest box side as `scale`
  (used only with faults). Values use `evaluate_feature`.
- `evaluate_ids` fails with `ModelError::UnsupportedEvents { events:
  Vec<String> }` when the definition has unsupported events and no `JobSource`
  is set. An engine with a `JobSource` keeps the present behaviour.

### D6. Update, partial update and undo (`src/api.rs`, FR-007 to FR-009)

- `Engine` adds `committed: Definition` (the definition of the last successful
  update; at load, the loaded one) and `edited: BTreeSet<String>` (features that
  pending edits added to `stale`). "Pending edits" means
  `definition != committed`.
- Without a `JobSource`, `update` makes the jobs with `instructions`. With a
  `JobSource` it uses that, as today. `ModelError::NoJobSource` is removed.
- Build set (no `JobSource`): each foliation that is not blocked and is in
  `stale` or has no slot in the snapshot. So a foliation whose last cut is
  removed is built, although its effect was `ExtentOnly`. At load, `stale` has
  each foliation with no solved field. `edit` adds only `NewSolve` features of
  the 016 impact report (this replaces the 016 rule that adds all affected
  features). With a `JobSource`, keep the 016 rule and the present build set.
- `update` also: sets each blocked or removed slot to `None`, sets
  `Model::bounds`, and makes `Model::groups` again. With only column edits it
  makes no job and prepares no data.
- A build report with `converged: false` is a failure:
  `ModelError::NoConvergence { feature }`. `build_features` itself only warns.
- On any error of `update`: if edits are pending, `definition =
  committed.clone()`, remove `edited` from `stale`, and compute `order` and
  `needs` again. The snapshot does not change. A mark from `mark_changed` stays.
- On success: `committed = definition.clone()`, clear `edited`.
- `UpdateReport` adds `not_built_events: Vec<String>`, `blocked: Vec<String>`
  and (OP2) `excluded_rows: Vec<(String, usize)>`. `built` names each solved
  feature (FR-008).

Changes for callers: `tests/engine_update.rs` has two cases that expect
`NoJobSource` (near lines 248 and 323). Change them to expect an engine-made
build or its `Instructions` error. Other tests set a `JobSource` and keep their
behaviour, except that a failed update now also undoes pending edits (they make
none).

### D7. Solved fields (`src/fields_file.rs`, `src/load.rs`, FR-010)

```rust
pub fn write_solved_fields(path: &Path, digest: &str, fields: &[SolvedField])
    -> Result<(), ModelError>;
impl Engine { pub fn save_with_fields(&self, path: &Path) -> Result<(), ModelError>; }

pub enum FieldSupport {
    Grid(FieldGrid),               // "StructuredGrid"
    Tet(FieldGrid),                // "TetMesh"
    P2 { support_json: String },   // "P2UnstructuredTetMesh"
}
pub struct SolvedField { pub name: String, pub support: FieldSupport, pub values: Vec<f64> }
```

`SolvedField.grid` is replaced by `support`. The build checks the users of
`SolvedField` (`load.rs`, `tests/fields_file.rs`).

- File as `_recipe_io.py:194-259`: zip (deflate); `__metadata__.npy` is a 0-d
  UTF-32 string with `schema "LoopStructural.SolvedFields"`, `version 1`,
  `recipe_sha256`, `fields`, `folds {}`; `<name>.npy` is float64.
- `Grid` and `Tet` info: `support_type`, `origin`, `step_vector`, `nsteps`
  (node counts), `rotation_xy`, `dof`. For PLI these come from `Search::Cells`.
- P2 info: `support_type`, `support_json`, `dof`. `support_json` has the keys
  of `to_dict` (`_3d_p2_tetra.py`): `type`, `nodes`, `elements`, `neighbours`,
  `origin`, `step_vector`, `nsteps_cells`. The reader makes the support from
  the explicit arrays, so the node numbering of Python and of Rust can differ.
- The writer makes the `__metadata__` bytes itself (a short npy header and
  UTF-32LE), and uses `npyz` for the numbers.
- `save_with_fields` refuses with `ModelError::PendingEdits` when edits are
  pending or a foliation that is not blocked is stale ("update first"); with
  `ModelError::Blocked { features }` when a foliation is blocked; and (OP4) with
  `UnsupportedEvents`. All checks run before any file changes. Then it uses the
  016 save, then writes the fields file to a temporary file and renames it. The
  digest is of the recipe text that was written. If the fields write fails, the
  definition stays saved with no fields file.
- Load (`model_from_fields`): accept `Tet` and `P2`, and make the groups with
  `column_groups`. A loaded field is not stale. A foliation with no field is
  stale.

## Corrections found by spec-tasks

These need no maintainer decision. They have priority over D4 to D6.

- D4: `instructions` of a blocked foliation gives `ModelError::Blocked`, of an
  event that is not a foliation `UnsupportedEvents`, and of an unknown name
  `UnknownFeature`. An incomplete job would ignore a relationship (FR-006).
- D4: a feature with a slot keeps it. A new feature gets the next free index.
- D6: with a `JobSource`, `update` does not set blocked slots to `None` and
  does not make groups. `tests/engine_update.rs` expects a slot for a cut
  feature.
- D6: `update` removes only the built features from `stale`.
- D6: the undo also restores `indices` and `revisions` of the last successful
  update. The 016 edit removes them for a removed feature, so a restore of the
  definition alone would change the model (FR-009).
- The example-recipe test of `tests/engine_update.rs` (near line 323) has only
  a fault: it expects `Ok` with nothing built, not an error.
- The 016 function `column_group_units` (016 task T019) is the one group rule.
- D3 step 3 (from T003): a weight that is not finite (NaN or infinity) is 1.0. A value, gradient, normal, tangent or interface row that is not finite is excluded. A row is in the inequality family only if `l` and `u` are not NaN, and in the pair family only if `pair_id` is not NaN; a row that is not a member is not an excluded row. A member row with a position that is not finite, or an infinite `l`, `u` or `pair_id`, or `l >= u`, gives an `Instructions` error. A vector with norm below 1e-14 (world frame) is excluded.

Not verified, in addition to the list below: `build_features` accepts a new
slot index, and the node values and geometry of a mesh feature are readable
without a change in `src/mesh/` or `src/model/` (task T005).

From the probes of T005:

- `update` accepts new slot indices only if they are contiguous from `model().features.len()`: in one update give new features consecutive indices from that length, give no index to a blocked or unbuilt feature, and do not reuse the slot of a removed feature.
- For a P2 field, make the support from `nodes` and `elements` with neighbours `None` (the Python neighbour order differs and is rejected), and always search with `Search::Buckets` made in `load.rs` (the grid keys are optional; see `python_buckets` in `tests/solved_fields.rs`). A `-1` neighbour is `NO_NEIGHBOUR`.
- A P2 field that has `Search::Buckets` is written with no `origin`, `step_vector` or `nsteps_cells` (the bucket grid is not the mesh grid); with `Search::Cells` write them. The grid keys are optional for the reader.

## Components and files

All Rust paths are under `packages/loop_model_core/`.

| File | Change |
|---|---|
| `src/instructions/{mod,rows,support}.rs` (new) | D2 to D4 |
| `src/groups.rs` (new) | D5 |
| `src/api.rs` | D4 to D7 |
| `src/fields_file.rs`, `src/load.rs` | D7 |
| `src/error.rs` | `Instructions`, `UnsupportedEvents`, `NoConvergence`, `PendingEdits`, `Blocked`; remove `NoJobSource` |
| `src/lib.rs` | modules and re-exports |
| `tests/{instructions,update_foliation,solved_fields}.rs` (new) | tests |
| `tests/engine_update.rs`, `tests/fields_file.rs` | changed expectations |
| `tests/data/instructions/*.json` (new) | reference jobs |
| `examples/build_recipe.rs` (new) | load, update, save with fields (for the Python test) |
| `Cargo.toml` | the example |
| `tests/native/make_instruction_fixtures.py`, `test_instruction_fixtures.py` (new) | reference jobs and Python load |
| `.github/workflows/native.yml` | run the new pytest file with the toolchain |
| `ROADMAP.md` | stage status |

## Test strategy

- **Reference from Python** (SC-001): `make_instruction_fixtures.py` loads each
  of the 6 cases with `model_from_recipe` and calls
  `_native_build.make_job(feature, None, index)`. It writes the job as JSON.
  The files are in the repository; Rust tests only read them; the pytest file
  makes them again and compares. The method is `fdi` or `pli` and the support
  type from the mesh part. Compare method, settings, support type, origin,
  step, cells, rotation, each data table, each selection and weight, in order,
  within `1e-12 * max(1, |x|)`. The slot index and the evaluation shell are not
  compared.
- P2: a test states the expected job of a small case, and builds it.
- Unit tests of D2 (each setting and method name), D3 (each family, gradient to
  normal, each exclusion, mesh error) and D4 (a rotated box; the expected grid
  from a Python fixture).
- SC-002: build `an_flat_layers`; compare ids with the `ids` array of
  `reference.npz` (`reference.json` holds only metadata) for points
  farther than `1e-3 * side` from a unit boundary.
- Story 2 and SC-003: two foliations; data edit; bit-equal values of B; add,
  remove, column-only edit, bounding box edit; each failure type undoes edits
  (bad setting, no data, no convergence with `maxiter: 1`).
- SC-004: time `update` after a unit value edit; limit 10 ms, release build,
  Apple M2 Pro (10 cores), the reference computer of spec 014. The test prints
  the time and asserts only with `--ignored`.
- SC-005: for FDI, PLI and P2: save, load, 0 solves, equal ids, values within
  `1e-8 * side`. The pytest file runs `cargo run --example build_recipe` for FDI
  and PLI, loads the result in Python and compares values.
- Commands: `cargo test -p loop-model-core`,
  `python packages/loop_common_core/tools/check_layers.py`, `pytest`,
  `ruff check LoopStructural packages`.

## Requirement coverage

| Requirement | Design | Test |
|---|---|---|
| FR-001 | D4 | `instructions.rs` |
| FR-002 | D2, D4 | `instructions.rs` |
| FR-003 | D3; OP2, OP3 | `instructions.rs` |
| FR-004 | D4 | `instructions.rs` (a factory that panics) |
| FR-005 | D5 | `update_foliation.rs` |
| FR-006 | D2 | `instructions.rs` |
| FR-007 | D5, D6 | `update_foliation.rs` |
| FR-008 | D6 | `update_foliation.rs` |
| FR-009 | D6 | `update_foliation.rs` |
| FR-010 | D7 | `solved_fields.rs`, pytest file |
| FR-011 | all | Rust tests run with no Python |
| SC-001 | D4 | fixtures |
| SC-002 | D5 | `update_foliation.rs` |
| SC-003 | D6 | `update_foliation.rs` |
| SC-004 | D6 | timed test |
| SC-005 | D7 | `solved_fields.rs`, pytest file |

Gaps and limits:

- Edge case "not enough memory": only the large reservations give an error;
  another allocation failure stops the process.
- Not verified, the build must check early:
  - the domain growth of a Python `TetMesh` support gives the same cells as D4
    (the `ex_fold_1_foliation` fixture shows it);
  - `make_job` runs on a model that was never built;
  - Python rule for a zero vector in each setter;
  - the `type` number and the optional keys of the P2 `support_json`, and that
    `TetraSupport` can be made from them;
  - the `rotation_xy` value of an unrotated Python support;
  - `Search::Cells` locates P2 elements correctly.

## Handover

For the later specs (unconformity, fault, fold):

- `Engine::instructions` and `src/instructions/` are the one place that makes
  jobs. A later spec removes one condition from the blocked rule (D5) and adds
  the job parts (`order`, `regions`, `orthogonal`, `equality`, fold).
- `committed` and `edited` give atomic undo for all later event kinds.
- `FieldSupport` holds the three support forms. Fold records of the fields file
  are empty.
- OP1 of 016 (extent changes that need a solve) must be closed before a spec
  builds faults or fold frames.
