# Implementation plan: One vector column set with a vector type

**Feature**: `033-vector-type-column` | **Date**: 2026-12-20 | **Spec**: [spec.md](spec.md)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Start condition

The build branch is `feat/033-vector-type-column`. Make it from the tip of
`feat/031-python-recipe-builder` (worktree `LoopStructural-rs-031`, commit `c7f5d451`). If
pull request #29 merges first, make it from `loopstructural2`. This plan was written
against commit `c7f5d451` (read only). The worktree of spec 033 is
`../LoopStructural-rs-033`.

The spec has no `[NEEDS CLARIFICATION]` item. The decisions of 2026-12-20 (spec section
"Decisions before this spec" and "Clarifications") are fixed here, not open points.

The change has Rust parts (engine data table, converter, a new orientation module, the
command line, the Python bindings) and Python parts (builder, tests, v2 examples). It adds
no dependency.

## Open points

| Id | Question | Recommended default | Blocks |
|---|---|---|---|
| OP1 | FR-012 names "the output column list of the engine's observations". That list (`observations::COLUMNS`) and `PreparedData` are the row form that the solve reads (`nx ny nz tx ty tz gx gy gz ... polarity`). No Python or command line path gives them: the only public reader is the Rust method `api::Model::constraints`, and only Rust tests call it. Rename them too? | No. `PreparedData` and `observations::COLUMNS` keep their internal names (D1). They are the solver row form, not a table that the engine gives or saves. A rename changes about 10 readers (`instructions/rows.rs`, `instructions/fault.rs`, `fold_fit/mod.rs`, `observations.rs`, ...) and the 36 fixtures of `tests/data/recipe_model` (16 MB), and it puts SC-001 at risk with no gain for the user. FR-012 is met for every table that the engine gives or saves (D6). The `polarity` column of `PreparedData` stays and is always 1.0. The evaluate output of the command line (`gx gy gz` of `--what gradient`, `evaluate.rs:319`) is a result, not an orientation table, and stays. A cascade changes the words of FR-012 to say this. | - |
| OP2 | A version 2 row that has a vector (`nx`, `gx` or `tx`) and also a strike and a dip. Version 2 put the strike and dip vector into `gx gy gz` (it replaced a `gx` vector and was added to an `nx` vector). | The converter uses the import rule (D3): the conversion fails with the FR-019 error, which names the row. One rule for the converter and the import. No golden case and no fixture has such a row (checked, see "Facts"). | S3 |
| OP3 | `polarity` values other than 1, -1 and 0. Version 2 multiplied the strike and dip vector by the value (2 doubled it). | The import (and so the converter) accepts 1, -1, 0 and an empty cell (= 1). 0 is -1, as in `prepare_data` today. Each other value fails with an error that names the row and the value. No golden case has another value. | S2 |
| OP4 | Does the explicit import also read `nx ny nz`, `gx gy gz` and `tx ty tz`? The spec says "only the converter reads the old columns". The managing session's design guidance says "only the converter (and the explicit import) reads them". | Yes. The import maps each old set to `vx vy vz` with its `vector_type` (`nx` normal, `gx` gradient, `tx` tangent), applies the polarity, and splits a row with two sets (D3). The converter calls the same function, so the rule is in one place. The engine load, the builder tables and the edits still reject the old columns (FR-007, FR-013). With this, a v1 table (for example `load_claudius()`, `ProcessInputData.data`) goes into the builder with one call, and the fixture CSV files are migrated with one command (D9). A cascade adds this to FR-017 and to the "Decisions" of the spec. | S2, S5, S9 |
| OP5 | The form of the export in Python. | An instance method `Model.export_orientations(*, feature=None, unit=None) -> dict[str, list]`. With no argument it exports the model table; `feature` exports the own table of a feature, `unit` the table of a unit event. The result is a column mapping (`pandas.DataFrame(result)` makes a frame). A tangent row count above 0 gives one `UserWarning` (the note of story 5, scenario 5). `Model.import_orientations` is a static method that also returns a column mapping. | S6 |
| OP6 | The form of the command line import and export. | Two options of `loop-model convert`: `--orientations import` and `--orientations export`, with `--vector-type normal|gradient|tangent` (import only, default `gradient`). With `--orientations`, `IN` and `OUT` are CSV tables, not recipes. `--accept-differences` and `--vector-type` with `export` are usage errors (exit 2). | S4 |
| OP7 | Can a builder setter name a feature that is not added yet? | No. The feature must be added before (`add_*` call). Else a `ValueError` names the method, the argument `feature` and the name. The setters add rows in the call order, after the rows of the model table and of the `data` arguments. | S7 |
| OP8 | Release: the engine Python package changes what a table may hold. | Minor release. The version 3 format is not released, so this is not a break of a released format. The commits use `feat(engine): ...` (no `!`). No change to `.release-please-config.json`. The pull request text lists the new columns, the import and the converter path. | S10 |
| OP9 | SC-003 needs the load time "with the old columns" after the old columns are rejected. | Measure the baseline first, on the base commit, with a new example (D10, stage S0). The example writes the same 1 000 000 vector rows in the old layout or in the new layout and times `Model::from_recipe_str` (load, no solve), median of 5 runs. Stage S0 writes the median to `benchmarks/vector_columns/baseline.json`. The check after the change needs a ratio of at most 1.10 on the same machine. | S0, S10 |
| OP10 | SC-001 "difference of 0" needs the values from before the change. | Stage S0 writes a digest of the prepared data of each feature of each golden case on the base commit (D10). The solve reads only the recipe and `PreparedData`, and the converter changes only the table cells, so equal prepared data gives equal solved values. The digest uses numeric equality: NaN equals NaN and -0.0 equals 0.0 (the import flips the two zero vectors with `polarity` 0 of the three `ex_advanced_1_map_*` cases, which gives -0.0). The golden tests with their tolerance also run as before. | S0, S10 |

## Answers

Answered 2026-12-20 by the managing session with the recommended defaults
(the user takes the recommended answers):

- OP1 to OP10: the defaults as written in "Open points".
- The spec cascade of OP1, OP2 and OP4 is applied to `spec.md` (FR-012,
  FR-017, the Decisions, story 3 scenario 5).
- Run decision (orchestrator, 2026-12-20): T008 also changes the test helper
  `src/test_v3.rs`. It imports the old columns of the version 2 golden cases and the
  inline fixtures of `tests/data/instructions` with the `orientation` module, because
  these files do not change (FR-016).
- Run decision (managing session, 2026-12-20): the SC-001 digest and the FAMILIES
  comparison of `convert_v2.rs` (`sc001_converted_golden_cases_have_the_prepared_data_of_python`)
  leave out the prepared `polarity` column. Reason: since this spec the import puts the sign
  into the vector and the prepared `polarity` is always 1.0 (D1); no engine code reads the
  prepared `polarity` as a value; the 6 golden rows with `polarity` 0 (`ex_advanced_1_map_*`)
  have zero vectors. The base digests are recomputed on 38964e80 with this rule. The sign is
  still checked by the import tests (`orientation` polarity tests, `convert_v2`
  `vectors_gx_row_with_polarity_minus_one_is_flipped_and_noted`).
  The digest also leaves out the prepared rows with no observation (no number in
  `nx..gz`, `val`, `interface`, `l`, `u`, `pair_id`). Reason: the converter before this spec
  counted the `polarity` cell of a value row of a group as a vector cell (rule R8) and wrote
  an empty row next to the value row (75 rows in each of `an_domain_fault/older` and
  `/younger`). The new converter does not write them; with them left out, the base
  constraint rows of these two groups equal the new rows exactly.
- Run decision (orchestrator, 2026-12-20): `prepared_data_equals_python` (`tests/data_prepare.rs`)
  also leaves out `polarity` and writes -0.0 as 0.0 before it compares the text of a value.
  Reason: the import flips the zero vectors of the `polarity` -1/0 rows of
  `ex_advanced_1_map_*`, which changes only the sign of their zero components; a zero vector
  has no direction.
- Run decision (managing session, 2026-12-20): new task T027 (wave 7) changes the 6 v2
  examples that load a v1 dataset (`1_basic/plot_8`, `2_fold/plot_1..3`, `3_fault/plot_1`,
  `4_advanced/plot_3`). They were in no task. They import the loaded table with
  `RecipeBuilder.import_orientations(...)`, and drop `polarity` first when v1 applied it.
- Run decision (orchestrator, 2026-12-20): T018 also changes `tests/golden_fold.rs`.
  `sc012_history_fold_event_equals_the_explicit_fold` rewrites the copied `an_fold/data.csv`
  by fixed column positions of the old layout; T016 changed that file's columns.
- Run decision (orchestrator, managing session agreed, 2026-12-20): SC-003 failed first
  (9.147 s, ratio 1.181). Cause: the `#[serde(untagged)]` reader of `CellValue` builds a serde
  error for each failed variant of each text cell, and the new `vector_type` column is text.
  A visitor with the same mapping replaces it in `data.rs` (the CSV reader does not change).
  The test `cell_equivalence` compares it with a copy of the old reader on all JSON/YAML
  fixtures and edge cases. After the fix: 1.736 s (ratio 0.224). The old layout shares the
  reader, so it also gets faster; the ratio uses the recorded base baseline.
- Run decision (wave 9, SC-004): T026 flagged 4 comment lines in `examples/v2` that named the old columns. The orchestrator removed the `tx ty tz` and `gx gy gz` bullets of `1_basic/plot_1_data_preparation.py` and reworded the map processor comment of `4_advanced/plot_1_model_from_geological_map.py` as version 1 input text. The change is comment-only and is outside the Files of T026.

## Summary

A version 3 table gives a vector as `vx vy vz` and a text column `vector_type`. The engine
reads them in `prepare_data` and puts each vector into the internal prepared columns of its
type (`nx..`, `gx..` or `tx..`). So the solve and all its readers do not change, and the
solved values stay bit for bit the same (D1). The load rejects the old vector columns and
`strike`, `dip`, `polarity`, and checks each vector row (D2). A new module
`loop_model_core::orientation` holds the import (old columns and strike and dip to `vx vy
vz`, with polarity) and the export (strike and dip from a vector) (D3). The converter calls
the import for each table (D4). The command line, the Python `Model` and the builder offer
the import and the export (D5 to D7). The builder gets `add_normals`, `add_gradients` and
`add_tangents` (D7). Fixtures, Rust tests and the v2 examples move to the new columns (D8,
D9). `GeologicalModel` and the version 2 format do not change.

## Facts confirmed in the code

- `data.rs`: `NUMERIC` (23 names) types the columns of a read table by name. `PREPARED = 20`:
  `prepare_data` gives `X Y Z nx ny nz tx ty tz gx gy gz w val coord interface polarity l u
  pair_id`. Defaults: `w` and `polarity` 1 (polarity 0 becomes -1; NaN `w` becomes 1), `coord`
  0, others NaN. A row with `strike` and `dip` gets `gx gy gz` =
  `[sin d cos s, -sin d sin s, cos d] / length * polarity` (degrees). The polarity is used
  only there.
- Readers of the prepared vector columns, all through `PreparedData` by name:
  `instructions/rows.rs` (`data_tables`: `gx`, `nx`, `tx` families), `instructions/fault.rs`
  (`infer_normal`, the fault frame rows, `push_row` with `polarity` default 1),
  `fold_fit/mod.rs` (`fold_data`: `gx` then `nx`), `observations.rs` (`group_rows`, `COLUMNS`,
  `VECTOR_START..VECTOR_END`). No code reads `polarity` from `PreparedData` for a value.
  `history/resolve.rs` and `definition.rs` read `nx` only in test tables. `profile.rs` and
  the Python `lib.rs` (`gx` of a displacement profile) and `evaluate.rs` (`gx gy gz` of an
  evaluated gradient) are not orientation columns. `loop_io_core` has no reader.
- `definition.rs::Definition::load` reads all tables (model, unit, basement, feature), then
  `check_tables` checks only the model table (`check_model_table`). `api.rs:634` calls
  `Definition::check_data` after an edit, so a check in `check_tables` covers edits too.
  The engine loads only version 3 (`history::parse_history`).
- `save.rs:292`: `NUMERIC = ["w", "strike", "dip", "polarity"]` (columns that Python must
  read as numbers when they hold only null). `save.rs::write_csv` writes numbers with
  `{:?}` (round trip to the same bits).
- `convert.rs`: `read_rows` gives text rows; `convert_table` (rule R8) changes the rows of
  the group functions; `VECTOR_COLUMNS` = `nx ny nz gx gy gz strike dip polarity`
  (`tx` is missing, so a group row with only a tangent is dropped);
  `UNSUPPORTED_COLUMNS` = `tangent interface l u pair_id`. Only the model table is
  converted; a feature `data_source` is copied with no change. `write` writes each table
  as CSV next to the recipe.
- Command line: `ConvertArgs { input, output, accept_differences }`
  (`loop_model_cli/src/args.rs:82`); `convert.rs::run` prints `note:`, `difference:`,
  `wrote:` lines; exit 0, 1 (differences) or 2 (error).
- Python: `values.rs::to_raw_table(py, obj)` reads a mapping or an object with `columns`
  (types by content). `model.rs` has `PyModel` with `from_dict`, `edit`, `recipe`, `save`.
  `ModelError::Data` becomes `DataError` (a subclass of `EngineError`, not of `ValueError`).
  `api::Model::definition()` gives the `Definition`; `Definition::raw_data(&DataTarget)`
  gives a table.
- Builder (`_builder_table.py`): `_VECTOR_COLUMNS` = `nx ny nz gx gy gz strike dip polarity`;
  `read_table`; `merge(model, own, groups)`; `_group_rows` (R8 in Python). `builder.py`:
  `RecipeBuilder.__init__(..., data=...)`, `_read_own`, `to_dict`.
- v1 `ProcessInputData.contact_orientations` multiplies `nx ny nz` by `polarity` and keeps
  the `polarity` column; `ProcessInputData.data` holds these rows.
- **Rows with two vector sets**: no version 2 golden case has one. A scan of all 36
  `tests/model_golden/cases/*/data.csv` and of the 8 table fixtures with old columns found 0
  rows with two of {normal, gradient, tangent, strike and dip}, 0 partial vectors and 0 rows
  with a strike and dip and a vector. So the split path needs no golden test; unit tests
  cover it (D3, D4). Other facts of the scan: 14 cases have rows with both `val` and a
  vector (rule R8 splits them today, no change); `ex_advanced_1_map_foliation`,
  `_processor` and `_with_faults` each have 2 rows with `polarity` 0, and each of these rows
  has a zero vector; no other `polarity` value is not 1; 5 cases have strike and dip rows
  (`ex_fold_1_folded_foliation`, `ex_fold_1_foliation`, `ex_fold_3_p2_fold`, and in
  `packages/loop_model_core/tests/data/folds` also `faulted_fold` with 2225 rows).
- All 36 golden recipes, the 26 recipes in `tests/native/data` and
  `tests/unit/modelling/data/recipe_v1/*` are version 2 or v1. They do not change
  (FR-016); the tests convert them at run time (`tests/common/v3.rs::v3_recipe`, which
  hashes `convert.rs`).
- Names that are free (`git grep -w`): `vector_type`, `VectorType`, `check_vector_table`,
  `check_column_names`, `import_orientations`, `export_orientations`, `add_normals`,
  `add_gradients`, `add_tangents`, `vector_from_strike_dip`, `strike_dip_from_vector`,
  `ExportedTable`, `ImportReport`, `import_file`, `export_file`, `OrientationMode`,
  `from_raw_table`, `_check_table_columns`, `prepared_digests`, `vector_columns_timing`;
  files `src/orientation.rs`, `tests/vector_columns.rs`, `tests/native/test_vector_columns.py`.
  `vx` is used only as local variable names in Rust (`rows.rs:148`, `model/build.rs`).

## Technical context

- Rust edition and lints as in the workspace; `cargo test -p loop-model-core`,
  `cargo test -p loop-model-cli`. Python 3.9 target, numpy only in the builder.
- Python build for tests: `maturin develop --release` in `packages/loop_model_core_py`
  (`CARGO_TARGET_DIR=target/py`, `CONDA_PREFIX` unset, `VIRTUAL_ENV=.venv`), as in spec 028.

## Constitution check

| Rule | Result |
|---|---|
| `ROADMAP.md` is the architecture reference | Pass: S10 adds the decision "One vector column set (spec 033)" (FR-021). |
| Independently testable, reversible stages | Pass: S0 to S10, each with tests. The engine change (S1) is one module; a revert of S1 to S9 gives back the old columns. |
| Public `GeologicalModel` API is a hard boundary | Pass: no change under `LoopStructural/`. The v1 tables and the version 2 files do not change (FR-016). The `tests/unit` suite runs in S10. |
| QGIS plugin stays in its own repository | Pass: no change. |
| Specs under `specs/NNN-name/` | Pass. |
| Releases use release-please per package | Pass: no config change; minor release of the engine package (OP8). |
| `pytest` and `ruff check LoopStructural packages` pass before merge | Pass: S10 runs both, and `cargo test` of the two crates. |
| Numpy docstrings and type hints, py39 | Pass: the new builder methods and the `.pyi` entries have numpy docstrings and type hints. |

## Design decisions

### Stage order

| Stage | Content | Needs |
|---|---|---|
| S0 | Baselines on the base commit: SC-001 digests and SC-003 timing (D10) | - |
| S1 | Engine data table: columns, `VectorType`, `prepare_data`, load checks, save (D1, D2, D6) | S0 |
| S2 | Module `orientation`: import, export, SC-006 test (D3) | S1 |
| S3 | Converter (D4) | S2 |
| S4 | Command line options (D5) | S2 |
| S5 | Fixture and Rust test migration (D9) | S1, S3, S4 |
| S6 | Python bindings: `Model.import_orientations`, `Model.export_orientations`, `_check_table_columns`, `.pyi` (D6) | S2 |
| S7 | Builder: tables, setters, import (D7) | S6 |
| S8 | Python tests, SC-005 (D8) | S7 |
| S9 | v2 examples and READMEs (D9) | S7 |
| S10 | ROADMAP, SC-001, SC-003, SC-004 checks, final checks (D10) | all |

### D1. Internal translation in `prepare_data` (FR-001 to FR-004, FR-011; S1)

One translation point: `data::prepare_data`. It reads `vx vy vz` and `vector_type` and
writes each vector into the prepared columns of its type. The prepared layout (20 columns,
same names, same order) does not change. Reason: every reader of vectors reads
`PreparedData` (see "Facts"), so the solve sees the same numbers and SC-001 holds with no
change to the solve. The other way (new names in `PreparedData`) changes about 10 readers
and 36 fixtures for no gain (OP1).

`packages/loop_model_core/src/data.rs`:

```rust
/// The type of the vector of a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VectorType {
    /// The vector is the normal of the surface (`nx ny nz` before spec 033).
    Normal,
    /// The vector is parallel to the gradient (`gx gy gz` before spec 033).
    Gradient,
    /// The vector is in the surface (`tx ty tz` before spec 033).
    Tangent,
}

impl VectorType {
    /// The type of a text, in any letter case: `normal`, `gradient` or `tangent`.
    /// Other text gives `None`. No trim of spaces.
    pub fn parse(text: &str) -> Option<Self>;
    /// The name in lower case.
    pub fn name(self) -> &'static str;
    /// The three prepared columns of the type: `nx ny nz`, `gx gy gz` or `tx ty tz`.
    pub(crate) fn prepared_columns(self) -> [&'static str; 3];
}

/// The old vector columns of a version 2 table, by type.
pub const OLD_VECTOR_COLUMNS: [(VectorType, [&str; 3]); 3] = [
    (VectorType::Normal, ["nx", "ny", "nz"]),
    (VectorType::Gradient, ["gx", "gy", "gz"]),
    (VectorType::Tangent, ["tx", "ty", "tz"]),
];
/// The vector columns of a version 3 table.
pub const VECTOR_COLUMNS: [&str; 3] = ["vx", "vy", "vz"];
/// The column of the vector type.
pub const VECTOR_TYPE: &str = "vector_type";
/// The orientation columns that a version 3 table does not store.
pub const ANGLE_COLUMNS: [&str; 3] = ["strike", "dip", "polarity"];
```

- `NUMERIC` becomes `[&str; 14]`: `X Y Z vx vy vz w val coord interface l u pair_id
  thickness`. `strike`, `dip`, `polarity` and the nine old names leave it, so a read CSV
  types them as text (only the import reads them, D3).
- New `const PREPARED_COLUMNS: [&str; 20]` = the present 20 prepared names, in the present
  order; `PREPARED` is removed.
- New `pub(crate) fn vector_types(raw: &RawTable, rows: &[usize]) -> Result<Vec<VectorType>,
  ModelError>`: for each row of `rows`, the type of its `vector_type` cell. No column, a
  `Null` cell or an empty text gives `Normal`. An unknown value gives the FR-006 error of D2.
- `prepare_data` (signature unchanged):
  1. For each name of `PREPARED_COLUMNS`: `X Y Z w val coord interface l u pair_id` as today
     (`w` default 1 and NaN to 1; `coord` default 0); the nine vector columns start as NaN;
     `polarity` is `vec![1.0; rows.len()]`.
  2. If the table has any of `vx vy vz`: read them (`numbers`, absent column NaN) and the
     types. For each row `i` where any of the three is not NaN, copy the three values into
     `type.prepared_columns()` at `i`. No arithmetic: the values keep their bits.
  3. The strike and dip block is removed.
- The doc comment of `prepare_data` lists the new rule.
- Unit tables (FR-011) need no extra code: `observations::group_rows` calls
  `prepare_data` for each table.

### D2. Load checks (FR-005, FR-006, FR-007; S1)

`packages/loop_model_core/src/data.rs`:

```rust
/// Check the column names of a version 3 table.
///
/// The old vector columns (FR-007) and `strike`, `dip`, `polarity` (FR-005) give
/// `ModelError::Data` with `line` 1 and `column` = the first such name in table order.
pub fn check_column_names(names: &[String], file: &str) -> Result<(), ModelError>;

/// Check a version 3 table: `check_column_names`, then each row (FR-006).
pub fn check_vector_table(table: &RawTable, file: &str) -> Result<(), ModelError>;
```

The errors (all `ModelError::Data { file, line, column, reason }`; `line` of a row is
`row + 2`, as in `from_inline`):

| Case | `column` | `reason` |
|---|---|---|
| Old vector columns | first old name | `the columns <names> are version 2 columns: give the vector as vx, vy, vz with a vector_type column (normal, gradient or tangent), or convert the version 2 recipe with loop-model convert` |
| `strike`, `dip`, `polarity` | first such name | `the columns <names> are not stored in a version 3 table: the table stores each orientation as vx, vy, vz and vector_type; import them with Model.import_orientations, RecipeBuilder.import_orientations or loop-model convert --orientations import` |
| Unknown type | `vector_type` | `the vector type "<value>" is not known: use normal, gradient or tangent` |
| Partial vector | first empty component | `the row has <given> but no <empty>: give all three of vx, vy, vz` |
| Type and no vector | `vector_type` | `the row has the vector type "<value>" but no vx, vy, vz` |

`<names>` is the list of the found names in table order, joined with `, `. `<value>` of a
non-text cell is its CSV text (`Int` 3 gives `3`). A component is empty when it is NaN or
the column is absent. Old names come before angle names: a table with both gives the
FR-007 error.

`packages/loop_model_core/src/definition.rs`: `check_tables` calls
`check_vector_table(table, &file)` for every table in `tables` (model, unit, basement,
feature), before `check_model_table`. The `file` text: the resolved path for a reference,
else `inline data`. The model table keeps its present `file` rule.

### D3. Module `orientation`: import and export (FR-017 to FR-020, SC-006; S2)

New file `packages/loop_model_core/src/orientation.rs`, `pub mod orientation;` in
`lib.rs`.

```rust
/// The unit vector of a strike and a dip in degrees. The rule of `prepare_data` before
/// spec 033: `v = [sin d cos s, -sin d sin s, cos d]`, each component divided by |v|.
pub fn vector_from_strike_dip(strike: f64, dip: f64) -> [f64; 3];

/// The strike and the dip in degrees of a vector: dip = acos(vz / |v|) (clamped to
/// [-1, 1]), strike = atan2(-vy, vx) in [0, 360). A zero or NaN vector gives (NaN, NaN).
/// It is the inverse of `vector_from_strike_dip` for dip in (0, 180).
pub fn strike_dip_from_vector(v: [f64; 3]) -> (f64, f64);

/// The result of an import.
pub struct ImportReport {
    /// The table with `vx vy vz` and `vector_type`.
    pub table: RawTable,
    /// The number of input rows that had two or more vector sets.
    pub split_rows: usize,
    /// The number of output rows that the polarity flipped.
    pub flipped_rows: usize,
    /// The number of rows that had a strike and a dip.
    pub strike_dip_rows: usize,
}

/// Import a table: old vector sets, strike and dip, and polarity become `vx vy vz` and
/// `vector_type`. `file` names the table in errors.
pub fn import_orientations(
    table: &RawTable,
    vector_type: VectorType,
    file: &str,
) -> Result<ImportReport, ModelError>;

/// The result of an export.
pub struct ExportedTable {
    /// The table with the columns `strike` and `dip` added at the end.
    pub table: RawTable,
    /// The number of tangent rows. Their strike and dip are empty.
    pub tangent_rows: usize,
}

/// Add `strike` and `dip` (degrees) from the vector of each `normal` and `gradient` row.
pub fn export_orientations(table: &RawTable, file: &str) -> Result<ExportedTable, ModelError>;

/// Import the CSV table `input` and write the CSV table `output`. Returns the notes.
pub fn import_file(input: &Path, output: &Path, vector_type: VectorType)
    -> Result<Vec<String>, ModelError>;

/// Export the CSV table `input` and write the CSV table `output`. Returns the notes.
pub fn export_file(input: &Path, output: &Path) -> Result<Vec<String>, ModelError>;
```

Import rule (one function for the converter, the command line, Python and the builder):

1. A cell is read as a number from a `Number` column, or from a `Value` cell: `Int`,
   `Float`, `Text` by `parse_number` (the missing tokens give NaN), `Null` NaN. A text that
   is not a number gives `ModelError::Data` that names the row and the column.
2. The sets of a row, in this order: `nx ny nz` (normal), `gx gy gz` (gradient), `tx ty tz`
   (tangent), `vx vy vz` (the type of its `vector_type` cell, default normal), and
   `strike dip` (the type of the argument). A set is present when any of its cells is not
   NaN. A partial `vx vy vz` or old set is copied as it is; the final check (step 6) gives
   the FR-006 error. A `strike` without a `dip` (or the reverse) gives an error that names
   the row: `the row has strike but no dip`.
3. A row with `strike dip` and any other set fails (FR-019): column `strike`, reason `the
   row has a vector and a strike and dip: give one orientation for each row`.
4. Polarity (FR-018, OP3): NaN or no column is 1; 0 and -1 are -1; 1 is 1; another value
   fails: column `polarity`, reason `the polarity <value> is not 1, -1 or 0`. The strike and
   dip vector is `component / length * sign` (the old order of operations, so the bits are
   the same). A given vector is `component * sign`. The polarity applies to each set of the
   row.
5. Output rows: a row with 0 or 1 set gives one row. A row with 2 or more sets gives one
   row for each set, in the order of step 2, next to each other; all other cells are
   copied (FR-010). Output columns: the input columns without `nx ny nz gx gy gz tx ty tz
   strike dip polarity`, in their order; then `vx vy vz` (`Number`) and `vector_type`
   (`Value`) where the input had them, else appended in this order. `vector_type` is the
   type name for each row with a vector, and `Null` for other rows. A row with a given
   `vector_type` keeps its cell text.
6. `check_vector_table(&out, file)` runs on the result.

Export rule: `check_vector_table` first. For each row with a vector: `normal` and
`gradient` give `strike_dip_from_vector`; `tangent` gives NaN and counts in
`tangent_rows`. Rows with no vector give NaN. The angles only: the length of a normal is not
in the export (story 5, scenario 5).

`import_file` and `export_file` read with `data::read_csv` and write with
`save::write_csv` (made `pub(crate)`), to `<output>.tmp-<pid>` then a rename. Notes of
`import_file`: `imported <n> strike and dip rows as <type>` (n > 0), `split <n> rows with
two or more vector sets into one row for each set` (n > 0), `applied a polarity of -1 to
<n> rows` (n > 0). Note of `export_file`: `<n> tangent rows have no strike and dip` (n >
0).

### D4. Converter (FR-008, FR-009, FR-010; OP2; S3)

`packages/loop_model_core/src/convert.rs`:

- New `fn vector_rows(rows: Vec<Vec<String>>, file: &str, notes: &mut Vec<String>) ->
  Result<Vec<Vec<String>>, String>`: makes a `RawTable` of `Value(Text)` columns from the
  header and the rows (a short row is filled with empty cells), calls
  `orientation::import_orientations(&table, VectorType::Gradient, file)`, and gives text rows
  back: a `Number` cell is `format!("{v:?}")` (NaN is empty), a `Text` cell is its text,
  `Null` is empty. Notes for the converter: `split <n> rows with two or more vector sets of
  <file> into one row for each set` (FR-010) and `applied the polarity of <file> to <n>
  rows with a vector; version 2 applied it only to strike and dip rows` (n counts the rows
  with an old vector set and a sign of -1). An error is `<file>: <ModelError text>`.
- `convert_table` (R8) calls `vector_rows` on the rows of `read_rows` first, then applies
  R8 to the result. `VECTOR_COLUMNS` (R8) becomes `["vx", "vy", "vz", "vector_type"]`.
  `UNSUPPORTED_COLUMNS` does not change. A group row with a tangent vector is an
  orientation row now (before, `tx` was not in the list, so the row was dropped; no golden
  case has one). The value row of a split keeps blanking the four vector columns.
- Feature tables: for each feature with a `data_source`, `convert` reads it with
  `read_rows`, calls `vector_rows`, writes it as a table of `Converted::tables`, and sets the
  feature `data_source` to a reference to that file. The file name: the file name of a
  reference source, or `<feature name>_data.csv` for an inline source. A name that is
  already in `Converted::tables` fails: `the table <name> of the feature <feature> has the
  name of another table: the converter does not support it`.
- The output has no old vector column and no `strike`, `dip`, `polarity` (FR-008, FR-009,
  story 3 scenario 4).
- OP2: a row with strike and dip and a vector fails the conversion with the import error.

### D5. Command line (FR-017, FR-020; OP6; S4)

`packages/loop_model_cli/src/args.rs`, `ConvertArgs` gets:

```rust
    /// Convert a CSV table: import strike, dip, polarity and old vector columns, or export
    /// strike and dip. IN and OUT are then CSV tables.
    #[arg(long, value_enum)]
    pub orientations: Option<OrientationMode>,
    /// The vector type of imported strike and dip rows.
    #[arg(long, value_enum, default_value_t = VectorTypeArg::Gradient)]
    pub vector_type: VectorTypeArg,
```

with `#[derive(Clone, Copy, Debug, ValueEnum)] pub enum OrientationMode { Import, Export }`
and `pub enum VectorTypeArg { Normal, Gradient, Tangent }` (maps to `VectorType`).

`packages/loop_model_cli/src/convert.rs::run`: with `orientations` set, it calls
`orientation::import_file` or `export_file`, prints `note: <text>` for each note and
`wrote: <OUT>`, and gives exit 0 (2 on an error, `error: <text>`). An explicit
`--vector-type` with `export`, or `--accept-differences` with `--orientations`, gives `error:
<option> is not used with --orientations <mode>` and exit 2 (clap
`ArgMatches::value_source` tells if `--vector-type` was given; the run function gets a
`vector_type_given: bool` from `lib.rs`). `packages/loop_model_cli/README.md` documents the
options.

### D6. Engine output tables and Python bindings (FR-012, FR-017, FR-020; OP5; S1, S6)

- `save.rs`: `NUMERIC` becomes `["w"]` (`[&str; 1]`). The saved inline and CSV tables are
  the loaded tables, which have only the new columns (D2), so `Model.save`,
  `Model.recipe` and the command line output need no other change.
- `packages/loop_model_core_py/src/values.rs`: new `pub fn from_raw_table<'py>(py:
  Python<'py>, table: &RawTable) -> PyResult<Bound<'py, PyDict>>`: column name to list;
  `Number` gives floats (NaN stays `float('nan')`), `Value` gives `None`, `bool`, `int`,
  `float`, `str`.
- `packages/loop_model_core_py/src/model.rs`, `#[pymethods] impl PyModel`:

```rust
    /// Import strike, dip, polarity and old vector columns of a table (FR-017).
    #[staticmethod]
    #[pyo3(signature = (table, *, vector_type="gradient"))]
    fn import_orientations<'py>(py: Python<'py>, table: &Bound<'py, PyAny>, vector_type: &str)
        -> PyResult<Bound<'py, PyDict>>;

    /// Export a table of the model with strike and dip (FR-020).
    #[pyo3(signature = (*, feature=None, unit=None))]
    fn export_orientations<'py>(&self, py: Python<'py>, feature: Option<String>,
        unit: Option<String>) -> PyResult<Bound<'py, PyDict>>;
```

  `import_orientations`: `values::to_raw_table`, `VectorType::parse` (else `ValueError:
  vector_type must be normal, gradient or tangent, not '<text>'`), then
  `orientation::import_orientations(&table, t, "imported table")`; errors through the
  present `ModelError` mapping (`DataError`). `export_orientations`: both arguments given is
  a `ValueError`; target `DataTarget::Model`, `Feature(name)` or `Unit(name)`; no table gives
  `RecipeError` (`ModelError::Recipe { path: "export_orientations", reason: "the model has no
  data table for <target>" }`); then `orientation::export_orientations(table, "<target>
  table")`; `tangent_rows > 0` gives `warnings.warn("<n> tangent rows have no strike and
  dip", UserWarning)`.
- `lib.rs`: new `#[pyfunction] fn _check_table_columns(names: Vec<String>) -> PyResult<()>`
  that calls `data::check_column_names(&names, "inline data")` and maps the error like the
  engine (`DataError`). The module adds it.
- `python/loop_model_core/loop_model_core.pyi`: the two `Model` methods with numpy
  docstrings, and `def _check_table_columns(names: list[str]) -> None: ...`.
  `python/loop_model_core/__init__.py` imports `_check_table_columns` (not in `__all__`).

### D7. Builder (FR-013, FR-014, FR-017; OP7; S7)

`_builder_table.py`:

- `_VECTOR_COLUMNS = ("vx", "vy", "vz", "vector_type")`: detection of a vector row and the
  cells that a value row blanks (R8). A group row with only a `vector_type` cell goes to the
  engine, which gives the FR-006 error.
- `read_table` calls `_check_table_columns(names)` after it reads the names (FR-013, the
  same `DataError` text as the load).
- `merge(model, own, groups, added=())`: new keyword `added: Sequence[_Columns]`; the
  setter tables are joined after `own`, in the call order, and are never dropped by own
  rows.

`builder.py`, `RecipeBuilder`:

```python
    @staticmethod
    def import_orientations(table: Table, *, vector_type: str = "gradient") -> dict[str, list]:
        """Return `Model.import_orientations(table, vector_type=vector_type)`."""

    def add_normals(self, feature: Ref, positions: ArrayLike, vectors: ArrayLike,
                    *, weights: ArrayLike | None = None) -> None: ...
    def add_gradients(self, feature: Ref, positions: ArrayLike, vectors: ArrayLike,
                      *, weights: ArrayLike | None = None) -> None: ...
    def add_tangents(self, feature: Ref, positions: ArrayLike, vectors: ArrayLike,
                     *, weights: ArrayLike | None = None) -> None: ...
```

- The three setters call `_add_vectors(method, feature, positions, vectors, weights,
  vector_type)`. Rules: `feature` by `_name_of`; the name must be a feature added before,
  else `ValueError("<method>: the feature '<name>' is not added")` (OP7). `positions` and
  `vectors`: `numpy.asarray(..., dtype=float)` with shape `(n, 3)`, else `ValueError("<method>:
  the argument '<arg>' must have the shape (n, 3), not <shape>")`; a different `n` gives
  `ValueError("<method>: 'positions' has <n> rows, but 'vectors' has <m>")`. `weights`:
  shape `(n,)`, else the same kind of error. Each call appends one `_Columns` with the
  columns `X Y Z feature_name vx vy vz vector_type` and `w` at the end when `weights` is
  given; `vector_type` is the type name in each row. The data is copied at the call.
- `to_dict` passes `added=self._vectors` to `merge`.
- The class docstring and the README of the package name the setters and the import.

### D8. Python tests (SC-002, SC-005; S8)

New `tests/native/test_vector_columns.py` (skips without the engine package, as the other
`tests/native` engine tests):

- Story 1: scenarios 1 to 6 with `Model.from_dict` and an inline table (no solve), and the
  prepared result through a one-feature build of `an_dipping_plane` in the new layout
  (scenario 7 is covered by the Rust SC-001 test).
- Story 2 and story 4 scenario 4: each error case, with `pytest.raises(DataError)` or
  `ValueError` and a check that the text names the row or the call (SC-002).
- Story 4: scenarios 1 to 3 and 5.
- `test_sc005_setters_equal_table[<case>]` for each of the 36 golden cases: read
  `data.csv`, import it with `Model.import_orientations`, add one `add_foliation(name)` for
  each `feature_name` (no units, so R8 does not apply), then (a) a builder with `data=` the
  full imported table sorted with the vector rows last, in (feature, type) order, and (b) a
  builder with `data=` the rows with no vector and one setter call for each (feature, type)
  in the same order, with `weights` when the table has `w`. `to_dict()` of (a) equals (b).
- Story 5: import and export with `Model`, and with the builder.

Changed Python tests (old columns to new): `tests/native/test_recipe_builder.py`,
`tests/native/test_recipe_builder_build.py`, `tests/native/test_engine_edits.py`,
`tests/native/test_engine_errors.py`, `tests/native/test_engine_timing.py`. The fixture
makers `tests/native/make_*_fixtures.py` write prepared data from v1 and do not change.

### D9. Fixtures, Rust tests, examples (FR-015; SC-004; S5, S9)

Version 3 table fixtures with old columns (8 files): migrate each with
`loop-model convert --orientations import <file> <file>.new` and a rename (OP4, D5). This
keeps the vector bits (the strike and dip vectors of `faulted_fold` and the two `folds`
strike and dip cases come from the same function as before):

- `packages/loop_model_core/tests/data/faulted_faults/an_crossing_faults/model_data.csv`
  (used by `recipe.v3.yaml`)
- `packages/loop_model_core/tests/data/faulted_faults/cutting_faults/model_data.csv`
- `packages/loop_model_core/tests/data/folds/an_fold/data.csv`
- `packages/loop_model_core/tests/data/folds/ex_fold_1_folded_foliation/data.csv`
- `packages/loop_model_core/tests/data/folds/ex_fold_2_refolded_folds/data.csv`
- `packages/loop_model_core/tests/data/folds/ex_fold_3_p2_fold/data.csv`
- `packages/loop_model_core/tests/data/folds/faulted_fold/model_data.csv`
- `packages/loop_model_core_py/tests_data/an_fault_throw/data.csv`

Not changed (version 2, v1 or prepared data): `tests/model_golden/cases/*` (36 cases, 37
files), `tests/native/data/*` (23 files), `tests/unit/modelling/data/recipe_v1/*` (4
files), `packages/loop_model_core/tests/data/onlap_domain/*` and the `recipe.yaml` (v2)
files of `faulted_faults`, `packages/loop_model_core/tests/data/recipe_model/*.json` (36,
prepared data), `.../instructions/*.json` and `.../mesh_faults/*.json` (instruction
fixtures).

Rust tests with inline version 3 tables with old columns, or with prepared data tests of
`prepare_data` (candidates by `git grep`; a task changes only the version 3 tables and the
`prepare_data` input tables, never the prepared data expectations):

- In `src`: `data.rs` (tests), `definition.rs` (test at line 475), `history/resolve.rs`
  (test at line 2207), `instructions/fold.rs` (tests at lines 1405 and 1594),
  `instructions/fault.rs` (test at line 1132), `observations.rs` (test helper `table` at
  line 989), `convert.rs` (tests, if any).
- In `packages/loop_model_core/tests` (32 files): `data_prepare.rs` (the strike and dip tests
  move to `orientation` tests; `prepared_data_equals_python` stays), `instructions.rs`,
  `update_mesh_fault.rs`, `instructions_fault.rs`, `data_read.rs`, `update_fault.rs`,
  `update_faulted_fault.rs`, `regions.rs`, `update_domain_fault.rs`, `fold_build.rs`,
  `update_splay_fault.rs`, `domain_fault.rs`, `update_abutting_fault.rs`,
  `surfaces_model.rs`, `observations.rs`, `convert_v2.rs`, `update_fold.rs`,
  `history_displaces.rs`, `edit.rs`, `unconformity.rs`, `update_foliation.rs`,
  `solved_fields.rs`, `save.rs`, `history_edit.rs`, `engine_progress.rs`,
  `history_relations.rs`, `instructions_settings.rs`, `instructions_faulted_fault.rs`,
  `impact.rs`, `history_domain.rs`, `golden_pli.rs`, `fold_history.rs`.
- `packages/loop_model_cli/tests/cli.rs`: new tests for D5.

v2 examples (11 files with old columns or text about them):
`examples/v2/1_basic/plot_1_data_preparation.py` (text only),
`plot_2_surface_modelling.py`, `plot_3_model_visualisation.py`,
`plot_4_multiple_groups.py`, `plot_5_using_stratigraphic_column.py`,
`plot_6_unconformities_and_faults.py`, `plot_7_fault_parameters.py`,
`plot_9_unconformity_stack_performance.py`, `examples/v2/3_fault/plot_2_fault_network.py`,
`plot_3_define_fault_displacement.py` (the table only; the `gx` keys of the displacement
profile stay), `examples/v2/4_advanced/plot_1_model_from_geological_map.py`. Rule: a table
that the example builds by hand uses `vx vy vz` (and `vector_type` where not normal); a v1
table goes through `RecipeBuilder.import_orientations(...)`. `ProcessInputData.data` has the
polarity applied already, so the example drops the `polarity` column before the import
(`processor.data.drop(columns="polarity")`). The vector values and the order of the rows do
not change, so the spec 031 SC-001 comparison of the twins still holds.
`packages/loop_model_core_py/README.md` (table at line 96) uses the new columns.

SC-004 check (S10): a Rust test `sc004_version_3_files_have_no_old_columns` in
`tests/vector_columns.rs` reads each `*.yaml`, `*.yml`, `*.json` file under `packages/` and
`tests/` with `version: 3`, and the CSV files that it references, and fails on an old
column name or `strike`, `dip`, `polarity` in a header or inline `columns`. For
`examples/v2`, the final task runs `git grep -n -w -E
'nx|ny|nz|gx|gy|gz|tx|ty|tz|strike|dip|polarity' -- examples/v2` and accepts only the
displacement profile keys and text about the import.

### D10. Baselines and measures (SC-001, SC-003; OP9, OP10; S0, S10)

- New `packages/loop_model_core/tests/vector_columns.rs`, test
  `sc001_prepared_data_is_unchanged`: for each case of `tests/model_golden/cases`,
  `v3_recipe(recipe.yaml)`, load (`solved_fields: false`), and for each feature of
  `definition().recipe()`, `prepared_data(feature)`. The digest: FNV-1a 64 over the row
  count and, for each column in order, the name and each value as bits after this change:
  NaN becomes `f64::NAN.to_bits()`, -0.0 becomes 0.0. With
  `LOOP_WRITE_DIGESTS=1` the test writes
  `packages/loop_model_core/tests/data/vector_columns/prepared_digests.json` (`{"<case>/<feature>":
  "<16 hex>"}`); else it compares. S0 writes the file on the base commit (the test uses only
  APIs that exist there) and commits it before S1.
- New `packages/loop_model_cli/examples/vector_columns_timing.rs`: `--layout old|new`,
  `--rows 1000000`. It writes one inline recipe (the box of `an_dipping_plane`, one
  foliation) with the rows as `X Y Z val feature_name` plus `gx gy gz` (old) or `vx vy vz
  vector_type` with `gradient` (new), random positions and unit vectors from a fixed seed
  (a small linear congruential generator; no new crate). It times
  `Model::from_recipe_str` (load only) 5 times and prints the median in seconds. S0 runs it
  with `--layout old --release` on the base commit and writes
  `benchmarks/vector_columns/baseline.json` (`{"rows": 1000000, "median_s": <x>, "commit":
  "<sha>", "machine": "<uname -sm>"}`). S10 runs `--layout new` on the same machine and
  records the ratio (pass: at most 1.10) in the pull request text.
- SC-006: `orientation.rs` test `sc006_import_export_round_trip`: 10 000 orientations from
  the same generator, strike in [0, 360), dip in [0.01, 90], polarity 1; import then export;
  each angle within 1e-9 degrees (strike compared on the circle).

### D11. ROADMAP (FR-021; S10)

`ROADMAP.md`, section "Decisions", new subsection after "Python recipe builder and gallery
v1 and v2 (spec 031)":

```markdown
### One vector column set in version 3 tables (spec 033)
Decision date: 2026-12-20 (spec 033).

- A version 3 table stores each orientation only as `vx vy vz` and `vector_type`
  (`normal`, `gradient`, `tangent`, any letter case; empty is `normal`). The model never
  stores `strike`, `dip` or `polarity`, so two forms of one orientation cannot disagree.
- The engine load rejects `nx ny nz gx gy gz tx ty tz`, `strike`, `dip` and `polarity`.
  Only the explicit import (`Model.import_orientations`, `RecipeBuilder.import_orientations`,
  `loop-model convert --orientations import`) and the version 2 converter read them. The
  import applies `polarity` to every orientation. The export adds strike and dip.
- The internal prepared columns of the solve keep their names; `prepare_data` is the one
  translation point.
- Release: minor release of the engine package (version 3 is not released).
```

Also a status log line: `**2026-12-20:** Spec 033 (specs/033-vector-type-column) on branch
feat/033-vector-type-column. Decision: see "One vector column set in version 3 tables (spec
033)".`

## Components and files

**Engine data table** (S1)
- `packages/loop_model_core/src/data.rs` (D1, D2, unit tests of the checks and of
  `prepare_data`)
- `packages/loop_model_core/src/definition.rs` (`check_tables`; test table at line 475)
- `packages/loop_model_core/src/save.rs` (`NUMERIC`; `write_csv` to `pub(crate)`)

**Orientation module** (S2)
- `packages/loop_model_core/src/orientation.rs` (new; D3; tests incl. SC-006)
- `packages/loop_model_core/src/lib.rs` (`pub mod orientation;`)

**Converter** (S3)
- `packages/loop_model_core/src/convert.rs` (D4)
- `packages/loop_model_core/tests/convert_v2.rs` (new columns; split, polarity, feature
  table, OP2 error tests)

**Command line** (S4)
- `packages/loop_model_cli/src/args.rs`, `packages/loop_model_cli/src/convert.rs`,
  `packages/loop_model_cli/src/lib.rs` (D5)
- `packages/loop_model_cli/tests/cli.rs` (import, export, usage errors)
- `packages/loop_model_cli/README.md`

**Fixtures and Rust tests** (S5)
- The 8 table fixtures of D9.
- `packages/loop_model_core/src/history/resolve.rs`, `src/instructions/fold.rs`,
  `src/instructions/fault.rs`, `src/observations.rs` (test tables only).
- The files in `packages/loop_model_core/tests` of D9, but `convert_v2.rs` (S3).

**Python bindings** (S6)
- `packages/loop_model_core_py/src/model.rs`, `src/values.rs`, `src/lib.rs` (D6)
- `packages/loop_model_core_py/python/loop_model_core/loop_model_core.pyi`
- `packages/loop_model_core_py/python/loop_model_core/__init__.py`

**Builder** (S7)
- `packages/loop_model_core_py/python/loop_model_core/_builder_table.py`
- `packages/loop_model_core_py/python/loop_model_core/builder.py`
- `packages/loop_model_core_py/README.md`

**Python tests** (S8)
- `tests/native/test_vector_columns.py` (new)
- `tests/native/test_recipe_builder.py`, `tests/native/test_recipe_builder_build.py`,
  `tests/native/test_engine_edits.py`, `tests/native/test_engine_errors.py`,
  `tests/native/test_engine_timing.py`

**v2 examples** (S9)
- The 11 files in `examples/v2` of D9.

**Baselines and checks** (S0, S10)
- `packages/loop_model_core/tests/vector_columns.rs` (new; SC-001, SC-004)
- `packages/loop_model_core/tests/data/vector_columns/prepared_digests.json` (new, S0)
- `packages/loop_model_cli/examples/vector_columns_timing.rs` (new)
- `benchmarks/vector_columns/baseline.json` (new, S0)
- `ROADMAP.md` (D11)

## Test strategy

- Rust unit tests: `data.rs` (each check of D2, `VectorType::parse` cases incl.
  `Gradient` and `GRADIENT`, routing of `prepare_data`, a table with no `vector_type`
  column), `orientation.rs` (import of each set, split order, polarity 1/-1/0/empty/2,
  FR-019, partial strike and dip, export with tangent rows and zero vectors, SC-006).
- Rust integration: `convert_v2.rs` (story 3), `vector_columns.rs` (SC-001, SC-004), the
  migrated tests, `cli.rs` (D5).
- Python: `tests/native/test_vector_columns.py` (stories 1, 2, 4, 5; SC-002; SC-005) and the
  changed tests.
- Golden suite: the present golden tests (tolerance of spec 008) run as before through the
  converter; no golden reference changes.
- Final (S10): `cargo test -p loop-model-core -p loop-model-cli`, `maturin develop
  --release`, `pytest`, `ruff check LoopStructural packages`, the SC-003 run, the SC-004
  grep.

## Requirement coverage

| Item | Covered by |
|---|---|
| FR-001 | D1 (`NUMERIC`, `prepare_data`); `data.rs` tests |
| FR-002 | D1 `VectorType::parse` (any case); D2 unknown value error |
| FR-003 | D1 `vector_types` (no column, `Null`, empty text) |
| FR-004 | D1 routing into the old prepared columns; D10 SC-001 digests |
| FR-005 | D2 `check_column_names` (angle columns); D3 import |
| FR-006 | D2 row checks |
| FR-007 | D2 `check_column_names` (old columns), in `check_tables` for all tables and edits |
| FR-008 | D4 `vector_rows` and R8 columns; `convert_v2.rs` |
| FR-009 | D3 strike and dip rule and polarity; D4 type `gradient` |
| FR-010 | D3 step 5; D4 note |
| FR-011 | D2 checks of unit tables; D1 through `group_rows` |
| FR-012 | D6 (`save.rs` `NUMERIC`, loaded tables only), D4 converter output, D5 output tables; OP1 (prepared rows and evaluate output stay) |
| FR-013 | D7 `read_table` with `_check_table_columns`; D6 |
| FR-014 | D7 setters; D8 tests |
| FR-015 | D9 fixtures, Rust tests, examples |
| FR-016 | No change under `LoopStructural/` and to the version 2 files (D9 "Not changed"); S10 `pytest` |
| FR-017 | D3 import; D5 `--orientations import`; D6 `Model.import_orientations`; D7 `RecipeBuilder.import_orientations`; OP4 |
| FR-018 | D3 step 4; D4 note |
| FR-019 | D3 step 3; OP2 for the converter |
| FR-020 | D3 export; D5 `--orientations export`; D6 `Model.export_orientations` |
| FR-021 | D11 |
| SC-001 | D10 `sc001_prepared_data_is_unchanged` (digests of S0); present golden tests; OP10 |
| SC-002 | D8 error tests; D2 and D3 unit tests |
| SC-003 | D10 timing example and baseline; OP9 |
| SC-004 | D9 `sc004_version_3_files_have_no_old_columns` and the `examples/v2` grep |
| SC-005 | D8 `test_sc005_setters_equal_table` |
| SC-006 | D10 `sc006_import_export_round_trip` |

Gaps:

- FR-012 is covered for the tables that the engine gives or saves. The internal prepared
  rows (`api::Model::constraints`) and the evaluate output keep their names (OP1). A cascade
  changes the words of FR-012.
- FR-017 and the spec text "only the converter reads the old columns": the import reads
  them too (OP4). A cascade changes the "Decisions" and FR-017.
- SC-001 for a split row: no golden case has one, so only unit tests cover it.
- SC-003 depends on a baseline measured on the base commit on the same machine (OP9); CI
  does not run it.

## Cascade

- Spec 033: FR-012 words (OP1), FR-017 and "Decisions" (OP4), story 3 scenario 5 and
  story 5 scenario 2 (the converter uses the import rule, OP2).
- Spec 031 (`plan.md` D7, Handover): the builder table columns are `vx vy vz
  vector_type`; new setters and `import_orientations`.
- Specs 016, 020, 028 stay records (spec 033 decision).

## Handover

- Rust: `loop_model_core::data::{VectorType, check_column_names, check_vector_table,
  VECTOR_COLUMNS, VECTOR_TYPE, OLD_VECTOR_COLUMNS, ANGLE_COLUMNS}`;
  `loop_model_core::orientation::{vector_from_strike_dip, strike_dip_from_vector,
  import_orientations, export_orientations, import_file, export_file, ImportReport,
  ExportedTable}`.
- The prepared columns of the solve keep their names; `prepare_data` is the only place
  that reads `vx vy vz` and `vector_type`.
- Command line: `loop-model convert --orientations import|export [--vector-type T] IN OUT`.
- Python: `Model.import_orientations(table, *, vector_type="gradient")`,
  `Model.export_orientations(*, feature=None, unit=None)`,
  `RecipeBuilder.import_orientations`, `RecipeBuilder.add_normals`, `add_gradients`,
  `add_tangents`.
- Errors: `DataError` with the texts of D2 and D3.
