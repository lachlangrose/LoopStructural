# Plan: Intrusions in the Rust engine

**Spec**: [spec.md](spec.md) | **Branch**: `feat/032-native-intrusions` (from
`feat/028-engine-python-object-cli`) | **Date**: 2026-12-20 | **Status**: Planned

## Start condition

- Specs 016 to 028 are built on the base branch. Spec 031 (the recipe
  builder) is a draft that is not built. Stage S6 (the builder method and the
  v2 example) waits for spec 031. Stages S1 to S5 do not need it.
- The spec has no open `[NEEDS CLARIFICATION]` item.

## Open points

Each open point has a recommended default. No task is blocked by an open
point, except OP6 (stage S6 waits for spec 031).

| Id | Question | Default | Affects |
|---|---|---|---|
| OP1 | FR-008 says FDI MUST get a screening weight with default 0. FDI already has `ridge_factor` (a diagonal term `ridge_factor^2 * I` in the normal equations, that is `w0 * r^2`). The model sets it to `1e-8` for each job. | Use `ridge_factor` as the screening weight. No change to the interpolator. The default for the features that build today stays `1e-8` (not 0), so SC-003 holds. Correct the FR-008 text to "FDI MUST accept a screening weight; the default of the other features does not change". | D6, FR-008 |
| OP2 | The frame coordinates 1 and 2. The host gives only coordinate 0. | Coordinates 1 and 2 are straight distances along the frame directions at the shape centre (D4). The thin direction follows the host (curved); the plan directions do not. | D4 |
| OP3 | The host field at the intrusion grid nodes when the faults of the host and of the intrusion differ. | Evaluate the host field with its own restore order at the node position, as for an orthogonal reference of a frame. Correct when the same younger faults act on both (the usual case). | D4 |
| OP4 | The default weights (screening and the 3 anisotropy weights). | Start values `screening = 0.05`, `anisotropy = [0.1, 1.0, 1.0]` (across, along strike, along width). Stage S5 measures them on the synthetic cases and records the result in `measurements.md`; the code default is the measured value. | D6, FR-019 |
| OP5 | The intrusion unit has a value only where `f <= 0`. | (Answered: the second form, `top_closed`; see "Answers".) The intrusion feature gets a cut by itself (`keep: below`, `value: 0`). If the cut slot code rejects a cut by its own feature, add `top_closed: bool` to `Group` instead and close the top boundary at 0. | D7 |
| OP6 | The file of the spec 031 builder and the v2 gallery folder. | Use the files that spec 031 makes. Stage S6 starts after spec 031 is built. | S6 |
| OP7 | The bounds of the `inside` and `outside` inequality rows. The engine rejects an infinite bound (spec 017 D3). | `inside`: `[-D, 0]`; `outside`: `[0, D]`; `D` is the diagonal of the bounding box. | D3 |

## Answers

- 2026-12-20 (orchestrator, by instruction of the session that started the
  build): OP1 to OP7 take the recommended defaults of the table above. OP6:
  stage S6 (T015, T016, T017) and T021 wait for spec 031.
- 2026-12-20 (orchestrator, wave 3 review): OP5 takes its second form. The
  self-cut (`keep: below`, `value: 0`) makes the intrusion field have no value
  outside the intrusion. Spec story 1 scenarios 3 and 4, SC-002 and SC-004
  need a value and a finite gradient at each point in the box. So the
  intrusion feature gets no cut by itself. `Group` gets `top_closed: bool`
  (serde default `false`): when it is true, the unit lookup gives no unit of
  that group for `v >= boundaries[top]` (the top boundary is closed). The
  intrusion group has `top_closed: true` and `boundaries [-inf, 0]`. The
  other groups do not change (SC-003).
- 2026-12-20 (orchestrator, T008): D6 shift. The rows are shifted by the
  shape value interpolated from the grid nodes (the same field that is added
  back to the node values after the solve), not by the exact shape value at
  the row point. The stored field is `I(s_nodes) + r`, so a contact row needs
  `r(p) = -I(s_nodes)(p)`. The exact value gave a mean contact misfit of
  9.3 m on the test sill. Outside the grid the exact value is used. Normal
  rows use the exact shape gradient.
- 2026-12-20 (orchestrator, T008): D4 host evaluation. The host field is
  evaluated as its own stored field at the node and row positions, which are
  already in the restored space of the intrusion. This is OP3 for the usual
  case (the same younger faults act on the host and on the intrusion). A
  fault that is younger than the host and older than the intrusion is not
  restored for the host (a limit, see "Limits").
- 2026-12-20 (orchestrator, T008): the build order. `Feature::build_needs`
  (recipe.rs) gets the intrusion `host`. The intrusion has the default grid of
  a foliation; the tests set `nelements` for a 25 m cell (D10).
- 2026-12-20 (orchestrator, T012): the dyke test uses a thickness of 50 m
  (two cells of the 25 m grid), not 30 m. With 30 m (1.2 cells) the field
  inside the dyke is almost flat: the gradient angle at the centre was 9.2
  degrees (limit 5) and one inside row had f > 0. With 50 m the angle is
  0.09 degrees. A shape part must be about two cells thick (see "Limits").
- 2026-12-20 (orchestrator, after spec 031 merged in 4c192d47): the builder
  method is `add_intrusion` (spec 031 FR-002). Builder:
  `packages/loop_model_core_py/python/loop_model_core/builder.py`. Builder
  tests: `tests/native/`. v2 gallery: `examples/v2/`; the sill example is
  `examples/v2/4_advanced/plot_5_sill_intrusion.py`. No v1 intrusion example
  is on the 031 "no v2 twin" list, so that list does not change.

## Summary

The intrusion is a feature on an FDI grid. Its stored field is the
conceptual shape value plus a solved residual, both at the grid nodes. So
evaluation, gradient, cuts, unit ids, surfaces, the block model, save and
load use the code that exists, with no new field type. The new code is:

1. The recipe types: the intrusion event gets a declared feature, a unit id,
   a colour and a table; a new feature kind `intrusion` with a host, a
   direction, a shape and weights; two new observation kinds.
2. The load checks and the cuts (the intrusion cuts the older groups and
   faults as an erode unconformity does).
3. One new module: the frame at the grid nodes, the two shapes, and the
   shift of the data rows by the shape value.
4. In the grid build: the shift before the solve, the directional
   regularisation along the frame, the screening weight (`ridge_factor`),
   and the shape value added to the node values after the solve.
5. The misfit in the build report, the impact edge from the host, and the
   tests.

The interpolator crate and the common crate do not change.

## Facts confirmed in the code

- `HistoryEvent::Intrusion(IntrusionPlaceholder { name })`
  (`packages/loop_model_core/src/history/mod.rs:66,255`). The update lists
  it in `not_built_events` (`tests/history_relations.rs:394`,
  `tests/observations.rs:642`).
- `UnitDataKind` has `Top, Base, Inside, Orientation, Thickness, Value`
  (`history/mod.rs:176`).
- `recipe::Feature` is a tagged enum (`kind`) with `Foliation`, `Fault`,
  `DomainFault`, `FoldFrame`, `FoldedFoliation`, `FoldedFoldFrame`
  (`recipe.rs:115`). `ScalarSettings` holds `interpolatortype`,
  `nelements`, `buffer`, `regularisation`, `cpw`, `gpw`, `npw`, `ipw`,
  `tpw`, `solver`, `tol` and others (`recipe.rs:1130`).
- `model::build::Inputs` has `directional: Vec<(Vec<f64>, f64)>` (node
  directions, local frame, and a weight) and `ridge_factor: Option<f64>`
  (`model/build.rs:95-98`). The grid build adds each directional entry as
  `SupportConstraint::DirectionalRegularisation` (`model/build.rs:1022`).
  No feature fills `directional` today.
- `FiniteDifferenceInterpolator::ridge_factor` is applied as
  `ridge_factor^2` on the diagonal (`interpolator.rs:838,1971`).
  `add_directional_regularisation` penalises `(v . grad)^2 f` per node
  (`interpolator.rs:1253`).
- `model::Feature { name, field: SupportField, order, regions }` and
  `Group { name, feature, ids, boundaries, path }` (`model/mod.rs`). Unit
  lookup: the youngest group with a value at the point gives the unit; the
  top unit is open above (`model/eval.rs:156`).
- A cut is `CutEntry { feature, keep, value }` (`recipe.rs:371`). The
  regions of a feature come from its cuts as `Region::Unconformity`
  (`extents.rs:76`). An erode contact cuts each older group function and
  each older fault (or the faults of its `truncates` list) with
  `Keep::Below` of the younger group (`history/resolve.rs:1660-1705`).
- Old Python API: `create_and_add_intrusion(intrusion_name,
  intrusion_frame_name, *, intrusion_frame_parameters,
  intrusion_lateral_extent_model, intrusion_vertical_extent_model,
  geometric_scaling_parameters, **kwargs)`
  (`LoopStructural/modelling/core/geological_model.py:944`).

## Technical context

- Rust 2021, crate `loop-model-core` only. No new dependency.
- Tests: `cargo test --release` in `packages/loop_model_core`
  (constitution build commands for the Rust packages).
- Python: only stage S6 (the spec 031 builder) and the gallery.

## Constitution check

| Rule | Result | Note |
|---|---|---|
| `ROADMAP.md` is the architecture reference | Pass | S7 adds the Stage 6 decision. |
| Independently testable, reversible stages | Pass | S1 to S7; recipes with no intrusion do not change (SC-003). |
| Public `GeologicalModel` API | Pass | No change (FR-017). |
| QGIS plugin separate | Not applicable | |
| Specs under `specs/NNN-name/` | Pass | |
| Release-please paths | Not applicable | No new package. |
| Code conventions (ruff, numpy docstrings, type hints) | Pass | S6 Python code follows them. |

## Design decisions

### Stage order

| Stage | Content | Needs |
|---|---|---|
| S1 | Recipe types, load checks, observation kinds | — |
| S2 | Shapes and frame module (pure functions, unit tests) | — |
| S3 | Build: job, shift, regularisation, node values, misfit | S1, S2 |
| S4 | Cuts, unit, faults, domain lists, impact | S3 |
| S5 | Synthetic tests, default weights, surfaces | S4 |
| S6 | Spec 031 builder method, v2 example | S5, spec 031 built |
| S7 | ROADMAP, index, spec 020 note | S5 |

### D1. Recipe types (FR-001, FR-004, FR-005, FR-018, FR-020; S1)

In `history/mod.rs`, replace `IntrusionPlaceholder` with:

```rust
/// An intrusion event. With no `feature` it is a placeholder, as before.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IntrusionEvent {
    /// The name of the event. It is also the name of the intrusion unit.
    pub name: String,
    /// The name of a declared intrusion feature. None: a placeholder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feature: Option<String>,
    /// The unit id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<i64>,
    /// The colour.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colour: Option<Colour>,
    /// The table of the unit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data_source: Option<DataSource>,
    /// The faults that the intrusion cuts. None: each older fault (FR-010).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub truncates: Option<Vec<String>>,
}
```

`HistoryEvent::Intrusion(IntrusionEvent)`. A recipe with
`{kind: intrusion, name: x}` loads as before (a placeholder).

Add to `UnitDataKind`: `Contact` (a point on the intrusion margin) and
`Outside` (a point outside the intrusion).

In `recipe.rs`, add `Feature::Intrusion(Box<IntrusionEntry>)`:

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IntrusionEntry {
    pub name: String,
    /// An older feature with a gradient: a group function or a fault.
    pub host: String,
    /// World direction of frame coordinate 1 before it is made orthogonal.
    pub direction: [f64; 3],
    pub shape: IntrusionShape,
    /// The younger faults that displace the intrusion (as for a foliation).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub faults: Option<Vec<String>>,
    /// The cuts (filled by the history, as for the other features).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cut_by: Option<Vec<CutEntry>>,
    /// Screening weight of the residual (FDI ridge factor). None: default (OP4).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub screening: Option<f64>,
    /// Directional regularisation weights along coordinates 0, 1, 2. None: default (OP4).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anisotropy: Option<[f64; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub settings: Option<ScalarSettings>,
}

/// World units. Coordinate 0 is across the host layering (D4).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum IntrusionShape {
    /// Elliptical plan, constant thickness. Full extents along 1, 2 and 0.
    Tabular { centre: [f64; 3], length: f64, width: f64, thickness: f64 },
    /// Radii along coordinates 0, 1 and 2.
    Ellipsoid { centre: [f64; 3], radii: [f64; 3] },
}
```

Every place that matches `HistoryEvent::Intrusion(_)` or `Feature` must
handle the new variants: `history/resolve.rs`, `history_edit.rs`,
`relations.rs`, `api.rs`, `instructions/*` (the `match` on `Feature`), and
the 4 tests that name `IntrusionPlaceholder`.

### D2. Load checks (FR-009, FR-018, edge cases; S1)

In `history/resolve.rs`, for each `IntrusionEvent` with a `feature`:

- The feature is a declared `Feature::Intrusion`; else a recipe error that
  names the event and the feature.
- `host` names the function of a group whose units are all older than the
  event, or a fault event older than the event. Else an error that names the
  intrusion and the host.
- `direction` is finite and its norm is above `1e-12`.
- Shape values are finite and above 0; `centre` is finite.
- `settings.interpolatortype` is `None` or `FDI`. Else the existing
  unsupported-method error of the settings check (spec 013 FR-015) with the
  intrusion name and the method.
- `screening` is finite and `>= 0`; each `anisotropy` value is finite and
  `>= 0`.
- A row of kind `contact` or `outside` on a unit that is not an intrusion
  unit gives a recipe error that names the row and the unit.
- The intrusion event is a structural event: the levels code (`find_levels`)
  already takes it.

### D3. Rows (FR-005, OP7; S1)

In `observations.rs`, the rows of an intrusion unit become the data of the
intrusion feature:

| Kind | Table | Row |
|---|---|---|
| `contact` | `value` | `x y z 0 w` |
| `inside` | `inequality` | `x y z -D 0` |
| `outside` | `inequality` | `x y z 0 D` |
| `orientation` | `normal` | `x y z nx ny nz w` |
| other kinds | excluded | reason "not a kind of an intrusion unit" |

`D` is the diagonal of the bounding box. If the table has a column
`intrusion_contact_type`, `intrusion_side` or `intrusion_anisotropy`, the
conversion gives one warning that names the columns. No contact row: load
error that names the intrusion.

### D4. Frame (FR-002, FR-003, OP2, OP3; S2)

New module `packages/loop_model_core/src/intrusion.rs` (`pub(crate) mod
intrusion;` in `lib.rs`):

```rust
/// Frame directions at each node, world frame.
pub(crate) struct NodeFrame {
    pub e: [Vec<[f64; 3]>; 3],
    /// Nodes that took the frame of the nearest good node.
    pub filled: usize,
}

/// The frame at the centre and the scale of the host field.
pub(crate) struct CentreFrame {
    pub centre: [f64; 3],
    pub e: [[f64; 3]; 3],
    pub host_value: f64,
    pub host_norm: f64,
}

pub(crate) fn node_frame(
    grads: &[[f64; 3]], nodes: &[[f64; 3]], direction: [f64; 3],
) -> Result<NodeFrame, String>;

pub(crate) fn centre_frame(
    value: f64, grad: [f64; 3], centre: [f64; 3], direction: [f64; 3],
) -> Result<CentreFrame, String>;

/// Frame coordinates (world distance) of a point.
pub(crate) fn coords(cf: &CentreFrame, p: [f64; 3], host_value: f64) -> [f64; 3];
```

- `e0 = g / |g|`; `e1 = d - (d . e0) e0`, normalised; `e2 = e0 x e1`.
- A node is bad if `g` is not finite, `|g| < 1e-12`, or `|e1|` before
  normalisation is below `1e-6 |d|`. A bad node takes the frame of the
  nearest good node (brute force over the good nodes in grid index order,
  with the `fault::nearest` helper if its signature fits). All nodes bad, or
  a bad centre: an error that names the intrusion.
- `coords`: `c0 = (h(p) - h_c) / |g_c|`, `c1 = (p - centre) . e1_c`,
  `c2 = (p - centre) . e2_c`. A code comment states the shortcut of OP2.
- The host value and gradient come from the host model feature, evaluated
  with its own restore order (OP3), through the existing evaluation of
  `model::Feature`.

### D5. Shapes (FR-004; S2)

In `intrusion.rs`:

```rust
/// Below 0 inside, above 0 outside; roughly a distance in world units.
pub(crate) fn shape_value(shape: &IntrusionShape, c: [f64; 3]) -> f64;
```

- Tabular, with `L = length/2`, `W = width/2`, `T = thickness/2`,
  `rho = sqrt((c1/L)^2 + (c2/W)^2)`:
  `max(|c0| - T, (rho - 1) * min(L, W))`.
- Ellipsoid with radii `a, b, c` (along 0, 1, 2):
  `(sqrt((c0/a)^2 + (c1/b)^2 + (c2/c)^2) - 1) * min(a, b, c)`.
- Gradient of the shape value at a point (for orientation rows): central
  difference in world coordinates with step `1e-3` of the smallest grid
  step.

Unit tests: the sign at the centre and at points just outside each face,
and `|value| <= 1e-9` on the margin.

### D6. Build (FR-006, FR-007, FR-019, FR-020, OP1, OP4; S3)

- `instructions`: a `Feature::Intrusion` makes one FDI grid `Job` (as a
  foliation, with the same grid, buffer and data path). Add
  `pub intrusion: Option<IntrusionJob>` to `model::build::Job`:

  ```rust
  #[derive(Debug, Clone)]
  pub struct IntrusionJob {
      /// Model feature index of the host.
      pub host: usize,
      pub direction: [f64; 3],
      pub shape: IntrusionShape,
      pub anisotropy: [f64; 3],
  }
  ```

  `inputs.ridge_factor = Some(screening)`. Defaults: OP4.
- In the grid build, before the solve, when `job.intrusion` is set:
  1. Evaluate the host value and gradient at the grid nodes (world
     positions) and at the shape centre. Make `NodeFrame` and `CentreFrame`.
  2. For each data row at point `p`, with `s = shape_value(coords(p))`:
     value rows `v -= s`; inequality rows `lower -= s`, `upper -= s`;
     normal rows `n := |grad s| * n_unit - grad s`.
  3. Push to `inputs.directional` three entries: `(e_k at nodes in the
     local frame, anisotropy[k])` for `k = 0, 1, 2`.
- After the solve: node value `+= shape_value(coords(node))`. The stored
  field is a plain `GridField`, so value, gradient (FR-006), save and load
  do not change.
- The build report of the feature gets `largest_contact_misfit: f64` (the
  largest `|f|` at the contact rows after the build) and, when
  `filled > 0`, a warning with the count (FR-014, edge cases). Add the field
  to `report_json.rs`.
- The update no longer lists an intrusion with a `feature` in
  `not_built_events`. A placeholder stays there.

### D7. Cut, unit, faults (FR-010, FR-011, FR-021, OP5; S4)

In `history/resolve.rs`:

- For each intrusion event with a `feature` at position `pos`, the
  intrusion acts as an erode contact:
  - each group whose last unit is before `pos` and on the path of `pos`
    gets `CutEntry { feature: <intrusion feature>, keep: Above, value: 0.0 }`;
  - each fault event before `pos` gets the same cut, or only the faults of
    `truncates` when the list is given.
- The intrusion feature gets the faults list of a feature at `pos` (the
  younger fault events on its path, or its own `faults` list), as a group
  function does (FR-011).
- The intrusion makes a `Group { name, feature: Some(i), ids: [id],
  boundaries: [f64::NEG_INFINITY, 0.0], path }`, placed at `pos` in the
  group order, with `top_closed: true` (OP5 answer, see "Answers"): the
  unit lookup gives the intrusion id only where `f <= 0`. The feature gets no
  cut by itself, so it has a value at each point of the box.
- Domain fault lists: an intrusion name already resolves as an older event
  (spec 026). The intrusion group gets the path of `pos`.

### D8. Impact (FR-012; S4)

In `impact.rs`: an edit of the host solves the intrusion again. An edit of
the intrusion data, shape, direction or weights solves only the intrusion.
The cut of the older features changes only their regions (no solve,
spec 016).

### D9. Surfaces and block model (FR-013; S5)

No code change: the intrusion group gives the unit ids and the boundary 0
surface through the spec 027 code. S5 adds tests.

### D10. Tests and default weights (SC-001 to SC-004; S5)

New test file `packages/loop_model_core/tests/intrusion.rs`:

- Box `[0, 1000]^3`, `nsteps [40, 40, 40]` (cell 25 m). Flat foliation
  (normal `+z`).
- Tabular sill: centre `(500, 500, 500)`, length 600, width 400,
  thickness 50, direction `(1, 0, 0)`. 200 contact rows sampled on the
  shape margin; 20 inside, 20 outside.
- Ellipsoid: centre `(500, 500, 500)`, radii `[150, 300, 200]`.
- Dyke: a fault with normal `+x` as host, tabular shape.
- Faulted: the sill and a younger fault with 100 m displacement through
  `x = 600`.
- Checks: SC-001 (mean `|f|` at contacts `<= 2.5`), SC-002 (the 0
  isosurface of the spec 027 kernel has 0 boundary edges at more than one
  cell from the box faces), SC-004 (finite gradient at 10 000 random
  points), scenario 12 (thickness at the centre `50 +- 2.5`), scenario 11
  (the fault has no value inside), unit ids and the block model (scenario
  8), the report misfit (scenario 9), the edit impact (scenario 7), and the
  errors of D2.
- A sparse case (20 contact rows) runs the weight scan of OP4:
  `screening` in `{0.005, 0.01, 0.02, 0.05, 0.1, 0.2}` and anisotropy
  across in `{0.01, 0.1, 1}`. Pick the smallest screening that gives
  SC-001 and SC-002 in all cases. Record the table in
  `specs/032-native-intrusions/measurements.md`.
- SC-003: the existing test suite and golden cases pass with no change of
  values.
- A 1,000,000 contact row case marked `#[ignore]` (run by hand), which
  checks that all rows reach the job.

### D11. Spec 031 builder and gallery (FR-015, FR-016, SC-005, OP6; S6)

- Builder method (named by spec 031 FR-002, `add_` and the v1 noun;
  answer of 2026-12-20): `loop_model_core.RecipeBuilder.add_intrusion` in
  `packages/loop_model_core_py/python/loop_model_core/builder.py`:
  `add_intrusion(self, name, host, direction, shape, *,
  feature_name=None, colour=None, id=None, data=None, faults=None,
  truncates=None, screening=None, anisotropy=None, **settings)`.
  `shape` is a mapping in the recipe form (`{"type": "tabular", ...}`). The
  feature name defaults to `name + "_feature"`. The method adds the feature
  and the event in call order (spec 031 FR-004).
- It rejects `intrusion_frame_name`, `intrusion_frame_parameters`,
  `intrusion_lateral_extent_model`, `intrusion_vertical_extent_model` and
  `geometric_scaling_parameters` with the spec 031 error that names the
  argument.
- Test: the builder model equals the recipe mapping model (SC-005).
- Gallery: one v2 example, `examples/v2/4_advanced/plot_5_sill_intrusion.py`,
  a sill in a layered model with the
  `tabular_intrusion` data set rows mapped to the new kinds.

### D12. Documents (S7)

- `ROADMAP.md` Stage 6: the decision of spec 032 (engine intrusions replace
  Phase D of `INTRUSIONS.md` on the engine path; Python path unchanged).
- `specs/README.md` row.
- Spec 020: the intrusion event is built, and `contact` and `outside` are
  new observation kinds. Use the spec-cascade skill.

## Files

**`packages/loop_model_core`** (Rust)

- `src/history/mod.rs` — `IntrusionEvent`, `UnitDataKind::{Contact, Outside}`.
- `src/recipe.rs` — `Feature::Intrusion`, `IntrusionEntry`, `IntrusionShape`.
- `src/history/resolve.rs` — checks, cuts, faults list, intrusion group.
- `src/history_edit.rs`, `src/relations.rs`, `src/api.rs` — new variant.
- `src/observations.rs` — rows of D3, old-column warning.
- `src/intrusion.rs` (new), `src/lib.rs` — frame and shapes.
- `src/instructions/mod.rs`, `src/instructions/settings.rs` — intrusion job, FDI-only check.
- `src/model/build.rs` — `IntrusionJob`, shift, directional, node values, misfit.
- `src/report_json.rs` — `largest_contact_misfit`.
- `src/impact.rs` — host edge.
- `tests/intrusion.rs` (new).
- `tests/history_edit.rs`, `tests/history_read.rs`, `tests/history_relations.rs`,
  `tests/relations.rs`, `tests/observations.rs` — new type name; placeholders
  still not built.

**Python and gallery (S6, after spec 031)**

- `packages/loop_model_core_py/python/loop_model_core/builder.py` and
  `tests/native/test_builder_intrusion.py`.
- `examples/v2/4_advanced/plot_5_sill_intrusion.py` and
  `tests/native/test_v2_intrusion_example.py`.

**Documents**

- `specs/032-native-intrusions/measurements.md` (new, S5).
- `ROADMAP.md`, `specs/README.md`, `specs/020-geological-history/spec.md` (S7).

## Tests that change

- The 4 tests that name `IntrusionPlaceholder` use `IntrusionEvent` with
  `feature: None`. Their checks do not change.

## Requirement coverage

| Requirement | Plan |
|---|---|
| FR-001 | D1, D6 (not built list), D10 |
| FR-002 | D4 |
| FR-003 | D2 (host check), D10 (dyke) |
| FR-004 | D1, D5, D4 (world distance) |
| FR-005 | D1, D3 |
| FR-006 | D6 |
| FR-007 | D6 |
| FR-008 | OP1 (existing `ridge_factor`) |
| FR-009 | D2 |
| FR-010 | D7 |
| FR-011 | D7, D10 (faulted) |
| FR-012 | D8, D10 |
| FR-013 | D9, D10 |
| FR-014 | D6 |
| FR-015 | D11 |
| FR-016 | D11 |
| FR-017 | Technical context (no Python model change), SC-003 |
| FR-018 | D2 |
| FR-019 | D6, D10 (OP4) |
| FR-020 | D1 (`screening`, `anisotropy`) |
| FR-021 | D7 |
| SC-001 | D10 |
| SC-002 | D10 |
| SC-003 | D10, OP1 |
| SC-004 | D10 |
| SC-005 | D11 |
| SC-006 | No limit; D10 records the time |

No gap. FR-008 depends on the answer to OP1 (a spec text correction).

## Limits

- Frame coordinates 1 and 2 are straight at the centre (OP2). A long sill
  in strongly folded layers keeps a straight plan.
- The shape is sampled at the grid nodes: a shape part thinner than about
  two cells is not resolved well (T012: a 30 m dyke on a 25 m grid fails
  the gradient check; 50 m passes).
- FDI only.
- The host field at the intrusion nodes ignores a fault that is younger than
  the host and older than the intrusion (D4 answer).

## Handover

- `HistoryEvent::Intrusion(IntrusionEvent)` with `feature: Option<String>`.
- `recipe::Feature::Intrusion(IntrusionEntry)` and `IntrusionShape`
  (`tabular`, `ellipsoid`).
- `UnitDataKind::Contact`, `UnitDataKind::Outside`.
- Build report field `largest_contact_misfit`.
- A later spec that adds shapes adds a variant to `IntrusionShape` and an
  arm to `shape_value`. A later spec for PLI or P2 maps the shift and the
  node values to mesh nodes.
