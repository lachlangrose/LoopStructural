# Tasks: One vector column set with a vector type

**Input**: `specs/033-vector-type-column/` (`spec.md`, `plan.md`)
**Prerequisites**: `plan.md` (required), `spec.md`, spec 031 built (branch `feat/031-python-recipe-builder`, commit `c7f5d451`, pull request #29, not merged)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Orchestrator notes

- Run this file with the spec-orchestrator skill. It has the rules for the
  worktree, the sub agents, the checks and the commits.
- Waves: 9. Tiers: [S] = simple model, [M] = standard model.
- Do not start a task with "Blocked by".
- Build branch: `feat/033-vector-type-column`, made from the tip of
  `feat/031-python-recipe-builder` (commit `c7f5d451`), or from `loopstructural2` if pull
  request #29 merges first. Worktree `/Users/lgrose/dev/LoopStructural-rs-033`.
- Open points: OP1 to OP10 take the recommended defaults (`plan.md` "Answers"). No task is
  blocked.
- Wave 1 (T001, T002) runs on the base commit, before any engine change. Commit the
  wave-1 results (`prepared_digests.json`, `baseline.json`) before wave 2 starts. T002 has
  no `[P]`: run it after T001, when no other cargo, rustc or pytest process runs on the
  machine (also from other worktrees).
- Build commands: Rust from the package folder (`packages/loop_model_core`,
  `packages/loop_model_cli`): `cargo test --release ...`. Run one cargo or maturin command
  at a time. Python from the repository root: `.venv/bin/python -m pytest <files>`, `ruff
  check LoopStructural packages`, `black --check <files>`.
- Python extension: before a Python test after a Rust change, build the engine package
  again: `cd packages/loop_model_core_py && env -u CONDA_PREFIX
  VIRTUAL_ENV=$PWD/../../.venv PATH=$PWD/../../.venv/bin:$PATH
  CARGO_TARGET_DIR=$PWD/../../target/py maturin develop --release`.
- Between wave 3 and wave 7 many Rust tests fail: the engine rejects the old columns
  (T004, T005) before the converter, the fixtures and the tests change (T011, T016 to T020).
  Each task checks only the tests in its `Done when`.
- Hot files (chains): `packages/loop_model_core/src/data.rs` (T003, T004);
  `packages/loop_model_core/src/orientation.rs` (T006, T007);
  `packages/loop_model_core/tests/vector_columns.rs` (T001, T024).
- Commits: `feat(engine): ...` (no `!`; minor release, OP8). No change to
  `.release-please-config.json`. No change under `LoopStructural/` (constitution).
- Long runs: `golden_slow`, `example_gallery` and the timing runs take many minutes. Run
  them in the background.

## Phase 1: Setup (baselines on the base commit)

- [x] T001 [Setup] [M] Write the SC-001 digest test and record the digests on the base commit (S0, D10, OP10).
  - Files: `packages/loop_model_core/tests/vector_columns.rs`, `packages/loop_model_core/tests/data/vector_columns/prepared_digests.json`
  - Needs: none
  - Wave: 1
  - Done when: on the base commit, `LOOP_WRITE_DIGESTS=1 cargo test --release --test
    vector_columns sc001_prepared_data_is_unchanged` writes `prepared_digests.json` (one key
    for each feature of each of the 36 golden cases), and the same command with no
    `LOOP_WRITE_DIGESTS` passes.
  - Context: Test `sc001_prepared_data_is_unchanged`. Use `mod common;` and
    `common::v3::v3_recipe(&path)` for each `tests/model_golden/cases/*/recipe.yaml` (copy the
    case list and the load of `golden_cases()` in `tests/convert_v2.rs`). Load with
    `Model::from_recipe_file` and `LoadOptions { solved_fields: false, .. }`; for each
    feature of `model.definition().recipe()`, `model.definition().prepared_data(feature)`
    (`PreparedData { rows, columns: Vec<(&str, Vec<f64>)> }`). Digest: FNV-1a 64 over the
    row count (u64 LE bytes), then for each column in order its name bytes and each value
    as `f64::to_bits` LE bytes, where NaN is `f64::NAN.to_bits()` and -0.0 is 0.0. Key
    `"<case>/<feature>"`, value 16 lower-case hex digits; write a sorted JSON object with
    `serde_json` (pretty). Without the variable: read the file, compare each key, list each
    difference in the failure text. Use only APIs that exist on the base commit. Do not
    change engine code.

- [x] T002 [Setup] [M] Write the timing example and record the SC-003 baseline on the base commit (S0, D10, OP9).
  - Files: `packages/loop_model_cli/examples/vector_columns_timing.rs`, `benchmarks/vector_columns/baseline.json`
  - Needs: none
  - Wave: 1
  - Done when: `cargo run --release --example vector_columns_timing -- --layout old --rows
    1000000` (in `packages/loop_model_cli`, on the base commit) prints a median, and
    `benchmarks/vector_columns/baseline.json` holds it.
  - Context: Arguments `--layout old|new` and `--rows <n>` (default 1000000); parse
    `std::env::args` by hand (no new crate). The example writes one inline JSON recipe text,
    version 3, with the box of `tests/model_golden/cases/an_dipping_plane/recipe.yaml` and
    one foliation `s`, and a model table with the columns `X Y Z val feature_name` plus `gx
    gy gz` (old) or `vx vy vz vector_type` with `gradient` (new). Positions in the box and
    unit vectors from a fixed seed with a small linear congruential generator. It times
    `Model::from_recipe_str` (load only, `LoadOptions { solved_fields: false, .. }`) 5 times
    and prints `median_s=<x>`. Timing rule: first check that no other cargo, rustc or pytest
    process runs on the machine (`pgrep -fl 'cargo|rustc|pytest'`, other worktrees too);
    wait until it is quiet. Median of 5. Run in the background. Write `{"rows": 1000000,
    "median_s": <x>, "commit": "<git rev-parse HEAD>", "machine": "<uname -sm>"}`. Do not
    change engine code.

## Phase 2: Foundation

- [x] T003 [P] [Found] [M] Add the types, constants and check stubs to `data.rs`, with unit tests that fail (D1, D2; FR-001 to FR-007, FR-011).
  - Files: `packages/loop_model_core/src/data.rs`
  - Needs: T001, T002
  - Wave: 2
  - Done when: `cargo test --release --lib data::` compiles, and the new tests fail (the
    stubs return `Ok` and `prepare_data` is not changed). Record the failing test names.
  - Context: Add exactly the items of plan D1: `enum VectorType { Normal, Gradient,
    Tangent }` with `parse` (any letter case, no trim; else `None`), `name`,
    `prepared_columns`; `OLD_VECTOR_COLUMNS`, `VECTOR_COLUMNS`, `VECTOR_TYPE`,
    `ANGLE_COLUMNS`; `pub(crate) fn vector_types(raw: &RawTable, rows: &[usize]) ->
    Result<Vec<VectorType>, ModelError>`; `pub fn check_column_names(names: &[String], file:
    &str) -> Result<(), ModelError>`; `pub fn check_vector_table(table: &RawTable, file:
    &str) -> Result<(), ModelError>`. Implement `parse`, `name` and `prepared_columns` now;
    the three functions are stubs. Tests: `parse` of `normal`, `Gradient`, `GRADIENT`,
    `tangent`, ` normal` (None), `x` (None); each error row of the D2 table (exact
    `column`, `reason` and `line` = row + 2); old names before angle names; `prepare_data`
    of `vx vy vz` rows of each type into `nx..`, `gx..`, `tx..` with the same bits; no
    `vector_type` column gives normal; a `Null` and an empty text give normal; `polarity`
    column of the result is all 1.0.

- [x] T004 [Found] [M] Implement `prepare_data` routing and the load checks in `data.rs` (D1, D2; FR-001 to FR-007).
  - Files: `packages/loop_model_core/src/data.rs`
  - Needs: T003
  - Wave: 3
  - Done when: `cargo test --release --lib data::` passes (the tests of T003 fail before).
  - Context: `NUMERIC` becomes `[&str; 14]` = `X Y Z vx vy vz w val coord interface l u
    pair_id thickness`. New `const PREPARED_COLUMNS: [&str; 20]` = the present 20 prepared
    names in the present order; remove `PREPARED`. `prepare_data` (signature unchanged):
    `X Y Z w val coord interface l u pair_id` as today (`w` default 1, NaN to 1; `coord`
    default 0); the nine vector columns start NaN; `polarity` = `vec![1.0; rows.len()]`. If
    the table has any of `vx vy vz`: for each row with a component that is not NaN, copy the
    three values into `type.prepared_columns()` (no arithmetic). Remove the strike and dip
    block. Update the doc comment. Checks: the five errors of plan D2 (`ModelError::Data {
    file, line, column, reason }`, exact reason texts in plan D2), `<names>` joined with `,
    `, non-text `<value>` as CSV text (`Int` 3 is `3`), a component is empty when NaN or the
    column is absent. Strike and dip tests of `tests/data_prepare.rs` fail now; T018 moves
    them.

- [x] T005 [P] [Found] [M] Call `check_vector_table` for every table and change the saved numeric columns (D2, D6; FR-007, FR-011, FR-012).
  - Files: `packages/loop_model_core/src/definition.rs`, `packages/loop_model_core/src/save.rs`
  - Needs: T003
  - Wave: 3
  - Done when: `cargo check --release --all-targets` passes and `cargo test --release --lib
    save::` passes. The changed `definition.rs` test passes after T004; T007 runs it.
  - Context: `definition.rs::check_tables` calls `data::check_vector_table(table, &file)`
    for each table in `tables` (model, unit, basement, feature), before
    `check_model_table`. `file`: the resolved path for a reference, else `inline data`; the
    model table keeps its present `file` rule. `api.rs` calls `Definition::check_data` after
    an edit, so edits are checked too (no change in `api.rs`). The test table near line 475
    of `definition.rs`: change `nx ny nz`/`gx gy gz` to `vx vy vz` (+ `vector_type` when not
    normal), same values. `save.rs`: `NUMERIC` becomes `["w"]` (`[&str; 1]`); make
    `write_csv` `pub(crate)` (T007 uses it).

- [x] T006 [P] [Found] [M] Add the `orientation` module with stubs and its unit tests that fail (D3, D10; FR-017 to FR-020, SC-006).
  - Files: `packages/loop_model_core/src/orientation.rs`, `packages/loop_model_core/src/lib.rs`
  - Needs: T003
  - Wave: 3
  - Done when: `cargo test --release --lib orientation::` compiles and the tests fail on the
    stubs (`todo!()` bodies). Record the failing test names.
  - Context: `pub mod orientation;` in `lib.rs` (next to `pub mod data;`, same feature
    gate). Items and doc comments exactly as plan D3: `vector_from_strike_dip`,
    `strike_dip_from_vector`, `ImportReport { table, split_rows, flipped_rows,
    strike_dip_rows }`, `import_orientations(table, vector_type, file)`, `ExportedTable {
    table, tangent_rows }`, `export_orientations`, `import_file`, `export_file`. Tests: each
    old set to `vx vy vz` with its type; a `vx` row keeps its `vector_type` text; split
    order normal, gradient, tangent, vx, strike-dip with other cells copied; polarity 1, -1,
    0 (= -1), empty (= 1), 2 (error `the polarity 2 is not 1, -1 or 0`); FR-019 (column
    `strike`); `strike` without `dip`; text that is not a number; output column order;
    export of normal, gradient, tangent (NaN, counted), zero vector (NaN); the notes of
    `import_file`/`export_file` (use `tempfile`); `sc006_import_export_round_trip`: 10 000
    angles from a fixed LCG, strike [0, 360), dip [0.01, 90], within 1e-9 degrees (strike on
    the circle).

- [x] T007 [Found] [M] Implement the import and the export in `orientation.rs` (D3; FR-017 to FR-020, SC-006).
  - Files: `packages/loop_model_core/src/orientation.rs`
  - Needs: T004, T005, T006
  - Wave: 4
  - Done when: `cargo test --release --lib orientation:: definition:: data::` passes (the
    `orientation` tests fail before).
  - Context: Follow the import rule steps 1 to 6 and the export rule of plan D3 exactly.
    Strike and dip vector: `[sin d cos s, -sin d sin s, cos d]` (degrees), each component
    `/ length * sign` in this order (the bits of the old `prepare_data`). A given vector is
    `component * sign`. Step 6 calls `data::check_vector_table(&out, file)`. Export:
    `dip = acos(clamp(vz/|v|, -1, 1))`, `strike = atan2(-vy, vx)` in [0, 360); zero or NaN
    vector gives NaN; tangent rows NaN and counted; `strike`, `dip` appended as `Number`
    columns. `import_file`/`export_file`: `data::read_csv`, `save::write_csv` to
    `<output>.tmp-<pid>`, then rename. Note texts in plan D3 (only when n > 0).

- [x] T008 [P] [Found] [M] Change the test tables in engine source modules to the new columns (D9; FR-015).
  - Files: `packages/loop_model_core/src/history/resolve.rs`, `packages/loop_model_core/src/instructions/fold.rs`, `packages/loop_model_core/src/instructions/fault.rs`, `packages/loop_model_core/src/observations.rs`, `packages/loop_model_core/src/test_v3.rs`
  - Needs: T004, T007
  - Wave: 5
  - Done when: `cargo test --release --lib history::resolve:: instructions::fold::
    instructions::fault:: observations::` passes.
  - Context: Change only test code: version 3 input tables and `prepare_data` input tables
    (resolve.rs test near line 2207, fold.rs tests near lines 1405 and 1594, fault.rs test
    near line 1132, the `table` helper of observations.rs near line 989). `nx ny nz` ->
    `vx vy vz` (normal is the default), `gx gy gz` -> `vx vy vz` + `vector_type` `gradient`,
    `tx ty tz` -> `tangent`. A row with two sets becomes two rows. Never change the
    expected prepared data (`PreparedData` keeps the names `nx..tz`, OP1) and never change
    non-test code (`fault.rs` `infer_normal`, `push_row` read prepared names).
    Added in the run (2026-12-20): the test helper `src/test_v3.rs` (`fault_source`) gives
    the version 2 golden cases and the inline fixtures of `tests/data/instructions` to the
    engine with their old columns. These files must not change (FR-016), so the helper
    imports their tables with `orientation::import_orientations` (inline) and
    `orientation::import_file` (CSV, written to a temporary folder).

- [x] T009 [P] [Found] [M] Add the Python bindings `Model.import_orientations`, `Model.export_orientations` and `_check_table_columns` (D6; FR-012, FR-013, FR-017, FR-020; OP5).
  - Files: `packages/loop_model_core_py/src/model.rs`, `packages/loop_model_core_py/src/values.rs`, `packages/loop_model_core_py/src/lib.rs`, `packages/loop_model_core_py/python/loop_model_core/loop_model_core.pyi`, `packages/loop_model_core_py/python/loop_model_core/__init__.py`
  - Needs: T007
  - Wave: 5
  - Done when: after the `maturin develop --release` rebuild, `.venv/bin/python -c "import
    loop_model_core as m; t = m.Model.import_orientations({'X':[0.],'Y':[0.],'Z':[0.],
    'strike':[90.],'dip':[30.]}); print(t)"` prints `vx vy vz vector_type` columns with
    `gradient`, and `m._check_table_columns(['nx'])` raises `DataError`.
  - Context: Signatures exactly as plan D6. `values.rs`: `pub fn from_raw_table<'py>(py,
    table: &RawTable) -> PyResult<Bound<'py, PyDict>>` (`Number` -> floats with NaN; `Value`
    -> None, bool, int, float, str). `import_orientations` (static, `vector_type="gradient"`):
    `to_raw_table`, `VectorType::parse` else `ValueError("vector_type must be normal,
    gradient or tangent, not '<text>'")`, file `"imported table"`, errors by the present
    `ModelError` mapping (`DataError`). `export_orientations(*, feature=None, unit=None)`:
    both given -> `ValueError`; `DataTarget::Model`/`Feature`/`Unit` via
    `definition().raw_data(&target)`; none -> `ModelError::Recipe { path:
    "export_orientations", reason: "the model has no data table for <target>" }`;
    `tangent_rows > 0` -> `warnings.warn("<n> tangent rows have no strike and dip",
    UserWarning)`. `lib.rs`: `#[pyfunction] fn _check_table_columns(names: Vec<String>)`
    -> `data::check_column_names(&names, "inline data")`. `.pyi`: numpy docstrings, type
    hints. `__init__.py` imports `_check_table_columns` (not in `__all__`).

## Phase 3: User story 3 - The converter writes the new columns (P1)

- [x] T010 [P] [US3] [M] Test: the converter writes `vx vy vz` and `vector_type` (story 3; FR-008 to FR-010, FR-018, FR-019).
  - Files: `packages/loop_model_core/tests/convert_v2.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo test --release --test convert_v2` compiles and the new tests fail on
    the present converter. Record the failing test names.
  - Context: Change the present expectations from `nx..`/`gx..`/`strike dip polarity` to the
    new columns. New tests: an `nx` row -> `normal`, a `gx` row -> `gradient`, a `tx` row ->
    `tangent`; a strike and dip row -> `gradient` with the vector of `vector_from_strike_dip`
    times the polarity; a row with two sets -> two rows in the order normal, gradient,
    tangent, and the note `split <n> rows with two or more vector sets of <file> into one
    row for each set`; a `gx` row with polarity -1 -> the vector times -1 and the note
    `applied the polarity of <file> to <n> rows with a vector; version 2 applied it only to
    strike and dip rows`; a row with strike, dip and `gx` fails (OP2); a feature
    `data_source` table is converted and its reference points to the written file, an
    inline source gives `<feature name>_data.csv`; a group (R8) row with only a tangent is
    kept as an orientation row; the output has no `nx..tz`, `strike`, `dip`, `polarity`.

- [x] T011 [US3] [M] Convert the vector columns in the version 2 converter (D4; FR-008 to FR-010).
  - Files: `packages/loop_model_core/src/convert.rs`
  - Needs: T007, T010
  - Wave: 5
  - Done when: `cargo test --release --test convert_v2` and `cargo test --release --lib
    convert::` pass (T010 fails before).
  - Context: New `fn vector_rows(rows: Vec<Vec<String>>, file: &str, notes: &mut
    Vec<String>) -> Result<Vec<Vec<String>>, String>`: build a `RawTable` of `Value(Text)`
    columns (fill short rows with empty cells), call
    `orientation::import_orientations(&table, VectorType::Gradient, file)`, give text rows
    back (`Number` -> `format!("{v:?}")`, NaN empty; `Text` its text; `Null` empty). Error
    text `<file>: <ModelError text>`. `convert_table` calls `vector_rows` on the rows of
    `read_rows` first, then R8. `VECTOR_COLUMNS` (R8) = `["vx", "vy", "vz",
    "vector_type"]`; `UNSUPPORTED_COLUMNS` unchanged. Feature tables: read each feature
    `data_source` with `read_rows`, `vector_rows`, add it to `Converted::tables`, set the
    `data_source` to a reference; name = file name of a reference, or `<feature
    name>_data.csv` for inline; a name that is already used fails with `the table <name> of
    the feature <feature> has the name of another table: the converter does not support
    it`. `tests/common/v3.rs` hashes `convert.rs`, so converted test recipes are made
    again.

## Phase 4: User story 5 - Strike and dip as an import and an export (P2)

- [x] T012 [P] [US5] [M] Test: `loop-model convert --orientations import|export` (D5; FR-017, FR-020; OP6).
  - Files: `packages/loop_model_cli/tests/cli.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo test --release --test cli orientations` compiles and the new tests
    fail on the present command line. Record the failing test names.
  - Context: Tests run the binary as the present tests of `cli.rs` do, with CSV files in a
    `tempfile` folder. Import: a CSV with `X Y Z strike dip polarity` -> exit 0, the output
    has `vx vy vz vector_type` = `gradient`, no `strike dip polarity`; stdout has `note:
    imported 1 strike and dip rows as gradient` and `wrote: <OUT>`; `--vector-type normal`
    gives `normal`. Export: a CSV with `vx vy vz vector_type` -> `strike dip` columns added,
    a tangent row gives `note: 1 tangent rows have no strike and dip`. Usage errors (exit 2,
    stderr `error: <option> is not used with --orientations <mode>`): `--orientations
    export --vector-type normal`, `--orientations import --accept-differences`. A bad
    polarity value -> exit 2 with `error:`.

- [x] T013 [US5] [M] Add `--orientations` and `--vector-type` to `loop-model convert` (D5; FR-017, FR-020; OP6).
  - Files: `packages/loop_model_cli/src/args.rs`, `packages/loop_model_cli/src/convert.rs`, `packages/loop_model_cli/src/lib.rs`, `packages/loop_model_cli/README.md`
  - Needs: T007, T012
  - Wave: 5
  - Done when: `cargo test --release --test cli` passes in `packages/loop_model_cli` (T012
    fails before).
  - Context: `ConvertArgs` gets `#[arg(long, value_enum)] pub orientations:
    Option<OrientationMode>` and `#[arg(long, value_enum, default_value_t =
    VectorTypeArg::Gradient)] pub vector_type: VectorTypeArg`, with `#[derive(Clone, Copy,
    Debug, ValueEnum)] pub enum OrientationMode { Import, Export }` and `pub enum
    VectorTypeArg { Normal, Gradient, Tangent }` (maps to `VectorType`). Doc comments as plan
    D5. `lib.rs` uses `ArgMatches::value_source("vector_type")` to pass `vector_type_given:
    bool` to `convert::run`. With `orientations`: call `orientation::import_file` or
    `export_file`, print `note: <text>` for each note and `wrote: <OUT>`, exit 0; error ->
    `error: <text>`, exit 2. `--vector-type` given with `export`, or `--accept-differences`
    with `--orientations`: `error: <option> is not used with --orientations <mode>`, exit 2.
    README: document both options with one example each.

## Phase 5: User story 4 - Builder setter methods for each vector type (P2)

- [x] T014 [P] [US4] [M] Test: new columns, errors, setters, import and export in Python (D8; stories 1, 2, 4, 5; SC-002, SC-005).
  - Files: `tests/native/test_vector_columns.py`
  - Needs: T001
  - Wave: 2
  - Done when: `.venv/bin/python -m pytest tests/native/test_vector_columns.py` collects the
    tests and they fail (or error on the missing API) with the base engine. Record the
    result.
  - Context: `pytest.importorskip("loop_model_core")` as the other `tests/native` engine
    tests. Story 1 scenarios 1 to 6 with `Model.from_dict` and an inline table (no solve),
    and a one-feature build of `an_dipping_plane` in the new layout. Story 2 and story 4
    scenario 4: each error with `pytest.raises(DataError)` or `ValueError`, and a check that
    the text names the row or the call (SC-002; texts in plan D2, D3, D7). Story 4
    scenarios 1 to 3 and 5. `test_sc005_setters_equal_table[<case>]` for each of the 36
    `tests/model_golden/cases/*/data.csv` exactly as plan D8 (import with
    `Model.import_orientations`, one `add_foliation(name)` per `feature_name`, (a) full
    table with vector rows last in (feature, type) order vs (b) non-vector rows plus one
    setter call per (feature, type), `weights` when `w` exists; `to_dict()` equal). Story 5:
    import and export with `Model` (a `UserWarning` for tangent rows) and with the builder.
    numpy only, numpy docstrings, type hints.

- [x] T015 [US4] [M] Add the builder setters, `import_orientations` and the column check (D7; FR-013, FR-014, FR-017; OP7).
  - Files: `packages/loop_model_core_py/python/loop_model_core/_builder_table.py`, `packages/loop_model_core_py/python/loop_model_core/builder.py`, `packages/loop_model_core_py/README.md`
  - Needs: T009, T014
  - Wave: 6
  - Done when: after the `maturin develop --release` rebuild,
    `.venv/bin/python -m pytest tests/native/test_vector_columns.py` passes (it fails
    before), and `ruff check packages` and `black --check` of the two Python files pass.
  - Context: `_builder_table.py`: `_VECTOR_COLUMNS = ("vx", "vy", "vz", "vector_type")`;
    `read_table` calls `_check_table_columns(names)` after it reads the names;
    `merge(model, own, groups, added=())` joins `added: Sequence[_Columns]` after `own`, in
    call order, never dropped by own rows. `builder.py`: static `import_orientations(table,
    *, vector_type="gradient") -> dict[str, list]` returns `Model.import_orientations(...)`;
    `add_normals`, `add_gradients`, `add_tangents(feature, positions, vectors, *,
    weights=None) -> None` call `_add_vectors(method, feature, positions, vectors, weights,
    vector_type)`. Errors (`ValueError`, exact texts in plan D7): feature not added (OP7),
    shape not `(n, 3)`, row counts differ, `weights` not `(n,)`. Each call appends one
    `_Columns` `X Y Z feature_name vx vy vz vector_type` (+ `w` at the end when given), data
    copied. `to_dict` passes `added=self._vectors`. Class docstring and README name the
    setters and the import; README table near line 96 uses `vx vy vz`. py39, numpy only.

## Phase 6: User story 1 - Fixtures, tests and examples use the new columns (P1)

- [x] T016 [US1] [M] Migrate the 8 version 3 table fixtures with the command line import (D9; FR-015).
  - Files: `packages/loop_model_core/tests/data/faulted_faults/an_crossing_faults/model_data.csv`, `packages/loop_model_core/tests/data/faulted_faults/cutting_faults/model_data.csv`, `packages/loop_model_core/tests/data/folds/an_fold/data.csv`, `packages/loop_model_core/tests/data/folds/ex_fold_1_folded_foliation/data.csv`, `packages/loop_model_core/tests/data/folds/ex_fold_2_refolded_folds/data.csv`, `packages/loop_model_core/tests/data/folds/ex_fold_3_p2_fold/data.csv`, `packages/loop_model_core/tests/data/folds/faulted_fold/model_data.csv`, `packages/loop_model_core_py/tests_data/an_fault_throw/data.csv`
  - Needs: T013
  - Wave: 6
  - Done when: each of the 8 files has a header with no `nx ny nz gx gy gz tx ty tz strike
    dip polarity` and has `vx vy vz vector_type`, and the row count is the same as before
    plus the split rows that the notes report (expected 0).
  - Context: For each file: `cargo run --release -p loop-model-cli -- convert --orientations
    import <file> <file>.new` (default type `gradient` for strike and dip rows), check the
    `note:` lines, then `mv <file>.new <file>`. Do not edit a file by hand. This keeps the
    vector bits: strike and dip vectors come from the same function as before. Do not
    change the `recipe.yaml` (version 2) files, `tests/model_golden/cases/*`,
    `tests/native/data/*`, `tests/unit/modelling/data/recipe_v1/*`,
    `packages/loop_model_core/tests/data/onlap_domain/*` or
    `packages/loop_model_core/tests/data/recipe_model/*.json` (FR-016, plan D9 "Not
    changed").

- [x] T017 [P] [US1] [M] Migrate the fault integration tests to the new columns (D9; FR-015).
  - Files: `packages/loop_model_core/tests/update_mesh_fault.rs`, `packages/loop_model_core/tests/instructions_fault.rs`, `packages/loop_model_core/tests/update_fault.rs`, `packages/loop_model_core/tests/instructions_faulted_fault.rs`, `packages/loop_model_core/tests/update_faulted_fault.rs`, `packages/loop_model_core/tests/update_splay_fault.rs`, `packages/loop_model_core/tests/update_abutting_fault.rs`, `packages/loop_model_core/tests/update_domain_fault.rs`, `packages/loop_model_core/tests/domain_fault.rs`
  - Needs: T008, T011, T016
  - Wave: 7
  - Done when: `cargo test --release --test update_mesh_fault --test instructions_fault
    --test update_fault --test instructions_faulted_fault --test update_faulted_fault --test
    update_splay_fault --test update_abutting_fault --test update_domain_fault --test
    domain_fault` passes, but the known failure `update_fault
    gold_uncut_advanced_1_gives_the_reference_unit_ids` (not of this spec; record it).
  - Context: Change only version 3 tables (inline or written by the test) and
    `prepare_data` input tables: `nx ny nz` -> `vx vy vz` (normal is the default), `gx gy
    gz` -> `vx vy vz` + `vector_type` `gradient`, `tx ty tz` -> `tangent`; `strike dip
    polarity` -> the vector of `orientation::vector_from_strike_dip` times the polarity, as
    `gradient`. Never change the expected prepared data (`PreparedData` keeps `nx..tz`,
    OP1), the reference values or the tolerances. The fixtures are migrated (T016); version
    2 recipes go through `common::v3::v3_recipe`.

- [x] T018 [P] [US1] [M] Migrate the data, fold and instruction integration tests to the new columns (D9; FR-015).
  - Files: `packages/loop_model_core/tests/data_prepare.rs`, `packages/loop_model_core/tests/data_read.rs`, `packages/loop_model_core/tests/observations.rs`, `packages/loop_model_core/tests/fold_build.rs`, `packages/loop_model_core/tests/update_fold.rs`, `packages/loop_model_core/tests/fold_history.rs`, `packages/loop_model_core/tests/golden_pli.rs`, `packages/loop_model_core/tests/instructions.rs`, `packages/loop_model_core/tests/instructions_settings.rs`, `packages/loop_model_core/tests/golden_fold.rs`
  - Needs: T008, T011, T016
  - Wave: 7
  - Done when: `cargo test --release --test data_prepare --test data_read --test
    observations --test fold_build --test update_fold --test fold_history --test golden_pli
    --test instructions --test instructions_settings` passes.
  - Context: Same rules as T017 (version 3 and `prepare_data` input tables only; never the
    expected prepared data, references or tolerances). `data_prepare.rs`: remove the
    strike and dip tests (T006 covers them in `orientation.rs` tests); keep
    `prepared_data_equals_python` with no change to its expectations; add one test that an
    input table with `strike`, `dip` fails with the FR-005 error of plan D2. `data_read.rs`:
    `strike dip polarity` and the old names are now read as text, not numbers (`NUMERIC`
    of `data.rs`, D1). The fold fixtures are migrated (T016).

- [x] T019 [P] [US1] [M] Migrate the history, edit and save integration tests to the new columns (D9; FR-015).
  - Files: `packages/loop_model_core/tests/history_displaces.rs`, `packages/loop_model_core/tests/history_edit.rs`, `packages/loop_model_core/tests/history_relations.rs`, `packages/loop_model_core/tests/history_domain.rs`, `packages/loop_model_core/tests/edit.rs`, `packages/loop_model_core/tests/impact.rs`, `packages/loop_model_core/tests/engine_progress.rs`, `packages/loop_model_core/tests/save.rs`
  - Needs: T008, T011, T016
  - Wave: 7
  - Done when: `cargo test --release --test history_displaces --test history_edit --test
    history_relations --test history_domain --test edit --test impact --test
    engine_progress --test save` passes.
  - Context: Same rules as T017. `edit.rs`: an edit that adds old columns now fails with the
    FR-007 error (D2, `check_tables` runs after an edit); change the edits to the new
    columns, and add one test that an edit with `gx gy gz` fails with `column` `gx`.
    `save.rs`: the saved tables have only the new columns, and `NUMERIC` of `save.rs` is
    `["w"]` (D6).

- [x] T020 [P] [US1] [M] Migrate the region, surface and unconformity integration tests to the new columns (D9; FR-015).
  - Files: `packages/loop_model_core/tests/regions.rs`, `packages/loop_model_core/tests/surfaces_model.rs`, `packages/loop_model_core/tests/unconformity.rs`, `packages/loop_model_core/tests/update_foliation.rs`, `packages/loop_model_core/tests/solved_fields.rs`
  - Needs: T008, T011, T016
  - Wave: 7
  - Done when: `cargo test --release --test regions --test surfaces_model --test
    unconformity --test update_foliation --test solved_fields` passes.
  - Context: Same rules as T017 (version 3 and `prepare_data` input tables only:
    `nx ny nz` -> `vx vy vz`, `gx gy gz` -> `vx vy vz` + `gradient`, `tx ty tz` ->
    `tangent`; never the expected prepared data, references or tolerances). Unit tables
    (FR-011) use the same columns.

- [x] T021 [P] [US1] [M] Change the present Python tests to the new columns (D8; FR-013, FR-015).
  - Files: `tests/native/test_recipe_builder.py`, `tests/native/test_recipe_builder_build.py`, `tests/native/test_engine_edits.py`, `tests/native/test_engine_errors.py`, `tests/native/test_engine_timing.py`
  - Needs: T011, T015, T016
  - Wave: 7
  - Done when: after the `maturin develop --release` rebuild, `.venv/bin/python -m pytest
    tests/native/test_recipe_builder.py tests/native/test_engine_edits.py
    tests/native/test_engine_errors.py tests/native/test_engine_timing.py` passes, and
    `.venv/bin/python -m pytest -m golden_slow tests/native/test_recipe_builder_build.py`
    passes (run it in the background).
  - Context: Change the tables that the tests give to the engine or the builder: `nx ny nz`
    -> `vx vy vz`, `gx gy gz` -> `vx vy vz` + `vector_type` `gradient`, `tx ty tz` ->
    `tangent`; v1 tables go through `RecipeBuilder.import_orientations(table)`. Tests that
    expected old columns to load now expect `DataError` with the FR-007 text. Do not change
    `tests/native/make_*_fixtures.py` (they write prepared data) or `tests/native/data/*`.
    Do not change tolerances or reference values. numpy only, py39.

- [x] T022 [P] [US1] [M] Change the v2 basic examples to the new columns (D9; FR-015).
  - Files: `examples/v2/1_basic/plot_1_data_preparation.py`, `examples/v2/1_basic/plot_2_surface_modelling.py`, `examples/v2/1_basic/plot_3_model_visualisation.py`, `examples/v2/1_basic/plot_4_multiple_groups.py`, `examples/v2/1_basic/plot_5_using_stratigraphic_column.py`, `examples/v2/1_basic/plot_6_unconformities_and_faults.py`, `examples/v2/1_basic/plot_7_fault_parameters.py`, `examples/v2/1_basic/plot_9_unconformity_stack_performance.py`
  - Needs: T015
  - Wave: 7
  - Done when: after the `maturin develop --release` rebuild, `.venv/bin/python -m pytest
    -m example_gallery tests/examples -k v2` passes for these files, and `.venv/bin/python
    -m pytest -m golden_slow tests/native/test_builder_examples_golden.py -k basic` passes
    (run both in the background; record the strict xfails of spec 031).
  - Context: A table that the example builds by hand uses `vx vy vz` (+ `vector_type` when
    not normal). A v1 table goes through `RecipeBuilder.import_orientations(...)`;
    `ProcessInputData.data` has the polarity applied already, so drop it first:
    `processor.data.drop(columns="polarity")`. `plot_1_data_preparation.py`: text only (say
    that a version 3 table stores `vx vy vz` and `vector_type`, and strike and dip are an
    import). Keep the vector values and the row order (the spec 031 SC-001 twin comparison
    must still hold). Do not change `examples/v1`.

- [x] T023 [P] [US1] [M] Change the v2 fault and advanced examples to the new columns (D9; FR-015).
  - Files: `examples/v2/3_fault/plot_2_fault_network.py`, `examples/v2/3_fault/plot_3_define_fault_displacement.py`, `examples/v2/4_advanced/plot_1_model_from_geological_map.py`
  - Needs: T015
  - Wave: 7
  - Done when: after the `maturin develop --release` rebuild, `.venv/bin/python -m pytest
    -m example_gallery tests/examples -k v2` passes for these files, and `.venv/bin/python
    -m pytest -m golden_slow tests/native/test_builder_examples_golden.py -k "fault or
    advanced"` passes (run both in the background; `ex_advanced_1_map_with_faults` is a
    strict xfail of spec 031, record it).
  - Context: Same rules as T022. `plot_3_define_fault_displacement.py`: change the data
    table only; the `gx` keys of the displacement profile stay (not an orientation table).
    `plot_1_model_from_geological_map.py`: the map data goes through
    `RecipeBuilder.import_orientations(...)` (the 2 rows with `polarity` 0 become -1, and
    their zero vectors stay zero). Keep the vector values and the row order. Do not change
    `examples/v1`.

- [x] T027 [P] [US1] [M] Change the v2 examples that load a v1 dataset to the new columns (D9; FR-015).
  - Files: `examples/v2/1_basic/plot_8_exporting.py`, `examples/v2/2_fold/plot_1_adding_folds_to_surfaces.py`, `examples/v2/2_fold/plot_2_refolded_folds.py`, `examples/v2/2_fold/plot_3_p2_fold.py`, `examples/v2/3_fault/plot_1_faulted_intrusion.py`, `examples/v2/4_advanced/plot_3_local_weights.py`
  - Needs: T015
  - Wave: 7
  - Done when: after the `maturin develop --release` rebuild, `.venv/bin/python -m pytest
    -m example_gallery tests/examples -k v2` passes for these files, and `.venv/bin/python
    -m pytest -m golden_slow tests/native/test_builder_examples_golden.py -k "fold or
    fault_1 or advanced_3 or basic_8"` passes (run both in the background; record the
    known golden xfails `ex_fold_1_folded_foliation`, `ex_fold_3_p2_fold`).
  - Context: Run decision (managing session, 2026-12-20): these 6 examples load a v1
    dataset (`LoopStructural.datasets.load_*`), which has the old columns, and were in no
    task. Same rules as T022: pass the loaded table through
    `RecipeBuilder.import_orientations(...)` before it goes to the builder. If v1 already
    applied the polarity to the table (for example `ProcessInputData.data`), drop the
    `polarity` column before the import. Keep the vector values and the row order (the
    spec 031 SC-001 twin comparison must still hold). Do not change `examples/v1` or
    `LoopStructural`.

## Phase 7: Finish

- [x] T024 [P] [Finish] [M] Check SC-001 against the baseline and add the SC-004 test (D9, D10; SC-001, SC-004).
  - Files: `packages/loop_model_core/tests/vector_columns.rs`
  - Needs: T011, T016
  - Wave: 7
  - Done when: `cargo test --release --test vector_columns` passes:
    `sc001_prepared_data_is_unchanged` with no `LOOP_WRITE_DIGESTS` (it compares with the
    file of T001) and `sc004_version_3_files_have_no_old_columns`.
  - Context: Do not change `prepared_digests.json`. If a digest differs, report the
    `<case>/<feature>` keys and stop (do not write the file again). New test
    `sc004_version_3_files_have_no_old_columns`: walk `packages/` and `tests/` (from
    `CARGO_MANIFEST_DIR/../..`; skip `target`, `.venv`, `node_modules`); for each `*.yaml`,
    `*.yml`, `*.json` with top-level `version: 3`, read the inline `columns` and the CSV
    files that it references (header only); fail on any of `nx ny nz gx gy gz tx ty tz
    strike dip polarity`, listing each file and name. Files with no `version` key or
    version 2 are skipped.

- [ ] T025 [Finish] [M] Measure the SC-003 load time after the change (D10; SC-003, OP9).
  - Files: `specs/033-vector-type-column/measurements.md`
  - Needs: T017, T018, T019, T020, T021, T022, T023, T024, T027
  - Wave: 8
  - Done when: `measurements.md` has the baseline median (from
    `benchmarks/vector_columns/baseline.json`), the new median, the ratio new/baseline and
    pass (at most 1.10) or fail, with the commit, the machine and the date.
  - Context: Command (in `packages/loop_model_cli`): `cargo run --release --example
    vector_columns_timing -- --layout new --rows 1000000`. Before the run, check that the
    machine is quiet: no other cargo, rustc or pytest process (`pgrep -fl
    'cargo|rustc|pytest'`, other worktrees too); wait until it is quiet. Median of 5 (the
    example prints it). Run in the background. Use the same machine as the baseline
    (`uname -sm` equal to `machine` of `baseline.json`); if it differs, record it and do not
    give pass or fail. Do not time the old layout again. Change no code.

- [ ] T026 [Finish] [M] Run the final checks and record the ROADMAP decision, the index and the verification (FR-016, FR-021; SC-001 to SC-006; OP8).
  - Files: `ROADMAP.md`, `specs/README.md`, `specs/033-vector-type-column/verification.md`
  - Needs: T001, T002, T003, T004, T005, T006, T007, T008, T009, T010, T011, T012, T013, T014, T015, T016, T017, T018, T019, T020, T021, T022, T023, T024, T025, T027
  - Wave: 9
  - Done when: `verification.md` has the SC table (SC-001 to SC-006, value and pass or fail;
    SC-003 from `measurements.md`) and the result of each check: `cargo test --workspace
    --release`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo clippy
    --workspace --all-targets --features parallel -- -D warnings`, `cargo fmt --all
    --check`, the rebuild, `.venv/bin/python -m pytest` (default run), `-m golden_slow`
    (golden suite), `-m example_gallery tests/examples`, `ruff check LoopStructural
    packages`, `black --check` of the changed Python files, and the SC-004 grep.
  - Context: Known failures, not of this spec (record, do not fix): Rust `update_fault
    gold_uncut_advanced_1_gives_the_reference_unit_ids`; golden xfails
    `ex_basic_7_fault_parameters_d`, `ex_fold_1_folded_foliation`, `ex_fold_3_p2_fold`; 031
    strict xfails `ex_advanced_1_map_with_faults`, `an_abutting_fault`; 30 Python tests that
    already fail on the 028 baseline (compare the names with the base commit). SC-004 grep:
    `git grep -n -w -E 'nx|ny|nz|gx|gy|gz|tx|ty|tz|strike|dip|polarity' -- examples/v2`;
    accept only the displacement profile keys and text about the import. FR-016: `git diff
    <base> -- LoopStructural examples/v1 tests/model_golden/cases` is empty. `ROADMAP.md`:
    add the subsection of plan D11 after "Python recipe builder and gallery v1 and v2 (spec
    031)" and the status log line of D11. `specs/README.md`: the 033 row says implemented,
    with the branch and the verification link. Pull request text (OP8): the new columns, the
    import, the converter path, the SC-003 ratio; commits `feat(engine): ...`.

## Wave table

| Wave | Tasks | Tier [S] | Tier [M] |
|---|---|---|---|
| 1 | T001, T002 | 0 | 2 |
| 2 | T003, T010, T012, T014 | 0 | 4 |
| 3 | T004, T005, T006 | 0 | 3 |
| 4 | T007 | 0 | 1 |
| 5 | T008, T009, T011, T013 | 0 | 4 |
| 6 | T015, T016 | 0 | 2 |
| 7 | T017, T018, T019, T020, T021, T022, T023, T024, T027 | 0 | 9 |
| 8 | T025 | 0 | 1 |
| 9 | T026 | 0 | 1 |

## Critical path

T001 -> T003 -> T004 -> T007 -> T013 -> T016 -> T017 -> T025 -> T026

## Dependencies

- Wave 1 (base commit): the SC-001 digests (T001) and the SC-003 baseline (T002). Every
  engine change needs them (through T003; the test tasks T010, T012, T014 need T001).
- Engine chain: T003 (types, stubs, tests) -> T004 (`prepare_data`, checks) and T005
  (`check_tables`, save) -> T007 (orientation, with tests of T006).
- T007 feeds the converter (T010 -> T011), the command line (T012 -> T013) and the Python
  bindings (T009). The builder (T015) needs T009 and its tests T014.
- Migration: T013 -> T016 (fixtures); T008 + T011 + T016 -> the Rust test groups T017 to
  T020 and the SC-001/SC-004 check T024; T015 -> T021 to T023.
- The timing run T025 is alone in wave 8. T026 needs all tasks.
