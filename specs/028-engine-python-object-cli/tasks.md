# Tasks: A Python object and a command line on the Rust engine

**Input**: `specs/028-engine-python-object-cli/` (`spec.md`, `plan.md`)
**Prerequisites**: `plan.md` (required), `spec.md`, specs 016 to 027 and 029 built and merged (branch `feat/028-engine-python-object-cli` at `1b38b5c0`)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Orchestrator notes

- Run this file with the spec-orchestrator skill. It has the rules for the
  worktree, the sub agents, the checks and the commits.
- Waves: 11. Tiers: [S] = simple model, [M] = standard model.
- Do not start a task with "Blocked by".
- Build branch: `feat/028-engine-python-object-cli` (worktree
  `/Users/lgrose/dev/LoopStructural-rs-028`). Do not push, open a pull request or merge.
- Process rule for every worker: stop only processes that you started, by PID or task id.
  Never kill by name (`pkill`, `killall`), and never touch a process whose working folder
  is another worktree.
- Build commands: in `packages/loop_model_core`, `packages/loop_model_cli` and
  `packages/loop_model_core_py`: `cargo check --all-targets`, `cargo test --release`,
  `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`. Run one cargo command
  at a time. From the repository root: `ruff check LoopStructural packages`,
  `black --check <files>`, `.venv/bin/python -m pytest <file>`.
- Python extension: before a Python test of the new object, rebuild it from this branch:
  `cd packages/loop_model_core_py && env -u CONDA_PREFIX VIRTUAL_ENV=$PWD/../../.venv
  PATH=$PWD/../../.venv/bin:$PATH CARGO_TARGET_DIR=$PWD/../../target/py maturin develop
  --release`. The `.venv` of this worktree has `loop-model-core`,
  `loop-interpolation-core`, `loop-common-core` (editable, maturin) and `loopsolver`.
- Known failure on the base: `update_fault gold_uncut_advanced_1_gives_the_reference_unit_ids`.
  The rule is "no new failure". T001 records the base.
- CG results differ by about 1e-9 between thread counts. No test asserts bit equality of
  solved values across thread counts. Bit equality (SC-001, SC-014) is with 1 thread.
- Open points: OP1 to OP16 take the recommended defaults (`plan.md` "Answers"). No task is
  blocked.
- Timing: T020 is the only timing task. Before T020 starts, the orchestrator tells the
  managing session (`local_9edce66c-5f1d-4045-80cc-472acd5b9a1d`). It runs 1 time, in
  wave 10, when nothing else builds.
- Hot files: `packages/loop_model_core/src/lib.rs` changes only in T002.
  `packages/loop_model_cli/src/lib.rs` is a chain (T003, T009, T011).
  `packages/loop_model_core_py/src/lib.rs` is a chain (T003, T010, T012, T017).
- Paths without a prefix in a `Context` are under `packages/loop_model_core/`.

## Phase 1: Setup

- [x] T001 [Setup] [M] Record the test results of the base (the merge commit) before the first change.
  - Files: `specs/028-engine-python-object-cli/baseline.md`
  - Needs: none
  - Wave: 1
  - Done when: `baseline.md` has the commit hash, the cargo test counts of `packages/loop_model_core` (serial and `--features parallel`), `packages/loop_interpolation_core`, `packages/loop_io_core`, the clippy results, the `loop_interpolation` pytest counts, the ruff error count and the `.venv` setup.
  - Context: The build session ran these on `66a18611` (code equal to `1b38b5c0`); the base of the build is `b6d966bc`. The logs are in `/private/tmp/claude-1057853553/s/945246794980/scratchpad/merge_tests/` (`model_serial.log`, `model_parallel.log`, `clippy_*.log`, `interp.log`, `io.log`, `pytest_interp.log`). Read the counts from them (sum the `test result:` lines). The serial run was on the merge code before the fix commit `68b8ebbc` (4 failed: `fault::region::tests::margin_agrees_with_contains`, 2 `surfaces_model` `edge_a_blocked_*` tests, and the base failure); the parallel run had the region fix only (3 failed). `68b8ebbc` fixed the 3 new failures: `rerun_serial.log` (lib and 10 targets: 423 passed, 0 failed) and a parallel `surfaces_model` run (31 passed) show it. Record both the raw counts and the corrected state (only the base failure remains). Do not run the cargo tests again. The serial and parallel runs use `--lib` and one `--test` for each `tests/*.rs` except `update_mesh_fault` (about 2 h; not run). Expected: 1 failed test (above).
    Run `ruff check LoopStructural packages` and record the error count. Record the `.venv` setup (uv venv, editable `.`, `packages/loop_common`, `packages/loop_interpolation`, `~/dev/loopsolver`, `maturin develop --release` of the 3 `_py` crates with `CARGO_TARGET_DIR=target/py`). Change no code.

## Phase 2: Foundation (engine parts and crate skeletons)

- [x] T002 [Found] [M] Engine foundation: progress types, `Cancelled`, the new modules with stubs, the converter move and the version 2 text (plan D1 types, D2, D4 and D5 signatures).
  - Files: `packages/loop_model_core/src/lib.rs`, `packages/loop_model_core/src/progress.rs`, `packages/loop_model_core/src/error.rs`, `packages/loop_model_core/src/edit_json.rs`, `packages/loop_model_core/src/report_json.rs`, `packages/loop_model_core/src/convert.rs`, `packages/loop_model_core/examples/convert_recipe/`, `packages/loop_model_core/examples/fault_frame_times.rs`, `packages/loop_model_core/tests/common/v3.rs`, `packages/loop_model_core/tests/history_read.rs`, `packages/loop_model_core/tests/recipe_read.rs`
  - Needs: T001
  - Wave: 2
  - Done when: in `packages/loop_model_core`, `cargo clippy --all-targets -- -D warnings` and `cargo clippy --all-targets --features parallel -- -D warnings` pass, and `cargo test --release --test history_read --test recipe_read --test convert_v2` passes.
  - Context: `progress.rs`: `Stage { Start, End }`, `ProgressEvent { feature: String, stage: Stage, index: usize, seconds: Option<f64> }`, `UpdateControl<'a> { progress: Option<&'a (dyn Fn(&ProgressEvent) + Sync)>, cancel: Option<&'a AtomicBool> }` (derive `Clone, Copy, Default`), numpy-style doc comments as in plan D1. `lib.rs`: `pub mod progress;` + `pub use progress::{ProgressEvent, Stage, UpdateControl};`; `#[cfg(feature = "recipe")] pub mod convert; pub mod edit_json; pub mod report_json;`.
    `error.rs`: `ModelError::Cancelled { before: String }`, text `the update was cancelled before feature {before}; the pending edits are kept`. Version 2 text: `recipe version 2 is not supported (supported: {supported}); convert it with: loop-model convert IN OUT`. `tests/history_read.rs:146` and `tests/recipe_read.rs:223` check `"loop-model convert"`.
    Stubs: `edit_json::edit_from_json(kind: &str, args: &serde_json::Value, rows: Option<RawTable>) -> Result<Edit, String>` returns `Err("not built".into())`; `report_json::update_report(&UpdateReport) -> serde_json::Value` and `report_json::impact(&Impact) -> serde_json::Value` return `serde_json::Value::Null`.
    Converter (plan D2): `git mv examples/convert_recipe/convert.rs src/convert.rs`; `loop_model_core::` paths become `crate::`; add `pub fn convert_file(input: &Path, output: &Path) -> Result<(Vec<String>, Vec<String>), String>` (the body of `run` in `examples/convert_recipe/main.rs`, without the printing; returns notes, differences). `main.rs` calls it and prints, with the same exit codes. `fault_frame_times.rs` and `tests/common/v3.rs` use `loop_model_core::convert`; `tests/common/v3.rs:38` hashes `include_str!("../../src/convert.rs")`.

- [x] T003 [Found] [P] [M] Workspace and crate skeletons: the command line crate, its dependencies and the binding dependencies (plan D7 header, D3 header).
  - Files: `Cargo.toml`, `pyproject.toml`, `.release-please-config.json`, `.dev-tools/project.json`, `packages/loop_model_cli/Cargo.toml`, `packages/loop_model_cli/src/lib.rs`, `packages/loop_model_cli/src/main.rs`, `packages/loop_model_cli/src/args.rs`, `packages/loop_model_core_py/Cargo.toml`, `packages/loop_model_core_py/src/lib.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo check --all-targets` passes in `packages/loop_model_cli` and in `packages/loop_model_core_py`; `cargo run -p loop-model-cli -- --help` and `-- build --help` exit 0; `cargo clippy --all-targets -- -D warnings` passes in `packages/loop_model_cli`.
  - Context: Root `Cargo.toml`: member `"packages/loop_model_cli"`; `[workspace.dependencies]` `clap = { version = "4", features = ["derive"] }`, `ctrlc = "3"`, `tempfile = "3"` (all in the local cargo cache: clap 4.6.7, ctrlc 3.5.2, tempfile 3.27.0). Root `pyproject.toml` `[tool.uv.workspace] exclude`: add `"packages/loop_model_cli"`. `.release-please-config.json` root `exclude-paths`: add `"packages/loop_model_cli"`. `.dev-tools/project.json` `build.packages`: add `packages/loop_model_cli` with the same 4 commands as `packages/loop_model_core`.
    `packages/loop_model_cli/Cargo.toml`: exactly as plan D7. `src/args.rs`: the `clap` derive types for the 3 commands and the options of plan D7 (`build RECIPE --out DIR [--force] [--threads N] [--no-saved-fields] [--surfaces] [--block-model] [--cells NX NY NZ] [--json] [--progress]`, `evaluate RECIPE --points FILE --out FILE --what WHAT [--threads N]`, `convert IN OUT [--accept-differences]`); each has a help text. `src/lib.rs`: `pub fn run(args: Vec<OsString>, cancel: &AtomicBool, poll: Option<&(dyn Fn() -> bool + Sync)>, out: &mut dyn Write, err: &mut dyn Write) -> i32`: parse with `try_parse_from`; help and version print to `out` and give 0; a parse error writes one message to `err` and gives 2; each command gives 2 with `error: not built` for now. `src/main.rs`: a `static CANCEL: AtomicBool`, `ctrlc::set_handler` sets it, `std::process::exit(run(...))` with stdout and stderr.
    Binding `Cargo.toml`: add `loop-interpolation-core = { workspace = true, features = ["parallel"] }`, `serde_json = "1"`, `loop-model-cli = { path = "../loop_model_cli" }`. Binding `lib.rs`: no change of behaviour (only `use` lines if the compiler needs them).

## Phase 3: Engine tests (stories 2 and 6)

- [x] T004 [US6] [M] Test: progress events and cancel in the engine (plan D1, SC-011).
  - Files: `packages/loop_model_core/tests/engine_progress.rs`
  - Needs: T002
  - Wave: 3
  - Done when: `cargo test --release --test engine_progress` (in `packages/loop_model_core`) compiles and fails (no `update_with` yet: write the test against `Model::update_with(&mut self, UpdateControl) -> Result<UpdateReport, ModelError>`, and expect compile errors until T006), then passes after T006, serial and `--features parallel`.
  - Context: Tests of plan D1: `progress_has_a_start_and_an_end_for_each_solve`, `cancel_before_the_second_solve_keeps_the_edits_and_the_snapshot`, `a_cancel_flag_set_before_the_update_is_cleared`, `update_and_update_with_default_give_the_same_report`. Use the version 3 golden recipes through `tests/common/v3.rs` (see how `tests/update_fault.rs` loads `ex_basic_6_unconformities_and_faults`; factory `loop_interpolation_core::StandardFactory`, `threads: 1`). SC-011: a model with at least 5 features (`ex_basic_6_unconformities_and_faults` or `ex_advanced_1_map_with_faults`); make a data edit (`Edit::Data` that adds one value row to a foliation) before the update; the progress function sets the flag at the first `End`; expect `Err(ModelError::Cancelled { .. })`; `stale()` equal to the list before the update; `evaluate_feature` at 10 fixed points equal (NaN = NaN) to the values before; the edit is still in `recipe()`; a second `update()` succeeds and equals (same thread count) an update with no cancel on a second model with the same edit. Compare solved values only between runs with 1 thread.

- [x] T005 [US2] [P] [M] Test: edits from JSON and the report JSON (plan D4, D5).
  - Files: `packages/loop_model_core/tests/edit_json.rs`
  - Needs: T002
  - Wave: 3
  - Done when: `cargo test --release --test edit_json` (in `packages/loop_model_core`) fails with the stubs of T002, then passes after T007 and T008.
  - Context: `edit_json::edit_from_json(kind, &args, rows) -> Result<Edit, String>`. One test for each of the 12 kinds and the 5 history ops of plan D4 (table "kind / arguments / Edit"): the result is equal (`PartialEq`) to the `Edit` built in Rust. Read the field names in `src/edit.rs`, `src/history_edit.rs`, `src/relations.rs`, `src/recipe.rs` (`BoundingBoxEntry`, `Profile` (serde tag `type`), `GeometryUpdate`, `CutEntry`, `RegionEntry`, `AbutEntry`), `src/history/mod.rs` (`HistoryEvent`, serde tag `kind`, snake_case). Errors: unknown kind, unknown key, missing key, a wrong type: each `Err` text names the kind and the key.
    `report_json::update_report`: update `an_fault_throw` (version 3); the result has the keys `built`, `reports`, `build_seconds`, `not_built_events`, `blocked`, `excluded_rows`, `warnings`, `groups`; `built` equals `report.built`; `serde_json::to_string` succeeds. `report_json::impact` of a `FaultDisplacement` edit gives `{"features": [[name, "new_solve" or "extent_only"], ...]}` in impact order.

## Phase 4: Engine implementation

- [x] T006 [US6] [M] Implement `Model::update_with`: progress events and cancel (plan D1).
  - Files: `packages/loop_model_core/src/api.rs`
  - Needs: T004
  - Wave: 4
  - Done when: `cargo test --release --test engine_progress` passes in `packages/loop_model_core`, serial and with `--features parallel`; `cargo test --release --test update_fault --test update_foliation --test engine_update --test edit` give no new failure; clippy passes both ways.
  - Context: `pub fn update_with(&mut self, control: UpdateControl<'_>) -> Result<UpdateReport, ModelError>`; `update()` calls it with `UpdateControl::default()`. At the start: store `false` in the flag; `let frames = self.region_frames.clone();`; `let counter = Cell::new(0usize)`. Pass `control` and `&counter` to `build`, `build_native` and `solve` (`solve` also gets `name: &str`; the call sites are `api.rs:1841` (fault), `:1949` (fold), `:2004` (foliation, domain fault); the job-source solve at `:1458` uses the name of the first job). Before each solve: if the flag is `true`, return `Err(ModelError::Cancelled { before: name.into() })`; `counter += 1`; call `progress` with `Stage::Start`; solve; on success call `progress` with `Stage::End` and `Some(seconds)` (`Instant`). On `Err(Cancelled)` do not call `undo()`: set `self.region_frames = frames` and return the error. Other errors: `undo()` as now; `Ok`: `commit()` as now.
    Before the change, check with `grep -n 'self\.[a-z_]* =\|&mut self\.' ` in `build` and `build_native` that only `region_frames` changes on `self` before the line "No step after this line can fail". If another field changes, restore it the same way, and say so in the result. Add `fn _send<T: Send>() {}` + `_send::<Model>()` in a `#[cfg(test)]` module of `api.rs`.

- [x] T007 [US2] [P] [M] Implement `edit_from_json` (plan D4).
  - Files: `packages/loop_model_core/src/edit_json.rs`, `packages/loop_model_core/src/recipe.rs`, `packages/loop_model_core/src/relations.rs`, `packages/loop_model_core/src/history/mod.rs`
  - Needs: T005
  - Wave: 4
  - Done when: the `edit_json` tests of the 12 kinds and the error tests pass (`cargo test --release --test edit_json`), and `cargo clippy --all-targets -- -D warnings` passes in `packages/loop_model_core`.
  - Context: Read the args with `serde_json::from_value` into the recipe types. If a recipe type has no `Deserialize`, add the derive with the recipe field names (no other change). `Relationship` has no serde: parse its JSON form by hand (`kind`: `fault_acts`, `abut`, `splay`, `folds`, `cut`, `region`, `unconformity_base` with keys of plan D4). `data`: `feature?`/`unit?` → `DataTarget::{Feature, Unit, Model}`; one of `add` (the JSON value is `true`; the table is `rows`; the tests of `tests/edit_json.rs` give the exact forms, also for `add_feature` and a history insert), `remove` (list of `usize`), `set` (`{"row", "column", "value"}`, value → `CellValue`). `setting`: `block?` `"main"` (default) / `"fold"` / `"frame"` → `SettingsBlock`. An unknown key in `args` is an error. Error texts: `"{kind}: unknown key '{key}'"`, `"{kind}: missing key '{key}'"`, `"{kind}: '{key}': {serde text}"`, `"unknown edit kind '{kind}'"`.

- [x] T008 [US1] [P] [M] Implement the report JSON (plan D5).
  - Files: `packages/loop_model_core/src/report_json.rs`
  - Needs: T005
  - Wave: 4
  - Done when: the `report_json` tests in `cargo test --release --test edit_json` pass; clippy passes in `packages/loop_model_core`.
  - Context: `update_report(&UpdateReport) -> Value`: `{"built", "reports": [{"converged", "iterations", "residual", "max_violation", "warnings", "dropped": {constraint: count}}], "build_seconds": [[name, s]], "not_built_events", "blocked", "excluded_rows": {feature: count}, "warnings", "groups": [...]}`. A group report has all fields of `observations::GroupReport` and its nested types (read `src/observations.rs`), keys = Rust field names, enums as snake_case text (`GroupMode`). A float that is NaN or infinite becomes `null` (write a helper `fn num(x: f64) -> Value`). `impact(&Impact) -> Value`: `{"features": [[name, "new_solve" | "extent_only"]]}`.

## Phase 5: Command line and Python object

- [x] T009 [US5] [M] Command line `build`: load, update with progress and cancel, output set, summary, exit codes (plan D7, OP10).
  - Files: `packages/loop_model_cli/src/lib.rs`, `packages/loop_model_cli/src/build.rs`, `packages/loop_model_cli/src/output.rs`
  - Needs: T003, T006, T008
  - Wave: 5
  - Done when: in `packages/loop_model_cli`, `cargo clippy --all-targets -- -D warnings` passes, and a manual run of `cargo run --release -p loop-model-cli -- build <an_fault_throw v3 recipe> --out <tmp>/out --json` gives exit 0, a fields file and a JSON summary (record the command and output in the result).
  - Context: Follow plan D7 "build" steps 1 to 6 and OP10 exactly. `output.rs`: `fn prepare(out: &Path, force: bool) -> Result<PathBuf /*tmp*/, String>` (an existing non-empty `out` without `force` is an error), `fn commit(tmp: &Path, out: &Path) -> Result<(), String>` (with an old folder: rename to `OUT.old-<pid>`, rename tmp, remove old), `fn discard(tmp: &Path)`; the summary text and JSON (keys `status`, `built`, `blocked`, `not_built_events`, `warnings`, `seconds`, `output`, `report` = `report_json::update_report`). Factory `loop_interpolation_core::StandardFactory`. The progress hook: with `--progress` writes `start <feature>` / `end <feature> <seconds> s` to `err`; it calls `poll` and stores `true` in `cancel` if `poll` returns `true`. Exit: `ModelError::Cancelled` 130 (write `cancelled` to `err`, discard tmp); other errors 2 with one line `error: <engine text>`; `blocked` or `not_built_events` not empty 1; else 0. Surfaces: `stratigraphic_surfaces(None, false, None)` and `fault_surfaces(None, None)`, written with `loop_io_core::vtk::write_object(&ModelObject::Surface(..), &tmp.join("surfaces").join(stem))` (the stem rule of `packages/loop_model_core/examples/export_surfaces.rs:26`); block model `block_model(&BlockModelRequest { cells, features: vec![], displacement: false })` to `tmp/block_model`. Get version 3 recipes with `cargo run -p loop-model-core --example convert_recipe -- tests/model_golden/cases/an_fault_throw/recipe.yaml <tmp>/an_fault_throw.yaml` (look for the case file names first).

- [x] T010 [US1] [P] [M] Binding: error classes, panic guard, value conversion and module constants (plan D3 module attributes, D6, OP5, OP6).
  - Files: `packages/loop_model_core_py/src/lib.rs`, `packages/loop_model_core_py/src/errors.rs`, `packages/loop_model_core_py/src/values.rs`
  - Needs: T003, T006, T007
  - Wave: 5
  - Done when: `cargo clippy --all-targets -- -D warnings` passes in `packages/loop_model_core_py`; after `maturin develop --release` (orchestrator notes), `.venv/bin/python -c "import loop_model_core as m; assert m.ENGINE_VERSION == 1 and m.RECIPE_VERSION == 3; assert issubclass(m.RecipeVersionError, m.EngineError); assert not hasattr(m, 'NativeModel')"` passes.
  - Context: `errors.rs`: `create_exception!(loop_model_core, EngineError, PyException)` and one subclass of `EngineError` for each `ModelError` variant: `RecipeError`, `RecipeVersionError`, `NoCallbackError`, `CallbackError`, `UnknownFeatureError`, `DataError`, `EditError`, `InUseError`, `InstructionsError`, `UnsupportedEventsError`, `NoConvergenceError`, `PendingEditsError`, `BlockedError`, `CoreError`, `BuildError`, `CancelledError`; plus `EnginePanicError`. `pub fn to_py(e: &ModelError) -> PyErr` (text = `e.to_string()`). `pub fn guarded<R>(f: impl FnOnce() -> R) -> Result<R, String>` (`catch_unwind(AssertUnwindSafe(f))`, the panic text from `&str` or `String` payloads). `#[pyfunction] _engine_error_for_test(kind: &str)` raises the class of a `ModelError` of that variant name (snake_case: `recipe`, `recipe_version`, ..., `cancelled`); `#[pyfunction] _panic_for_test()` panics inside `guarded` and raises `EnginePanicError`. Set a hook with `std::panic::set_hook` only in `_panic_for_test`? No: leave the default hook.
    `values.rs`: plan D6 exactly: `to_json_text`, the `json.dumps` `default` hook (FR-012 `TypeError` text: "a Python function is not accepted as a feature, a profile or a region; this needs a later spec"), `to_raw_table` (mapping or object with `columns`; never `import pandas`), `points` (`numpy.ascontiguousarray(.., dtype=float64)`, shape `(N, 3)` else `ValueError` "points must be an array of shape (N, 3); got shape {shape}").
    `lib.rs`: add the classes, `ENGINE_VERSION = 1`, `RECIPE_VERSION = 3`, the 2 test functions. Keep `FaultChain`, `GridField`, `FAULT_KERNEL_VERSION`.

- [x] T011 [US5] [M] Command line `evaluate` and `convert`, and the timing example (plan D7, OP9, OP16).
  - Files: `packages/loop_model_cli/src/lib.rs`, `packages/loop_model_cli/src/evaluate.rs`, `packages/loop_model_cli/src/convert.rs`, `packages/loop_model_cli/examples/evaluate_timing.rs`
  - Needs: T009
  - Wave: 6
  - Done when: in `packages/loop_model_cli`, `cargo clippy --all-targets -- -D warnings` passes; a manual run of `evaluate` with `--what value:<feature>` on a CSV and on a `.npy` of 5 points gives exit 0 and equal numbers (record it); `convert` of `an_fault_throw` gives exit 0.
  - Context: Plan D7 "evaluate" and "convert" exactly. `WHAT`: `value:<f>` (`evaluate_feature`), `gradient:<f>` (`evaluate_gradients`, columns `gx,gy,gz`), `ids` (`evaluate_ids`, `int64`), `displacement` (`evaluate_displacement`), `displacement:<fault>` (`evaluate_fault_displacement`). A bad `WHAT` is a usage error (exit 2). Load `Model::from_recipe_file(.., LoadOptions { solved_fields: true, threads })`; if a needed feature is in `stale()` (for `ids` and `displacement`: any stale feature) run `update_with` with the cancel flag (130 on `Cancelled`, 2 on another error). CSV in: header with `X`, `Y`, `Z` (any order; other columns ignored), crate `csv`; `.npy` in: `npyz`, `f64`, shape `[N, 3]`, C order. Out by suffix: CSV header `X,Y,Z,<cols>`, numbers with Rust `{}` (NaN as `NaN`); `.npy` `f64` `[N]` or `[N, 3]`, `i64` `[N]` for ids. Write to `<out>.tmp-<pid>`, then rename. Another suffix: exit 2. `convert`: `loop_model_core::convert::convert_file`; print notes and differences to `out`; exit 0 / 1 (differences without `--accept-differences`) / 2. `examples/evaluate_timing.rs RECIPE`: load (no saved fields), `update()` with 1 thread, points = the cell centres of a 100 x 100 x 100 grid of the box (x slowest), first feature of `report.built` that is not a fault, best of 5 `evaluate_feature` times; print `feature <name>` and `seconds <best>`.

- [x] T012 [US1] [M] Binding: the class `Model` and the stub file (plan D3, OP2, OP3, OP15).
  - Files: `packages/loop_model_core_py/src/lib.rs`, `packages/loop_model_core_py/src/model.rs`, `packages/loop_model_core_py/loop_model_core.pyi`
  - Needs: T010
  - Wave: 6
  - Done when: `cargo clippy --all-targets -- -D warnings` passes in `packages/loop_model_core_py`; after `maturin develop --release`, a short script loads `an_fault_throw` (version 3) with `Model.from_file`, calls `update()`, `evaluate` at 3 points, `unit_ids`, `save(tmp)`, and `copy.copy(model)` gives `TypeError` (record the script and output).
  - Context: Plan D3 table, exactly, with the `PyModel` struct (`frozen`, `inner: Mutex<Option<Model>>`, `progress: Arc<Mutex<ProgressInfo>>`, `cancel: Arc<AtomicBool>`). Every engine call: inputs converted with the Python lock (`values.rs`), then `py.detach(|| { lock the mutex (a poisoned lock: `into_inner`); `None` → `EnginePanicError` "the engine panicked in an earlier call; load the model again"; `errors::guarded(|| ...)`; a panic sets the `Option` to `None` })`, then the result converted with the lock. Errors: `errors::to_py`; edit argument errors from `edit_from_json` → `ValueError`. `update(progress=None)`: plan D3 "Progress during update" (the engine progress closure updates `ProgressInfo`; it calls the Python function with `Python::attach`; the first exception is kept, sets the cancel flag, and is raised after the engine returns). `progress()` and `cancel()` do not lock `inner`. `edit(kind, **args)`: split `args`: `add`, `data` (and history `data`) go to `values::to_raw_table` as `rows`, the key `add` stays in the JSON with the value `true` and the key `data` is left out of the JSON (the forms of `packages/loop_model_core/tests/edit_json.rs`); all others to one JSON object through `values::to_json_text`; the result `dict` from `report_json::impact`. `recipe`/`history` through `serde_json::to_string(model.source())` and Python `json.loads`. Results: numpy arrays with `PyArray::from_vec` (reshape for `(N, 3)`). Surface and block model dicts as plan D3 and OP15 (`loop_io_core::{Surface, BlockModel, DataArray, Values, Association, ValueMapEntry}`). Copy and pickle members give the `TypeError` text of plan D3. `Model()`: `#[new]` that raises the `TypeError` of OP2. The `.pyi`: every member with type hints and a numpy-style docstring.

## Phase 6: Tests and the in-process command

- [x] T013 [US5] [M] Command line tests (plan D8; SC-007, SC-008, SC-014, SC-015; FR-014).
  - Files: `packages/loop_model_cli/tests/cli.rs`
  - Needs: T011
  - Wave: 7
  - Done when: `cargo test --release` in `packages/loop_model_cli` passes; each test of plan D8 exists. (The implementation is from T009 and T011: write each test so that it fails on a wrong exit code or a wrong file set; check one by a temporary break of the code and say so in the result.)
  - Context: The 13 tests of plan D8, with their names. Version 3 recipes: run `loop_model_core::convert::convert_file` on `tests/model_golden/cases/<case>/recipe.yaml` (repository root = `env!("CARGO_MANIFEST_DIR")/../..`) into a `tempfile::TempDir`. Library tests call `loop_model_cli::run(args, &cancel, poll, &mut out, &mut err)`; binary tests use `env!("CARGO_BIN_EXE_loop-model")`. `interrupt_signal_gives_exit_130` is `#[cfg(unix)]`: give the recipe a bigger `nsteps` (edit the YAML text) so each solve takes more than 0.5 s; read `err` until the first `start` line; `Command::new("kill").args(["-INT", &pid])`. `the_binary_does_not_link_python`: `otool -L` (macOS) or `ldd` (Linux) output has no `python`. `build_runs_with_an_empty_environment`: `Command::env_clear()`, exit 0 for `an_fault_throw` and `ex_basic_6_unconformities_and_faults`. Find a recipe that gives `report.blocked` for the exit 1 test in `packages/loop_model_core/tests/regions.rs` or `tests/update_fault.rs`. The exit 1 test (plan Answers, wave 5 decision A) checks: exit 1, `OUT` has the recipe and `data.csv` but no `*.fields.npz`, and the summary `warnings` has a line that starts with "solved fields not written: ".

- [x] T014 [US1] [P] [M] Python tests of stories 1, 3, 4, 6 and 7 with shared fixtures (SC-001, SC-005, SC-006, SC-011, SC-013, SC-017, SC-018).
  - Files: `tests/native/engine_fixtures.py`, `tests/native/test_engine_model.py`
  - Needs: T011, T012
  - Wave: 7
  - Done when: after `maturin develop --release`, `.venv/bin/python -m pytest tests/native/test_engine_model.py` passes; `ruff check tests/native/engine_fixtures.py tests/native/test_engine_model.py` and `black --check` on them pass.
  - Context: `engine_fixtures.py` (imported by the test files; pytest fixtures with `scope="session"`): `cli_binary` (run `cargo build --release -p loop-model-cli` once from the repository root; return `target/release/loop-model`; skip only if `cargo` is not found), `v3_recipe(case)` (a factory: `loop-model convert tests/model_golden/cases/<case>/recipe.yaml <tmp>/<case>.yaml --accept-differences`; cases `an_fault_throw`, `ex_basic_6_unconformities_and_faults`, `ex_advanced_1_map_with_faults`). Test names of plan "Requirement coverage": `test_sc001_object_equals_rust_bit_for_bit` (3 cases, threads 1; values of each built foliation, gradients, unit ids, total displacement and one fault displacement at 1000 points inside the box; Rust = `loop-model evaluate --threads 1` with `.npy` in and out; `np.array_equal(.., equal_nan=True)`), `test_sc005_a_second_thread_runs_during_an_update` (an update of at least 1 s with 1 thread: use `ex_advanced_1_map_with_faults` or raise `nsteps` with a `bounding_box` edit; a second thread does `time.sleep(0.001)` steps; at least 100 steps during the update), `test_sc006_save_and_load_give_no_solve` (`an_fault_throw`; after `from_file` of the saved file, `stale` is empty and `update()["built"]` is empty; values and unit ids identical), `test_sc011_cancel_keeps_the_edits` (a progress function calls `model.cancel()` at the first `end` event; `CancelledError`; `stale` unchanged; values of the last snapshot; a new `update()` builds), `test_sc013_read_access_changes_nothing`, `test_sc017_exports` (`ENGINE_VERSION`, `RECIPE_VERSION`, no `NativeModel`, no `NATIVE_MODEL_VERSION`), `test_sc018_copy_and_pickle_give_a_type_error` (`copy.copy`, `copy.deepcopy`, `pickle.dumps`; the text contains `save`). Also story 1 (`from_text` and `from_dict` equal `from_file`; points edge cases: (0, 3) gives (0,), int array works, (N, 2) gives `ValueError`), story 4 (one surface and the block model have the arrays and keys of plan D3), story 6 (`progress()` from a second thread during an update returns at once).

- [x] T015 [US2] [M] Python tests of the 12 edit kinds and story 2 (SC-002, FR-005).
  - Files: `tests/native/test_engine_edits.py`
  - Needs: T014
  - Wave: 8
  - Done when: `.venv/bin/python -m pytest tests/native/test_engine_edits.py` passes (after `maturin develop --release`); ruff and black pass on the file.
  - Context: Use the fixtures of `tests/native/engine_fixtures.py` (`v3_recipe`). One test per kind of plan D4 (`data`, `setting`, `bounding_box`, `add_feature`, `remove_feature`, `add_relationship`, `remove_relationship`, `history`, `fault_displacement`, `fault_profile`, `fault_steps`, `geometry_updates`): the impact dict names the expected features and effects (compare with the Rust tests `packages/loop_model_core/tests/impact.rs` and `tests/edit.rs` for the same edit), and after `update()`, `report["built"]` holds those features (and no feature that the impact does not name). Story 2: in a model with 1 faulted and 1 unfaulted foliation (`an_fault_throw` or a case with both), evaluate with pending edits gives the old values; `save(path, fields=True)` with pending edits gives `PendingEditsError`; a failing update (an edit that gives a bad solve or an instruction error) undoes the edits and the text names the feature; data rows as a dict of arrays and as a pandas table (skip the pandas part if pandas is not installed) give the same `recipe` afterwards.

- [x] T016 [US1] [P] [M] Python tests of the error kinds, functions and edge cases (SC-003, SC-012, FR-009).
  - Files: `tests/native/test_engine_errors.py`
  - Needs: T014
  - Wave: 8
  - Done when: `.venv/bin/python -m pytest tests/native/test_engine_errors.py` passes; ruff and black pass on the file.
  - Context: SC-003: for each of the 16 kinds, `_engine_error_for_test(kind)` raises the subclass (`RecipeError`, `RecipeVersionError`, `NoCallbackError`, `CallbackError`, `UnknownFeatureError`, `DataError`, `EditError`, `InUseError`, `InstructionsError`, `UnsupportedEventsError`, `NoConvergenceError`, `PendingEditsError`, `BlockedError`, `CoreError`, `BuildError`, `CancelledError`), each a subclass of `EngineError`; `_panic_for_test()` raises `EnginePanicError` and the process continues. Through a real object: a version 2 recipe (`from_file` of `tests/model_golden/cases/an_fault_throw/recipe.yaml`) gives `RecipeVersionError` whose text contains `loop-model convert`; bad YAML text gives `RecipeError`; `evaluate("no_such", pts)` gives `UnknownFeatureError` naming the feature; a bad data file gives `DataError`; a bad edit gives `EditError`; removing a feature in use gives `InUseError`; `save` with pending edits gives `PendingEditsError`; a save path in a missing folder gives an error whose text names the path. SC-012: a Python function as a feature entry (`edit("add_feature", entry=lambda p: p)`), as a profile (`edit("fault_profile", fault=..., profile=f)`), as a region entry, and in a `from_dict` recipe: `TypeError`. Unknown edit kind or key: `ValueError`.

- [x] T017 [US5] [P] [M] In-process command `loop-model` of the Python package, and its Python tests (plan D9, OP7, SC-007, SC-014, SC-016).
  - Files: `packages/loop_model_core_py/src/lib.rs`, `packages/loop_model_core_py/src/cli.rs`, `packages/loop_model_core_py/pyproject.toml`, `tests/native/test_engine_cli.py`
  - Needs: T012, T013, T014
  - Wave: 8
  - Done when: after `maturin develop --release`, `.venv/bin/loop-model --help` exits 0, and `.venv/bin/python -m pytest tests/native/test_engine_cli.py` passes; clippy passes in `packages/loop_model_core_py`; ruff and black pass on the test file.
  - Context: `cli.rs`: `#[pyfunction] fn _cli_main(py: Python<'_>) -> PyResult<()>`: `sys.argv[1:]` as `OsString`s; a local `AtomicBool`; `poll` = `|| Python::attach(|py| py.check_signals().is_err())`; `out`/`err` = `std::io::stdout()`/`stderr()`; run `loop_model_cli::run` inside `py.detach`; then raise `SystemExit(code)` (`PyErr::new::<PySystemExit, _>(code)`). `lib.rs`: add `_cli_main`. `pyproject.toml`: `[project.scripts] loop-model = "loop_model_core:_cli_main"`. Tests (fixtures from `tests/native/engine_fixtures.py`): `test_the_wheel_puts_loop_model_on_the_path` (`shutil.which("loop-model")` under `.venv/bin`, `--help` exit 0), `test_sc014_evaluate_equals_the_object` (`an_fault_throw`, 1 thread: the binary `evaluate` with CSV and with `.npy` equals `Model.evaluate` bit for bit (`np.array_equal`, `equal_nan=True`)), `test_sc007_cli_fields_agree_with_the_object` (`build` of `an_fault_throw` and `ex_basic_6_unconformities_and_faults` with exit 0; `Model.from_file` of the output recipe: values at 1000 points agree with a Python-object update within 1e-8 x the largest box side), `test_the_python_command_and_the_binary_give_the_same_summary` (`build --json` through `.venv/bin/loop-model` and through the binary: equal `built` and `blocked`).

## Phase 7: Workflows and documents

- [x] T018 [Finish] [M] Workflows: the wheel smoke test and the release of the command line (plan D10, FR-016, SC-009, SC-016).
  - Files: `.github/workflows/model-core-wheels.yml`, `.github/workflows/model-cli-release.yml`, `packages/loop_model_core_py/tests_data/`
  - Needs: T017
  - Wave: 9
  - Done when: both workflow files parse (`python3 -c "import yaml,sys; [yaml.safe_load(open(f)) for f in sys.argv[1:]]" <files>`), and `actionlint` passes on them if it is installed (say if it is not); the smoke script of the wheel step runs with `.venv/bin/python` locally and passes.
  - Context: Plan D10 exactly. `tests_data/an_fault_throw/`: the version 3 recipe made by `loop-model convert` from `tests/model_golden/cases/an_fault_throw/recipe.yaml`, with its data files (relative paths). Smoke step: keep the `FaultChain` restore check; remove the `NativeModel` parts (that class is not in the package); add `Model.from_file("packages/loop_model_core_py/tests_data/an_fault_throw/<file>")`, `update()`, `evaluate` at 10 points inside the box (finite), `subprocess.run(["loop-model", "--help"]).returncode == 0`. `paths`: add `packages/loop_io_core/**` and `packages/loop_model_cli/**`. Release workflow: `on: release: types: [published]` and `workflow_dispatch` (input `tag`); `if: startsWith(github.event.release.tag_name || inputs.tag, 'loopstructural-native')`; matrix of the 5 targets of plan D10; `dtolnay/rust-toolchain@stable` with the target; `cargo build --release -p loop-model-cli --target <t>`; archive and `gh release upload <tag> <file> --clobber` with `GH_TOKEN: ${{ github.token }}`; `permissions: contents: write`.

- [x] T019 [Finish] [P] [M] Documents: ROADMAP, README of the binding and of the command line, timing test file (plan D11, FR-019, FR-020, risks).
  - Files: `ROADMAP.md`, `packages/loop_model_core_py/README.md`, `packages/loop_model_cli/README.md`, `tests/native/test_engine_timing.py`
  - Needs: T017
  - Wave: 9
  - Done when: the ROADMAP has the two lines of plan D11 and the "Names" note; the READMEs have the sections below; `ruff check` and `black --check` pass on `tests/native/test_engine_timing.py`; `.venv/bin/python -m pytest tests/native/test_engine_timing.py` gives "skipped" (no `LOOP_TIMING`).
  - Context: ROADMAP (section "Rust-only modelling workflow (specs 016 on)"): the text of plan D11 with the date 2026-12-18. Binding README: `Model` (load, update, evaluate, edit, save, surfaces), the errors, `ENGINE_VERSION`, the `loop-model` command, and "Which one to use" (`GeologicalModel` for 1.x scripts and features that the engine does not support; `Model` for version 3 recipes on the engine). CLI README: the 3 commands, options, file formats and exit codes (0, 1, 2, 130) of plan D7. `test_engine_timing.py` (skip unless `os.environ.get("LOOP_TIMING") == "1"`): `test_sc004_python_evaluate_time` (run `cargo run --release -p loop-model-cli --example evaluate_timing -- <an_fault_throw v3>`; parse `feature` and `seconds`; build the same 100^3 cell-centre points (x slowest) in numpy; `Model.from_file(.., solved_fields=False, threads=1)`, `update()`, best of 5 `evaluate`; assert `python <= 1.10 * rust + 0.005`; print both) and `test_pandas_rows_measure` (1 million rows, columns `X, Y, Z, val, feature_name`: time and `tracemalloc` peak of `edit("data", feature=..., add=df)` against the same dict of arrays; skip if no pandas; print the numbers; no assert).

## Phase 8: Final

- [x] T020 [Finish] [M] Timing: SC-004 and the pandas measure, one run each.
  - Files: `specs/028-engine-python-object-cli/measurements.md`
  - Needs: T018, T019
  - Wave: 10
  - Done when: `measurements.md` has the machine, the commit, the date, the Rust and Python times of SC-004 with the pass or fail of `python <= 1.10 x rust + 5 ms`, and the pandas numbers.
  - Context: Before the start, the orchestrator tells the managing session. Run in the background, when no other build or test runs on the machine: `LOOP_TIMING=1 .venv/bin/python -m pytest -s tests/native/test_engine_timing.py` (after `maturin develop --release`). Run 1 time (each test takes the best of 5 internally); record that it is 1 run. If another build shared the machine, say so. Change no code. If SC-004 fails, do not change the bound: record the numbers and mark the task `[!]`.

- [ ] T021 [Finish] [M] Final checks and `verification.md`.
  - Files: `specs/028-engine-python-object-cli/verification.md`, `specs/README.md`
  - Needs: T001, T013, T015, T016, T020
  - Wave: 11
  - Done when: `verification.md` has the commit, a table of each command and its result, each FR and SC with its evidence, the failed and skipped items, and the base comparison; `specs/README.md` has the 028 row marked built.
  - Context: Run, one at a time: in `packages/loop_model_core` `cargo fmt --check`, clippy both ways, `cargo test --release --no-fail-fast --lib --test <each tests/*.rs except update_mesh_fault>` serial and `--features parallel`; in `packages/loop_model_cli` `cargo test --release`, clippy; in `packages/loop_model_core_py` clippy; `packages/loop_interpolation_core` and `packages/loop_io_core` `cargo test --release`. Python: `maturin develop --release`, then full `.venv/bin/python -m pytest` (in the background) and `tests/unit/test_public_api_contract.py`; make `.venv-nocore` (copy the package list of `.venv` without `loop-model-core`: `uv venv .venv-nocore` + the same editable installs and the two other `_py` crates) and run full `pytest` there (SC-010). SC-009 local smoke: `maturin build --release` the wheel, a new venv with `numpy` only, install the wheel, run the smoke script of `.github/workflows/model-core-wheels.yml`. Compare with `baseline.md`: the only allowed failure is the base failure. Say that SC-009 and SC-016 on 5 platforms need CI. List each `[!]` task. Remove `.venv-nocore` at the end.

## Wave table

| Wave | Tasks | Tier [S] | Tier [M] |
|---|---|---|---|
| 1 | T001 | 0 | 1 |
| 2 | T002, T003 | 0 | 2 |
| 3 | T004, T005 | 0 | 2 |
| 4 | T006, T007, T008 | 0 | 3 |
| 5 | T009, T010 | 0 | 2 |
| 6 | T011, T012 | 0 | 2 |
| 7 | T013, T014 | 0 | 2 |
| 8 | T015, T016, T017 | 0 | 3 |
| 9 | T018, T019 | 0 | 2 |
| 10 | T020 | 0 | 1 |
| 11 | T021 | 0 | 1 |

## Critical path

T001 -> T002 -> T004 -> T006 -> T009 -> T011 -> T013 -> T017 -> T018 -> T020 -> T021

## Dependencies

- T001 → T002, T003 (foundation).
- Engine: T002 → T004 → T006; T002 → T005 → T007, T008.
- Command line: T003, T006, T008 → T009 → T011 → T013.
- Python: T003, T006, T007 → T010 → T012 → T014 → T015, T016; T012, T013, T014 → T017.
- Finish: T017 → T018, T019 → T020 → T021.
