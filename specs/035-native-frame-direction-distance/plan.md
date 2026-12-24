# Implementation plan: Separate direction and distance fields for structural frames

**Spec**: [spec.md](spec.md) | **Created**: 2026-12-23 | **Branch**: `feat/035-native-frame-direction-distance` from `loopstructural2`

## Start condition

- Spec 035 has no open `[NEEDS CLARIFICATION]` item.
- Spec 036 is merged (`lachlangrose/LoopStructural` pull request 35). FR-004
  uses its `SupportConstraint::GradientNorm` on FDI.
- The element stepping of the fault slip is merged (pull request 36,
  `bbf36522`).
- **Before S1**: the main checkout has uncommitted changes in files that this
  plan changes: `api.rs`, `lib.rs`, `load.rs`, `fault/restore.rs`,
  `mesh/field.rs`, `model/build.rs` (and the new `timer.rs`). Commit or land
  them on `loopstructural2` first. The facts below include those changes.

## Open points

Each point has a default. No point blocks a task. OP1 to OP4 change the
meaning or the reach of a requirement, so read them first.

- **OP1 (FR-005, unit of a fault distance).** Default: `λ` is 1 model unit for
  `T`, and a fault stores `T / L`, with `L` the intermediate axis (coordinate
  1) or the major axis (coordinate 2). Reason: the fault profile is zero at
  `|g| = 1`, and the coordinates of today have the gradient `1 / L`. A stored
  `T` in model units makes the displacement zero more than 1 unit from the
  centre, and US1-3 (planar fault) fails. A fold frame stores `T`.
- **OP2 (FR-002, source of the fold axis).** A fold frame has no fold axis key,
  and the spec permits no new heading key. Default, first match wins:
  1. the mean of the unit vector rows of coordinate 1 of the frame;
  2. `fold_axis` of the first feature in the recipe that uses the frame;
  3. the mean vector `m2` of the coordinate 2 rows: `m2 × m0`, with `m0` the
     mean vector of the coordinate 0 rows;
  4. the direction in the plane of `m0` that a fault uses with no slip
     (`m0 × x`, or `m0 × y`), with a warning that names the frame.

  All golden fold frames have source 1. For a folded fold frame, source 2 is
  not used for its own `fold_axis` key: that key is the axis of the parent fold.
- **OP3 (FR-007 and value data).** A recipe of today can have coordinate 1
  values with any origin. The default `Σ` (box centre) then disagrees with all
  of them. Default: when a fold frame uses the default `Σ`, subtract the median
  of (value − path length) from the value rows before the solve, and report it
  as `data_offset`. A constant shift only changes the phase of the rotation
  profile (report 2.3). With a `Σ` in the recipe, and for a fault, no offset.
- **OP4 (US6-7, `T1 = 0` within 1e-6 on `Σ`).** Least-squares rows can only
  give this if the exact `T1` is in the space of the support, for example a
  planar `f0`. Default: the 1e-6 test uses a planar `f0`. A curved `f0` uses
  the limit of US4-1 (rms on `Σ` 1 % of the range). `T1` is exactly 0 at the
  point of `Σ` in all cases (D5 step 6).
- **OP5 (regularisation).** Default: 0.1 for coordinates 1 and 2 of the new
  model when the recipe has no `regularisation`. Pull request 434 (upstream)
  measured that 1 makes the distance approximately 15 % too short in a tight
  fold. A value in the recipe is used as given.
- **OP6 (gates).** Default, from pull request 434: no direction where
  `|∇f0| < 0.1 · median`, or where the sine of the angle between axis and `n0`
  is less than 0.05.
- **OP7 (slip path on a P1 mesh).** The gradient of `f0` jumps between the
  tetrahedra. Default: the path uses `t1` from the interpolated node gradients
  of `f0` (as the path of today does with `f1`), so it is continuous. The
  direction query uses the gradient in the element, so US1-4 holds for it.
- **OP8 (settings with no effect).** Default: `w1`, `w2`, `w3`, `step` and
  `orthogonal_sample_rule` have no effect in the new model. If the recipe gives
  one, the update gives one warning for the frame.
- **OP9 (solved fields of the old model).** Default: a fields file without
  the metadata key `frames` holds old-model fields. With the new model, the
  engine does not load its fault and fold frame fields. They are stale, and the
  next update builds them. No error.
- **OP10 (public Python object).** Default: the new queries are Rust only
  (spec 028 cascade, row 5: "not now"). The report keys of D8 are in the
  dictionary of `Model.update()` with no more code.

## Answers

- 2026-12-23 (planning): the engine has no fault tip gradient, but US3-3 and
  FR-010 need one. The user decided: add it to the engine (D7).
- 2026-12-23 (planning): the user permitted more than 10 code files for this
  plan.
- 2026-12-24 (after the build): the user agreed to version 2 for a fields file
  of the new model (D9), and to a warning for a slip that is given only as
  gradient vectors.

- 2026-12-23 (build, orchestrator): a cut fault with an oblique slip needs the
  restored slip, not only the restored axis. `Distance` gets the field `slip`,
  and D5 step 3 computes the pitch again. The intent of D5 step 2 does not
  change.
- 2026-12-23 (build, orchestrator): a frame with no direction at any node gives
  finite values and the warning of FR-019, not an error (D5 step 3).

- 2026-12-23 (build, orchestrator): the upwind pass of D8 carries a weighted
  value, and does not make a node unconnected because of one unconnected node.
  With the first rule, the box border spread into closed loops, and only the
  loops with a radius of about 2 cells were found.

- 2026-12-23 (build, review of wave 4): the upwind pass accepts a small outward
  component at the box border, and `Σ` on a box face (D8 step 2). It uses only
  the face nodes on the same side of `Σ`.
- 2026-12-23 (build, T015): the slip path on a grid uses the smoothed gradient of
  `f0`, as OP7 does for tetrahedra (D6). The old model does not change.
- 2026-12-23 (build, wave 8): SC-002 (`fold_rates`). With the fitted
  `f0` the CV is 0.054 to 0.065 (limit 0.05, old model 0.38 and 1.31). With the exact
  `f0` it is 0.032 to 0.034 (similar) and 0.034, 0.048, 0.053 (concentric). The
  prototype values of the report (0.037, 0.027) used the exact `f0`. The user
  decided: the limit is 0.07 with the fitted `f0` and 0.055 with the exact `f0`.
- 2026-12-23 (build, wave 8): SC-004 for P2. The new model has the
  smaller error (rms 8.9e-6, old 5.7e-5), so the two errors are not equal within 1e-6.
  The user decided: the new error must not be more than 1e-6 larger than the old one.
- 2026-12-23 (build, wave 8): `length_unit_does_not_change_the_result` uses the factor
  0.001. With 1000, `fault_support` gives another grid (rounding as in Python).
- 2026-12-23 (build, review of wave 9): for a
  cut fault (query) and a faulted fold frame (query and fold axis), `t1` uses the
  world gradient of `f0` with the heading axis in restored space (D6, D7). If the
  later fault rotates the rock, `t1` has an error of the order of the rotation. A
  translation gives no error. The slip path is not affected. The end review measured it
  (curved fault, displacement 10 to 20 % of the box): the median error is 1.4 to 3.3
  degrees, p95 2.9 to 9.6. The old model has 2.4 to 77 and 6.1 to 107. It stays as a
  documented limit.

- 2026-12-23 (build, orchestrator, T026): the counts, the percentages and the flags
  of the frame check use only the nodes in the model box (all nodes if none is in
  it). The grid of the job has a buffer that is much larger than the model: with all
  nodes, a model with no direction in 66 % of its box gave no FR-019 warning. The
  upwind pass still uses the full grid.
- 2026-12-23 (build, wave 11): the recipe box (`origin`, `maximum`) is in world
  axes, also with a `local_rotation`. T016 moved its centre to world a second time.
  This is corrected in wave 11.

## Summary

A frame gets a heading (axis and pitch). After the solve of `f0`, the build
makes a `FrameDirection`, which gives `t1` and `t2` from `∇f0` at any point.
Coordinates 1 and 2 are solved with one `GradientNorm` constraint, value rows
on a start surface and a low regularisation. The slip path, the fold axis and
the axis fit use the direction. A check before the solve finds the nodes that
do not connect to `Σ`, closed streamlines and bad data. The key `frame_model`
selects the old model, and the binding of `GeologicalModel` always uses it.

## Facts confirmed in the code

Read on `loopstructural2` at `bbf36522` with the uncommitted changes. Paths are
in `packages/loop_model_core/src/` unless they start with a folder of the
repository.

- `instructions/fault.rs` `fault_instructions`: 3 jobs, `Orthogonal` rows from
  `frame_pairs` for coordinates 1 and 2. `geometry_rows` adds rows after the
  raw rows: coordinate 1 value 0 and vector `slip / intermediate` at the
  centre; coordinate 2 values 0 and ±0.5, vector `strike / major`.
- `finish_directions` sets `FaultGeometry::strike = normal × slip`. **It is
  not the horizontal strike.** A heading from this field has a pitch of 0 for
  each fault and turns with the slip. FR-002 needs the horizontal strike.
- `instructions/fold.rs`: `frame_instructions` makes 3 jobs for a fold frame.
  `folded_instructions` makes coordinates 1 and 2 of a folded fold frame as FDI
  jobs on `support`.
- `instructions/rows.rs` `grid_inputs` and `mesh_inputs` give an error when a
  coordinate has no rows (`check_not_empty`).
- `model/build.rs` `build_features`: builds jobs in the order of
  `dependencies`. A member of the own fault is read from `frames`.
  `install_member` makes the `Fault` when the 3 members exist. `solve_mesh`
  sets the P2 `sample_rule` only for a fold job, and names a dropped
  `gradient_norm` row "fold normalisation".
- `model/constraints.rs` `orthogonal_rows_cached` restores the sample points
  through the faults before it reads the reference. This copies Python. The
  grid of a frame is already in the restored space, so the new rows read `f0`
  at the sample points with no restore.
- `fault/restore.rs`: three slip paths use `frame[1]`: the Euler loop,
  `integrate_cells` and `integrate_tets`.
- `model/fold.rs` `deformed_orientation` and `fold_fit/mod.rs`
  `axis_rotation_angles` use the gradient of coordinate 1. No other code does.
- `api.rs`: `evaluate_fault_frame` and `evaluate_fold_frame` give values.
  `evaluate_gradients` gives coordinate 0 only. No query gives the gradient of
  coordinate 1 or 2.
- `fields_file.rs`: the reader ignores unknown metadata keys, and the digest
  of the recipe text must agree.
- `history/resolve.rs` copies the model section of the file
  (`HistorySection`) to the resolved `ModelSection`, then calls
  `recipe.build_order()`.
- **FR-016 needs no Python change.** `GeologicalModel` gives jobs and frame
  fields to `NativeModel` (`packages/loop_model_core_py/src/lib.rs`), and no
  recipe. The binding sets the new Rust fields to `None`, which is the old
  model.
- The names in this plan are free (`git grep -w`). `plane_points` is a test
  function in `tests/regions.rs`, so this plan uses `start_points`.

## Technical context

- Rust 2024 style of the crate `loop_model_core`; one line for each new field
  in `loop_model_core_py`; key lists in the Python recipe builder.
- Commands (`.dev-tools/project.json`), in the package folder:
  `cargo check --all-targets`, `cargo test --release`, `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`.
- No new dependency.

## Constitution check

| Rule | Result | Note |
|---|---|---|
| `GeologicalModel` API is a hard boundary | Pass | The binding uses the old model (FR-016). Existing Python tests prove it (US6-6). |
| Independently testable, reversible stages | Pass | S1 to S8. The key `frame_model: scalar` gives the old model. |
| `ROADMAP.md` is the source of decisions | Pass | S8 adds the decision. |
| Specs under `specs/NNN-name/` | Pass | – |
| Merge gate (`pytest`, `ruff`) | Pass | S8 runs both. The cargo commands apply too. |
| Numpy docstrings and type hints | Pass | Only for the builder argument (D1). |
| QGIS plugin in its own repository | Not applicable | – |

## Design decisions

### Stage order

| Stage | Content | Needs |
|---|---|---|
| S1 | D1 recipe keys and checks; the old-model setting in all existing parity tests | – |
| S2 | D2 direction types; the new `None` fields in all literals | – |
| S3 | D3 to D5 headings, distance jobs, build | S1, S2 |
| S4 | D6 slip path, fold users | S3 |
| S5 | D7 queries and tip gradient | S3 |
| S6 | D8 frame check and report | S3 |
| S7 | D9 save and load | S3 |
| S8 | D10 acceptance tests, timing, ROADMAP, full runs | S4 to S7 |

S1 puts the setting in the tests before the default changes. Thus no commit has
failed golden tests.

### D1. Recipe keys (FR-007, FR-014, FR-015, FR-018; S1)

In `recipe.rs`:

```rust
/// The model of the frame coordinates 1 and 2 (spec 035).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FrameModel {
    /// A unit direction and a distance for each coordinate.
    #[default]
    DirectionDistance,
    /// One scalar field for each coordinate, with orthogonality rows.
    Scalar,
}

/// The plane where the distance of coordinate 1 is 0.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartSurfaceEntry {
    /// A point of the plane, world coordinates.
    pub point: [f64; 3],
    /// The normal of the plane.
    pub normal: [f64; 3],
}
```

- `frame_model: Option<FrameModel>` in `ModelSection` (`recipe.rs`) and in
  `HistorySection` (`history/mod.rs`), with `skip_serializing_if`. `resolve.rs`
  copies it. `convert.rs` sets it to `None`.
- `start_surface: Option<StartSurfaceEntry>` in `FrameSettings` and
  `FoldedFoldFrameSettings`, with `skip_serializing_if`. Add `None` to
  `NO_FRAME_SETTINGS` and `NO_FOLDED_FOLD_FRAME_SETTINGS`.

```yaml
model:
  frame_model: scalar            # optional; default direction_distance
  features:
    - kind: fold_frame
      name: s1
      settings:
        start_surface: {point: [0, 0, 0], normal: [0, 1, 0]}   # optional
```

- `impl Recipe { pub(crate) fn check_frame_settings(&self) -> Result<(), ModelError> }`,
  called before each `build_order()?` in `api.rs` (2 places) and
  `resolve.rs`. It does nothing for `Scalar`. For the new model it gives
  `ModelError::Recipe { path, reason }`, with the path
  `features[<name>].settings.<key>`, when:
  - `start_surface.point` or `.normal` is not finite, or the normal has the
    length 0;
  - `fault_slip_vector` (settings or geometry updates) or `fold_axis` is not
    finite or has the length 0;
  - `fault_pitch` is not finite.
- Python builder (`packages/loop_model_core_py/python/loop_model_core/builder.py`):
  add `"start_surface"` to `_FRAME_SETTINGS` and `_FOLDED_FRAME_SETTINGS`, and a
  keyword argument `frame_model: str | None = None` to `RecipeBuilder.__init__`.
  A value other than `None`, `"direction_distance"` and `"scalar"` gives
  `ValueError`. `to_dict` writes the key only if it is given.

**Existing tests (S1).** The setting has no effect until S3, so this step
changes no result.

- `tests/common/v3.rs` `v3_recipe`: set
  `converted.recipe.model.frame_model = Some(FrameModel::Scalar)` before
  `convert::write`. Add the text of `v3.rs` to the hash, so an old cached result
  is not used.
- `tests/common/v3.rs`: add `pub fn scalar_frames(text: &str) -> String`, which
  puts the key in an inline version 3 recipe (JSON or YAML).
- Each existing test that builds a fault or a fold frame from an inline recipe
  uses the old-model setting. Do not change a tolerance or a reference.
- A fields file in a test needs the digest of the changed recipe. Write it again
  with `write_solved_fields`, as `golden_fold.rs` does today.
- Python: the fixture `v3_recipe` in `tests/native/engine_fixtures.py` sets the
  key. `test_builder_examples_golden.py` runs the scripts of `examples/v2`, so it
  adds the key with `monkeypatch`; the examples do not change.
  `test_recipe_builder_build.py` gives `frame_model="scalar"`.

### D2. Direction types (FR-002, FR-003, FR-019; S2)

New file `frame_direction.rs`:

```rust
/// An axis (world vector, unit) and a pitch in radians.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameHeading { pub axis: [f64; 3], pub pitch: f64 }

/// Gives the unit directions of a frame from the gradient of coordinate 0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameDirection {
    pub heading: FrameHeading,
    /// Below this gradient length there is no direction (0.1 of the median).
    pub min_gradient: f64,
}

pub const MIN_GRADIENT: f64 = 0.1;
pub const MIN_SINE: f64 = 0.05;

impl FrameDirection {
    /// Take the median gradient length of `f0` at the cell centres or the element centroids.
    pub fn new(heading: FrameHeading, f0: &SupportField) -> Self;
    /// `n0`, `t1` or `t2` (coordinate 0, 1, 2) for the gradient `g0`. NaN if not defined.
    pub fn direction(&self, coordinate: usize, g0: [f64; 3]) -> [f64; 3];
    /// The same direction for gradients in the local frame of `frame`.
    pub fn in_frame(&self, frame: Option<&RigidTransform>) -> Self;
}
```

`direction`: `n0 = g0 / |g0|`; `s = axis − (axis·n0) n0`; NaN if
`|g0| < min_gradient` or `|s| < MIN_SINE`; `s = s / |s|`;
`t1 = cos(pitch) (s × n0) + sin(pitch) s`; `t2 = n0 × t1`. Remove the part of
`t1` along `n0` again and normalise, so SC-003 holds after rounding.
Coordinate 0 gives `n0`, with only the gradient gate.

New fields, `None` or empty for the old model:

- `Fault::direction: Option<FrameDirection>` (`fault/mod.rs`)
- `ModelSnapshot::frame_directions: HashMap<usize, FrameDirection>`
  (`model/mod.rs`), by the feature slot of coordinate 0 of a fold frame
- `Job::distance: Option<Distance>` (`model/build.rs`, D4)
- `BuildReport::frame_check: Option<FrameCheck>` (D8)

Add the fields to all literals of these types (see "Components and files").
`packages/loop_model_core_py/src/lib.rs` always sets `None`; this is FR-016.

### D3. Headings and start surfaces (FR-002, FR-005 to FR-007; S3)

In `instructions/fault.rs`:

```rust
/// The heading of a fault: the horizontal strike and the angle to the slip.
pub(crate) fn fault_heading(g: &FaultGeometry) -> FrameHeading
```

- `n = g.normal`; `a = z × n`. If `|a| < 1e-6` (horizontal fault plane), the
  axis is `g.strike`. Else the axis is `a / |a|`.
- `pitch = atan2(slip · axis, slip · (axis × n))`. Then `t1` for `∇f0 ∥ n` is
  `g.slip` exactly.

In `instructions/fold.rs`:

```rust
/// The heading of a fold frame (pitch 90 degrees) and the warning of source 4 (OP2).
pub(crate) fn fold_heading(def: &Definition, frame: &str, data: &PreparedData)
    -> Result<(FrameHeading, Option<String>), ModelError>
```

Vector rows are the finite `nx ny nz` and `gx gy gz` rows of
`coordinate_rows(data, c)`. A mean with a length below 1e-6 is not a source.

| | Coordinate 1 | Coordinate 2 |
|---|---|---|
| Fault: point, normal | `center`, `slip` | `center`, `strike` |
| Fault: rate | `1 / intermediate_axis` | `1 / major_axis` |
| Fold: point | centre of the model box, or `start_surface.point` | the same point |
| Fold: normal | axis, or `start_surface.normal` | `None` (from `t2` at the point, D5) |
| Fold: rate | 1 | 1 |

A fault with no axes (the raw data fallback) has as rate the mean length of its
vector rows of the coordinate, or 1 if there is none.

### D4. The distance job (FR-001, FR-004, FR-008; S3)

In `frame_direction.rs`:

```rust
/// How to solve coordinate 1 or 2 of a frame as a distance.
#[derive(Debug, Clone)]
pub struct Distance {
    /// Coordinate 0 of the same frame.
    pub reference: Reference,
    pub coordinate: usize,
    pub heading: FrameHeading,
    /// `t · ∇(stored value)`: `1 / L` for a fault, 1 for a fold (OP1).
    pub rate: f64,
    /// The box and the cells for the start points and the frame check, local frame.
    pub grid: StructuredGrid3D,
    /// World coordinates, not restored.
    pub start_point: [f64; 3],
    pub start_normal: Option<[f64; 3]>,
    /// Unit slip of a fault at the start point, world, not restored. `None` for a fold.
    pub slip: Option<[f64; 3]>,
    pub start_weight: f64,
    /// True: remove the median offset of the value rows (OP3).
    pub fit_offset: bool,
}
```

For the new model, `fault_instructions`, `frame_instructions` and
`folded_instructions` make coordinates 1 and 2 as follows. Coordinate 0 does not
change.

- `orthogonal` is empty. `distance` is `Some`, with `start_weight` equal to
  `cpw` and `grid` equal to the support grid (also for a mesh job).
- The tables keep only the value, interface and inequality rows of the recipe
  data. Remove the gradient, normal and tangent rows: `∇T` is not the
  direction. For a fault, use `raw`, not the rows of `geometry_rows`. Do not
  add the "value 0 at the middle node" row.
- `geometry_rows` still gives the points of the support, so the support does
  not change.
- `regularisation[c]` is 0.1 if the recipe has no `regularisation` (OP5).
- `grid_inputs` and `mesh_inputs` get the parameter `allow_empty: bool`. It is
  `true` only for a distance job, and it skips `check_not_empty` and the check
  "no data in the grid".
- Give the warning of OP8 if a listed key is present.

`dependencies` in `build.rs` adds `distance.reference`, as for `Orthogonal`.
`check_jobs` checks the reference in the same way.

### D5. Build of a distance (FR-004 to FR-008, FR-019; S3)

In `frame_direction.rs`:

```rust
/// `rate · t` at world points of the frame space.
pub struct FrameVectors { pub f0: Arc<SupportField>, pub direction: FrameDirection,
                          pub coordinate: usize, pub rate: f64 }
impl VectorEvaluator for FrameVectors { /* direction(∇f0(p)) · rate; NaN if not defined */ }

/// Points on a plane inside the box of `grid`, local frame, at the smallest cell size.
pub fn start_points(grid: &StructuredGrid3D, point: [f64; 3], normal: [f64; 3]) -> Vec<f64>;

/// The prepared rows of one distance job.
pub struct DistanceRows { pub direction: FrameDirection, pub start: Vec<f64>,
                          pub start_point: [f64; 3], pub start_normal: [f64; 3],
                          pub constraint: SupportConstraint }
pub fn distance_rows(work: &ModelSnapshot, job: &Job, d: &Distance, f0: &SupportField) -> Result<DistanceRows, String>;
```

The grid job and the mesh job in `build.rs` use the same steps:

1. Read `f0` from `frames` (own fault) or from `work.features` (fold frame).
2. Restore the start point, the start normal and the axis with one call of
   `restore_on_one_side`. It uses the side of the start point for each later fault
   (0 is the hanging wall) and a tetrahedron of 0.1 of the smallest cell, so a fault
   through the start point does not turn the vectors (end review). The
   tetrahedron ignores the regions of the later fault, and a later fault with
   all its cutters restored uses the element steps (third review). Thus a
   cut fault turns its heading in the same way as its slip row today.
3. Make the `FrameDirection`. If `start_normal` is `None`, use `t2` at the start
   point. If that is NaN, use the mean `t2` at the cell centres. If that is NaN
   too (no direction at any cell), use the restored axis: the distance then has
   no direction rows, the values are finite, and FR-019 gives the warning.
   If `Distance::slip` is given (a fault), restore it with the same call, and
   compute the pitch again: with `n0` from `∇f0` at the restored start point and
   `s` the unit part of the restored axis normal to `n0`,
   `pitch = atan2(slip · s, slip · (s × n0))`. Keep the pitch of the job if one
   of these is not defined. Reason: the restore can shear, so the restored axis
   with the old pitch is not the restored slip if the slip is oblique.
4. `start_points` gives a square lattice on the plane that contains the start
   point. No point in the box gives `NativeBuildError::Invalid` with the reason
   "the start surface does not cross the support".
5. Add the data rows (after the offset of OP3), one `Observation::Value` with the
   value 0 at the start points and weight `start_weight`, and one
   `SupportConstraint::GradientNorm` with `FrameVectors` and weight 1. For P2,
   set `sample_rule` to `gauss4`. The dropped `gradient_norm` rows of a distance
   job are `("distance", n)` in `excluded`.
6. After the solve, subtract the value at the start point from all node values.
   A constant does not change `∇T`. Then `T = 0` at the start point (US4-1).
7. For a fault, `install_member` sets `Fault::direction`. For a fold frame, put
   the direction in `work.frame_directions` under the slot of coordinate 0.

The heading of step 7 is the restored heading of the coordinate 1 job. Keep it
with the solved frame member until `install_member` makes the fault, so the
direction and the rows always agree.

### D6. Users of the direction (FR-010; S4)

- `fault/mod.rs`: `impl Fault { pub fn slip_direction(&self, q: [f64; 3]) -> [f64; 3] }`.
  With a direction: `direction(1, ∇frame[0](q))`. Without: the gradient of
  `frame[1]`, not normalised, as today.
- `fault/restore.rs` Euler loop: use `slip_direction(q)`, and
  `slip_direction(p)` in the fallback for a cut frame (#425). A NaN direction
  must not move the point: the loop today adds a NaN gradient, so stop the loop
  for that point if a `direction` exists and the result is NaN.
- `integrate_cells`: with a direction, `field` is `members[0]`, and `unit(..)`
  becomes `direction.in_frame(field.frame).direction(1, g)`, or `None` if it is
  NaN. `g` is the smoothed gradient of `f0`: the central differences at the nodes
  (one-sided at the border), interpolated in the cell. `cell_gradient` jumps
  at the cell faces and gives an rms of 0.03 on the curved fault with the true
  `f0` (limit 0.01); the smoothed gradient gives 0.003.
- `integrate_tets`: the same with `members[0].node_gradients()` (OP7).
- `model/fold.rs` `deformed_orientation`: if `view.frame_directions` has the slot
  of `fold.frame[0]`, `dy = direction(1, dgx)`. Else the gradient of `f1`.
- `fold_fit/mod.rs` `axis_rotation_angles`: the same rule with `g0` for `g1`.

Without a direction, each function does the same operations as today
(SC-006, SC-009).

### D7. Queries and tip gradient (FR-009, US3; S5)

In `api.rs`, in the public `Model`. `frame` is the name of a fault, a fold frame
or a folded fold frame. The errors are the errors of `evaluate_fault_frame` and
`evaluate_fold_frame`.

```rust
/// Unit direction of coordinate 0, 1 or 2 at 3n world values. NaN where it is not defined.
pub fn evaluate_frame_direction(&self, frame: &str, coordinate: usize, points: &[f64])
    -> Result<Vec<[f64; 3]>, ModelError>;
/// Gradient of the stored coordinate 0, 1 or 2 at 3n world values.
pub fn evaluate_frame_gradient(&self, frame: &str, coordinate: usize, points: &[f64])
    -> Result<Vec<[f64; 3]>, ModelError>;
/// Tip function of a fault and its gradient (Python `evaluate_tip_value`, `evaluate_tip_gradient`).
pub fn evaluate_fault_tip(&self, fault: &str, points: &[f64])
    -> Result<(Vec<f64>, Vec<[f64; 3]>), ModelError>;
```

- Gradient: a fold frame uses `feature_gradients` of the slot. A fault uses the
  field gradient if it has no cutters, else `gradient::feature_gradient` through
  the cutters, with the scale of `evaluate_gradients`. Move that scale to the
  private function `gradient_scale(&self) -> f64`.
- Direction: `FrameDirection::direction` of that gradient of coordinate 0. In the
  old model, the normalised gradient of the coordinate.
- Tip, in `fault/restore.rs`:
  `FaultChain::tip(&self, fault, points, scale) -> (Vec<f64>, Vec<[f64; 3]>)`, a
  port of `FaultSegment._evaluate_tip`. For coordinates 1 and 2 with a tip, the
  part is `1 − |g|` (2 ends) or `1 − e·g` (1 end `e`). The value is the minimum;
  no tip gives infinity and a zero gradient. The values have no region. The
  gradient is the true gradient of the stored coordinate.
- `fault/profile.rs`: `Profile1::tip_ends(&self) -> Vec<f64>`. `SmoothPeak`:
  `[1, −1]`. `Cubic`: each limit at ±1 where the clamped value is 0. `Ones` and
  `Zeros`: empty. `Composite`: `1` of the positive part and `−1` of the negative
  part.

### D8. Frame check (FR-011 to FR-013, US5; S6)

New file `frame_check.rs`:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeFlag { Connected, Unconnected, Closed, Undefined }

#[derive(Debug, Clone, PartialEq)]
pub struct DatumCheck {
    /// The row in the value table of the coordinate.
    pub row: usize,
    pub point: [f64; 3],
    pub value: f64,
    /// Path length to the start surface times the rate. `None`: the path does not reach it.
    pub path_value: Option<f64>,
    pub difference: Option<f64>,
    /// The row of the datum nearest to the streamline of this datum.
    pub partner: Option<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FrameCheck {
    pub frame: String,
    pub coordinate: usize,
    pub nodes: usize,
    pub unconnected: usize,
    pub closed: usize,
    pub undefined: usize,
    pub data_offset: f64,
    /// Largest absolute difference first. Data with no path are last.
    pub data: Vec<DatumCheck>,
    /// One flag for each node of `Distance::grid` in the model box, x fastest.
    pub flags: Vec<NodeFlag>,
}

pub fn flag_nodes(grid: &StructuredGrid3D, t: &(dyn Fn([f64; 3]) -> [f64; 3] + Sync),
                   point: [f64; 3], normal: [f64; 3]) -> Vec<NodeFlag>;
pub fn trace_data(grid: &StructuredGrid3D, t: &(dyn Fn([f64; 3]) -> [f64; 3] + Sync),
                  point: [f64; 3], normal: [f64; 3], values: &[[f64; 4]], rate: f64)
                  -> Vec<DatumCheck>;
```

The check uses the grid of the job for all methods, in the local frame.
`path_value`, `value` and `difference` have the unit of the stored coordinate.

**Upwind pass (`flag_nodes`).** Do it two times: against `t` and along `t`.

1. For each node, evaluate `t` one time. NaN gives `Undefined`.
2. Follow the direction from the node to the first cell face. If the segment
   crosses `Σ`, the node is a seed. If it leaves the box, the node is an exit.
   Else it depends on the 4 nodes of the face with a weight above 1e-9.
   A border node whose segment goes out of the box by less than 0.01 of a cell
   is not an exit: set that component to 0. Solver noise in `t` must not
   disconnect a border. A node on `Σ` that leaves the box is a seed in one of
   the two passes, for the two signs of the normal (`Σ` can be a box face).
   If the segment does not cross `Σ`, use only the face nodes on the same side
   of `Σ` as the end of the segment (all of them if none is on that side).
   A value from the other side gives a false closed loop at an oblique `Σ`.
3. Process the nodes with a queue (Kahn), each node after all of its nodes. A
   seed has the value 1. An exit and an undefined node have the value 0. Another
   node has the mean of its nodes with the bilinear face weights. A node is
   connected if its value is above 0.5, else it is unconnected. The nodes that
   stay in no order are cyclic.

A node is `Closed` if it is connected in both passes, or cyclic in one pass and
not connected in the other. `Σ` is a full plane, so a closed loop crosses it two
times, and `T` is fixed two times. A streamline that crosses `Σ` two times with
no loop has the same defect, and the warning text names both cases. A node that
is connected in one pass is `Connected`. Else it is `Unconnected`.

**Data (`trace_data`).** Trace each datum in both senses with RK4 steps of half
the smallest cell, to a maximum of 4 box diagonals. Take the shorter path that
crosses `Σ`. The partner search follows the full streamline, only for the first
20 entries, so the cost has a limit.

**Use.** `build.rs` runs `trace_data` before the solve (the offset of OP3 needs
it) and puts a `FrameCheck` in the `BuildReport`. `Model::solve` moves it to the
new field `UpdateReport::frames: Vec<FrameCheck>` and adds these warnings. Each
warning names the frame and the coordinate:

- `closed > 0`: the percentage of nodes on closed streamlines or on streamlines
  that cross the start surface two times (US5-3);
- a difference above 0.1 % of the range of the solved values: the number of
  data and the first datum with its value, path value and difference (US5-1);
- `undefined` above 50 % of the nodes (FR-019, US6-5);
- `unconnected > 0`: the count (US5-2).

`report_json.rs` `update_report` adds
`"frames": [{"frame", "coordinate", "nodes", "unconnected", "closed", "undefined", "data_offset", "data": [{"row", "point", "value", "path_value", "difference", "partner"}]}]`.
The flags are not in the JSON.

### D9. Save and load (FR-014, US6; S7)

- `fields_file.rs`: a file with the key `frames` has version 2, and a file
  without it has version 1. The reader accepts the two versions.
- `fields_file.rs`: `SolvedFields::frames: BTreeMap<String, FrameHeading>`, the
  restored heading of each fault and fold frame of the new model. The metadata
  key is `"frames": {"<name>": {"axis": [x, y, z], "pitch": p}}`. Write the key
  only if the map is not empty, so an old-model file does not change. A missing
  key gives an empty map. A value that is not finite is an error.
- `api.rs` `solved_fields` fills the map from `Fault::direction` and
  `ModelSnapshot::frame_directions`.
- `load.rs` `model_from_fields`: with the new model, a fault or a fold frame
  with no entry in `frames` is not loaded and stays stale (OP9). Its dependents
  stay stale by the rules of today. With an entry, make the direction with
  `FrameDirection::new(heading, f0)`.

### D10. Tests, timing and documents (S8)

`tests/common/frames.rs` has the analytic cases of the investigation report:
planar fault, curved fault (cylinder of radius 15, pitch 35°, displacement 3,
20 steps), similar fold, concentric fold and full ring. Each gives `f0`, `t`,
`T`, a recipe text and a function that measures the rate CV along streamlines.
The exact displacement is the exact frame with 2000 steps.

| File and test | Checks |
|---|---|
| `frame_distance.rs::curved_fault_default` | rms displacement error ≤ 0.4 (US1-1, SC-001) |
| `::curved_fault_true_f0` | `f0` from the analytic values; rms ≤ 0.01 (US1-2, SC-001) |
| `::planar_fault_equals_the_old_model` | FDI, PLI and P2; new error ≤ old error + 1e-6; FDI and PLI also difference ≤ 1e-6 (US1-3, SC-004) |
| `::fold_rates` | similar and concentric, 12 points, 5° noise, 3 seeds; CV ≤ 0.07, and ≤ 0.055 with the true `f0` in `fold_rates_true_f0` (US2-1, US2-2, SC-002) |
| `::t2_distance_without_data` | finite `T2`, rate 1, CV ≤ 0.05 (US2-6) |
| `::constant_direction_has_rate_one` | FDI, PLI, P2; rate 1 within 1e-3 (US3-4) |
| `::start_surface_of_a_fault` | centre 1e-6, plane 1 % (US4-1); `T0 = f0` (US4-2) |
| `::start_surface_of_a_fold` | default and recipe `Σ`, planar `f0`, 1e-6 (US6-7, OP4) |
| `::length_unit_does_not_change_the_result` | scale 1 and 1000 (edge case) |
| `::cut_fault_uses_the_restored_heading` | a fault that a younger planar fault displaces (edge case) |
| `frame_direction.rs::direction_is_in_the_level_set` | angle < 1e-6° for each case and support (US1-4, US2-4, US2-5, SC-003) |
| `::fold_axis_uses_t1` | `deformed_orientation` with an exact `t1` (US2-3) |
| `::direction_and_gradient_are_different` | US3-1, median angle > 30° (US3-2) |
| `::tip_gradient` | the tip value and the displacement `D · p'(g1) · ∇g1` agree with finite differences inside a cell, 1e-4 (US3-3) |
| `frame_check.rs::wrong_value_is_first` | errors 0.5 to 2, 20 seeds (US5-1, SC-005) |
| `::unconnected_nodes` | finite `T`, flags and count (US5-2) |
| `::undefined_direction` | NaN direction; more than 50 % gives the warning (US6-5) |
| `::full_ring_gives_a_warning` | US5-3; the similar fold gives no closed node |
| `frame_recipe.rs::old_recipe_uses_the_new_model` | US6-1 |
| `::keys_round_trip` | US6-3 |
| `::invalid_vectors_fail_at_load` | US6-4, FR-018 |
| `::fields_of_the_old_model_are_stale` | OP9; new-model fields load with equal values |
| `frame_timing.rs::frame_times` (`#[ignore]`) | 57×57×57 nodes; check ≤ 10 % of the build (SC-007); new ≤ 1.5 × old (SC-008); median of 5 runs |

SC-006, SC-009 and US6-6: record a baseline on the base commit, then run the
same commands on the branch. Expect 0 new failures:

- `cargo test --release --no-fail-fast` in `packages/loop_model_core` and
  `packages/loop_model_cli`;
- `pytest tests/native tests/native_model tests/native_build tests/native_folds tests/fault_evaluation tests/model_golden`;
- `pytest` and `ruff check LoopStructural packages`.

Documents: a decision "Separate direction and distance for frames (spec 035)"
and a status line in `ROADMAP.md`; the two recipe keys in
`packages/loop_model_core_py/README.md`; `verification.md`; the index. The
decision states that an axis profile supplied for the old coordinate 1 needs a
new fit, because coordinate 1 is now a distance.

## Components and files

Paths of `loop_model_core` start in `packages/loop_model_core/`.

**loop_model_core, new**

- `src/frame_direction.rs` (D2, D4, D5), `src/frame_check.rs` (D8)
- `tests/common/frames.rs`, `tests/frame_distance.rs`,
  `tests/frame_direction.rs`, `tests/frame_check.rs`, `tests/frame_recipe.rs`,
  `tests/frame_timing.rs` (D10)

**loop_model_core, changed**

- `src/lib.rs` (2 modules)
- `src/recipe.rs`, `src/history/mod.rs`, `src/history/resolve.rs`,
  `src/convert.rs` (D1)
- `src/instructions/fault.rs`, `src/instructions/fold.rs`,
  `src/instructions/rows.rs`, `src/instructions/mod.rs` (D3, D4)
- `src/model/mod.rs`, `src/model/build.rs` (D2, D5, D8)
- `src/fault/mod.rs`, `src/fault/restore.rs`, `src/model/fold.rs`,
  `src/fold_fit/mod.rs` (D6)
- `src/api.rs`, `src/fault/profile.rs` (D7, D8), `src/report_json.rs` (D8)
- `src/fields_file.rs`, `src/load.rs` (D9)
- Literals only (D2): `src/api/engine/surfaces.rs`, `src/extents.rs`,
  `src/fault/region.rs`, `src/history/closure.rs`,
  `src/model/constraints.rs`, `src/model/eval.rs`, `src/region_frame.rs`,
  `tests/common/mod.rs`, `tests/fault_gradient.rs`, `tests/fault_restore.rs`,
  `tests/fault_restore_tets.rs`, `tests/fold_build.rs`, `tests/golden_pli.rs`,
  `tests/instructions.rs`, `tests/model_build.rs`, `tests/model_eval.rs`,
  `tests/solved_fields.rs`, `tests/test_interpolator.rs`,
  `tests/unit_lookup.rs`. The compiler finds each one.
- Old-model setting (D1): `tests/common/v3.rs`, and of these files each test that
  builds a fault or a fold frame: `tests/domain_fault.rs`, `tests/edit.rs`,
  `tests/edit_json.rs`, `tests/history_displaces.rs`, `tests/history_edit.rs`,
  `tests/history_relations.rs`, `tests/impact.rs`,
  `tests/instructions_settings.rs`,
  `tests/engine_progress.rs`, `tests/engine_update.rs`,
  `tests/export_surfaces.rs`, `tests/fold_build.rs`, `tests/fold_history.rs`,
  `tests/golden_domain_fault.rs`, `tests/golden_fold.rs`,
  `tests/golden_pli.rs`, `tests/golden_regions.rs`,
  `tests/golden_splay_fault.rs`, `tests/golden_surfaces.rs`,
  `tests/golden_abutting_fault.rs`, `tests/instructions.rs`,
  `tests/instructions_fault.rs`, `tests/instructions_faulted_fault.rs`,
  `tests/instructions_mesh_fault.rs`, `tests/regions.rs`, `tests/save.rs`,
  `tests/solved_fields.rs`, `tests/surface_timing.rs`,
  `tests/surfaces_model.rs`, `tests/unconformity.rs`, `tests/unit_lookup.rs`,
  `tests/update_abutting_fault.rs`, `tests/update_domain_fault.rs`,
  `tests/update_fault.rs`, `tests/update_faulted_fault.rs`,
  `tests/update_fold.rs`, `tests/update_foliation.rs`,
  `tests/update_mesh_fault.rs`, `tests/update_splay_fault.rs`

**loop_model_cli**

- `packages/loop_model_cli/tests/cli.rs` (old-model setting, the `frames` key)

**loop_model_core_py**

- `packages/loop_model_core_py/src/lib.rs` (`None` fields, D2)
- `packages/loop_model_core_py/python/loop_model_core/builder.py` (D1)
- `packages/loop_model_core_py/README.md` (D10)

**Python tests**

- `tests/native/engine_fixtures.py`,
  `tests/native/test_builder_examples_golden.py`,
  `tests/native/test_recipe_builder.py`,
  `tests/native/test_recipe_builder_build.py`,
  `tests/native/test_engine_model.py`, `tests/native/test_engine_edits.py`,
  `tests/native/test_engine_cli.py` (D1)

**Documents**

- `ROADMAP.md`, `specs/README.md`,
  `specs/035-native-frame-direction-distance/verification.md` (new)

## Requirement coverage

| Requirement | Plan part | Test |
|---|---|---|
| FR-001 | D4 | `old_recipe_uses_the_new_model` |
| FR-002 | D2, D3, OP2 | `direction_is_in_the_level_set`, `curved_fault_default` |
| FR-003 | D2 | `direction_is_in_the_level_set` |
| FR-004 | D4, D5 | `fold_rates`, `t2_distance_without_data` |
| FR-005 | D3, OP1 | `constant_direction_has_rate_one` |
| FR-006 | D3, D5 | `start_surface_of_a_fault` |
| FR-007 | D1, D3, OP3, OP4 | `start_surface_of_a_fold` |
| FR-008 | D4 | `start_surface_of_a_fault` |
| FR-009 | D7 | `direction_and_gradient_are_different` |
| FR-010 | D6, D7 | `fold_axis_uses_t1`, `curved_fault_default`, `tip_gradient` |
| FR-011 | D8 | `unconnected_nodes`, `full_ring_gives_a_warning` |
| FR-012 | D8 | `unconnected_nodes` |
| FR-013 | D8 | `wrong_value_is_first` |
| FR-014 | D1, D9 | `keys_round_trip`, `old_recipe_uses_the_new_model` |
| FR-015 | D1, D6 | existing Rust tests with `scalar` |
| FR-016 | D2 (binding) | existing `tests/native_*` |
| FR-017 | D1 | existing parity tests with `scalar` |
| FR-018 | D1 | `invalid_vectors_fail_at_load` |
| FR-019 | D2, D5, D8 | `undefined_direction` |
| SC-001 | D10 | `curved_fault_default`, `curved_fault_true_f0` |
| SC-002 | D10 | `fold_rates`, `fold_rates_true_f0` |
| SC-003 | D10 | `direction_is_in_the_level_set` |
| SC-004 | D10 | `planar_fault_equals_the_old_model` |
| SC-005 | D10 | `wrong_value_is_first` |
| SC-006, SC-009 | D10 | baseline and branch runs |
| SC-007, SC-008 | D10 | `frame_times` |

Gaps and differences from the text of the spec:

- FR-005: a fault stores `T / L` (OP1).
- US6-7: the 1e-6 limit is tested only with a planar `f0` (OP4).
- US3-3: "a finite-difference check of the displacement" is tested as the tip
  value and as the displacement along the profile. The tip gradient itself is
  not a gradient of the displacement.
- The flags of FR-012 are in the `UpdateReport` only. A loaded model has no
  flags until its next build.

## Handover

- `recipe::{FrameModel, StartSurfaceEntry}`; keys `model.frame_model` and
  `settings.start_surface`.
- `frame_direction::{FrameHeading, FrameDirection, Distance}`. A new user of a
  frame direction reads `Fault::slip_direction` or
  `ModelSnapshot::frame_directions`. **It never reads the gradient of
  coordinate 1 or 2 as a direction.**
- `Model::{evaluate_frame_direction, evaluate_frame_gradient, evaluate_fault_tip}`.
- `UpdateReport::frames: Vec<FrameCheck>` and the JSON key `frames`.
- `SolvedFields::frames` and the metadata key `frames`.
- The later Python spec changes FR-016: the binding must then read a heading for
  each fault and fold frame.
