# Implementation plan: Geological history and stratigraphic column in Rust

**Feature**: `020-geological-history` | **Date**: 2026-12-09 | **Spec**: [spec.md](spec.md)

## Start condition

Build on `feat/018-native-unconformity`, after the merge of
`feat/017-native-foliation-build` (commit `cf394fb7`: `Engine` is now
`loop_model_core::Model`, the build result is `model::ModelSnapshot`) is
committed there. Specs 016 and 017 are built. Spec 018 is built except T020
(final checks). All `file:line` references are to the worktree
`../LoopStructural.rs-018` on 2026-12-09, with that merge not yet committed
(`src/api.rs`, `src/lib.rs`, `src/instructions/mod.rs` and
`tests/instructions.rs` were unmerged). The build must check each reference
again after the merge commit.

The repository has no `.specify/templates/plan-template.md`. This plan uses the
form of the plans of specs 016 to 019.

Cascade decision (row 13 of [cascade-impact.md](cascade-impact.md)): this plan
holds all code rework of the built specs 016, 017 and 018. Spec 019 is built
after this spec, on version 3 recipes (row 12).

## Open points

| Id | Question | Recommended default | Blocks |
|---|---|---|---|
| OP1 | **SC-001 cannot be met with the kinds of FR-007.** The `val` of a version 2 row is often not a unit boundary: `an_erosional_unconformity` `upper` has 350, 400 and 450, its units have the limits 0 and 100; `ex_basic_5` `strati` has -60, -250 and -330, its units have 60, 250 and 330; `ex_basic_4` `strati` has no unit in the column. A `top` or `base` observation cannot give these values. | Add the observation kind `value`: a row with its own `val`. It gives one value row in both modes. Only the converter writes it. The report gives the count of these rows. The maintainer adds `value` to FR-007. | D6 (converter), D9, SC-001. |
| OP2 | FR-009 adds the thicknesses "from the base of the group", but gives no value for that base. FR-027 makes an erode the base boundary of the group above, and the version 2 cut values are 300 (`an_erosional_unconformity`) and 1.0 (`ex_basic_4`, `ex_basic_5`). | Add the group key `base_value` (default 0.0). In values mode, the base boundary of the group is `base_value`. The converter writes the cut value there. | D3, D9, D6. |
| OP3 | FR-030 read word by word puts each group whose top unit has no thickness into interfaces mode. The top unit of the model is open above (FR-011) and needs no thickness. | Values mode needs a thickness for each unit of the group except its top unit. The top unit also needs one when an onlap is directly above the group (the onlap value is its top boundary). | D3, D9. |
| OP4 | FR-021 does not say the form of the schema. | The schema is the set of Rust types of D2 (`deny_unknown_fields`) and the checks of D3. Errors name the key path with the crate `serde_path_to_error` (new, small, pure Rust). No JSON Schema file in this spec. | D2. |
| OP5 | The spec does not say if a foliation can exist outside a group. The engine tests use such features, and `ex_basic_4`, `ex_basic_5`, `ex_basic_6` and `ex_basic_7` have foliations that are not in the version 2 column. | Permit **free features**: a declared feature that no group names. It keeps its explicit `faults`, `cut_by` and `regions`. A `cut_by` entry that names the feature itself is its own restriction (it replaces the version 2 list entry). The history derives no relation for a free feature. | D2, D3, D6. |
| OP6 | Version 2 test recipes that the rules of FR-027 cannot express: in `ex_basic_6` and `ex_basic_7_a` to `d`, `strati4` has no unconformity to its neighbour group, the column order contradicts the cuts, and `nconf` and `strati3` are not in the column. Units that lie fully below an erode value are never visible. | Use the converter rules R1 to R10 (D6): a column group with no possible unconformity to the group below becomes a free feature; units fully below the base value are dropped; each change is in the converter report. SC-001 and SC-002 then pass. The unit ids of these cases change (see "Changed references"). | D6, SC-001, SC-002. |
| OP7 | PLI and P2 have no interface or inequality rows (017 D3 step 6 gives an error). The spec does not say what happens to interfaces mode and `inside` rows with these methods. | An `inside` row of a mesh group is excluded with a reason. A mesh group in interfaces mode is blocked with a reason. | D9. |
| OP8 | The 017 rule makes a pair row for each two rows of different ids, with a limit of 100 000. Interfaces mode with 5 000 contacts for each boundary gives 25 000 000 rows. | Order rows from observations use a chain: each row of an id is paired with the first row of the next id, and the first row of an id with each row of the next id. The raw `pair_id` column of a free feature keeps the 017 rule. | D9. |
| OP9 | Fold and intrusion placeholders are events that the model cannot build. With the 017 rule, `evaluate_ids` then fails for each model with a placeholder. | They are in `UpdateReport::not_built_events`. They do not make `evaluate_ids` fail, because no group uses them in this spec. | D10. |
| OP10 | Edge case "two faults of one level intersect and have no stated relation: a warning after their frames are built". The model builds no fault frame before spec 019. | `History::levels` gives the levels. Spec 019 adds the warning (Handover). It is a gap of this spec. | Nothing. |
| OP11 | A derived group needs a stable name, for its function and for `acts_on`. | The group block of a unit gives the name. With no block, the name is the name of the oldest unit of the group. Before each history edit, the edit writes this name into a block on the oldest unit of each group that has no block, so that a later edit does not change the name. | D3, D12. |
| OP12 | "The events of one level have no age order" and FR-016 "then the order of the history" disagree for two faults of one level. | Within a level, the history order is only the tie-break of the restore order. It gives no relation and no check. | D4. |
| OP13 | FR-008 does not say where the filter is kept. | In the group block (`exclude`), so that the build and the save use it. | D2, D9. |
| OP14 | An erode at position p truncates each fault before p (FR-026). Python treats a fault that acts on the group above the erode as younger and does not truncate it. With `acts_on` a fault before p can act on that group. | Follow the position. The converter writes `truncates` when the version 2 cuts differ. | D4, D6. |

Smaller decisions with no open point: the spread of a set of values is
`max - min`; the median of an even count is the mean of the two middle
values; the open side of an `inside` row in values mode is `OPEN_BOUND`
(1.0e300), because the 017 rows refuse an infinite bound.

## Answers

2026-12-09, maintainer: OP1 to OP14 take their recommended defaults. OP1:
add the observation kind `value`. OP3: the top unit of a group needs no
thickness, except under an onlap. OP5 and OP6: free features are permitted,
and the converter makes them and reports each change.

2026-12-09, orchestrator (build of T008): in `HistoryGroup::below` and
`HistoryGroup::above`, the `String` is the name of the unconformity event (not
the name of the neighbour group). The history order gives the neighbour group.

2026-12-09, orchestrator (build of T015; for maintainer review): R1 addition.
A column group whose mapped feature is not a foliation or folded foliation of
the recipe (for example `an_dipping_plane`: only a Basement unit and an
unmapped `Group_0`) is skipped: its units are dropped and a note names them.
Version 2 gives no unit to such a group (`src/groups.rs`), so the result does
not change. Without this, 24 golden cases do not convert.

2026-12-09, maintainer (build of T021): T021 also owns the test modules of
`src/instructions/mod.rs` and `src/save.rs` (their helpers load a version 3
source) and the derives `Debug, Clone` of `CutSlot` and `CutPlace` in
`src/history/resolve.rs`.

2026-12-09, orchestrator (default answer, build of T028): the lib test
`json_save_writes_null_for_a_missing_number_after_an_edit` fails from T028
until T027 moves the data edits to the version 3 source. T027 must make it pass.

2026-12-09, orchestrator (default answer, build of T024): T024 also owns the
`ModelSnapshot` literal in the tests of `src/model/fold.rs` (new field
`basement`).

2026-12-09, orchestrator (default answer, build of T026): T026 also owns the
`blocked_foliations` call in `src/load.rs` (new `seeds` argument). The T025
test `us1_the_rows_of_the_model_table_and_of_a_unit_table_are_both_used` used
the `top` row of the top unit of the model, which D9 step 2 excludes; the test
is corrected to keep D9.

2026-12-09, orchestrator (default answer, build of T029): the converter used
the version 2 column types of `recipe.rs` (`UnitEntry`,
`ModelSection::stratigraphic_column`). T029 also owns
`examples/convert_recipe/convert.rs`, where it adds private copies of the
version 2 column types that the converter reads (plan D6: the converter reads
version 2 as a serde value).

2026-12-09, orchestrator (build of T046): `unit_of` gave -1 above the base of
a top unit with no thickness (NaN top boundary). D7 step 2, OP3 and FR-011:
the top unit is open above. T024 got the fix and the regression test
`lookup_top_unit_with_no_top_boundary_is_open_above`.

2026-12-09, orchestrator (default answer, build of T036): R4 addition. A
column group with an `Erosional` list entry and no group below gets an erode
event directly below its units (after the basement); its `base_value` is the
list value (R5). A group with an `Onlap` list entry and no group above gets an
onlap event directly above its units. Case: `ex_advanced_1_map_processor`
(`supergroup_0`, erosional at 0.0). T032 (owner of `convert.rs`) makes it.

2026-12-09, orchestrator (default answer, Checkpoint S4): `tests/fold_build.rs`
and `tests/test_interpolator.rs` build a `ModelSnapshot` literal and no task
owned them. T039 owns them now, for `basement: None` only.

2026-12-10, orchestrator (default answer, build of T048): on this branch
`blocked_foliations` blocks each foliation with a `faults` list (spec 019
adds the fault conditions). So the T047 test model must build with no
faulted group: its fault is the oldest event (it acts on no group).
Scenario 3 starts with the fault directly after the units of `base` (it acts
on `base`, so `base` is blocked) and moves it to index 0: `base` is then the
old user, gets `NewSolve`, and builds.

2026-12-10, orchestrator (default answer, wave 18 review): `update` keeps a
fault stale ("Other recipe features stay stale", earlier spec). The history
edit tests compare the stale list with the stale list before the edit, not
with an empty list. Scenario 3 also moves the fault from first to after the
erode: the impact names the new users with `NewSolve` (no update after it).

2026-12-10, orchestrator (default answers, spec end review):
- FR-006: after each resolve (load and history edit) the assigned ids are
  written into the `id` of each unit and basement event of the source, so a
  later edit keeps them. A basement with no event keeps a stable id.
- The lowest group uses the basement `top` rows (D9), so an edit of basement
  rows or of the basement event is an effect on the lowest group function.
- The counts of D3 step 4 (block decisions, thickness median) use the same
  row rules as `group_data` (D9 step 2: filter, finite position, basement
  only `top`, `top` of the top unit of a group with no top boundary in both
  modes).
- A basement with no event gets the smallest id that no event has (0 when
  free), in place of `max(all ids) + 1`; the old rule changed after the ids
  were written back (T056; `load.rs` test `check_z` expects 0).
- Recheck (opus): a `Replace` whose event has no `id` keeps the old id; only
  an explicit different id is an error. The definition keeps the id of a
  basement with no event and gives it to `assign_ids`, so a remove or insert
  cannot change it in the session (no event is added to the saved text).
- Open limit (second recheck, maintainer decision): the kept id of a basement
  with no event is not saved. After a remove of the unit with the highest id,
  then a save and a load, that basement id can change. An insert of a basement
  event with no `id` also does not take the old basement id. Work-around: declare
  a basement event with an `id`. A fix changes the saved text (a written
  basement event) or the format (a model field). The resolve counts
  also apply the values-mode open top (top unit with no thickness and no onlap
  above) and the mesh `inside` rule, as `select` does.
- Closed (2026-12-24): a `truncates` list on an onlap is a recipe error. Before, it was
  accepted and ignored.

## Summary

A version 3 recipe has one ordered history (`model.history`, oldest first)
and a list of declared features. The model reads it as the **source**. It
derives from the source a **resolved recipe**: the existing `Recipe` type with
each feature, the faults of each feature, the cuts and the base restrictions
filled in. All built code of specs 016 to 018 (instructions, extents, build
order, blocked rule, load of fields) and the plan of spec 019 read the
resolved recipe, so they change little. The model also derives a `History`:
groups, units, ids, modes, thicknesses and boundary values. The observations
of the units of a group become the data rows of its group function, in values
mode or interfaces mode. The snapshot groups carry unit ids and boundary
values, and a new lookup gives the unit at each point. Edits change the
source, and the impact report comes from a comparison of the old and new
resolved forms. The save writes the source. A Rust example program converts
version 2 recipes; the Rust tests convert the golden cases with it at run
time.

## Facts confirmed in the code

- The reader accepts only version 2 (`src/recipe.rs:20`, `:1234-1280`).
  `ModelSection` requires `stratigraphic_column` and has `unconformities`
  (`:1074-1091`).
- Groups come from the column rule `column_group_units` (`src/edit.rs:874`) in
  `column_groups` (`src/groups.rs:16-44`); `column_disagreements`
  (`src/groups.rs:52-87`) fills `UpdateReport::disagreements`
  (`src/api.rs:40-64`, `:832`). `column_groups` runs at the end of an update
  (`src/api.rs:929`) and in the load (`src/load.rs:661`).
- The lookup `ModelSnapshot::model_ids` (`src/model/eval.rs:116-129`) gives -1
  where no group has `min < v < max`. Later groups overwrite earlier ones.
- `extents_of` (`src/extents.rs:26-48`) reads the `unconformities` list (own
  restriction: `Erosional` keeps `Above`, `Onlap` keeps `Below`), then
  `cut_by`. `apply_extents` (`:55-109`) runs after the solves.
- The relationships come only from the recipe (`src/relations.rs:118-158`).
  `Recipe::build_order` checks unknown names and cycles
  (`src/recipe.rs:1475-1555`).
- `Definition::prepared_data` takes the rows of the model table with the
  feature name (`src/definition.rs:216-241`). `make_job` calls it
  (`src/instructions/mod.rs:208`).
- The data rows know `val`, `interface`, `l`, `u` and `pair_id`
  (`src/instructions/rows.rs:89-190`). `select_interface` pairs rows of one id
  (`:247-263`); `select_pairs` makes all pairs, limit 100 000 (`:265-311`). A
  mesh method refuses these rows (`:374-380`).
- `Edit::Column(ColumnEdit)` and `Edit::SetUnconformity` change the column and
  the list (`src/edit.rs:25-108`).
- The solver crate has value, interface, inequality and inequality pair rows
  (`packages/loop_interpolation_core/src/interpolator.rs:186-210`).
- CI runs `evaluate_recipe` on the version 2 file
  `tests/native/data/example.recipe.yaml` (`.github/workflows/native.yml:86`),
  and runs the Python tests that load models that Rust saved (`:131-132`).
- Python (`LoopStructural/modelling/core/_model_relationships.py`):
  `add_unconformity_above` (`:128-150`) gives a new, older feature each younger
  erode up to the first onlap, then that onlap, and stops;
  `add_unconformity` (`:153-204`) keeps the base feature above the value and
  truncates the older faults; `add_onlap_unconformity` (`:360-395`) keeps the
  base feature below the value, gives the younger features back to the last
  unconformity the side above, and truncates no fault.

Files read: whole files `src/groups.rs`, `src/model/mod.rs`,
`src/relations.rs`, `src/impact.rs`, `src/lib.rs`. Sections only (grep and
line ranges), more than the limit of 10 files: `src/recipe.rs`, `src/api.rs`,
`src/edit.rs`, `src/definition.rs`, `src/extents.rs`, `src/model/eval.rs`,
`src/model/build.rs`, `src/instructions/rows.rs`, `src/instructions/mod.rs`,
`src/load.rs`, `src/save.rs`, `src/data.rs`, `src/error.rs`, `Cargo.toml`,
`examples/evaluate_recipe.rs`, `tests/common/mod.rs`.

## Technical context

- Rust 2021, crate `packages/loop_model_core`, feature `recipe`. No Python at
  build time or run time.
- New dependency: `serde_path_to_error = "0.1"`, optional, in feature
  `recipe` (OP4). No other new crate. `loop_interpolation_core` and
  `loop_common_core` do not change.
- Layer rules (`tools/check_layers.py`) do not change.
- The Python package does not change. The `GeologicalModel` API does not
  change. Python 1.x cannot read a version 3 recipe (spec, Risks).
- Reference computer of SC-006: Apple M2 Pro (10 cores), release build, as in
  spec 017 SC-004.
- New names, checked with `git grep -n -w` on 2026-12-09: all are free. Not
  used because they are taken: `FoldEvent` (a Python name in comments; this
  plan uses `FoldPlaceholder`), `unit_ids` (a test function; this plan uses
  `lookup_units`), `resolve` (a function of `src/definition.rs`; this plan
  uses `resolve_history`). `source` is a private function of `src/save.rs`;
  D11 renames it.

## Constitution check

| Rule | Result |
|---|---|
| Test: `pytest` | Met. Two Python test functions are removed (C3 of the cascade); no Python test is added. Rust tests use `cargo test`. |
| Format: `black .` | Met. Only deletions in Python test files. |
| Lint: `ruff check LoopStructural packages` | Met. No Python file in `LoopStructural/` or `packages/` changes. |
| Merge gate | Met: `pytest` and `ruff` before merge, and the Rust commands of the test strategy. |
| Numpy docstrings, type hints, py39 | Not affected: no new Python code. |
| `ROADMAP.md` is the source of truth | Met by task: S6 records the two decisions of the spec (fault/fault relations stay explicit; fault/unit and unconformity/fault relations come from the history position, an explicit list wins) and the version 3 recipe, and updates the stage status. |
| Independent, reversible stages | Met: S1 to S6. S1 to S3 add code next to the old reader. S4 is the switch. Way back: `feat/018-native-unconformity` keeps version 2. |
| `GeologicalModel` API boundary | Met: no change. The breaking change is the Rust recipe format, recorded in `ROADMAP.md`. |
| QGIS plugin separate | Not affected. |
| Specs under `specs/NNN-name/` | Met. |
| release-please per path | Not affected: no new package. |
| Amendments by pull request | No amendment. |

## Design decisions

### Stage order

| Stage | Content | Needs |
|---|---|---|
| S1 | Version 3 types, reader, resolve, relations (D2 to D5) | OP2 to OP5, OP11, OP12, OP14 |
| S2 | Converter and test conversion helper (D6) | S1, OP1, OP6 |
| S3 | Observations to constraints (D9) | S1, OP1, OP7, OP8, OP13 |
| S4 | Switch: definition, update, lookup, report, load, save, rework of all tests (D7, D8, D10, D11, D13) | S2, S3, OP9 |
| S5 | History edits and impact (D12) | S4, OP11 |
| S6 | Success criteria tests, timing, `ROADMAP.md`, docs (test strategy) | S4, S5 |

### D1. Two forms of a recipe

- **Source** (`HistoryRecipe`, D2): the version 3 file as written. The save
  writes it. Edits change it.
- **Resolved recipe** (`Recipe`, the existing type of `src/recipe.rs`): made
  from the source by `resolve_history` (D3). It is never read from text and
  never saved. `Definition::recipe()` and `Model::recipe()` return it, so the
  code of specs 016 to 018 and the plan of spec 019 keep their inputs.
- **History** (`History`, D3): the derived groups, units and levels.

`Recipe` changes: `ModelSection` loses `stratigraphic_column`; the types
`ColumnElement`, `ColumnEntry`, `ColumnUnconformityEntry`,
`ColumnUnconformityType` and `UnitEntry` are removed; `recipe::parse` is
removed (its v2 tests go). `Recipe.schema` and `Recipe.version` stay and hold
the source values. `unconformities` stays: it holds the derived own
restrictions of the group functions. `build_order` ignores a `cut_by` entry
that names the feature itself (OP5).

### D2. Version 3 types (`src/history/mod.rs`, new; FR-001, FR-002, FR-007, FR-020, FR-021)

All structs derive `Debug, Clone, PartialEq, Serialize, Deserialize` and have
`#[serde(deny_unknown_fields)]`. Each `Option` field has
`skip_serializing_if = "Option::is_none"`.

```rust
pub const HISTORY_VERSION: u32 = 3;

pub struct HistoryRecipe {
    pub schema: String,              // "LoopStructural.GeologicalModelRecipe"
    pub version: u32,                // 3
    pub model: HistorySection,
}

pub struct HistorySection {
    pub bounding_box: BoundingBoxEntry,
    pub data_source: Option<DataSource>,   // the model table (FR-028)
    pub position_tolerance: Option<f64>,
    pub history: Vec<HistoryEvent>,        // oldest first (FR-001)
    pub features: Option<Vec<Feature>>,    // declared features
}

#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HistoryEvent {
    Basement(BasementEvent),
    Unit(UnitEvent),
    Unconformity(UnconformityEvent),
    Fault(FaultEvent),
    Fold(FoldPlaceholder),
    Intrusion(IntrusionPlaceholder),
}

pub struct BasementEvent {
    pub enabled: Option<bool>,             // None: true (FR-020)
    pub name: Option<String>,              // None: "basement"
    pub id: Option<i64>,
    pub colour: Option<Colour>,
    pub data_source: Option<DataSource>,   // a unit table
}

pub struct UnitEvent {
    pub name: String,
    pub id: Option<i64>,
    pub colour: Option<Colour>,
    pub thickness: Option<f64>,
    pub data_source: Option<DataSource>,   // a unit table (FR-028)
    pub group: Option<GroupBlock>,
}

pub struct GroupBlock {
    pub name: Option<String>,              // OP11
    pub feature: Option<String>,           // a declared feature (FR-004)
    pub settings: Option<ScalarSettings>,  // only when `feature` is None
    pub mode: Option<GroupMode>,           // forced mode (FR-030)
    pub base_value: Option<f64>,           // OP2, default 0.0
    pub exclude: Option<ObservationFilter>,// OP13 (FR-008)
}

#[serde(rename_all = "snake_case")]
pub enum GroupMode { Values, Interfaces }

pub struct ObservationFilter {
    pub kinds: Option<Vec<UnitDataKind>>,
    pub units: Option<Vec<String>>,
    pub rows: Option<Vec<ExcludedRow>>,
}

/// `unit: None` is the model table; `Some(name)` is the table of that unit.
pub struct ExcludedRow { pub unit: Option<String>, pub row: usize }

#[serde(rename_all = "snake_case")]
pub enum UnitDataKind { Top, Base, Inside, Orientation, Thickness, Value }

pub struct UnconformityEvent {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: ContactType,
    pub truncates: Option<Vec<String>>,    // explicit faults (FR-026)
}

#[serde(rename_all = "snake_case")]
pub enum ContactType { Erode, Onlap }

pub struct FaultEvent {
    pub feature: String,                   // a declared fault
    pub acts_on: Option<Vec<String>>,      // explicit group names (FR-025)
}

pub struct FoldPlaceholder { pub name: String, pub frame: Option<String> }
pub struct IntrusionPlaceholder { pub name: String }

/// Read version 3 text. Version 2 gives `RecipeVersion`.
pub fn parse_history(text: &str, json: bool) -> Result<HistoryRecipe, ModelError>;
```

`parse_history`:

1. Read a `serde_json::Value` (JSON) or a YAML value, as `recipe::parse` did.
2. Check `schema`. A `version` other than 3 gives
   `ModelError::RecipeVersion { found, supported: 3 }`. Its text for
   `found == 2` names the converter:
   `cargo run -p loop-model-core --example convert_recipe -- IN OUT`.
3. Deserialize with `serde_path_to_error::deserialize`. An error gives
   `ModelError::Recipe { path: <key path, for example model.history[3].thickness>, reason }`
   (story 1, scenario 16). For an internally tagged enum the path can stop at
   the list item. This is accepted.

Fault/fault relations stay on the declared fault (`FaultEntry::faults`: the
faults that displace it, `abuts`, `splays`) (FR-014). A declared feature that
a group names must not have `data_source` (FR-029), `faults` or `cut_by`
(derived). A declared fault must not have `cut_by` (derived, FR-026). Each
such key gives `ModelError::Recipe` with the path and the feature name.

Data rows of an observation (FR-007): columns `unit` (text), `kind` (text:
`top`, `base`, `inside`, `orientation`, `thickness`, `value`), `X`, `Y`, `Z`
(world), the vector columns of `prepare_data` (`nx ny nz`, `gx gy gz`,
`strike dip`, `polarity`), `val` (kind `value`), `thickness` (kind
`thickness`) and `w`. `thickness` is added to the numeric columns of
`src/data.rs`. A row of the model table with a `unit` cell is an observation;
a row with a `feature_name` (or `type`) cell is a row of a free feature or a
fault; a row with both gives `ModelError::Data`. A unit table needs `kind`; its
`unit` column is optional.

### D3. Resolve (`src/history/resolve.rs`, new; FR-003 to FR-006, FR-017, FR-020, FR-024, FR-030)

```rust
#[derive(Debug, Clone, PartialEq)]
pub struct History {
    pub groups: Vec<HistoryGroup>,          // oldest first
    pub basement: Option<HistoryUnit>,      // None: turned off
    pub levels: Vec<Vec<String>>,           // structural events of each level, oldest level first
    pub positions: BTreeMap<String, usize>, // event name -> index in `model.history`
}

#[derive(Debug, Clone, PartialEq)]
pub struct HistoryGroup {
    pub name: String,
    pub function: String,                   // the feature name of the group function
    pub declared: bool,
    pub units: Vec<HistoryUnit>,            // oldest first
    pub mode: GroupMode,                    // the mode that the build uses
    pub forced: bool,
    pub thicknesses: Vec<Option<f64>>,      // used thickness of each unit
    pub base_value: f64,
    pub boundaries: Vec<f64>,               // len units + 1; NaN: not known before a solve
    pub below: Option<(String, ContactType)>,
    pub above: Option<(String, ContactType)>,
    pub blocked: Option<String>,            // the reason
}

#[derive(Debug, Clone, PartialEq)]
pub struct HistoryUnit {
    pub name: String,
    pub id: i64,
    pub colour: Option<Colour>,
    pub thickness: Option<f64>,             // from the history only
}

pub(crate) struct Resolved { pub recipe: Recipe, pub history: History, pub slots: Vec<CutSlot> }
pub(crate) struct CutSlot { pub target: String, pub place: CutPlace, pub group: String, pub boundary: usize }
pub(crate) enum CutPlace { CutBy(usize), Unconformity(usize) }

pub(crate) fn resolve_history(
    source: &HistoryRecipe,
    tables: &BTreeMap<DataTarget, Arc<RawTable>>,
) -> Result<Resolved, ModelError>;
```

Steps, in this order. Each error is `ModelError::Recipe` with the key path
`model.history[i]` and the names:

1. **Events.** A `basement` event is only at index 0. Unit names are unique
   (with the basement name). Names of unconformities and placeholders are
   unique. Each fault event names a declared fault, and each declared fault
   has one fault event. Thickness: finite and above 0, else an error that
   names the unit. Ids: a unit or basement with no `id` gets
   `max(all ids) + 1`, in history order; two equal ids give an error.
   The save writes the ids, so they stay (FR-006).
2. **Groups** (FR-003). A group is the longest run of units with no
   unconformity between them. A fault, fold or intrusion between two units of
   one group gives an error that names the event and the two units, and the
   two fixes: "add an unconformity between them, or move the event"
   (FR-017). Two unconformities with no unit between them give an error. An
   erode with no group above, and an onlap with no group below, give an
   error.
3. **Group blocks.** At most one unit of a group has `group`. Name: the block
   name, else the name of the oldest unit (OP11). Function: the block
   `feature` (a declared foliation or folded foliation, FR-004), else a new
   `Feature::Foliation` with the group name and the block settings
   (FR-024). Two groups that name one feature, or a group name that is also
   a declared feature that no group names, give an error (FR-005).
4. **Counts.** One pass over the observation rows of all tables: for each
   unit, the count of each kind and the thickness values. A unit name that is
   not in the history is counted for the report only (D9).
5. **Thickness and mode** (FR-009, FR-030, OP3). Used thickness: the history
   value, else the median of the finite thickness observations above 0, else
   `None`. Values mode needs a thickness for each unit except the top unit
   of the group, and also for the top unit when `above` is an onlap. Mode:
   the forced mode, else values when these thicknesses exist, else
   interfaces. Blocked: forced values with a missing thickness (names the
   unit); no observation of the group; interfaces mode with no orientation
   observation (FR-033).
6. **Boundaries.** Values mode: `boundaries[0] = base_value`,
   `boundaries[k+1] = boundaries[k] + thicknesses[k]`, NaN where a thickness
   is missing. Interfaces mode: all NaN; the update fills them (D10).
7. **Relations** (D4).
8. **Resolved recipe.** The declared features, plus the new group functions,
   with the derived `faults` lists (restore order, youngest first) and
   `cut_by` lists, and `unconformities` with the own restrictions. A derived
   value that is NaN gets a `CutSlot` so that the update can fill it (D10).
9. Run `Recipe::build_order` on the result (cycles, unknown names, FR-015
   cycles).

A free feature (OP5) keeps its declared keys. The basement is on when there
is no basement event (FR-020).

### D4. Relations from the history (FR-014 to FR-016, FR-025 to FR-027)

`pos(e)` is the index of event `e` in `model.history`. The groups are
`G0 .. Gn`, oldest first.

- **Faults of a group** (FR-025): a fault at `p` acts on each group whose
  units are all before `p`. `acts_on` (group names) replaces this set.
- **Restore order** (FR-016, OP12): the faults of a feature in the order of a
  topological sort. Edge "restore A before B" when A displaces B (A is in
  `B.faults`), when A abuts B, or when A splays from B. Among the faults with
  no edge left, the one with the larger `pos` comes first. This order is
  the derived `faults` list of the group function.
- **Checks** (FR-015): a cycle gives the 016 error that names the features. A
  fault that abuts or splays from a fault of a later level gives an error that
  names the two faults. Two faults of one level give no error.
  [Amended by spec 022 (cascade), 2026-12-10: a fault that displaces a fault
  of an earlier level also gives an error that names the two faults, at load
  and at each edit. Spec 022 has the task.]
- **Fault truncation** (FR-026, OP14): an erode at `p` truncates each fault
  with `pos < p`. `truncates` replaces this set. An onlap truncates no fault.
  The cut on the fault: `CutEntry { feature: function of the group above the
  erode, keep: Below, value: boundaries[0] of that group }`, nearest erode
  first.
- **Own restrictions** (FR-027): an erode gives the group above
  `UnconformityEntry { feature: its function, kind: Erosional, value:
  boundaries[0] }`. An onlap gives the group below `UnconformityEntry {
  feature: its function, kind: Onlap, value: boundaries[units] }` (its top
  boundary).
- **Cuts of group functions** (FR-027, Python order). For a group `G`, walk
  the unconformities after `G`, nearest first:
  - an erode `E`: add `CutEntry { feature: function of the group above E,
    keep: Below, value: its boundaries[0] }`; continue;
  - an onlap `O`: if `G` is the group directly below `O`, stop (its own
    restriction covers it); else add `CutEntry { feature: function of the
    group below O, keep: Below, value: its top boundary }` and stop.
  Then, if the unconformity directly below `G` is an onlap `O`, add
  `CutEntry { feature: function of the group below O, keep: Above, value:
  its top boundary }`.
- Free features: no derived relation (OP5).

### D5. Definition (`src/definition.rs`, `src/data.rs`; FR-028)

```rust
pub struct Definition {
    pub(crate) source: HistoryRecipe,
    pub(crate) recipe: Recipe,              // resolved
    pub(crate) history: History,
    pub(crate) slots: Vec<CutSlot>,
    pub(crate) tables: BTreeMap<DataTarget, Arc<RawTable>>,
    pub(crate) folder: Option<PathBuf>,
    pub(crate) read: HashMap<PathBuf, Arc<RawTable>>,
    pub(crate) written_nan: BTreeSet<DataTarget>,
}
pub type BoundaryValues = BTreeMap<String, Vec<f64>>; // group name -> boundaries

impl Definition {
    pub fn source(&self) -> &HistoryRecipe;
    pub fn recipe(&self) -> &Recipe;                 // resolved, derived NaN values not filled
    pub fn history(&self) -> &History;
    /// The resolved recipe with each `CutSlot` filled from `values`.
    pub fn recipe_with(&self, values: &BoundaryValues) -> Recipe;
    pub fn prepared_data(&self, feature: &str) -> Result<PreparedData, ModelError>;
}
```

- `DataTarget` gets `Unit(String)` (a unit or basement table). `load` reads
  the model table, the unit tables and the tables of declared features, then
  calls `resolve_history`. Equality compares `source` and `tables`.
- `check_data`: the model table needs `unit` and `kind`, or `feature_name` or
  `type`.
- `prepared_data`: a group function gives the `PreparedData` of D9; each other
  feature keeps the 016 rule.
- Each change of `source` or of a table calls `resolve_history` again (D12).

### D6. Converter (`examples/convert_recipe/`; FR-022, FR-023)

```rust
// examples/convert_recipe/convert.rs
pub struct Converted {
    pub recipe: HistoryRecipe,
    pub tables: Vec<(String, Vec<Vec<String>>)>, // file name, CSV rows with header
    pub notes: Vec<String>,                      // the converter report
}
pub fn convert(v2_text: &str, json: bool, folder: Option<&Path>) -> Result<Converted, String>;
pub fn write(converted: &Converted, recipe_path: &Path) -> Result<(), String>;
```

`main.rs`: `convert_recipe IN OUT [--accept-differences]`. It writes the
recipe (`.json` or YAML by extension), each data file next to it, and, if
`<stem>.fields.npz` is next to `IN`, the same fields with the digest of the new
text (`load_solved_fields`, `write_solved_fields`). It prints `notes`. Exit 0
on success, 1 on a difference without the flag, 2 on an error.

The converter reads version 2 as a `serde_yaml_ng::Value` (or JSON). It
deserializes only the feature entries, with the public `recipe::Feature`. CSV
cells are copied as text, so each number keeps its bits. Rules:

- R1. **Column groups.** The 016 column rule makes the groups. A group whose
  mapped feature (`group_mapping`, else `Group_<i>`) is a foliation or folded
  foliation of the recipe becomes a v3 group; block `name` = that feature
  name; a foliation gives `settings`, a folded foliation gives `feature`.
- R2. **Free features** (OP5). Each other feature is declared as written. A
  list entry of `unconformities` for it becomes a `cut_by` entry that names
  itself, first in the list (`Erosional` gives `keep: above`, `Onlap` gives
  `keep: below`).
- R3. **Age order** of the groups: a feature cut by F with `keep: below` is
  older than F's group; with `keep: above`, younger. Ties: the column order.
- R4. **Unconformities** between neighbour groups G (older) and H (younger):
  erode if H has an `Erosional` list entry; onlap if G has an `Onlap` list
  entry. With none (OP6), H becomes a free feature (R2) and its units are
  dropped. Version 2 markers give only the group split.
- R5. **Base value and units.** `base_value` of a group above an erode: the
  value of the list entry. Else: `min_value` of its lowest unit, if finite.
  Units with `max_value <= base_value` are dropped, except in the lowest
  group, where the youngest of them becomes the basement (name, id, colour).
  A lowest unit with `min_value = -inf` in the lowest group also becomes the
  basement. Thickness: `max_value - max(min_value, base_value)` when finite,
  else none. Duplicate unit names get the suffix `_<id>`. With no basement
  from the column, the basement event is absent (default basement).
- R6. **Fault position.** Each fault goes directly after the youngest group
  of its version 2 users (the group functions that list it); a fault with no
  such user goes after the last group. Faults in one place keep the reverse of
  the `faults` list of their youngest user, so that the history order gives
  the version 2 restore order.
- R7. **Explicit lists.** If the derived faults of a group differ from the
  version 2 set, write `acts_on` on each fault of the difference. If the
  derived truncations differ, write `truncates` on the erode. A fault cut
  that no erode of the history can give is an error.
- R8. **Observations.** A row of a group function: a `val` row gives kind
  `value` (OP1) with the unit whose interval contains `val`, else the lowest
  unit; a vector row gives kind `orientation` with the lowest unit; a row with
  both gives two rows (value first), next to each other. `tangent`,
  `interface`, `l`, `u` or `pair_id` on such a row is an error. Other rows
  stay as written.
- R9. The converter resolves the result with `resolve_history` and compares
  the faults of each feature, the cuts, the own restrictions and the restore
  order with version 2. A difference is an error unless
  `--accept-differences`; it is always in `notes`.
- R10. `notes` lists each dropped unit, each renamed unit, each group made a
  free feature and each explicit list written.

**Test conversion helper** (`tests/common/v3.rs`):

```rust
/// Convert `tests/model_golden/cases/<case>/recipe.yaml` (or a path under
/// `tests/native/data`) one time and return the version 3 recipe path under
/// `CARGO_TARGET_TMPDIR/v3/`. The write goes to a temporary folder, then a rename.
pub fn v3_recipe(v2_path: &Path) -> PathBuf;
```

It includes the converter with
`#[path = "../../examples/convert_recipe/convert.rs"] mod convert;`. The large
golden data files are not copied into the repository.

### D7. Snapshot groups and unit lookup (`src/model/mod.rs`, `src/model/eval.rs`, `src/groups.rs`; FR-011 to FR-013)

```rust
pub struct ModelSnapshot {
    pub chain: FaultChain,
    pub features: Vec<Option<Arc<Feature>>>,
    pub groups: Arc<Vec<Group>>,            // oldest first
    pub bounds: BoundingBox,
    pub basement: Option<i64>,              // new
}

pub struct Group {
    pub name: String,                       // new
    pub feature: Option<usize>,
    pub ids: Vec<i64>,                      // oldest first; replaces `units`
    pub boundaries: Vec<f64>,               // len ids + 1; the last is the top boundary
}
// `Unit` is removed.

impl ModelSnapshot {
    /// Unit id at each point. Replaces `model_ids`.
    pub fn lookup_units(&self, points: &[[f64; 3]], threads: usize) -> Result<Vec<i64>, String>;
}
```

`lookup_units`, for each point:

1. Outside `bounds`: -1.
2. For each group from the youngest: skip a group with no feature or a NaN
   value (regions applied). Else, with `v` its value: the unit `k` with
   `boundaries[k] <= v < boundaries[k+1]`; the top unit for
   `v >= boundaries[top]` (open above, FR-011); for `v < boundaries[0]`: the
   basement in the lowest group when it is on, else the lowest unit (the
   lowest unit of a higher group is open below; its own restriction limits
   it). A contact value gives the unit above (FR-012). A NaN boundary between
   two finite boundaries that hold `v` gives -1. Stop at the first group with
   a value.
3. No group has a value: the basement id when it is on, else -1.

`src/groups.rs`:

```rust
/// Replaces `column_groups`. `values` holds the boundaries after the update.
pub(crate) fn snapshot_groups(history: &History, values: &BoundaryValues,
    indices: &HashMap<String, usize>) -> Vec<Group>;
```

`column_groups`, `column_disagreements` and `column_group_units` are removed.

### D8. Report (`src/api.rs`, `src/observations.rs`; FR-008 to FR-010, FR-031)

`Disagreement` and `UpdateReport::disagreements` are removed (cascade C4).
New field, behind the feature `recipe`:

```rust
#[cfg(feature = "recipe")]
pub groups: Vec<GroupReport>,   // the groups that the update built, oldest first
```

Report types in `src/observations.rs`, re-exported in `lib.rs`:

```rust
pub struct GroupReport {
    pub group: String,
    pub function: String,
    pub mode: GroupMode,
    pub forced: bool,
    pub boundaries: Vec<BoundaryReport>,   // len units + 1
    pub thicknesses: Vec<ThicknessReport>, // units with thickness observations
    pub excluded: Vec<ExcludedObservation>,
    pub value_rows: usize,                 // rows of kind `value` (OP1)
    pub blocked: Option<String>,
}
pub struct BoundaryReport {
    pub below: Option<String>,   // unit under the boundary; None: nothing
    pub above: Option<String>,   // unit over it; None: top of the top unit
    pub value: f64,              // NaN: no value
    pub contacts: usize,         // interfaces mode: points used
    pub spread: f64,             // interfaces mode: max - min of the field values
}
pub struct ThicknessReport { pub unit: String, pub count: usize, pub median: f64, pub spread: f64, pub used: bool }
pub struct ExcludedObservation { pub table: DataTarget, pub row: usize, pub unit: Option<String>, pub reason: String }
```

All derive `Debug, Clone, PartialEq`.

### D9. Observations to constraints (`src/observations.rs`, new; FR-007 to FR-010, FR-028, FR-029, FR-033)

```rust
pub const OPEN_BOUND: f64 = 1.0e300;
pub(crate) enum MethodClass { Grid, Mesh }

/// The data rows of a group function, and the report. No solve.
pub(crate) fn group_data(def: &Definition, group: &str, method: MethodClass)
    -> Result<(PreparedData, GroupReport), ModelError>;

/// Interfaces mode: the boundary values from the solved, raw field (no regions).
pub(crate) fn interface_boundaries(def: &Definition, group: &str,
    field: &dyn Fn(&[[f64; 3]]) -> Vec<f64>) -> Result<Vec<BoundaryReport>, ModelError>;
```

`group_data`:

1. Rows: the model table rows with a `unit` cell, then each unit table in
   history order (FR-028). Keep the row order.
2. Exclude, with a reason in `excluded`: a unit that is not in the history
   (names the row and the unit); a unit of another group; a kind that is not
   known; the filter (`kinds`, `units`, `rows`); a position that is not
   finite; `top` of the top unit of the model ("open above"); `top` of the
   top unit of a group with no top boundary; a basement row of a kind other
   than `top`; `inside` with `MethodClass::Mesh` (OP7). The basement belongs
   to the lowest group; its `top` is the base of the lowest unit.
3. Output `PreparedData` with the columns of `prepare_data` (same defaults:
   `w` 1.0, `coord` 0, `polarity` 1.0, strike and dip to `gx gy gz`), and one
   row for each kept constraint row. The vector of a non-orientation row is
   NaN. A thickness row gives no constraint row.
4. **Values mode**, unit `k`, boundaries `b`:
   - `top`: `val = b[k+1]`; `base`: `val = b[k]`;
   - `inside`: `l = b[k]`, `u = b[k+1]`; an open side is `-OPEN_BOUND` or
     `OPEN_BOUND`;
   - `orientation`: the vector columns as written (they point to the younger
     units; `polarity` acts as in `prepare_data`);
   - `value`: `val` as written.
5. **Interfaces mode** (FR-010):
   - `top` of unit `k`: `interface = pair_id = k + 1`; `base`:
     `interface = pair_id = k`;
   - `inside` of unit `k`: `pair_id = k + 0.5` (no interface);
   - `orientation` and `value`: as in values mode;
   - the new column `chain` is 1.0 on the rows with a `pair_id` (OP8).
6. Report: mode, forced, boundaries (values mode: `b`), each thickness with
   count, median, spread and `used`, the excluded rows, `value_rows`, and
   `blocked` from D3 step 5. A mesh group in interfaces mode is blocked (OP7).

`src/instructions/rows.rs`: `select_pairs` takes the `chain` column. Rows with
`chain = 1` use the chain rule of OP8 over the sorted ids; other rows keep the
017 rule. Weights 1.0, bounds `[-inf, EPSILON]` as in 017. Interface rows keep
`select_interface` with weight `ipw`.

`interface_boundaries`: for boundary `k`, the `top` rows of unit `k-1` and
the `base` rows of unit `k` (basement `top` for `k = 0`) that step 2 kept. The
value is the median of the field values that are not NaN; `spread` is
`max - min`; with no point the value is NaN and the report says so.

Memory: `try_reserve_exact` for each column; a failure gives
`CoreError::OutOfMemory` (edge case of 1 000 000 rows).

### D10. Update (`src/api.rs`, `src/instructions/mod.rs`, `src/extents.rs`; FR-008, FR-010, FR-013, FR-018)

With no `JobSource`, `Model::build` changes:

1. Before the jobs: `blocked = blocked_foliations(recipe, &group_blocks)`,
   where `group_blocks` is the set of functions of groups with
   `HistoryGroup::blocked` (and of mesh groups in interfaces mode). New
   signature:
   `pub(crate) fn blocked_foliations(recipe: &Recipe, seeds: &BTreeSet<String>) -> BTreeSet<String>`.
   The 018 propagation (a cut whose source is blocked) also starts from the
   seeds.
2. `make_job` of a group function uses `group_data` (through
   `prepared_data`), with `MethodClass` from its `interpolatortype`. The
   report of each built group goes to `UpdateReport::groups`.
3. After the solves: `values: BoundaryValues` = values-mode boundaries from
   `History`, plus, for each built interfaces-mode group,
   `interface_boundaries` on the raw field of its function; groups not built
   keep the values of the last snapshot. A `CutSlot` whose value stays NaN
   blocks its target (reason: "boundary has no value").
4. `let recipe = def.recipe_with(&values);` then `apply_extents(&recipe, ..)`
   and `model.groups = snapshot_groups(history, &values, &fields)`;
   `model.basement` from `History::basement`.
5. `Model` keeps `boundaries: BoundaryValues` in its state and in
   `Committed`, so the undo restores them.

`unsupported_events` (`src/api.rs`): `Definition::events()` adds
`EventKind::Fold` and `EventKind::Intrusion` (new variants) for the
placeholders. They are in `not_built_events` (FR-018). `evaluate_ids` ignores
them (OP9).

New `Model` methods:

```rust
pub fn source(&self) -> &HistoryRecipe;
pub fn history(&self) -> &History;
/// FR-008: the data rows and the report of a group. No solve.
pub fn constraints(&self, group: &str) -> Result<(PreparedData, GroupReport), ModelError>;
/// FR-013: the boundary values of a group from the snapshot. No solve.
pub fn boundary_values(&self, group: &str) -> Result<Vec<f64>, ModelError>;
```

`evaluate_ids` calls `lookup_units`. With no `JobSource`, it gives
`ModelError::Blocked { features }` when a group function is blocked or has no
field, and `UnsupportedEvents` as in 017 (without placeholders). `extents`
uses `recipe_with(&self.boundaries)`. `ModelError::RecipeVersion` changes its
text only.

### D11. Load and save (`src/load.rs`, `src/save.rs`; FR-002)

- `from_recipe_str` and `from_recipe_file` call `parse_history` and
  `Definition::load`. Version 2 gives `RecipeVersion` (edge case).
- `model_from_fields(def: &Definition, order: &[String], fields: &SolvedFields)`
  (was `recipe: &Recipe`): it loads the fields as in 018, then computes the
  interfaces-mode boundaries from the loaded fields (D10 step 3), applies the
  extents with `recipe_with`, and makes the groups with `snapshot_groups`.
  `empty_model` sets `basement: None`.
- `save` writes `def.source` (not the resolved recipe) and the model table,
  each unit table and each table of a declared feature. `with_null_cells` and
  the private function `source` of `src/save.rs` also cover
  `DataTarget::Unit`. Rename that private function to `table_source`, so that
  it is not confused with the new methods `Definition::source` and
  `Model::source`. The fields file of
  017 does not change; its digest is of the saved version 3 text.

### D12. Edits and impact (`src/edit.rs`, `src/history_edit.rs` new, `src/impact.rs`; FR-019, FR-032)

```rust
pub enum Edit {
    Data { target: DataTarget, rows: RowEdit },
    Setting { feature: String, block: SettingsBlock, key: String, value: Option<serde_json::Value> },
    BoundingBox(BoundingBoxEntry),
    AddFeature { entry: Box<Feature>, data: Option<RawTable> },
    RemoveFeature { name: String },
    AddRelationship(Relationship),
    RemoveRelationship(Relationship),
    History(HistoryEdit),        // new; replaces Column and SetUnconformity
}

pub enum HistoryEdit {
    /// `feature` and `data`: the declared fault of a new fault event.
    Insert { index: usize, event: HistoryEvent, feature: Option<Box<Feature>>, data: Option<RawTable> },
    /// A unit, unconformity, placeholder, or fault (by feature name; also removes the fault).
    Remove { name: String },
    /// `index` is in the list after the removal of the event.
    Move { name: String, index: usize },
    /// Same kind and same name: colour, thickness, type, `truncates`, `acts_on`, group block, basement.
    Replace { name: String, event: HistoryEvent },
    /// FR-032: also the `unit` cells of the model table, the key of the unit table,
    /// and the names in each `exclude` filter.
    RenameUnit { name: String, new_name: String },
}
```

- Before each `HistoryEdit`, write the default group names into blocks
  (OP11). A remove of an unconformity that joins two groups with two blocks
  keeps the block of the older group and removes the other.
- `Replace` of a unit `id` gives `Edit` (ids are stable, FR-006).
- 016 edits on the source: `Setting` of a group function that the history
  makes changes `GroupBlock::settings`; `Data` accepts `DataTarget::Unit`.
  `AddFeature` of a fault gives `Edit` ("insert a fault event");
  `RemoveFeature` of a fault also removes its event; of a group function,
  `InUse`. `AddRelationship` and `RemoveRelationship` of `UnconformityBase`,
  or of `FaultActs` or `Cut` on a group function, give `Edit` ("the history
  gives this relation"). `ColumnEdit`, `Edit::Column` and
  `Edit::SetUnconformity` are removed.
- Each edit then resolves the source again (D5).

`src/impact.rs`:

```rust
/// The direct effects of an edit: a comparison of two resolved definitions.
pub(crate) fn history_effects(old: &Definition, new: &Definition,
    changed_units: &BTreeSet<String>) -> Vec<(String, Effect)>;
```

For each feature of `new.recipe()`:

| Change | Effect |
|---|---|
| New feature, or new group function | NewSolve |
| Settings, derived `faults` list (set or order) | NewSolve |
| Group function: unit ids, used thicknesses, mode, base value, `exclude`, its unit tables, or a unit of `changed_units` | NewSolve |
| `cut_by` or own restriction | ExtentOnly |
| Unit colour, unit name, basement | none |

`changed_units`: the units of the changed rows of a model table edit (old and
new `unit` cells), as `owner_names` does for features. Then
`impact::propagate` runs as in 016. So a colour or rename edit solves nothing
(story 3, scenarios 1 and 5), a thickness edit makes only that group function
stale (scenario 2), a moved fault names its users (scenario 3), and a new
unconformity in a group gives one more group function (scenario 4). A
thickness edit of an interfaces-mode group also gives NewSolve (accepted).

### D13. Rework of specs 016, 017 and 018 (cascade row 13)

| Built item | Change |
|---|---|
| 016 version 2 reader (`recipe::parse`, column types) | Removed (D1); `parse_history` reads version 3 only. |
| 016 column edits (`ColumnEdit`, `column_group_units`, `update_unit_values`, `remap`) and `SetUnconformity` | Removed; `HistoryEdit` (D12). |
| 016 `AddRelationship` / `RemoveRelationship` | Refuse derived relations (D12). |
| 016 save | Writes the version 3 source and unit tables (D11). |
| 016 data | `DataTarget::Unit`, `thickness` column, observation rows (D2, D5). |
| 017 `column_groups`, `Group`, `Unit`, `model_ids` | `snapshot_groups`, new `Group`, `lookup_units` (D7). |
| 017 `prepared_data` of a group function | Observations (D9). |
| 017 `select_pairs` | Chain rule for observation rows (D9). |
| 018 `Disagreement`, `UpdateReport::disagreements`, `column_disagreements` | Removed (D8). |
| 018 `blocked_foliations` | Seeds from blocked groups (D10). |
| 018 `apply_extents` caller, `Model::extents`, `model_from_fields` | Use `recipe_with` (D10, D11). |

## Components and files

All Rust paths without a prefix are under `packages/loop_model_core/`.

### Reader and history (S1)

| File | Change |
|---|---|
| `Cargo.toml`, `Cargo.lock` (root) | `serde_path_to_error` in feature `recipe`; example `convert_recipe` |
| `src/history/mod.rs` (new) | D2 |
| `src/history/resolve.rs` (new) | D3, D4 |
| `src/lib.rs` | `pub mod history;` and re-exports (`HistoryRecipe`, `HistoryEvent`, `History`, `HistoryGroup`, `HistoryUnit`, `GroupMode`, `ContactType`, `UnitDataKind`); remove `Disagreement`, `ColumnEdit` |
| `src/error.rs` | text of `RecipeVersion` |
| `tests/history_read.rs` (new) | reader, errors, key path, ids |
| `tests/history_relations.rs` (new) | groups, relations, checks, restore order |

### Converter (S2)

| File | Change |
|---|---|
| `examples/convert_recipe/main.rs` (new) | D6 |
| `examples/convert_recipe/convert.rs` (new) | D6 |
| `tests/common/v3.rs` (new), `tests/common/mod.rs` | D6 helper; version 3 text helpers `recipe_text`, `recipe_text_raw` |
| `tests/convert_v2.rs` (new) | R1 to R10; each golden case converts |

### Observations (S3)

| File | Change |
|---|---|
| `src/observations.rs` (new) | D8 types, D9 |
| `src/instructions/rows.rs` | chain rule (D9) |
| `tests/observations.rs` (new) | story 1 scenarios 2 to 6, 10 to 12; edge cases |

### Switch (S4)

| File | Change |
|---|---|
| `src/recipe.rs` | D1 (remove column types and `parse`; self cut in `build_order`) |
| `src/definition.rs`, `src/data.rs` | D5 |
| `src/relations.rs` | `EventKind::Fold`, `EventKind::Intrusion`; placeholder events |
| `src/groups.rs` | D7 (`snapshot_groups`; remove column functions) |
| `src/model/mod.rs`, `src/model/eval.rs` | D7 |
| `src/extents.rs` | doc of the inputs; unit test recipes to version 3 |
| `src/instructions/mod.rs` | `blocked_foliations` seeds; `MethodClass` to `make_job` |
| `src/api.rs` | D8, D10 |
| `src/load.rs` | D11 |
| `src/save.rs` | D11 |
| `src/edit.rs` | remove `Column`, `SetUnconformity`, column functions; 016 edits on the source (D12, first part) |
| `examples/build_recipe.rs`, `examples/evaluate_recipe.rs`, `examples/resave_recipe.rs` | doc text "version 3" |
| `.github/workflows/native.yml` | the example step converts `tests/native/data/example.recipe.yaml` first, then runs `evaluate_recipe` on the result |
| `tests/native/test_recipe_model_fixtures.py` | remove `test_python_loads_the_saved_recipe` and its fixture (C3) |
| `tests/native/test_instruction_fixtures.py` | remove `test_python_loads_the_built_model` and `test_python_loads_an_unconformity_model` (C3) |
| `tests/data_read.rs`, `tests/data_prepare.rs`, `tests/relations.rs`, `tests/impact.rs`, `tests/save.rs`, `tests/recipe_read.rs`, `tests/recipe_digest.rs` | version 3 recipes (helper or text); relations fixtures compared through the conversion |
| `tests/instructions.rs`, `tests/unconformity.rs`, `tests/update_foliation.rs`, `tests/solved_fields.rs`, `tests/golden_pli.rs`, `tests/engine_update.rs`, `tests/engine_callback.rs`, `tests/engine_isolation.rs`, `tests/model_eval.rs`, `tests/model_build.rs` | version 3 recipes; new `Group`; changed references (below) |
| `tests/edit.rs` | remove column and `SetUnconformity` tests; 016 edits on version 3 |
| `tests/unit_lookup.rs` (new) | D7, story 1 scenarios 7 to 9, SC-003 |

### Edits (S5)

| File | Change |
|---|---|
| `src/history_edit.rs` (new) | D12 |
| `src/edit.rs` | `Edit::History`, dispatch |
| `src/impact.rs` | `history_effects` |
| `src/api.rs` | `edit` uses `history_effects` |
| `tests/history_edit.rs` (new) | story 3, SC-005 |

### Criteria and documents (S6)

| File | Change |
|---|---|
| `tests/convert_v2.rs` | SC-001, SC-002 |
| `tests/observations.rs`, `tests/unit_lookup.rs` | SC-006 timed tests (`#[ignore]`) |
| `.github/workflows/native.yml` | run the two SC-006 tests with `--include-ignored` (print only) |
| `README.md` (crate) | version 3 recipe and the converter |
| `ROADMAP.md` | the two decisions of the spec, recipe version 3, stage status |
| `specs/020-geological-history/verification.md` (new) | results, changed references |

### Changed references

Ids change where the version 2 rule gave -1 or where R5 changed the units:

| Test | Change |
|---|---|
| `update_foliation.rs`, ids of `an_flat_layers` (017 SC-002) | points with reference -1 below `unit_0` expect the basement id |
| `update_foliation.rs`, hand cases near lines 188 to 274 that expect -1 | top unit open above, basement below, `Blocked` for a group with no function field |
| `unconformity.rs`, ids of `an_erosional_unconformity` (018 SC-002) | no change: the group `lower` starts at value 0 and the converted model has no basement, so no reference id changes (wave 16 review) |
| `unconformity.rs`, ids of `ex_advanced_1_map_processor` (018 SC-006) | `Pyradie_Formation` is the basement: -1 below 0 expects id 0; above 3200.5 expects `Turee_Creek_Group` |
| `unconformity.rs`, disagreement tests (018 SC-004) | removed |
| `unconformity.rs`, edits of the list and `SetUnconformity` | replaced by history edits of the unconformity type and position |
| `ex_basic_4`, `ex_basic_5` (all -1 in version 2) | basement id where no group has a value |
| `ex_basic_6`, `ex_basic_7_a` to `d` | `series4` is dropped (`strati4` is a free feature); spec 019 uses the new ids |
| `model_eval.rs`, `solved_fields.rs` | `Group` literals and `lookup_units` |

## Test strategy

- **Reader and history**: one test for each error of D2 and D3 (key path,
  version 2 text names the converter, duplicate unit, bad thickness, event in
  a group with the two fixes, two unconformities, erode at the end, onlap at
  the start, group feature twice, group function with data or derived keys,
  stable ids). Story 1 scenarios 1, 13, 14, 15, 16.
- **Relations** (SC-004, story 2): a hand-written history with 2 levels of
  faults and 2 groups and an onlap: derived `FaultActs`, `Cut`, own
  restrictions and restore orders against a hand-written list; `acts_on` and
  `truncates` win; no relation between two faults from order; cycle; abut of
  a later level; placeholder events (scenario 7).
- **Observations**: a 2-group history with each kind, in values and
  interfaces mode, against a hand-written `PreparedData`; median of 3
  thicknesses with count and spread; forced values with a missing thickness
  (blocked, names the unit); interfaces mode with no orientation (blocked);
  unknown unit (row and unit named); filter of one kind, one unit and one row
  (each named with its reason); model table and unit table merged; basement
  `top`; `top` of the top unit; position not finite; mesh method rules
  (OP7); chain pair count is linear.
- **Lookup** (scenarios 7 to 9, SC-003): flat fields made by hand: above the
  top, below the base, on a contact, basement off, a NaN boundary; boundary
  values read with no solve (a factory that panics). SC-003: `an_flat_layers`
  and `an_erosional_unconformity` (converted), 20 x 20 x 20 grid, 0 ids of -1.
- **Interfaces mode build**: a small FDI case; boundary value = median of the
  field at the contacts, spread in the report (scenario 5).
- **Edits** (story 3, SC-005): one test for each scenario: colour (0
  solves), thickness in values mode (only that function stale), fault moved
  earlier (users named), unconformity added in a group (one more function,
  named), rename (observations renamed, 0 solves). Also: each `HistoryEdit`
  variant valid and invalid; undo after a failed update restores the
  boundaries.
- **SC-001** (`tests/convert_v2.rs`): for each SC-001 case, convert, then for
  each feature compare the families (value, gradient, normal, tangent,
  interface, inequality, pairs) of `Definition::prepared_data` with the
  `prepared` data of `tests/data/recipe_model/<case>.json` (016 Python
  fixtures, version 2), in row order, each number and weight within
  `1e-12 * max(1, |x|)`, NaN equals NaN. The existing `instructions.rs`
  golden jobs also pass on the converted recipes.
- **SC-002**: for the faulted cases, the derived `FaultActs` and `Cut`
  relations and own restrictions equal the fixture relationships as sets (a
  self cut of a free feature counts as `UnconformityBase`); the derived
  `faults` order of each feature equals the version 2 `faults` list (read in
  the test as a YAML value). Story 2 scenario 8.
- **SC-006** (`#[ignore]`, release, M2 Pro): `group_data` of 1 000 000
  observations under 1 s; `lookup_units` on 1 000 000 points adds under 10 %
  to the sum of the group function evaluations. The tests print the times
  and assert only when run by hand.
- **Edge case of memory**: 1 000 000 observations convert (part of SC-006);
  a failed reservation gives `OutOfMemory`.
- **Commands**: `cargo test --workspace --release`, the same with
  `--features parallel`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`, `python packages/loop_common_core/tools/check_layers.py`,
  `cargo run -p loop-model-core --example convert_recipe -- tests/native/data/example.recipe.yaml <tmp>/example.recipe.yaml`
  then `evaluate_recipe` on it, `pytest`, `ruff check LoopStructural packages`.

## Requirement coverage

| Requirement | Design | Test |
|---|---|---|
| FR-001 | D2 | `history_read.rs` |
| FR-002 | D2, D11 | `history_read.rs` (version 2 refused), `save.rs` |
| FR-003 | D3 | `history_relations.rs` |
| FR-004 | D3 | `history_read.rs` (scenarios 13, 14) |
| FR-005 | D3 | `history_read.rs` |
| FR-006 | D3, D12 | `history_read.rs`, `history_edit.rs` (scenario 15) |
| FR-007 | D2, D9; OP1 | `observations.rs` |
| FR-008 | D9; OP13 | `observations.rs` (scenarios 10, 11) |
| FR-009 | D3, D9; OP2, OP3 | `observations.rs` (scenario 3) |
| FR-010 | D9, D10 | interfaces mode build test (scenario 5) |
| FR-011 | D7 | `unit_lookup.rs` |
| FR-012 | D7 | `unit_lookup.rs` |
| FR-013 | D7, D10 | `unit_lookup.rs` (scenario 9) |
| FR-014 | D2, D4 | `history_relations.rs` |
| FR-015 | D4 | `history_relations.rs` |
| FR-016 | D4; OP12 | `history_relations.rs`, SC-002 |
| FR-017 | D3 | `history_read.rs` |
| FR-018 | D2, D10; OP9 | `history_relations.rs` (scenario 7) |
| FR-019 | D12 | `history_edit.rs` |
| FR-020 | D2, D3, D7 | `unit_lookup.rs` (scenario 8) |
| FR-021 | D2; OP4 | `history_read.rs` (scenario 16) |
| FR-022 | D6 | `convert_v2.rs` |
| FR-023 | D6 (runtime conversion) | all golden tests |
| FR-024 | D3 | `history_read.rs` |
| FR-025 | D4 | `history_relations.rs` |
| FR-026 | D4; OP14 | `history_relations.rs` |
| FR-027 | D4 | `history_relations.rs`, `unconformity.rs` NaN comparison on converted cases |
| FR-028 | D2, D5, D9 | `observations.rs` (scenario 12) |
| FR-029 | D2, D9 | `history_read.rs` (function with data) |
| FR-030 | D3; OP3 | `observations.rs` |
| FR-031 | D8 | `observations.rs` |
| FR-032 | D12 | `history_edit.rs` |
| FR-033 | D3 | `observations.rs` |
| SC-001 | D6, D9; OP1, OP6 | `convert_v2.rs`, `instructions.rs` |
| SC-002 | D4, D6; OP6 | `convert_v2.rs` |
| SC-003 | D7 | `unit_lookup.rs` |
| SC-004 | D4 | `history_relations.rs` |
| SC-005 | D12 | `history_edit.rs` |
| SC-006 | D7, D9 | timed tests |

Gaps and limits:

- Edge case "two faults of one level intersect with no stated relation: a
  warning": not in this spec (OP10). Spec 019 adds it.
- SC-001 and SC-002 depend on OP1 and OP6. Without OP1, SC-001 fails for
  `an_erosional_unconformity`, `ex_basic_4` and `ex_basic_5`.
- FR-018: placeholders are events and are reported; nothing builds them.
- Not verified, the build must check early: that the 016 fixtures
  (`tests/data/recipe_model/*.json`) hold the prepared data of each
  foliation of the SC-001 cases; that the R3 order and R4 rule give the
  expected history for each of the 32 golden cases (run the converter on all
  of them in S2); that `serde_path_to_error` gives a useful path through the
  internally tagged `HistoryEvent`; that the converted `example.recipe.yaml`
  with its carried fields file passes `evaluate_recipe`.

## Handover

For spec 019 (faults) and later specs:

- **Source and history.** `parse_history`, `HistoryRecipe`, `HistoryEvent`
  (`FaultEvent { feature, acts_on }`), `Definition::source()`,
  `Definition::history()` (`History::groups`, `levels`, `positions`).
- **Version 3 fault event schema.** The fault body stays a declared
  `features` entry of kind `fault` (`FaultEntry`: settings, displacement,
  profile, steps, geometry_updates, data_source, and the stated relations
  `faults` (the faults that displace it), `abuts`, `splays`). The history has
  `{kind: fault, feature: <name>, acts_on: [<group names>]}` at its age
  position. A declared fault has no `cut_by`: an erode later in the history
  gives it (or the `truncates` list of the unconformity).
- **Acted-on groups and restore order.** Read the resolved recipe as in the
  019 plan: `Definition::recipe()` has, for each group function, the derived
  `faults` list in restore order (youngest first, FR-016), and for each fault
  the derived `cut_by`. `link_faults` (019 D6) keeps "the order of its
  `faults` list".
- **Cut values.** A derived cut value of an interfaces-mode group is NaN in
  `Definition::recipe()` until a solve. Use `Definition::recipe_with(values)`
  with the boundaries of the current build (`Model` keeps them) in
  `refresh_faults` and `apply_extents`.
- **Blocked rule.** `blocked_foliations(recipe, seeds)`; spec 019 adds the
  fault conditions to the same place.
- **Data.** A fault keeps its `feature_name` rows of the model table or its
  own data source. Group functions get their rows only from observations.
- **Test recipes.** `tests/common/v3.rs::v3_recipe` converts a version 2
  golden recipe at run time. The Python references stay version 2.
- **Edits.** A new fault event: `HistoryEdit::Insert { event: Fault, feature: Some(entry), data }`.
  `HistoryEdit::Move` of a fault changes its users (impact by comparison,
  `history_effects`); 019 D10 fault edits stay `Edit` variants.
- **Report.** `UpdateReport::disagreements` does not exist;
  `UpdateReport::groups` holds the group reports.
- **Open for 019.** The warning for two intersecting faults of one level
  (`History::levels`, OP10).
