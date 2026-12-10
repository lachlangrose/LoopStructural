# Implementation plan: Recipe model and event relationships in Rust

**Feature**: `016-rust-recipe-model` | **Date**: 2026-12-08 | **Spec**: [spec.md](spec.md)

## Start condition

The code that this plan changes is not on the branch of these documents. The
build MUST start from `origin/feat/015-native-pli-p2-methods` (pull request 14,
head `eb6832ab` when this plan was written). All `file:line` references are to
that branch.

The two branches share `ab0d1ecf`. Both changed `ROADMAP.md`,
`specs/README.md` and the documents of 013 to 015, so a plain merge has
conflicts. To get the documents of 016 and 017 to the build branch:

1. Make the build branch from `origin/feat/015-native-pli-p2-methods`.
2. `git checkout worktree-spec-016 -- specs/016-rust-recipe-model specs/017-native-foliation-build`
3. Add by hand the rows 016 and 017 of `specs/README.md` and the lines that
   commit `ccfea507` added to `ROADMAP.md`.

## Open points

| Id | Question | Recommended default | Blocks |
|---|---|---|---|
| OP1 | **The table of FR-007 is incomplete, and FR-003 gives a wrong build order in one case** (see "Answer to the risk"). Which effect does a change of the extent of a fault, a fold frame or a splay host have on the features that use it? | Those users get "new solve". Add a build-order edge from the source of the cut or region to each such user. The maintainer then changes the table of FR-007 and the text of FR-003. | The impact rules (D6) and the order edges (D4). |
| OP2 | An added marker splits a group, or a removed marker joins two groups. Which part keeps which foliation (FR-005, "each group that stays")? | Split: the part with the oldest unit of the old group keeps the foliation; the other part has no mapping. Join: the joined group takes the foliation of the older group; the other mapping is removed. | The marker edits (D7). |
| OP3 | A data reference is an absolute path, or a path that leaves the folder of the recipe. Where does a save write a changed table? | Write to the referenced path, as for each other reference. A table that did not change is not written when the target is the file that was read. | The save (D8). |
| OP4 | A save writes several files. A stop of the process between two renames can leave new data with an old recipe (story 4, scenario 4). Is this accepted? | Yes. A returned error restores each file. A process stop between renames is not covered. | The save (D8). |

## Answers

2026-12-08, maintainer: the recommended default of each open point is accepted.

- OP1: accepted. The spec now says this in FR-003 and in the table of FR-007.
- OP2: accepted.
- OP3: accepted.
- OP4: accepted. Story 4, scenario 4 of the spec now covers a returned error only.

2026-12-08, maintainer, during the build: take the recommended answer for each
later question.

- T005 found that `serde_yaml_ng` writes strings such as `1_000`, `2020-01-01`
  and `<<` unquoted, and Python then fails to load the recipe. Answer: the save
  quotes these strings (T022, D8).
- T018 and T019 cannot pass while `impact::propagate` is a stub. Answer: T018
  makes the stub return the direct effects; T020 adds the propagation.
- Test files that use only a part of `tests/common` get dead-code warnings.
  Answer: declare `pub mod common;`; no `#[allow]`.
- T022 needs T020 for its tests. Answer: run T020 before T022.
- `Cargo.lock` is in the Files of T003 (the `csv` dependency).
- T018 also changes `definition.rs` (path rule). A reference added by an edit
  shares the table of a loaded source with the same file.
- D5: after an edit, an external feature that depends (directly or through
  other externals) on a feature of the report also becomes stale, as with
  `mark_changed`. The `Impact` value does not name it.
- D7: `AddFeature` fails when the new feature would have no data rows, and an
  edit cannot make a foliation with both `fold` and `frame`, because Python
  cannot load such a recipe. Open for the maintainer: the Rust load still
  accepts a foliation with both blocks, and Python rejects it.
  `AddFeature` also rejects a `folded_fold_frame` with no data, although the
  Python load accepts it: the feature has nothing to solve.
- D7 column edits: unit values are computed again as Python does for each
  operation. A `group_mapping` key with no group is dropped. If the oldest unit
  of a mapped group is removed, the foliation follows the oldest unit that
  stays. A unit with no `id` gets one as Python does, because Python cannot
  load a unit with no `id`.
- D8: `serde_json` has the feature `float_roundtrip`, so that a `.json` save and
  load keeps each float bit.
- T026: three test names fail that are not in `baseline.md`
  (`test_fault_model_recipe_round_trip[f0_u2]`,
  `test_example_round_trip[basic_7_fault_parameters_a]` and `_b`). All three
  also fail with a `loop_model_core` built from the base. Answer: accept them as
  unstable results of the base. `_b` is the weakest case (3 of 3 runs on the
  branch, 1 of 3 on the base).

## Summary

Extend `loop-model-core` (feature `recipe`). The engine gets a `Definition`:
the recipe and its raw data. It reads CSV and inline data, prepares data as
Python does, lists events and relationships, applies edits, reports what each
edit affects, and saves. Nothing is solved.

## Answer to the risk of the spec (cuts and regions)

For the feature that **has** the cut or region, the answer is yes: only the
extent changes.

- The data rows of a builder do not read regions
  (`_geological_feature_builder.py:202-360`).
- The support growth uses faults only (`:580-606`).
- `data_region` is not available from a recipe (`_model_feature_factory.py:736-738`).
- Orthogonal constraints use `ignore_regions=True` (`:389`).
- The native job carries regions only in the evaluation shell
  (`_native_build.py:493-503`).

For a feature that **uses** the cut event, the answer is no:

- A cut or region on a fault changes the extent of the fault, so it changes the
  restored data of each feature that the fault displaces
  (`_model_relationships.py`, `truncate_fault`: it marks those features to be
  built again; `_fault_segment.py:284-290`).
- A cut or region on a fold frame changes the fold constraint rows
  (`features/fold/_fold.py:73-82,114-115` evaluate the frame with regions).
- A splay reads the host with its regions
  (`_geological_feature_builder.py:419-445`).

Also, the source of a cut of a fault must be solved before the features that the
fault displaces (`_native_build.py:270-282` raises `dependency`). With FR-003
as written (cuts only in the cycle check) the order can be wrong. See OP1.
Spec 017 blocks all features in these cases, so OP1 does not block 017.

## Technical context

- Rust 2021, crate `packages/loop_model_core`. The Rust path uses no Python.
- Existing: typed recipe (`src/recipe.rs`, `Deserialize` only), `parse`,
  `Recipe::build_order` (`:1202`), `recipe_digest` (`src/load.rs`), `Engine`
  (`src/api.rs`). `Engine::from_recipe_str` reads no data (`let _ = base;`).
- New dependency: `csv = "1"`, optional, in the feature `recipe`. Reason: CSV
  quoting and row positions are not a safe thing to write by hand. It is pure
  Rust and its dependencies are small. No other new crate.
- `loop-model-core` gets no dependency on the solver crate
  (`tools/check_layers.py` rule 3) and does not use the words of rule 4.
- CI builds only `loop-interpolation-core-wasm` for `wasm32`
  (`.github/workflows/native.yml:78`), so this change affects no wasm target.

## Constitution check

| Rule | Status |
|---|---|
| Test: `pytest` | Met. The fixture and round-trip tests are in `tests/native/`. Rust tests use `cargo test`. |
| Format: `black .` | Met for the two new Python test files. |
| Lint: `ruff check LoopStructural packages` | Met. No Python file in `LoopStructural/` or `packages/` changes. |
| Merge gate | Met: `pytest` and `ruff` before merge. |
| Numpy docstrings, type hints, py39 | Met in the new Python scripts. |
| `ROADMAP.md` is the source of truth | Update it when the stage completes. |
| Independent, reversible stages | Met: S1 to S4 below. |
| `GeologicalModel` API boundary | Met: no change. |
| QGIS plugin separate | Not affected. |
| Specs under `specs/NNN-name/` | Met. |
| release-please per path | Not affected: no new package. |
| Amendments by pull request | No amendment. |

## Design decisions

### D1. Stage order

| Stage | Content | Needs |
|---|---|---|
| S1 | Raw data, CSV and inline read, preparation (D2, D3) | none |
| S2 | Events, relationships, build order (D4) | S1 |
| S3 | Edits and impact report (D5 to D7) | S2, OP1, OP2 |
| S4 | Save (D8) | S1, OP3, OP4 |

### D2. Raw data (`src/data.rs`)

```rust
pub enum CellValue { Null, Bool(bool), Int(i64), Float(f64), Text(String) }

pub enum RawColumn { Number(Vec<f64>), Value(Vec<CellValue>) }

pub struct RawTable { pub names: Vec<String>, pub columns: Vec<RawColumn> }

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum DataTarget { Model, Feature(String) }
```

- Known numeric columns: `X Y Z nx ny nz tx ty tz gx gy gz w val coord
  interface polarity l u pair_id strike dip`. They are `Number`; a missing cell
  is NaN. Each other column (also `feature_name`, `type`) is `Value`, so that an
  unknown column is kept and saved with the same text.
- CSV: `csv::Reader`, streaming, so that 1 000 000 rows do not need a second
  copy. A CSV cell of an unknown column is `Text`, unchanged.
- Missing tokens are those of `pandas.read_csv`: empty, `#N/A`, `#N/A N/A`,
  `#NA`, `-1.#IND`, `-1.#QNAN`, `-NaN`, `-nan`, `1.#IND`, `1.#QNAN`, `<NA>`,
  `N/A`, `NA`, `NULL`, `NaN`, `None`, `n/a`, `nan`, `null`. Numbers use
  `str::parse::<f64>` (`inf` and `-inf` included). Python reads with
  `float_precision="round_trip"` (`_recipe_loader.py:_frame`).
- A bad cell in a known column, an absent file and a row with a wrong cell
  count give `ModelError::Data { file: String, line: u64, column: String,
  reason: String }`. `line` is the line in the file; the header is line 1.
- `reference` paths are relative to the folder of the recipe. With no folder
  (`from_recipe_str` with `base = None`) a relative path is an error.
- Inline data: change `DataSource::Inline { dataframe: serde_json::Value }`
  (`recipe.rs:869`) to `dataframe: InlineFrame { columns: Vec<String>, data:
  Vec<Vec<CellValue>>, index: Option<Vec<CellValue>> }`. This keeps `.nan` and
  `.inf`. The index is not kept: a save writes `0..n-1`.
- Two sources with the same resolved file share one `Arc<RawTable>`. An edit
  of one changes both, and the impact report includes both.
- As Python: a feature with its own `data_source` uses all rows of it. A
  feature without one uses the rows of the model table where `feature_name`
  equals its name (`_recipe_loader.py:_create`,
  `_model_feature_factory.py:105-106`). A model table with no `feature_name`
  column is a `ModelError::Data`.

### D3. Prepared data (FR-011)

```rust
pub struct PreparedData { pub rows: usize, pub columns: Vec<(&'static str, Vec<f64>)> }

pub fn prepare_data(raw: &RawTable, rows: &[usize]) -> Result<PreparedData, ModelError>;
```

This is a port of `GeologicalModel.prepare_data`
(`geological_model.py:325-362`) with `include_feature_name=False`:

1. The columns are the numeric names of `all_heading()`
   (`utils/helper.py:192-262`) in that order. `type` is only a name for
   `feature_name`, so it does not appear.
2. An absent column is NaN, except `w` = 1.0, `coord` = 0 and `polarity` = 1.0.
3. A `polarity` of 0 becomes -1.0. A NaN `w` becomes 1.0.
4. If the raw table has `strike` and `dip`: for each row where both are not
   NaN, `(gx, gy, gz) = strikedip2vector(strike, dip) * polarity`
   (`common/math/_maths.py:33-40`: degrees, `(sin d cos s, -sin d sin s,
   cos d)`, then normalised).
5. `strike` and `dip` are not in the result.

The raw table does not change. The save writes the raw table.

### D4. Events, relationships and build order (`src/relations.rs`)

```rust
pub enum EventKind { Foliation, Fault, DomainFault, FoldFrame, FoldedFoliation,
                     FoldedFoldFrame, Unconformity }

pub struct Event {
    pub name: String,                      // feature name; for an unconformity: the base feature
    pub kind: EventKind,
    pub value: Option<f64>,                // unconformity only
    pub contact: Option<UnconformityType>, // None: a cut with no match
    pub frame_block: bool,
}

pub enum Relationship {
    FaultActs { target: String, fault: String },
    Abut { target: String, entry: AbutEntry },
    Splay { target: String, host: String },
    Folds { target: String, frame: String },
    Cut { target: String, entry: CutEntry },
    Region { target: String, entry: RegionEntry },
    UnconformityBase { feature: String, value: f64, kind: UnconformityType },
}

impl Definition {
    pub fn events(&self) -> Vec<Event>;
    pub fn relationships(&self) -> Vec<Relationship>;
    pub fn build_order(&self) -> Result<Vec<String>, ModelError>;
}
```

- One unconformity event for each distinct `(feature, value)` of the
  `unconformities` list and of the `cut_by` entries. The list and the cuts
  match by feature and exact value. A region with `kind: everywhere` has no
  source event.
- `Folds` comes from `fold.fold_frame` of a foliation and from `fold_frame` of
  a folded kind. A `frame` block sets `frame_block` and is not a relationship.
- Only these sources make relationships (FR-002). The column makes none.
- `Recipe::build_order` stays the one implementation (same rules as
  `_recipe_loader.build_order`). Its checks of unknown names, wrong kinds and
  cycles give FR-001 errors at load. `UnconformityBase` is a self link and is
  not part of the cycle check.
- With OP1 default: for each `Cut` or `Region` on a fault, fold frame or splay
  host `D` with source `S`, each user `U` of `D` gets a build edge `S` before
  `U`. This is in a private function that `Recipe::build_order` calls.

### D5. Definition and the engine (`src/definition.rs`, `src/api.rs`)

```rust
#[derive(Clone)]
pub struct Definition {
    recipe: Recipe,
    tables: BTreeMap<DataTarget, Arc<RawTable>>,
    folder: Option<PathBuf>,
}
impl Definition {
    pub fn recipe(&self) -> &Recipe;
    pub fn raw_data(&self, target: &DataTarget) -> Option<&RawTable>;
    pub fn prepared_data(&self, feature: &str) -> Result<PreparedData, ModelError>;
}
```

`Engine` replaces its field `recipe` with `definition: Definition` and adds:

```rust
pub fn definition(&self) -> &Definition;
pub fn edit(&mut self, edit: Edit) -> Result<Impact, ModelError>;
pub fn save(&self, path: &Path) -> Result<(), ModelError>;
```

- `from_recipe_file` and `from_recipe_str` now read all data and fail when a
  file is absent or bad. `recipe()`, `mark_changed`, `update`, `JobSource`,
  `stale` and the snapshot keep their behaviour.
- `edit` clones the definition (tables are `Arc`, so only a changed table is
  copied), applies the edit, runs the checks of the load, and then replaces the
  definition. An error leaves all state unchanged (FR-006).
- After an edit the engine computes `order` and `needs` again and adds each
  feature of the impact report to `stale`. A removed feature leaves `stale`,
  `externals` and `indices`; its slot in the snapshot stays until spec 017
  changes `update`. A new feature has no slot until it is built.
- `Recipe` and all its entry types also derive `Serialize` and `PartialEq`;
  each `Option` field has `skip_serializing_if = "Option::is_none"`.

### D6. Impact report (`src/impact.rs`, FR-007, FR-008)

```rust
pub enum Effect { NewSolve, ExtentOnly }
pub struct Impact { pub features: Vec<(String, Effect)> } // in build order
```

`edit` returns the report. It runs no build. Direct effects:

[Amended by spec 023 (cascade), 2026-12-10: an `Abut` edit, or a new solve
of the abutted fault, gives the abutting fault an extent change only (its
abut mask), and each feature that the abutting fault acts on gets
`NewSolve`. Spec 023 has the tasks.]

| Edit | Feature | Effect |
|---|---|---|
| Data rows, settings, add of a feature | the owner(s) of the data or setting | NewSolve |
| `FaultActs`, `Abut`, `Splay`, `Folds` added or removed | target | NewSolve |
| `Cut`, `Region` added or removed | target | ExtentOnly |
| Unconformity add, remove, value | base and each matching target | ExtentOnly |
| Bounding box | all features | NewSolve |
| Column (all kinds) | none | |
| Feature removed | none (the removal fails while a feature uses it) | |

Then the effects follow the relationships until nothing changes:

- A source with `NewSolve`: a `FaultActs`, `Abut`, `Splay` or `Folds` user gets
  `NewSolve`; a `Cut` or `Region` user gets `ExtentOnly`.
- A source with `ExtentOnly` (OP1 default): a user of a fault, a fold frame or
  a splay host gets `NewSolve`. Other users get nothing.
- `NewSolve` replaces `ExtentOnly`.

### D7. Edits (`src/edit.rs`, FR-005)

```rust
pub enum Edit {
    Data { target: DataTarget, rows: RowEdit },
    Setting { feature: String, block: SettingsBlock, key: String, value: Option<serde_json::Value> },
    BoundingBox(BoundingBoxEntry),
    AddFeature { entry: Box<Feature>, data: Option<RawTable> },
    RemoveFeature { name: String },
    AddRelationship(Relationship),
    RemoveRelationship(Relationship),
    SetUnconformity { feature: String, value: f64, new_value: f64, kind: UnconformityType },
    Column(ColumnEdit),
}
pub enum RowEdit {
    Set { row: usize, column: String, value: CellValue },
    Add(RawTable),
    Remove(Vec<usize>),
}
pub enum SettingsBlock { Main, Fold, Frame }
pub enum ColumnEdit {
    Insert { index: usize, element: ColumnElement },
    Remove { uuid: String },
    Replace { uuid: String, element: ColumnElement },
    MapGroup { unit_uuid: String, feature: Option<String> },
}
```

- `ModelError` gets `Edit { reason: String }` and `InUse { name: String,
  users: Vec<String> }` (story 2, scenario 3).
- `Setting`: write the settings struct to a map, set or remove `key`, read it
  back. `deny_unknown_fields` rejects an unknown key and a wrong type.
- A number that must be finite and is not gives `Edit`. NaN is permitted only
  in data cells. Infinity is permitted in unit thickness and values.
- `RowEdit::Remove` that leaves a feature with no rows fails, because Python
  cannot load that recipe (`_recipe_loader.py`, "no data for this feature").
- `AddRelationship(UnconformityBase)` adds an entry to `unconformities`;
  `SetUnconformity` changes the entry and each `cut_by` with the same feature
  and old value (FR-005, last sentence).
- Column groups use the rule of `get_groups`
  (`stratigraphic_column.py:516-535`): read from the top; a marker closes a
  group that has units; `Group_<i>` counts from the top. Before a column edit
  the engine records which units each mapped group has. After it, it writes
  `group_mapping` again with the new `Group_<i>` keys (FR-005; OP2 for a split
  or a join). A removed foliation keeps its mapping (story 2, scenario 4).
- A change of a thickness computes `min_value` and `max_value` of all units
  again with the rule of `update_unit_values` (`:586-618`), as Python
  `update_element` does. A direct change of `min_value` or `max_value` is kept.

### D8. Save (`src/save.rs`, FR-009)

- The format follows the extension. `.yaml` and `.yml`: `serde_yaml_ng`.
  `.json`: make the `serde_yaml_ng` value, then use the writer of `load.rs`
  that already writes JSON as Python does. A `.json` save of a value that is
  not finite fails, because the Rust JSON reader cannot read it.
- Reference data keeps its reference and is written as CSV with the same column
  names and order. NaN is an empty cell. A float has the shortest text that
  reads back to the same bits. Inline data stays inline.
- OP3 decides the target of a referenced file. Folders are made as necessary.
- Order: write each file to a temporary file in its target folder and sync it;
  copy each existing target to a backup; rename the CSV files, then the recipe;
  on an error restore the backups; remove the backups and temporary files.
- Last, remove `<stem>.fields.npz` of the target recipe if it is there. If the
  removal fails, the save returns the error. The digest check already rejects
  an old file of another recipe text.
- No change of the recipe format.

## Components and files

All Rust paths are under `packages/loop_model_core/`.

| File | Change |
|---|---|
| `Cargo.toml` | `csv` in feature `recipe`; example `resave_recipe` |
| `src/data.rs` (new) | D2, D3 |
| `src/definition.rs` (new) | `Definition` (D5) |
| `src/relations.rs` (new) | D4 |
| `src/edit.rs` (new) | D7 |
| `src/impact.rs` (new) | D6 |
| `src/save.rs` (new) | D8 |
| `src/recipe.rs` | `Serialize`, `PartialEq`, `InlineFrame`, OP1 order edges |
| `src/api.rs` | D5 |
| `src/load.rs` | make the JSON writer visible in the crate |
| `src/error.rs` | `Data`, `Edit`, `InUse` |
| `src/lib.rs` | modules and re-exports, behind feature `recipe` |
| `examples/resave_recipe.rs` (new) | load a recipe, save it to a given path |
| `tests/{data_read,data_prepare,relations,edit,impact,save}.rs` (new) | tests |
| `tests/golden_pli.rs` | copy `data.csv` next to the PLI copy of the recipe |
| `tests/data/recipe_model/*.json` (new) | reference fixtures |
| `tests/native/make_recipe_model_fixtures.py` (new) | makes the fixtures |
| `tests/native/test_recipe_model_fixtures.py` (new) | fixtures are current; SC-002 Python load |
| `.github/workflows/native.yml` | run the new pytest file with the toolchain |
| `ROADMAP.md` | stage status |

Effect on callers: `lib.rs` re-exports, `examples/evaluate_recipe.rs`,
`tests/common/mod.rs`, `tests/engine_*.rs`, `tests/golden_pli.rs` and
`tests/recipe_digest.rs` use `Engine`. Their signatures do not change. A test
recipe whose data file is absent now fails to load; the build must run all
tests early in S1. `loop_model_core_py` does not use `Engine`; the build must
check that it does not read `DataSource::Inline`.

## Corrections found by spec-tasks

These need no maintainer decision. They have priority over D2, D5 and D7.

- D2: a `type` column of the model table is a name for `feature_name` (FR-011).
  The `ModelError::Data` applies only when the table has neither.
- D2: a recipe with no model data source and a feature with no own source
  loads, with no table for it. The engine tests use such recipes.
- D5: equality treats NaN as equal to NaN (`CellValue`, `RawColumn`) and
  ignores the inline index. A derived `PartialEq` would make a table with a
  NaN unequal to itself (SC-002, and "pending edits" of spec 017).
- D7: a setting value is `serde_json::Value`. `CellValue` cannot hold a vector
  (`fault_center`) or a block (`solver_kwargs`).
- D7: the `data` of `AddFeature` becomes the inline source of the new feature.
  `data` with an entry that has a `data_source` is an `Edit` error.
- `tests/golden_pli.rs` writes a recipe copy into a folder with no `data.csv`,
  so it fails after the change of D5. It is added to the file list.

Open gap for the maintainer (not blocking): no edit changes a fault
`displacement`, `steps`, `profile` or `geometry_updates`, or the model
`position_tolerance`. They are not in a settings block.

## Test strategy

- **Reference from Python** (SC-001, SC-005): `make_recipe_model_fixtures.py`
  loads each case of `tests/model_golden/cases` with `model_from_recipe`, then
  writes one JSON file for each case: the events and relationships of the
  recipe that `model_to_recipe` returns, and the `prepare_data` result of each
  feature. The files are in the repository. Rust tests only read them. The
  pytest file makes them again and compares, so they cannot become old.
- Relationship lists are compared as sets (key order and list order of the
  writer are not part of the spec). The build order is checked against each
  build relationship.
- Prepared data: same row count, each number within `1e-12 * max(1, |x|)`; NaN
  equals NaN.
- SC-002: a Rust test loads, saves and loads each case and compares the two
  `Definition` values. The pytest file runs
  `cargo run --example resave_recipe` for each case and loads the result with
  `GeologicalModel` recipe load; it skips with no cargo.
- SC-003: one test for each `Relationship` variant. SC-004: one valid and one
  invalid test for each `Edit`, `RowEdit` and `ColumnEdit` variant.
- Edge cases: absent file, bad cell (file, line, column), unknown column kept,
  1 000 000 rows with a bad last row (`#[ignore]`, run by hand and in CI with
  `--include-ignored` for this test only), unknown key, no features, load from
  another working folder, injected rename error (earlier files unchanged), old
  fields file removed.
- Commands: `cargo test -p loop-model-core`,
  `python packages/loop_common_core/tools/check_layers.py`, `pytest`,
  `ruff check LoopStructural packages`.

## Requirement coverage

| Requirement | Design | Test |
|---|---|---|
| FR-001 | D4 | `relations.rs` |
| FR-002 | D4 | `relations.rs` (two events with no link) |
| FR-003 | D4; OP1 | `relations.rs` |
| FR-004 | D2 | `data_read.rs` |
| FR-005 | D7 | `edit.rs` |
| FR-006 | D5, D7 | `edit.rs` (state unchanged) |
| FR-007 | D6; OP1 | `impact.rs` |
| FR-008 | D6 | `impact.rs` |
| FR-009 | D8 | `save.rs` |
| FR-010 | all | Rust tests run with no Python |
| FR-011 | D3 | `data_prepare.rs` |
| SC-001 | D4 | fixtures |
| SC-002 | D8 | `save.rs`, pytest file |
| SC-003 | D6 | `impact.rs` |
| SC-004 | D7 | `edit.rs` |
| SC-005 | D3 | fixtures |

Gaps and limits:

- A process stop between renames is not covered (OP4, accepted).
- The Rust reader cannot read a `.json` recipe that contains `Infinity`
  (`parse` uses `serde_json`). All golden cases are YAML. This plan does not
  change it.
- Not verified: that `serde_yaml_ng` output loads in the Python YAML 1.2 reader
  for all string values (SC-002 tests the golden cases).

## Handover

For spec 017 (and later):

- `Engine::definition()`, `Definition::{recipe, raw_data, prepared_data,
  events, relationships, build_order}`.
- `Engine::edit` returns `Impact`, and adds the affected features to `stale`.
  There is no undo yet: spec 017 adds the committed definition.
- `update` is unchanged: it still needs a `JobSource`, and it keeps the slot of
  a removed feature.
- `Definition` is cheap to clone (`Arc` tables).
- `column group` rule and `group_mapping` keys (D7); spec 017 makes the model
  groups from them.
- `save` writes no solved fields and removes an old fields file.
