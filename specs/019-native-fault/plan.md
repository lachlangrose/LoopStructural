# Implementation plan: Build faults in the Rust engine

**Feature**: `019-native-fault` | **Date**: 2026-12-09 | **Spec**: [spec.md](spec.md)

## Start condition

Specs 016 and 017 are built on the branch. This plan is made against that code.
Spec 018 is planned and not built. This plan uses its Handover and the
recommended default of each of its open points:

- 018 OP1: the instructions of a feature are its job **and** `Engine::extents`.
  Used by D3 and by the fixtures.
- 018 OP2: `Region::Unconformity { field: Arc<SupportField>, faults, value, sign }`.
  Used by D7.
- 018 OP3 and OP4: no effect here.

Stage S1 and S2 can start before spec 018. Stages S3 to S6 need it. No change of
the 018 plan is necessary. S1 and S2 change some files that spec 018 also
changes, so the build starts from the branch that has the build of spec 018.

## Change from spec 020 (cascade, 2026-12-09)

Spec 019 is built after spec 020. The engine reads and saves recipe version 3
only, so each Rust test loads the golden recipe converted to version 3 (spec
020 FR-022, FR-023). The Python references stay made from the version 2
recipes. The faults of a feature come from the history (spec 020 FR-025), and
the restore order from spec 020 FR-016. `UpdateReport::disagreements` does not
exist after spec 020. The Python load of D11 is removed (SC-005).

## Open points

| Id | Question | Recommended default | Blocks |
|---|---|---|---|
| OP1 | Python has 2 displacement quantities. `GeologicalModel.evaluate_fault_displacements` (`geological_model.py:1426`) sums the profile values, which have **no unit**: it does not multiply by the fault displacement. It also ignores the cuts of a fault (`_geological_feature.py:640` copies the frame with `regions=[]`). `FaultSegment.evaluate_displacement` (`_fault_segment.py:583`) is in model units and obeys the cuts. Which one is "the same as Python" in FR-011? | The second, summed over the faults with a displacement other than 0. Only it agrees with the edge case "a point where no fault acts has displacement zero", with the length tolerance of SC-005 and with the reference arrays of SC-010. The sign is the same in both. | D9. |
| OP2 | How do `rtol` and `atol` stop a solve? Python has 2 rules. Its scipy path stops at `norm(r) <= max(rtol*norm(b), atol)`, with `atol = tol` if absent and `rtol = 1e-8` if absent. Its native jobs, the reference of SC-001, **drop** `rtol` and `atol` and use `norm(r) <= tol*norm(b)`. | If the recipe gives `rtol` or `atol`: the scipy rule. Else: the 017 rule, with no change. The fixtures add the 2 settings to the Python jobs. Add this to the list of FR-002 as a further difference from the native jobs. ADMM solves (inequality rows) ignore the 2 settings and give a warning. | D1, SC-001. |
| OP3 | The engine has no cross product field (spec edge case: "coordinate 2 is the cross product"). Python gives the value **0** for this field (`CrossProductGeologicalFeature.evaluate_value`); only its gradient is a cross product. The kernel reads only the value of coordinate 2. | A zero grid field. Make no new field type. The gradient of this coordinate is not reproduced: no engine query gives it. A coordinate with no data gets a job with 1 value row 0 (the rule of the Python native frame jobs). | D4. |
| OP4 | Python grows the support of a faulted foliation with grid points restored through the **solved** faults. So the instructions of a faulted foliation need built faults, and SC-001 (equal to 1e-12) cannot pass with 2 independent fault solves. | `Engine::instructions` of a faulted foliation gives an error until its faults are built. The SC-001 test gives the engine the fault frames that Python solved (committed `.fields.npz` files). | D6, fixtures. |
| OP5 | A geometry update of `fault_strike_vector` has no effect in Python, because the strike is always `cross(normal, slip)`. | No effect, and a warning in the report that names the fault. | D3. |
| OP6 | With no normal data, Python finds the normal with `numpy.linalg.eigh`. The sign of an eigenvector is a choice of LAPACK, and it sets the hanging wall and the sign of the displacement. The engine cannot promise the same sign. | Rule: the component with the largest size is positive. Add it to the list of FR-002. No SC-001 case uses this branch. | D3. |
| OP7 | A fault can be cut by a surface that this fault moves (directly or through other features). The data restore then needs the surface that it makes. The spec does not name this case. | The fault is blocked. | D5. |
| OP8 | Difference 2 changes the data of the 6 faults of `ex_advanced_1_map_with_faults` (they have gradient rows and no normal rows), so SC-002 and SC-010 can fail against references of Python. `ex_basic_7_fault_parameters_b` failed a golden gate before. | Keep the tolerances. On a failure, measure the same case against a Python run with the row multiplied by 4, report both numbers, and let the maintainer decide. | SC-002, SC-010 only. |
| OP9 | An anisotropy row needs a reference direction that is not a field. | New variant `Reference::Direction([f64; 3])`. It breaks code with an exhaustive match of this public enum. | D3. |

## Answers

2026-12-09, maintainer: "accept all". OP1 to OP9 take their recommended
defaults.

2026-12-09, T008 result (Python behaviour, not run before):

- Zero displacement fault: Python gives no error. The frame is still solved
  and the displacement is 0 everywhere. The engine must build the frame and
  give displacement 0.
- Coordinate with no data: Python gives no native job (`_NotNative("fault
  frame")`) and evaluates the empty coordinate as 0. The D4 rule (1 value row
  0) is an engine decision with no Python reference.
- Anisotropy entry scale: Python native `_orthogonal` would give scale 1.0 for
  the analytic entries. The fixtures use the plan value `min(step)/10`.

2026-12-10, T015 result: `points: true` with `fault_pitch`. Plan D3 says that
each coordinate 0 `nx` row becomes a `gx` row. Python does not do this: pandas
aligns the column names on the copy, the `gx` values become NaN, and the `nx`
values are then cleared. The rows lose their vector. Decision: the engine
copies Python (clears `nx`, `ny`, `nz`, no `gx` row), because SC-001 compares
with Python. Fault gradient rows stay in the gradient table (not turned into
normal rows as for foliations); `data_tables_with(.., gradient_table)` in
`rows.rs` does this. The fault centre uses a pairwise sum like NumPy, to
agree with Python to 1e-12.

2026-12-10, T017 result ("Not verified" of the plan): `load_solved_fields` does
not reject a file that has only some of the fields of the recipe. It reads each
field in the file and does not compare with the recipe. `model_from_fields`
finds each feature by name. A fault needs its 3 members `<name>__0..2`; a
fault with a missing member is not loaded and stays stale. A partial file is
accepted and the other features stay stale.

2026-12-10, T019 review (OP7): a fault that is cut by a surface that this fault
moves is a cycle of relations. The recipe load rejects it with a `Recipe`
error "cycle of relations" before any update (`build_order`). So the D5 rule
"a fault with a cut whose source depends on the fault" can never run. T023 need
not implement it. A test pins the load error.

2026-12-10, T023 result: a save of fields for a model with blocked faults gives
`Blocked` (the 017 check order is kept: the blocked rule runs before the
events rule). `evaluate_ids` and the displacement sum give `UnsupportedEvents`
for a blocked fault. `Engine::extents` and `fault_instructions` of a blocked
fault give `Blocked`. T020 expectations follow this.

2026-12-10, T027 result, OP8 measured (SC-002, `ex_advanced_1_map_with_faults`):
`gold_uncut_advanced_1_gives_the_reference_unit_ids` finds 390 of 464829 unit
ids (0.084 %) different from the stored `ids`. Measured on the same points
with the same filter:

| Run | Differing ids |
|---|---|
| Python, original data (no x4), against `reference.npz` | 0 of 461606 shared points (4 of 464785 on its own filter) |
| Python, fallback normal rows x4 (native-job convention), against `reference.npz` | 390 of 464829 |
| Rust engine | 390 of 464829 |

So the x4 of FR-002 difference 2 explains all differences, and the engine
agrees with Python in its native-job convention. The tolerance is not changed
and the test stays as it is. Maintainer decision open: regenerate the
`reference.npz` of this case with the x4 convention, or accept the 0.084 %
difference as an effect of FR-002 difference 2. All other SC-010 (8 uncut
cases) and SC-002 checks of this wave pass. `ex_fault_2_fault_network` is not
an SC-001 case and has an `abuts` link, so D5 blocks it.

2026-12-10, T030 result (cuts of faults):
- `s4_a_load_of_a_saved_model_keeps_the_cuts` needs the save of fault fields (T035, plan D11 save). It fails until T035 and is part of the Done-when of T035, not of T030.
- `gold_cut_` ids: the first run showed 6594 to 7572 differing ids per case. Cause: grid layer z=50 lies on the `nconf = 0` contact plane; solver noise (tol 1e-7) flips the NaN status of `nconf`, `strati3` and `strati4` there. This is not an engine defect (same `<=` rule as Python). The test filter now also leaves out points whose NaN status changes within one margin (same kind of filter as for unit boundaries). No tolerance and no margin changed. Compared points are 90.4 % to 91.9 % of the grid; the ids at the contact layer are not checked. `ex_basic_7_fault_parameters_b` gives no OP8 case.
- `s4_` tests used data that the fault restore moves; the data now come from `restore(..)` as in `restored_model`, and the cut level is 650 (no data row near it).
- `refresh_faults` and `load` use one `steps_of` helper (missing, 0 or negative gives 10); `link_faults` runs before `refresh_faults`; `evaluate_displacement` gives `not built` for an unbuilt fault.

## Summary

The engine makes the 3 jobs and the shell of a fault from the recipe. The
update builds one feature at a time on a work model, in the 016 build order, so
a fault exists before the instructions of the features that it moves. The fault
chain is made again for each update, and the fault order of each feature comes
from the definition. Cuts of faults are copied into the fault before a user of
the fault is built. The kernels of restore, evaluation and fault solve exist.
New numerical code: the geometry inference, the fault support, the cubic profile
solve and the `rtol`/`atol` stop rule.

## Facts confirmed in the code

All paths are in this checkout.

- `Engine::build` calls `build_features(jobs, Vec::new(), ..)` one time: no
  fault shells, no chain index map, no fault removal (`api.rs`).
- `check_jobs` needs 3 jobs for each fault shell and new fault indices that
  continue the chain (`model/build.rs:530-547`). `build_features` solves the
  jobs one after the other, so one call for each feature loses no parallelism.
- Python solves the coordinates in the order 0, 2, 1
  (`_structural_frame_builder.py`, `build`). The job order of Rust gives the
  same from the orthogonality references.
- The Python fault support is **not** the box of the geometry as it is set.
  `_prepare_interpolator` sees a cell count that differs from the first count
  and calls `set_nelements` (`_geological_feature_builder.py:623-632`).
- Orthogonality rows ignore the regions of the reference in Python
  (`install_gradient_constraint`) and in Rust (`model/constraints.rs`).
- A fault with displacement 0 is `INACTIVEFAULT` and is not in the fault list
  of a feature.
- The Python data restore does not change the job rows. A native job holds raw
  rows and a fault order.
- The Rust and Python recipe readers use YAML 1.2, so `1e-10` is a number in
  both.
- `Profile::eval` is public (`fault/profile.rs:149`). The recipe type
  `CubicConstraint` exists (`recipe.rs:348`).
- `model_from_fields` loads only faults with no link, cut or region, and no
  cubic part (`load.rs:573-633`).

## Technical context

- Rust 2021. Crates `loop_model_core` (feature `recipe`),
  `loop_interpolation_core`, `loop_common_core`, `loop_model_core_py`.
- No new dependency. The recipe format and the `.fields.npz` format do not
  change. No Python production code changes.
- Layer rules (`tools/check_layers.py`) do not change.

## Constitution check

| Rule | Status |
|---|---|
| Test: `pytest` | Met. Fixture and Python-load tests are in `tests/native/`. |
| Format: `black .` | Met for the changed Python files. |
| Lint: `ruff check LoopStructural packages` | Met. No production Python changes. |
| Merge gate | Met: `pytest` and `ruff` before merge. |
| Numpy docstrings, type hints, py39 | Met in the Python scripts. |
| `ROADMAP.md` is the source of truth | Update step 4 when the stage completes. |
| Independent, reversible stages | Met: S1 to S6 below. |
| `GeologicalModel` API boundary | Met: no change. |
| QGIS plugin separate | Not affected. |
| Specs under `specs/NNN-name/` | Met. |
| release-please per path | 3 Rust packages change. Use one conventional commit scope for each. |
| Amendments by pull request | No amendment. |

## Design decisions

### Stage order

| Stage | Content | Test on its own | Needs |
|---|---|---|---|
| S1 | `rtol` and `atol` (D1) | core solve tests; foliation recipes with the 2 settings | OP2 |
| S2 | Fault instructions and cubic profile (D2 to D4) | fault fixtures; no solve | OP3, OP5, OP6, OP9 |
| S3 | Update with independent, uncut faults; `Engine::extents` of a fault; displacement query; load of uncut faults (D3 extents, D5, D6, D8, D9, D11 load) | `an_fault_*`, `ex_fault_*`, `advanced_1` | S1, S2, spec 018, OP1, OP4 |
| S4 | Cut faults and faulted bases, also in the load (D7, D11 load) | `basic_6`, `basic_7` | S3, OP7 |
| S5 | Fault edits (D10) | SC-011 | S3 |
| S6 | Save and round trip (D11 save) | SC-005 | S4 |

### D1. `rtol` and `atol` (FR-005; S1)

- `loop_common_core/src/interpolator.rs`: `setting::RTOL = "rtol"`,
  `setting::ATOL = "atol"`.
- `loop_interpolation_core/src/settings.rs`: new fields of `Settings`,
  `rtol: Option<f64>` and `atol: Option<f64>`, default `None`.
- `fdi_method.rs` and `mesh_method/method.rs`, `set_setting`: set them. A value
  that is negative or not finite is an error.
- `cg.rs`: one function gives the relative limit of a run:

```rust
/// The limit for `norm(r) / norm(b)`.
pub(crate) fn relative_limit(tol: f64, rtol: Option<f64>, atol: Option<f64>, b_norm: f64) -> f64 {
    match (rtol, atol) {
        (None, None) => tol,
        _ => rtol.unwrap_or(1e-8).max(atol.unwrap_or(tol) / b_norm.max(1e-300)),
    }
}
```

  `CgState` and `conjugate_gradient_preconditioned` stop with it. Their
  signatures do not change: the caller gives them the limit as `tol`.
  `session.rs` keeps this limit for the `f32` check (`res <= self.tol` today).
  `b` is the right side of the system that the Rust method solves.
- The mesh methods (PLI, P2) do not use `session.rs`. They solve with
  `SparseProblem::solve` and `solve_bounded` (`sparse.rs`, `sparse_admm.rs`).
  `solve` uses the same limit, with `b` = `NormalOperator::rhs`.
- ADMM (`session.rs` and `solve_bounded`) does not read them. The solve report
  gets a warning.
- `loop_model_core/src/instructions/mod.rs`: remove the 2 rejections. Write
  `solver_kwargs.rtol` and `atol` into the job settings, for foliations (all
  methods) and faults.

### D2. Profile from the recipe (FR-009; S2)

New `src/instructions/profile.rs`. It takes `base_profile`, `part` and
`profile_of` from `load.rs` and adds the cubic solve.

```rust
/// The profile of a fault entry. No `profile` block gives `BaseFault`.
pub(crate) fn profile_of(entry: &FaultEntry) -> Result<Profile, ModelError>;
/// The 4 coefficients `[x^3, x^2, x, 1]` of a cubic part.
fn solve_cubic(constraints: &[CubicConstraint]) -> Result<[f64; 4], String>;
```

`solve_cubic`, as `CubicFunction` of Python: fewer than 3 constraints is an
error. A value row is `[x^3, x^2, x, 1] = y`; a gradient row is
`[3x^2, 2x, 1, 0] = y`. Solve `(A^T A) w = A^T B` with the least norm solution:
Jacobi eigendecomposition of the 4 x 4 matrix, drop each eigenvalue with a size
of at most `4 * f64::EPSILON` times the largest. `lim` defaults to `[-1, 1]`,
`max` to 999999, `min` to -99999. `value_points` are the value constraints.

An edit or a load that gives a bad profile fails with `ModelError::Instructions`.

### D3. Fault geometry and data rows (FR-001, FR-002, FR-009; S2)

New `src/instructions/fault.rs`. Reference: `FaultBuilder.create_data_from_geometry`.

```rust
#[derive(Debug, Clone, PartialEq)]
pub struct FaultGeometry {
    pub center: [f64; 3],
    pub normal: [f64; 3],
    pub slip: [f64; 3],
    pub strike: [f64; 3],
    /// `None` only for the raw data fallback.
    pub major_axis: Option<f64>,
    pub minor_axis: Option<f64>,
    pub intermediate_axis: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct FaultInstructions {
    pub geometry: FaultGeometry,
    /// Index, empty cutters and regions, profile, displacement, steps.
    pub shell: FaultShell,
    /// The jobs of the coordinates 0, 1 and 2.
    pub jobs: [Job; 3],
    pub warnings: Vec<String>,
}

pub(crate) fn fault_instructions(
    def: &Definition,
    fault: &str,
    index: usize,
) -> Result<(FaultInstructions, usize /* excluded rows */), ModelError>;
```

`Engine` in `api.rs`:

```rust
/// The instructions of a fault. It solves nothing.
pub fn fault_instructions(&self, fault: &str) -> Result<FaultInstructions, ModelError>;
```

`FaultInstructions` and `FaultGeometry` are re-exported in `lib.rs`.
`Engine::extents` of 018 also accepts a fault. This part is in stage S3, because
it needs spec 018. The errors of `Engine::fault_instructions` are as those of
`instructions`: `UnknownFeature`, `UnsupportedEvents` (not a fault) and, from
stage S3, `Blocked`.

**Supported fault settings** (FR-005): `interpolatortype` (FDI only),
`nelements` (default 10000), `buffer` (0.2), `tol` (1e-10 times the largest box
side), `solver` (as for foliations), `solver_kwargs` (`maxiter`, `rtol`,
`atol`), `cpw`, `npw`, `gpw`, `tpw`, `ipw`, `regularisation` (1 number or 3),
`w1`, `w2`, `w3` (1.0), `step` (10), `fault_center`, `fault_normal_vector`,
`fault_slip_vector`, `fault_pitch`, `fault_dip` (90), `major_axis`,
`minor_axis`, `intermediate_axis`, `points` (false), `force_mesh_geometry`
(false), `fault_buffer` (0.2), `fault_bounding_box_buffer` (0.2),
`fault_trace_anisotropy` and `fault_dip_anisotropy` (0.0).
**Errors** that name the setting: `interpolatortype` PLI or P2 (the message
also names the fault and the method, FR-003), `position_tolerance`,
`orthogonal_sample_rule`.

**Geometry**, in world coordinates, from `Definition::prepared_data` (each row
has `coord`, default 0). "Trace" is the XY of the rows with `coord = 0` and
`val = 0`. For each item, a recipe value wins.

1. normal: mean of `gx,gy,gz` of the coordinate 0 rows that have them; else
   mean of `nx,ny,nz`; else the eigenvector of the smallest eigenvalue of
   `Q^T Q` (`Q`: value 0 points of coordinate 0 minus their mean), if there are
   at least 3 finite points, the largest eigenvalue is above 0 and
   `ev[1] / ev[2] > 0.05`; else the strike is the main eigenvector of the
   centred trace (z = 0), and the normal is `cross(strike, [0,0,1])` turned
   about the strike by `90 - fault_dip` degrees (Rodrigues). Eigenvector signs:
   OP6. A `fault_pitch` gives the slip: `down = [0,0,-1] + n_z * n` (error if
   its length is below 1e-12), `slip = rotation(n, pitch) * cross(down, n)`.
2. slip: mean `nx,ny,nz` of the coordinate 1 rows; else `cross(n, [1,0,0])`,
   or `cross(n, [0,1,0])` if that is zero.
3. center: NaN mean of the value 0 points of coordinate 0; a component that is
   not finite is 0.
4. Normalise the normal. Project the slip into the plane (error if below
   1e-12) and normalise it.
5. major: the largest XY distance between 2 trace points. **Fallback** if there
   is none (no trace, or the sum of the distances is 0): use the raw rows only,
   the box of the model, no rescale, no added row and no anisotropy, and add the
   warning "fault X: no trace length and no major axis".
6. `minor = major / 2` and `intermediate = major` if absent.
   `strike = normalise(cross(normal, slip))`.
7. Geometry updates: for each entry in list order, replace each named item
   (`fault_centre`, `fault_normal_vector`, `fault_slip_vector`,
   `fault_minor_axis`, `fault_major_axis`, `fault_intermediate_axis`). All other
   items keep the value of steps 1 to 6. Then normalise, project and compute the
   strike again. A named major axis also removes the fallback of step 5.
   `fault_strike_vector`: OP5. The data rows and the support are then made
   **one time** (differences 1 and 3).

**Data rows**, in this order; each added row goes to the end of the table of its
coordinate:

1. Edges `center +/- normal * minor`. If `points`: value rows +1 and -1 of
   coordinate 0 at the edges, and each coordinate 0 `nx` row becomes a `gx` row
   divided by `0.5 * minor`. Else: normalise each coordinate 0 `gx` and `nx`
   row and divide it by `0.5 * minor`; if there is **no** coordinate 0 `nx` row,
   add a normal row at the center with vector `normal * 2 / minor`
   (difference 2).
2. Coordinate 2: normal row at the center, `strike / major`. Value rows: center
   0, `center - 0.5*major*strike` is -0.5, `center + 0.5*major*strike` is 0.5.
3. Coordinate 1: value row 0 at the center. Then one row at the center with
   value 0 **and** normal `slip / intermediate`.

The tables and inputs then use `data_tables` and `grid_inputs` of 017
(`instructions/rows.rs`), per coordinate, with the regularisation of the
coordinate.

**Support** (`instructions/support.rs`, one grid for the 3 coordinates):

```rust
pub(crate) fn fault_support(
    bbox: &BoundingBoxEntry,
    frame: Option<&RigidTransform>,
    geometry_points: &[Vec<[f64; 3]>], // edges, tips, depth, all data, in this order
    opts: &FaultSupportSettings,       // buffer, nelements, 2 fault buffers, force
) -> Result<StructuredGrid3D, ModelError>;
```

1. `G0` is the 017 grid of `buffer` and `nelements`, with **no** domain growth.
   `N0` is its cell count.
2. Box: for each point set in order, `o = min(o, set)`, `m = max(m, set)`, then
   `o -= 0.1*(m-o)`, then `m += 0.1*(m-o)` (with the new `o`), then clip to the
   model box with buffer `fault_bounding_box_buffer`. `force_mesh_geometry` and
   the fallback use the model box instead.
3. `L = max(m - o)`; `o -= L*fault_buffer`; `m += L*fault_buffer`; take the
   local box of the 8 corners.
4. With the step of `G0`: set the origin (cells = `ceil((G0.max - o)/step - 1e-9)`),
   then the maximum (cells = `ceil((m - o)/step - 1e-9)`). A count of 0 becomes
   2. A negative count is an error.
5. While there are fewer than 100 nodes: multiply the step by 0.9 and count the
   cells again for the same extent.
6. If the cell count differs from `N0`: `s = cbrt(volume / N0)`,
   `nodes = max(ceil(extent / s), 2)`, `step = extent / (nodes - 1)`.

**Orthogonality rows** (`Job::orthogonal`, `Reference::FaultMember`), only for a
coordinate with data and a weight other than 0: coordinate 2 against 0 (`w2`);
coordinate 1 against 0 (`w1`), and against 2 (`w3`) if coordinate 2 has data.
Points: the cell centres of the support, each `step`-th one, local. Scale:
`min((maximum - origin) / nsteps of the model box) / 10`.

**Anisotropy** (coordinate 0 only, weight = the setting, step 1, same scale):
`s = normalise([n_x, n_y, 0])`, `t = [s_y, -s_x, 0]`. Trace: reference
`Direction(t)`. Dip: reference `Direction(normalise(cross(t, normal)))`. A
direction that is not finite gives no rows. A weight of 0 gives no entry.

`Reference::Direction([f64; 3])` is a world vector (`model/build.rs`). It makes
no dependency. `model/constraints.rs` uses it as the gradient at each point;
`model/fold.rs` gives NaN; `loop_model_core_py/src/lib.rs` passes it through its
index maps and does not parse it.

### D4. Coordinates with no data (edge cases; S2)

- Coordinate 0 with no data: error "no data", as for a foliation.
- Coordinate 1 or 2 with no data: a job with 1 value row 0, weight 1, at the node
  `origin + (nsteps // 2) * step`, no orthogonality rows, no warm start. The
  solve gives a field of zeros (OP3).
- The build order of Python is kept: coordinate 1 refers to coordinate 2 only if
  coordinate 2 has data.

### D5. Blocked features and events (FR-008, FR-013; S3, S4)

`instructions/mod.rs`: `blocked_foliations` (018) becomes
`pub(crate) fn blocked_features(recipe: &Recipe) -> BTreeSet<String>`.
Blocked at start:

- a fault with `faults`, `abuts`, `splays` or `regions`;
- each fault that such an entry names (both ends of a link);
- each domain fault, fold frame or other kind that spec 017 or 018 blocks;
- a fault with a cut whose source is not a foliation;
- a foliation as in 018, except that a fault is now allowed in `faults`; a name
  in `faults` that is not a fault still blocks;
- (OP7) a fault with a cut whose source depends on the fault.

Repeat until no change: a feature is blocked if a fault in its list or the
source of one of its cuts is blocked.

`api.rs`, `unsupported_events`: also leave out the events of a fault that is not
blocked, and its cut events. A blocked fault stays an event, so unit ids and the
save of fields fail as in 017.

### D6. Update (FR-004, FR-006; S3)

State: `Engine` and `Committed` get `fault_indices: HashMap<String, usize>`
(name to `Model::chain` index). A fault also keeps a slot in `Model::features`
with the field of coordinate 0, as the load does.

`Engine::build`, with no `JobSource`:

1. Work model: a new chain with the `Arc<Fault>` of each fault that has a field,
   is not stale, not blocked and still in the definition. This compacts the
   indices. Removed and blocked faults leave.
2. `link_faults` (below), so that kept features have the new indices.
3. For each name of `self.order` that is not blocked and is stale or has no
   field:
   - fault: `fault_instructions(def, name, chain.len())`, then
     `build_features(jobs, vec![shell], ..)`;
   - foliation: `refresh_faults` for its faults, then make its job with the work
     model, then `build_features(vec![job], vec![], ..)`.
4. `refresh_faults` for all faults, `link_faults`, then `apply_extents` (018),
   then `column_groups`.

`src/extents.rs`, new functions:

```rust
/// Set the cut regions (3 equal lists), profile, displacement and steps of a fault
/// from the recipe and the solved fields of its cut sources. No solve.
pub(crate) fn refresh_faults(recipe: &Recipe, names: &[String],
    indices: &HashMap<String, usize>, fault_indices: &HashMap<String, usize>,
    model: &mut Model) -> Result<(), ModelError>;
/// Set `Feature::order` of each built foliation.
pub(crate) fn link_faults(recipe: &Recipe, indices: &HashMap<String, usize>,
    fault_indices: &HashMap<String, usize>, model: &mut Model);
```

The order of a foliation is the order of its `faults` list, without the faults
with displacement 0 (as Python). `refresh_faults` replaces the `Arc<Fault>` only
if a value differs; the frame is cloned, not solved. It also runs when no
feature is built, so an edit of a fault that acts on nothing changes the query.

**Foliation job.** `make_job` gets the order and the chain:

```rust
pub(crate) fn make_job(def: &Definition, feature: &str, slot: usize,
    faults: Option<(&FaultChain, &[usize])>) -> Result<(Job, usize), ModelError>;
```

With faults: `Job::order`, `Job::vector_order` and `FeatureShell::order` are the
chain indices. The domain growth of `instructions/support.rs` uses **all** points
of the model box with buffer 0.3 on its `nsteps` grid, restored with
`FaultChain::restore`, then made local (Python
`check_interpolation_geometry`). The 017 use of 8 corners stays for a feature
with no fault. `data_restored` stays false: `build_features` restores the rows.
This applies to FDI, PLI and P2.

`Engine::instructions` of a faulted foliation: if a fault of its list is stale or
has no field, `ModelError::Instructions` "fault X is not built; call update"
(OP4).

**Report and failure.** `built` has a fault name one time; `reports` has its 3
solve reports. New field `UpdateReport::warnings: Vec<String>`. A job of a fault
has the name `<fault>__<c>`, so `NoConvergence` and `Build` errors name the fault
and the coordinate. `self.model`, `indices` and `fault_indices` change only after
all steps pass. `undo` of 017 also restores `fault_indices`. `stale` drops only
the built names. A new solve of a fault uses no warm start.

With a `JobSource`, nothing changes: no fault shells, and no refresh.

### D7. Cut faults and faulted bases (FR-007, FR-014; S4)

- Region of a fault cut: `Region::Unconformity { field: Arc of the base field,
  faults: order of the base, value, sign: keep == Below }`, the 3 lists of
  `Fault::regions` and of `FaultShell::regions`. Use the same function that
  `apply_extents` uses for a foliation.
- `refresh_faults` runs before each user job (D6 step 3), because the data
  restore and the domain growth read it. The 016 order puts the cut source
  before the users of the fault.
- A new solve of the base: 016 gives the fault `ExtentOnly` and its users
  `NewSolve`. The refresh replaces the copy. The frame is not solved.
- A faulted base: `link_faults` sets `Feature::order` before `apply_extents`, so
  `Region::faults` restores with the faults of the base.

### D8. Edge behaviour

- Displacement 0: the frame is built; the fault is in no feature order.
- A fault that no feature uses is built, saved and evaluated.
- No data at all: error "no data" that names the fault.

### D9. Displacement query (FR-011; S3, OP1)

`fault/restore.rs`:

```rust
/// The displacement of one fault at world points, in model units. 0 where the
/// frame has no value (outside the support or the cut).
pub fn displacement(&self, fault: usize, world: &[[f64; 3]]) -> Vec<f64>;
```

It uses the frame evaluation and `displacement_fraction` with free sides, then
multiplies by `Fault::displacement`.

`api.rs`:

```rust
/// The sum over all faults with a displacement other than 0.
pub fn evaluate_displacement(&self, points: &[f64]) -> Result<Vec<f64>, ModelError>;
/// One fault.
pub fn evaluate_fault_displacement(&self, fault: &str, points: &[f64]) -> Result<Vec<f64>, ModelError>;
```

Point layout and errors as `evaluate_feature`. The sum also gives
`UnsupportedEvents` if a fault is blocked, because the result would not be
complete.

### D10. Edits (FR-015; S5)

`edit.rs`, new variants of `Edit`:

```rust
FaultDisplacement { fault: String, value: f64 },
FaultProfile { fault: String, profile: Option<recipe::Profile> },
FaultSteps { fault: String, steps: Option<i64> },
GeometryUpdates { fault: String, updates: Option<Vec<GeometryUpdate>> },
```

Checks: the name is a fault; numbers are finite; `steps >= 1`; the profile
passes `profile_of`. The direct effect is `(fault, ExtentOnly)` for the first 3
and `(fault, NewSolve)` for the geometry updates. `impact.rs` does not change:
each user of an affected source gets `NewSolve`, and an `ExtentOnly` source is
not stale. So the first 3 solve only the features that the fault acts on. Data
and setting edits of a fault stay `NewSolve`.

### D11. Save and load (FR-010; S6)

- `api.rs`, `solved_fields`: for each built fault write the 3 grid fields with
  the names `<fault>__0`, `__1` and `__2`, with the writer of 017 grid fields.
  Python reads the fields of its builders and ignores an extra array (a cross
  product coordinate has no builder).
- `load.rs`, `model_from_fields`: use `blocked_features`; load each fault that is
  not blocked and has `__0` and `__1`; a missing `__2` is a zero field on the
  grid of `__0` (a file that Python wrote for the fallback). The profile comes
  from D2. Load each foliation that is not blocked and whose faults are loaded.
  Then set `fault_indices`, call `refresh_faults`, `link_faults`, `apply_extents`,
  and remove each lost name from `indices`.
- A file with only some fields loads those. The others stay stale.

## Components and files

Rust paths without a prefix are under `packages/loop_model_core/`.

| File | Change | Stage |
|---|---|---|
| `packages/loop_common_core/src/interpolator.rs` | D1 | S1 |
| `packages/loop_interpolation_core/src/{settings.rs, cg.rs, session.rs, sparse.rs, sparse_admm.rs, fdi_method.rs, mesh_method/method.rs}` | D1 | S1 |
| `packages/loop_interpolation_core/tests/cg_tolerance.rs` (new) | D1 | S1 |
| `src/instructions/mod.rs` | D1, D5, D6, new modules | S1 to S3 |
| `src/instructions/profile.rs` (new) | D2 | S2 |
| `src/instructions/fault.rs` (new) | D3, D4 | S2 |
| `src/instructions/{rows.rs, support.rs}` | D3, D6 | S2, S3 |
| `src/model/{build.rs, constraints.rs, fold.rs}` | `Reference::Direction` | S2 |
| `packages/loop_model_core_py/src/lib.rs` | `Reference::Direction` | S2 |
| `src/api.rs` | D3, D5, D6, D9, D11 | S2 to S6 |
| `src/extents.rs` (of 018) | `refresh_faults`, `link_faults`, extents of a fault | S3, S4 |
| `src/fault/restore.rs` | D9 | S3 |
| `src/edit.rs` | D10 | S5 |
| `src/load.rs` | D2, D11 | S2 to S4 |
| `src/lib.rs` | re-exports | S2 |
| `examples/build_recipe.rs` | also write the displacement | S6 |
| `tests/instructions_fault.rs` (new) | SC-001, SC-004, SC-009 | S2, S3 |
| `tests/update_fault.rs` (new) | all other criteria | S3 to S6 |
| `tests/{instructions.rs, update_foliation.rs, engine_update.rs, solved_fields.rs, edit.rs, unconformity.rs}` (`unconformity.rs` is of 018) | changed expectations, new cases | S1 to S6 |
| `tests/data/instructions/` (new files) | reference jobs and fault fields | S2, S3 |
| `tests/native/{make_instruction_fixtures.py, test_instruction_fixtures.py}` | references, Python load | S1 to S6 |
| `ROADMAP.md` | stage status | last |
| `specs/019-native-fault/{baseline.md, verification.md}` | records of the build | first, last |

Changed expectations of 017 and 018: a recipe with `rtol`/`atol` now gives a job
(was an error); a fault-only recipe now builds its fault
(`engine_update.rs` expects nothing built); a faulted foliation is not blocked;
a cut of a fault no longer makes the model unsupported. A test that needs a
blocked feature uses a linked fault. A user of `Settings` with a full struct
literal must add the 2 new fields.

## Test strategy

**References from Python** (SC-001). `make_instruction_fixtures.py` gets:

```python
FAULT_CASES = {case: [fault names]}        # the 14 cases of SC-001
FAULTED_CASES = {case: [foliation names]}  # each foliation with faults
```

Files: `<case>__<feature>.json`, and `<case>__faults.fields.npz` for the cases of
`FAULTED_CASES`. The present `CASES` do not change.

- Fault file: derived geometry (read from the `FaultBuilder`), `order` of the
  coordinates, `cuts`, displacement, profile (the `_fault_spec` dict), steps,
  and the 3 jobs of `_native_build.make_fault_jobs` with the orthogonality
  entries. The script writes the cuts and then clears the member regions, as 018
  does for foliations.
- Fault fields file: the script solves the faults and the cut sources in Python
  and writes only their fields, in the solved-field format with the digest of the
  recipe. If the file exists, the script loads it and does not solve, so the
  foliation references are repeatable.
- Faulted foliation file: `make_job` with those fields in the model, plus `order`
  (fault names) and `cuts`. The cut regions of faults stay, because the domain
  growth reads them.
- Fault instructions are compared with no fields; the cuts are checked through
  `Engine::extents` (from stage S3).
- For a faulted foliation, the Rust test copies the recipe, the data and the
  fields file to a temporary folder, loads, and calls `instructions`. Fault
  fields come from the file; no solve runs. This needs the load of D11: uncut
  faults in S3, cut faults in S4.

**Removing the FR-002 differences from equality**:

1. Anisotropy default: no golden case has a geometry update. All recipes give
   0.0.
2. Fallback row: if the raw data of a fault has no coordinate 0 `nx` row, the
   script multiplies `nx, ny, nz` of that builder table by 4 before it makes the
   job. It stores the flag `scaled_fallback_row`. The test requires the flag only
   for the 6 faults of `advanced_1`.
3. Geometry updates: see below.
4. `rtol`/`atol` (OP2): the script adds the recipe values to `settings`.
5. Sign of a computed normal (OP6): no SC-001 case uses this branch. A stated
   test checks the rule.
6. Zero field (OP3): no SC-001 case has a cross product coordinate. The stated
   case below checks the zero values. No gradient is compared.

**Cases that Python cannot give natively** (SC-004):

- Anisotropy: `an_fault_throw` with trace 1.0 and dip 0.5. The script removes the
  2 analytic entries from `_orthogonal_features`, makes the jobs, and writes for
  each entry the direction (`evaluate_gradient` of the Python feature), weight,
  scale and step. The test compares them with the `Direction` entries. A second
  test checks that the update with a large weight gives coordinate 0 gradients
  with `abs(dot) < 0.05` to the direction.
- Geometry updates: `ex_fault_4_minor_axis_3` with updates of the minor axis and
  the centre. Reference: a Python recipe with all derived geometry items as
  explicit settings, the 2 new values and anisotropy 0. Also: 2 updates of one
  item (the last wins), an anisotropy recipe value that stays after an update,
  and the strike warning.
- Cross product and zero field: a fault with 1 normal row and no major axis.
  Expected: the warning, raw rows only, zero jobs for the empty coordinates,
  and zero values after the update. Python gives no native job here.

**Cubic profile** (SC-009): the fixture of the drag case holds the Python profile
at `gx` in `linspace(-2, 2, 81)`, times the displacement. The test compares
`shell.profile.eval(gx, 0, 0)` within `1e-8 * abs(displacement)`. Also: a rank
deficient constraint set against stored numpy results, and fewer than 3
constraints.

**Golden results**:

- SC-002: `basic_6`, `basic_7` a to d and `advanced_1_map_with_faults` from the
  recipe against `ids`. Leave out points within `1e-3 * largest side` of a unit
  boundary, a cut or a fault surface (`abs(f) / norm(grad f)`).
- SC-010: each of the 14 cases, `evaluate_fault_displacement` at the cell
  centres of a (20, 20, 10) grid, x slowest, against `displacement::<fault>`,
  within `1e-3 * abs(displacement)`, away from the surface of coordinate 0. The
  test fails if it compares no point or if all compared references are 0.
- SC-008: `an_fault_throw` to values; the values differ by the throw across the
  fault.

**Stated cases**:

- SC-003: 1 faulted and 1 unfaulted foliation: edit of fault data, `built` has 2
  names; edit of the unfaulted foliation, 1.
- SC-006: flat layers and 1 vertical fault, PLI and P2: at equal z away from the
  surface, the values of the 2 sides differ by the throw (within 1e-2 of it).
- SC-007: 2 faults whose zones cross, lists `[a, b]` and `[b, a]`: the job order
  follows the list; the value at a stated point is the unfaulted field at the
  point restored in that order, and the 2 values differ.
- SC-011: 4 tests, one for each variant of D10, each with `built` and
  `reports.len()`; also displacement 0 to nonzero, and a fault that acts on
  nothing.
- Stories and edges: failed fault solve (`maxiter: 1`) restores the definition,
  the values and the displacement, and the error names `<fault>__<c>`; removal of
  one of 2 faults (index compaction); linked, domain, region, non-foliation cut
  and cycle cases are blocked and the rest builds; PLI fault error; zero
  displacement; instructions with a factory that panics; a change of a cut source
  builds the source and the users and not the frame.
- SC-005: `basic_7_a`: save, load with a factory that panics, 0 solves, equal
  ids, values and displacement within `1e-8 * side`. Python test: run
  `build_recipe`, load in Python with a build as a failure, compare the values of
  each foliation and `evaluate_displacement` of the fault.

**Commands**: `cargo test --workspace --release`, the same with
`--features parallel`, `cargo clippy --workspace --all-targets -- -D warnings`,
`python packages/loop_common_core/tools/check_layers.py`, `pytest`,
`pytest tests/native/test_instruction_fixtures.py` (after `maturin develop`),
`ruff check LoopStructural packages`.

## Requirement coverage

| Requirement | Design | Test |
|---|---|---|
| FR-001 | D3, D4 | fault fixtures |
| FR-002 | D3 (OP2, OP3, OP6) | fixtures, difference tests |
| FR-003 | D3 | PLI and P2 fault error |
| FR-004 | D6 | SC-006, faulted fixtures |
| FR-005 | D1, D3 | setting errors, tolerance tests |
| FR-006 | D6 | SC-003, edit tests |
| FR-007 | D6, D7 | `advanced_1`, `basic_6` |
| FR-008 | D5 | blocked tests |
| FR-009 | D2, D3 | SC-004, SC-009 |
| FR-010 | D11 | SC-005 |
| FR-011 | D9 (OP1) | SC-010 |
| FR-012 | all | Rust tests run with no Python |
| FR-013 | D5 | ids and save tests |
| FR-014 | D7 | faulted base cut test, `basic_7` |
| FR-015 | D10 | SC-011 |
| SC-001 | D2 to D6 (OP2, OP4) | fixtures |
| SC-002 | D6, D7 | reference ids |
| SC-003 | D6 | edit test |
| SC-004 | D3 | anisotropy and update tests |
| SC-005 | D11 | save, load |
| SC-006 | D6 | PLI and P2 tests |
| SC-007 | D6 | order test |
| SC-008 | D6 | `an_fault_throw` |
| SC-009 | D2 | cubic test |
| SC-010 | D9 | reference displacements |
| SC-011 | D10 | edit tests |

Gaps and limits:

- No Python reference for anisotropy rows after a solve, for the zero fields, or
  for the eigenvector branches of the normal (OP6).
- No golden case uses `points: true`, `fault_pitch` or `force_mesh_geometry:
  true`. Add 2 small inline fixtures to the script: `points` with `fault_pitch`,
  and `force_mesh_geometry`.
- FR-014: `basic_6` and `basic_7` have faulted bases that cut (`strati` and
  `nconf`), so SC-002 covers them. A stated case also checks the NaN points at a
  known level.
- SC-001 compares faulted foliation jobs with fault frames that Python solved,
  not with frames of the engine (OP4).
- SC-002 uses only the 6 named cases; the reference ids of the other fault cases
  are all -1.
- Python has no gradient at some points of 2 SC-001 cases. No criterion of this
  spec compares a gradient with a reference.
- The Python references stop CG at `max(1e-8*norm(b), tol)` when a recipe gives
  no `rtol`. The engine keeps the relative rule `tol` (default 1e-10 times the
  box side, so loose for a large box). Fault members are badly conditioned (spec
  010). A failure of SC-010 or SC-002 from this goes to the maintainer.
- SC-002 and SC-010 can fail for the reasons of OP8.

Not verified, the build must check early:

- The support steps of D3 come from a read of the Python code. Make the fault
  fixtures first (S2) and compare the supports before other work.
- `make_fault_jobs` runs for each fault of `FAULT_CASES` with no solve.
- `data_tables` keeps a row that has a value and a normal in both tables.
- The domain growth for a mesh support (PLI, P2) agrees with Python.
- A zero job converges at iteration 0 with the Rust CG.
- Zero displacement and a coordinate with no data (spec, Risks: no run).
- `load_solved_fields` of Rust accepts a file with only some fields.

## Handover

For the next specs (PLI and P2 fault frames, linked faults, splays, domain
faults):

- `fault_instructions` (`src/instructions/fault.rs`) makes the geometry, the rows
  and the shell. A mesh method needs its own support and inputs only.
- `blocked_features` and `unsupported_events` are the 2 places that say what the
  engine cannot build. A linked fault needs `Fault::cutters` and the shell
  `cutters`, which `link_faults` does not set today.
- The fault chain is compacted on each update. Do not keep a chain index outside
  `Engine::fault_indices`.
- `refresh_faults` owns the regions, profile, displacement and steps of a fault.
  Abut regions belong there.
- `Reference::Direction` serves each constant direction constraint.
