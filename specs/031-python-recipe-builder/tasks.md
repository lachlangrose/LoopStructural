# Tasks: Build a recipe step by step in Python

**Input**: `specs/031-python-recipe-builder/` (`spec.md`, `plan.md`)
**Prerequisites**: `plan.md` (required), `spec.md`, spec 028 built (branch `feat/028-engine-python-object-cli`, commit `4e58257b`, not merged)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Orchestrator notes

- Run this file with the spec-orchestrator skill. It has the rules for the
  worktree, the sub agents, the checks and the commits.
- Waves: 8. Tiers: [S] = simple model, [M] = standard model.
- Do not start a task with "Blocked by".
- Build branch: `feat/031-python-recipe-builder`, made from the tip of
  `feat/028-engine-python-object-cli` (commit `4e58257b`). Worktree
  `/Users/lgrose/dev/LoopStructural-rs-031`. Rebase when 028 is merged.
- Open points: OP1 to OP12 take the recommended defaults (`plan.md` "Answers"). No task
  is blocked.
- No Rust file changes and no file in `LoopStructural/` changes (constitution: the public
  `GeologicalModel` API is a hard boundary). Python 3.9 target, `from __future__ import
  annotations`, numpy only (pandas is never imported in the package), numpy docstrings and
  type hints on each public function.
- Build commands: from the repository root: `ruff check LoopStructural packages`,
  `black --check <files>`, `.venv/bin/python -m pytest <file>`.
- Python extension: after T001, and before a Python test of the builder in a fresh worktree,
  build the engine package again: `cd packages/loop_model_core_py && env -u CONDA_PREFIX
  VIRTUAL_ENV=$PWD/../../.venv PATH=$PWD/../../.venv/bin:$PATH
  CARGO_TARGET_DIR=$PWD/../../target/py maturin develop --release`. Run one cargo or
  maturin command at a time.
- Solved values are compared with `threads=1` only (spec 028 note).
- Hot files (chains): `packages/loop_model_core_py/python/loop_model_core/builder.py`
  (T001, T010, T011, T016, T019); `tests/native/test_recipe_builder.py` (T001, T009, T015,
  T018); `tests/native/test_recipe_builder_build.py` (T014, T017);
  `tests/model_golden/cases.py` and `tests/model_golden/test_cases.py` (T006, T012);
  `specs/031-python-recipe-builder/verification.md` (T013, T033).
- Golden references: the files of `tests/model_golden/cases/an_onlap_unconformity/` come
  only from the regenerate command of spec 008 (T013). The pull request body must have the
  `Golden-reference-reason:` line that T013 records in `verification.md`.
- Long runs: the `golden_slow` tests of T014, T017 and T031 and the `example_gallery` run
  take many minutes. Run them in the background.

## Phase 1: Setup

- [x] T001 [Setup] [M] Change the engine package to the mixed maturin layout with a builder stub (S1, D1, OP1).
  - Files: `packages/loop_model_core_py/pyproject.toml`, `packages/loop_model_core_py/loop_model_core.pyi`, `packages/loop_model_core_py/python/loop_model_core/loop_model_core.pyi`, `packages/loop_model_core_py/python/loop_model_core/__init__.py`, `packages/loop_model_core_py/python/loop_model_core/py.typed`, `packages/loop_model_core_py/python/loop_model_core/builder.py`, `tests/native/test_recipe_builder.py`
  - Needs: none
  - Wave: 1
  - Done when: `test_package_exports` in `tests/native/test_recipe_builder.py` fails on the
    old layout; after the `maturin develop --release` rebuild (orchestrator notes),
    `.venv/bin/python -m pytest tests/native/test_engine_*.py tests/native/test_recipe_builder.py`
    passes with no change to the `test_engine_*.py` files, and `loop-model --help` runs.
  - Context: `[tool.maturin]`: add `python-source = "python"`, set `module-name =
    "loop_model_core.loop_model_core"`, keep `manifest-path = "Cargo.toml"`. Keep
    `loop-model = "loop_model_core:_cli_main"`. `git mv loop_model_core.pyi
    python/loop_model_core/loop_model_core.pyi` (no content change). `py.typed` is empty.
    `__init__.py` imports from `.loop_model_core`: ENGINE_VERSION, FAULT_KERNEL_VERSION,
    RECIPE_VERSION, BlockedError, BuildError, CallbackError, CancelledError, CoreError,
    DataError, EditError, EngineError, EnginePanicError, FaultChain, GridField,
    InstructionsError, InUseError, Model, NoCallbackError, NoConvergenceError,
    PendingEditsError, RecipeError, RecipeVersionError, UnknownFeatureError,
    UnsupportedEventsError, _cli_main, _engine_error_for_test, _panic_for_test; then `from
    .builder import FeatureHandle, RecipeBuilder`; `__all__` = the names with no leading `_`.
    `builder.py` stub: classes `FeatureHandle` and `RecipeBuilder` whose `__init__` raises
    `NotImplementedError`. The test uses `pytest.importorskip("loop_model_core")`, checks each
    old name is an attribute, `loop_model_core.Model is loop_model_core.loop_model_core.Model`,
    and that `RecipeBuilder` and `FeatureHandle` are exported. No Rust change.

- [x] T002 [Setup] [S] Move the examples into `examples/v1/` with no content change (FR-015, SC-005, D10).
  - Files: `examples/`
  - Needs: none
  - Wave: 1
  - Done when: `git diff --cached -M --stat` shows only renames at 100 % similarity, and
    `ls examples` shows only `v1`.
  - Context: Commands only: `git mv examples/1_basic examples/v1/1_basic`, the same for
    `2_fold`, `3_fault`, `4_advanced`, and `git mv examples/README.rst
    examples/v1/README.rst` (make `examples/v1` first). Change no file content. Do not edit
    any other file: the path updates are T006, T007 and T008.

- [x] T003 [P] [Setup] [M] CI jobs and the `docs_built` marker (SC-001, SC-002, SC-004, SC-006, SC-007, D13).
  - Files: `.github/workflows/model-golden.yml`, `.github/workflows/documentation.yml`, `pyproject.toml`
  - Needs: none
  - Wave: 1
  - Done when: `.venv/bin/python -m pytest --markers` lists `docs_built`, and
    `.venv/bin/python -c "import yaml,sys; [yaml.safe_load(open(f)) for f in sys.argv[1:]]"
    .github/workflows/model-golden.yml .github/workflows/documentation.yml` passes.
  - Context: `model-golden.yml`, example job (`pytest -m example_gallery tests/examples`):
    add `./packages/loop_model_core_py` to its `pip install` line (the runner has cargo;
    maturin builds from source). `golden-slow` job: add `./packages/loop_model_core_py` to
    its `pip install` line, and add matrix shard 5: `paths:
    tests/native/test_recipe_builder_build.py tests/native/test_builder_examples_golden.py`,
    `select: ""`, `timeout: 60` (shard 4 is full); update the job header comment. `documentation.yml`: the install line becomes `pip install
    ./packages/loop_model_core_py -e .[docs]`; after the `make -C docs html` step add a step
    `pytest tests/examples/test_gallery_pairs.py -m docs_built`. Root `pyproject.toml`: add the
    marker `"docs_built: needs the built docs; run in the documentation job"` next to
    `golden_slow` and `example_gallery`, and change `addopts` to `--import-mode=importlib -m
    "not golden_slow and not example_gallery and not docs_built"`.

## Phase 2: Foundation

- [x] T004 [P] [Found] [M] Write the table module `_builder_table.py` (D7, FR-001, FR-005, FR-006).
  - Files: `packages/loop_model_core_py/python/loop_model_core/_builder_table.py`
  - Needs: T001
  - Wave: 2
  - Done when: `ruff check packages/loop_model_core_py` passes and `.venv/bin/python -c
    "from loop_model_core._builder_table import read_table, merge, inline, dropped_rows"`
    passes. T009 tests it through the builder.
  - Context: Signatures: `class _Columns` (`names: list[str]`, `data: dict[str,
    np.ndarray]`, `__len__`); `read_table(table, method, argument, required) -> _Columns`;
    `merge(model, own: Mapping[str, _Columns], groups: Mapping[str, GroupRanges]) -> _Columns
    | None`; `inline(columns) -> dict` (`{"columns": [...], "data": [[...]]}`);
    `dropped_rows(model, name) -> int`; private dataclass `GroupRanges` (unit names, lower
    and upper limits). A table is a column mapping or an object with `.columns` (duck type;
    no pandas import); copy at the call. Missing columns: `ValueError("<method>: the argument
    '<argument>' has no column(s) X, Y")`. `merge` drops model rows with an own-row name,
    appends own rows (column union, missing cell empty), and applies rule R8 to group rows
    (plan D5 "Group rows"; `val` row -> `kind="value"` and the unit whose range holds it,
    else the first unit; vector row (nx, ny, nz, gx, gy, gz, strike, dip, polarity) ->
    `kind="orientation"`, first unit; both -> two rows; neither -> dropped with one
    `UserWarning`; a value in tangent, interface, l, u, pair_id -> `ValueError` naming the
    column; `feature_name` cell empty; add `unit`, `kind` columns only when a group exists).
    `inline`: NaN or None -> None; numpy numbers -> Python numbers; no rounding (SC-004).

- [x] T005 [P] [Found] [M] Write the golden compare helper `builder_golden.py` (D14, SC-001).
  - Files: `tests/native/builder_golden.py`
  - Needs: T001
  - Wave: 2
  - Done when: `ruff check tests/native/builder_golden.py` passes, and a short script that
    loads `tests/model_golden/cases/an_fault_throw/recipe.yaml` with `Model.from_file`,
    calls `update()` and `compare_to_reference(model, "an_fault_throw")` prints the result
    (record it; an empty list is the expected pass).
  - Context: `def compare_to_reference(model: Model, case_id: str, *, ids: bool = True) ->
    list[str]`. Reference: `tests/model_golden/cases/<case_id>/reference.npz` (`ids` on
    `GRID_CELLS` (100, 100, 50), `surface::<feature>@<level>` vertices, `displacement::<fault>`
    on `DISPLACEMENT_CELLS`). Tolerances: `TIERS["re-solve"]` (position 1e-3 of the box
    size, id disagreement 0.005, displacement 1e-3 of the box size). Box from the case
    `recipe.yaml`; cell centres from `measures.cell_centres` with
    `types.SimpleNamespace(bounding_box=...)`; surface distance from `measures._distance`
    with an adapter whose `evaluate_value`/`evaluate_gradient` call `Model.evaluate` and
    `Model.gradients`; displacement from `Model.displacement(points, fault=name)`; ids from
    `Model.unit_ids`. A surface of a feature that the engine does not know
    (`UnknownFeatureError`) is skipped and named in a note. Return the failed measures as
    text. Numpy docstring and type hints.

- [x] T006 [P] [Found] [S] Point the golden example paths to `examples/v1/` (D10).
  - Files: `tests/model_golden/cases.py`, `tests/model_golden/test_cases.py`
  - Needs: T002
  - Wave: 2
  - Done when: `.venv/bin/python -m pytest tests/model_golden/test_cases.py` passes.
  - Context: `cases.py` line 78: `_EXAMPLES = "examples/"` becomes `_EXAMPLES =
    "examples/v1/"`. `test_cases.py`: each of the 14 paths in `FR001_SOURCES`
    (`"examples/1_basic/plot_2_surface_modelling.py"` and the others) becomes
    `"examples/v1/..."`. Do not change any `reference.json` (its `source` is history).

- [x] T007 [P] [Found] [S] Make the example gallery test find `examples/v1` and `examples/v2` (SC-002, D10).
  - Files: `tests/examples/test_example_gallery.py`
  - Needs: T002
  - Wave: 2
  - Done when: `.venv/bin/python -m pytest tests/examples/test_example_gallery.py
    --collect-only -m example_gallery -q` lists 20 ids that start with `v1/`, and
    `.venv/bin/python -m pytest tests/examples/test_example_gallery.py` passes.
  - Context: Line 13: `EXAMPLES = sorted((REPO / "examples").glob("*/plot_*.py"))` becomes
    `EXAMPLES = sorted((REPO / "examples").glob("v[12]/*/plot_*.py"))`. The ids stay
    `str(p.relative_to(REPO / "examples"))` (for example `v1/1_basic/plot_2_surface_modelling.py`).

- [x] T008 [P] [Found] [S] Point the benchmark text to `examples/v1/` (D10).
  - Files: `benchmarks/native_build/timing.py`, `benchmarks/native_folds/timing.py`
  - Needs: T002
  - Wave: 2
  - Done when: `git grep -n "examples/[0-9]" benchmarks/native_build/timing.py
    benchmarks/native_folds/timing.py` gives no line, and `ruff check` of both files passes.
  - Context: `native_build/timing.py` line 154: `examples/1_basic/plot_2_surface_modelling.py`
    becomes `examples/v1/1_basic/plot_2_surface_modelling.py` (leave
    `examples/claudius_fdi_comparison.py` as it is). `native_folds/timing.py` line 8:
    `examples/2_fold/plot_2_refolded_folds.py` becomes
    `examples/v1/2_fold/plot_2_refolded_folds.py`. Text only.

## Phase 3: User story 1, build a faulted model with method calls (priority P1)

- [x] T009 [P] [US1] [M] Tests with no solve for story 1 (FR-001, FR-002, FR-004 to FR-008, FR-011, FR-012, FR-018, FR-020, edge cases, D15).
  - Files: `tests/native/test_recipe_builder.py`
  - Needs: T001
  - Wave: 2
  - Done when: `.venv/bin/python -m pytest tests/native/test_recipe_builder.py` fails on the
    T001 stub (only `test_package_exports` passes), then passes after T010 and T011.
  - Context: API of plan D3 (constructor, `add_foliation`, `add_fault`, `add_unconformity`,
    `add_onlap_unconformity`, `to_dict`, `check`, `build`, `save`). Tests from plan D15:
    box only and box with table; `nsteps` default for (0,0,0)-(1000,1000,500) is
    (28, 28, 14); only required arguments give no `settings` key; each named argument goes
    to its key (D6 table); history order of a mixed call list and erode/onlap positions (D5);
    own rows replace model rows with a `UserWarning` that has the name and count (FR-006);
    one test per row of the D6 unsupported table (`index`, `splayregion`, `data_region`,
    `damp`, `fault_extent`, `fault_influence`, `fault_vectical_radius`, `faultfunction`
    object, `faults` with `units`); unknown keyword `interpolator_type` gives `TypeError` with
    "did you mean 'interpolatortype'"; duplicate name names both; wrong types; `nsteps` item
    < 2; `Model.from_dict(b.to_dict())` loads; one recipe with each key of
    `_FOLIATION_SETTINGS` and `_FAULT_SETTINGS` loads; `save` to `.yaml` and `.json` then
    `Model.from_file`; a change after `to_dict` does not change the first mapping; name and
    handle give equal `to_dict()`; missing table columns; `build` with no feature gives
    `ValueError`; unconformity on a foliation with no `units` gives `ValueError` (OP3);
    D5 unit drop warnings. Use `pytest.importorskip("loop_model_core")`.

- [x] T010 [US1] [M] Write the builder core: handles, constructor, foliations, faults and output (D2, D3, D4, D6, D8; FR-001, FR-002, FR-004 to FR-012, FR-018, FR-020).
  - Files: `packages/loop_model_core_py/python/loop_model_core/builder.py`
  - Needs: T004, T009
  - Wave: 3
  - Done when: the T009 tests for the box, tables, foliations with no `units`, faults,
    argument checks, `to_dict`, `check`, `save` and handles pass
    (`.venv/bin/python -m pytest tests/native/test_recipe_builder.py -k "not unconformity and
    not units"`), and `ruff check packages/loop_model_core_py` passes.
  - Context: `FeatureHandle` (`__slots__ = ("name", "kind")`, `__str__` = name, `__repr__`
    `"FeatureHandle('strati', kind='foliation')"`, `__eq__`/`__hash__` on name and kind).
    `_name_of(value, method, argument) -> str` (str or handle, else `TypeError`). Settings
    sets as frozensets: copy the keys of ScalarSettings, FaultSettings, FrameSettings,
    FoldedFoliationSettings (34 keys) and FoldedFoldFrameSettings (33 keys) from
    `packages/loop_model_core/src/recipe.rs` (plan D6 lists the first three). `_SCHEMA =
    "LoopStructural.GeologicalModelRecipe"`, version 3. A key goes into the recipe only when
    the user gave it (FR-018). Foliation with no units: `faults` = the user list, else the
    faults added after it, youngest first (OP2). `faultfunction`: "BaseFault"/"BaseFault3D"
    -> `profile: {"type": ...}`, a mapping is copied. `build`: `ValueError("build: the
    builder has no feature")` when empty; `Model.from_dict(self.to_dict(), threads=threads)`,
    `update()`, one `UserWarning` per `report["warnings"]` item. `check`: `from_dict` only,
    never `update`. `save`: `Model.from_dict(...).save(path, fields=False)`. `basement`
    None/False/mapping rules of D3. Do not catch engine errors (D8). Leave the `units`,
    `base_value` and unconformity bodies as `NotImplementedError` for T011.

- [x] T011 [US1] [M] Write groups and unconformities (D5; FR-002, FR-004; OP3, OP4).
  - Files: `packages/loop_model_core_py/python/loop_model_core/builder.py`
  - Needs: T010
  - Wave: 4
  - Done when: `.venv/bin/python -m pytest tests/native/test_recipe_builder.py` passes, and
    `ruff check packages/loop_model_core_py` passes.
  - Context: Plan D5 in full. `units` items: str or mapping with `name` (required),
    `thickness`, `id`, `colour`. Ranges: `lower[0] = base` (`base_value`, default 0.0),
    `upper[k] = lower[k] + thickness[k]` (missing or infinite -> inf). Unit event `{"kind":
    "unit", "name", "id"?, "colour"?, "thickness"? (finite only)}`; the first unit has
    `"group": {"name": <feature>, "base_value"?, "settings"? | "feature"?}`. Erode:
    `{"kind": "unconformity", "name": "<feature>_unconformity", "type": "erode"}` directly
    before the group's first unit; base becomes `value`; units with `upper <= value` dropped
    with one `UserWarning`; the first kept unit gets thickness `upper - value`. Onlap: name
    `"<feature>_onlap"`, `"type": "onlap"`, directly after the last unit; units with `lower
    >= value` dropped; the last kept unit gets `value - lower`. `ValueError` when: feature is
    not a group (names the method, `feature`, and "give `units` to add_foliation"); a second
    unconformity of the same kind; `base_value` given and not `value`; no unit left. Pass
    `GroupRanges` to `merge` (rule R8). `faults` with `units` -> `ValueError`.

- [x] T012 [P] [US1] [M] Add the analytic golden case `an_onlap_unconformity` (OP5, D15).
  - Files: `tests/model_golden/analytic.py`, `tests/model_golden/cases.py`, `tests/model_golden/test_cases.py`
  - Needs: T006
  - Wave: 3
  - Done when: `.venv/bin/python -m pytest tests/model_golden/test_cases.py
    tests/model_golden/test_analytic.py -k onlap` passes with the v1 Python build of the
    case (the reference files come in T013).
  - Context: `analytic.py`: `_onlap_unconformity() -> GeologicalModel` in the style of
    `_erosional_unconformity` (line 217): two flat groups, `lower` (units `lower_0`
    thickness 100, `lower_1` thickness 100, base 0) and `upper` (units `upper_0`,
    `upper_1`), v1 `model.add_onlap_unconformity(lower, 200)` on the older group; a check
    `_check_onlap(model) -> List[AnalyticCheck]` (the extents of the two groups and the unit
    ids at 5 heights); entries `"onlap_unconformity"` in `MODELS` and `_CHECKS`.
    `cases.py`: add `"onlap_unconformity"` to the names of `ANALYTIC_CASES`. `test_cases.py`:
    add `"an_onlap_unconformity"` to `ANALYTIC_IDS`. Do not write files under
    `tests/model_golden/cases/`.

- [x] T013 [US1] [M] Make the reference of `an_onlap_unconformity` with the regenerate command (OP5, spec 008 process).
  - Files: `tests/model_golden/cases/an_onlap_unconformity/`, `specs/031-python-recipe-builder/verification.md`
  - Needs: T012
  - Wave: 4
  - Done when: `.venv/bin/python -m tests.model_golden.regenerate --case
    an_onlap_unconformity` (check mode) passes after the write, and `verification.md` has the
    line `Golden-reference-reason: new analytic case an_onlap_unconformity for the spec 031
    onlap scenario (onlap on the older group)` under "Pull request body".
  - Context: Write command: `.venv/bin/python -m tests.model_golden.regenerate --write --case
    an_onlap_unconformity --reason "new analytic case an_onlap_unconformity for the spec 031
    onlap scenario"`. It writes `recipe.yaml`, `data.csv`, `reference.json`,
    `reference.npz`, `surfaces.npz`. Do not edit these files by hand. Do not regenerate any
    other case: `git status tests/model_golden/cases` must show only the new folder. The
    `reference-reason` CI job reads the `Golden-reference-reason:` prefix
    (`tests/model_golden/reference_reason.py`) from the pull request body.

- [x] T014 [US1] [M] Tests with a solve for story 1 (scenarios 1, 3 to 7; FR-009, FR-010, FR-012, FR-018; SC-001, SC-004; D15).
  - Files: `tests/native/test_recipe_builder_build.py`
  - Needs: T005, T011, T013
  - Wave: 5
  - Done when: `.venv/bin/python -m pytest tests/native/test_recipe_builder_build.py` passes
    and `.venv/bin/python -m pytest -m golden_slow tests/native/test_recipe_builder_build.py`
    passes (run it in the background).
  - Context: Scenario 1: a builder of `an_fault_throw` (data from
    `tests.model_golden.analytic.MODELS["fault_throw"]().data`) and
    `compare_to_reference(model, "an_fault_throw") == []`; `tmp_path` working folder gets no
    file. Scenario 3: build, change the builder, build again; the first model's values do not
    change. Scenario 4/SC-004: `build()`, `Model.from_dict(to_dict())` and
    `save`+`Model.from_file` give equal values at 1,000 points (difference 0, `threads=1`).
    Scenario 5: a fault that names a missing feature -> `check()` raises the loader error that
    names both; a valid builder -> `check()` returns `None`. Scenario 6: no `nelements` key
    vs `nelements=500`; both build. Scenario 7: builder of `an_onlap_unconformity` (onlap on
    the older group), `ids=True`. `an_erosional_unconformity` with `ids=True`.
    `test_sc004_one_million_rows` (`@pytest.mark.golden_slow`): `nsteps` (5, 5, 5), 1,000,000
    rows, `build()` equals `Model.from_dict(to_dict())`. Use `pytest.importorskip`.

## Phase 4: User story 2, folds and other fault relations (priority P2)

- [x] T015 [US2] [M] Tests with no solve for story 2 (FR-003, FR-007, FR-008, FR-020; D6, D15).
  - Files: `tests/native/test_recipe_builder.py`
  - Needs: T009
  - Wave: 3
  - Done when: the new tests fail before T016 (`.venv/bin/python -m pytest
    tests/native/test_recipe_builder.py -k "fold or splay or abut or domain"`), then pass
    after T016.
  - Context: API of plan D3 story 2: `add_fold_frame`, `add_folded_foliation`
    (`fold_frame=None` takes the last fold frame or folded fold frame; none ->
    `ValueError`), `add_folded_fold_frame`, `add_domain_fault(name, *, positive=(),
    negative=(), ...)` (OP7: event `{"kind": "domain_fault", "feature", "positive",
    "negative"}` at the call position), `add_abutting_fault(fault, abutting_fault, *,
    positive=True)` (OP11: `abuts: [{"fault": ..., "side": 1 or -1}]` on `fault`),
    `add_fault(..., splay=)` -> `splays: [name]`. A folded foliation with `units` gives a
    `folded_foliation` feature and a group block with `"feature": name` and no `settings`.
    Each argument goes to its key (D6); handles and names give equal recipes; one recipe with
    each key of `_FRAME_SETTINGS`, `_FOLDED_FOLIATION_SETTINGS`, `_FOLDED_FRAME_SETTINGS`
    loads through `Model.from_dict`; a builder that uses every method loads.

- [x] T016 [US2] [M] Write the story 2 methods (D3, D6; FR-003; OP7, OP11).
  - Files: `packages/loop_model_core_py/python/loop_model_core/builder.py`
  - Needs: T011, T015
  - Wave: 5
  - Done when: `.venv/bin/python -m pytest tests/native/test_recipe_builder.py` passes, and
    `ruff check packages/loop_model_core_py` passes.
  - Context: The signatures of plan D3 for `add_fold_frame`, `add_folded_foliation`,
    `add_folded_fold_frame`, `add_domain_fault`, `add_abutting_fault` and the `splay`
    argument of `add_fault`. Settings sets: fold frame -> `_FRAME_SETTINGS`, folded foliation
    -> `_FOLDED_FOLIATION_SETTINGS`, folded fold frame -> `_FOLDED_FRAME_SETTINGS`, domain
    fault -> `_FOLIATION_SETTINGS`. Features: `fold_frame`, `folded_foliation {fold_frame}`,
    `folded_fold_frame {fold_frame}`, `domain_fault {name}`. A fold frame and a folded fold
    frame add no history event. The builder does not check that a referenced feature exists
    (the loader error names both). Handle kinds: "fold_frame", "folded_foliation",
    "folded_fold_frame", "domain_fault".

- [x] T017 [US2] [M] Tests with a solve for story 2 (independent test of story 2; SC-001; D15).
  - Files: `tests/native/test_recipe_builder_build.py`
  - Needs: T014, T016
  - Wave: 6
  - Done when: `.venv/bin/python -m pytest tests/native/test_recipe_builder_build.py -k "fold
    or splay or abut or domain"` passes.
  - Context: One test each: builders of the analytic cases `an_fold`, `an_fault_splay`,
    `an_abutting_fault`, `an_domain_fault` with data from
    `tests.model_golden.analytic.MODELS[<name>]().data` and the v1 calls of the functions
    `_fold`, `_fault_splay`, `_abutting_fault`, `_domain_fault` in
    `tests/model_golden/analytic.py`, in age order (OP2). Each asserts
    `compare_to_reference(model, "<case id>") == []` (`tests/native/builder_golden.py`). Take
    the settings that differ from the engine defaults from
    `tests/model_golden/cases/<case id>/recipe.yaml` (OP9). The `an_domain_fault` test also
    checks the `positive` and `negative` sides (OP7). `threads=1`.

## Phase 5: User story 4, see the builder in a notebook (priority P3)

- [x] T018 [US4] [S] Tests of the text and HTML display (FR-013, FR-014, story 4).
  - Files: `tests/native/test_recipe_builder.py`
  - Needs: T015
  - Wave: 4
  - Done when: `.venv/bin/python -m pytest tests/native/test_recipe_builder.py -k display`
    fails before T019, then passes after T019.
  - Context: A builder with a box, a 6-row table, a fault `f` (3 own rows, interpolatortype
    "FDI") and a foliation `s` (no interpolatortype). `repr(b)` first line starts with
    `RecipeBuilder: box (`; it has `History (oldest first):` and `Features:`; the feature
    lines hold `f  fault  FDI  3 rows` and `s  foliation  engine default`, `f` before `s`.
    `b._repr_html_()` has one `<table>` with header cells `name`, `kind`, `method`, `rows`,
    one `<tr>` for each feature in call order, one `<ol>` for the history, and a name with
    `<` is escaped (`html.escape`).

- [x] T019 [US4] [M] Write the text and HTML display (D9; FR-013, FR-014).
  - Files: `packages/loop_model_core_py/python/loop_model_core/builder.py`
  - Needs: T016, T018
  - Wave: 6
  - Done when: `.venv/bin/python -m pytest tests/native/test_recipe_builder.py` passes, and
    `ruff check packages/loop_model_core_py` passes.
  - Context: `__repr__` lines: `RecipeBuilder: box (x0, y0, z0) to (x1, y1, z1), nsteps (a,
    b, c), <n> table rows`; `History (oldest first):` then `  <i>. <kind> <name>` (a unit
    line also gives its group); `Features:` then `  <name>  <kind>  <method>  <rows> rows`
    in call order. `<method>` is the `interpolatortype` setting or `engine default`. `<rows>`
    is the row count after the merge (a group: the `unit` rows of its units).
    `_repr_html_`: one `<table>` for the box, one `<ol>` for the history, one `<table>` with
    header `name, kind, method, rows` and one `<tr>` per feature. `html.escape` on names. No
    plot.

## Phase 6: User story 3, compare v1 and v2 examples (priority P1)

- [x] T020 [P] [US3] [S] Keep the v1 gallery folder and add the v2 gallery (FR-019, SC-007, D12).
  - Files: `docs/source/conf.py`, `docs/source/index.rst`
  - Needs: T002
  - Wave: 2
  - Done when: `.venv/bin/python -c "import ast; ast.parse(open('docs/source/conf.py').read())"`
    passes, and `git grep -n "_auto_examples_v2/index" docs/source/index.rst` gives one line.
  - Context: In `sphinx_gallery_conf` (lines 136 and 137): `"examples_dirs":
    ["../../examples/v1", "../../examples/v2"]` and `"gallery_dirs": ["_auto_examples",
    "_auto_examples_v2"]`. Keep the other keys. `index.rst`: add `_auto_examples_v2/index`
    on the line after `_auto_examples/index` (line 135), same indent. No redirect extension.
    The page `_auto_examples/1_basic/plot_2_surface_modelling.html` and the label
    `sphx_glr__auto_examples_2_fold_plot_3_p2_fold.py` must not change.

- [x] T021 [P] [US3] [M] Write the v2 gallery READMEs with the list of examples with no twin (FR-016, FR-017, D11).
  - Files: `examples/v2/README.rst`, `examples/v2/1_basic/README.rst`, `examples/v2/2_fold/README.rst`, `examples/v2/3_fault/README.rst`, `examples/v2/4_advanced/README.rst`
  - Needs: T002
  - Wave: 2
  - Done when: `.venv/bin/python -m docutils examples/v2/README.rst /dev/null` (or
    `rst2html.py`) gives no error, and the README has 3 list lines and the FR-017 notes.
  - Context: Root README: gallery title, how v2 differs from v1 (the builder on the Rust
    engine, `build()` gives a `Model`), the age order rule (OP2: call the methods oldest
    first; a fault displaces the features added before it), the unconformity rule (OP3: an
    unconformity needs a foliation with `units`), and a section "Examples with no v2 twin"
    with one line per entry in the form ``- ``<v1 path>``: <reason>``:
    `3_fault/plot_4_updating_fault_geometry.py` (changes a v1 model after the build; no edit
    of a built model), `4_advanced/plot_2_using_logging.py` (logging of the Python engine),
    `4_advanced/plot_4_2d_interpolation_comparison.py` (Python 2D interpolators; the engine
    has no 2D model). FR-017 notes in the same form: `1_basic/plot_6...` and
    `plot_7...` (`nconf` gets one unit; unit ids differ, OP6), `1_basic/plot_9...` (the
    patched v1 method is v1 only, OP8), `2_fold/plot_2...` (`damp` not supported, `solver="lu"`
    left out), `2_fold/plot_3...` (no tetrahedron count). Each category README: the title of
    the v1 category README in `examples/v1/<cat>/README.rst` with "(v2)".

- [x] T022 [US3] [M] Write the gallery pair tests (SC-003, SC-006, SC-007, D13).
  - Files: `tests/examples/test_gallery_pairs.py`
  - Needs: T003, T020
  - Wave: 3
  - Done when: `.venv/bin/python -m pytest tests/examples/test_gallery_pairs.py` runs the 2
    fast tests (`test_v1_gallery_keeps_the_old_folder` passes;
    `test_each_v1_example_has_a_twin_or_a_list_line` fails until the twins exist), and
    `.venv/bin/python -m pytest -m docs_built tests/examples/test_gallery_pairs.py` skips
    both docs tests when `docs/build/html` does not exist.
  - Context: `test_each_v1_example_has_a_twin_or_a_list_line` (fast): each
    `examples/v1/*/plot_*.py` has `examples/v2/<same relative path>` or a line
    ``- ``<cat>/<file>``: <reason>`` in `examples/v2/README.rst`; each list line names a v1
    file that exists. `test_v1_gallery_keeps_the_old_folder` (fast): read
    `docs/source/conf.py` with `ast` (no Sphinx import), find `sphinx_gallery_conf`, and
    check `examples_dirs[i] == "../../examples/v1"` pairs with `gallery_dirs[i] ==
    "_auto_examples"`. `test_old_pages_exist` (`@pytest.mark.docs_built`): each v1 example
    has `docs/build/html/_auto_examples/<cat>/<stem>.html`.
    `test_twins_draw_the_same_number_of_figures` (`docs_built`): for each twin the count of
    `sphx_glr_<stem>_*.png` in `docs/build/html/_auto_examples/<cat>/images` equals the count
    in `_auto_examples_v2/<cat>/images`. Both `docs_built` tests call `pytest.skip` when
    `docs/build/html` is missing.

- [x] T023 [P] [US3] [M] Twins of the v1 data preparation, visualisation and exporting examples (FR-016, SC-002, SC-006).
  - Files: `examples/v2/1_basic/plot_1_data_preparation.py`, `examples/v2/1_basic/plot_3_model_visualisation.py`, `examples/v2/1_basic/plot_8_exporting.py`
  - Needs: T007, T016
  - Wave: 6
  - Done when: `MPLBACKEND=Agg PYVISTA_OFF_SCREEN=true .venv/bin/python -m pytest -m
    example_gallery tests/examples/test_example_gallery.py -k "v2 and 1_basic and (plot_1 or
    plot_3 or plot_8)"` passes.
  - Context: Same file names as `examples/v1/1_basic/`. Same data and the same kinds of
    output as the v1 file, and the same number of drawn figures (count the v1 plot calls;
    SC-006). sphinx-gallery format (a module docstring with a title). Use
    `from loop_model_core import RecipeBuilder`; build with `build()`; draw with pyvista and
    matplotlib from `Model.isosurfaces`, `Model.stratigraphic_surfaces`,
    `Model.fault_surfaces`, `Model.block_model`, `Model.evaluate` and the data points.
    plot_1: the same table preparation, then `add_foliation`. plot_3: views from the engine
    surfaces and block model in pyvista, not `Loop3DView`. plot_8: the engine surfaces
    become pyvista meshes saved as `.vtk` in the working folder. Call the builder methods in
    age order (OP2).

- [x] T024 [P] [US3] [M] Twins of the v1 basic golden examples 2, 4 and 5 (FR-016, SC-001, SC-002, OP9).
  - Files: `examples/v2/1_basic/plot_2_surface_modelling.py`, `examples/v2/1_basic/plot_4_multiple_groups.py`, `examples/v2/1_basic/plot_5_using_stratigraphic_column.py`
  - Needs: T007, T016
  - Wave: 6
  - Done when: `MPLBACKEND=Agg PYVISTA_OFF_SCREEN=true .venv/bin/python -m pytest -m
    example_gallery tests/examples/test_example_gallery.py -k "v2 and 1_basic and (plot_2 or
    plot_4 or plot_5)"` passes, and the task report lists, for each case, the settings that
    the twin gives.
  - Context: The rules of T023 (same data, same outputs, same figure count, age order). Each
    twin sets a module dict `golden_models: dict[str, Model]` (case id -> built model) with a
    comment "for the tests (spec 031 SC-001)". Cases: plot_2 -> `ex_basic_2_surface_modelling`
    (a foliation with `units` from the column of the example); plot_4 ->
    `ex_basic_4_multiple_groups` (each foliation gets one unit, OP3); plot_5 ->
    `ex_basic_5_using_stratigraphic_column`. OP9: give each setting that differs from the
    engine default, copied from `tests/model_golden/cases/<case id>/recipe.yaml` (for example
    `interpolatortype`, `nelements`, `regularisation`, `cpw`, `npw`, `nsteps`); compare the
    twin `to_dict()` with that recipe and list the settings given.

- [x] T025 [P] [US3] [M] Twins of the v1 basic examples 6 and 7 (FR-016, SC-001, OP6, OP9).
  - Files: `examples/v2/1_basic/plot_6_unconformities_and_faults.py`, `examples/v2/1_basic/plot_7_fault_parameters.py`
  - Needs: T007, T016
  - Wave: 6
  - Done when: `MPLBACKEND=Agg PYVISTA_OFF_SCREEN=true .venv/bin/python -m pytest -m
    example_gallery tests/examples/test_example_gallery.py -k "v2 and 1_basic and (plot_6 or
    plot_7)"` passes, and the task report lists the settings that each twin gives.
  - Context: The rules of T023 and the `golden_models` dict of T024. Cases: plot_6 ->
    `ex_basic_6_unconformities_and_faults`; plot_7 -> `ex_basic_7_fault_parameters_a`,
    `_b`, `_c`, `_d` (one key per case). `nconf` gets one unit, because an unconformity needs
    a group (OP3); its unit ids differ from v1 by design (OP6). Use `add_onlap_unconformity`
    on the older group (OP4). OP9: copy the settings that differ from the engine defaults
    from `tests/model_golden/cases/<case id>/recipe.yaml` and list them.

- [x] T026 [P] [US3] [M] Twin of the v1 unconformity stack performance example (FR-016, OP8).
  - Files: `examples/v2/1_basic/plot_9_unconformity_stack_performance.py`
  - Needs: T007, T016
  - Wave: 6
  - Done when: `MPLBACKEND=Agg PYVISTA_OFF_SCREEN=true .venv/bin/python -m pytest -m
    example_gallery tests/examples/test_example_gallery.py -k "v2 and plot_9"` passes.
  - Context: The rules of T023. The twin builds the same stack of groups and unconformities
    as `examples/v1/1_basic/plot_9_unconformity_stack_performance.py` with the builder, times
    `build()` with `time.perf_counter`, and draws the same number of figures. It does not copy
    the patched v1 `add_onlap_unconformity` (that comparison is v1 only, the FR-017 note of
    T021). No golden case.

- [x] T027 [P] [US3] [M] Twins of the v1 fold examples (FR-016, SC-001, OP9).
  - Files: `examples/v2/2_fold/plot_1_adding_folds_to_surfaces.py`, `examples/v2/2_fold/plot_2_refolded_folds.py`, `examples/v2/2_fold/plot_3_p2_fold.py`
  - Needs: T007, T016
  - Wave: 6
  - Done when: `MPLBACKEND=Agg PYVISTA_OFF_SCREEN=true .venv/bin/python -m pytest -m
    example_gallery tests/examples/test_example_gallery.py -k "v2 and 2_fold"` passes, and
    the task report lists the settings that each twin gives.
  - Context: The rules of T023 and the `golden_models` dict of T024. Cases: plot_1 ->
    `ex_fold_1_foliation`, `ex_fold_1_folded_foliation`; plot_2 -> `ex_fold_2_refolded_folds`
    (leave out `damp` and `solver="lu"`; FR-017 note); plot_3 -> `ex_fold_3_p2_fold` (print
    the box and `nsteps`, not the tetrahedron count). Use `add_fold_frame`,
    `add_folded_foliation`, `add_folded_fold_frame`; fold kwargs (`fold_axis`, `limb_wl`,
    `svario`, ...) go to `**settings`. OP9: copy the settings that differ from the engine
    defaults from `tests/model_golden/cases/<case id>/recipe.yaml` and list them.

- [x] T028 [P] [US3] [M] Twins of the v1 fault examples 1 and 3 (FR-016, SC-001, OP9).
  - Files: `examples/v2/3_fault/plot_1_faulted_intrusion.py`, `examples/v2/3_fault/plot_3_define_fault_displacement.py`
  - Needs: T007, T016
  - Wave: 6
  - Done when: `MPLBACKEND=Agg PYVISTA_OFF_SCREEN=true .venv/bin/python -m pytest -m
    example_gallery tests/examples/test_example_gallery.py -k "v2 and 3_fault and (plot_1 or
    plot_3)"` passes, and the task report lists the settings that each twin gives.
  - Context: The rules of T023 and the `golden_models` dict of T024. Cases: plot_1 ->
    `ex_fault_1_fault_only`, `ex_fault_1_faulted_intrusion`; plot_3 ->
    `ex_fault_3_default_displacement`, `ex_fault_3_drag_displacement`. The cubic profile
    becomes `faultfunction={"type": "displacement", "gx": ..., "gy": ..., "gz": ..., "scale":
    ...}` (version 3 form); v1 ignores `interpolator_type`, so leave it out. Not
    `plot_4_updating_fault_geometry.py` (list entry). OP9: copy the settings that differ
    from the engine defaults from `tests/model_golden/cases/<case id>/recipe.yaml`.

- [x] T029 [P] [US3] [M] Twin of the v1 fault network example (FR-016, SC-001, OP9, OP11).
  - Files: `examples/v2/3_fault/plot_2_fault_network.py`
  - Needs: T007, T016
  - Wave: 6
  - Done when: `MPLBACKEND=Agg PYVISTA_OFF_SCREEN=true .venv/bin/python -m pytest -m
    example_gallery tests/examples/test_example_gallery.py -k "v2 and plot_2_fault_network"`
    passes, and the task report lists the settings that the twin gives.
  - Context: The rules of T023 and the `golden_models` dict of T024 (case
    `ex_fault_2_fault_network`). Use `ProcessInputData` (from LoopStructural, as in v1) for
    the table and the fault properties, then `add_fault` in age order, `splay=` and
    `add_abutting_fault(fault, abutting_fault, positive=...)`. OP9: copy the settings that
    differ from the engine defaults from
    `tests/model_golden/cases/ex_fault_2_fault_network/recipe.yaml`.

- [x] T030 [P] [US3] [M] Twins of the v1 advanced examples 1 and 3 (FR-016, SC-001, OP9).
  - Files: `examples/v2/4_advanced/plot_1_model_from_geological_map.py`, `examples/v2/4_advanced/plot_3_local_weights.py`
  - Needs: T007, T016
  - Wave: 6
  - Done when: `MPLBACKEND=Agg PYVISTA_OFF_SCREEN=true .venv/bin/python -m pytest -m
    example_gallery tests/examples/test_example_gallery.py -k "v2 and 4_advanced"` passes, and
    the task report lists the settings that each twin gives.
  - Context: The rules of T023 and the `golden_models` dict of T024. Cases: plot_1 ->
    `ex_advanced_1_map_processor`, `ex_advanced_1_map_foliation`,
    `ex_advanced_1_map_with_faults` (use `ProcessInputData` for the table and the column);
    plot_3 -> `ex_advanced_3_local_weights_a`, `_b`, `_c` (`cpw`, `npw`, `regularisation` go
    to `**settings`). OP9: copy the settings that differ from the engine defaults from
    `tests/model_golden/cases/<case id>/recipe.yaml` and list them.

- [x] T031 [US3] [M] Compare the twins of the golden examples with the references (SC-001, D14, OP6).
  - Files: `tests/native/test_builder_examples_golden.py`
  - Needs: T005, T024, T025, T027, T028, T029, T030
  - Wave: 7
  - Done when: `.venv/bin/python -m pytest -m golden_slow
    tests/native/test_builder_examples_golden.py` passes (run it in the background).
  - Context: One test per golden example case with a twin: all `EXAMPLE_CASES` of
    `tests/model_golden/cases.py` but `ex_fault_4_minor_axis_3` and `ex_fault_4_minor_axis_6`
    (23 cases; the task first said 24 by mistake), each `@pytest.mark.golden_slow`. Run the twin with `runpy.run_path` (env
    `MPLBACKEND=Agg`, `PYVISTA_OFF_SCREEN=true`, working folder a `tmp_path`), take
    `golden_models[case_id]`, assert `compare_to_reference(model, case_id, ids=case_id not in
    _NO_IDS) == []`. `_NO_IDS = {"ex_basic_6_unconformities_and_faults",
    "ex_basic_7_fault_parameters_a", "ex_basic_7_fault_parameters_b",
    "ex_basic_7_fault_parameters_c", "ex_basic_7_fault_parameters_d"}` (OP6). Do not copy the
    xfail marks of `test_example_cases.py` (their defect is in the Python engine). Map each
    case to its v2 file from the `source` of the case (replace `examples/v1/` with
    `examples/v2/`).

## Phase 7: Finish

- [x] T032 [P] [Finish] [S] Add "Build a recipe in Python" to the engine package README (D16).
  - Files: `packages/loop_model_core_py/README.md`
  - Needs: T011
  - Wave: 5
  - Done when: the section exists, and its example runs: extract the code block and run it
    with `.venv/bin/python` (record the output).
  - Context: Section title "Build a recipe in Python". One short example: `RecipeBuilder(origin,
    maximum, data=table)`, `add_fault("f", 100, ...)`, `add_foliation("s", units=[...])`,
    `model = b.build()`, `model.evaluate("s", points)`. Rules: call the methods oldest first,
    a fault displaces the features added before it (OP2); `add_unconformity` and
    `add_onlap_unconformity` need a foliation with `units` (OP3); `to_dict()` and `save(path)`
    give the recipe; `check()` runs the loader with no solve.

- [x] T033 [Finish] [M] Run the final checks and record ROADMAP, index and verification (SC-001 to SC-007; D16, OP12).
  - Files: `ROADMAP.md`, `specs/README.md`, `specs/031-python-recipe-builder/verification.md`
  - Needs: T001, T002, T003, T004, T005, T006, T007, T008, T009, T010, T011, T012, T013, T014, T015, T016, T017, T018, T019, T020, T021, T022, T023, T024, T025, T026, T027, T028, T029, T030, T031, T032
  - Wave: 8
  - Done when: `verification.md` has the SC table (SC-001 to SC-007, each with the value and
    pass or fail) and the results of: `.venv/bin/python -m pytest` (default run), `-m
    golden_slow tests/native/test_recipe_builder_build.py
    tests/native/test_builder_examples_golden.py`, `-m example_gallery tests/examples` (v1
    and v2), `ruff check LoopStructural packages`, `black --check` of the new Python files;
    and `make -C docs html` then `-m docs_built tests/examples/test_gallery_pairs.py` if the
    docs dependencies are installed (else "runs in the documentation CI job").
  - Context: SC-005: `git diff --stat -M 4e58257b -- examples/v1` shows renames at 100 %
    only; `git diff 4e58257b -- LoopStructural` is empty;
    `tests/unit/test_public_api_contract.py` passes. Keep the `Golden-reference-reason:` line
    of T013 in `verification.md`. `ROADMAP.md`: the decision (the builder lives in the
    engine package `loop_model_core.builder`; gallery v1 in `examples/v1` ->
    `_auto_examples`, v2 in `examples/v2` -> `_auto_examples_v2`), a status log line in the
    style of the last line, the release note (a new feature, minor version) and the known
    gap (OP12: a change only in the engine Python package does not start a release of the
    engine package; follow-up). No change to `.release-please-config.json`. `specs/README.md`:
    the 031 row says implemented, with the branch and the verification link. Constitution:
    `pytest` and `ruff check LoopStructural packages` pass before merge.

## Wave table

| Wave | Tasks | Tier [S] | Tier [M] |
|---|---|---|---|
| 1 | T001, T002, T003 | 1 | 2 |
| 2 | T004, T005, T006, T007, T008, T009, T020, T021 | 4 | 4 |
| 3 | T010, T012, T015, T022 | 0 | 4 |
| 4 | T011, T013, T018 | 1 | 2 |
| 5 | T014, T016, T032 | 1 | 2 |
| 6 | T017, T019, T023, T024, T025, T026, T027, T028, T029, T030 | 0 | 10 |
| 7 | T031 | 0 | 1 |
| 8 | T033 | 0 | 1 |

## Critical path

T001 -> T004 -> T010 -> T011 -> T016 -> T024 -> T031 -> T033

## Dependencies

- Wave 1: the package layout (T001), the examples move (T002) and the CI files (T003) start
  all work. Every Python test of the builder needs T001.
- Builder chain: T001 -> T009 (story 1 tests) -> T010 (core) -> T011 (groups) -> T016
  (story 2) -> T019 (display). T004 (tables) feeds T010.
- Golden chain: T002 -> T006 (paths) -> T012 (analytic onlap case) -> T013 (regenerate) ->
  T014 (story 1 solve tests) -> T017 (story 2 solve tests).
- Gallery: T002 -> T007, T020, T021; T003 + T020 -> T022 (pair tests). The twins T023 to
  T030 need T016 (all methods) and T007 (gallery test glob). T031 needs the golden twins and
  the helper T005.
- T033 needs all tasks.
