# Implementation plan: Build unconformities in the Rust engine

**Feature**: `018-native-unconformity` | **Date**: 2026-12-09 | **Spec**: [spec.md](spec.md)

## Start condition

Specs 016 and 017 are built on the build branch. This plan is made against that
code, not against their plans. All `file:line` references are to it.

## Open points

| Id | Question | Recommended default | Blocks |
|---|---|---|---|
| OP1 | SC-001 says that the instructions include the source, value and side of each cut and restriction. A `Job` has no place for them before a solve: `Region` holds a solved field and no source name (`fault/region.rs:23-33`). Also, Python makes no job for a cut foliation whose base is not built (`_native_build.py:270-282`). So SC-001 cannot be met with the `Job` alone. | The instructions of a foliation are its `Job` **and** the list of `Engine::extents` (D2). The fixture script reads the Python cuts from `feature.regions`, then clears that list and makes the job. Regions change only the evaluation shell of a Python job, which is not compared. | D2, the fixtures. |
| OP2 | A PLI or P2 base needs a change of the public type `Region::Unconformity`: `field: GridField` becomes `field: Arc<SupportField>`. This breaks code that makes this variant: the Python binding and 3 test files. | Accept the change. A second variant for meshes would double the code that spec 019 changes. | D1. |
| OP3 | The column can have 2 markers with no unit between them. Which marker is compared with the group above? | Only the marker immediately below the lowest unit of the group. The lower marker has no group immediately above it. | D5. |
| OP4 | `mark_changed` of a base also marks each foliation that it cuts as stale (`api.rs:648-666`), so the next update solves them. A cut needs no new solve. | Keep it. `mark_changed` is not an edit (FR-007 is about edits), and it is the 017 behaviour. | Nothing. |

## Answers

2026-12-09, maintainer: "accept all". OP1 to OP4 take their recommended
defaults.

After this plan, SC-001 of the spec was changed to agree with OP1: a job holds
no cut, and a separate query gives the cuts. The text of OP1 in the table shows
the earlier form of SC-001.

## Summary

A cut and a base restriction are applied **after** the solves, in one pass over
the snapshot. The pass reads the definition and copies the solved field of each
source into a region of each target. Jobs keep an empty region list. So the
build order does not matter, an edit of extents needs 0 solves, and the load
uses the same pass. The blocked rule and the unsupported event rule lose their
unconformity cases. The update report names column disagreements.

## Facts confirmed in the code

- The load drops the restriction of a base. `model_from_fields` loads a
  foliation with no `cut_by`, and a base has none, with `regions: Vec::new()`
  (`load.rs:634-646`). A foliation with a cut is not loaded.
- `Region::Unconformity` holds a **copy** of a field, only of type `GridField`.
  `build_features` fills only an empty (own) grid field (`model/build.rs:1045-1058`).
  A mesh job copies the shell regions with no change (`model/build.rs:733-742`).
- Job dependencies ignore regions (`model/build.rs`, `dependencies`).
- Outside a region, values and gradients are already NaN (`model/eval.rs`).
  A NaN source value is outside for both sides, and the limit is inclusive
  (`fault/region.rs`, `v <= value`, `v >= value`).
- Each edit of a cut or of an unconformity gives only `ExtentOnly`
  (`edit.rs:666-866`). With no `JobSource`, `edit` marks no such feature stale
  (`api.rs:486-492`).
- The Python builders do not read `regions` when they make data rows.

## Technical context

- Rust 2021, crate `packages/loop_model_core`, feature `recipe`. No Python at
  build time or run time. No new dependency. `loop_common_core` does not change.
- The recipe format and the `.fields.npz` format do not change.
- Layer rules (`tools/check_layers.py`) do not change.

## Constitution check

| Rule | Status |
|---|---|
| Test: `pytest` | Met. Fixture and Python-load tests are in `tests/native/`. |
| Format: `black .` | Met for the changed Python files. |
| Lint: `ruff check LoopStructural packages` | Met. No production Python changes. |
| Merge gate | Met: `pytest` and `ruff` before merge. |
| Numpy docstrings, type hints, py39 | Met in the Python scripts. |
| `ROADMAP.md` is the source of truth | Update step 3 when the stage completes. |
| Independent, reversible stages | Met: S1 to S4 below. |
| `GeologicalModel` API boundary | Met: no change. |
| QGIS plugin separate | Not affected. |
| Specs under `specs/NNN-name/` | Met. |
| release-please per path | Not affected. |
| Amendments by pull request | No amendment. |

## Design decisions

### Stage order

| Stage | Content | Needs |
|---|---|---|
| S1 | Region type (D1) | OP2 |
| S2 | Extents, blocked rule, events, update (D2 to D4) | S1, OP1 |
| S3 | Disagreements (D5) | S2, OP3 |
| S4 | Load, save, Python checks (D6) | S2 |

### D1. Region over any support (FR-003)

`src/fault/region.rs`:

```rust
Unconformity {
    field: std::sync::Arc<SupportField>, // was GridField
    faults: Vec<usize>,
    value: f64,
    sign: bool, // true: keep field <= value
}
```

`contains` calls `FieldEval::value` on the field. `SupportField` handles the
local frame of a grid and of a mesh. Callers to change:

- `model/build.rs` (own-field fill): fill only when the field is
  `SupportField::Grid` with no values; the new value is
  `Arc::new(SupportField::Grid(grid_field.clone()))`.
- `loop_model_core_py/src/lib.rs` (`parse_region`):
  `Arc::new(SupportField::Grid(parse_grid_with(..)?))`. No change of Python
  behaviour.
- `tests/{model_eval,fault_restore,model_build}.rs`: the same wrap.

### D2. Extents (`src/extents.rs`, new; FR-001, FR-002)

```rust
/// One limit of a feature: it has values only where the solved field of
/// `source` is on the side `keep` of `value`.
#[derive(Debug, Clone, PartialEq)]
pub struct Extent {
    pub source: String,
    pub value: f64,
    pub keep: Keep,
}

pub(crate) fn extents_of(recipe: &Recipe, feature: &str) -> Vec<Extent>;

/// Set the regions of each foliation of `recipe` that is not in `blocked` and
/// has a field. Return the names of the foliations that lose their field
/// because a source has none.
pub(crate) fn apply_extents(
    recipe: &Recipe,
    blocked: &BTreeSet<String>,
    indices: &HashMap<String, usize>,
    model: &mut Model,
) -> Vec<String>;
```

`extents_of`, in this order (the Python order of `feature.regions`):

1. For each entry of `model.unconformities` with `feature` equal to the name, in
   list order: `source` is the feature itself; `keep` is `Above` for
   `Erosional` and `Below` for `Onlap`.
2. For each `cut_by` entry of the feature: `source`, `value` and `keep` as
   written. An entry of the list is not necessary.

It works for each feature kind. It makes no cut from order or age.

`apply_extents`:

1. First compute all changes from the input model, then apply them. A region
   reads the **raw** field of its source, so no order of targets is necessary.
2. Make one `Arc<SupportField>` for each source slot (a clone of
   `Feature::field`), shared by all targets.
3. Region: `Region::Unconformity { field, faults: source.order.clone(), value,
   sign: keep == Keep::Below }`. `source.order` is empty in this spec.
4. Skip a target with no extent and no region. Else replace the whole region
   list with `Arc::make_mut(slot).regions = regions`. A removed cut thus
   disappears, and a new solve of a base gives a new copy.
5. A source with no field: set the target slot to `None` and return its name.

shortcut: each update clones the field of each source, also for a column edit.
This is a memory copy. Add a cache only if a measurement shows a need.

Public accessor (OP1), in `src/api.rs`:

```rust
/// The cuts and base restrictions of a foliation. It solves nothing.
pub fn extents(&self, feature: &str) -> Result<Vec<Extent>, ModelError>;
```

Errors as `instructions`: `UnknownFeature`, `UnsupportedEvents` (not a
foliation), `Blocked`. `make_job` does not change its shell: `regions: []`.

### D3. Blocked foliations and unsupported events (FR-004, FR-010)

`src/instructions/mod.rs`:

```rust
pub(crate) fn blocked_foliations(recipe: &Recipe) -> BTreeSet<String>; // was &Definition
```

1. Blocked at start: a `Foliation` with a fault, a `regions` entry, a `frame`
   block, a `fold` block, or a cut whose source is not a `Feature::Foliation`.
2. Repeat until no change: add each foliation with a cut whose source is
   blocked. (A cycle of cuts is already a load error.)

A base is not blocked for that reason. A cut is not a reason by itself.

`src/api.rs`, `unsupported_events(def)`: leave out a `Foliation` event, and an
`Unconformity` event whose `name` is a foliation that is not blocked. All other
events stay. A cut of a fault: the fault is an unsupported event itself, so
unit ids and the save of fields still fail. A cut from a fault source: the event
has the name of the fault.

### D4. Update (`src/api.rs`, `Engine::build`; FR-005, FR-007)

With no `JobSource`, after the solves and after the removal of blocked and
removed slots, and before `column_groups`:

```rust
let lost = apply_extents(self.definition.recipe(), &blocked, &indices, &mut model);
```

`lost` is empty here, because each source of a foliation that is not blocked is
itself not blocked and is built. Nothing else changes:

- The build set is the 017 set (stale, or no field). So an add, a remove or a
  change of a cut or of an unconformity builds nothing (story 2).
- The pass runs on each update, also with 0 jobs. This refreshes the extents
  after an edit of extents only, and after a new solve of a base.
- `apply_extents` cannot fail, so the undo of 017 does not change.
- With a `JobSource` the pass does not run: the caller gives the regions in the
  job shell, as today.
- `Model::build_features` and the job dependencies do not change.

Limit: `SetUnconformity` changes the type of the list entry and the value of
each cut. It does not change the `keep` side of a cut (016: a relationship is
explicit). So a type change moves only the restriction of the base.

### D5. Column disagreements (FR-006)

`src/api.rs`, outside the `engine` module (it compiles with no `recipe`
feature, so it uses no recipe type):

```rust
#[derive(Debug, Clone, PartialEq)]
pub struct Disagreement {
    /// The name of the column marker.
    pub marker: String,
    /// True for an onlap marker, false for an erode marker.
    pub onlap: bool,
    /// The foliation of the group immediately above the marker.
    pub feature: String,
}
// new field of UpdateReport:
pub disagreements: Vec<Disagreement>,
```

`src/groups.rs`:

```rust
pub(crate) fn column_disagreements(recipe: &Recipe) -> Vec<Disagreement>;
```

For each group of `column_group_units`: take the element index of its lowest
unit. Continue only if the element below it is a marker (OP3). The feature is
`group_mapping[key]`, else the feature named `key`; it must be a foliation of
the recipe. Take the entries of `model.unconformities` with that feature (cuts
are not entries). Report when there is at least one entry and none has the type
of the marker (`Erode` matches `Erosional`). The order of the result is the
order of the groups.

`update` fills the field on each successful update, with and with no
`JobSource`. A disagreement never gives an error.

Public API: `blocked` is already in the report, and its content only becomes
smaller. The new field `disagreements` breaks only code that makes or fully
destructures an `UpdateReport`. In the repository only `api.rs` does. No 017
test reads the whole struct.

### D6. Load and save (FR-008)

`src/load.rs`, `model_from_fields`:

- `let blocked = blocked_foliations(recipe);`
- A `Foliation` is loaded when it is not in `blocked` and the file has its
  field. This replaces the test of `cut_by`, `regions`, `faults` and `fold`. A
  foliation with a `frame` block is now not loaded (it is blocked). The fault
  arm does not change.
- Before `column_groups`: call `apply_extents`, and remove each returned name
  from `indices`, so that it stays stale.

The writer does not change. The file has the raw field of each foliation, also
of a cut foliation with no value left. The recipe holds the cuts. This is the
file that Python reads: `_interpolated_builders` takes the builder of a base
one time (`_recipe_io.py`). `save_with_fields` passes for a model with
unconformities because of D3.

`src/lib.rs`: add `mod extents;` and `pub use extents::Extent;` (feature
`recipe`), and `pub use api::Disagreement;`.

## Components and files

All Rust paths are under `packages/loop_model_core/`.

| File | Change |
|---|---|
| `src/extents.rs` (new) | D2 |
| `src/fault/region.rs`, `src/model/build.rs` | D1 |
| `packages/loop_model_core_py/src/lib.rs` | D1 |
| `src/instructions/mod.rs` | D3 |
| `src/api.rs` | D2 to D5, doc comments of `from_recipe_file` and `update` |
| `src/groups.rs` | D5 |
| `src/load.rs` | D6 |
| `src/lib.rs` | module and re-exports |
| `tests/unconformity.rs` (new) | extents, edits, disagreements, PLI and P2, save and load, golden comparisons |
| `tests/instructions.rs` | golden cases with cuts; blocked rule |
| `tests/update_foliation.rs`, `tests/engine_update.rs` | changed 017 expectations |
| `tests/model_eval.rs`, `tests/fault_restore.rs`, `tests/model_build.rs` | D1 |
| `tests/data/instructions/<case>__<feature>.json` (7 new) | reference jobs |
| `tests/native/make_instruction_fixtures.py`, `test_instruction_fixtures.py` | cuts, new cases, Python load |
| `ROADMAP.md` | stage status |
| `specs/018-native-unconformity/baseline.md`, `verification.md` (new) | test results before and after |

`.github/workflows/native.yml` does not change: it runs the pytest file.

### Changed 017 expectations

| Test | New expectation |
|---|---|
| `update_foliation.rs`, `us1_the_base_of_an_unconformity_is_blocked` | the base builds, has values only on its side, and unit ids work |
| `update_foliation.rs`, `us2_a_blocked_foliation_has_no_values_and_the_removal_of_its_cut_builds_it`, `us2_the_removal_of_the_last_cut_of_a_new_engine_builds_the_foliation` | block with a cut from a fault source; the base is built |
| `instructions.rs`, `rules_a_blocked_foliation_gives_blocked` | `base` and `cut` give a job; add a cut from a fault and a cut by a blocked foliation |
| `engine_update.rs`, `a_stale_feature_with_no_job_source_is_an_error` | the "no data" error names `base` |

## Test strategy

**Reference from Python** (SC-001). `make_instruction_fixtures.py` gets:

```python
CUT_CASES = {
    "an_erosional_unconformity": ("upper", "lower"),
    "ex_basic_4_multiple_groups": ("strati2", "strati"),
    "ex_basic_5_using_stratigraphic_column": ("strati2", "strati"),
    "ex_advanced_1_map_processor": ("supergroup_0",),
}
```

`NAMES` adds `<case>__<feature>`. For these, the script loads the model, writes
the new key `cuts` (`[{"source": r.parent.name, "value": r.value, "keep":
"below" if r.sign else "above"}]` for `r` in `feature.regions`), clears
`feature.regions`, then calls `make_job` (OP1). It solves nothing. `feature` is
in the file as today. The 6 present files do not change. The files of the
`strati` features are about 1.5 MB each.

`instructions.rs`: `golden("<case>__<feature>")` also compares
`engine.extents(feature)` with `cuts`, in order. The recipe folder is the part
of the name before `__`.

**Points with no value** (SC-001). `unconformity.rs` builds each of the 4 cases,
evaluates each foliation at the 100 x 100 x 50 cell centres (x slowest), and
compares `is_nan` with the array `nan::<feature>` of `reference.npz`. A point is
left out when, for a region of any built foliation, `|v - value| / |grad v|` is
at most `1e-3 * largest side`. `v` and `grad v` come from the field in the
region (`engine.model().features[i].regions`, a public field). The test fails
if no point is compared, or if no point with no value is compared.

**Unit ids** (SC-002, SC-006): `an_erosional_unconformity` and
`ex_advanced_1_map_processor`, from the recipe, with the array `ids`. Leave out
points near a cut (as above) or near a unit boundary: the same distance from the
raw field of each group feature to each finite `min_value` and `max_value`.

**Edits** (SC-003, story 2). One test for each: new value, new type, add an
unconformity, remove it, add a cut, remove it. Each asserts `report.built` and
`report.reports` empty, bit-equal values at points that stay, and the expected
NaN points and ids. Also: a data edit of a base builds the base only and moves
the extent of the cut foliation; a failed update restores the extents.

**Stated cases** (SC-004), with flat foliations (value = z - level):

- onlap: the base has values only at or below the value; the cut foliation with
  `keep: above` only at or above it; with a column, the unit ids follow both;
- PLI base and P2 base (small `nelements`): the NaN points of the cut
  foliation, away from the surface, are those above the level;
- one cut foliation with method PLI and one with P2;
- disagreement: erode marker over an onlap entry gives one `Disagreement`; no
  entry, an empty group and one entry of each type give none.

**Edge cases**: 2 cuts on one foliation; a cut that leaves no value; a cut with
no list entry; a list entry with no cut; a blocked base and a chain of 2 cuts
(report `blocked`); a cut from a fault source; a gradient is NaN where the value
is NaN; a point exactly on the value is kept by both sides
(`model_eval.rs`, a hand-made field). In the same test, a NaN source value is
outside for both sides. Also: a cut reads the raw field of its source, also
where the source itself has no value; the errors of `Engine::extents`; and with
a cut of a fault, unit ids and the save of fields still fail (FR-010).

**Save and load** (SC-005): FDI, PLI, P2. Save, load with a factory that panics,
`stale` empty, 0 solves, equal ids and equal NaN points, values within
`1e-8 * side`. Also: a loaded base keeps its restriction.

**Python load** (SC-005): new test
`test_python_loads_an_unconformity_model` in `test_instruction_fixtures.py`,
for `FDI` and `PLI`. It copies the recipe and `data.csv` of
`an_erosional_unconformity` to `tmp_path`, sets `interpolatortype` and
`nelements: 2000`, runs the example `build_recipe` (no change), loads in
Python with a build as a failure, and compares the values of `upper` and
`lower` (NaN equals NaN, `1e-8 * size`). Both must have finite and NaN values.

**Commands**: `cargo test --workspace --release`, the same with
`--features parallel`, `cargo clippy --workspace --all-targets -- -D warnings`,
`python packages/loop_common_core/tools/check_layers.py`, `pytest`,
`pytest tests/native/test_instruction_fixtures.py` (after `maturin develop`),
`ruff check LoopStructural packages`.

## Requirement coverage

| Requirement | Design | Test |
|---|---|---|
| FR-001 | D2, D4 | `unconformity.rs` |
| FR-002 | D2 | `unconformity.rs` (erosional and onlap) |
| FR-003 | D1, D2 | PLI and P2 cases |
| FR-004 | D3 | `instructions.rs`, `update_foliation.rs` |
| FR-005 | D1, D4 | values, gradients, ids |
| FR-006 | D5 | disagreement tests |
| FR-007 | D4 | edit tests |
| FR-008 | D6 | save and load, Python load |
| FR-009 | all | Rust tests run with no Python |
| FR-010 | D3 | ids and save tests |
| SC-001 | D2 (OP1) | fixtures, NaN comparison |
| SC-002 | D4 | reference ids |
| SC-003 | D4 | edit tests |
| SC-004 | D1, D2, D5 | stated cases |
| SC-005 | D6 | save and load, Python load |
| SC-006 | D4 | reference ids test |

Gaps and limits:

- No Python comparison of an onlap, or of a PLI or P2 base (spec, Risks).
- Python does not load a P2 model in these tests (SC-005 does not ask it).
- `ex_basic_4` and `ex_basic_5` prove no unit id: their reference ids are all
  -1. SC-002 does not name them.
- Not verified, the build must check early:
  - `make_job` runs for each feature of `CUT_CASES` after `regions.clear()`;
  - the base `strati2` of `ex_basic_4` and `ex_basic_5` has one data row (a
    value and a normal): its Rust solve must converge, else the update fails;
  - the NaN comparison passes with the stated margin;
  - `baseline.md` of 017 lists Python failures of the recipe round trip of
    `basic_4`, `basic_5` and `advanced_1_map_processor`
    (`test_recipe_examples.py`). Their cause is not known. No test of this plan
    uses a round trip of these cases.

## Handover

For spec 019 (faults):

- `Extent { source, value, keep }` and `extents_of(recipe, name)`
  (`src/extents.rs`). `extents_of` reads `cut_by` of each feature kind, so it
  also gives the cuts of a fault.
- `Region::Unconformity { field: Arc<SupportField>, faults, value, sign }` is
  the one region type for feature regions, `FaultShell::regions` and
  `Fault::regions`.
- Faulted base: `apply_extents` sets `faults` from `Feature::order` of the
  source, and `Region::contains` restores the point with them. So a foliation
  job that sets `FeatureShell::order` gives a cut that reads a faulted base with
  its faults.
- Cut fault: `apply_extents` changes only foliations and runs **after** the
  solves. A fault region is read during the build of the features that the
  fault acts on (data restore). So spec 019 must put the region, with a copy of
  the solved base field, into the fault before those jobs run. The 016 build
  order already puts the source of the cut first (`add_extent_edges`). A region
  is a copy: each new solve of the base must replace it.
- `blocked_foliations(recipe)` and `unsupported_events` are the two places that
  say what the engine cannot build. Spec 019 removes the fault conditions. A cut
  from a source that is not a foliation stays blocked.
- `model_from_fields` calls `apply_extents` after it has all fields.
