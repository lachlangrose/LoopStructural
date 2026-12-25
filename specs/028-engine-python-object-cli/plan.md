# Implementation plan: A Python object and a command line on the Rust engine

**Feature**: `028-engine-python-object-cli` | **Date**: 2026-12-18 | **Spec**: [spec.md](spec.md)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Start condition

The build branch is `feat/028-engine-python-object-cli` (worktree `LoopStructural-rs-028`).
It is `5834b927` (specs 016 to 024 and 029, and the gradient scale fix) plus the 028
documents (`bede1371`), plus two merges: `feat/026-native-domain-faults-regions`
(`39c4a91f`: specs 024, 025, 026) and `feat/027-native-surfaces-block-model`
(`c4eb0c87`: spec 027, crate `loop-io-core`). The merge of 027 added a `FeatureSign` arm
to `Region::margin` (`fault/region.rs`), and the root `pyproject.toml` excludes
`packages/loop_io_core` from the uv workspace. Line numbers below are those of the merge
commit.

The spec has no `[NEEDS CLARIFICATION]` item. The clarifications of 2026-12-17 are not open
points here.

## Open points

| Id | Question | Recommended default | Blocks |
|---|---|---|---|
| OP1 | Name and place of the command line. | New crate `packages/loop_model_cli`, package `loop-model-cli`, with a library (`loop_model_cli`) and one binary `loop-model`. The library holds all the logic (`run`), so the Python package can call it in the process (OP7). `loop-model` is free in the repository (`git grep`). | S3 |
| OP2 | How does a Python user make the object from a file, a text or a mapping (FR-002)? A string can be a path or a text. | Three class methods, and no constructor: `Model.from_file(path, *, solved_fields=True, threads=1)`, `Model.from_text(text, *, format="yaml", base=None, threads=1)`, `Model.from_dict(recipe, *, base=None, threads=1)`. `Model()` gives a `TypeError` that names the three methods. | S4 |
| OP3 | The Python form of the 12 edit kinds (FR-005). | One method `edit(kind, **args) -> dict`. `kind` is the snake_case name of the `Edit` variant. The recipe-shaped arguments (a feature entry, a relationship, a history event, a profile, the geometry updates, the bounding box) are mappings in the recipe version 3 form; the engine parses them from JSON (D4). Data rows are a mapping of column names to arrays, or a pandas table (D6). | S2, S4 |
| OP4 | What is "a feature that starts and ends an update" (FR-011)? A kept feature has no solve. | One `Start` and one `End` event for each solve call of the update (each call of `Model::solve` in `build_native`, and the one job-source solve). A cancel check runs before each `Start`. The update only reads the cancel flag; the caller resets it. | S1 |
| OP5 | A panic in the engine (FR-009). PyO3 makes a `PanicException`, which is a `BaseException`, not an `Exception`. | Each engine call runs in `std::panic::catch_unwind`. A panic gives `EnginePanicError` (a subclass of `EngineError`) with the panic text. The object is then broken: each later call gives `EnginePanicError` "the engine panicked in an earlier call; load the model again". | S4 |
| OP6 | SC-003 needs a test for each error kind. `NoCallback`, `Callback` (no external feature in this spec), `Core` and `Build` cannot occur through the object in a usual model. | A private module function `_engine_error_for_test(kind: str)` makes a `ModelError` of that kind and raises it through the same conversion as the object. A private `_panic_for_test()` panics inside the same wrapper (SC-003, "0 panics stop the process"). The kinds that a real model can give (recipe, recipe version, unknown feature, data, edit, in use, pending edits, cancelled, blocked/instructions, no convergence where a case exists) also get a test through the object. | S5 |
| OP7 | FR-016: "the Python package MUST also install it as a command". A maturin wheel holds one extension module, not a second binary. | `[project.scripts] loop-model = "loop_model_core:_cli_main"`. `_cli_main()` reads `sys.argv`, releases the Python lock and calls `loop_model_cli::run` in the process. An interrupt sets the Python signal flag. The progress hook of `run` calls `Python::attach(|py| py.check_signals())` at each feature start and sets the cancel flag on an error, so the command stops before the next feature with exit code 130 (FR-011). The standalone binary uses the `ctrlc` crate for the same flag. | S6 |
| OP8 | The convert command needs the converter, which is the file `examples/convert_recipe/convert.rs`. Tests and examples include it with `#[path]`. | Move it into the engine crate as `pub mod convert` (feature `recipe`; `git mv` to `src/convert.rs`, `loop_model_core::` paths become `crate::`). The examples and `tests/common/v3.rs` use `loop_model_core::convert`; the cache key in `tests/common/v3.rs` hashes the new path. The example `convert_recipe` stays (CI `native.yml` and Python test scripts call it). | S2 |
| OP9 | SC-001 compares the object with "the engine results from Rust" for values, gradients, unit ids and displacement. FR-013 names values, unit ids and displacement for `evaluate`. | The `evaluate` command also takes `gradient:<feature>` (3 columns). The Python SC-001 test runs the `loop-model` binary with `.npy` files as the Rust reference. `evaluate` loads the solved fields next to the recipe, then runs `update` if a feature that the request needs is stale (no save). | S3 |
| OP10 | The layout of the output set, and "no partial output set" (FR-014). | `OUT/<recipe file name>` (the recipe, version 3, with the suffix of the input), `OUT/<stem>.fields.npz`, `OUT/surfaces/<surface>.vtp` (with `--surfaces`), `OUT/block_model.vti` (with `--block-model`). The command writes all files in a new sibling folder `OUT.tmp-<pid>`, then renames it to `OUT`. If `OUT` exists and is not empty, the command stops with exit code 2 before the load, unless `--force`; with `--force` it renames the old folder to `OUT.old-<pid>`, renames the new folder to `OUT`, then removes the old folder. On exit code 2 or 130 it removes the temporary folder. | S3 |
| OP11 | The text of the version 2 error (FR-002). | `recipe version 2 is not supported (supported: 3); convert it with: loop-model convert IN OUT`. The tests `history_read.rs:146` and `recipe_read.rs:223` check `loop-model convert` in place of `convert_recipe`. | S2 |
| OP12 | SC-007 says "1 computer with no Python installed". The build computer has Python. SC-009 and SC-016 need the 5 CI platforms. | SC-007: a test checks that the binary does not link a Python library (`otool -L` on macOS, `ldd` on Linux), and runs the builds with `env -i` and an empty `PATH` other than the binary. SC-009 and SC-016: the workflow changes (D10) are checked with `actionlint` if it is installed, else by a YAML parse; a local smoke test on macOS arm64 installs the wheel in a new venv with numpy only. `verification.md` says that the 5-platform run needs CI. | S7, S8 |
| OP13 | SC-010 "with and without the package installed". | Full `pytest` with the package (the `.venv` of this worktree), and full `pytest` in a second venv `.venv-nocore` that has all other packages and no `loop-model-core`. Both runs are in the final wave, in the background. | S8 |
| OP14 | The form of the update report in Python and of the JSON summary (FR-003, FR-015). | One engine function `report_json::update_report(&UpdateReport) -> serde_json::Value` (D5). The Python object returns it as a dict (through `json.loads`), and the command line puts it in its JSON summary. So the two forms are equal. | S2 |
| OP15 | The form of the block model arrays in Python (FR-008). | Each data array is a flat numpy array with the cell count rows (x fastest, as spec 027), shape `(n,)` or `(n, components)`. The dict also has `cells`, `origin`, `cell_sizes`, `frame_origin` and `rotation` (`None` for the world frame) and the value maps. | S4 |
| OP16 | SC-004 needs the Rust time of a value evaluation of 1 million points. | A Rust example `packages/loop_model_cli/examples/evaluate_timing.rs` loads `an_fault_throw` (version 3), updates with 1 thread, and prints the best of 5 times of `evaluate_feature` on a fixed grid of 100 x 100 x 100 points. The Python test takes the best of 5 times of `Model.evaluate` on the same points. One run, in the final wave, after a message to the managing session. | S8 |

## Answers

- Wave 5 review (2026-12-18, managing session decision A): an exit-1 build (the report has
  `blocked` or `not_built_events`) writes the recipe and data with `Model::save` and no
  fields file, and adds the summary warning "solved fields not written: <engine reason>".
  It writes the surfaces and the block model of the built features; an engine error there
  for a blocked feature becomes a warning. The save rule of the earlier spec does not change.

- Wave 3 review (2026-12-18, build decision): the JSON form of a `data` edit that adds rows
  is `{"add": true, ...}` with the rows in the `rows` argument of `edit_from_json`. The
  binding (T012) sends `"add": true` when the Python call gives `add=<rows>`. A history
  insert and `add_feature` take their table from `rows`; their JSON has no `data` key.
- OP1 to OP16 (2026-12-18): the user told the managing session to take the recommended
  answer to each question. This build session takes the recommended default of each open
  point, and sent the list to the managing session for a check. All defaults apply.

## Summary

The engine gets a progress report and a cancel (D1), the converter as a library module
(D2), a JSON parser for edits (D4) and a JSON form of the reports (D5). A new crate
`loop-model-cli` gives the command line `loop-model` with `build`, `evaluate` and `convert`
(D7, D8). The binding crate `loop_model_core_py` gets the class `Model`, the error classes,
`ENGINE_VERSION`, `RECIPE_VERSION` and the in-process command (D3, D6, D9). The wheel
workflow and a new release workflow ship the command line (D10). `ROADMAP.md` records the
FR-019 decision and the retire condition (D11). `GeologicalModel` does not change.

## Facts confirmed in the code

- `Model::from_recipe_file(path, factory, LoadOptions { solved_fields, threads })` and
  `Model::from_recipe_str(text, json, base, factory, opts)` (`api.rs:448`, `:490`).
  `from_recipe_str` reads the solved fields never; `from_recipe_file` reads
  `<stem>.fields.npz` next to the file.
- `Model::update(&mut self) -> Result<UpdateReport, ModelError>` (`api.rs:1383`) calls
  `build()`, then `commit()` or `undo()`. `undo()` takes all pending edits away.
  `build_native` (`api.rs:1724`) runs over `self.order`. It solves through
  `self.solve(model, jobs, shells, report)` at `api.rs:1841` (fault), `:1949` (fold) and
  `:2004` (foliation and domain fault). The job-source path solves at `:1458`. Before the
  line "No step after this line can fail", `build` and `build_native` change only
  `self.region_frames` (through `set_region_frames`) on `self`; all else is in locals.
  The T001 worker confirms this with a `grep` of `self\.[a-z_]* =` and `&mut self.` in
  `build` and `build_native`.
- `ModelError` (`error.rs`) has 15 variants: `Recipe`, `RecipeVersion`, `NoCallback`,
  `Callback`, `UnknownFeature`, `Data`, `Edit`, `InUse`, `Instructions`,
  `UnsupportedEvents`, `NoConvergence`, `PendingEdits`, `Blocked`, `Core`, `Build`.
- `Edit` (`edit.rs:31`) has the 12 kinds of SC-002: `Data`, `Setting`, `BoundingBox`,
  `AddFeature`, `RemoveFeature`, `AddRelationship`, `RemoveRelationship`, `History`,
  `FaultDisplacement`, `FaultProfile`, `FaultSteps`, `GeometryUpdates`. `HistoryEdit`
  has `Insert`, `Remove`, `Move`, `Replace`, `RenameUnit`. `Feature`, `HistoryEvent`,
  `Profile`, `GeometryUpdate`, `BoundingBoxEntry`, `CellValue` derive `Deserialize`.
  `Relationship` (`relations.rs:48`) does not.
- `Model::edit(Edit) -> Result<Impact, ModelError>`; `Impact { features: Vec<(String,
  Effect)> }`, `Effect::{NewSolve, ExtentOnly}`.
- Evaluation: `evaluate_feature(name, &[f64]) -> Vec<f64>`, `evaluate_gradients(name,
  &[[f64; 3]]) -> Vec<[f64; 3]>`, `evaluate_ids(&[f64]) -> Vec<i64>`,
  `evaluate_displacement(&[f64])`, `evaluate_fault_displacement(fault, &[f64])`.
- Read access: `recipe()`, `source() -> &HistoryRecipe` (serde), `history()`, `stale()`,
  `revision(name) -> Option<u64>`, `boundary_values(group) -> Result<Vec<f64>>`.
- Save: `save(path)`, `save_with_fields(path)` (the latter gives `PendingEdits` with
  pending edits).
- Surfaces (spec 027, `api/engine/surfaces.rs`): `isosurfaces(feature, &Isovalues,
  Option<[usize; 3]>)`, `stratigraphic_surfaces(units, tops, nodes)`,
  `fault_surfaces(faults, nodes)`, `block_model(&BlockModelRequest)`,
  `set_threads(threads)`. Results hold `loop_io_core::{Surface, BlockModel}`;
  `loop_io_core::vtk::write_object(&ModelObject, &Path)`.
- `MethodFactory: Send + Sync`; `PoolSet` holds a `Mutex`. So `Model` is `Send`
  (T001 adds a compile-time check).
- The binding crate (`loop_model_core_py`, 671 lines) exports `FaultChain`, `GridField` and
  `FAULT_KERNEL_VERSION`. It uses PyO3 0.29 with `abi3-py39` and has no dependency on
  `loop-interpolation-core`. `NativeModel` is not in the crate, but the smoke test of
  `.github/workflows/model-core-wheels.yml` still calls `core.NativeModel`: that step
  fails today. D10 replaces it.
- `LoopStructural/modelling/core/_native_model.py:119` turns the native path on only if
  `loop_model_core` has `NativeModel` and `NATIVE_MODEL_VERSION == 3`.
- The cargo registry cache holds `clap 4.6.7`, `ctrlc 3.5.2` and `tempfile 3.27.0`.
- Release: `.release-please-config.json` releases the native crates as the component
  `loopstructural-native` (path `packages/loop_common_core`, workspace version).

## Technical context

- Rust 2024, workspace version `0.1.0`. New crate dependencies: `clap 4` (feature
  `derive`), `ctrlc 3`, and `tempfile 3` (dev). They go into `[workspace.dependencies]`.
- Python 3.9 stable interface (`abi3-py39`), numpy only. pandas is optional and is never
  imported by the package: a pandas table is found by its `columns` attribute and its
  `__getitem__` (D6).
- PyO3 0.29: `Python::detach` releases the lock; `Python::attach` takes it.
- Platforms: the 5 wheel platforms of `model-core-wheels.yml`.

## Constitution check

| Rule | Result |
|---|---|
| `ROADMAP.md` is the architecture reference; update it when a decision changes | Pass: D11 adds the FR-019 decision, the `Model` name and the retire condition. |
| Work ships as independently testable, reversible stages | Pass: stages S1 to S8; each has its own tests. The class is new; removing it removes the feature. |
| Public `GeologicalModel` API is a hard boundary | Pass: no change in `LoopStructural/`. SC-010 runs the API contract test and the full suite. |
| QGIS plugin stays in its own repository | Pass: no change. |
| Specs under `specs/NNN-name/` | Pass. |
| Releases use release-please per package | Pass: the CLI ships with the `loopstructural-native` release (D10); the new crate path is excluded from the root component. |
| `pytest` and `ruff check LoopStructural packages` pass before merge | Pass: the new Python files are tests and stub files only; S8 runs both. |
| Numpy docstrings and type hints; py39 | Pass: the stub file `loop_model_core.pyi` has numpy docstrings and type hints; tests use them. |

## Design decisions

### Stage order

| Stage | Content | Needs |
|---|---|---|
| S1 | Engine progress and cancel (D1) | - |
| S2 | Engine library parts: converter module, error text, edit JSON, report JSON (D2, D4, D5) | - |
| S3 | Command line crate (D7, D8) | S1, S2 |
| S4 | Python object (D3, D6) | S1, S2 |
| S5 | Python tests of stories 1 to 4 and 6, errors, edits (SC-001 to SC-003, SC-005, SC-006, SC-011 to SC-013, SC-017, SC-018) | S3, S4 |
| S6 | In-process command of the Python package (D9) | S3, S4 |
| S7 | Command line tests (SC-007, SC-008, SC-014, SC-015), workflows (D10), docs and ROADMAP (D11) | S3, S6 |
| S8 | Final checks: timing SC-004, pandas measure, SC-009 local smoke, SC-010 full suites, verification | all |

### D1. Progress and cancel in the engine (FR-011; S1; OP4)

New file `packages/loop_model_core/src/progress.rs` (always compiled; no serde):

```rust
/// The stage of a progress event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage { Start, End }

/// One progress event of an update.
#[derive(Clone, Debug, PartialEq)]
pub struct ProgressEvent {
    /// The name of the feature that the solve builds.
    pub feature: String,
    pub stage: Stage,
    /// 1 for the first solve of the update, 2 for the next, ...
    pub index: usize,
    /// The time of the solve in seconds. `Some` only for `Stage::End`.
    pub seconds: Option<f64>,
}

/// The control of one update. The default has no progress function and no cancel flag.
#[derive(Clone, Copy, Default)]
pub struct UpdateControl<'a> {
    pub progress: Option<&'a (dyn Fn(&ProgressEvent) + Sync)>,
    pub cancel: Option<&'a std::sync::atomic::AtomicBool>,
}
```

`lib.rs`: `pub mod progress;` and `pub use progress::{ProgressEvent, Stage, UpdateControl};`.

`error.rs`: new variant `ModelError::Cancelled { before: String }`, text
`the update was cancelled before feature {before}; the pending edits are kept`.

`api.rs`:

- `pub fn update_with(&mut self, control: UpdateControl<'_>) -> Result<UpdateReport,
  ModelError>`. It passes `control` down as an argument: `build(&mut self, control,
  counter)`, `build_native(..., control, counter)` and `solve(..., name: &str, control,
  counter)` get the extra arguments. `update()` becomes `self.update_with(UpdateControl::default())`.
- `update_with` does not write the cancel flag: the caller resets it, so a cancel just before
  the update is not lost. At the start it keeps `let frames = self.region_frames.clone();`.
- `solve` (and the job-source solve at `:1458`, with the name of the first job; T006 and the
  wave 4 review set this: one name, also when there are many jobs) does, in this order: if the flag is `true`, return
  `Err(ModelError::Cancelled { before: name })`; increase a counter (a `Cell<usize>` local
  to `update_with`, passed as `counter: &Cell<usize>`); call
  `progress` with `Stage::Start`; run the solve; on success call `progress` with
  `Stage::End` and the solve time (`Instant`). A failed solve gives no `End` event.
- The `name` of a solve is the feature of the loop in `build_native` (`name` at
  `:1841`, `:1949`, `:2004`).
- On `Err(ModelError::Cancelled { .. })`, `update_with` does not call `undo()`. It sets
  `self.region_frames = frames` and returns the error. The definition, the stale set, the
  marks, the snapshot and the indices stay as they were before the update. A new `update`
  then builds the model.
- On other errors it calls `undo()`, as now; on `Ok` it calls `commit()`, as now.
- Compile-time check in `api.rs` tests: `fn _send<T: Send>() {} _send::<Model>();`.

Tests (`packages/loop_model_core/tests/engine_progress.rs`, new):

- `progress_has_a_start_and_an_end_for_each_solve` (`ex_basic_6` version 3: the `End`
  names equal `report.build_seconds` names in order; indices are 1..n).
- `cancel_before_the_second_solve_keeps_the_edits_and_the_snapshot` (SC-011, a model with
  at least 5 features: `ex_basic_6` or `ex_advanced_1`; the progress function sets the
  flag at the first `End`; the result is `Cancelled`; `stale()` is equal to the list
  before the update; values at fixed points are those of the snapshot before; a data edit
  made before the update is still in `recipe()`; a second `update()` succeeds and gives
  the same values as an update with no cancel).
- `a_cancel_flag_set_before_the_update_stops_it` (no solve starts; the flag stays set).
- `update_and_update_with_default_give_the_same_report`.

### D2. Converter module and error text (FR-002, FR-013; S2; OP8, OP11)

- `git mv packages/loop_model_core/examples/convert_recipe/convert.rs
  packages/loop_model_core/src/convert.rs`; in it, `loop_model_core::` becomes `crate::`.
  `lib.rs`: `#[cfg(feature = "recipe")] pub mod convert;`. Public items stay:
  `convert(v2_text, json, folder) -> Result<Converted, String>`, `write(&Converted,
  &Path)`, `check(v2_text, json, &Path) -> Result<Vec<String>, String>`, `Converted`
  (with `notes`). Add one function from `examples/convert_recipe/main.rs`:

  ```rust
  /// Convert the version 2 recipe file `input` to the version 3 recipe file `output`, and
  /// copy `<stem>.fields.npz` if it is next to `input`. Return the notes and the
  /// differences of the check (differences second).
  pub fn convert_file(input: &Path, output: &Path) -> Result<(Vec<String>, Vec<String>), String>
  ```

  `main.rs` keeps its arguments and exit codes and calls `convert_file`.
  `fault_frame_times.rs` and `tests/common/v3.rs` use `loop_model_core::convert`; the hash
  in `tests/common/v3.rs:38` reads `include_str!("../../src/convert.rs")`.
- `error.rs:57`: the text of OP11. `tests/history_read.rs:146` and
  `tests/recipe_read.rs:223` check `"loop-model convert"`. The `//!` headers of the
  examples keep their text (they name the example, which stays).

### D3. The Python object (FR-001 to FR-010, FR-012, FR-017, FR-018, FR-021; S4; OP2, OP3, OP5, OP15)

New files in `packages/loop_model_core_py/src/`: `model.rs` (class), `errors.rs`
(exception classes and conversion), `values.rs` (Python value conversion, D6). `lib.rs`
adds them to the module. `Cargo.toml` adds `loop-interpolation-core = { workspace = true,
features = ["parallel"] }`, `serde_json = "1"` and `loop-model-cli = { path =
"../loop_model_cli" }` (D9).

Module attributes (`lib.rs`): `Model`, `EngineError` and its subclasses, `ENGINE_VERSION
= 1` (int), `RECIPE_VERSION = 3` (int, the highest recipe version that the engine reads),
`_cli_main`, `_engine_error_for_test`, `_panic_for_test`. No `NativeModel`, no
`NATIVE_MODEL_VERSION`.

Class (Rust):

```rust
#[pyclass(name = "Model", module = "loop_model_core", frozen)]
pub struct PyModel {
    /// `None` after a panic (OP5).
    inner: std::sync::Mutex<Option<Model>>,
    /// Shared with the update; read without the model lock.
    progress: std::sync::Arc<std::sync::Mutex<ProgressInfo>>,
    cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

#[derive(Clone, Default)]
struct ProgressInfo { running: bool, feature: Option<String>, started: usize, finished: usize }
```

Each call: copy the Python inputs into Rust values with the lock; then
`py.detach(|| { let mut g = inner.lock()...; catch_unwind(AssertUnwindSafe(|| f(model))) })`;
then convert the result with the lock. A poisoned mutex is taken with `into_inner`; the
`Option` is `None` after a panic. The factory is `Arc::new(loop_interpolation_core::StandardFactory)`.

Python surface (the stub `packages/loop_model_core_py/loop_model_core.pyi` gives the
types and numpy docstrings; maturin puts it in the wheel):

| Member | Engine call | Result |
|---|---|---|
| `Model.from_file(path, *, solved_fields=True, threads=1)` (classmethod) | `from_recipe_file` | `Model` |
| `Model.from_text(text, *, format="yaml", base=None, threads=1)` | `from_recipe_str(text, format == "json", base or cwd)` | `Model`; `format` not `"yaml"`/`"json"` gives `ValueError` |
| `Model.from_dict(recipe, *, base=None, threads=1)` | JSON text of `recipe` (D6), `from_recipe_str(.., true, ..)` | `Model` |
| `Model()` | - | `TypeError` "use Model.from_file, Model.from_text or Model.from_dict" |
| `update(progress=None)` | `update_with` (D1) | `dict` (D5) |
| `progress()` | no model lock | `{"running": bool, "feature": str or None, "started": int, "finished": int}` |
| `cancel()` | no model lock; sets the flag | `None` |
| `edit(kind, **args)` | `edit_from_json` (D4), `Model::edit` | `dict` `{feature: "new_solve" or "extent_only"}` in impact order |
| `evaluate(feature, points)` | `evaluate_feature` | `float64 (N,)` |
| `gradients(feature, points)` | `evaluate_gradients` | `float64 (N, 3)` |
| `unit_ids(points)` | `evaluate_ids` | `int64 (N,)` |
| `displacement(points, fault=None)` | `evaluate_displacement` / `evaluate_fault_displacement` | `float64 (N,)` |
| `save(path, *, fields=True)` | `save_with_fields` / `save` | `None` |
| `recipe` (property) | `serde_json::to_string(source())`, `json.loads` | `dict` (a new copy each read) |
| `history` (property) | `recipe["model"]["history"]` form | `list[dict]` |
| `stale` (property) | `stale()` | `list[str]` |
| `revision(feature)` | `revision`; `None` gives `UnknownFeatureError` | `int` |
| `boundary_values(group)` | `boundary_values` | `list[float]` |
| `isosurfaces(feature, values=None, *, nodes=None)` | `Isovalues::Mean` for `None`, `Count(n)` for an int, `Values` for a sequence | `dict` (below) |
| `stratigraphic_surfaces(units=None, *, tops=False, nodes=None)` | `stratigraphic_surfaces` | `dict` |
| `fault_surfaces(faults=None, *, nodes=None)` | `fault_surfaces` | `dict` |
| `block_model(*, cells=None, features=(), displacement=False)` | `block_model` | `dict` (OP15) |
| `__copy__`, `__deepcopy__(memo)`, `__reduce__`, `__reduce_ex__(protocol)` | - | `TypeError` "a Model cannot be copied or pickled; save it with Model.save(path) and load the file with Model.from_file(path)" |

Surface dict: `{"surfaces": [{"name": str, "vertices": float64 (V, 3), "triangles":
uint32 (T, 3), "data": {array name: ndarray (V,) or (V, c) or (T,) or (T, c)},
"association": {array name: "vertex" or "cell" or "object"}, "value_maps": {array name:
[{"id", "name", "colour"}]}}], "skipped": [{"feature", "unit", "value", "reason"}],
"stale": [str]}`. `reason` is the snake_case variant name of `SkipReason`.

Block model dict: `{"name", "origin": [3], "cell_sizes": [3], "cells": [3], "frame_origin":
[3] or None, "rotation": float64 (3, 3) or None, "data": {...}, "association": {...},
"value_maps": {...}, "skipped": [...], "stale": [...]}`.

Points (all evaluation calls): `numpy.ascontiguousarray(points, dtype=numpy.float64)`
(a copy only if needed). A result that is not 2-D with 3 columns gives `ValueError`
"points must be an array of shape (N, 3); got shape {shape}". 0 rows give 0 rows. A
function given as `points` gives `TypeError` (FR-012).

Progress during `update`: the progress function of `UpdateControl` updates
`ProgressInfo` (`running`, `feature`, counters), then, if the Python `progress` is not
`None`, calls it with `Python::attach` and the dict `{"feature", "stage": "start" or "end",
"index", "seconds"}`. An exception from the Python function: the binding keeps the first
one and sets the cancel flag; after the engine returns, `update` raises that exception
(the pending edits are kept, as for a cancel). `running` is `false` again at the end in
all cases.

Thread rule (FR-021): the model `Mutex` is taken inside `detach`, so a second thread waits
without the Python lock. `progress()` and `cancel()` do not take the model mutex.

### D4. Edits from JSON (FR-005, FR-012; S2; OP3)

New file `packages/loop_model_core/src/edit_json.rs` (feature `recipe`), `lib.rs`:
`pub mod edit_json;`.

```rust
/// Make an `Edit` from its kind and its arguments in the recipe version 3 form.
/// `rows` is the data table of the `data` and `add_feature` kinds, and of a history
/// insert. An error text names the kind and the argument. The caller makes a
/// `ValueError` from it.
pub fn edit_from_json(kind: &str, args: &serde_json::Value, rows: Option<RawTable>)
    -> Result<Edit, String>
```

| `kind` | Arguments (keys of `args`; `?` is optional) | `Edit` |
|---|---|---|
| `data` | `feature?`, `unit?` (none of them: the model table), and one of `add` (the rows), `remove` (list of int), `set` (`{"row", "column", "value"}`) | `Data { target, rows }` |
| `setting` | `feature`, `key`, `value` (`null` removes), `block?` (`"main"` default, `"fold"`, `"frame"`) | `Setting` |
| `bounding_box` | `origin`, `maximum`, `nsteps`, `local_origin?`, `local_rotation?` | `BoundingBox` |
| `add_feature` | `entry` (a recipe feature), `data?` (the rows) | `AddFeature` |
| `remove_feature` | `name` | `RemoveFeature` |
| `add_relationship`, `remove_relationship` | `relationship`: `{"kind": "fault_acts", "target", "fault"}`, `{"kind": "abut", "target", "entry"}`, `{"kind": "splay", "target", "host"}`, `{"kind": "folds", "target", "frame"}`, `{"kind": "cut", "target", "entry"}`, `{"kind": "region", "target", "entry"}`, `{"kind": "unconformity_base", "feature", "value", "type"}` | `AddRelationship` / `RemoveRelationship` |
| `history` | `op`: `"insert"` (`index`, `event`, `feature?`, `data?`), `"remove"` (`name`), `"move"` (`name`, `index`), `"replace"` (`name`, `event`), `"rename_unit"` (`name`, `new_name`) | `History(HistoryEdit)` |
| `fault_displacement` | `fault`, `value` | `FaultDisplacement` |
| `fault_profile` | `fault`, `profile` (recipe profile or `null`) | `FaultProfile` |
| `fault_steps` | `fault`, `steps` (int or `null`) | `FaultSteps` |
| `geometry_updates` | `fault`, `updates` (list or `null`) | `GeometryUpdates` |

The recipe entries (`Feature`, `AbutEntry`, `CutEntry`, `RegionEntry`, `HistoryEvent`,
`Profile`, `GeometryUpdate`, `UnconformityType`) are read with `serde_json::from_value`.
If one of them has no `Deserialize`, the T003 worker adds the derive with the field names
of the recipe (no other change). An unknown key or kind is an error.

The binding sends a `data`, `add`, `rows` or history `data` argument as `rows` (D6) and
the other arguments as JSON (D6).

Tests (`packages/loop_model_core/tests/edit_json.rs`, new): one test for each kind that
the result is equal to the `Edit` built in Rust; unknown kind; unknown key; missing key.

### D5. Reports as JSON (FR-003, FR-015; S2; OP14)

New file `packages/loop_model_core/src/report_json.rs` (feature `recipe`), `lib.rs`:
`pub mod report_json;`.

```rust
pub fn update_report(report: &UpdateReport) -> serde_json::Value
pub fn impact(impact: &Impact) -> serde_json::Value
```

`update_report` gives `{"built": [str], "reports": [{"converged", "iterations",
"residual", "max_violation", "warnings": [str], "dropped": {constraint: count}}],
"build_seconds": [[name, seconds]], "not_built_events": [str], "blocked": [str],
"excluded_rows": {feature: count}, "warnings": [str], "groups": [group report]}`. A group
report has all fields of `GroupReport` and its nested types, with snake_case keys equal to
the Rust field names; enums are snake_case text. NaN and infinity become `null`.
`impact` gives `{"features": [[name, "new_solve" or "extent_only"]]}` (the binding makes
the ordered dict of D3 from it).

Tests in `tests/edit_json.rs`: the JSON of a real update of `an_fault_throw` has all keys,
and `serde_json::to_string` succeeds.

### D6. Python values (FR-005, FR-012; S4)

`values.rs`:

- `fn to_json_text(py, obj) -> PyResult<String>`: `json.dumps(obj, default=hook,
  allow_nan=True)`. `hook` (a Rust `#[pyfunction]`) converts a numpy array with
  `tolist()` and a numpy scalar with `item()`; a callable gives `TypeError` "a Python
  function is not accepted as a feature, a profile or a region; this needs a later spec";
  anything else gives `TypeError` "cannot convert {type} to a recipe value".
- `fn to_raw_table(py, obj) -> PyResult<RawTable>`: a mapping of column names to
  sequences or arrays, or any object with a `columns` attribute (a pandas table: each
  column is `obj[name].to_numpy()`). A column whose numpy kind is `f`, `i`, `u` or `b`
  becomes `RawColumn::Number` (cast to `float64`); others become `RawColumn::Value` with
  `CellValue` from each item (`None`/NaN `Null`, `bool`, `int`, `float`, `str`). Columns of
  different lengths give `ValueError`. A callable value gives the FR-012 `TypeError`.
- `fn points(py, obj) -> PyResult<Vec<f64>>` (D3 rule).

Each recipe argument of D3 and D4 goes through `to_json_text`; so a function anywhere in
a recipe mapping, a feature entry, a profile or a region entry gives `TypeError`
(FR-012, SC-012).

### D7. Command line library and binary (FR-013 to FR-016, FR-022; S3; OP1, OP9, OP10)

New crate `packages/loop_model_cli`:

```toml
[package]
name = "loop-model-cli"
version.workspace = true
edition.workspace = true

[lib]
name = "loop_model_cli"

[[bin]]
name = "loop-model"
path = "src/main.rs"

[dependencies]
loop-model-core = { workspace = true, features = ["parallel"] }
loop-interpolation-core = { workspace = true, features = ["parallel"] }
loop-io-core.workspace = true
clap = { workspace = true }
ctrlc = { workspace = true }
serde_json = "1"
npyz = "0.8"
csv = "1"

[dev-dependencies]
tempfile = { workspace = true }
```

Root `Cargo.toml`: member `packages/loop_model_cli`; `[workspace.dependencies]` `clap =
{ version = "4", features = ["derive"] }`, `ctrlc = "3"`, `tempfile = "3"`. Root
`pyproject.toml`: exclude `packages/loop_model_cli`. `.release-please-config.json`:
root `exclude-paths` adds `packages/loop_model_cli`.

`src/lib.rs`:

```rust
/// Run the command line with `args` (without the program name). `cancel` is the cancel
/// flag. `poll` runs at each progress event; when it returns `true`, the command sets
/// `cancel`. Return the exit code. All output goes to `out` and `err`.
pub fn run(
    args: Vec<std::ffi::OsString>,
    cancel: &std::sync::atomic::AtomicBool,
    poll: Option<&(dyn Fn() -> bool + Sync)>,
    out: &mut dyn std::io::Write,
    err: &mut dyn std::io::Write,
) -> i32
```

`src/main.rs`: install `ctrlc::set_handler` that sets a static `AtomicBool`; call `run`
with `std::env::args_os().skip(1)`, stdout and stderr; `std::process::exit(code)`.

Commands (`clap` derive, file `src/args.rs`; each command has `--help`; `--help` and
`--version` give exit code 0; a usage error gives exit code 2 and one error message):

```text
loop-model build RECIPE --out DIR [--force] [--threads N] [--no-saved-fields]
                 [--surfaces] [--block-model] [--cells NX NY NZ] [--json] [--progress]
loop-model evaluate RECIPE --points FILE --out FILE --what WHAT [--threads N]
    WHAT: value:<feature> | gradient:<feature> | ids | displacement | displacement:<fault>
loop-model convert IN OUT [--accept-differences]
```

`build` (`src/build.rs`):

1. Check `OUT` (OP10) before the load.
2. `Model::from_recipe_file(RECIPE, StandardFactory, LoadOptions { solved_fields: !no_saved_fields, threads })`.
3. `update_with(UpdateControl { progress: Some(&hook), cancel: Some(cancel) })`. `hook`
   writes `start <feature>` and `end <feature> <seconds> s` to `err` only with
   `--progress`, and calls `poll`.
4. Write in `OUT.tmp-<pid>`: `save_with_fields(tmp/<recipe file name>)`; with
   `--surfaces`: `stratigraphic_surfaces(None, false, None)` and `fault_surfaces(None,
   None)`, each surface by `write_object` to `tmp/surfaces/<file stem>` (the file stem
   rule of `examples/export_surfaces.rs:26`); with `--block-model`:
   `block_model(&BlockModelRequest { cells, features: vec![], displacement: false })` to
   `tmp/block_model`.
5. Rename (OP10). Write the summary to `out`.
6. Exit code: `Cancelled` 130; any other error 2 (one line `error: <engine text>` to
   `err`); `report.blocked` or `report.not_built_events` not empty 1; else 0.

Summary: text (one line each: `built: a, b`, `blocked: ...`, `not built events: ...`,
`warnings: N` then the warnings, `time: S s`), or with `--json` one JSON object:
`{"status": "ok" | "incomplete", "built": [..], "blocked": [..], "not_built_events":
[..], "warnings": [..], "seconds": f64, "output": "<OUT>", "report": <D5
update_report>}`. `seconds` is the wall time from the start of the load to the end of
the write.

`evaluate` (`src/evaluate.rs`): load with solved fields; if a feature that `WHAT` needs
(the named feature, or for `ids` and `displacement` all features) is in `stale()`, run
`update_with` (exit code 2 on an error; 130 on a cancel); no save. Points: suffix `.csv`
(header with the columns `X`, `Y`, `Z`, any order, other columns ignored; numbers by
`f64::from_str`) or `.npy` (`float64`, shape `(N, 3)`, C order; else exit code 2).
Output by its suffix: `.csv` with the header `X,Y,Z,<column>` (`value`, `gx,gy,gz`,
`unit_id`, `displacement`) and numbers written with `{}` of Rust (shortest text that
reads back to the same `f64`; NaN as `NaN`); `.npy` `float64 (N,)` or `(N, 3)`, or
`int64 (N,)` for `ids`. The output file is written to `<out>.tmp-<pid>`, then renamed.

`convert` (`src/convert.rs`): `loop_model_core::convert::convert_file`; prints the notes
and the differences to `out`; exit code 0, 1 (differences without
`--accept-differences`), 2 (error).

Example `packages/loop_model_cli/examples/evaluate_timing.rs` (OP16): arguments `RECIPE`;
prints `seconds <best of 5>`.

### D8. Command line tests (SC-007, SC-008, SC-014, SC-015; S7)

`packages/loop_model_cli/tests/cli.rs` (Rust, calls `run` and the built binary
`env!("CARGO_BIN_EXE_loop-model")`; the version 3 recipes come from the converter of the
golden cases `an_fault_throw` and `ex_basic_6_unconformities_and_faults` in a `tempfile`
folder):

- `build_writes_the_output_set_and_exit_0` (recipe, fields file, summary).
- `build_with_surfaces_and_block_model_writes_vtp_and_vti`.
- `blocked_features_give_exit_1_and_the_output_set` (a recipe with a cut on a boundary
  with no value, or a blocked fault: the T012 worker takes a case from
  `tests/update_fault.rs` or `tests/regions.rs` that gives `report.blocked`).
- `bad_recipe_gives_exit_2_one_line_and_no_output` (bad YAML, version 2 recipe: the text
  names `loop-model convert`, unknown data file, an output folder that exists without
  `--force`: the folder is unchanged, SC-008).
- `cancel_gives_exit_130_and_leaves_the_folder_as_it_was` (`poll` returns `true` at the
  first event; `OUT` held an earlier output set and `--force` was given: the old set is
  unchanged and no `OUT.tmp-*` stays).
- `interrupt_signal_gives_exit_130` (`#[cfg(unix)]`: spawn the binary with `--progress` on
  a recipe whose solves take more than 0.5 s each (bigger `nsteps`), read `err` until the
  first `start` line, send `kill -INT <pid>`; exit code 130; no `OUT`).
- `saved_fields_next_to_the_recipe_give_no_solve` (story 5.4: build twice; the second
  summary has an empty `built` list for the loaded features).
- `json_summary_parses_and_has_the_keys` (SC-015).
- `each_command_gives_help_with_exit_0` (SC-014).
- `evaluate_csv_and_npy_give_the_same_values` (SC-014, bit equality between the two
  formats).
- `the_binary_does_not_link_python` (SC-007: `otool -L` / `ldd` output has no
  `python`) and `build_runs_with_an_empty_environment` (`env_clear()`, exit 0 for the two
  cases).

### D9. In-process command of the Python package (FR-016; S6; OP7)

`packages/loop_model_core_py/src/cli.rs`: `#[pyfunction] fn _cli_main(py) -> PyResult<()>`:
reads `sys.argv[1:]`, runs `loop_model_cli::run` inside `py.detach`, with `poll` = `||
Python::attach(|py| py.check_signals().is_err())`, `out` = stdout, `err` = stderr; then
raises `SystemExit(code)`. `pyproject.toml` (binding): `[project.scripts] loop-model =
"loop_model_core:_cli_main"`.

Python test `tests/native/test_engine_cli.py::test_the_wheel_puts_loop_model_on_the_path`
(`shutil.which("loop-model")` in the `.venv`, `loop-model --help` exit 0).

### D10. Workflows (FR-016, FR-017, SC-009, SC-016; S7; OP12)

- `.github/workflows/model-core-wheels.yml`: replace the smoke step (it calls the
  removed `NativeModel`) with: keep the `FaultChain` restore check; then use a version 3
  recipe in the repository (the
  `an_fault_throw` version 3 recipe is copied into
  `packages/loop_model_core_py/tests_data/an_fault_throw/` with its data, by T014), runs
  `Model.from_file(...).update()`, `evaluate` at 10 points (finite values) and
  `loop-model --help` (exit 0). Add `packages/loop_io_core/**` and
  `packages/loop_model_cli/**` to the `paths` filter.
- New `.github/workflows/model-cli-release.yml`: `on: release: types: [published]` and
  `workflow_dispatch`; job `if: startsWith(github.event.release.tag_name,
  'loopstructural-native')`; matrix of the 5 platforms (targets
  `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu` on `ubuntu-24.04-arm`,
  `aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-pc-windows-msvc`);
  `cargo build --release -p loop-model-cli --target <t>`; archive
  `loop-model-<tag>-<platform>.tar.gz` (`.zip` on Windows); `gh release upload <tag>
  <archive> --clobber` with `permissions: contents: write`.

### D11. Documents (FR-019, FR-020; S7)

- `ROADMAP.md`, section "Rust-only modelling workflow (specs 016 on)": a dated line
  (2026-12-18): "Spec 028: the Python object is a new class `loop_model_core.Model`.
  `GeologicalModel` does not change in 1.x; a 2.0 spec decides any delegation. The
  package does not export `NativeModel` or `NATIVE_MODEL_VERSION`, so the native path of
  `GeologicalModel` stays off." And the retire condition: "A module of the retire list of
  spec 013 is removed only when (1) the owner gate of spec 008 for that module passes on
  the engine through `loop_model_core.Model`, and (2) the delegation decision of FR-019
  is made." The "Names" item of 2026-12-09 gets "(not taken: spec 028 uses `Model`)".
- `packages/loop_model_core_py/README.md`: the `Model` class, an example, the command
  line, and "which one to use": `GeologicalModel` for 1.x scripts and the features that
  the engine does not support; `Model` for version 3 recipes on the engine.
- `specs/README.md`: the row of 028.

## Components and files

**Engine (`packages/loop_model_core`)**

- `src/progress.rs` (new), `src/edit_json.rs` (new), `src/report_json.rs` (new),
  `src/convert.rs` (moved from `examples/convert_recipe/convert.rs`).
- `src/lib.rs`, `src/api.rs`, `src/error.rs`; `src/recipe.rs`, `src/relations.rs`,
  `src/history/mod.rs` (only a `Deserialize` derive if D4 needs one).
- `examples/convert_recipe/main.rs`, `examples/fault_frame_times.rs`.
- `tests/common/v3.rs`, `tests/history_read.rs`, `tests/recipe_read.rs`,
  `tests/engine_progress.rs` (new), `tests/edit_json.rs` (new).

**Command line (`packages/loop_model_cli`, new)**

- `Cargo.toml`, `src/lib.rs`, `src/main.rs`, `src/args.rs`, `src/build.rs`,
  `src/evaluate.rs`, `src/convert.rs`, `src/output.rs` (the OP10 folder rule and the
  summary), `examples/evaluate_timing.rs`, `tests/cli.rs`, `README.md`.

**Binding (`packages/loop_model_core_py`)**

- `Cargo.toml`, `pyproject.toml`, `README.md`, `loop_model_core.pyi` (new),
  `src/lib.rs`, `src/model.rs` (new), `src/errors.rs` (new), `src/values.rs` (new),
  `src/cli.rs` (new), `tests_data/an_fault_throw/` (new; the version 3 recipe and its
  data, for the wheel smoke test).

**Python tests (`tests/native`)**

- `tests/native/conftest_engine.py` is not used; fixtures go in
  `tests/native/engine_fixtures.py` (new): the version 3 recipes of the 3 golden cases
  (made with the `loop-model convert` binary into a session `tmp_path`), the path of the
  binary (`cargo build --release -p loop-model-cli` once per session; skip only when
  `cargo` is not on the path).
- `tests/native/test_engine_model.py` (new): stories 1 to 4, 6, 7 checks; SC-001,
  SC-005, SC-006, SC-011, SC-013, SC-017, SC-018.
- `tests/native/test_engine_edits.py` (new): SC-002 (12 kinds), story 2.
- `tests/native/test_engine_errors.py` (new): SC-003, SC-012, edge cases.
- `tests/native/test_engine_cli.py` (new): SC-014 Python side, D9 check.
- `tests/native/test_engine_timing.py` (new): SC-004 (marked `timing`; skipped unless
  `LOOP_TIMING=1`) and the pandas 1 million row measure.

**Workspace and CI**

- `Cargo.toml` (root), `pyproject.toml` (root), `.release-please-config.json`,
  `.github/workflows/model-core-wheels.yml`, `.github/workflows/model-cli-release.yml`
  (new).

**Documents**

- `ROADMAP.md`, `specs/README.md`, `specs/028-engine-python-object-cli/verification.md`
  (new, final wave).

## Test strategy

- Rust: `cargo test --release -p loop-model-core --test engine_progress --test edit_json`
  (serial and `--features parallel`); `cargo test --release -p loop-model-cli`; the full
  `loop-model-core` run (without `update_mesh_fault`) once at the end; clippy both ways for
  the changed crates; `cargo fmt --check`.
- Python: rebuild the extension with `maturin develop --release` in
  `packages/loop_model_core_py` (with `CARGO_TARGET_DIR=target/py`, `CONDA_PREFIX` unset,
  `VIRTUAL_ENV=.venv`) before the Python tests, then `.venv/bin/python -m pytest
  tests/native/test_engine_*.py`.
- Bit equality (SC-001, SC-014, FR-004, FR-022) is with 1 thread only. Solved values can
  differ by about 1e-9 between thread counts: no test compares solved values across
  thread counts bit for bit.
- Timing (SC-004) and the pandas measure: one run each, in the final wave, after a
  message to the managing session.
- SC-010: full `pytest` in `.venv` and in `.venv-nocore`, final wave.

## Requirement coverage

| Item | Covered by |
|---|---|
| FR-001 | D3 (`PyModel` holds one `Model`; no copy of the recipe); SC-017 test |
| FR-002 | D3 `from_file`/`from_text`/`from_dict`, options; D2 error text (OP11) |
| FR-003 | D3 `update`, D5 |
| FR-004 | D3 evaluation members; SC-001 test against the binary (OP9) |
| FR-005 | D3 `edit`, D4, D6 (mapping and pandas) |
| FR-006 | D3 read members (`recipe`, `history`, `stale`, `revision`, `boundary_values`); SC-013 |
| FR-007 | D3 `save`; story 3 tests |
| FR-008 | D3 surface and block model members (OP15) |
| FR-009 | D3 `errors.rs` (one subclass per `ModelError` variant, `EnginePanicError`, OP5) |
| FR-010 | D3 (`detach` around each engine call; `attach` only for the progress function) |
| FR-011 | D1; D3 `progress`/`cancel`; D7 130 |
| FR-012 | D6 `to_json_text` hook; SC-012 |
| FR-013 | D7 commands and formats; D2 converter |
| FR-014 | D7 exit codes, OP10 folder rule; D8 |
| FR-015 | D7 `--json`; D5 |
| FR-016 | D9 (command of the package), D10 release workflow |
| FR-017 | D3 in the existing wheel, `abi3-py39`, numpy only (D6: no pandas import) |
| FR-018 | D3 `ENGINE_VERSION`, `RECIPE_VERSION` |
| FR-019 | D3 separate class; D11 ROADMAP; no change in `LoopStructural/` |
| FR-020 | D11 ROADMAP lines; no module removed |
| FR-021 | D3 mutex inside `detach`, `progress`/`cancel` without the lock, copy and pickle `TypeError` |
| FR-022 | SC-001, SC-007, SC-014 tests |
| SC-001 | `test_engine_model.py::test_sc001_object_equals_rust_bit_for_bit` (3 cases, 1 thread, 4 kinds) |
| SC-002 | `test_engine_edits.py` (one test per kind, 12) |
| SC-003 | `test_engine_errors.py` (16 kinds incl. `Cancelled`, panic; OP6) |
| SC-004 | `test_engine_timing.py`, `evaluate_timing.rs` (OP16), final wave |
| SC-005 | `test_engine_model.py::test_sc005_a_second_thread_runs_during_an_update` |
| SC-006 | `test_engine_model.py::test_sc006_save_and_load_give_no_solve` |
| SC-007 | D8 `the_binary_does_not_link_python`, `build_runs_with_an_empty_environment`; `test_engine_cli.py::test_sc007_cli_fields_agree_with_the_object` (1e-8 x largest side) |
| SC-008 | D8 exit code tests and the folder checks |
| SC-009 | D10 smoke step (CI); local smoke in S8 (macOS arm64) |
| SC-010 | S8 full `pytest` both venvs; `tests/unit/test_public_api_contract.py` |
| SC-011 | D1 Rust test; `test_engine_model.py::test_sc011_cancel_keeps_the_edits` |
| SC-012 | `test_engine_errors.py::test_sc012_a_function_gives_a_type_error` (feature, profile, region) |
| SC-013 | `test_engine_model.py::test_sc013_read_access_changes_nothing` (also checks that the public members of `Model` other than `edit`, `update`, `cancel`, `save` and the class methods do not change `stale` or `revision`) |
| SC-014 | D8 tests; `test_engine_cli.py::test_sc014_evaluate_equals_the_object` |
| SC-015 | D8 `json_summary_parses_and_has_the_keys` |
| SC-016 | D10 (CI only); D9 path test locally |
| SC-017 | `test_engine_model.py::test_sc017_exports` |
| SC-018 | `test_engine_model.py::test_sc018_copy_and_pickle_give_a_type_error` |

Gaps: SC-009 and SC-016 are only partly checked locally (one platform); the 5-platform run
needs CI. `verification.md` records this.

## Cascade

- Spec 020: the version 2 error text changes (OP11); its tests change with it.
- The `convert_recipe` example stays; its code moves (OP8).
- No other spec changes.

## Handover

For later specs (the linearised Python functions, the `loop_link` adapter, a 2.0
delegation):

- Engine: `progress::{ProgressEvent, Stage, UpdateControl}`, `Model::update_with`,
  `ModelError::Cancelled { before }`; `convert::{convert, write, check, convert_file,
  Converted}`; `edit_json::edit_from_json`; `report_json::{update_report, impact}`.
- Command line: crate `loop-model-cli`, `loop_model_cli::run(args, cancel, poll, out,
  err) -> i32`; binary `loop-model` with `build`, `evaluate`, `convert`.
- Python: `loop_model_core.Model` (D3 members), `EngineError` and its subclasses,
  `EnginePanicError`, `ENGINE_VERSION = 1`, `RECIPE_VERSION = 3`, the `loop-model`
  command.
- A later spec that adds Python functions changes D6 `to_json_text` (the FR-012
  `TypeError`).
