# Implementation plan: Build abutting faults in the Rust engine

**Feature**: `023-native-abutting-fault` | **Date**: 2026-12-10 | **Spec**: [spec.md](spec.md)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Start condition

Specs 013 to 020 and 019 are built on the branch `feat/019-native-fault`. Specs
021 and 022 are planned and tasked, not built. This plan is made against the
code of `feat/019-native-fault` (worktree on `docs/021-028-specs`) and against
the Handover sections of the 021 and 022 plans. The build branch is
`feat/023-native-abutting-fault`, made from `feat/022-native-faulted-fault`
after spec 022 is built.

These names come from spec 021 and are not in the code yet:
`check_shared`, `solve_settings`, `MeshFrame`, `mesh_frame`,
`Fault::frame: [SupportField; 3]`, `Model::evaluate_fault_frame(fault,
coordinate, points)`. These names come from spec 022 and are not in the code
yet: `history::closure::{FaultClosure, fault_closure}`; `Fault::cutters` and
`FaultShell::cutters` set to the closure in chain indices;
`link_faults(recipe, positions, indices, fault_indices, model) -> Result<(),
ModelError>`; `fault_instructions(def, fault, index, faults:
Option<(&FaultChain, &[usize])>)`; the kept-chain rule (a fault stays only if
each fault of its closure stays); `blocked_features` that blocks a fault only
for `abuts`, `splays` or `regions`; the "displaces" row of `check_levels`.
This plan uses them as the 021 and 022 plans give them. Where this plan says
"from spec 022", the line number in the code can differ from the line numbers
below, which are those of `feat/019-native-fault`.

The spec has no open `[NEEDS CLARIFICATION]` item. The decisions of the spec
(Clarifications, 2026-12-10) are not open points here:

- The side of an abut is required. An abut with no side is a load error
  (FR-003).
- The engine fixes the sign of the plane distance outside the support of the
  abutted fault (FR-004). The step "Before the plan" was done on 2026-12-10 and
  confirms the defect (see "Before the plan" below).
- A new solve of the abutted fault, or an edit of an abut, gives the abutting
  frame only a new abut mask (FR-008).
- One new golden case, made by Python, has an abutting fault with a
  displacement and a foliation (SC-004).
- An abutting fault that a younger fault displaces is built (FR-017).

## Open points

| Id | Question | Recommended default | Blocks |
|---|---|---|---|
| OP1 | FR-009 asks for an edit that changes the side of an abut. The edit API has `AddRelationship(Relationship::Abut { target, entry })` and `RemoveRelationship(..)`. An add of an abut on a fault pair that already has an abut with the other side gives today a second entry (both sides: no value anywhere). Which form changes the side? | An add of an abut on the pair (A, B) that has an entry with the other side **replaces** the side of that entry. It is one edit. The impact is that of a side change (D7). An add with the same side gives the present error "the model already has this relationship". A remove and then an add also work (2 edits, same result). | T013 (the default applies) |
| OP2 | When does the engine give the warning of FR-010 (the median of B at the data points of A is on the other side)? | At each update, for each abutting fault that is in the chain at the end of the update. The warning is not stored. So the warning comes again at each update until the user changes the side or the data. | T010 (the default applies) |
| OP3 | Which points are "the data points of the abutting fault" for the median of FR-010? Python uses `fault[0].builder.data`: the rows of coordinate 0 after the fault builder adds its geometry rows. | The rows of `def.prepared_data(A)` with `coord == 0` and finite `X`, `Y`, `Z` (world coordinates), before any restore. The engine does not add the geometry rows. The added rows are symmetric about the fault centre, so the median sign is the same in most cases. The warning is a hint, not a result. Record it in the limits. | T010 (the default applies) |
| OP4 | FR-008 gives the abutting frame a new mask when the abutted fault gets a new solve. What is the effect on A when B gets only `ExtentOnly` (a new cut, a new abut of B, or a new displacement, profile or steps of B)? | Each effect on B gives A `ExtentOnly`. A new cut or a new abut of B changes where B has values, and thus the mask of A. A new displacement of B does not change the mask of A, but the rule does not split the 2 cases. The cost is one extra solve of each feature that only A acts on, after an edit of the displacement of B. Record it in the limits. | T013 (the default applies) |

## Answers

<!-- The maintainer writes the answers to OP1 to OP4 here. -->

Answers of the maintainer (managing session, 2026-12-16):

- OP1, OP2, OP3, OP4: use the recommended defaults of the table above.
- OP3, addition: the median is only a warning. For each spec 023 fixture with an
  abut, check that the warning of the engine (given or not given) agrees with the
  side that the Python median rule decides, with Python `fault[0].builder.data`.
  If a fixture does not agree, do not change its rows. Record the case in "Gaps and
  limits" and in `verification.md`.
- D10 geometry (T017 run 1 found the plan false): with the D10 axes the Python
  support of `fault_b` covers the whole model box (0 cells with `nan::fault_b__0`).
  Answer: change only `fault_b` (its axes and data rows); `fault_a`, `strati` and
  the side stay. The case must have, from Python: (a) cells outside the support of
  `fault_b`; (b) cells where `fault_a` has a value on one side of `fault_b` and none
  on the other (the abut has a visible effect); (c) no constraint row of a fault,
  centre rows included, within a few units of the surface of the other fault; (d)
  check points on both sides of x = 500. T017 records the final axes and counts
  below. If this fails after a few tries: stop and report the closest axes.
- Sign of the throw: the plan value 190 was made by hand and has the wrong sign.
  Python gives the horizon 250 at (550, 800) at z = 310 (the positive side of
  `fault_a`, y > 600, moves up by +60, with slip (0, 0, -1)). This agrees with the
  engine rule (the positive side moves by +displacement). All stated depths of
  190 in D10 and in the test strategy (T009, T017) are 310. If Rust gives another
  value than Python, stop and report.
- T017 result (2026-12-16): `fault_b` axes major 400, minor 100, intermediate 300
  (centre, normal, slip as D10). `fault_b` value rows at x = 500, y in {100, 300,
  500, 700, 900}, z in {100, 175, 250, 325, 400}, with 5 normal rows; `fault_a`
  value rows at y = 600, x in {600, 750, 900}, z in {100, 175, 250, 325, 400}
  (T017 run 1 made these rows; the distances below hold). Python support of
  `fault_b`: (97.49, -173.6, -376.2) to (937.49, 1226.4, 894.39). Of 500000 cells,
  80000 have `nan::fault_b__0` (x < 97.5 and x > 937.5); `fault_a` has a value in
  50000 of them (x < 97.5: Python keeps the other side there, the defect of
  FR-004). Where `fault_b` has a value, `fault_a` has a value in all 220000 cells
  of the positive side and in none of the 200000 cells of the negative side.
  Minimum distance of a constraint row to the other fault surface: 100. Depths of
  the horizon 250: (550, 800) 310, (550, 400) 250, (300, 800) 250.

## Before the plan

Done on 2026-12-10 (spec "Before the plan", Result). Python keeps the other
side outside the support of the abutted fault. `ex_fault_2_fault_network` has 0
of 500000 grid points outside the support of `fault_2`, so its 2 counts are 0
and 0. A synthetic case shows the change of the kept side at the edge of the
support. Consequences for this plan:

- FR-004 stays. The engine uses the distance (point - centre) . normal (D1).
- The difference is item 7 of spec 019 FR-002 (the cascade added it).
- The exclusion of SC-002 and SC-003 stays. For `ex_fault_2_fault_network` it
  excludes no point.
- The new golden case (D10) has grid points outside the support of the abutted
  fault. The fixture task checks this and stops if it is false.
- The synthetic case is a test with a stated expected result (SC-010, S1 and
  S4).

## Summary

Stage S1 adds a new region kind `Region::Abut` to the fault kernel. It reads
coordinate 0 of the abutted fault and, where that value is not a number, the
plane with the sign of the field. Stage S2 gives an abut with no side a load
error that names the 2 faults. Stage S3 removes `abuts` from the blocked rule,
blocks a fault whose abutted fault is blocked, and gives the reason as a
warning. Stage S4 puts the abut regions on coordinate 0 of each abutting fault
in the build and in the slot feature of the fault, and gives the median warning.
Stage S5 changes the impact rules: an abut edit or a new solve of the abutted
fault gives the abutting fault only a new mask. Stage S6 loads an abutting fault
from the solved fields. Stage S7 makes the Python references and compares.

The kernel already reads a parent fault at a point with its own cutters and
regions (`Region::Sign`, spec 007). So the new kernel code is one match arm. The
other new code is the wiring: the planes, the regions in `refresh_faults`, the
blocked rule, the impact rules and the load rule.

## Facts confirmed in the code

All paths are under `packages/loop_model_core/src/` unless the path has a
package name.

- `Region::Sign { positive, fault, vector, point }` (`fault/region.rs`) reads
  `chain.frame_value(fault, 0, p, sides, none)` with no fault restored, so the
  parent is read through its own `cutters` and `regions`. It forces the side with
  `force_side(.., sides[fault], side_epsilon)`. Where the value is NaN it uses
  `distance = (point - p) . vector`, the Python sign. The Python path of
  `loop_model_core_py` uses this variant. This spec does not change it.
- `FaultChain::frame_value_at` (`fault/restore.rs`) returns NaN when a region
  of `regions[coordinate]` does not contain the point `p`. It tests the regions
  at `p` before the restore through the cutters. `displacement_fraction` gives 0
  when coordinate 0 is NaN. So a region on coordinate 0 only gives no value of
  coordinate 0 and a displacement of 0 on the other side, and coordinates 1 and 2
  keep their values (FR-002, FR-013).
- `Fault::regions: [Vec<Region>; 3]`. `refresh_faults` (`extents.rs`) sets the
  3 lists to the same cut regions, and keeps the old lists when the fault has
  no extent and `regions[0]` is empty. `apply_extents` sets the regions of the
  slot feature of each foliation and fault from its extents only. The slot
  feature of a fault has `field = frame[0]` and `Feature::regions`, and
  `Model::evaluate_feature` reads it through `ModelSnapshot::feature_values`
  (`model/eval.rs`, `in_regions`).
- `fault_geometry(def, entry) -> Result<(FaultGeometry, Vec<String>),
  ModelError>` (`instructions/fault.rs`) gives `center` and the unit `normal`
  from the prepared data and the settings. It solves nothing. The geometry rows
  of coordinate 0 are at `center + minor * normal` (value +1) and `center -
  minor * normal` (value -1), so coordinate 0 increases along `normal`.
- `fault_instructions` gives `shell.regions: Default::default()`, so the
  instructions have no region (FR-005 holds with no change).
- `blocked_features` (`instructions/mod.rs`) has `own` (a fault with `abuts`)
  and the "both ends" rule (the abutted fault). The propagation loop blocks a
  feature whose cut source or `faults` list has a blocked name. It does not
  look at `abuts`.
- `Recipe::build_needs` puts each abutted fault before the abutting fault, so
  the build order has B before A. The history restore order (spec 020) has A
  before B.
- `check_levels` (`history/resolve.rs`) refuses an abut on a fault of a later
  level, at load and at each edit. A cycle of stated relations gives a
  `Recipe` error. No change is necessary here.
- `AbutEntry { fault: String, side: Side }` (`recipe.rs`) and
  `recipe::Side::{Positive, Negative}`. A side other than 1 or -1 gives "side
  must be 1 or -1, found ..". A missing side gives the `serde_path_to_error`
  text "model.features[k].abuts[j]: missing field `side`" from
  `parse_history` (`history/mod.rs`). It does not name the faults.
- `impact::propagate` gives `NewSolve` to the target of an `Abut`
  relationship when its source has any effect. `history_effects` gives
  `NewSolve` when the `abuts` list of a fault changes (`split` takes only
  `cut_by` and `regions`). `edit.rs` gives `NewSolve` to the target of an added
  or removed abut.
- `model_from_fields` (`load.rs`) loads only a fault with no `abuts` (spec 022
  also drops `faults` from this rule). It then calls `link_faults`,
  `refresh_faults` for all loaded faults, and `apply_extents`.
- `Model::update` (`api.rs`) calls, at the end of a native update,
  `link_faults`, `refresh_faults` for all faults in the chain, and
  `apply_extents`. `build_native` refreshes the faults of a foliation list
  before it makes the job of the foliation (spec 022 also refreshes the closure
  of a faulted fault before its job).
- `level_warnings` already treats an abut as a stated relation.
- Python (`LoopStructural/utils/regions.py` lines 76 to 78, 100 to 103, 121 to
  124; `_fault_segment.py` lines 865 to 893; `_recipe_loader.py` line 224): the
  region is on coordinate 0 of the abutting fault only; side 1 is
  `PositiveRegion`; the median rule applies only when the side is not given.
- `tests/model_golden/cases/ex_fault_2_fault_network/reference.npz` has
  `nan::<fault>__<c>` (100 x 100 x 50, cell centres, x slowest),
  `surface::fault_1__0@0.0` and `surface::fault_2__0@0.0` (2000 x 3), and
  `displacement::<fault>`. `tests/update_fault.rs` has the helpers
  `case_dir`, `v3_recipe_of`, `golden`, `npz_names`, `npz_bytes`,
  `cell_centres` and `surface_distance`.
- `tests/native/make_instruction_fixtures.py` has `FAULT_CASES`; a new row
  writes `<case>__<fault>.json` and `<case>__faults.fields.npz`.
  `tests/instructions_fault.rs` has one macro row for each fault fixture
  (`golden_support_<x>, golden_<x>: "<case>", "<fault>";`, about line 506).
- An analytic golden case needs a model in `tests/model_golden/analytic.py`
  (`MODELS`, `_CHECKS`), its id in `ANALYTIC_CASES` (`cases.py`),
  `NAMES` (`test_analytic.py`), `ANALYTIC_IDS` (`test_cases.py`), and the
  stage files `tests/model_golden/stages/010.yaml` and `011.yaml` (a case with
  the tag `fault` only is in both). `python -m tests.model_golden.regenerate
  --write --reason "<text>" --case <id>` writes the case folder.

## Technical context

- Rust 2021. Crates `loop_model_core` (feature `recipe`),
  `loop_interpolation_core`, `loop_common_core`, `loop_model_core_py`.
- No new dependency. The recipe format, the history format and the
  `.fields.npz` format do not change. No Python production code changes.
- Layer rules (`packages/loop_common_core/tools/check_layers.py`) do not
  change.
- This repository has no cargo lock script. Run the commands of
  `.dev-tools/project.json` in the package folder, one cargo command at a time.

## Constitution check

| Rule | Status |
|---|---|
| Test: `pytest` | Met. The new golden case and the fixture rows have tests in `tests/model_golden/` and `tests/native/`. |
| Format: `black .` | Met for the changed Python files. |
| Lint: `ruff check LoopStructural packages` | Met. No production Python changes. |
| Merge gate | Met: `pytest` and `ruff` before merge. |
| Numpy docstrings, type hints, py39 | Met in the new Python functions. |
| `ROADMAP.md` is the source of truth | Record step 6 as built, the result of "Before the plan" and the changed rows of the spec 016 impact table (T020). |
| Independent, reversible stages | Met: S1 to S7 below. |
| `GeologicalModel` API boundary | Met: no change. |
| QGIS plugin separate | Not affected. |
| Specs under `specs/NNN-name/` | Met. |
| release-please per path | 1 Rust package changes (`loop_model_core`). Use one conventional commit scope. |
| Amendments by pull request | No amendment. |

## Design decisions

### Stage order

| Stage | Content | Test on its own | Needs |
|---|---|---|---|
| S1 | Kernel region `Region::Abut` (D1) | region unit tests, SC-010 (kernel) | none |
| S2 | Load error for an abut with no side (D2) | FR-003 test | none |
| S3 | Blocked rule and reasons (D3) | SC-013, US1 scenarios 7, 10, 11 | none |
| S4 | Abut masks in the build, the slot feature and the warning (D4, D5, D6) | US1, US2, US4, SC-004 (stated), SC-006, SC-007, SC-010, SC-011, SC-012 | S1, S3 |
| S5 | Impact and edits (D7) | SC-005, SC-009 | S4 |
| S6 | Load (D8) | SC-008 | S4 |
| S7 | Python references (D9, D10) | SC-001 to SC-004 (golden) | S4 |

### D1. Kernel region `Region::Abut` (FR-002, FR-003, FR-004, FR-011; S1)

`fault/region.rs`. New variant of `pub enum Region`:

```rust
/// The kept side of an abutted fault (spec 023). The region contains a point where
/// coordinate 0 of `fault` has the sign of the side. Where that value is not a number, the
/// plane through `centre` with the unit `normal` gives the side, with the sign of the
/// field: (point - centre) . normal. Python uses the opposite sign there (spec 019 FR-002,
/// item 7).
Abut {
    /// True for side 1 (the positive side of the abutted fault).
    positive: bool,
    /// The index of the abutted fault in the chain.
    fault: usize,
    /// The unit normal of the abutted fault.
    normal: [f64; 3],
    /// The centre of the abutted fault.
    centre: [f64; 3],
},
```

`Region::contains`, new arm:

1. `none` = the same all-false `restored` slice as the `Sign` arm (move the 6
   lines of the `Sign` arm into a private function `fn unrestored<'a>(n: usize,
   heap: &'a mut Vec<bool>) -> &'a [bool]` or copy them; no allocation for 64
   faults or fewer).
2. `val = force_side(chain.frame_value(fault, 0, p, sides, none), sides[fault],
   chain.block.side_epsilon)`. So B is read at `p` with its cutters (the faults
   that displace it, spec 022) and with its own regions (FR-011).
3. If `val` is NaN: `d = (p - centre) . normal`, then `val = force_side(d,
   sides[fault], side_epsilon)`. The plane uses `p` as given (FR-011).
4. `positive`: `val > 0.0`; else `val < 0.0`. So a value of exactly 0 is on
   neither side (FR-003), and a NaN distance (a NaN point) is on neither side.

No other kernel change. `Region::Sign` does not change (the Python path uses
it). `extents.rs` test line 303 (`Region::Sign { .. } => panic!`) gets an arm
`Region::Abut { .. } => panic!("not an unconformity region")`.

### D2. Load error for an abut with no side (FR-003; S2)

`history/mod.rs`, `parse_history`. After `check_header` and before the typed
deserialize, for the JSON and the YAML branch, call a new private function:

```rust
/// Return an error for each abut entry with no `side` key (spec 023 FR-003).
///
/// The error path is `model.features[k].abuts[j]` and the text is
/// "the fault 'A' abuts the fault 'B' with no side; give side 1 or -1".
fn check_abut_sides(features: &[(Option<&str>, Vec<(Option<&str>, bool)>)]) -> Result<(), ModelError>;
```

The caller makes the argument from the untyped value: for each item `k` of
`model.features`, the `name` string and, for each item `j` of its `abuts` list,
the `fault` string and "has a `side` key". A missing name shows as `?`. The
first entry with no side gives
`recipe_error(&format!("model.features[{k}].abuts[{j}]"), ..)`. Entries that
are not maps are left to the typed deserialize. A side with a wrong value keeps
the present error. Unit tests in the `tests` module of `history/mod.rs`: JSON and
YAML, 1 entry with no side: the error path and the 2 names; a side of 2: the
present text.

### D3. Blocked rule and reasons (FR-001, FR-015, FR-016; S3)

`instructions/mod.rs`, `blocked_features` (as spec 022 leaves it):

- `own` of a fault: `regions` or `splays` not empty. `abuts` is not a reason.
- "Both ends": the named faults of `splays` and `regions` only. An abutted
  fault is not blocked because of the abut.
- The propagation loop also blocks a fault whose `abuts` names a blocked
  feature. The rest of the loop does not change. So each feature that depends
  on the abutting fault is blocked too (FR-015).
- Doc comment: "A fault is blocked if it has `splays` or `regions`, ...; a
  fault is also blocked if a fault that it abuts is blocked".

New function in the same file:

```rust
/// Return one message for each fault of `blocked` that abuts a fault of `blocked`, in recipe
/// order: "fault A is blocked: it abuts the fault B, which is blocked" (spec 023 FR-015).
pub(crate) fn abut_block_reasons(recipe: &Recipe, blocked: &BTreeSet<String>) -> Vec<String>;
```

`api.rs`, `Model::update`: after `blocked` is known and before the build, for a
native update (`job_source` is `None`), `report.warnings.extend(abut_block_reasons(
self.recipe(), &blocked))`. The abutting fault is in `report.not_built_events`,
as each blocked fault.

Tests that use an abut only to get a blocked fault change to a splay
(`"splays": ["g"]`), with the same expectations. Spec 022 changed these tests from
`faults` to `abuts` (022 plan D3, task T011), so the places are: `tests/update_fault.rs`
(about lines 668 and 2420), `tests/instructions.rs` (about 746, 804, 833),
`tests/solved_fields.rs` (about 924, `LINKED_FAULT`), `tests/update_foliation.rs`
(about 239), `tests/unconformity.rs` (about 557, 613), and in
`tests/update_faulted_fault.rs` the tests `s3_a_faulted_fault_that_abuts_stays_blocked`
(rename to `s3_a_faulted_fault_that_splays_stays_blocked` if a test of that name
does not exist, else remove it: the case is FR-017 of this spec) and
`s3_a_blocked_displacing_fault_blocks_the_faulted_fault` (B splays from the third
fault). A splay has the same level rule as an abut (spec 020), so the recipes still
load. The comment above `UNCUT_CASES` (`tests/update_fault.rs`) changes to:
"`ex_fault_2_fault_network` is in `tests/golden_abutting_fault.rs` (spec 023)."

### D4. Abut planes and regions (FR-002, FR-004, FR-006, FR-011; S4)

`extents.rs`:

```rust
/// The plane of an abutted fault: the centre and the unit normal that the engine uses for it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct AbutPlane {
    /// `FaultGeometry::center`, world coordinates.
    pub centre: [f64; 3],
    /// `FaultGeometry::normal`.
    pub normal: [f64; 3],
}

/// The planes of the abutted faults, by name.
pub(crate) type AbutPlanes = HashMap<String, AbutPlane>;

/// Return the plane of each fault that a fault of the recipe abuts. The abutting fault and the
/// abutted fault are not in `blocked`. The plane comes from `fault_geometry` (spec 019); it
/// solves nothing. An error of `fault_geometry` is returned.
pub(crate) fn abut_planes(def: &Definition, blocked: &BTreeSet<String>) -> Result<AbutPlanes, ModelError>;

/// Return the abut regions of the fault `name`, one for each entry of its `abuts` list, in list
/// order. An abutted fault that is not in `fault_indices`, or has no plane, gives
/// `ModelError::Instructions { feature: name, reason: "fault B is not built; call update" }`.
fn abut_regions(
    recipe: &Recipe,
    name: &str,
    planes: &AbutPlanes,
    fault_indices: &HashMap<String, usize>,
) -> Result<Vec<Region>, ModelError>;
```

Each region is `Region::Abut { positive: side == recipe::Side::Positive, fault:
fault_indices[B], normal: plane.normal, centre: plane.centre }`.

`refresh_faults` gets a new parameter `planes: &AbutPlanes` after
`fault_indices`. For each fault of `names` that is in `fault_indices`:

- `cuts` = the regions of its extents (as today, `regions_of`).
- `abuts` = `abut_regions(..)?`.
- New lists: `regions[0] = cuts + abuts`, `regions[1] = cuts`, `regions[2] =
  cuts`.
- Skip the change (no `Arc::make_mut`) when the fault has no extent, no abut,
  and its 3 old lists are empty. Else compare the new lists with the old lists
  through a private function `fn same_regions(a: &[Region], b: &[Region]) ->
  bool` (equal length; `Abut` items equal field by field; `Unconformity` items
  equal when `Arc::ptr_eq(field)` and the other fields are equal; `Sign` items
  never equal). Call `Arc::make_mut` only when a list differs.

`apply_extents` gets a new parameter `fault_indices: &HashMap<String, usize>`
after `indices`. For a fault entry with a chain index, the regions of its slot
feature are a copy of `chain.faults[i].regions[0]` (cuts and abuts; `refresh_faults`
runs before `apply_extents` at each call place). For a fault with no chain index
the rule does not change.

The rows of FR-006: the region reads `chain.frame_value`, which reads each frame
through `FieldEval` (spec 021). So FDI, PLI and P2 work with no other code.

### D5. Build (FR-001, FR-002, FR-005, FR-007, FR-008, FR-013, FR-017; S4)

`api.rs`, `Model::update` and `build_native`:

1. `planes = abut_planes(&self.definition, &blocked)?` once, before
   `build_native`. Pass `&planes` to `build_native` (new parameter) and to the
   calls of `refresh_faults` at the end of the update.
2. **Kept chain** (spec 022 rule, no change): an abut does not remove a fault
   from the kept chain. So the frame of A is not solved again when B is
   (FR-008). After the kept chain is made, for each kept fault whose `regions[0]`
   has a `Region::Abut`: remove the `Abut` items (`Arc::make_mut`). Their
   `fault` index is the index of the old chain. Step 3 sets them again.
3. **Each fault at its turn** (in `self.order`, the build order, B before A):
   after the fault is built, or when it is kept (the branch that today does
   `continue`), call `refresh_faults(&self.definition.recipe_with(&boundaries),
   &[name.clone()], indices, fault_indices, planes, &mut model)` and map an error
   with `name_feature`. Then, for a fault built in this update, set the slot
   feature `regions` to a copy of `model.chain.faults[index].regions[0]`. So a
   fault that a foliation or a faulted fault reads later in the loop has its
   abut regions with the new index of B.
4. The foliation branch and the faulted-fault branch of spec 022 already call
   `refresh_faults` on their lists. They pass `planes` too.
5. At the end of the update: `refresh_faults(.., planes, ..)` for all faults,
   then `apply_extents(.., &fault_indices, ..)` (D4), as today.

The order is correct because B is before A in the build order and A is before
each feature that A acts on. No code reads a kept abutting fault between
step 2 and its turn: only a feature after A in the build order restores through
A.

FR-005: `fault_instructions` does not read the abut. A test compares the
instructions of A with those of the same recipe with no abut (US1 scenario 7).

FR-017: an abutting fault A that C displaces has `cutters` = the closure of its
`faults` list (spec 022) and the abut region on coordinate 0. The region is
tested at the point before the restore through C, as Python tests the regions of
a feature before its faults.

### D6. Median warning (FR-010; S4; OP2, OP3)

`extents.rs`:

```rust
/// Return one warning for each abut whose stated side differs from the side that Python
/// infers: the median of coordinate 0 of the abutted fault at the data points of the
/// abutting fault (the rows of coordinate 0 of `prepared_data`, finite X, Y, Z). The
/// inferred side is 1 if the median of the finite values is above 0, else -1 (also when no
/// value is finite), as Python `add_abutting_fault`. Only the faults in `fault_indices` are
/// checked.
pub(crate) fn abut_warnings(
    def: &Definition,
    fault_indices: &HashMap<String, usize>,
    model: &ModelSnapshot,
) -> Result<Vec<String>, ModelError>;
```

The value is `model.chain.frame_value(iB, 0, p, &free, &none)` (no side forced,
no fault restored). The median of an even count is the mean of the 2 middle
values (as `numpy.nanmedian`). Text:

```text
fault {A}: it abuts the fault {B} on side {s}, but the median of {B} at the data points of {A} is on the other side
```

`{s}` is `1` or `-1`. `Model::update` adds these warnings at the end of a
native update, after the last `refresh_faults` (OP2).

### D7. Impact and edits (FR-008, FR-009; S5; OP1, OP4)

`impact.rs`, `propagate`: the `Abut` arm changes. For `Relationship::Abut {
target, entry }`: if `effects` has `entry.fault` (any effect), raise `target` to
`ExtentOnly`; else nothing. The other arms do not change. Then the `FaultActs`
arm gives `NewSolve` to each feature that the abutting fault acts on, because a
used fault with any effect gives a new solve.

`impact.rs`, `split`: for `Feature::Fault`, the `abuts` list also goes into the
extent part. So a change of the `abuts` list of a fault (history edit, or a
recipe compare) gives `ExtentOnly`.

`edit.rs`, add and remove of `Relationship::Abut`: the direct effect is
`extent(target)`, not `new_solve(target)`. OP1: in the add branch, if the target
has an entry with the same `fault` and the other `side`, set its side and do not
push. The check "the model already has this relationship" stays before it (same
side gives the error).

Result (A abuts B on side 1; F is a foliation that A acts on; G a foliation
that only B acts on):

| Edit | Impact | `built` |
|---|---|---|
| side of the abut changes (OP1) | A `ExtentOnly`; F `NewSolve` | F |
| abut added or removed | A `ExtentOnly`; F `NewSolve` | F |
| data or setting of B | B `NewSolve`; A `ExtentOnly`; F, G `NewSolve` | B, F, G |
| data of A | A `NewSolve`; F `NewSolve` | A, F |
| `FaultDisplacement` of A | A `ExtentOnly`; F `NewSolve` | F |
| `FaultDisplacement` of B | B `ExtentOnly`; A `ExtentOnly` (OP4); F, G `NewSolve` | F, G |
| data of C, where C displaces B (spec 022) | C, B `NewSolve`; A `ExtentOnly`; users `NewSolve` | C, B, users |

The update builds no frame with `ExtentOnly` (spec 016). The new abut mask comes
from D5 step 3 and the end refresh. Spec 016 FR-007 has the 2 new rows (note of
the 2026-12-10 cascade); this table is the test of them.

### D8. Load (FR-012; S6)

`load.rs`, `model_from_fields`:

- The fault condition `simple` (as spec 022 leaves it) drops `none(&e.abuts)`.
- A fault with abuts loads only when each abutted fault is already loaded (in
  `fault_indices`). The pass repeats until no change, as today.
- `planes = abut_planes(def, &blocked)?` before the end calls; pass it to
  `refresh_faults`, and `&fault_indices` to `apply_extents`. The load does not
  solve.

`save.rs`: no change. The solved fields of each fault are `<fault>__0..2`, and
the abuts are in the recipe. `model/eval.rs`: no change (D4 puts the abut
regions on the slot feature, and the kernel applies them).

### D9. Python instruction references of `ex_fault_2_fault_network` (SC-001)

`tests/native/make_instruction_fixtures.py`: add the row
`"ex_fault_2_fault_network": ["fault_1", "fault_2"]` to `FAULT_CASES`. Run the
script for the 2 new names. It writes
`packages/loop_model_core/tests/data/instructions/ex_fault_2_fault_network__fault_1.json`,
`..__fault_2.json` and `ex_fault_2_fault_network__faults.fields.npz`. If the
Python reference of `fault_1` records a region in its instruction data, the
script ignores it: the instructions have no region (FR-005).

`tests/instructions_fault.rs`: 2 macro rows,
`golden_support_ex_fault_2_fault_1, golden_ex_fault_2_fault_1:
"ex_fault_2_fault_network", "fault_1";` and the same for `fault_2`. The
differences of spec 019 FR-002 apply, as for the other rows.

### D10. New golden case `an_abutting_fault` (SC-004)

`tests/model_golden/analytic.py`, new function `_abutting_fault()`, in `MODELS`
as `"abutting_fault"`, with a check `_check_abut` in `_CHECKS`. Box: the
analytic box (0 to 1000, 0 to 1000, 0 to 500).

- `fault_b` (abutted): plane x = 500; value 0 rows at y in `_XY`, z in
  {150, 250, 350}; 5 normal rows (1, 0, 0). `create_and_add_fault("fault_b",
  0.0, fault_center=(500, 500, 250), fault_normal_vector=(1, 0, 0),
  fault_slip_vector=(0, 0, -1), major_axis=1200.0, minor_axis=200.0,
  intermediate_axis=1000.0)`. Its support is narrow in x, so the grid cells with
  x far from 500 are outside it.
- `fault_a` (abutting, side 1): plane y = 600; value 0 rows at x in
  {550, 650, 750, 850, 950}, z in {150, 250, 350}; 5 normal rows (0, 1, 0).
  `create_and_add_fault("fault_a", 60.0, fault_center=(750, 600, 250),
  fault_normal_vector=(0, 1, 0), fault_slip_vector=(0, 0, -1), major_axis=1200.0,
  minor_axis=300.0, intermediate_axis=1000.0, faultfunction=FaultDisplacement(
  gx=Composite(Ones(), Zeros()), gy=Ones(), gz=Ones(), scale=1.0))`. Then
  `model["fault_a"].add_abutting_fault(model["fault_b"], positive=True)`.
- `strati`: value rows at z0 in {150, 250, 350} with value z0, at x in {100,
  300} for each y of `_XY`, and at x in {700, 900} for y in {100, 300}; 4 normal
  rows (0, 0, 1). `create_and_add_foliation("strati", faults=[model["fault_a"]])`.
  All data of `strati` are where Python and the engine agree: on the negative side
  of `fault_b` (no value of `fault_a` there in both) or on the foot wall of
  `fault_a`. So the solved `strati` is the same in both.
- `_check_abut`: with `horizon_depth`, the depth of the value 250 at (550, 800)
  is 310 (corrected, see "Answers") and at (550, 400) and (300, 800) is 250, each within `_THROW_TOL`.
- Register `an_abutting_fault` in `ANALYTIC_CASES`, `NAMES`, `ANALYTIC_IDS` and
  in the 2 stage files (sorted). Write the case with `python -m
  tests.model_golden.regenerate --write --reason "spec 023: abutting fault with a
  displacement" --case an_abutting_fault`.
- The task prints and records: the support box of `fault_b` (from
  `model["fault_b"]` support), the count of grid cells of the 100 x 100 x 50
  grid where `nan::fault_b__0` is true, and the count of those cells where the
  engine side and the Python side of `fault_a` differ (expected: not 0). If the
  first count is 0, stop and report (the case cannot test the exclusion).

## Components and files

Rust paths without a prefix are under `packages/loop_model_core/`.

| File | Change | Stage |
|---|---|---|
| `src/fault/region.rs` | D1 | S1 |
| `src/history/mod.rs` | D2 | S2 |
| `src/instructions/mod.rs` | D3 | S3 |
| `src/api.rs` | D3 (reasons), D5, D6 (call) | S3, S4 |
| `src/extents.rs` | D1 (test arm), D4, D6 | S4 |
| `src/load.rs` | D4 callers, D8 | S4, S6 |
| `src/impact.rs` | D7 | S5 |
| `src/edit.rs` | D7, OP1 | S5 |
| `tests/update_abutting_fault.rs` (new) | stated cases of S3 to S6 | S3 to S6 |
| `tests/golden_abutting_fault.rs` (new) | SC-002, SC-003, SC-004 golden | S7 |
| `tests/instructions_fault.rs` | D9 rows | S7 |
| `tests/{update_fault, instructions, solved_fields, update_foliation, unconformity, update_faulted_fault}.rs` | D3 test changes | S3 |
| `tests/{impact, edit}.rs` | D7 test changes | S5 |
| `tests/data/instructions/ex_fault_2_fault_network__*` (new) | D9 | S7 |
| `tests/native/make_instruction_fixtures.py` | D9 | S7 |
| `tests/model_golden/{analytic.py, cases.py, test_analytic.py, test_cases.py}`, `tests/model_golden/stages/{010,011}.yaml`, `tests/model_golden/cases/an_abutting_fault/` (new) | D10 | S7 |
| `specs/023-native-abutting-fault/{baseline.md, verification.md}` | records | first, last |
| `ROADMAP.md` | step 6 line, decision lines | last |

No change: `src/fault/restore.rs`, `src/fault/mod.rs`, `src/history/resolve.rs`,
`src/model/eval.rs`, `src/save.rs`, `src/instructions/fault.rs`, the Python
package.

## Test strategy

**Kernel** (`fault/region.rs`, unit tests, S1). Copy the `field` and `chain`
helpers of the `restore.rs` tests. Chain: fault 0 = B with coordinate 0 = `x -
5` on a grid that covers x in 3 to 7 only (outside: NaN, as a field outside its
support), normal (1, 0, 0), centre (5, 0, 0); fault 1 = A with `regions[0] =
[Region::Abut { positive, fault: 0, .. }]`.

- SC-010 (synthetic case of "Before the plan"): at (8, 8, 5) (outside the
  support of B, positive side): side 1 contains, side -1 does not. At (2, 8, 5)
  (outside, negative side): side 1 does not, side -1 contains. At (6, 4, 5)
  (inside, positive): side 1 contains. So the kept side does not change at the
  edge of the support. Also `Region::Sign` with the same data at (8, 8, 5) and
  `positive: true` does not contain (the Python sign stays for the Python path).
- A point on the plane of B (value 0): neither side. A NaN point: neither side.
- `frame_value(1, 0, p)` is NaN on the other side; `frame_value(1, 1, p)` and
  `(1, 2, p)` are finite there; `displacement(1, ..)` is 0 there.
- A forced side `Side::Hanging` of B at a point on the negative side: side 1
  contains (as `Sign`).

**Load error** (`history/mod.rs` unit tests, S2): D2.

**Stated cases** (`tests/update_abutting_fault.rs`; names start with the stage
`s3_`, `s4_`, `s5_`, `s6_`). Helpers copied from `tests/update_fault.rs`
(`options`, `engine`, `fault`, `plain`, `with_keys`, `recipe_text_raw`,
`with_fault_events`) and the horizon depth search (bisection on
`evaluate_feature` along z, as `horizon_depth` in `analytic.py`). Base model
`abut(side)`: the geometry of D10 (B plane x = 500, displacement 0; A plane y =
600, displacement 60, uniform profile, abuts B on `side`; foliation F with
`faults: ["A"]`, data as D10), inline data, FDI, `nelements` about 20000.
Variants: `abut_b40(side)` with B displacement 40 and F with `faults: ["A",
"B"]`.

- S3 (blocked rule): `s3_an_abut_blocks_no_fault` (US1 scenario 1 part, FR-001):
  `update` passes; `report.not_built_events` is empty; `fault_instructions("A")`
  and `("B")` are `Ok`. `s3_instructions_do_not_change_with_an_abut` (US1
  scenario 7, FR-005): the instructions of A equal those of A in the recipe with
  no abut (geometry, support, rows, shell regions empty). `s3_an_abut_on_a_blocked_fault_blocks_the_abutting_fault`
  (US1 scenario 10, FR-015, SC-013): B splays from E: A and F are blocked; 1
  warning "fault A is blocked: it abuts the fault B, which is blocked".
  `s3_a_splay_stays_blocked`, `s3_a_domain_fault_stays_blocked` (FR-016,
  SC-013). `s3_an_abut_with_no_side_is_a_load_error` (US1 scenario 8):
  `Model::from_recipe_str` with an abut with no side gives `Recipe` with A and B
  in the text.
- S4 (build), each with a stated result:
  - US1 scenarios 1 to 3: `built` has B before A; side 1: `evaluate_fault_frame("A",
    0, ..)` is finite at (700, 800, 250) and NaN at (300, 800, 250); side -1: the
    reverse. `evaluate_fault_displacement("A", ..)` is 0 at the point of the
    other side and its magnitude is 60 within 5 % at the point of the kept side.
    `evaluate_displacement` is the sum.
  - US1 scenario 4: coordinates 1 and 2 of A are finite on the other side, and
    equal to the values of the same model with no abut within `1e-9` of their
    range (FR-002).
  - FR-013: `evaluate_feature("A", ..)` is NaN at the point of the other side
    (the slot feature has the region).
  - SC-004 (stated): the depth of the horizon 250 of F at (700, 800) is 310 ± 3 (corrected from 190, see "Answers")
    and at (300, 800) is 250 ± 3 (side 1); with side -1 the depth at (300, 800)
    is 250 (A has no data there, so no offset) and at (700, 800) is 250 ± 3. The
    unit ids at (700, 800, 220) and (300, 800, 220) differ for side 1 and are equal
    for side -1.
  - US2 scenario 1 with `abut_b40`: F is restored by B on all of its positive
    side inside its support and by A only on the kept side (stated depths).
  - SC-010 (engine): B with `major_axis` 300 and `minor_axis` 100. Read the
    support box of B from `fault_instructions("B")` (job grid origin, step,
    nsteps). Point `p` = (max x of the box + 0.25 * (1000 - max x), 610, 250);
    the test asserts that `p` is inside the support of A. Side 1:
    `evaluate_fault_frame("A", 0, p)` is finite; side -1: NaN. The mirror point
    on the negative side gives the reverse.
  - SC-011 (FR-010): A abuts B on side -1, but all data of A are on the positive
    side of B: 1 warning that has "A", "B", "side -1" and "other side". Side 1: no
    such warning.
  - SC-006: (a) C displaces B (B `faults: ["C"]`, spec 022), A abuts B: the mask
    of A follows B read through C: at a point where C moves B across the point,
    the side follows the moved B (stated point and result). (b) A abuts B and D
    (2 entries): A has values only where both keep it (4 stated points). (c) A
    abuts B and B abuts D: A at a point where B has no value because of the abut
    of B: the plane of B decides (stated point).
  - SC-012 (FR-017): C displaces A (A `faults: ["C"]`), A abuts B: `update`
    passes, no fault is blocked; the mask of A is on the kept side; the
    displacement of A at a stated point equals the displacement of A read at the
    point restored through C (`snapshot().chain.displacement`).
  - SC-007 (FR-006, FR-007): A with `interpolatortype: PLI` and B FDI; then A FDI
    and B `P2`: the mask at the 2 stated points of US1 scenario 1. F with PLI, then
    with P2: the depth of the horizon 250 at (700, 800) is 310 ± 5.
  - An abutting fault with displacement 0: no foliation moves; the mask applies.
- S5 (SC-005, SC-009): for each row of the D7 table, `edit(..)` returns the stated
  `Impact` (names and effects in build order) and `update()` gives the stated
  `built`. After a side change, the snapshot frame of A and of B are the same
  `Arc` values as before (no solve: `Arc::ptr_eq` on the frame fields, or equal
  values) and the mask of A has the new side. US3 scenario 3: after a data edit of
  B, the mask of A uses the new B.
- S6 (SC-008): `abut_b40(1)`; `update`; `save_with_fields`; load with a factory
  that panics: 0 solves, `stale()` empty, equal `evaluate_ids`, values and
  displacements within `1e-8 *` the largest box side, the same mask at the stated
  points. A fields file without `B__0..2`: A stays stale.

**Python references** (`tests/golden_abutting_fault.rs`, S7). Helpers copied from
`tests/update_fault.rs` (`case_dir`, `v3_recipe_of`, `golden`, `npz_names`,
`npz_bytes`, `cell_centres`, `surface_distance`).

- SC-002: `golden("ex_fault_2_fault_network")`; points = cell centres of the 100
  x 100 x 50 grid (x slowest); for each fault and coordinate: NaN of
  `evaluate_fault_frame(fault, c, points)` against `nan::<fault>__<c>`. Leave out a
  point within `margin` (`1e-3 *` the largest box side) of the nearest point of
  `surface::fault_2__0@0.0`, within `margin` of a face of the support box of a
  fault (from `fault_instructions`), or where `nan::fault_2__0` is true. Pass: 0
  differences; the test fails if no point is compared.
- SC-003: for each point `s` of `surface::fault_1__0@0.0` whose grid cell has
  `nan::fault_2__0` false: `surface_distance(engine, "fault_1", s) <= margin`.
- SC-004 (golden): `golden("an_abutting_fault")`; the same mask test for
  `fault_a` and `fault_b`; `evaluate_ids` against `ids`;
  `evaluate_fault_displacement` against `displacement::<fault>` within `1e-3 *`
  the displacement of the recipe (as `gold_uncut_displacements_are_the_reference`);
  values of `strati` within the tolerance of the 019 golden tests. Leave out the
  points of SC-002 and the points within `margin` of a unit boundary. The test
  also counts the left-out points where `nan::fault_b__0` is true and asserts the
  count is not 0 (the case has points outside the support).
- A failed comparison: keep the tolerance, measure, report, ask the maintainer.

**Commands**: in `packages/loop_model_core`: `cargo test --release` (also
`--features parallel`), `cargo clippy --all-targets -- -D warnings`,
`cargo fmt --check`; `cargo check --all-targets` in
`packages/loop_model_core_py`; from the root:
`python3 packages/loop_common_core/tools/check_layers.py`, `pytest`,
`pytest -m golden_slow`, `ruff check LoopStructural packages`.

## Requirement coverage

| Requirement | Design | Test |
|---|---|---|
| FR-001 | D3, D5 | S3 `s3_an_abut_blocks_no_fault`, S4 |
| FR-002 | D1, D4 | kernel tests, S4 scenario 4 |
| FR-003 | D1, D2 | kernel (value 0), S2, S3 load error |
| FR-004 | D1, D4 | SC-010 kernel and engine |
| FR-005 | D5 | S3 instructions test, SC-001 |
| FR-006 | D4 | SC-007 |
| FR-007 | D5 | S4 SC-004 (stated), SC-007 |
| FR-008 | D5, D7 | S5 |
| FR-009 | D7 (OP1) | S5 |
| FR-010 | D6 | SC-011 |
| FR-011 | D1 | SC-006 (a), (c) |
| FR-012 | D8 | SC-008 |
| FR-013 | D1, D4 | S4 displacement and `evaluate_feature` |
| FR-014 | all | Rust tests run with no Python |
| FR-015 | D3 | SC-013 |
| FR-016 | D3 | SC-013 |
| FR-017 | D5 | SC-012 |
| SC-001 | D9 | `instructions_fault.rs` rows |
| SC-002 | D5, D9 | `golden_abutting_fault.rs` |
| SC-003 | D5 | `golden_abutting_fault.rs` |
| SC-004 | D5, D10 | S4 stated tests; `golden_abutting_fault.rs` |
| SC-005 | D7 | S5 |
| SC-006 | D1, D5 | S4 |
| SC-007 | D4 | S4 |
| SC-008 | D8 | S6 |
| SC-009 | D7 | S5 side change |
| SC-010 | D1 | kernel test, S4 engine test |
| SC-011 | D6 | S4 |
| SC-012 | D5 | S4 |
| SC-013 | D3 | S3 |

Gaps and limits:

- SC-002 and SC-003 on `ex_fault_2_fault_network` cannot show the plane sign
  (0 points outside the support). SC-010 and the new golden case cover it.
- The new golden case compares with Python only where Python and the engine
  agree by design (the data of `strati` avoid the difference zone, and the
  points where `fault_b` has no value are left out).
- OP3: the median uses the prepared rows, not the rows that the Python builder
  adds. The warning can differ from Python near a median of 0.
- OP4: an edit of the displacement of B gives a new solve of each feature that
  only A acts on.
- D5 step 2 clones the `Fault` of each kept abutting fault once in each update
  (`Arc::make_mut`) when B has a new index. No time gate.
- SC-007 compares PLI and P2 with stated depths, not with Python.

Not verified, the build must check early:

- `FaultGeometry::center` is in world coordinates, as the points of the chain
  (the geometry rows use it with the prepared rows). If it is in the local frame,
  `abut_planes` converts it with the frame of the bounding box, and T010 reports
  this.
- `make_instruction_fixtures.py` writes the 2 faults of
  `ex_fault_2_fault_network` with no change of its fault code.
- The Python support of `fault_b` in D10 is narrow enough that some grid cells
  are outside it (the fixture task checks this).
- The spec 022 names exist on the base (T001 checks).

## Cascade

- Spec 016 FR-007 already has the note of the 2 new rows (cascade of
  2026-12-10). T013 implements them. `ROADMAP.md` records the change of a built
  spec (T020).
- Spec 019 FR-002 item 7 already has the plane sign (cascade of 2026-12-10).
- Spec 022: its tests that use `abuts` as a blocked link change to `splays`
  (T007). Its FR-017 and its edge case already have the note.
- Spec 024 (splays): after this spec, a splay is the only stated fault link
  that is still blocked. The tests of T007 use it; spec 024 changes them again.

## Handover

For spec 024 (splays), 026 (domain faults and regions) and later specs:

- **Kernel.** `Region::Abut { positive, fault, normal, centre }`: the side of a
  fault, with the plane sign of the field outside its support. A splay of spec
  024 that needs a side region can use it.
- **Planes.** `extents::{AbutPlane, AbutPlanes, abut_planes}`. The plane of a
  fault comes from `fault_geometry`, with no solve.
- **Regions.** `refresh_faults(recipe, names, indices, fault_indices, planes,
  model)` is the one writer of `Fault::regions`: `regions[0]` = cuts and abuts,
  `regions[1]` and `regions[2]` = cuts. `apply_extents(recipe, blocked, indices,
  fault_indices, model)` copies `regions[0]` to the slot feature of a fault. A
  new region kind on a fault adds its items there.
- **Build.** A kept fault gets its relation regions again at its turn in the
  build order (D5 step 3). A relation that changes only a mask gives
  `ExtentOnly`, not `NewSolve` (D7).
- **Blocked rule.** `blocked_features` blocks a fault for `splays` and `regions`
  only, and a fault whose abutted fault is blocked. Spec 024 removes `splays`.
  `abut_block_reasons` gives the reason text.
- **Warnings.** The FR-010 text of D6 and the FR-015 text of D3, in
  `UpdateReport::warnings`.
- **References.** `tests/model_golden/cases/an_abutting_fault/` and the
  instruction fixtures of `ex_fault_2_fault_network`.
