# Implementation plan: Build splay faults in the Rust engine

**Feature**: `024-native-splay-fault` | **Date**: 2026-12-16 | **Spec**: [spec.md](spec.md)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Start condition

Spec 023 is built on `feat/023-native-abutting-fault` (final commit `14498c65`).
Spec 029 is in build on `feat/029-pli-orthogonal-weight`, made from that commit.
This plan is made against the code of `feat/023-native-abutting-fault`
(read-only worktree `LoopStructural-rs-023`) and the plan of spec 029. The build
branch is `feat/024-native-splay-fault`, made from `feat/029-pli-orthogonal-weight`
after spec 029 is built. Line numbers below are those of the 023 branch.

Spec 029 check (its `plan.md`, OP4 and Handover, and its diff up to `a640e964`):
029 changes the weights of the PLI and P2 element and face rows, adds
`element_weighted` to `Observation::Tangent`, and removes `scaled_stop`.
`SupportConstraint::FixedValues` rows (the splay rows) do not change. So this
spec adds no weight rule. The only shared place is `ModelSnapshot::build_mesh_job`
(`model/build.rs`): 029 adds `element_weighted: true` in the orthogonal loop, and
this spec adds a loop after it (D4). This is a text merge only.

The spec has no open `[NEEDS CLARIFICATION]` item. The clarifications of
2026-12-16 (FR-014 error, one golden case, no displacement change at the
junction, build after 029) are not open points here.

## Open points

| Id | Question | Recommended default | Blocks |
|---|---|---|---|
| OP1 | The spec edge case says the region uses the **restored** value-0 points of a splay that a third fault displaces, "as in Python". Python `default_splay_region` and `_native_build._equality` read `builders[0].data`. That table is not restored: `add_data_to_interpolator` restores a copy. Which points? | Copy Python (FR-002): the value-0 rows of coordinate 0 as given, not restored (D2). The main fault is read through its own cutters, as Python `splay[2].evaluate_value`. The maintainer corrects the edge case text of the spec in a later spec edit (this plan does not change spec.md). | none (the default applies) |
| OP2 | Where does the report give the count of FR-006 (region nodes with no row)? | In `SolveReport::dropped` of the job `<splay>__0`, as `DroppedCount { constraint: "equality", count }`. `Model::solve` copies each `BuildReport::excluded` item there (D5). With 2 main faults, the count is the sum. | none |
| OP3 | FR-009 item 2: a displacement, profile or steps edit of the main fault gives it `ExtentOnly`, and today the `Splay` arm of `propagate` gives the splay `NewSolve` for any effect. A cut of the main fault also gives `ExtentOnly`, but must solve the splay again (FR-009 item 1). How does the impact tell the 2 cases apart? | `propagate` gets the set of faults whose direct effect comes only from `FaultDisplacement`, `FaultProfile` or `FaultSteps` (D6). The `Splay` arm ignores a main fault that is in that set and has only `ExtentOnly`. A main fault that a relation raises (cut, region, abut) leaves the set. Result: the edit of the displacement of a fault that the main fault abuts (023 OP4) still solves the splay again. Record it in the limits. | none |
| OP4 | A main fault that is blocked blocks the splay (edge case). Does the report give a reason text, as `abut_block_reasons` (spec 023)? | No new text. The splay is in `not_built_events`, as each blocked fault. The spec has no requirement for a text. | none |
| OP5 | The load of a splay whose main fault is not loaded. | The splay stays stale, as an abutting fault (spec 023 D8). So the next update solves the main fault and then the splay. | none |
| OP6 | The edge case "region with all the nodes or none: the report gives the number of rows". No FR asks for it, and no report has a row count. | No row count. The test of this edge case checks the count of `dropped` and the values of SC-009. Record it as a gap. | none |

## Answers

<!-- The maintainer writes the answers to OP1 to OP6 here. -->

- OP1 (2026-12-16): copy Python. The value-0 points as given, not restored.
  The spec edge case is corrected.
- OP2 to OP5 (2026-12-16): the defaults apply.
- OP6 (2026-12-16): no row count. The spec edge case now asks only for the
  FR-006 count of region nodes with no row.

## Summary

Stage S1 removes `splays` from the blocked rule, and blocks a splay whose main
fault is blocked. Stage S2 makes the splay rows: `fault_instructions` puts one
`Equality` entry for each main fault on the job of coordinate 0, with the scale
of Python, the weight 100 and the value-0 points; a missing major axis is an
error. Stage S3 uses the entries in the build: the grid path already does; the
mesh path gets the same loop; the warning names the splay and the main fault;
the count of nodes with no row goes into the report. Stage S4 changes the impact
so that a displacement edit of the main fault does not solve the splay. Stage S5
loads a splay from the solved fields. Stage S6 makes the Python references of
`an_fault_splay` and compares.

The region, the junction value and the rows already exist (spec 010:
`model::constraints::splay_constraint`, `SupportConstraint::FixedValues` in the
FDI, PLI and P2 methods). The order of the solves (main fault first) and the
restore order (splay first) already exist (`build_needs`, `fault_closure`). So
the new code is the wiring.

## Facts confirmed in the code

Paths are under `packages/loop_model_core/src/` unless the path has a package
name.

- `model/build.rs:126` `pub struct Equality { host: usize, scale: f64, weight:
  f64, surface_points: Vec<[f64; 3]> }` (world points). `Job::equality:
  Vec<Equality>`. `dependencies` and `check_jobs` read `equality.host`.
- Grid path (`build_features`, about line 1150): for each entry,
  `splay_constraint(&work, e)` gives `Some(SupportConstraint::FixedValues)` or a
  warning "Not adding splay, cannot identify splay overlap region for {job.name}".
  After the solve, the first `rep.dropped` item with `constraint ==
  "fixed_values"` goes into `excluded` as `("equality", n)`.
- Mesh path (`build_mesh_job`, line 740): no loop on `job.equality`. The only
  support constraints are the fold constraints. The `rep.dropped` loop skips
  `"fixed_values"`.
- `model/constraints.rs:224` `splay_constraint`: the value-0 point nearest to
  the main surface (`|coordinate 0|`, NaN skipped) gives the junction value
  `iv` (coordinate 2); the median of the finite coordinate-2 values gives the
  side; `med == iv`, no point, or `iv` NaN gives `None`. The region is
  `e < iv` (median above `iv`) or `e > iv`. `HostValues` reads
  `chain.frame_value(host, c, p, Free, not restored)`, so through the cutters
  and regions of the main fault and through `FieldEval` (grid or mesh). This is
  Python `default_splay_region` (`_fault_builder.py:759`).
- `loop_interpolation_core`: `FixedValues` is supported by the FDI method
  (`fdi_method.rs:191`, at the grid nodes) and the mesh method
  (`mesh_method/support.rs:88`, at all mesh nodes, P2 edge nodes too). A node
  with a reference value that is not finite has no row and is counted in
  `drop_report("fixed_values", n)`.
- `instructions/fault.rs:660` `fault_instructions(def, fault, index, faults)`
  makes the 3 jobs with `equality: Vec::new()` (line 971). `data` (after
  `geometry_rows`) holds the world rows of all coordinates. `fault_geometry`
  gives `major_axis: Option<f64>` (`None` = raw data fallback).
- Callers of `fault_instructions`: `api.rs:808` (`Model::fault_instructions`)
  and `api.rs:1410` (`build_native`). No test calls it.
- `instructions/mod.rs:126` `blocked_features`: `own` of a fault is
  `regions` or `splays` not empty; "both ends" blocks the faults that `splays`
  and `regions` name. The propagation loop follows cuts, `faults` lists and
  `abuts`.
- `api.rs:154` `build_needs` puts each name of `splays` before the fault, so
  `self.order` builds the main fault first (FR-004). `history/closure.rs:67`
  restores a splay before its main fault (FR-007). `level_warnings` and the
  level check of spec 020 treat `splays` as a stated relation.
- `impact.rs:52` `Relationship::Splay` arm: any effect of the main fault gives
  the splay `NewSolve`. `edit.rs` add and remove of a splay give the splay
  `NewSolve` (FR-009 item 4). `split` keeps `splays` in the core part, so a
  history change of `splays` gives `NewSolve`. `edit.rs:139-151`:
  `FaultDisplacement`, `FaultProfile`, `FaultSteps` give `ExtentOnly`.
- `api.rs:548` is the only call of `propagate`. `api.rs:1257` `Model::solve`
  sets `SolveReport::dropped` to empty and drops `BuildReport::excluded`.
- `load.rs:540` `simple = none(&e.regions) && none(&e.splays)`; abutted faults
  must be loaded first (`abuts_loaded`).
- `_native_build.py:178` `_equality`: `host`, `scale`, `weight =
  EQUALITY_WEIGHT` (100.0, `_discrete_interpolator.py:36`), `surface_points` =
  rows of `builder.data` with `val == 0`. `tests/native/make_instruction_fixtures.py`
  `_fault_reference` writes no equality entry today.
- Golden case `an_fault_splay` (`tests/model_golden/cases/`): `fault_a` (main,
  major axis 1000), `fault_b` (splay, major axis 800, `splays: [fault_a]`),
  `strati` with `faults: [fault_b, fault_a]`. `reference.npz` has `ids`,
  `nan::*`, `surface::*`, `displacement::fault_a` and `::fault_b` (4000 points).
  The checks `splay_trace_700` and `_800` are in `analytic.py:534`.
- Tests that use a splay only to get a blocked fault: `tests/update_fault.rs`
  (about 668, 2418), `tests/instructions.rs` (745, 802, 833),
  `tests/solved_fields.rs` (924, `LINKED_FAULT`), `tests/update_foliation.rs`
  (239), `tests/unconformity.rs` (557, 613), `tests/update_faulted_fault.rs`
  (342, 379-381), `tests/update_abutting_fault.rs` (299-345), and the unit test
  `abut_recipe` in `instructions/mod.rs` (425-453).

## Technical context

- Rust 2021. Crate `loop_model_core` (feature `recipe`). Python test helpers
  only in `tests/native/`.
- No new dependency. The recipe, history and `.fields.npz` formats do not
  change. No Python production code changes. No change in
  `loop_interpolation_core` or `loop_common_core`.
- Run the commands of `.dev-tools/project.json`, one cargo command at a time.

## Constitution check

| Rule | Status |
|---|---|
| Test: `pytest` | Met. The fixture script change is run once; `tests/model_golden` does not change. |
| Format: `black .` | Met for `make_instruction_fixtures.py`. |
| Lint: `ruff check LoopStructural packages` | Met. No production Python changes. |
| Merge gate | Met: `pytest` and `ruff` before merge. |
| Numpy docstrings, type hints, py39 | Met in the new Python function. |
| `ROADMAP.md` is the source of truth | Record step 7 as built and the changed impact row (S6 task). |
| Independent, reversible stages | Met: S1 to S6 below. |
| `GeologicalModel` API boundary | Met: no change. |
| QGIS plugin separate | Not affected. |
| Specs under `specs/NNN-name/` | Met. |
| release-please per path | 1 Rust package changes (`loop_model_core`). One commit scope. |
| Amendments by pull request | No amendment. |
| VII smallest change | Met: reuses `Equality`, `splay_constraint`, `FixedValues`, the 023 patterns for blocked rule, impact and load. One new field, one new function, one new parameter. |

## Design decisions

### Stage order

| Stage | Content | Test on its own | Needs |
|---|---|---|---|
| S1 | Blocked rule (D1) | FR-003 tests; changed blocked-link tests | none |
| S2 | Splay entries in the instructions (D2, D3) | US1 scenario 6, FR-014 | S1 |
| S3 | Build: mesh loop, warning, count (D4, D5) | US1, US2, US4, SC-006, SC-009 (stated) | S2 |
| S4 | Impact (D6) | SC-005 | S3 |
| S5 | Load (D7) | SC-007 | S3 |
| S6 | Python references (D8) | SC-001 to SC-004, SC-008, SC-009 (golden) | S3 |

### D1. Blocked rule (FR-003; S1)

`instructions/mod.rs`, `blocked_features`:

- `own` of a fault: `!regions.is_empty()` only.
- "Both ends": the faults that `regions` names only (remove `named`).
- Propagation loop: a fault is also blocked if a name of its `splays` is
  blocked (beside `abuts_blocked`).
- Doc comment: "A fault is blocked if it has `regions`, ... A fault is also
  blocked if a fault of its `faults` list, a fault that its `abuts` names, or a
  main fault of its `splays` is blocked."

The unit test `abut_recipe` (`instructions/mod.rs`) and each test of the facts
list change `"splays": ["g"]` to `"regions": [{"kind": "positive", "feature":
"g"}]`, with the same expectations (a fault with a `regions` entry and the fault
that it names are blocked). Test names that say "splay" change to "region". In
`tests/update_abutting_fault.rs`: `s3_a_splay_stays_blocked` is removed (S3 has
the positive case), and `s3_an_abut_on_a_blocked_fault_blocks_the_abutting_fault`
uses a `regions` entry on B. In `tests/update_faulted_fault.rs`:
`s3_a_faulted_fault_that_splays_stays_blocked` changes to
`s3_a_faulted_fault_with_a_region_stays_blocked`. If a changed recipe does not
load because of a level rule of `regions`, put the named fault at the earlier
level and report it.

### D2. Splay entries in the instructions (FR-001, FR-013, FR-014; S2; OP1)

`model/build.rs`, `Equality` gets one field:

```rust
/// The name of the main fault, for the warning of a splay with no region.
pub host_name: String,
```

The 3 `Equality` literals of `tests/model_build.rs` (about 566, 598, 838) get
`host_name: "host".into()`.

`instructions/fault.rs`, `fault_instructions` gets a new last parameter
`hosts: &HashMap<String, usize>` (the chain index of each built fault). After
`data` and `geometry` are known, for each name `m` of `entry.splays` in list
order:

1. `index = hosts.get(m)`. None: `ModelError::Instructions { feature: fault,
   reason: format!("fault {m} is not built; call update") }`.
2. `main = fault_geometry(def, e)?.0`, where `e` is the `Feature::Fault` named
   `m` in `model.features` (a name that is not a fault cannot pass the load).
3. If `geometry.major_axis` or `main.major_axis` is `None`:
   `ModelError::Instructions { feature: fault, reason: format!("the splay fault
   {fault} or its main fault {m} has no major axis") }` (FR-014).
4. `Equality { host: index, host_name: m, scale: main_major / splay_major,
   weight: 100.0, surface_points }`. `surface_points`: the rows of `data` with
   `coord == 0`, `val == 0` and finite `X`, `Y`, `Z`, in row order, world
   coordinates, not restored (OP1; Python `builders[0].data`).

The entries go on `jobs[0].equality`. Jobs 1 and 2 keep `Vec::new()`. The
weight 100 is a private `const SPLAY_WEIGHT: f64 = 100.0;` with the comment
"Python `EQUALITY_WEIGHT`".

### D3. Callers (FR-001; S2)

`api.rs`:

- `build_native` (line 1410): pass `fault_indices` (the map of this update; the
  main fault is in it, because `self.order` builds it first and a blocked main
  fault blocks the splay).
- `Model::fault_instructions` (line 808): pass `&hosts`, where `hosts` is
  `self.fault_indices` without the names in `self.stale`. So reading the
  instructions of a splay solves nothing (US1 scenario 6), and a stale main
  fault gives the "not built; call update" error.

### D4. Build (FR-004, FR-005, FR-010; S3)

`model/build.rs`:

- New private function, used by both paths:

  ```rust
  /// The warning of a splay with no region (Python text).
  fn no_splay_region(job: &Job, e: &Equality) -> String
  ```

  Text: `Not adding splay, cannot identify splay overlap region for {splay} and
  {e.host_name}`, where `splay` is `job.name` without its suffix `__0`. The grid
  loop uses it in place of the present text (FR-005).
- Grid path: the count after the solve sums all `rep.dropped` items with
  `constraint == "fixed_values"` (today: the first item only), then pushes
  `("equality", sum)` if the sum is not 0.
- `build_mesh_job`: after the orthogonal loop, `let mut constraints =
  constraints;` and for each `e` of `job.equality`: `splay_constraint(work, e)`
  gives a constraint (push it) or `warnings.push(no_splay_region(job, e))`.
  The `rep.dropped` loop gets the arm `"fixed_values"`: sum into `excluded` as
  `("equality", n)`; it gives no warning.

So a PLI or P2 splay has rows at all nodes of its mesh, with the same region
rule (US4 scenario 1), and an FDI splay reads a mesh main fault through
`FieldEval` (US4 scenario 2). The weight is `e.weight`: spec 029 does not scale
`FixedValues` rows. No change for FR-004: `build_needs` already orders the main
fault first, and `dependencies` already waits for the host jobs.

### D5. Count in the report (FR-006; S3; OP2)

`api.rs`, `Model::solve`: `dropped: r.excluded.iter().map(|(c, n)|
DroppedCount { constraint: c.clone(), count: *n }).collect()` in place of
`Vec::new()`. Import `loop_common_core::report::DroppedCount`. The orthogonal
count of a fault frame also shows there. The job-source path does not change.

### D6. Impact (FR-009; S4; OP3)

`impact.rs`, `propagate` gets a third parameter:

```rust
/// `moved`: the faults whose direct effect comes only from an edit of the displacement,
/// the profile or the steps. Their frame does not change.
pub(crate) fn propagate(def: &Definition, direct: Vec<(String, Effect)>, moved: &BTreeSet<String>) -> Result<Impact, ModelError>;
```

- `let mut moved = moved.clone();` Each `raise` from a relationship arm that
  returns `true` removes the target from `moved`.
- The `Splay` arm: `match effects.get(host)`: `Some(NewSolve)` gives the splay
  `NewSolve`; `Some(ExtentOnly)` gives `NewSolve` only if `host` is not in
  `moved`; else nothing. The other arms do not change.
- Doc comment: add "A splay needs a new solve when its main fault changes,
  except for a change of the displacement, the profile or the steps only."

`api.rs`, `Model::edit`: before `crate::edit::apply` takes `edit`, `let moved:
BTreeSet<String> = match &edit { Edit::FaultDisplacement { fault, .. } |
Edit::FaultProfile { fault, .. } | Edit::FaultSteps { fault, .. } =>
[fault.clone()].into(), _ => BTreeSet::new() };` and pass `&moved` to
`propagate`.

Result (S splays from M; F a foliation with `faults: [S, M]`; G a foliation that
no fault acts on):

| Edit | Impact | `built` |
|---|---|---|
| data or setting of M, geometry updates of M | M, S, F `NewSolve` | M, S, F |
| cut of M | M `ExtentOnly`; S, F `NewSolve` | S, F |
| `FaultDisplacement`, `FaultProfile`, `FaultSteps` of M | M `ExtentOnly`; F `NewSolve` | F |
| data or setting of S | S, F `NewSolve` | S, F |
| add or remove of the splay relation | S, F `NewSolve` | S, F |

The update does not need a change: a kept splay is kept in the chain (spec 022
rule) when it is not stale, and the splay rows are not stored in the chain.

### D7. Load (FR-011; S5; OP5)

`load.rs`, `model_from_fields`: `simple = none(&e.regions)`. A new condition
`splays_loaded`: each main fault of `e.splays` is in `fault_indices`, as
`abuts_loaded`. The doc comment of the function drops "or splay" and adds the
condition. `save.rs`: no change.

### D8. Python references of `an_fault_splay` (SC-001, SC-009)

`tests/native/make_instruction_fixtures.py`:

- `FAULT_CASES`: add `"an_fault_splay": ["fault_a", "fault_b"]`. This writes
  `an_fault_splay__fault_a.json`, `an_fault_splay__fault_b.json` and
  `an_fault_splay__faults.fields.npz` (Python-solved frames).
- New function `_splay_reference(case: str, fault: str) -> list` (numpy
  docstring, type hints): with `model = _faulted_model(case)` and `builder =
  model[fault].builder.builders[0]`, for each `(host, region, scale)` of
  `builder._equality_constraints.values()`: `pts` = `builder.data` rows with
  `val == 0`; `ext = host[2].evaluate_value(pts)`, `surf =
  host[0].evaluate_value(pts)`; `junction = ext[nanargmin(abs(surf))]`;
  `median = nanmedian(ext)`; `nodes` = world nodes of `builder.interpolator`;
  `region_nodes = flatnonzero(region(nodes))`; `values =
  host.evaluate_value(nodes[region_nodes]) * scale`. Return a list of dicts:
  `{"host", "scale", "weight": EQUALITY_WEIGHT, "surface_points", "junction",
  "low_side": median > junction, "region_nodes", "values"}` (NaN values kept).
- `build_fault_case` adds the key `"splay"` with this list when the list is not
  empty.

`packages/loop_model_core/tests/instructions_fault.rs`: 2 macro rows
`golden_support_an_fault_splay_fault_a, golden_an_fault_splay_fault_a:
"an_fault_splay", "fault_a";` and the same for `fault_b`. The differences of
spec 019 FR-002 apply.

New public function, so the test can read the junction from the engine:

```rust
/// The junction value and the side of a splay entry: `(junction, low_side)`. `low_side` is
/// true when the region is `extent < junction`. `None`: the region cannot be found.
pub fn splay_junction(model: &ModelSnapshot, spec: &Equality) -> Option<(f64, bool)>;
```

in `model/constraints.rs`. `splay_constraint` calls it (the code moves, it does
not change).

## Components and files

Rust paths without a prefix are under `packages/loop_model_core/`.

| File | Change | Stage |
|---|---|---|
| `src/instructions/mod.rs` | D1 (rule, doc, unit test) | S1 |
| `src/instructions/fault.rs` | D2 | S2 |
| `src/model/build.rs` | D2 (field), D4 | S2, S3 |
| `src/model/constraints.rs` | D8 (`splay_junction`) | S3 |
| `src/api.rs` | D3, D5, D6 (`edit`) | S2, S3, S4 |
| `src/impact.rs` | D6 | S4 |
| `src/load.rs` | D7 | S5 |
| `tests/update_splay_fault.rs` (new) | stated cases of S1 to S5 | S1 to S5 |
| `tests/golden_splay_fault.rs` (new) | SC-001 to SC-004, SC-008, SC-009 golden | S6 |
| `tests/instructions_fault.rs` | D8 rows | S6 |
| `tests/model_build.rs` | D2 field in 3 literals | S2 |
| `tests/impact.rs` | D6 rows | S4 |
| `tests/{update_fault, instructions, solved_fields, update_foliation, unconformity, update_faulted_fault, update_abutting_fault}.rs` | D1 test changes | S1 |
| `tests/data/instructions/an_fault_splay__*` (new) | D8 | S6 |
| `tests/native/make_instruction_fixtures.py` | D8 | S6 |
| `specs/024-native-splay-fault/{baseline.md, verification.md}` | records | first, last |
| `ROADMAP.md` | step 7 line; FR-009 item 2 as a change of the 016 impact rule | last |

No change: `src/fault/*`, `src/history/*`, `src/extents.rs`, `src/edit.rs`,
`src/save.rs`, `src/model/eval.rs`, `loop_interpolation_core`, the Python
package, `tests/model_golden/`.

## Test strategy

**Stated cases** (`tests/update_splay_fault.rs`; names start with the stage).
Helpers copied from `tests/update_abutting_fault.rs` (`options`, `engine`,
`with_keys`, `recipe_with`, the horizon depth search). Base model `splay()`: the
geometry of `an_fault_splay` (`analytic.py:294`) inline: M = `fault_a` (x = 500,
displacement 50), S = `fault_b` (60 degrees, displacement 20, `splays: [M]`),
F = `strati` with `faults: [S, M]`, G = a flat foliation with no fault, FDI,
tight settings of the case.

- S1: `s1_a_splay_blocks_no_fault` (FR-003): `update` passes, `not_built_events`
  is empty, `fault_instructions("S")` and `("M")` are `Ok`.
  `s1_a_blocked_main_fault_blocks_the_splay`: M has a `regions` entry on a third
  fault: S and F are blocked.
- S2: `s2_the_splay_entry_has_the_scale_the_weight_and_the_points` (US1
  scenario 6): after `update`, `fault_instructions("S").jobs[0].equality` has 1
  entry: `host_name == "M"`, `scale == 1000 / 800`, `weight == 100`, the
  surface points are the 45 value-0 data points plus each value-0 geometry row;
  jobs 1 and 2 have none; no solve runs (a factory that panics after the
  update). `s2_no_major_axis_is_an_error` (FR-014, SC-006): M with no
  `major_axis` and no trace (raw data fallback): `update` gives `Instructions`
  with "S" and "M" in the text; the same for S. `s2_a_stale_main_fault_gives_not_built`.
- S3, each with a stated result:
  - US1 scenario 2: `report.built` has M before S.
  - US1 scenario 3 and SC-009 (stated): at 20 points on the region side of the
    junction near the surface of M, `|S0 - 1.25 * M0| <= 1e-3 * 1000`.
  - SC-006 other side: the mirror case (the splay points on the other side of
    the junction): the region is `extent > junction` (`splay_junction` gives
    `low_side == false`) and the SC-009 check holds on that side.
  - US1 scenario 4, SC-006 no region: S with no value-0 data point: 1 warning
    "Not adding splay, cannot identify splay overlap region for S and M"; the
    update passes.
  - US1 scenario 5, FR-006: M with `cut_by` a foliation so that M has NaN on a
    part of the region: `report.reports` of the job `S__0` has
    `DroppedCount { constraint: "equality", count: n }` with `n > 0`; the count
    equals the number of region nodes where `evaluate_fault_frame("M", 0, ..)`
    is NaN.
  - US2 scenarios 1 and 2: the restore order of F is S, M; the displacement of
    F at 4 stated points is the sum of `evaluate_fault_displacement` of S and M.
  - US2 scenario 3: F with FDI, PLI, P2: the horizon 250 on the 4 sides of the
    2 faults is at the stated depth within 5.
  - US4, SC-006: S with PLI and M FDI; S with P2 and M PLI; S FDI and M P2: the
    update passes, the splay entry gives rows (no warning), and the SC-009 check
    holds within `1e-3 * 1000` (no Python reference, no known-failure test).
  - Edge cases: S with 2 main faults (2 entries, 2 regions); S splays from M and
    abuts M (both apply: the mask of S and the SC-009 check); a splay of a splay
    (`built` order); S displaced by a third fault C (OP1: the surface points are
    the data as given).
  - A failed solve of S: the error names `S__0` and all pending edits are undone
    (spec 017 rule; reuse the factory that fails).
- S4 (SC-005): for each row of the D6 table, `edit(..)` gives the stated
  `Impact` and `update()` gives the stated `built`. Main data edit: 3 solved
  features (M, S, F); splay data edit: 2 (S, F). `tests/impact.rs`: new row
  `impact_displacement_of_a_splay_host_gives_no_splay_solve` (`[("h",
  ExtentOnly)]` plus the users); the present `impact_extent_change_of_a_splay_host_gives_its_users_a_new_solve`
  stays (cut gives `NewSolve` of the splay).
- S5 (SC-007): `splay()`, `update`, `save_with_fields`, load with a factory that
  panics: 0 solves, `stale()` empty, equal `evaluate_ids`, values and
  displacements within `1e-8 * 1000`. A fields file without `M__0..2`: S stays
  stale (OP5).

**Python references** (`tests/golden_splay_fault.rs`, S6). Helpers copied from
`tests/golden_abutting_fault.rs` and `tests/instructions_faulted_fault.rs`
(`CaseFolder` with `faults.fields.npz`).

- SC-001: load `an_fault_splay` with `an_fault_splay__faults.fields.npz` (the
  Python-solved M and S, no solve). `fault_instructions("fault_b")` entry against
  the `"splay"` key: host name, scale, weight, surface points (1e-9);
  `splay_junction(snapshot, entry)` against `junction` and `low_side`; the
  region nodes (grid nodes where `evaluate_fault_frame("fault_a", 2, ..)` is on
  the region side) against `region_nodes`; `evaluate_fault_frame("fault_a", 0,
  nodes) * scale` against `values` (1e-9 of the range, NaN where NaN). The solve
  order: `report.built` of a fresh update has `fault_a` before `fault_b`. The
  instruction rows: the macro rows of D8.
- SC-002: `golden("an_fault_splay")`, `update`; for y in {700, 800} the zero of
  `evaluate_fault_frame("fault_b", 0, ..)` along x in 500 to 1000 at z = 250
  (bisection as `_check_splay`) is within 1.0 of `500 + (y - 380) * 0.5 /
  (sqrt(3) / 2)`.
- SC-003: `evaluate_ids` against `ids`, leaving out points within `1e-3 *` the
  largest box side of a unit boundary or a fault surface (the
  `surface::fault_*__0@0.0` sets).
- SC-004: `evaluate_fault_displacement` against `displacement::fault_a` and
  `::fault_b`, within `1e-3 *` the fault displacement, same exclusion.
- SC-009 (golden): the region nodes of the built splay: `|S0 - 1.25 * M0| <=
  1.0`.
- SC-008: the file runs with no Python.
- A failed comparison: keep the tolerance, measure, report, ask the maintainer
  (spec risk 1).

**Commands**: in `packages/loop_model_core`: `cargo test --release` (also
`--features parallel`), `cargo clippy --all-targets -- -D warnings`,
`cargo fmt --check`; `cargo check --all-targets` in
`packages/loop_model_core_py`; from the root:
`python3 packages/loop_common_core/tools/check_layers.py`, `pytest`,
`ruff check LoopStructural packages`.

## Requirement coverage

| Requirement | Design | Test |
|---|---|---|
| FR-001 | D2, D3 | S2, SC-001 |
| FR-002 | D2 (OP1), existing `splay_constraint` | SC-001; difference 1: S3 no-region test |
| FR-003 | D1 | S1 |
| FR-004 | existing `build_needs` | S3 scenario 2, SC-001 order |
| FR-005 | D4 | S3 no-region test |
| FR-006 | D4, D5 (OP2) | S3 scenario 5 |
| FR-007 | existing `fault_closure` | S3 US2 |
| FR-008 | no change (each fault keeps its displacement) | S3 US2, SC-004 |
| FR-009 | D6 (OP3) | S4, SC-005 |
| FR-010 | D4 | S3 US4 |
| FR-011 | D7 (OP5) | S5 |
| FR-012 | all | Rust tests run with no Python |
| FR-013 | D2 (default region only; no recipe change) | SC-001 |
| FR-014 | D2 step 3 | S2 |
| SC-001 | D8 | `golden_splay_fault.rs`, `instructions_fault.rs` rows |
| SC-002 | D4 | `golden_splay_fault.rs` |
| SC-003 | D4 | `golden_splay_fault.rs` |
| SC-004 | D4 | `golden_splay_fault.rs` |
| SC-005 | D6 | S4 |
| SC-006 | D2, D4 | S2, S3 |
| SC-007 | D7 | S5 |
| SC-008 | all | `golden_splay_fault.rs` |
| SC-009 | D4 | S3 (stated), `golden_splay_fault.rs` |

Gaps and limits:

- OP1: the spec edge case says "restored" points; the plan copies Python (not
  restored). The spec text needs a correction.
- OP3: an edit of the displacement of a fault that the main fault abuts still
  solves the splay again (conservative).
- OP6: no row count in the report for a region with all nodes or none.
- With 2 main faults, the FR-006 count of a job is one sum, not one count for
  each main fault (Python keeps one count for each).
- US4 (PLI and P2 splays) has stated checks only; no Python reference exists.

Not verified, the build must check early:

- The value-0 rows of `data` after `geometry_rows` are the value-0 rows of
  Python `builders[0].data` (SC-001 checks this; if they differ, stop and
  report).
- `make_instruction_fixtures.py` writes `an_fault_splay` with no change of its
  fault code (its golden recipe has `splays`).
- A fault with a `regions` entry still loads in each changed D1 test.

## Cascade

- Spec 016 FR-007: FR-009 item 2 refines it for splays (the spec says so).
  `ROADMAP.md` records it (last task).
- Specs 019 FR-008, 022 FR-017 and 023 FR-016: the splay block ends (FR-003).
  Their tests change in D1.
- Spec 023 Handover said "Spec 024 removes `splays`": done in D1.
- Spec 026 (domain faults, `regions`): after this spec, a `regions` entry is the
  only fault link that is still blocked. The D1 tests use it; spec 026 changes
  them again.

## Handover

For spec 025, 026 and later specs:

- **Blocked rule.** `blocked_features` blocks a fault only for `regions`, and a
  fault whose `faults`, `abuts` or `splays` names a blocked fault.
- **Splay rows.** `Equality { host, host_name, scale, weight, surface_points }`
  on `jobs[0]` of a splay; `fault_instructions(def, fault, index, faults,
  hosts)`. `model::constraints::{splay_constraint, splay_junction}`.
- **Mesh support constraints.** `build_mesh_job` applies `job.equality` as
  `FixedValues`, as the grid path.
- **Report.** `SolveReport::dropped` holds `BuildReport::excluded`
  (`"equality"`, `"orthogonal"`).
- **Impact.** `propagate(def, direct, moved)`: a displacement, profile or steps
  edit does not reach a splay.
- **References.** `tests/data/instructions/an_fault_splay__*` with the `"splay"`
  key.
