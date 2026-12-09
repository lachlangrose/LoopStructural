# Tasks: Geological history and stratigraphic column in Rust

**Input**: `specs/020-geological-history/` (`spec.md`, `plan.md`)
**Prerequisites**: `plan.md` (required), `spec.md`, specs 016 and 017 built, spec 018 built except its T020

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Orchestrator notes

- Run this file with the spec-orchestrator skill. It has the rules for the
  worktree, the sub agents, the checks and the commits.
- Waves: 21. Tiers: [S] = simple model, [M] = standard model.
- Do not start a task with "Blocked by".
- Build branch: do NOT use the default base of the orchestrator. Start
  `feat/020-geological-history` from `feat/018-native-unconformity` at the
  merge commit `24f8d671` or later, after the 020 documents (`spec.md`,
  `plan.md`, `tasks.md`, `cascade-impact.md`) and `specs/README.md` are
  committed there.
- **Spec 018**: its task T020 (final checks, `verification.md`) is still open.
  This spec needs only the built code of 018, not its verification. No task is
  blocked by it. T001 compares with `specs/018-native-unconformity/baseline.md`
  and, if it exists, with `specs/018-native-unconformity/verification.md`.
- **Spec 019** waits for this spec (each 019 task has "Blocked by: spec 020").
  This file has no dependency on 019.
- The `file:line` references of `plan.md` are from before the merge commit
  `24f8d671`. Find each named item again in the code before a change. If a
  name differs in the built code, use the built name and record it.
- All Rust paths in a `Context` are under `packages/loop_model_core/`, if the
  path does not say otherwise. Run the cargo commands of `Done when` in
  `packages/loop_model_core`.
- Build commands: as in `.dev-tools/project.json`: `cargo check --all-targets`,
  `cargo test --release`, `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`. No cargo lock script: run one
  cargo command at a time. From the repository root:
  `python3 packages/loop_common_core/tools/check_layers.py`, `pytest`,
  `ruff check LoopStructural packages`.
- Known failures can exist on the base. The rule is "no new failure". T001
  records the base.
- Open points: OP1 to OP14 are answered with the recommended defaults
  (`plan.md`, "Answers"). No task is blocked by an open point. OP10 (warning
  for two faults of one level) is a gap of this spec; spec 019 adds it.
- `resolve_history` and `group_data` are `pub(crate)`. So the tests of stage
  S1 (resolve, relations) and stage S3 (observations) are unit tests
  (`#[cfg(test)] mod tests`) in `src/history/resolve.rs` and
  `src/observations.rs`. The integration files `tests/history_relations.rs`
  and `tests/observations.rs` test the public API after the switch.
- S3 is built before the switch, when `Definition` has no history yet. So
  `src/observations.rs` has inner functions that take the source, the history
  and the tables (`group_rows`, `boundary_reports`). T021 adds the plan
  functions `group_data` and `interface_boundaries` as wrappers.
- The converter check R9 needs the public `Model` on version 3. So R9 is a
  separate function `check` (T031, T032), after the switch.
- **Switch window (T021 to T041).** In this window the integration test
  targets that are not reworked do not compile or fail. Use only the
  `Done when` commands, which name one test target (`--test NAME`) or the
  library (`--lib`). Use `cargo clippy --lib -- -D warnings` in this window.
  At Checkpoint S4 all targets compile and `cargo test --release` passes.
- In wave 16, T032 changes `examples/convert_recipe/convert.rs` while the
  other tasks compile it through `tests/common/v3.rs`. Run the `Done when` of
  each task of wave 16 again after all of them finish.
- "Not verified" items of the plan: T006 (key path through the tagged enum),
  T015 (each golden case converts), T044 (the converted example passes
  `evaluate_recipe`), T050 (the fixtures hold the rows of each foliation). A
  task that finds one false stops and reports.
- Hot files (chains): `src/api.rs` (T021, T024, T026, T049), `src/lib.rs`
  (T005, T016, T026, T027, T048), `src/history/resolve.rs` (T005, T008, T009,
  T010, T011, T029), `examples/convert_recipe/convert.rs` (T012, T014, T015,
  T032), `src/edit.rs` (T003, T027, T048), `tests/convert_v2.rs` (T013, T031,
  T050), `tests/unit_lookup.rs` (T023, T046, T051), `Cargo.toml` (T002, T012).

## Phase 1: Setup

- [x] T001 [Setup] [M] Record the test results of the base before the first change.
  - Files: `specs/020-geological-history/baseline.md`
  - Needs: none
  - Wave: 1
  - Done when: `baseline.md` has the commit hash, the cargo test counts, the ruff error count, the layer check result, the names of the failed tests of `pytest`, and says that spec 018 T020 is open.
  - Context: Run from the repository root: `cargo test --workspace --release`, `python3 packages/loop_common_core/tools/check_layers.py`, `ruff check LoopStructural packages`, `pytest`.
    Use the form of `specs/018-native-unconformity/baseline.md` and compare with it. Some golden values change from run to run: record names.
    If the Rust tests or the layer check fail, stop and report. Change no code.

## Phase 2: Stage S1, version 3 types, reader, resolve and relations

- [x] T002 [Found] [S] Add the dependency `serde_path_to_error` to the feature `recipe`.
  - Files: `packages/loop_model_core/Cargo.toml`, `Cargo.lock`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo check --all-targets` passes in `packages/loop_model_core`.
  - Context: In `[dependencies]`: `serde_path_to_error = { version = "0.1", optional = true }`.
    In `[features]`: add `"dep:serde_path_to_error"` to the list of `recipe`.
    `Cargo.lock` is at the repository root; let cargo update it. Add no other crate (plan, "Technical context").

- [x] T003 [Found] [M] Add `DataTarget::Unit` and the numeric column `thickness`.
  - Files: `packages/loop_model_core/src/data.rs`, `packages/loop_model_core/src/edit.rs`, `packages/loop_model_core/src/save.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo test --release --lib data` and `cargo check --all-targets` pass in `packages/loop_model_core`.
  - Context: `data.rs`: `pub enum DataTarget { Model, Feature(String), Unit(String) }`; doc of `Unit`: "The table of the unit or basement event of this name." Keep the derives (`Ord` order: Model, Feature, Unit).
    Add `"thickness"` to `NUMERIC` (the array length goes from 22 to 23). Add a unit test: a CSV column `thickness` is read as `RawColumn::Number`.
    `edit.rs` (about line 352) and `save.rs` (about line 111) have a `match` on `DataTarget` that returns the data source: add the arm `DataTarget::Unit(_) => None` with a comment "unit tables: spec 020 T027/T028".
    No other behaviour changes. Rules: `///` docs; clippy, fmt.

- [x] T004 [Found] [S] `Recipe::build_order` ignores a `cut_by` entry that names the feature itself (plan D1, OP5).
  - Files: `packages/loop_model_core/src/recipe.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo test --release --lib recipe` passes in `packages/loop_model_core`, with the new test.
  - Context: In `impl Recipe { pub fn build_order(&self) -> Result<Vec<String>, ModelError> }` (about line 1475): when the dependencies of a feature are collected, skip a `CutEntry` of its `cut_by` whose `feature` equals the name of the feature. Other entries do not change.
    A self cut is the own restriction of a free feature (it replaces the version 2 `unconformities` list entry).
    Add a unit test in `mod tests` of `recipe.rs`: a recipe with one foliation `a` with `cut_by: [{feature: a, keep: above, value: 0.0}]` gives `build_order() == Ok(vec!["a"])`; a cut of `a` by `b` and of `b` by `a` still gives the cycle error.
    Update the doc comment of `build_order`. Rules: clippy, fmt.

- [x] T005 [Found] [M] Add the module `history`: the version 3 types and the stubs of `parse_history` and `resolve_history` (plan D2, D3 types).
  - Files: `packages/loop_model_core/src/history/mod.rs`, `packages/loop_model_core/src/history/resolve.rs`, `packages/loop_model_core/src/lib.rs`, `packages/loop_model_core/src/error.rs`
  - Needs: T002
  - Wave: 3
  - Done when: `cargo check --all-targets` passes in `packages/loop_model_core`.
  - Context: `history/mod.rs`: all types of plan D2 exactly as written there (`HISTORY_VERSION = 3`, `HistoryRecipe`, `HistorySection`, `HistoryEvent` with `#[serde(tag = "kind", rename_all = "snake_case")]`, `BasementEvent`, `UnitEvent`, `GroupBlock`, `GroupMode`, `ObservationFilter`, `ExcludedRow`, `UnitDataKind`, `UnconformityEvent` (`#[serde(rename = "type")] kind: ContactType`), `ContactType { Erode, Onlap }`, `FaultEvent`, `FoldPlaceholder`, `IntrusionPlaceholder`).
    Each struct: `Debug, Clone, PartialEq, Serialize, Deserialize`, `#[serde(deny_unknown_fields)]`; each `Option` field: `skip_serializing_if = "Option::is_none"`. Enums of values also derive `Copy, Eq`. Reuse `recipe::{BoundingBoxEntry, DataSource, Colour, ScalarSettings, Feature}`.
    `pub fn parse_history(text: &str, json: bool) -> Result<HistoryRecipe, ModelError>`: body gives `ModelError::Recipe { path: String::new(), reason: "not implemented".into() }`.
    `history/resolve.rs`: `History`, `HistoryGroup`, `HistoryUnit` (pub, `Debug, Clone, PartialEq`), `Resolved`, `CutSlot`, `CutPlace` (pub(crate)) as in plan D3; `pub(crate) fn resolve_history(source: &HistoryRecipe, tables: &BTreeMap<DataTarget, Arc<RawTable>>) -> Result<Resolved, ModelError>` with the same stub error. `mod.rs`: `pub mod resolve; pub use resolve::{History, HistoryGroup, HistoryUnit};`.
    `lib.rs`: `#[cfg(feature = "recipe")] pub mod history;` and re-export `HistoryRecipe, HistoryEvent, History, HistoryGroup, HistoryUnit, GroupMode, ContactType, UnitDataKind`.
    `error.rs`: the `Display` text of `RecipeVersion { found: 2, .. }` names the converter: `cargo run -p loop-model-core --example convert_recipe -- IN OUT`. Other versions keep the present text.
    Allow `dead_code` only on the stubs, with a comment. Rules: `///` docs on each public item; clippy, fmt.

- [x] T006 [US1] [M] Test: the version 3 reader (FR-001, FR-002, FR-021; story 1 scenario 16).
  - Files: `packages/loop_model_core/tests/history_read.rs`
  - Needs: T005
  - Wave: 4
  - Done when: `cargo test --release --test history_read` in `packages/loop_model_core` FAILS before T007, then passes after T007.
  - Context: Public API only: `loop_model_core::history::parse_history(text, json)`, `HistoryRecipe`, `ModelError`. Write the recipes as YAML and JSON text in the test.
    Cases: a valid history with each event kind (basement, units with a group block, erode, onlap, fault, fold and intrusion placeholders) and a `features` list parses in YAML and in JSON, and `serde_json::to_string` then `parse_history` gives an equal value.
    A wrong `schema` gives `Recipe { path: "schema", .. }`. Version 2 gives `RecipeVersion { found: 2, supported: 3 }`, and its text contains `convert_recipe`. Version 4 gives `RecipeVersion { found: 4, .. }`.
    An unknown key in a unit (for example `model.history[3].thicknes`) gives `Recipe` with a `path` that starts with `model.history[3]` (the path can stop at the list item: accepted). A wrong type of `thickness` gives a path with `model.history`.
    An unknown `kind` of an event, and an unknown observation kind in `exclude.kinds`, give `Recipe`.

- [x] T007 [US1] [M] Implement `parse_history` (plan D2).
  - Files: `packages/loop_model_core/src/history/mod.rs`
  - Needs: T006
  - Wave: 5
  - Done when: `cargo test --release --test history_read` passes in `packages/loop_model_core`.
  - Context: Steps: (1) read a `serde_json::Value` (JSON) or a `serde_yaml_ng::Value` (YAML), as `recipe::parse` does (copy its line and column error text). (2) `schema` must be `"LoopStructural.GeologicalModelRecipe"`, else `Recipe { path: "schema" }`. A `version` other than 3 gives `ModelError::RecipeVersion { found, supported: HISTORY_VERSION }`; no integer gives `Recipe { path: "version" }`.
    (3) Deserialize with `serde_path_to_error::deserialize` (JSON: on `serde_json::Deserializer::from_str`; YAML: on `serde_yaml_ng::Deserializer::from_str`). An error gives `ModelError::Recipe { path: e.path().to_string(), reason: e.inner().to_string() }`.
    Checks that need the groups (FR-029, derived keys) are in `resolve_history`, not here.
    Not verified: that the path goes through the tagged `HistoryEvent`. If it stops at `model.history[i]`, that is accepted; if it is empty, stop and report.
    Rules: `///` docs; no panic on bad input; clippy, fmt.

- [x] T008 [US1] [M] Test: resolve steps 1 to 6, as unit tests in `resolve.rs` (FR-003 to FR-006, FR-009, FR-017, FR-020, FR-024, FR-029, FR-030, FR-033).
  - Files: `packages/loop_model_core/src/history/resolve.rs`
  - Needs: T005, T003
  - Wave: 4
  - Done when: `cargo test --release --lib history::resolve::tests::resolve_` in `packages/loop_model_core` FAILS before T009, then passes after T009.
  - Context: Add `#[cfg(test)] mod tests` at the end of `resolve.rs`. Make sources with `serde_json::from_str::<HistoryRecipe>` (not `parse_history`) and tables as `BTreeMap<DataTarget, Arc<RawTable>>` with columns `unit`, `kind`, `X`, `Y`, `Z`, `nx`, `ny`, `nz`, `thickness`. Name each test `resolve_<case>`.
    Cases: 2 groups from an erode (scenario 1); group name from the block, else the oldest unit (OP11); a group with no `feature` gets a new `Feature::Foliation` with the group name (scenario 13); a group block naming a declared folded foliation uses it (scenario 14).
    Errors (`ModelError::Recipe`, path `model.history[i]`, the names in `reason`): basement not at index 0; two units with one name; thickness 0, -1, NaN (names the unit); two equal ids; a fault between two units of one group (names the event, the two units and the two fixes, FR-017); two unconformities with no unit between; erode with no group above; onlap with no group below; two units of a group with `group`; two groups name one feature; a group name that is also a free feature; a group function with `data_source`, `faults` or `cut_by`; a declared fault with `cut_by`; a fault event for an unknown fault, and a declared fault with no event.
    Ids: units with no id get `max + 1` in history order; ids stay when a unit is added below (scenario 15).
    Thickness and mode (OP3): history value; else median of 3 observations (even count: mean of the two middle); missing below the top unit gives interfaces; top unit needs none, except under an onlap; forced values with a missing thickness is blocked with the unit name; no observation is blocked; interfaces with no orientation is blocked (FR-033).
    Boundaries: values mode `[base_value, base_value + t0, ...]` (default `base_value` 0.0; NaN where a thickness is missing); interfaces mode all NaN. Basement: absent event gives `Some` with name `basement`; `enabled: false` gives `None`.

- [x] T009 [US1] [M] Implement resolve steps 1 to 6 (plan D3).
  - Files: `packages/loop_model_core/src/history/resolve.rs`
  - Needs: T008, T007
  - Wave: 6
  - Done when: `cargo test --release --lib history::resolve::tests::resolve_` passes in `packages/loop_model_core`.
  - Context: Follow plan D3 steps 1 to 6 in that order: events, groups, group blocks, counts (one pass over the observation rows of all tables: the model table rows with a `unit` cell and each `DataTarget::Unit` table), thickness and mode, boundaries.
    Orchestrator decision (plan "Answers"): the `String` of `HistoryGroup::below` and `above` is the name of the unconformity event. The T008 tests assert this.
    Each error is `ModelError::Recipe { path: format!("model.history[{i}]"), reason }` with the names. Derived-key errors use the path `model.features[{j}]` and name the feature.
    The median of an even count is the mean of the two middle values. Use only finite thickness observations above 0.
    Fill `History { groups, basement, levels: Vec::new(), positions }`; T011 fills `levels`. For now `Resolved.recipe` holds the declared features plus the new group functions, with no derived lists, and `slots` is empty.
    Until T029, `ModelSection` still has `stratigraphic_column`: set it to `ColumnEntry { elements: Vec::new(), group_mapping: BTreeMap::new() }`.
    Rules: `///` docs; no panic; clippy, fmt.

- [x] T010 [US2] [M] Test: relations from the history and the resolved recipe, as unit tests in `resolve.rs` (FR-014 to FR-016, FR-025 to FR-027; story 2 scenarios 1 to 6; SC-004).
  - Files: `packages/loop_model_core/src/history/resolve.rs`
  - Needs: T009
  - Wave: 7
  - Done when: `cargo test --release --lib history::resolve::tests::relations_` in `packages/loop_model_core` FAILS before T011, then passes after T011.
  - Context: Test model of story 2: groups G0 (units a, b), erode E1, G1 (c, d), faults F1 and F2 (one level), G2 (e) above onlap O1, then fault F3. Write the expected lists by hand from plan D4 and compare with `Resolved.recipe` (each group function: `faults` in restore order, `cut_by`; `unconformities`) and `History.levels`, `History.positions`.
    Rules to check: a fault at p acts on each group with all units before p; `acts_on` replaces it. An erode at p truncates each fault with `pos < p` (cut `{feature: function above, keep: Below, value: boundaries[0]}`, nearest erode first); `truncates` replaces it; an onlap truncates no fault.
    Own restrictions: erode gives the group above `{kind: Erosional, value: boundaries[0]}`; onlap gives the group below `{kind: Onlap, value: top boundary}`. Cuts of group functions: the walk of plan D4 (erode: add, continue; onlap: stop, with the extra cut of the group below when it is not directly below), then `keep: Above` from an onlap directly below.
    Restore order: edges from `faults` (displaces), `abuts`, `splays`; no edge: larger position first. Two faults of one level with no stated relation give no relation (scenario 3). A cycle gives the 016 cycle error with the names; a fault that abuts or splays from a fault of a later level gives an error with the two names.
    A free feature keeps its own lists. A NaN derived value (interfaces mode) gives a `CutSlot` with its target, place, group and boundary index.

- [x] T011 [US2] [M] Implement relations and resolve steps 7 to 9 (plan D3, D4).
  - Files: `packages/loop_model_core/src/history/resolve.rs`
  - Needs: T010, T004
  - Wave: 8
  - Done when: `cargo test --release --lib history::resolve` passes in `packages/loop_model_core`.
  - Context: Step 7: plan D4, all rules (`pos(e)` is the index in `model.history`; levels are runs of consecutive structural events). Step 8: derived `faults` (restore order, youngest first), `cut_by` and `unconformities` on the resolved features; a NaN value gets a `CutSlot { target, place: CutPlace::CutBy(i) | CutPlace::Unconformity(i), group, boundary }`.
    Step 9: run `Recipe::build_order` on the resolved recipe; return its error.
    Use the types `CutEntry { feature, keep: Keep, value }` and `UnconformityEntry { feature, kind: UnconformityType, value }` of `recipe.rs`. `ContactType::Erode` maps to `UnconformityType::Erosional`, `Onlap` to `Onlap`.
    Rules: `///` docs; no panic; clippy, fmt.

**Checkpoint S1**: `cargo test --release --lib history` and `cargo test --release --test history_read` pass.

## Phase 3: Stage S2, converter

- [x] T012 [Found] [M] Add the converter program, its stub and the test helper `v3_recipe` (plan D6).
  - Files: `packages/loop_model_core/Cargo.toml`, `packages/loop_model_core/examples/convert_recipe/main.rs`, `packages/loop_model_core/examples/convert_recipe/convert.rs`, `packages/loop_model_core/tests/common/v3.rs`, `packages/loop_model_core/tests/common/mod.rs`
  - Needs: T005, T002
  - Wave: 4
  - Done when: `cargo check --all-targets` passes in `packages/loop_model_core`.
  - Context: `Cargo.toml`: `[[example]] name = "convert_recipe"`, `path = "examples/convert_recipe/main.rs"`, `required-features = ["recipe"]`.
    `convert.rs`: `pub struct Converted { pub recipe: HistoryRecipe, pub tables: Vec<(String, Vec<Vec<String>>)>, pub notes: Vec<String> }`; `pub fn convert(v2_text: &str, json: bool, folder: Option<&Path>) -> Result<Converted, String>` (stub: `Err("not implemented".into())`); `pub fn write(converted: &Converted, recipe_path: &Path) -> Result<(), String>` (full: the recipe as JSON for `.json`, else YAML; each table as CSV next to it, cells as written).
    `main.rs`: `mod convert;` CLI `convert_recipe IN OUT [--accept-differences]`: convert, write, print `notes`; if `<stem>.fields.npz` is next to `IN`, copy the fields with `load_solved_fields(path, &recipe_digest(v2_text, json)?)` and `write_solved_fields(out_fields, &recipe_digest(v3_text, json)?, &fields)`. Exit 0 on success, 2 on an error. T032 adds the check and exit 1.
    `tests/common/v3.rs`: `#[path = "../../examples/convert_recipe/convert.rs"] mod convert;` and `pub fn v3_recipe(v2_path: &Path) -> PathBuf`: convert one time into `env!("CARGO_TARGET_TMPDIR")/v3/<case>/recipe.<ext>` (write to a temporary folder, then rename; a second call reuses it). The data file paths of the source stay readable (copy or absolute path).
    `tests/common/mod.rs`: `pub mod v3;` with `#[allow(dead_code)]` as the other helpers. Rules: `///` docs; clippy, fmt.

- [x] T013 [US1] [M] Test: the converter rules R1 to R8 and R10, and the conversion of all golden cases (FR-022, FR-023).
  - Files: `packages/loop_model_core/tests/convert_v2.rs`
  - Needs: T012, T007
  - Wave: 6
  - Done when: `cargo test --release --test convert_v2` in `packages/loop_model_core` FAILS before T014, then passes after T015.
  - Context: Use `#[path = "../examples/convert_recipe/convert.rs"] mod convert;` or `mod common;` (`common::v3`). Small version 2 texts written in the test, then `convert` and compare the `HistoryRecipe` and the `notes`.
    Name the tests `groups_<case>` for R1 to R5 and R10, and `faults_<case>`, `observations_<case>` for R6 to R8.
    R1: a column of 2 parts gives 2 groups with block `name` = the mapped feature (`group_mapping`, else `Group_<i>`, i from the top). R2: a feature not in a group is declared as written; its list entry becomes a first `cut_by` self entry (`Erosional`: keep above; `Onlap`: keep below). R3: age order from the cuts, ties by column order. R4: erode or onlap from the list entries; none: the younger group becomes a free feature, its units dropped, a note. R5: `base_value` from the list value, else the lowest `min_value`; units with `max_value <= base_value` dropped (lowest group: the youngest of them becomes the basement); thickness `max - max(min, base)`; duplicate names get `_<id>`.
    R6: fault after the youngest group of its users, in the reverse of the `faults` list. R7: `acts_on` and `truncates` written only for a difference; an impossible fault cut is an error. R8: `val` row gives kind `value` (unit of the interval, else the lowest unit); vector row gives `orientation` (lowest unit); both gives two rows, value first; `interface`, `l`, `u`, `pair_id` or `tangent` on such a row is an error.
    Golden: for each folder of `../../tests/model_golden/cases/*/recipe.yaml`, `convert` gives `Ok` and `parse_history` accepts the written text. If a case fails, the test names it.

- [x] T014 [US1] [M] Implement the converter rules R1 to R5 and R10 (plan D6).
  - Files: `packages/loop_model_core/examples/convert_recipe/convert.rs`
  - Needs: T013
  - Wave: 7
  - Done when: `cargo test --release --test convert_v2 groups_` passes in `packages/loop_model_core`.
  - Context: Read version 2 as a `serde_yaml_ng::Value` (or `serde_json::Value`). Deserialize only the feature entries with the public `loop_model_core::recipe::Feature`. Keep CSV cells as text.
    Column rule of 016 (copy; the crate function is private and T029 removes it): split `model.stratigraphic_column.elements` at the unconformity elements (an element with `unconformity_type`), reverse the parts, drop the empty parts, number them `Group_0` (top) and up; inside a part the units are reversed (top first).
    R1 to R5 and R10 as in plan D6. Each change goes in `notes`: dropped unit, renamed unit, group made a free feature, explicit list written.
    Rules: no panic on bad input (return `Err(String)`); clippy, fmt.

- [x] T015 [US1] [M] Implement the converter rules R6 to R8, and convert all golden cases (plan D6).
  - Files: `packages/loop_model_core/examples/convert_recipe/convert.rs`
  - Needs: T014
  - Wave: 8
  - Done when: `cargo test --release --test convert_v2` passes in `packages/loop_model_core`, and each golden case converts.
  - Context: R6 to R8 as in plan D6. R7 compares with the simple position rules of plan D4 (a fault at p acts on each group before p; an erode at p truncates each fault before p), computed in the converter.
    R8 splits the rows of group functions. Rows of other features (faults, free features) stay as written, with `feature_name`. A model table row gets `unit` and `kind` and no `feature_name`.
    Not verified: that the R3 order and the R4 rule give a valid history for all golden cases. If a case cannot convert, STOP and report the case and the reason. Do not change the rules without the maintainer.

**Checkpoint S2**: `cargo test --release --test convert_v2` passes.

## Phase 4: Stage S3, observations to constraints

- [x] T016 [Found] [M] Add `src/observations.rs`: the report types, `OPEN_BOUND`, `MethodClass` and the stubs (plan D8, D9).
  - Files: `packages/loop_model_core/src/observations.rs`, `packages/loop_model_core/src/lib.rs`
  - Needs: T005, T003
  - Wave: 4
  - Done when: `cargo check --all-targets` passes in `packages/loop_model_core`.
  - Context: Types of plan D8 exactly: `GroupReport { group, function, mode: GroupMode, forced, boundaries: Vec<BoundaryReport>, thicknesses: Vec<ThicknessReport>, excluded: Vec<ExcludedObservation>, value_rows: usize, blocked: Option<String> }`, `BoundaryReport { below: Option<String>, above: Option<String>, value: f64, contacts: usize, spread: f64 }`, `ThicknessReport { unit, count, median, spread, used: bool }`, `ExcludedObservation { table: DataTarget, row: usize, unit: Option<String>, reason: String }`; all `Debug, Clone, PartialEq`.
    `pub const OPEN_BOUND: f64 = 1.0e300;` `pub(crate) enum MethodClass { Grid, Mesh }`.
    Stubs (bodies give `ModelError::Recipe { path: String::new(), reason: "not implemented".into() }`):
    `pub(crate) fn group_rows(source: &HistoryRecipe, history: &History, tables: &BTreeMap<DataTarget, Arc<RawTable>>, group: &str, method: MethodClass) -> Result<(PreparedData, GroupReport), ModelError>`;
    `pub(crate) fn boundary_reports(source: &HistoryRecipe, history: &History, tables: &BTreeMap<DataTarget, Arc<RawTable>>, group: &str, field: &dyn Fn(&[[f64; 3]]) -> Vec<f64>) -> Result<Vec<BoundaryReport>, ModelError>`.
    `lib.rs`: `#[cfg(feature = "recipe")] pub mod observations;` and re-export `GroupReport, BoundaryReport, ThicknessReport, ExcludedObservation, OPEN_BOUND`. Rules: `///` docs; clippy, fmt.

- [x] T017 [US1] [M] Test: observations to rows and the report, as unit tests in `observations.rs` (FR-007 to FR-010, FR-028, FR-029, FR-031, FR-033; OP1, OP7, OP13).
  - Files: `packages/loop_model_core/src/observations.rs`
  - Needs: T016, T009
  - Wave: 7
  - Done when: `cargo test --release --lib observations::tests` in `packages/loop_model_core` FAILS before T018, then passes after T018.
  - Context: Make the `History` with `resolve_history`. A 2-group history; one row of each kind (`top`, `base`, `inside`, `orientation`, `thickness`, `value`). Compare `group_rows` with a hand-written `PreparedData` (row order kept; NaN equals NaN).
    Values mode, unit k, boundaries b: top `val = b[k+1]`; base `val = b[k]`; inside `l = b[k]`, `u = b[k+1]`, open side `-OPEN_BOUND`/`OPEN_BOUND`; orientation vector as written (`polarity`, strike and dip as in `prepare_data`); value `val` as written; thickness gives no row. Defaults: `w` 1.0, `coord` 0, `polarity` 1.0.
    Interfaces mode: top `interface = pair_id = k + 1`; base `= k`; inside `pair_id = k + 0.5`; column `chain` 1.0 on the rows with `pair_id`.
    Excluded with a reason: unknown unit (row and unit named); unit of another group; filter by kind, by unit and by row (each named); position not finite; `top` of the top unit of the model; a basement row of a kind other than `top`; `inside` with `MethodClass::Mesh`. Basement `top` is the base of the lowest unit.
    Report: 3 thickness observations give count 3, median and spread `max - min`; `value_rows`; a mesh group in interfaces mode is blocked. Model table rows and unit table rows are both used (scenario 12).
    `boundary_reports`: hand field `|p| p.z`; boundary value = median at the contacts; spread; no point gives NaN.

- [x] T018 [US1] [M] Implement `group_rows` and `boundary_reports` (plan D9).
  - Files: `packages/loop_model_core/src/observations.rs`
  - Needs: T017
  - Wave: 8
  - Done when: `cargo test --release --lib observations` passes in `packages/loop_model_core`.
  - Context: Plan D9 steps 1 to 6 with the inner signatures of T016. Rows: model table rows with a `unit` cell, then each unit table in history order. The filter is the `exclude` of the group block (OP13).
    Output columns: those of `prepare_data` plus `chain`. Memory: `try_reserve_exact` on each column; a failure gives `ModelError::Core(CoreError::OutOfMemory ..)` (find the variant in `loop_common_core::error`).
    `boundary_reports`: boundary k uses the kept `top` rows of unit k-1 and `base` rows of unit k (basement `top` for k = 0); value is the median of the non-NaN field values; spread `max - min`; no point: NaN, and the report says so.
    One pass over the rows: no per-row allocation (SC-006: 1 000 000 rows in less than 1 s). Rules: `///` docs; clippy, fmt.

- [x] T019 [P] [US1] [M] Test: the chain rule of the pair rows, as unit tests in `rows.rs` (OP8).
  - Files: `packages/loop_model_core/src/instructions/rows.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo test --release --lib instructions::rows::tests::chain_` in `packages/loop_model_core` FAILS before T020, then passes after T020.
  - Context: `PreparedData` with columns `X Y Z pair_id chain`. With `chain = 1` on all rows: each row of id i pairs with the first row of id i+1 (in sorted id order), and the first row of id i pairs with each row of id i+1; nothing else. Ids 0, 1, 2 with 2 rows each give the expected `(a, b)` list.
    Rows without the column `chain` (or `chain = 0`) keep the 017 rule (all pairs of different ids, limit 100 000 rows).
    Linear count: 5 000 rows for each of 3 ids with `chain = 1` gives fewer than 30 000 pair rows and no limit error.
    Weights 1.0, bounds `[-inf, f64::EPSILON]`. Use `data_tables` then `grid_inputs` as the present tests of `rows.rs` do.

- [x] T020 [US1] [M] Implement the chain rule in `select_pairs` (plan D9, OP8).
  - Files: `packages/loop_model_core/src/instructions/rows.rs`
  - Needs: T019
  - Wave: 3
  - Done when: `cargo test --release --lib instructions` passes in `packages/loop_model_core`.
  - Context: `data_tables` reads the column `chain` of `PreparedData` (absent: 0.0) and stores it as column 4 of the `inequality_pairs` table (`cols: 5`: x, y, z, id, chain). `select_pairs(feature, t)` reads the id at `i * t.cols + 3` and the flag at `+ 4`.
    Rows with flag 1 use the chain rule; other rows keep the 017 rule. Count the rows before the allocation; keep `MAX_PAIR_ROWS` for the 017 rule.
    `model/build.rs` reads columns 0 to 2 of this table with `rows(&data.inequality_pairs, &p.a, 0, 3)`. Check that no reader assumes `cols == 4`; if one does, STOP and report. Do not change `model/build.rs`.
    Rules: `///` docs; clippy, fmt.

**Checkpoint S3**: `cargo test --release --lib observations instructions` passes.

## Phase 5: Stage S4, the switch to version 3 and the rework of the tests

- [x] T021 [Found] [M] Hold the version 3 source in `Definition`, and load version 3 (plan D5, D11 load).
  - Files: `packages/loop_model_core/src/definition.rs`, `packages/loop_model_core/src/observations.rs`, `packages/loop_model_core/src/api.rs`, `packages/loop_model_core/src/instructions/mod.rs` (test module only), `packages/loop_model_core/src/save.rs` (test module only), `packages/loop_model_core/src/history/resolve.rs` (derives of `CutSlot` and `CutPlace` only)
  - Needs: T011, T018
  - Wave: 9
  - Done when: `cargo check --lib` and `cargo test --release --lib` pass in `packages/loop_model_core` (integration tests: switch window).
  - Context: `Definition` fields of plan D5: `source: HistoryRecipe`, `recipe: Recipe` (resolved), `history: History`, `slots: Vec<CutSlot>`, `tables`, `folder`, `read`, `written_nan`. `pub type BoundaryValues = BTreeMap<String, Vec<f64>>;`. Equality compares `source` and `tables`.
    `pub(crate) fn load(source: HistoryRecipe, folder: Option<&Path>)`: read the model table, each unit and basement table (`DataTarget::Unit(name)`) and each declared feature table, then `resolve_history`. Methods: `source()`, `recipe()`, `history()`, `recipe_with(&BoundaryValues) -> Recipe` (fill each `CutSlot` from `values[group][boundary]`), `prepared_data(feature)`.
    `check_data`: the model table needs `unit` and `kind`, or `feature_name` or `type`; a row with both `unit` and `feature_name` gives `ModelError::Data`.
    `prepared_data`: a group function gives the rows of `group_data` (method class from its `interpolatortype`: FDI is `Grid`, PLI and P2 are `Mesh`); other features keep the 016 rule.
    `observations.rs`: `pub(crate) fn group_data(def: &Definition, group: &str, method: MethodClass)` and `pub(crate) fn interface_boundaries(def: &Definition, group: &str, field: &dyn Fn(&[[f64; 3]]) -> Vec<f64>) -> Result<Vec<BoundaryReport>, ModelError>`: wrappers of `group_rows` and `boundary_reports`.
    `api.rs`: `from_recipe_str` calls `parse_history` and `Definition::load(source, base)`; `order` from `def.recipe().build_order()`. New `pub fn source(&self) -> &HistoryRecipe` and `pub fn history(&self) -> &History` on `Model`.
    User answer (2026-12-09): the lib test modules of `instructions/mod.rs` and `save.rs` call `Definition::load` with a version 2 `Recipe`; T021 makes their helpers load a version 3 source, so that `cargo test --release --lib` compiles and passes. `CutSlot` and `CutPlace` derive `Debug, Clone` (no manual impls).
    `edit.rs` keeps working on `def.recipe` until T027. Rules: `///` docs; clippy (`--lib`), fmt.

- [x] T022 [US2] [S] Add the placeholder events `EventKind::Fold` and `EventKind::Intrusion` (FR-018, plan D10).
  - Files: `packages/loop_model_core/src/relations.rs`
  - Needs: T021
  - Wave: 10
  - Done when: `cargo check --lib` and `cargo test --release --lib relations` pass in `packages/loop_model_core`.
  - Context: In `pub enum EventKind` add `Fold` ("A fold placeholder of the history. The model does not build it.") and `Intrusion` (same text for an intrusion).
    In `impl Definition { pub fn events(&self) -> Vec<Event> }`: after the feature events and before the contacts, add one `Event { name, kind, value: None, contact: None, frame_block: false }` for each `HistoryEvent::Fold(FoldPlaceholder { name, .. })` and `HistoryEvent::Intrusion(IntrusionPlaceholder { name })` of `self.source.model.history`, in history order.
    `unsupported_events` of `api.rs` gives `false` for these kinds already (`_ => false`), so they are in `not_built_events`. Do not change `api.rs`.
    Rules: `///` docs; clippy, fmt.

- [x] T023 [P] [US1] [M] Test: the unit lookup on hand-made snapshots (FR-011 to FR-013, FR-020; story 1 scenarios 7 and 8).
  - Files: `packages/loop_model_core/tests/unit_lookup.rs`
  - Needs: T021
  - Wave: 10
  - Done when: `cargo test --release --test unit_lookup lookup_` in `packages/loop_model_core` FAILS (it does not compile) before T024, then passes after T024.
  - Context: Do not use `mod common` in this task. Make a `ModelSnapshot` by hand as `tests/model_eval.rs` does, with flat fields (value = z). New types: `Group { name: String, feature: Option<usize>, ids: Vec<i64>, boundaries: Vec<f64> }` (len ids + 1, oldest first), `ModelSnapshot.basement: Option<i64>`, `fn lookup_units(&self, points: &[[f64; 3]], threads: usize) -> Result<Vec<i64>, String>`.
    Cases (name `lookup_<case>`): outside `bounds` gives -1; above the top boundary gives the top unit (open above); below the base gives the basement id; basement `None` gives the lowest unit in a higher group and -1 below the lowest group with no group value; a value on a contact gives the unit above (FR-012); the youngest group with a value wins; a group with no feature or a NaN value is skipped; a NaN boundary between two finite boundaries that hold the value gives -1; no group has a value gives the basement id, else -1.
    Two groups: G1 above G0 with an erode; points where G1 has a value use G1. With `threads` 1 and 4 the result is equal.

- [x] T024 [US1] [M] Make the snapshot groups and the unit lookup; load the groups from the fields (plan D7, D11 load).
  - Files: `packages/loop_model_core/src/model/mod.rs`, `packages/loop_model_core/src/model/eval.rs`, `packages/loop_model_core/src/groups.rs`, `packages/loop_model_core/src/load.rs`, `packages/loop_model_core/src/api.rs`, `packages/loop_model_core/src/model/fold.rs` (the `ModelSnapshot` literal of its tests only), `packages/loop_model_core/tests/unit_lookup.rs` (one regression test, review fix from T046)
  - Needs: T021, T023
  - Wave: 11
  - Done when: `cargo test --release --test unit_lookup lookup_` and `cargo test --release --lib groups load` pass in `packages/loop_model_core`.
  - Context: `model/mod.rs`: new `Group` (T023), remove `Unit`, add `basement: Option<i64>` to `ModelSnapshot`. `model/eval.rs`: `lookup_units` (plan D7 steps 1 to 3) replaces `model_ids`; evaluate the value of each group with `feature_values` (regions applied), from the youngest group; stop at the first group with a value.
    `groups.rs`: `pub(crate) fn snapshot_groups(history: &History, values: &BoundaryValues, indices: &HashMap<String, usize>) -> Vec<Group>` (oldest first; feature from `indices[function]`; boundaries from `values[group]`, else `HistoryGroup::boundaries`). Remove `column_groups`, `column_disagreements` and their tests; write new unit tests for `snapshot_groups`.
    `load.rs`: `empty_model` sets `basement: None`. `model_from_fields(def: &Definition, order: &[String], fields: &SolvedFields)`: load as in 018; then the values-mode boundaries from `History`, plus for each loaded interfaces-mode group `interface_boundaries` on its raw loaded field; `apply_extents(&def.recipe_with(&values), ..)`; groups with `snapshot_groups`; `basement` from `History::basement` id. Convert the unit tests of `load.rs` to version 3 text.
    `api.rs`: `evaluate_ids` calls `lookup_units`; the update calls `snapshot_groups` with values-mode boundaries only (T026 adds the interfaces mode); `disagreements` stays an empty list until T026; `from_recipe_file` passes `&engine.definition` to `model_from_fields`.
    Rules: `///` docs; no panic on a bad file; clippy (`--lib`), fmt.

- [x] T025 [US1] [M] Test: update with observations, the report and the boundary values through `Model` (story 1 scenarios 2 to 6, 9 to 12; FR-008 to FR-010, FR-013, FR-031, FR-033).
  - Files: `packages/loop_model_core/tests/observations.rs`
  - Needs: T021
  - Wave: 10
  - Done when: `cargo test --release --test observations` in `packages/loop_model_core` FAILS (it does not compile) before T026, then passes after T026.
  - Context: `mod common;`. Write version 3 JSON text in the test (2 groups, one erode, a model table and a unit table as inline sources). Public API: `Model::from_recipe_str`, `Model::constraints(group) -> Result<(PreparedData, GroupReport), ModelError>`, `Model::update() -> UpdateReport` (field `groups: Vec<GroupReport>`), `Model::boundary_values(group) -> Result<Vec<f64>, ModelError>`, `Model::evaluate_ids`.
    Scenarios: 2 (values-mode rows), 3 (median of 3 thicknesses, count and spread), 4 (interfaces mode rows and `mode` in the report), 5 (a small FDI build in interfaces mode: the boundary value is the median of the field at the contacts, the spread is in the report; use the real FDI factory as `tests/update_foliation.rs` does), 6 (forced values with a missing thickness: `blocked` names the unit, and the group function is in `UpdateReport::blocked`), 9 (`boundary_values` after the update with a factory that panics on a new solve: no solve), 10, 11, 12.
    Edge cases: no observation in a group (blocked, names the group); interfaces mode with no orientation (blocked, the reason says orientation); a boundary with no contact (NaN, named); a group function with its own data table (load error that names it); a placeholder does not make `evaluate_ids` fail (OP9).

- [x] T026 [US1] [M] Update with observations: report, blocked seeds, boundary values and extents (plan D8, D10).
  - Files: `packages/loop_model_core/src/api.rs`, `packages/loop_model_core/src/instructions/mod.rs`, `packages/loop_model_core/src/extents.rs`, `packages/loop_model_core/src/lib.rs`, `packages/loop_model_core/src/load.rs` (the `blocked_foliations` call only)
  - Needs: T024, T025, T022, T020
  - Wave: 12
  - Done when: `cargo test --release --test observations --test unit_lookup` and `cargo test --release --lib instructions extents` pass in `packages/loop_model_core`.
  - Context: `api.rs`: remove `Disagreement` and `UpdateReport::disagreements`; add `#[cfg(feature = "recipe")] pub groups: Vec<GroupReport>`. Update steps 1 to 5 of plan D10: seeds from `HistoryGroup::blocked` and mesh groups in interfaces mode; reports of built groups; `values: BoundaryValues` (values mode from `History`, interfaces mode from `interface_boundaries` on the raw field, groups not built keep the last values); a `CutSlot` that stays NaN blocks its target ("boundary has no value"); `recipe_with`, `apply_extents`, `snapshot_groups`, `basement`. `Model` keeps `boundaries: BoundaryValues` in its state and in `Committed` (undo restores them).
    New `Model` methods: `constraints(&self, group: &str)` and `boundary_values(&self, group: &str)` (plan D10). `extents` uses `recipe_with(&self.boundaries)`. `evaluate_ids` with no `JobSource`: `Blocked { features }` when a group function is blocked or has no field; `UnsupportedEvents` without the placeholders (OP9).
    `instructions/mod.rs`: `pub(crate) fn blocked_foliations(recipe: &Recipe, seeds: &BTreeSet<String>) -> BTreeSet<String>` (the 018 propagation also starts from the seeds); `make_job` of a group function gets its rows through `def.prepared_data` with the `MethodClass` of its `interpolatortype`. Update all callers.
    `extents.rs`: doc of the inputs (resolved recipe with `recipe_with`); convert the unit tests to version 3 text; add a test: a self `cut_by` entry gives the same `Extent` as the 018 list entry (Erosional = keep above, Onlap = keep below).
    `lib.rs`: remove `Disagreement` from `pub use api::{..}`. Rules: `///` docs; clippy (`--lib`), fmt.

- [x] T027 [US3] [M] Run the 016 edits on the version 3 source and remove the column edits (plan D12, first part).
  - Files: `packages/loop_model_core/src/edit.rs`, `packages/loop_model_core/src/lib.rs`
  - Needs: T026, T003
  - Wave: 13
  - Done when: `cargo check --lib` and `cargo test --release --lib` pass in `packages/loop_model_core`.
  - Context: Remove `Edit::Column`, `Edit::SetUnconformity`, `ColumnEdit`, `column_group_units`, `group_rows`, `update_unit_values`, `remap` and the other column helpers. `lib.rs`: remove `ColumnEdit` from `pub use edit::{..}`.
    From T028: the lib test `save::tests::json_save_writes_null_for_a_missing_number_after_an_edit` fails until the data edits change `def.source` (the save writes the source). It must pass after this task; it is part of `cargo test --release --lib`.
    Each edit changes `def.source` (and the tables), then calls `resolve_history` again; on an error the definition does not change.
    `Setting` of a group function that the history makes changes `GroupBlock::settings`; of a declared feature, the entry in `source.model.features`. `Data` accepts `DataTarget::Unit` (the `data_source` of that unit or basement event; replace the temporary arm of T003).
    `AddFeature` of a fault gives `ModelError::Edit` ("insert a fault event"); `RemoveFeature` of a fault also removes its event; of a group function gives `InUse`.
    `AddRelationship` / `RemoveRelationship` of `UnconformityBase`, or of `FaultActs` or `Cut` on a group function, give `Edit` ("the history gives this relation"). Other relations change the declared feature.
    Rules: `///` docs; clippy (`--lib`), fmt.

- [x] T028 [US1] [M] Save the version 3 source and the unit tables (plan D11 save).
  - Files: `packages/loop_model_core/src/save.rs`
  - Needs: T021, T003
  - Wave: 10
  - Done when: `cargo test --release --lib save` passes in `packages/loop_model_core`.
  - Context: `save` writes `def.source` (never the resolved recipe), and the model table, each unit table and each declared feature table. `with_null_cells` and the private function `source` also cover `DataTarget::Unit` (replace the temporary arm of T003).
    From T021: the test `json_save_writes_null_for_a_missing_number_after_an_edit` in `save.rs` now only parses the saved text with `recipe::parse`. When the save writes the version 3 source, restore its reload with `Definition::load` and the check `loaded == def`.
    Rename the private function `source` to `table_source`.
    The fields file of 017 does not change; its digest is of the saved version 3 text. Convert the unit tests of `save.rs` to version 3 text; add one: save then `parse_history` of the written text gives the same source.
    Rules: `///` docs; clippy, fmt.

- [x] T029 [Found] [M] Remove the version 2 reader and the column types (plan D1).
  - Files: `packages/loop_model_core/src/recipe.rs`, `packages/loop_model_core/src/history/resolve.rs`, `packages/loop_model_core/examples/convert_recipe/convert.rs` (private copies of the version 2 column types only)
  - Needs: T024, T026, T027, T028, T004, T011
  - Wave: 14
  - Done when: `cargo check --lib`, `cargo test --release --lib` and `cargo clippy --lib -- -D warnings` pass in `packages/loop_model_core`.
  - Context: `recipe.rs`: remove `pub fn parse`, `SUPPORTED_VERSION`, `ModelSection::stratigraphic_column`, `ColumnElement`, `ColumnEntry`, `ColumnUnconformityEntry`, `ColumnUnconformityType`, `UnitEntry`. Keep `Recipe.schema`, `Recipe.version` (they hold the source values) and `ModelSection::unconformities` (the derived own restrictions).
    Keep the helpers that `parse_history` uses (or move them to `history/mod.rs`). Convert the unit tests of `recipe.rs` that use `parse`: feature tests deserialize the feature entry text with `serde_yaml_ng::from_str::<Feature>`; remove the version 2 tests.
    `resolve.rs`: remove the temporary `stratigraphic_column` value of T009.
    Update the module doc of `recipe.rs`: "the resolved recipe; it is never read from text and never saved". Rules: clippy, fmt.

- [x] T030 [Found] [S] Make the test helpers `recipe_text` and `recipe_text_raw` write version 3 text.
  - Files: `packages/loop_model_core/tests/common/mod.rs`
  - Needs: T029, T012
  - Wave: 15
  - Done when: `cargo test --release --test observations` passes in `packages/loop_model_core` (it compiles `common`).
  - Context: `recipe_text_raw(entries)` gives `{"schema":"LoopStructural.GeologicalModelRecipe","version":3,"model":{"bounding_box":{"origin":[0,0,0],"maximum":[1000,1000,1000],"nsteps":[5,5,5]},"history":[],"features":[<entries>]}}`.
    The features are free features (no group names them). `recipe_text` does not change. Update the two doc comments ("version 3"). Change no other helper.

- [x] T031 [US2] [M] Test: the converter check R9 (story 2 scenario 8).
  - Files: `packages/loop_model_core/tests/convert_v2.rs`
  - Needs: T029, T015
  - Wave: 15
  - Done when: `cargo test --release --test convert_v2 check_` in `packages/loop_model_core` FAILS before T032, then passes after T032.
  - Context: New function of T032: `pub fn check(v2_text: &str, json: bool, v3_path: &Path) -> Result<Vec<String>, String>`: the list of differences (empty: equal).
    Tests `check_<case>`: a converted golden case with faults (`ex_basic_6_unconformities_and_faults`) gives no difference; a converted text with one `acts_on` entry removed, and one with a `truncates` list changed, give one difference each, which names the feature.
    Write the changed texts with `convert::write` into `env!("CARGO_TARGET_TMPDIR")`, then call `check`. The exit codes of the main program are checked by hand in T032.

- [x] T032 [US2] [M] Implement the converter check R9 (plan D6).
  - Files: `packages/loop_model_core/examples/convert_recipe/convert.rs`, `packages/loop_model_core/examples/convert_recipe/main.rs`, `packages/loop_model_core/tests/convert_v2.rs` (one `groups_` test of the R4 addition, orchestrator answer)
  - Needs: T031
  - Wave: 16
  - Done when: `cargo test --release --test convert_v2` passes in `packages/loop_model_core`, and `cargo run --release --example convert_recipe -- ../../tests/model_golden/cases/ex_basic_6_unconformities_and_faults/recipe.yaml <tmp>/recipe.yaml` exits 0.
  - Context: `check`: load `v3_path` with `Model::from_recipe_file(path, factory, LoadOptions { solved_fields: false, threads: 1 })`, where `factory` is a local `MethodFactory` that returns an error (no solve happens). Compare, for each feature of `model.recipe()`, with the version 2 text (read as a YAML or JSON value): the set of `faults`, the `cut_by` entries, the own restrictions (`unconformities`; a self cut of a free feature counts as the list entry) and the `faults` order. Each difference is one text that names the feature.
    `main.rs`: after `write`, call `check`; add each difference to the notes; exit 1 when there is a difference and no `--accept-differences`.
    Rules: no panic; clippy, fmt.

- [x] T033 [P] [US1] [M] Rework `tests/data_read.rs` and `tests/data_prepare.rs` for version 3.
  - Files: `packages/loop_model_core/tests/data_read.rs`, `packages/loop_model_core/tests/data_prepare.rs`
  - Needs: T030, T015
  - Wave: 16
  - Done when: `cargo test --release --test data_read --test data_prepare` passes in `packages/loop_model_core`.
  - Context: Replace each version 2 recipe text by version 3 text (free features keep `feature_name` rows), or by `common::v3::v3_recipe(path)` for a golden case. Keep the intent and the expected values of each test.
    The prepared data of a free feature and of a fault keeps the 016 rule. The prepared data of a group function now comes from observations: where a test expected the 016 rows of a group function, compare the families after `v3_recipe` (the converter writes kind `value` and `orientation`).
    Add a test: a model table row with both `unit` and `feature_name` gives `ModelError::Data`. Do not change `src/`. If a test needs a change of `src/`, stop and report.

- [x] T034 [P] [US2] [M] Rework `tests/relations.rs` and `tests/impact.rs` for version 3.
  - Files: `packages/loop_model_core/tests/relations.rs`, `packages/loop_model_core/tests/impact.rs`
  - Needs: T030, T015
  - Wave: 16
  - Done when: `cargo test --release --test relations --test impact` passes in `packages/loop_model_core`.
  - Context: The relations fixtures (`tests/data/recipe_model/*.json`, keys `events` and `relationships`) stay version 2. Compare through the conversion: load `common::v3::v3_recipe(case)` and compare the relationships as sets; a self cut of a free feature counts as `UnconformityBase`. Placeholder events of kind `Fold` and `Intrusion` are new.
    `impact.rs`: replace column and `SetUnconformity` edits by 016 edits on version 3 text (history edits come in T047). Keep the expected impacts of the other tests.
    Do not change `src/`. If a test needs a change of `src/`, stop and report.

- [x] T035 [P] [US1] [M] Rework `tests/save.rs`, `tests/recipe_read.rs` and `tests/recipe_digest.rs` for version 3.
  - Files: `packages/loop_model_core/tests/save.rs`, `packages/loop_model_core/tests/recipe_read.rs`, `packages/loop_model_core/tests/recipe_digest.rs`
  - Needs: T030, T015
  - Wave: 16
  - Done when: `cargo test --release --test save --test recipe_read --test recipe_digest` passes in `packages/loop_model_core`.
  - Context: `save.rs`: the saved file is version 3 (`parse_history` reads it); unit tables are written; a save then a load gives an equal `Definition`. Python does not read version 3 (spec, Risks): remove nothing from Python here (T043 does).
    `recipe_read.rs`: version 2 text gives `RecipeVersion { found: 2, supported: 3 }` with `convert_recipe` in its text (FR-002 edge case); the other cases read `v3_recipe` of the golden cases.
    `recipe_digest.rs`: the digest function does not change; keep its tests, and use version 3 text where it loads a model.
    Do not change `src/`. If a test needs a change of `src/`, stop and report.

- [x] T036 [P] [US1] [M] Rework `tests/instructions.rs` and `tests/golden_pli.rs` for version 3 (SC-001 part).
  - Files: `packages/loop_model_core/tests/instructions.rs`, `packages/loop_model_core/tests/golden_pli.rs`
  - Needs: T030, T015
  - Wave: 16
  - Done when: `cargo test --release --test instructions --test golden_pli` passes in `packages/loop_model_core`.
  - Context: Load each golden case with `common::v3::v3_recipe(path)`. The golden jobs of `tests/data/instructions/*.json` do not change and must still pass on the converted recipes (plan, test strategy SC-001).
    Hand cases with version 2 text: use version 3 text. A group function now gets rows from observations; an interfaces-mode group gets pair rows with the chain rule.
    Do not change a tolerance. If a golden job differs, STOP and report the case, the family and the largest difference. Do not change `src/`.

- [x] T037 [P] [US2] [M] Rework `tests/unconformity.rs` for version 3 (changed references of 018).
  - Files: `packages/loop_model_core/tests/unconformity.rs`
  - Needs: T030, T015
  - Wave: 16
  - Done when: `cargo test --release --test unconformity` passes in `packages/loop_model_core`.
  - Context: Load golden cases with `common::v3::v3_recipe`. Changed references (plan, "Changed references"): `an_erosional_unconformity` ids: -1 below 0 expects the basement id, `upper_0` is dropped (under the erosion); `ex_advanced_1_map_processor`: `Pyradie_Formation` is the basement, -1 below 0 expects id 0, above 3200.5 expects `Turee_Creek_Group`.
    Remove the disagreement tests (018 SC-004) and the tests of list edits and `SetUnconformity` (T047 adds history-edit versions). The NaN comparison of the extents on the converted cases stays (FR-027).
    Record each changed expected value in a comment with "spec 020". Do not change `src/`. If a test needs a change of `src/`, stop and report.

- [x] T038 [P] [US1] [M] Rework `tests/update_foliation.rs` and `tests/solved_fields.rs` for version 3.
  - Files: `packages/loop_model_core/tests/update_foliation.rs`, `packages/loop_model_core/tests/solved_fields.rs`
  - Needs: T030, T015
  - Wave: 16
  - Done when: `cargo test --release --test update_foliation --test solved_fields` passes in `packages/loop_model_core`.
  - Context: Load golden cases with `common::v3::v3_recipe`. Changed references: `an_flat_layers` (017 SC-002): points with reference -1 below `unit_0` expect the basement id; hand cases near lines 188 to 274 that expect -1: the top unit is open above, the basement is below, and a group with no function field gives `Blocked`. `ex_basic_4`, `ex_basic_5` (all -1 in version 2): the basement id where no group has a value.
    `solved_fields.rs`: `Group { name, feature, ids, boundaries }` literals; `lookup_units`; save and load of a model with an interfaces-mode group gives equal boundary values and ids.
    Record each changed expected value in a comment with "spec 020". Do not change `src/`. If a test needs a change of `src/`, stop and report.

- [x] T039 [P] [US1] [M] Rework `tests/model_eval.rs` and `tests/model_build.rs` for the new `Group`.
  - Files: `packages/loop_model_core/tests/model_eval.rs`, `packages/loop_model_core/tests/model_build.rs`, `packages/loop_model_core/tests/fold_build.rs` and `packages/loop_model_core/tests/test_interpolator.rs` (the `ModelSnapshot` literals only, orchestrator answer at Checkpoint S4)
  - Needs: T030, T015
  - Wave: 16
  - Done when: `cargo test --release --test model_eval --test model_build` passes in `packages/loop_model_core`.
  - Context: `Group { name: String, feature: Option<usize>, ids: Vec<i64>, boundaries: Vec<f64> }` (len ids + 1) replaces `Group { feature, units: Vec<Unit> }`; `Unit { min, max, id }` is removed; `ModelSnapshot` has `basement: Option<i64>`; `lookup_units` replaces `model_ids`.
    For a test that used `Unit { min, max, id }` intervals: `boundaries` are the `min` of each unit and the `max` of the top unit. The new rules: a contact value gives the unit above; the top unit is open above; below the base gives the basement (or the lowest unit, or -1, plan D7). Change an expected value only where these rules differ, with a comment "spec 020".
    Do not change `src/`. If a test needs a change of `src/`, stop and report.

- [x] T040 [P] [US1] [M] Rework `tests/engine_update.rs`, `tests/engine_callback.rs` and `tests/engine_isolation.rs` for version 3.
  - Files: `packages/loop_model_core/tests/engine_update.rs`, `packages/loop_model_core/tests/engine_callback.rs`, `packages/loop_model_core/tests/engine_isolation.rs`
  - Needs: T030, T015
  - Wave: 16
  - Done when: `cargo test --release --test engine_update --test engine_callback --test engine_isolation` passes in `packages/loop_model_core`.
  - Context: Use version 3 text (`common::recipe_text`, which is version 3 after T030) or `common::v3::v3_recipe` for golden cases. `UpdateReport::disagreements` does not exist; `UpdateReport::groups` holds the group reports.
    Keep the intent and the expected values of each test. Do not change `src/`. If a test needs a change of `src/`, stop and report.

- [x] T041 [P] [US3] [M] Rework `tests/edit.rs` for version 3.
  - Files: `packages/loop_model_core/tests/edit.rs`
  - Needs: T030, T015
  - Wave: 16
  - Done when: `cargo test --release --test edit` passes in `packages/loop_model_core`.
  - Context: Remove the tests of `Edit::Column`, `ColumnEdit` and `Edit::SetUnconformity`. Keep the 016 edit tests on version 3 text.
    Add tests of the new refusals (plan D12): `AddFeature` of a fault gives `Edit`; `RemoveFeature` of a group function gives `InUse`; `AddRelationship(UnconformityBase ..)` and `AddRelationship(FaultActs ..)` on a group function give `Edit`; `Setting` of a group function changes the group block settings; `Data` with `DataTarget::Unit` changes a unit table. A refused edit leaves the model unchanged.
    Do not change `src/`. If a test needs a change of `src/`, stop and report.

- [x] T042 [Finish] [M] Say "version 3" in the doc text of the examples.
  - Files: `packages/loop_model_core/examples/build_recipe.rs`, `packages/loop_model_core/examples/evaluate_recipe.rs`, `packages/loop_model_core/examples/resave_recipe.rs`
  - Needs: T029
  - Wave: 15
  - Done when: `cargo check --examples` passes in `packages/loop_model_core`.
  - Context: In the `//!` header of each file, say that the RECIPE argument is a version 3 recipe, and that `convert_recipe` converts a version 2 recipe: `cargo run -p loop-model-core --example convert_recipe -- IN OUT`. Change only comments.

- [x] T043 [Finish] [S] Remove the Python tests that load a model that Rust saved (cascade C3).
  - Files: `tests/native/test_recipe_model_fixtures.py`, `tests/native/test_instruction_fixtures.py`
  - Needs: T028
  - Wave: 11
  - Done when: `ruff check tests/native` gives no new error and `pytest tests/native/test_recipe_model_fixtures.py tests/native/test_instruction_fixtures.py` passes or skips as on the base.
  - Context: Remove `test_python_loads_the_saved_recipe` and the fixture that only it uses from `test_recipe_model_fixtures.py`. Remove `test_python_loads_the_built_model` and `test_python_loads_an_unconformity_model` from `test_instruction_fixtures.py`, and each helper or import that only they use.
    Reason (spec 020, Risks): Rust saves version 3 only; Python 1.x cannot read it. Change no other test. Rules: `black`, ruff.

- [x] T044 [Finish] [M] Convert the example recipe in the CI step "Example with no Python".
  - Files: `.github/workflows/native.yml`
  - Needs: T032
  - Wave: 17
  - Done when: from the repository root, `cargo run -p loop-model-core --release --example convert_recipe -- tests/native/data/example.recipe.yaml <tmp>/example.recipe.yaml` exits 0, and `cargo run -p loop-model-core --release --example evaluate_recipe -- <tmp>/example.recipe.yaml` exits 0.
  - Context: In the step "Example with no Python" (about line 84), first run `convert_recipe` into `"$RUNNER_TEMP/example.recipe.yaml"` with the same `env -i` line, then run `evaluate_recipe` on the result. The converter copies `example.recipe.fields.npz` with the new digest.
    Not verified (plan): that the converted example with its carried fields passes `evaluate_recipe`. If it fails, STOP and report the output. Do not change a tolerance.

- [x] T045 [P] [US2] [M] Test: the relations of the history through the public API (SC-004; story 2 scenarios 1 to 7).
  - Files: `packages/loop_model_core/tests/history_relations.rs`
  - Needs: T029
  - Wave: 15
  - Done when: `cargo test --release --test history_relations` passes in `packages/loop_model_core`. If a test fails, STOP and report the difference; do not change `src/`.
  - Context: Use the test model of T010 (G0, erode E1, G1, faults F1 and F2, onlap O1, G2, fault F3) as version 3 JSON text, loaded with `Model::from_recipe_str`. Compare `model.definition().relationships()` (sets of `FaultActs` and `Cut`, and `UnconformityBase`) and the derived `faults` order of each group function in `model.recipe()` with a hand-written expected list (SC-004).
    Scenarios 4 and 5: `acts_on` and `truncates` win. Scenario 3: no relation between F1 and F2. Scenario 6: a fault between two units of one group gives the load error with the two fixes.
    Scenario 7: a fold and an intrusion placeholder are in `model.definition().events()` with `EventKind::Fold` and `EventKind::Intrusion`, and in `UpdateReport::not_built_events`; `evaluate_ids` does not fail because of them.

- [x] T046 [US1] [M] Test: no point of the grid has the unit id -1 (SC-003).
  - Files: `packages/loop_model_core/tests/unit_lookup.rs`
  - Needs: T029, T015, T023
  - Wave: 15
  - Done when: `cargo test --release --test unit_lookup sc003_` passes in `packages/loop_model_core`. If a point has -1, STOP and report the point and the group values.
  - Context: Add `mod common;`. For `an_flat_layers` and `an_erosional_unconformity` (`../../tests/model_golden/cases/<case>/recipe.yaml` through `common::v3::v3_recipe`): build the model with the FDI factory of `tests/update_foliation.rs`, then `evaluate_ids` on a regular 20 x 20 x 20 grid of cell centres in the box: 0 points with -1.

**Checkpoint S4**: `cargo test --release`, `cargo test --release --features parallel` and `cargo clippy --all-targets -- -D warnings` pass in `packages/loop_model_core`.

## Phase 6: Stage S5, history edits and impact

- [x] T047 [US3] [M] Test: the history edits and their impact (FR-006, FR-019, FR-032; story 3; SC-005).
  - Files: `packages/loop_model_core/tests/history_edit.rs`, `packages/loop_model_core/tests/unconformity.rs`
  - Needs: T037, T030
  - Wave: 17
  - Done when: `cargo test --release --test history_edit` and `cargo test --release --test unconformity history_` in `packages/loop_model_core` FAIL (they do not compile) before T048, then pass after T049.
  - Context: `Edit::History(HistoryEdit)` with `HistoryEdit::{Insert { index, event, feature: Option<Box<Feature>>, data: Option<RawTable> }, Remove { name }, Move { name, index }, Replace { name, event }, RenameUnit { name, new_name }}` (plan D12). Model: 2 groups, 1 fault, built with a counting factory.
    Tests `scenario_<n>` (SC-005, one each): 1 colour: 0 solves; 2 thickness in values mode: only that group function is stale; 3 fault moved earlier: the impact report names its new and old users; 4 unconformity inserted in a group: one more group function, named in the impact; 5 rename: the `unit` cells of the model table, the unit table key and the `exclude` names change, 0 solves.
    Tests `edit_valid_<variant>` and `edit_invalid_<variant>` for each variant: unknown name, index out of range, `Replace` of another kind or of a unit `id` (`Edit`), a remove that leaves two unconformities together. A refused edit leaves the model unchanged. Stable ids: a unit inserted below another keeps all other ids (scenario 15). Undo after a failed update restores the boundaries.
    Timing (wave 16 review): one `#[ignore]` test `sc004_history_colour_edit_is_fast` replaces the removed 017 SC-004 test `us2_unit_edit_is_fast`: a colour edit of a unit, then `update()` takes under 10 ms (print the time; assert only when `LOOP_TIMING_ASSERT` is set, as in the SC-006 tests).
    `unconformity.rs`: tests `history_<case>` replace the removed list edits: `Replace` of an unconformity type (erode to onlap) and `Move` of an unconformity change the extents and solve nothing new where only extents change.

- [x] T048 [US3] [M] Apply the history edits (plan D12).
  - Files: `packages/loop_model_core/src/history_edit.rs`, `packages/loop_model_core/src/edit.rs`, `packages/loop_model_core/src/lib.rs`
  - Needs: T047
  - Wave: 18
  - Done when: `cargo test --release --test history_edit edit_` passes in `packages/loop_model_core`.
  - Context: `history_edit.rs` (new): `pub enum HistoryEdit` of plan D12 with its doc comments, and `pub(crate) fn apply_history(def: &mut Definition, edit: &HistoryEdit) -> Result<BTreeSet<String>, ModelError>` (returns `changed_units`).
    Before each edit, write the default group names into blocks on the oldest unit of each group with no block (OP11). A remove of an unconformity that joins two groups with blocks keeps the block of the older group.
    `Insert` of a fault event needs `feature: Some(FaultEntry)` and adds it to `features`. `Remove` of a fault also removes its declared fault. `Move`: `index` is in the list after the removal. `Replace`: same kind and name; a change of a unit `id` gives `Edit` (FR-006). `RenameUnit`: also the `unit` cells of the model table, the `DataTarget::Unit` key and the names in each `exclude` (FR-032).
    Then resolve again; on an error the definition does not change. `edit.rs`: `Edit::History(HistoryEdit)` and the dispatch. `lib.rs`: `#[cfg(feature = "recipe")] mod history_edit;` and `pub use history_edit::HistoryEdit;`. Rules: `///` docs; clippy, fmt.

- [x] T049 [US3] [M] Report the impact of an edit by a comparison of the resolved definitions (plan D12, `history_effects`).
  - Files: `packages/loop_model_core/src/impact.rs`, `packages/loop_model_core/src/api.rs`, `packages/loop_model_core/src/edit.rs` (the `edit_history` dispatch of T048 only, orchestrator answer)
  - Needs: T048
  - Wave: 19
  - Done when: `cargo test --release --test history_edit --test unconformity --test impact --test edit` passes in `packages/loop_model_core`.
  - Context: `pub(crate) fn history_effects(old: &Definition, new: &Definition, changed_units: &BTreeSet<String>) -> Vec<(String, Effect)>`. For each feature of `new.recipe()`: new feature or new group function: `NewSolve`; settings or derived `faults` (set or order): `NewSolve`; group function with a change of unit ids, used thicknesses, mode, base value, `exclude`, its unit tables, or a unit in `changed_units`: `NewSolve`; `cut_by` or own restriction only: `ExtentOnly`; unit colour, unit name, basement only: no effect.
    `changed_units` of a model table edit: the old and new `unit` cells of the changed rows. Then `impact::propagate` as in 016.
    `api.rs` `Model::edit`: for `Edit::History` and for `Edit::Data` on a model or unit table, use `history_effects`. A thickness edit of an interfaces-mode group gives `NewSolve` (accepted).
    Rules: `///` docs; clippy, fmt.

**Checkpoint S5**: `cargo test --release --test history_edit` passes.

## Phase 7: Stage S6, success criteria and documents

- [x] T050 [US1] [M] Test: SC-001 and SC-002 on the converted golden cases.
  - Files: `packages/loop_model_core/tests/convert_v2.rs`, `packages/loop_model_core/tests/common/v3.rs` (`pub mod convert` only, wave 17 orchestrator answer)
  - Needs: T032, T015
  - Wave: 17
  - Done when: `cargo test --release --test convert_v2 -- sc001_ sc002_` passes in `packages/loop_model_core`. If a case fails, STOP and report the case, the feature, the family and the largest difference. Do not change a tolerance.
  - Context: Also (wave 16 review) one test `groups_highest_group_onlap_entry_gives_an_onlap_above_its_units`: a version 2 recipe whose highest column group has an `Onlap` list entry converts to an onlap unconformity event directly after the units of that group (the R4 addition in plan "Answers"). This test passes with no new code. Cases: `an_flat_layers`, `an_erosional_unconformity`, `ex_basic_4_multiple_groups`, `ex_basic_5_using_stratigraphic_column`, `ex_basic_6_unconformities_and_faults`, `ex_advanced_1_map_with_faults`, `ex_basic_7_fault_parameters_a` to `_d`.
    `sc001_`: convert with `common::v3::v3_recipe`, load, and for each foliation compare the families (value, gradient, normal, tangent, interface, inequality, pairs) of `model.definition().prepared_data(name)` with `prepared[name]` (`rows`, `columns`) of `tests/data/recipe_model/<case>.json`, in row order, each number and weight within `1e-12 * max(1, |x|)`, NaN equals NaN.
    `_b`, `_c`, `_d` have no fixture; their `data.csv` is byte-equal to that of `_a`: use the `_a` fixture. If a foliation of these cases is not in it, STOP and report.
    `sc002_`: for the faulted cases, `check` (T032) gives no difference; also the derived `FaultActs` and `Cut` relations and own restrictions equal the fixture `relationships` as sets (a self cut of a free feature counts as `UnconformityBase`), and the derived `faults` order equals the version 2 `faults` list (story 2 scenario 8).
    Not verified (plan): that the fixtures hold the prepared data of each foliation of these cases.

- [x] T051 [US1] [M] Test: the timed tests of SC-006 (`#[ignore]`).
  - Files: `packages/loop_model_core/tests/observations.rs`, `packages/loop_model_core/tests/unit_lookup.rs`
  - Needs: T046, T025
  - Wave: 16
  - Done when: `cargo test --release --test observations --test unit_lookup -- --include-ignored sc006_` passes in `packages/loop_model_core` and prints the times.
  - Context: `observations.rs` `sc006_constraints_of_a_million_observations`: a version 3 model with 1 000 000 observation rows (inline or a CSV in a temporary folder); time `Model::constraints(group)`; print the time; assert `< 1 s` only when the environment variable `LOOP_TIMING_ASSERT` is set (reference computer: Apple M2 Pro, release build).
    `unit_lookup.rs` `sc006_lookup_overhead`: a built 2-group model; on 1 000 000 points time the sum of the group function evaluations and `evaluate_ids`; print the ratio; assert `< 1.10` only with `LOOP_TIMING_ASSERT`.
    Both tests are `#[ignore]`. The memory edge case: the million rows convert with no error.

- [x] T052 [Finish] [S] Run the SC-006 tests in CI (print only).
  - Files: `.github/workflows/native.yml`
  - Needs: T044, T051
  - Wave: 18
  - Done when: the step is in the job of the Rust tests and `cargo test -p loop-model-core --release --test observations --test unit_lookup -- --include-ignored sc006_` passes locally.
  - Context: Add a step "Timing of spec 020 (print only)" after "Large data test": `run: cargo test --manifest-path "$MANIFEST" -p loop-model-core --release --test observations --test unit_lookup -- --include-ignored --nocapture sc006_`. Do not set `LOOP_TIMING_ASSERT`. Change no other step.

- [x] T053 [Finish] [S] Describe the version 3 recipe and the converter in the crate README.
  - Files: `packages/loop_model_core/README.md`
  - Needs: T049, T032
  - Wave: 20
  - Done when: `git diff packages/loop_model_core/README.md` shows the new section and no other change of meaning.
  - Context: Add a section "Recipe version 3": `model.history` (oldest first; kinds `basement`, `unit`, `unconformity` with `type: erode | onlap`, `fault`, `fold`, `intrusion`), the declared `features`, the group block (`name`, `feature`, `settings`, `mode`, `base_value`, `exclude`), the observation columns (`unit`, `kind`: `top`, `base`, `inside`, `orientation`, `thickness`, `value`), values mode and interfaces mode, and the basement.
    Converter: `cargo run -p loop-model-core --example convert_recipe -- IN OUT [--accept-differences]`; exit 0, 1 (difference), 2 (error). The model reads and saves version 3 only. Replace each text that says that the model reads version 2. Simplified Technical English.

- [x] T054 [Finish] [S] Record the decisions, the recipe version 3 and the stage status in `ROADMAP.md`.
  - Files: `ROADMAP.md`
  - Needs: T049, T050
  - Wave: 20
  - Done when: `git diff ROADMAP.md` shows only the changes about spec 020.
  - Context: Two decisions of the spec: relations between faults stay explicit in the recipe; relations between faults and units, and between unconformities and faults, come from the position in the history, and an explicit list wins. Recipe version 3 replaces the stratigraphic column; the model reads and saves version 3 only; `convert_recipe` converts version 2; Python 1.x cannot read version 3.
    Stage status: `specs/020-geological-history`, built on the branch of this build. Not in this spec: the warning for two faults of one level (spec 019), folds and intrusions are placeholders. Spec 019 builds after this spec. Simplified Technical English. Change no other step.

- [x] T055 [Finish] [M] Run the final checks and write `verification.md`.
  - Files: `specs/020-geological-history/verification.md`
  - Needs: T001, T002, T003, T004, T005, T006, T007, T008, T009, T010, T011, T012, T013, T014, T015, T016, T017, T018, T019, T020, T021, T022, T023, T024, T025, T026, T027, T028, T029, T030, T031, T032, T033, T034, T035, T036, T037, T038, T039, T040, T041, T042, T043, T044, T045, T046, T047, T048, T049, T050, T051, T052, T053, T054
  - Wave: 21
  - Done when: `verification.md` lists each command with its result, each FR and SC with its test, the changed references, and there is no new failure against `baseline.md`.
  - Context: From the repository root: `cargo fmt --all --check`; `cargo clippy --workspace --all-targets -- -D warnings` (also `--features parallel`); `cargo test --workspace --release` (also `--features parallel`); `python3 packages/loop_common_core/tools/check_layers.py`; the converter on `tests/native/data/example.recipe.yaml` then `evaluate_recipe` on the result; the SC-006 tests with `--include-ignored` (record the times and the computer); `ruff check LoopStructural packages`; `black --check` on the changed Python files; `pytest`.
    Use the requirement table of `plan.md` ("Requirement coverage"). Record the table "Changed references" of the plan with the tests that now hold them, and the gaps (OP10, placeholders not built).
    Pass rule: no new failed test and no new ruff error. Say what was not run. Change no code.

## Wave table

| Wave | Tasks | Tier [S] | Tier [M] |
|---|---|---|---|
| 1 | T001 | 0 | 1 |
| 2 | T002, T003, T004, T019 | 2 | 2 |
| 3 | T005, T020 | 0 | 2 |
| 4 | T006, T008, T012, T016 | 0 | 4 |
| 5 | T007 | 0 | 1 |
| 6 | T009, T013 | 0 | 2 |
| 7 | T010, T014, T017 | 0 | 3 |
| 8 | T011, T015, T018 | 0 | 3 |
| 9 | T021 | 0 | 1 |
| 10 | T022, T023, T025, T028 | 1 | 3 |
| 11 | T024, T043 | 1 | 1 |
| 12 | T026 | 0 | 1 |
| 13 | T027 | 0 | 1 |
| 14 | T029 | 0 | 1 |
| 15 | T030, T031, T042, T045, T046 | 1 | 4 |
| 16 | T032, T033, T034, T035, T036, T037, T038, T039, T040, T041, T051 | 0 | 11 |
| 17 | T044, T047, T050 | 0 | 3 |
| 18 | T048, T052 | 1 | 1 |
| 19 | T049 | 0 | 1 |
| 20 | T053, T054 | 2 | 0 |
| 21 | T055 | 0 | 1 |

## Critical path

T001 -> T002 -> T005 -> T006 -> T007 -> T009 -> T010 -> T011 -> T021 -> T023 -> T024 -> T026 -> T027 -> T029 -> T030 -> T037 -> T047 -> T048 -> T049 -> T053 -> T055

## Dependencies

- T001 first.
- S1: T002 -> T005 -> (T006 -> T007), (T008 -> T009 -> T010 -> T011); T003 -> T008; T004 -> T011; T007 -> T009.
- S2: T005 -> T012 -> T013 -> T014 -> T015; T007 -> T013.
- S3: T005, T003 -> T016 -> T017 -> T018; T009 -> T017; T019 -> T020.
- S4 library: (T011, T018) -> T021 -> (T022, T023, T025, T028); T023 -> T024; T025 -> T026; (T024, T022, T020) -> T026 -> T027; (T024, T026, T027, T028) -> T029.
- S4 tests: T029 -> T030 -> (T033 to T041); T029 -> T031 -> T032 -> T044; T029 -> (T042, T045, T046); T028 -> T043.
- S5: T037 -> T047 -> T048 -> T049.
- S6: T032 -> T050; T046 -> T051 -> T052; (T049, T050) -> T054; (T049, T032) -> T053; all -> T055.

## Spec end review fixes

Review range 4a3ecc47..dddac9d8 (opus). The reviewer's scratch tests are in
the scratchpad copy `zz_review_scratch.rs`; each fix adds its own test.

- [x] T056 [Fix] [M] Keep the unit ids after a resolve (FR-006, blocker 1).
  - Files: `packages/loop_model_core/src/history/resolve.rs` (`assign_ids` and its callers only), `packages/loop_model_core/src/history_edit.rs`, `packages/loop_model_core/src/load.rs`, `packages/loop_model_core/src/api.rs`, `packages/loop_model_core/tests/history_edit.rs`, `packages/loop_model_core/src/definition.rs` (recheck), `packages/loop_model_core/src/edit.rs` (`apply`: resolve with the kept basement id, recheck), `packages/loop_model_core/tests/impact.rs` (the hand-set basement id only, recheck)
  - Needs: T055
  - Wave: 22
  - Done when: `cargo test --release --test history_edit edit_stable_ids` passes in `packages/loop_model_core`.
  - Context: plan.md "Answers" 2026-12-10 spec end review. Test `edit_stable_ids_without_explicit_ids`: history [a, b, c] with no ids; Insert `m` at 1; each (name, id) of before is in after, the basement too.
- [x] T057 [Fix] [M] Count the basement rows as data of the lowest group in the effect rules (major 2).
  - Files: `packages/loop_model_core/src/edit.rs` (`edit_data`), `packages/loop_model_core/src/impact.rs` (`group_changed`), `packages/loop_model_core/tests/impact.rs`, `packages/loop_model_core/tests/convert_v2.rs` (SC-002 `faults` check only)
  - Needs: T055
  - Wave: 22
  - Done when: `cargo test --release --test impact --test convert_v2` passes in `packages/loop_model_core`.
  - Context: plan.md "Answers" 2026-12-10. Tests: a `Data` edit of a basement `top` row names the lowest group function with `NewSolve` and makes it stale; a `Replace` of the basement event with `enabled: false` or a new `data_source` names it too. Minor 7: the SC-002 `faults` check also fails when a version 2 feature with a `faults` list is missing from the version 3 recipe.
- [x] T058 [Fix] [M] Use the row rules of `group_data` in the counts of the resolve (major 3, minor 8).
  - Files: `packages/loop_model_core/src/history/resolve.rs` (`count_observations`, `derive_group`), `packages/loop_model_core/src/observations.rs`, `packages/loop_model_core/tests/observations.rs`
  - Needs: T056
  - Wave: 23
  - Done when: `cargo test --release --test observations` passes in `packages/loop_model_core`.
  - Context: plan.md "Answers" 2026-12-10 and D9 step 2. Tests: an interfaces group whose filter removes its only orientation is blocked; a filter that removes thickness rows changes the median; in interfaces mode a `top` row of the top unit of a group under an erode is excluded with its reason.

