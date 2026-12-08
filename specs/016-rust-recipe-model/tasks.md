# Tasks: Recipe model and event relationships in Rust

**Input**: `specs/016-rust-recipe-model/` (`spec.md`, `plan.md`)
**Prerequisites**: `plan.md` (required), `spec.md`, the branch `origin/feat/015-native-pli-p2-methods` (head `eb6832ab` when planned)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Orchestrator notes

- Run this file with the spec-orchestrator skill. It has the rules for the
  worktree, the sub agents, the checks and the commits.
- Waves: 16. Tiers: [S] = simple model, [M] = standard model.
- Do not start a task with "Blocked by".
- **Before "Start" step 4 of the orchestrator** (the code is NOT on the branch
  of these documents):
  1. Make sure that `plan.md` and `tasks.md` of 016 and 017 are committed on
     the branch `worktree-spec-016`. Step 3 takes only committed files. If
     they are not committed, ask the user.
  2. Do NOT use the default `git worktree add` of step 4. Use:
     `git worktree add ../LoopStructural-rs-016 -b feat/016-rust-recipe-model origin/feat/015-native-pli-p2-methods`
  3. In the new worktree:
     `git checkout worktree-spec-016 -- specs/016-rust-recipe-model specs/017-native-foliation-build`
     Then commit these files. Do not merge `worktree-spec-016` (conflicts).
  4. T001 adds the `specs/README.md` rows and the `ROADMAP.md` lines.
- Build commands: `build_commands.py` gives only the Python project commands in
  the document branch. On the build branch, `.dev-tools/project.json` has the
  commands of `packages/loop_model_core`: run them in that folder
  (`cargo check --all-targets`, `cargo test --release`, `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`). There is no cargo lock script
  (`lock: none`): run one cargo command at a time. From the repository root:
  `python3 packages/loop_common_core/tools/check_layers.py`, `pytest`,
  `ruff check LoopStructural packages`.
- Known failures: the base has pytest, golden and ruff failures
  (`specs/015-native-pli-p2-methods/verification.md`). The rule is "no new
  failure". T002 records the base.
- Open points: OP1 to OP4 are accepted (`plan.md`, "Answers").
- `plan.md` has the section "Corrections found by spec-tasks". The tasks use it.
- Hot files: `src/api.rs` is changed in a chain (T006, T012, T017).
  `src/data.rs` is a chain (T003, T010, T011). `src/edit.rs` is a chain (T006,
  T018, T019).
- Gaps: a process stop between renames is not covered (OP4). A fault
  `displacement`, `steps`, `profile` and `geometry_updates`, and the model
  `position_tolerance`, have no edit (see `plan.md`).

## Phase 1: Setup

- [x] T001 [P] [Setup] [S] Add the 016 and 017 rows to `specs/README.md` and the workflow lines to `ROADMAP.md` of the build branch.
  - Files: `specs/README.md`, `ROADMAP.md`
  - Needs: none
  - Wave: 1
  - Done when: `grep -c -e "016-rust-recipe-model" -e "017-native-foliation-build" specs/README.md` prints `2`, and `git diff ROADMAP.md` shows only added lines.
  - Context: The lines to add are those of commit `ccfea507`: run `git show ccfea507 -- ROADMAP.md` (29 added lines).
    The two README rows: run `git show worktree-spec-016:specs/README.md` and copy the rows that start with `| [016-` and `| [017-`, to the end of the table.
    Do not change other lines. Do not run `git checkout` or `git merge`.

- [x] T002 [P] [Setup] [M] Record the test results of the base before the first code change.
  - Files: `specs/016-rust-recipe-model/baseline.md`
  - Needs: none
  - Wave: 1
  - Done when: `baseline.md` has the commit hash, the cargo test counts, the ruff error count, the layer check result and the names of the failed tests of `pytest` and of `pytest -m golden_slow`.
  - Context: Run from the repository root: `cargo test --workspace --release`, `python3 packages/loop_common_core/tools/check_layers.py`, `ruff check LoopStructural packages`, `pytest`, `pytest -m golden_slow`.
    Expected from `specs/015-native-pli-p2-methods/verification.md`, section "After the merge of the new base": Rust 509 passed, 14 ignored; ruff 50 errors; pytest 4 failed; golden 32 failed.
    Some golden values change from run to run. Record the names, not only the counts.
    If the Rust tests or the layer check fail, stop and report. Change no code.

## Phase 2: Foundation (types, serde and stubs)

- [x] T003 [Found] [M] Add the data types with stubs, the error variants and the `csv` dependency (plan D2, D3).
  - Files: `packages/loop_model_core/Cargo.toml`, `packages/loop_model_core/src/data.rs`, `packages/loop_model_core/src/error.rs`, `packages/loop_model_core/src/lib.rs`, `Cargo.lock`
  - Needs: T002
  - Wave: 2
  - Done when: `cargo test --release` in `packages/loop_model_core` passes.
  - Context: `Cargo.toml`: `csv = { version = "1", optional = true }`, `"dep:csv"` in the feature `recipe`. No other new crate. `lib.rs`: `pub mod data;` behind `recipe`, re-export the types.
    `data.rs`: `pub enum CellValue { Null, Bool(bool), Int(i64), Float(f64), Text(String) }` (untagged serde, this order); `pub enum RawColumn { Number(Vec<f64>), Value(Vec<CellValue>) }`; `pub struct RawTable { pub names: Vec<String>, pub columns: Vec<RawColumn> }`; `#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)] pub enum DataTarget { Model, Feature(String) }`.
    `pub struct InlineFrame { pub columns: Vec<String>, pub data: Vec<Vec<CellValue>>, pub index: Option<Vec<CellValue>> }` (serde, `deny_unknown_fields`).
    `pub struct PreparedData { pub rows: usize, pub columns: Vec<(&'static str, Vec<f64>)> }`; stub `pub fn prepare_data(raw: &RawTable, rows: &[usize]) -> Result<PreparedData, ModelError>`.
    Stubs: `pub(crate) fn read_csv(path: &Path) -> Result<RawTable, ModelError>`, `pub(crate) fn from_inline(frame: &InlineFrame) -> Result<RawTable, ModelError>`, `pub(crate) fn to_inline(table: &RawTable) -> InlineFrame`. A stub returns `Err(ModelError::Data { .. })` or an empty value, never a panic.
    Write `PartialEq` by hand so that NaN equals NaN: `CellValue::Float`, `RawColumn::Number`. `InlineFrame` equality ignores `index`. Add a unit test of this.
    `ModelError` gets `Data { file: String, line: u64, column: String, reason: String }`, `Edit { reason: String }`, `InUse { name: String, users: Vec<String> }`, with `Display` text that names every field.
    Rules: `///` docs on public items; no `static`, `thread_local` or `OnceLock` in `src/` (layer check).

- [x] T004 [Found] [M] Make the recipe types serialisable and comparable, with `InlineFrame` for inline data (plan D2, D5).
  - Files: `packages/loop_model_core/src/recipe.rs`
  - Needs: T003
  - Wave: 3
  - Done when: `cargo test --release` in `packages/loop_model_core` passes, with a new unit test in `recipe.rs` that parses each file of `tests/native/data/recipes/`, serialises it with `serde_yaml_ng`, parses it again and finds the two `Recipe` values equal.
  - Context: `Recipe` and all its entry types and enums also derive `Serialize` and `PartialEq`. Each `Option` field gets `#[serde(skip_serializing_if = "Option::is_none")]`.
    `Side` has a hand-written `Deserialize` (1 or -1): write the matching `Serialize`.
    Keep the serde tags and renames, so that the output has the same keys as the input (`kind`, `type`, `FDI_CN`, `P1_CN`, `BaseFault`, `displacement`).
    Change `InlineDataSource.dataframe` from `serde_json::Value` to `crate::data::InlineFrame`. `.nan` and `.inf` of YAML must stay NaN and infinity.
    The change of `Recipe::build_order` is NOT part of this task (T014).
    Rules: `///` docs; `cargo clippy --all-targets -- -D warnings`; `cargo fmt --check`.

- [x] T005 [P] [Found] [M] Check early that Python loads a recipe that Rust serialised (plan "Gaps and limits", not verified).
  - Files: `packages/loop_model_core/examples/resave_recipe.rs`, `packages/loop_model_core/Cargo.toml`
  - Needs: T004
  - Wave: 4
  - Done when: `GeologicalModel.load_recipe` loads the output of the example for every folder of `tests/model_golden/cases/` and every file of `tests/native/data/recipes/`. The report lists the count. If one fails, STOP and report the file and the Python error; do not work around it.
  - Context: Usage: `resave_recipe INPUT OUTPUT`. For now: read the text, `loop_model_core::recipe::parse`, write `serde_yaml_ng::to_string(&recipe)` to OUTPUT. Exit code 2 on an error. T023 later changes it to `Engine::save`.
    `Cargo.toml`: `[[example]] name = "resave_recipe"`, `required-features = ["recipe"]`. Add `serde_yaml_ng` to `[dev-dependencies]` only if the example needs it.
    Write the outputs in a temporary folder. Copy `data.csv` of the case next to the output.
    Python: `from LoopStructural import GeologicalModel; GeologicalModel.load_recipe(path, solved_fields=False)`.
    This is a check script run by hand: keep no Python file in the repository.

- [x] T006 [P] [Found] [M] Add the public types and failing stubs of definition, relations, edit, impact and save (plan D4 to D8).
  - Files: `packages/loop_model_core/src/definition.rs`, `packages/loop_model_core/src/relations.rs`, `packages/loop_model_core/src/edit.rs`, `packages/loop_model_core/src/impact.rs`, `packages/loop_model_core/src/save.rs`, `packages/loop_model_core/src/api.rs`, `packages/loop_model_core/src/lib.rs`
  - Needs: T004
  - Wave: 4
  - Done when: `cargo test --release` in `packages/loop_model_core` passes (no behaviour change).
  - Context: Copy the types exactly from `specs/016-rust-recipe-model/plan.md` D4, D5, D6, D7 (read these sections). All new types derive `Debug, Clone, PartialEq`.
    `pub struct Definition { recipe: Recipe, tables: BTreeMap<DataTarget, Arc<RawTable>>, folder: Option<PathBuf> }` with `recipe`, `raw_data`, `prepared_data`, `events`, `relationships`, `build_order`. `PartialEq` compares `recipe` and `tables` only.
    `Engine`: replace the field `recipe` with `definition: Definition` (empty tables for now); `recipe()` returns `definition.recipe()`. Add `definition()`, `edit(&mut self, Edit) -> Result<Impact, ModelError>`, `save(&self, &Path) -> Result<(), ModelError>`.
    Internal signatures: `edit.rs`: `pub(crate) fn apply(def: &mut Definition, edit: Edit) -> Result<Vec<(String, Effect)>, ModelError>` (the direct effects). `impact.rs`: `pub(crate) fn propagate(def: &Definition, direct: Vec<(String, Effect)>) -> Result<Impact, ModelError>`. `save.rs`: `pub(crate) fn save(def: &Definition, path: &Path) -> Result<(), ModelError>`.
    Stubs: lists are empty, other bodies return `Err(ModelError::Edit { reason: "not implemented".into() })`.
    All modules are behind the feature `recipe`; re-export the public types in `lib.rs`. Rules: `///` docs; clippy and fmt clean.

- [x] T007 [P] [Found] [M] Write the reference fixtures from Python, with the test that they are current (SC-001, SC-005).
  - Files: `tests/native/make_recipe_model_fixtures.py`, `tests/native/test_recipe_model_fixtures.py`, `packages/loop_model_core/tests/data/recipe_model/`
  - Needs: T002
  - Wave: 2
  - Done when: `pytest tests/native/test_recipe_model_fixtures.py` passes and there is one JSON file for each folder of `tests/model_golden/cases/`. If a case cannot be loaded or written back by Python, STOP and report it; do not skip it.
  - Context: For each case: `model_from_recipe` (base path = case folder), then `model_to_recipe`. No build.
    File `<case>.json`: `{"events": [{"name","kind","value","contact","frame_block"}], "relationships": [{"type", ...}], "prepared": {feature: {"rows": n, "columns": {name: [..]}}}}`.
    `kind`: `Foliation Fault DomainFault FoldFrame FoldedFoliation FoldedFoldFrame Unconformity`. Relationship `type` and keys: `FaultActs{target,fault}`, `Abut{target,entry:{fault,side}}`, `Splay{target,host}`, `Folds{target,frame}`, `Cut{target,entry:{feature,keep,value}}`, `Region{target,entry}`, `UnconformityBase{feature,value,kind}`.
    Events: one for each feature; one `Unconformity` (name = base feature) for each distinct (feature, value) of `unconformities` and `cut_by`; `contact` is the type of the matching list entry, else null.
    `Folds` comes from `fold.fold_frame` or `fold_frame`. A `frame` block sets `frame_block`. A region of kind `everywhere` has no source.
    `prepared`: `GeologicalModel.prepare_data(rows, include_feature_name=False)` of the rows of each feature (own `data_source`, else model rows with its `feature_name`/`type`). Numeric columns only, no `feature_name`, `strike`, `dip`. NaN is null; infinity is the string `"inf"` or `"-inf"`.
    The test makes the files again in a temporary folder and compares (floats: 1e-12 relative). Rules: numpy docstrings, type hints, py39, `black`.

## Phase 3: User story 1, load and ask about relationships (P1)

- [x] T008 [P] [US1] [M] Test: read CSV and inline data (FR-004, edge cases of the spec).
  - Files: `packages/loop_model_core/tests/data_read.rs`
  - Needs: T006
  - Wave: 5
  - Done when: `cargo test --release --test data_read` in `packages/loop_model_core` FAILS with the stubs, then passes after T012.
  - Context: Use `mod common;` (`TestFactory`) and `Engine::from_recipe_file` / `from_recipe_str`; read with `engine.definition().raw_data(&DataTarget::Model)`. First line `#![cfg(feature = "recipe")]`. Write recipes and CSV files in a temporary folder.
    Cases: reference path relative to the recipe folder, loaded with another working folder; inline data with `.nan` and `.inf`; unknown column kept with the same text; missing tokens `""`, `NA`, `NaN`, `null`, `#N/A` give NaN in a known column.
    Errors `ModelError::Data { file, line, column, .. }` (header is line 1): absent file, bad number in a known column, row with a wrong cell count; model table with neither `feature_name` nor `type`.
    A table with `type` and no `feature_name` loads. `from_recipe_str` with `base = None` and a relative path is an error. A recipe with features and no data source at all loads. Unknown recipe key fails and names it. A recipe with no features loads.
    Two sources that name one file give the same table.
    One test `#[ignore]` named `million_rows_bad_last_row`: 1 000 000 rows, bad last row, the error names that line.
    Known numeric columns: `X Y Z nx ny nz tx ty tz gx gy gz w val coord interface polarity l u pair_id strike dip`.

- [x] T009 [P] [US1] [M] Test: prepared data equals Python (FR-011, SC-005).
  - Files: `packages/loop_model_core/tests/data_prepare.rs`
  - Needs: T006, T007
  - Wave: 5
  - Done when: `cargo test --release --test data_prepare` in `packages/loop_model_core` FAILS with the stubs, then passes after T012.
  - Context: API: `loop_model_core::data::prepare_data(&RawTable, &[usize]) -> Result<PreparedData, ModelError>` and `engine.definition().prepared_data(name)`.
    Unit cases: columns in the order `X Y Z nx ny nz tx ty tz gx gy gz w val coord interface polarity l u pair_id`; absent column is NaN, except `w` 1.0, `coord` 0, `polarity` 1.0; polarity 0 becomes -1.0; NaN `w` becomes 1.0; with `strike` and `dip` both not NaN, `(gx,gy,gz)` = normalised `(sin d cos s, -sin d sin s, cos d)` (degrees) times polarity; `strike`/`dip` are not in the result; the raw table does not change.
    Fixture test: for each `tests/data/recipe_model/<case>.json`, load `../../tests/model_golden/cases/<case>/recipe.yaml`; same row count; each number within `1e-12 * max(1, |x|)`; null equals NaN; `"inf"`/`"-inf"` are infinity.
    `mod common;` gives `TestFactory`. First line `#![cfg(feature = "recipe")]`.

- [x] T010 [US1] [M] Read CSV and inline data (plan D2).
  - Files: `packages/loop_model_core/src/data.rs`
  - Needs: T008
  - Wave: 6
  - Done when: unit tests in `data.rs` for `read_csv`, `from_inline` and `to_inline` pass: `cargo test --release --lib data::` in `packages/loop_model_core`.
  - Context: `csv::Reader`, streaming (1 000 000 rows with no second copy). Numeric columns: `X Y Z nx ny nz tx ty tz gx gy gz w val coord interface polarity l u pair_id strike dip` are `RawColumn::Number`; a missing cell is NaN. Each other column (also `feature_name`, `type`) is `Value`; a CSV cell of such a column is `Text`, unchanged.
    Missing tokens (as `pandas.read_csv`): empty, `#N/A`, `#N/A N/A`, `#NA`, `-1.#IND`, `-1.#QNAN`, `-NaN`, `-nan`, `1.#IND`, `1.#QNAN`, `<NA>`, `N/A`, `NA`, `NULL`, `NaN`, `None`, `n/a`, `nan`, `null`. Numbers: `str::parse::<f64>`.
    Errors: `ModelError::Data { file, line, column, reason }`; `line` is the line in the file, header = 1. Absent file, bad cell, wrong cell count.
    `from_inline` does the same typing; `to_inline` writes index `0..n-1`.
    Rules: `///` docs; clippy and fmt clean; no `static`.

- [x] T011 [US1] [M] Port `prepare_data` (plan D3, FR-011).
  - Files: `packages/loop_model_core/src/data.rs`
  - Needs: T009, T010
  - Wave: 7
  - Done when: the unit cases of `cargo test --release --test data_prepare` in `packages/loop_model_core` pass (the fixture test passes after T012).
  - Context: Port `GeologicalModel.prepare_data` (`LoopStructural/modelling/core/geological_model.py:325-362`, `include_feature_name=False`).
    Output columns, in order: `X Y Z nx ny nz tx ty tz gx gy gz w val coord interface polarity l u pair_id`. `type` and `feature_name` are not in the result.
    Absent column: NaN, except `w` = 1.0, `coord` = 0, `polarity` = 1.0. Then polarity 0 becomes -1.0 and NaN `w` becomes 1.0.
    If the raw table has `strike` and `dip`: for each row where both are not NaN, `(gx,gy,gz)` = normalised `(sin d cos s, -sin d sin s, cos d)` (degrees; `common/math/_maths.py:33-40`) times `polarity`. `strike` and `dip` are dropped.
    Do not change the raw table. Rules: `///` docs; clippy and fmt clean.

- [x] T012 [US1] [M] Load the data into `Definition` and `Engine` (plan D2, D5).
  - Files: `packages/loop_model_core/src/definition.rs`, `packages/loop_model_core/src/api.rs`, `packages/loop_model_core/tests/golden_pli.rs`
  - Needs: T011
  - Wave: 8
  - Done when: `cargo test --release` in `packages/loop_model_core` shows no failure except the tests of `relations.rs`, `edit.rs`, `impact.rs` and `save.rs`; `data_read` (also with `-- --include-ignored`) and `data_prepare` pass.
  - Context: `from_recipe_file` and `from_recipe_str` read all data (`base` is the recipe folder). Inline tables from `data::from_inline`; references from `data::read_csv`; two references to one resolved file share one `Arc<RawTable>`. A relative path with no folder is an error.
    A feature with its own `data_source` uses all its rows. Without one, it uses the model rows where `feature_name` (or `type` if there is no `feature_name`) equals its name. A model table with neither is `ModelError::Data`. No model data source: no table, no error (engine tests use such recipes). `DomainFault` has no `data_source`.
    `prepared_data(feature)` = `data::prepare_data` of those rows; unknown name is `UnknownFeature`.
    `recipe()`, `mark_changed`, `update`, `JobSource`, `stale`, fields load: no change.
    `golden_pli.rs` writes a PLI copy of the recipe into `CARGO_TARGET_TMPDIR`: copy `data.csv` of the case next to it.
    Check that `loop_model_core_py` still passes `cargo check --all-targets`. If another test recipe has an absent data file, stop and report it.

- [x] T013 [P] [US1] [M] Test: events, relationships and build order (FR-001 to FR-003, SC-001).
  - Files: `packages/loop_model_core/tests/relations.rs`
  - Needs: T006, T007
  - Wave: 5
  - Done when: `cargo test --release --test relations` in `packages/loop_model_core` FAILS with the stubs, then passes after T014.
  - Context: API: `engine.definition().events()`, `.relationships()`, `.build_order()`; types in `src/relations.rs`.
    One test for each `Relationship` variant: `FaultActs`, `Abut`, `Splay`, `Folds`, `Cut`, `Region`, `UnconformityBase`. A `frame` block sets `Event.frame_block`. Two events with no link have no relationship. The stratigraphic column makes none. A region of kind `everywhere` has no source event.
    One unconformity event for each distinct (feature, value); a cut with no match has `contact: None`.
    Load errors: unknown name, wrong kind, cycle (also a cycle through a cut or region); the message names it.
    OP1 order: a cut or region with source `S` on a fault, fold frame or splay host `D` puts `S` before each user of `D`, also when `S` is later in the file.
    SC-001: for each `tests/data/recipe_model/<case>.json` compare events and relationships as sets with 0 differences, and check that the build order puts each `FaultActs`, `Abut`, `Splay`, `Folds` source before its target.
    Use `mod common;` (`recipe_text_raw`, `make_engine`). First line `#![cfg(feature = "recipe")]`.

- [x] T014 [US1] [M] Record events and relationships and add the OP1 order edges (plan D4).
  - Files: `packages/loop_model_core/src/relations.rs`, `packages/loop_model_core/src/recipe.rs`, `packages/loop_model_core/src/definition.rs`
  - Needs: T012, T013
  - Wave: 9
  - Done when: `cargo test --release --test relations --test recipe_read --test engine_update` in `packages/loop_model_core` passes. If `build_order_equals_python` fails, STOP and report: do not change `build_orders.json`.
  - Context: Types: `plan.md` D4. `Event.name` is the feature name; for `Unconformity` it is the base feature. The list and the cuts match by feature and exact value.
    Only the recipe states relationships (FR-002). `Folds`: `fold.fold_frame` of a foliation and `fold_frame` of folded kinds. `UnconformityBase` comes from the `unconformities` list and is not part of the cycle check.
    `Recipe::build_order` stays the one implementation. Add a private function that it calls: for each `cut_by` or region (with a feature `S`) on a fault, fold frame or splay host `D`, each user `U` of `D` (`faults`, `abuts`, `splays`, `fold_frame`) gets a build edge `S` before `U` (also in the cycle check). Skip `U == S`.
    `Definition::{events, relationships, build_order}` call this code.
    Rules: `///` docs; clippy and fmt clean.

**Checkpoint US1**: `cargo test --release --test data_read --test data_prepare --test relations` passes.

## Phase 4: User story 2, edit the definition (P1)

- [x] T015 [P] [US2] [M] Test: each edit kind, valid and invalid (FR-005, FR-006, SC-004).
  - Files: `packages/loop_model_core/tests/edit.rs`
  - Needs: T006
  - Wave: 5
  - Done when: `cargo test --release --test edit` in `packages/loop_model_core` FAILS with the stubs, then passes after T019.
  - Context: `engine.edit(Edit) -> Result<Impact, ModelError>`; types in `src/edit.rs`. Test name prefixes: `data_`, `setting_`, `bbox_`, `feature_`, `relationship_`, `unconformity_`, `column_`.
    For each `Edit`, `RowEdit` and `ColumnEdit` variant: one valid test and one invalid test. Each invalid test checks `engine.definition()` equals the clone made before (FR-006).
    Invalid: unknown feature or setting (`ModelError::Edit`), value not finite in a setting or box, relationship that makes a cycle, `RowEdit::Remove` that leaves a feature with no rows, removal of a used feature (`InUse { name, users }`).
    Story 2: removed foliation keeps its group mapping; an added or removed column marker keeps the foliation of each group that stays; split: the part with the oldest unit keeps it; join: the older group wins; `SetUnconformity` changes each matching `cut_by`.
    Thickness change computes `min_value`/`max_value` again; a direct change of them is kept. Infinity is permitted in unit thickness and values. NaN is permitted in data cells.
    A vector setting (`fault_center`) and a nested one (`solver_kwargs`) can be set.
    One test sets a `JobSource` (`common::FlatJobs`), updates, edits, and checks `engine.stale()` has the report features. Keep the `JobSource`: spec 017 changes the rule without one.

- [x] T016 [P] [US3] [M] Test: the impact report for each relationship kind (FR-007, FR-008, SC-003).
  - Files: `packages/loop_model_core/tests/impact.rs`
  - Needs: T006
  - Wave: 5
  - Done when: `cargo test --release --test impact` in `packages/loop_model_core` FAILS with the stubs, then passes after T020.
  - Context: `engine.edit(..)` returns `Impact { features: Vec<(String, Effect)> }` in build order; `Effect::{NewSolve, ExtentOnly}`. No build runs. All test names start with `impact_`.
    Direct: data rows, settings, added feature: owner `NewSolve`. `FaultActs`/`Abut`/`Splay`/`Folds` added or removed: target `NewSolve`. `Cut`/`Region` added or removed: target `ExtentOnly`. Unconformity add, remove, value: base and each matching target `ExtentOnly`. Box: all `NewSolve`. Column and feature removal: empty.
    Propagation: a `NewSolve` source gives its `FaultActs`/`Abut`/`Splay`/`Folds` users `NewSolve` and its `Cut`/`Region` users `ExtentOnly`. An `ExtentOnly` event that is a fault, fold frame or splay host gives its users `NewSolve`. `NewSolve` replaces `ExtentOnly`.
    One test for each of the 7 `Relationship` variants. The 4 scenarios of story 3: two independent foliations; fault acting on a foliation; unit threshold, id and colour edits name nothing; foliation that cuts a second one.
    An edit of the model table names only the features that own changed rows. Two features that share one file are both named.

- [x] T017 [US2] [M] Wire `Engine::edit`: apply, check, replace, mark stale (plan D5, FR-006).
  - Files: `packages/loop_model_core/src/api.rs`
  - Needs: T014
  - Wave: 10
  - Done when: `cargo test --release --test engine_update --test engine_callback --test relations` in `packages/loop_model_core` passes.
  - Context: `edit`: clone `definition` (tables are `Arc`), call `crate::edit::apply(&mut clone, edit)`, run the checks of the load (`build_order`, data rules), call `crate::impact::propagate(&clone, direct)`, then replace `definition`. Any error leaves all state unchanged.
    Then compute `order` (externals at the end) and `needs` again and add each feature of the report to `stale`.
    A removed feature leaves `stale`, `externals`, `indices`, `revisions` and `needs`; its slot in the model snapshot stays. A new feature gets revision 0 and has no slot.
    A feature that an external feature depends on cannot be removed: `ModelError::InUse`.
    Do not change `update`, `mark_changed` or the fields load. Rules: `///` docs; clippy and fmt clean.

- [x] T018 [US2] [M] Apply the data, setting, box, feature, relationship and unconformity edits (plan D7).
  - Files: `packages/loop_model_core/src/edit.rs`, `packages/loop_model_core/src/impact.rs`, `packages/loop_model_core/src/definition.rs`
  - Needs: T015, T017
  - Wave: 11
  - Done when: `cargo test --release --test edit -- data_ setting_ bbox_ feature_ relationship_ unconformity_` in `packages/loop_model_core` passes.
  - Context: `apply` returns the direct effects of the table in `plan.md` D6 and D7 (read both). Copy a table only when it changes (`Arc::make_mut`). For an inline source, write the table back into the recipe with `data::to_inline`.
    Model table edit: the owners are the features whose `feature_name`/`type` rows changed (old and new value).
    `Setting { feature, block, key, value: Option<serde_json::Value> }`: serialise the settings struct to a map, set or remove `key`, read it back; `deny_unknown_fields` rejects bad keys and types. Check that numbers are finite.
    `RowEdit::Remove` must not leave a feature with no rows.
    `AddFeature { entry, data }`: `data` becomes the inline source of the new feature; `data` with an entry that has a `data_source` is an `Edit` error; a reference source in the entry is read as at load.
    `RemoveFeature`: fails with `InUse` while a relationship of another event uses it; remove its `unconformities` entries and its own table; keep `group_mapping`.
    `AddRelationship(UnconformityBase)` adds a list entry; `SetUnconformity` changes the entry and each `cut_by` with the same feature and old value.
    Added during the build (answer in plan.md): `impact::propagate` is still an error stub, so no edit can succeed. First change the stub to return `Ok(Impact { features: direct })` (no propagation; T020 completes it). The tests of `tests/edit.rs` also fix choices that this text does not state (for example `Some(Value::Null)` in a setting is an `Edit` error): read them.
    Two sources of one file share one `Arc<RawTable>` (plan D2): after an edit both entries MUST point to the same new table, so do not use `Arc::make_mut` on one entry only. `tests/impact.rs` checks this.
    A reference source in `AddFeature` uses the path rule of the load (`resolve` in `definition.rs`: make it `pub(crate)`). If a loaded source has the same resolved file, share its `Arc` and do not read the file again. `Definition::check_data()` is the data rule of the load.
    Errors: `ModelError::Edit { reason }`. Rules: `///` docs; clippy and fmt clean.

- [x] T019 [US2] [M] Apply the column edits and keep the group mapping (plan D7, OP2).
  - Files: `packages/loop_model_core/src/edit.rs`
  - Needs: T018
  - Wave: 12
  - Done when: `cargo test --release --test edit` in `packages/loop_model_core` passes.
  - Context: `ColumnEdit::{Insert{index,element}, Remove{uuid}, Replace{uuid,element}, MapGroup{unit_uuid,feature}}`. Column edits have no direct effect.
    Group rule (`LoopStructural/modelling/core/stratigraphic_column.py:516-535`, `get_groups`): read from the top; a marker closes a group that has units; keys `Group_<i>` count from the top.
    Put the group rule in `pub(crate) fn column_group_units(column: &ColumnEntry) -> Vec<(String, Vec<&UnitEntry>)>` (key `Group_<i>`, top first). Spec 017 uses it.
    Before the edit, record which units each mapped group has. After it, write `group_mapping` again with the new keys.
    Split by a new marker: the part with the oldest unit of the old group keeps the foliation. Join by a removed marker: the joined group takes the foliation of the older group.
    A removed foliation keeps its mapping.
    A thickness change computes `min_value` and `max_value` of all units again, as `update_unit_values` (`:586-618`). A direct change of them is kept.
    Unknown uuid or feature, or a value that is NaN: `ModelError::Edit`.
    Rules: `///` docs; clippy and fmt clean.

**Checkpoint US2**: `cargo test --release --test edit` passes.

## Phase 5: User story 3, ask what an edit affects (P1)

- [x] T020 [US3] [M] Follow the effects along the relationships (plan D6).
  - Files: `packages/loop_model_core/src/impact.rs`
  - Needs: T016, T019
  - Wave: 13
  - Done when: `cargo test --release --test impact --test edit` in `packages/loop_model_core` passes.
  - Context: `propagate(def, direct) -> Result<Impact, ModelError>`: repeat until nothing changes; return in build order.
    Source with `NewSolve`: `FaultActs`, `Abut`, `Splay`, `Folds` users get `NewSolve`; `Cut`, `Region` users get `ExtentOnly`.
    Source with `ExtentOnly` that is a fault, a fold frame or a splay host: its users get `NewSolve`. Other users get nothing.
    `NewSolve` replaces `ExtentOnly`. `UnconformityBase` is a self link. A removed relationship was already handled by the direct effects of `apply`.
    Use `def.relationships()`. Rules: `///` docs; clippy and fmt clean.

**Checkpoint US3**: `cargo test --release --test impact` passes.

## Phase 6: User story 4, save the definition (P2)

- [x] T021 [P] [US4] [M] Test: save, load and compare (FR-009, SC-002, story 4).
  - Files: `packages/loop_model_core/tests/save.rs`
  - Needs: T006
  - Wave: 5
  - Done when: `cargo test --release --test save` in `packages/loop_model_core` FAILS with the stubs, then passes after T022.
  - Context: `engine.save(path)`; compare `definition()` values of the two engines with `==`. Use temporary folders.
    SC-002: each folder of `../../tests/model_golden/cases/`: load, save to a new folder, load, equal. Also save each `.yaml` case as `.json`, if all its values are finite.
    Edit one of each kind (data, setting, relationship, feature, column), save, load, equal.
    Reference data stays a reference with the same column names and order; NaN is an empty cell; a float reads back to the same bits; an unknown column keeps its text. Inline data stays inline.
    A table that did not change is not written when the target is the file that was read (check the modification time or the bytes with different formatting).
    A path outside the recipe folder is written to the referenced path.
    A save removes `<stem>.fields.npz` of the target recipe.
    A `.json` save of a value that is not finite fails and changes no file.
    A save into a place that cannot be written fails and the earlier files have the same bytes.

- [x] T022 [US4] [M] Write the save with temporary files and restore on error (plan D8, OP3, OP4).
  - Files: `packages/loop_model_core/src/save.rs`, `packages/loop_model_core/src/load.rs`, `packages/loop_model_core/src/definition.rs`
  - Needs: T005, T019, T021
  - Wave: 13
  - Done when: `cargo test --release --test save` and `cargo test --release --lib save::` in `packages/loop_model_core` pass; the second has a test with an injected rename error after the first rename.
  - Context: Format by extension: `.yaml`/`.yml` = `serde_yaml_ng`; `.json` = make the `serde_yaml_ng` value, then the JSON writer of `load.rs` (make `Value`, `from_yaml`, `write_value` `pub(crate)`); reject values that are not finite.
    CSV: same names and order; NaN = empty cell; floats: shortest text that reads back to the same bits. Make folders as necessary.
    A table that did not change is not written when the target is the file that was read: `Definition` may keep a private map of loaded file to `Arc` (not part of `PartialEq`).
    Order: write each file to a temporary file in its target folder and sync; copy each existing target to a backup; rename the CSV files, then the recipe; on error restore the backups; remove backups and temporary files.
    Last, remove `<stem>.fields.npz`; a failure is the result of the save.
    Inject the rename function by parameter. No `static`, `thread_local` or `OnceLock` (layer check).
    Added during the build (answer in plan.md): a `.yaml` save MUST quote each string that the Python loader (ruamel safe) reads as another type or cannot read: dates and times, numbers with `_` (`1_000`, `0x_1F`, `1_0e3`), `<<`, `=`.
    serde_yaml_ng does not quote them. A small writer of the YAML value that quotes every string value and key is acceptable; `.inf` and `.nan` must stay floats. Add a unit test in `save.rs` with these strings.
    Rules: `///` docs; clippy and fmt clean.

- [ ] T023 [US4] [M] Check that Python loads each saved case (SC-002).
  - Files: `packages/loop_model_core/examples/resave_recipe.rs`, `tests/native/test_recipe_model_fixtures.py`
  - Needs: T007, T022
  - Wave: 14
  - Done when: `pytest tests/native/test_recipe_model_fixtures.py` passes and runs (does not skip) with cargo on the PATH. If Python cannot load a saved case, STOP and report.
  - Context: Change the example to: `Engine::from_recipe_file(input, factory, opts)` with `solved_fields: false`, then `engine.save(output)`. Usage `resave_recipe INPUT OUTPUT`; exit code 2 on an error. Factory: `loop_interpolation_core::fdi_method::Factory` (as `examples/evaluate_recipe.rs`).
    New pytest: for each case of `tests/model_golden/cases/`, run `cargo run --release -p loop-model-core --example resave_recipe -- <case>/recipe.yaml <tmp>/recipe.yaml`, then `GeologicalModel.load_recipe(path, solved_fields=False)`.
    Skip only if cargo is not on the PATH. Build the example once, not for each case.
    Rules: numpy docstrings, type hints, py39, `black`.

**Checkpoint US4**: `cargo test --release --test save` and `pytest tests/native/test_recipe_model_fixtures.py` pass.

## Phase 7: Finish

- [ ] T024 [P] [Finish] [S] Run the new tests in CI.
  - Files: `.github/workflows/native.yml`
  - Needs: T023
  - Wave: 15
  - Done when: `python -I -c "import yaml; yaml.safe_load(open('.github/workflows/native.yml'))"` exits 0 and the file has the two new commands.
  - Context: Job `wheel`, step "Install, build and test": after `python -m pip install -e .` add `python -m pytest tests/native/test_recipe_model_fixtures.py -q`.
    Job `rust`: after "Test, no features" add a step "Large data test": `cargo test --manifest-path "$MANIFEST" -p loop-model-core --release --test data_read -- --include-ignored million_rows_bad_last_row`.
    Change nothing else.

- [ ] T025 [P] [Finish] [S] Record the stage status in `ROADMAP.md`.
  - Files: `ROADMAP.md`
  - Needs: T001, T020, T023
  - Wave: 15
  - Done when: `git diff ROADMAP.md` shows that the 016 line of the Rust-only workflow sequence says "built", with the branch `feat/016-rust-recipe-model`.
  - Context: Find the lines that T001 added (the sequence of specs 016, 017 and later). Change only the status of 016: recipe, data, events, relationships, edits, impact report and save are in `loop-model-core`; no solve. Write in Simplified Technical English.

- [ ] T026 [Finish] [M] Run the final checks and write `verification.md`.
  - Files: `specs/016-rust-recipe-model/verification.md`
  - Needs: T024, T025
  - Wave: 16
  - Done when: `verification.md` lists each command with its result and each FR and SC with its test, and there is no new failure against `baseline.md`.
  - Context: From the repository root: `cargo fmt --all --check`; `cargo clippy --workspace --all-targets -- -D warnings` (also with `--features parallel`); `cargo test --workspace --release` (also `--features parallel`); the ignored test `million_rows_bad_last_row`; `python3 packages/loop_common_core/tools/check_layers.py`; `ruff check LoopStructural packages`; `black --check` on the new Python files; `pytest`; `pytest -m golden_slow`; the `evaluate_recipe` example on `tests/native/data/example.recipe.yaml`.
    Pass rule: no new failed test and no new ruff error against `specs/016-rust-recipe-model/baseline.md`. Compare names.
    Say what was not run and what a test does not check. Change no code.

## Wave table

| Wave | Tasks | Tier [S] | Tier [M] |
|---|---|---|---|
| 1 | T001, T002 | 1 | 1 |
| 2 | T003, T007 | 0 | 2 |
| 3 | T004 | 0 | 1 |
| 4 | T005, T006 | 0 | 2 |
| 5 | T008, T009, T013, T015, T016, T021 | 0 | 6 |
| 6 | T010 | 0 | 1 |
| 7 | T011 | 0 | 1 |
| 8 | T012 | 0 | 1 |
| 9 | T014 | 0 | 1 |
| 10 | T017 | 0 | 1 |
| 11 | T018 | 0 | 1 |
| 12 | T019 | 0 | 1 |
| 13 | T020, T022 | 0 | 2 |
| 14 | T023 | 0 | 1 |
| 15 | T024, T025 | 2 | 0 |
| 16 | T026 | 0 | 1 |

## Critical path

T002 -> T003 -> T004 -> T006 -> T008 -> T010 -> T011 -> T012 -> T014 -> T017 -> T018 -> T019 -> T022 -> T023 -> T024 -> T026

## Dependencies

- Documents and base: T001, T002 first. T002 must finish before any code change.
- Foundation: T003 -> T004 -> (T005, T006). Fixtures (Python only): T007.
- Tests after the stubs, in parallel: T008, T009, T013, T015, T016, T021.
- US1: T010 -> T011 -> T012 -> T014.
- US2 and US3: T017 -> T018 -> T019 -> T020.
- US4: T022 (needs T005 and T019) -> T023.
- Finish: T024, T025 -> T026.
