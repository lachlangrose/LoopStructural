# Implementation plan: Build a recipe step by step in Python

**Feature**: `031-python-recipe-builder` | **Date**: 2026-12-20 | **Spec**: [spec.md](spec.md)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Start condition

The build branch is `feat/031-python-recipe-builder`. Make it from the tip of
`feat/028-engine-python-object-cli` (worktree `LoopStructural-rs-028`, commit `4e58257b`,
which holds specs 024 to 028). This plan was written against that commit. The worktree of
spec 031 is `../LoopStructural-rs-031`.

The spec has no `[NEEDS CLARIFICATION]` item. The clarifications of 2026-12-20 are
decisions here, not open points: short `add_*` names (FR-002), name or handle for a feature
reference (FR-020), onlap unconformities in story 1 as version 3 events, and "twin where it
fits" for the examples that build no model (FR-016, FR-017).

The design is pure Python in the Python package of the engine. It has no Rust change and
no new dependency (numpy only, as in spec 028).

## Open points

| Id | Question | Recommended default | Blocks |
|---|---|---|---|
| OP1 | The engine package is a pure extension module today (`[tool.maturin] module-name = "loop_model_core"`, no Python folder). Where does the pure Python builder go? | Change the package to the mixed maturin layout with no Rust change: `python-source = "python"` and `module-name = "loop_model_core.loop_model_core"`. The `#[pymodule] fn loop_model_core` gives `PyInit_loop_model_core`, which agrees with the last part of the new module name. `python/loop_model_core/__init__.py` imports the names of the extension and the builder (D1). The other way is a rename of the `#[pymodule]` function to `_native`: that is a Rust change, so it is not the default. | S1 |
| OP2 | FR-004 says the history order is the order of the calls. A version 3 history is oldest first. Many v1 scripts add features in another order (for example `an_erosional_unconformity` adds `upper` before `lower`), and in v1 a new foliation is displaced by the faults that were added *before* it. | The builder is oldest first: call the methods in age order. A fault displaces the features that were added before it (the version 3 history rule). For a foliation with no `units`, the builder writes the `faults` list from the same rule (D4). The v2 twins put the calls in age order. `examples/v2/README.rst` and the package README say this. | S2 |
| OP3 | v1 can add an unconformity on a foliation with no stratigraphic units. A version 3 unconformity is a history event between two groups, and a group needs at least one unit. Group functions accept no explicit cut except a domain crop (`explicit_cuts` in `history/resolve.rs`). | `add_unconformity` and `add_onlap_unconformity` need a foliation (or folded foliation) that was added with `units`. Another feature gives a `ValueError` (FR-007) that names the method, the argument `feature` and the fix ("give `units` to add_foliation"). The other way is a second path with explicit `cut_by` entries for foliations with no units; it adds rules that do not truncate faults (the resolve writes the `cut_by` of each fault from the history), so it is not the default. | S2 |
| OP4 | What do the feature and the value of the two unconformity methods mean in version 3? Story 1 scenario 7 says "an onlap unconformity on the younger one". | Follow the v1 meaning, which is also the meaning of the spec 020 converter (`keep_groups` in `convert.rs`): `add_unconformity(B, v)` makes group `B` the eroding group (erode event directly before the units of `B`, base value of `B` = `v`); `add_onlap_unconformity(A, v)` makes `A` the group that younger groups lie on (onlap event directly after the units of `A`, top of `A` = `v`). D5 gives the unit rules. The scenario 7 test is: two foliations with units, the onlap on the older one. A cascade changes the words of scenario 7 to "on the older one". | S2, S5 |
| OP5 | Which golden case gives the reference of scenario 7 (onlap with unit ids)? | None of the present cases. `ex_basic_6_unconformities_and_faults` and `ex_basic_7_fault_parameters_a` to `_d` put the onlap on `nconf`, which has no units in v1, so version 3 cannot give the same unit ids (this is the gap of the spec 026 converter defect, `golden_domain_fault.rs` line 512). Add the analytic case `an_onlap_unconformity` to `tests/model_golden` (fast tier, two flat groups with units, v1 `add_onlap_unconformity` on the older group). Its reference is made with `python -m tests.model_golden.regenerate --write --case an_onlap_unconformity --reason "<text>"`, and the pull request has the `Golden-reference-reason:` line. | S5 |
| OP6 | SC-001 for the twins of `ex_basic_6_unconformities_and_faults` and `ex_basic_7_fault_parameters_a` to `_d`. | Their twins give `nconf` one unit (OP3). The unit ids then differ from v1 by design. For these 5 cases SC-001 compares the surfaces and the fault displacement only, not the unit ids. The FR-017 section of `examples/v2/README.rst` names the difference. | S8 |
| OP7 | How does `add_domain_fault` give the two sides? v1 has an implicit rule (features before and after the domain fault). A version 3 `domain_fault` event has explicit `positive` and `negative` lists, and each list names items that are *older* than the event (`item_indexes` in `history/resolve.rs`). | Two keyword arguments `positive` and `negative` (sequences of names or handles). The event goes into the history at the position of the call, so the user calls `add_domain_fault` after the features of both sides. No v1 implicit rule. The story 2 test of `an_domain_fault` checks the sides. | S3 |
| OP8 | `1_basic/plot_9_unconformity_stack_performance.py` times a v1 code defect (a patched copy of `add_onlap_unconformity`). Twin or list? | Twin: the engine can build the stacked model (FR-016 rule). The twin builds the same stack with the builder, times the build, and draws the same number of figures. The FR-017 section says that the defect comparison is v1 only. | S7 |
| OP9 | Engine defaults differ from v1 defaults in some settings (spec risk). | Each twin of a golden example gives the settings that are in the `recipe.yaml` of its golden case where SC-001 needs them. The build task of each twin compares the twin recipe (`to_dict`) with the converted golden recipe and lists the settings it gives. | S7 |
| OP10 | `RecipeBuilder.save` writes through the engine (`Model.save`), so the table stays inline in the recipe file. A large table gives a large file. | Accept. A data file next to the recipe is a later change if users ask for it. | S2 |
| OP11 | v1 sets an abut after the fault exists (`model["a"].add_abutting_fault(model["b"], positive=True)`). | One builder method `add_abutting_fault(fault, abutting_fault, *, positive=True)`. It adds `{fault: <abutting_fault>, side: 1 or -1}` to the `abuts` list of `fault`. | S3 |
| OP12 | The spec names a release gap: a change only in the engine Python package does not start a release of the engine package. | No change to `.release-please-config.json` in this spec. `ROADMAP.md` records the gap as a follow-up. | S9 |

## Answers

All open points take their default (managing session, 2026-12-20, on the
user's standing instruction to take the recommended answer). OP4 and OP6
are also written into spec.md (scenario 7 and SC-001).

Build notes (orchestrator, 2026-12-20):

- D6: `FaultSettings` in `recipe.rs` also has `w1`, `w2` and `w3`. The
  `_FAULT_SETTINGS` set copies all serde names of `recipe.rs`, so it has these keys too.
  The key counts in `recipe.rs` are: ScalarSettings 14, FaultSettings 32, FrameSettings 18,
  FoldedFoliationSettings 32 and FoldedFoldFrameSettings 35 (D6 says 34 and 33; the code
  is the reference).
- D14: the reference ids use -1 for "no unit". `compare_to_reference` follows the Rust
  golden tests (`golden_fold.rs` `reference_ids`, `golden_surfaces.rs`): a reference -1
  agrees with the engine basement id or with the id of the top unit of the youngest group.
  A reference id that is not -1 and not a unit id of the history is not compared.
- D13: `model-golden.yml` already had a shard 5 (basic_7 round trips), so the builder
  shard is shard 6. The documentation job installs `pytest` before the `docs_built` step,
  because the `docs` extra has no `pytest`.
- D15 edge case "feature with no rows": the loader accepts it, and the instructions of
  `update` refuse it (`InstructionsError` that names the feature). The test calls `build`
  (`check` passes). T012 also adds `onlap_unconformity` to `NAMES` in
  `tests/model_golden/test_analytic.py` (a file outside its list).
- D5: two adjacent groups need a contact event between them. The engine joins units with
  no contact into one group, so a second group block is a loader error
  (`history/resolve.rs`, `split_groups`). The builder adds no implicit contact; `check`
  gives the loader error. The T009 test that loads two groups puts the erode on the upper
  group. The `base_value != value` check applies to `add_unconformity` (erode) only: the
  onlap value is the top of the group, not its base.
- T013: the regenerate command writes 4 files (`recipe.yaml`, `data.csv`,
  `reference.json`, `reference.npz`). `surfaces.npz` comes from
  `tests/native/make_surface_references.py` (spec 027) and only the cases of the explicit
  list in `golden_surfaces.rs` need it, so the new case has none. The new case is added
  to the stage lists `tests/model_golden/stages/010.yaml` and `011.yaml` (the test
  `test_real_stage_files_list_the_cases_without_excluded_tags` needs it).
- D10: `tests/native_folds/test_examples_011.py` filters the example cases by their
  source folder; its folders get `v1/` (else the golden_slow test selects no case).
- OP7: the engine needs each history event that is older than a domain fault event in one
  of its two lists (units too), each list holds consecutive events, and two related
  faults (splay, abut) must be on one side. The builder passes the lists as given; the
  loader error names the problem. The T015 load test follows these rules.
- OP11: `add_abutting_fault` raises `ValueError` when `fault` is not a fault of the
  builder (the `abuts` list is stored on that fault entry).
- D14/OP6: the reference ids of `ex_basic_5_using_stratigraphic_column` are -1 in all
  cells; the converted v3 recipe gives the same id failure as the twin (70 % of cells),
  and its surfaces pass. T031 adds this case to `_NO_IDS` (surfaces and displacement
  only), with this reason.
- T017: `an_abutting_fault` does not agree with `compare_to_reference`, for the builder
  and for the converted v3 recipe. `golden_abutting_fault.rs` leaves out the cells where
  `fault_b` cuts `fault_a` (spec 023 FR-004 sign difference); the generic compare does
  not. The test is `xfail(strict=True)` with this reason. `an_domain_fault` needs both
  groups, an erode on the younger one, then the domain fault event with the older units in
  one list and the erode event and the younger units in the other. `an_fault_splay` needs
  the group before the faults (age order), not the v1 call order.
- T027: `ex_fold_3_p2_fold` does not agree (surface distances of `s0` 2108 to 4908), for
  the twin and for the converted v3 recipe: the known engine gap (xfail in the golden
  suite). `ex_fold_1_folded_foliation` agrees.

## Summary

A new module `loop_model_core.builder` gives the class `RecipeBuilder` and the class
`FeatureHandle` (D2, D3). A user makes a builder with a box and a table, adds features with
`add_*` methods, and calls `build()` to get a spec 028 `Model`. The builder makes a version 3
recipe mapping (D4 to D8) and gives it to `Model.from_dict`. The engine loader stays the only
full check. The package gets the mixed maturin layout (D1). The examples move to
`examples/v1` with no code change, and `examples/v2` gets 17 twins (D10, D11). The gallery
keeps the v1 pages at their old addresses (D12). `GeologicalModel` does not change.

## Facts confirmed in the code

- Package: `packages/loop_model_core_py/pyproject.toml` has `module-name = "loop_model_core"`
  and no `python-source`. The stub is `packages/loop_model_core_py/loop_model_core.pyi`. The
  module function is `#[pymodule] fn loop_model_core` (`src/lib.rs:671`). The underscore
  names of the module are `_cli_main`, `_engine_error_for_test` and `_panic_for_test`. The
  command `loop-model = "loop_model_core:_cli_main"` is in `[project.scripts]`.
- `Model.from_dict(recipe, *, base=None, threads=1)` writes the mapping with
  `json.dumps(..., allow_nan=False)` (`values.rs::to_json_text`), then loads it with no solve
  (`from_str_in`). A NaN in the mapping is a `ValueError`. The JSON reader of the engine has
  `float_roundtrip`, so a float goes through with no change.
- `Model.update()` solves. `Model.save(path, *, fields=True)`; `fields=False` calls
  `Model::save`, which writes `.yaml`, `.yml` or `.json` and keeps an inline table inline.
- Version 3 text (`history/mod.rs`): `HistoryRecipe { schema, version, model }`;
  `HistorySection { bounding_box, data_source?, position_tolerance?, history, features? }`
  (`history` is required). Events (tag `kind`): `basement { enabled?, name?, id?, colour?,
  data_source? }`, `unit { name, id?, colour?, thickness?, data_source?, group? }`,
  `unconformity { name, type: erode|onlap, truncates? }`, `fault { feature, acts_on? }`,
  `domain_fault { feature, positive, negative }`, `fold`, `intrusion`. `group { name?,
  feature?, settings?, mode?, base_value?, exclude? }`. All structs have
  `deny_unknown_fields`.
- Features (tag `kind`, `recipe.rs`): `foliation { name, cut_by?, data_source?, faults?,
  fold?, frame?, regions?, settings? }`, `fault { name, displacement, abuts?, cut_by?,
  data_source?, faults?, geometry_updates?, profile?, regions?, settings?, splays?, steps? }`,
  `domain_fault { name, cut_by?, faults?, regions?, settings? }`, `fold_frame`,
  `folded_foliation { fold_frame, ... }`, `folded_fold_frame { fold_frame, ... }`. Settings
  keys: `ScalarSettings` (buffer, cgw, cpw, gpw, interpolatortype, ipw, nelements, npw,
  position_tolerance, regularisation, solver, solver_kwargs, tol, tpw), `FaultSettings`,
  `FrameSettings`, `FoldedFoliationSettings`, `FoldedFoldFrameSettings` (D6 lists them).
  `InterpolatorType`: FDI, PLI, P1, P2, P2Fold, DFI, FDI_CN, P1_CN. `Profile` (tag `type`):
  `BaseFault`, `BaseFault3D`, `displacement { gx, gy, gz, scale }`. `AbutEntry { fault,
  side: 1|-1 }`.
- Inline data: `{"kind": "inline", "dataframe": {"columns": [...], "data": [[...]]}}`
  (`index` optional). A model table needs the columns `unit` and `kind`, or `feature_name`;
  a row must not have both a `unit` cell and a `feature_name` cell (`definition.rs:182`).
- Groups (`history/resolve.rs`): a group is the units from a unit with a `group` block to the
  next block or event. With no `group.feature`, the resolve makes a foliation with the group
  name and the block settings. A group counts only rows with a `unit` cell
  (`count_observations`); a group with none is blocked ("has no observation"). Values mode
  needs the thickness of each unit but the top unit (also the top unit when an onlap lies
  above). Boundaries: `base_value` (default 0) plus the thicknesses.
- Relations (`derive_relations`): a fault event acts on the groups before it; an erode
  contact cuts the older groups at the base of the group above (`keep: below`) and truncates
  the older faults; an onlap contact is the top of the group below. `set_relations`
  overwrites the `faults` and `cut_by` of each group function and the `cut_by` of each fault.
  A foliation that is no group function keeps its own `faults` and `cut_by`.
- The converter rule R8 (`convert_table`) makes `unit` and `kind` rows from the
  `feature_name` rows of a group: a row with a `val` gives a `value` row in the unit whose
  range holds the value (else the first unit); a row with a vector (nx, ny, nz, gx, gy, gz,
  strike, dip, polarity) gives an `orientation` row in the first unit; the columns tangent,
  interface, l, u and pair_id are not supported.
- v1 (`geological_model.py`, `_model_feature_factory.py`): `create_and_add_foliation(name,
  *, index, data, interpolatortype="FDI", nelements, tol, faults, **kwargs)`,
  `create_and_add_fault(name, displacement, *, index, data, interpolatortype, tol,
  fault_slip_vector, fault_normal_vector, fault_center, major_axis, minor_axis,
  intermediate_axis, faultfunction="BaseFault", faults, force_mesh_geometry, points,
  fault_buffer, fault_trace_anisotropy, fault_dip, fault_dip_anisotropy, fault_pitch,
  **kwargs)` (kwargs `splay`, `splayregion`, `fault_extent`, `fault_influence`,
  `fault_vectical_radius`, `data_region`), `create_and_add_fold_frame(name, *, index, data,
  interpolatortype, nelements, tol, buffer=0.1, **kwargs)`,
  `create_and_add_folded_foliation(name, *, index, data, interpolatortype="DFI", nelements,
  buffer=0.1, fold_frame=None, svario=True, tol, invert_fold_norm=False, **kwargs)`
  (`fold_frame=None` takes the last feature), `create_and_add_folded_fold_frame(name, *,
  index, data, interpolatortype, nelements, fold_frame, tol, **kwargs)`,
  `create_and_add_domain_fault(name, *, nelements, interpolatortype, index, faults,
  **kwargs)`, `add_unconformity(feature, value, index)`, `add_onlap_unconformity(feature,
  value, index)`; `FaultSegment.add_abutting_fault(other, positive=None)`.
- v1 box: with no `nsteps`, `BoundingBox.nelements = 10_000` gives
  `nsteps = ceil((maximum - origin) / (volume / 10000) ** (1/3))`. For `an_fault_throw`
  (1000, 1000, 500) this gives (28, 28, 14), which is the `nsteps` of its recipe.
- Examples: 20 files in `examples/1_basic` (9), `2_fold` (3), `3_fault` (4), `4_advanced`
  (4). `docs/source/conf.py` has `examples_dirs = ["../../examples/"]` and
  `gallery_dirs = ["_auto_examples/"]`. The docs have no redirect extension
  (`docs/requirements.txt` is `.[docs]`; no `redirect` in `docs/`). `docs/source/index.rst`
  has `_auto_examples/index` in the toctree. `user_guide/fold_modelling.rst` refers to
  `sphx_glr__auto_examples_2_fold_plot_3_p2_fold.py`.
- Example paths in code: `tests/examples/test_example_gallery.py` (glob
  `examples/*/plot_*.py`), `tests/model_golden/cases.py` (`_EXAMPLES = "examples/"`),
  `tests/model_golden/test_cases.py` (`FR001_SOURCES`), the text of
  `benchmarks/native_build/timing.py` and `benchmarks/native_folds/timing.py`, and the
  `source` field of the `reference.json` files (metadata only; no test reads it).
- Golden suite: markers `golden_slow` and `example_gallery` (`pyproject.toml`, both off by
  default). `TIERS["re-solve"]`: position 1e-3 of the box size, id disagreement 0.005,
  displacement 1e-3 of the box size. `reference.npz` holds `ids` on `GRID_CELLS`
  (100, 100, 50), `surface::<feature>@<level>` vertices and `displacement::<fault>` on
  `DISPLACEMENT_CELLS`. CI: `.github/workflows/model-golden.yml` (example job installs
  `.[docs,tests]`, not the engine), `.github/workflows/documentation.yml` (`pip install -e
  .[docs]`).
- Names `RecipeBuilder`, `FeatureHandle`, `an_onlap_unconformity`, `_auto_examples_v2`,
  `builder_golden` and `test_gallery_pairs` are free (`git grep -w`).

## Technical context

- Python 3.9 target (`ruff` py39), `from __future__ import annotations` in each new module.
  numpy only. pandas is never imported: a table is found by its `columns` attribute (D7).
- No Rust change. The extension is rebuilt only because the package layout changes.
- Build of the extension for the tests: `maturin develop --release` in
  `packages/loop_model_core_py` (with `CARGO_TARGET_DIR=target/py`, `CONDA_PREFIX` unset,
  `VIRTUAL_ENV=.venv`), as in spec 028.

## Constitution check

| Rule | Result |
|---|---|
| `ROADMAP.md` is the architecture reference | Pass: S9 adds the builder decision, the v1/v2 gallery and the OP12 release gap. |
| Independently testable, reversible stages | Pass: S1 to S9, each with tests. The builder is a new module; removing it removes the feature. The examples move is a rename. |
| Public `GeologicalModel` API is a hard boundary | Pass: no change in `LoopStructural/`. `LoopStructural` does not import the builder. SC-005 test: `tests/unit/test_public_api_contract.py` and a rename-only diff of `examples/v1`. |
| QGIS plugin stays in its own repository | Pass: no change. |
| Specs under `specs/NNN-name/` | Pass. |
| Releases use release-please per package | Pass with a note: no config change (OP12); the engine package releases with `loopstructural-native`. |
| `pytest` and `ruff check LoopStructural packages` pass before merge | Pass: S9 runs both. The new modules are under `packages/` and are linted. |
| Numpy docstrings and type hints, py39 | Pass: each public function of `builder.py` and `_builder_table.py` has a numpy docstring and type hints. |

## Design decisions

### Stage order

| Stage | Content | Needs |
|---|---|---|
| S1 | Mixed package layout (D1) | - |
| S2 | Builder core of story 1: box, tables, foliations, faults, unconformities, handles, `to_dict`, `check`, `build`, `save` (D2 to D8) | S1 |
| S3 | Story 2 methods: fold frames, folded foliations, folded fold frames, splays, abuts, domain faults (D6) | S2 |
| S4 | Text and HTML display (D9) | S2 |
| S5 | Tests with no solve and with a solve: stories 1, 2, 4, edge cases, SC-004; the new golden case `an_onlap_unconformity` (OP5) | S3, S4 |
| S6 | Move of the examples, gallery settings, CI and the pair test (D10, D12, D13) | - |
| S7 | The 17 v2 twins and the v2 READMEs (D11) | S3, S6 |
| S8 | SC-001 for the twins of the golden examples (D14) | S5, S7 |
| S9 | Final checks, ROADMAP, README, verification | all |

### D1. Package layout (OP1; S1)

- `packages/loop_model_core_py/pyproject.toml`, `[tool.maturin]`:
  `python-source = "python"`, `module-name = "loop_model_core.loop_model_core"`,
  `manifest-path = "Cargo.toml"` (unchanged).
- `git mv packages/loop_model_core_py/loop_model_core.pyi
  packages/loop_model_core_py/python/loop_model_core/loop_model_core.pyi` (no content
  change).
- New `python/loop_model_core/py.typed` (empty).
- New `python/loop_model_core/__init__.py`:

```python
"""The Rust engine model, its errors and the recipe builder."""

from __future__ import annotations

from .loop_model_core import (  # the extension module
    ENGINE_VERSION, FAULT_KERNEL_VERSION, RECIPE_VERSION,
    BlockedError, BuildError, CallbackError, CancelledError, CoreError, DataError,
    EditError, EngineError, EnginePanicError, FaultChain, GridField, InstructionsError,
    InUseError, Model, NoCallbackError, NoConvergenceError, PendingEditsError,
    RecipeError, RecipeVersionError, UnknownFeatureError, UnsupportedEventsError,
    _cli_main, _engine_error_for_test, _panic_for_test,
)
from .builder import FeatureHandle, RecipeBuilder

__all__ = [...]  # every name above that does not start with "_"
```

- No Rust file changes. `create_exception!(loop_model_core, ...)` and
  `#[pyclass(module = "loop_model_core")]` keep the public module name in the reprs.
- The S1 test: `tests/native/test_recipe_builder.py::test_package_exports` checks that each
  name of the old module is an attribute of `loop_model_core`, that `loop_model_core.Model is
  loop_model_core.loop_model_core.Model`, and that `RecipeBuilder` is exported. The present
  `tests/native/test_engine_*.py` must pass with no change.

### D2. `FeatureHandle` (FR-020; S2)

`python/loop_model_core/builder.py`:

```python
class FeatureHandle:
    """The handle of a feature or an event of a RecipeBuilder."""
    __slots__ = ("name", "kind")
    def __init__(self, name: str, kind: str) -> None: ...
    def __str__(self) -> str: ...          # the name
    def __repr__(self) -> str: ...         # "FeatureHandle('strati', kind='foliation')"
    def __eq__(self, other: object) -> bool: ...   # same name and kind
    def __hash__(self) -> int: ...
```

`kind` is one of `"foliation"`, `"fault"`, `"fold_frame"`, `"folded_foliation"`,
`"folded_fold_frame"`, `"domain_fault"`, `"unconformity"`.

Each argument that names a feature (`faults`, `feature`, `fold_frame`, `splay`, `fault`,
`abutting_fault`, `positive`, `negative`) goes through one private function:

```python
def _name_of(value: object, method: str, argument: str) -> str:
    """Return the name of a str or a FeatureHandle; else raise TypeError."""
```

The recipe stores the name only. Scenario 8 test: a name and a handle give equal `to_dict()`.

### D3. `RecipeBuilder` (FR-001 to FR-014, FR-018, FR-020; S2 to S4)

```python
class RecipeBuilder:
    def __init__(
        self,
        origin: ArrayLike,                 # 3 numbers
        maximum: ArrayLike,                # 3 numbers
        *,
        nsteps: ArrayLike | None = None,   # 3 integers >= 2
        local_origin: ArrayLike | None = None,
        local_rotation: ArrayLike | None = None,   # 3 x 3
        data: Table | None = None,         # the model table (D7)
        basement: bool | Mapping[str, object] | None = None,
    ) -> None: ...

    # story 1 (FR-002)
    def add_foliation(self, name: str, *, data: Table | None = None,
                      interpolatortype: str | None = None, nelements: float | None = None,
                      tol: float | None = None, faults: Sequence[Ref] | None = None,
                      units: Sequence[UnitSpec] | None = None,
                      base_value: float | None = None, **settings: object) -> FeatureHandle
    def add_fault(self, name: str, displacement: float, *, data: Table | None = None,
                  interpolatortype: str | None = None, nelements: float | None = None,
                  tol: float | None = None, fault_slip_vector: ArrayLike | None = None,
                  fault_normal_vector: ArrayLike | None = None,
                  fault_center: ArrayLike | None = None, major_axis: float | None = None,
                  minor_axis: float | None = None, intermediate_axis: float | None = None,
                  faultfunction: str | Mapping[str, object] | None = None,
                  faults: Sequence[Ref] | None = None, force_mesh_geometry: bool | None = None,
                  points: bool | None = None, fault_buffer: float | None = None,
                  fault_trace_anisotropy: float | None = None, fault_dip: float | None = None,
                  fault_dip_anisotropy: float | None = None, fault_pitch: float | None = None,
                  splay: Ref | None = None, steps: int | None = None,
                  **settings: object) -> FeatureHandle
    def add_unconformity(self, feature: Ref, value: float) -> FeatureHandle
    def add_onlap_unconformity(self, feature: Ref, value: float) -> FeatureHandle

    # story 2 (FR-003)
    def add_fold_frame(self, name: str, *, data: Table | None = None,
                       interpolatortype: str | None = None, nelements: float | None = None,
                       tol: float | None = None, buffer: float | None = None,
                       faults: Sequence[Ref] | None = None, **settings: object) -> FeatureHandle
    def add_folded_foliation(self, name: str, *, fold_frame: Ref | None = None,
                             data: Table | None = None, interpolatortype: str | None = None,
                             nelements: float | None = None, buffer: float | None = None,
                             svario: bool | None = None, tol: float | None = None,
                             invert_fold_norm: bool | None = None,
                             faults: Sequence[Ref] | None = None,
                             units: Sequence[UnitSpec] | None = None,
                             base_value: float | None = None,
                             **settings: object) -> FeatureHandle
    def add_folded_fold_frame(self, name: str, *, fold_frame: Ref | None = None,
                              data: Table | None = None, interpolatortype: str | None = None,
                              nelements: float | None = None, tol: float | None = None,
                              faults: Sequence[Ref] | None = None,
                              **settings: object) -> FeatureHandle
    def add_domain_fault(self, name: str, *, positive: Sequence[Ref] = (),
                         negative: Sequence[Ref] = (), data: Table | None = None,
                         interpolatortype: str | None = None, nelements: float | None = None,
                         faults: Sequence[Ref] | None = None,
                         **settings: object) -> FeatureHandle
    def add_abutting_fault(self, fault: Ref, abutting_fault: Ref, *,
                           positive: bool = True) -> None

    # output (FR-008 to FR-011)
    def to_dict(self) -> dict[str, object]       # a new deep copy each call
    def check(self) -> None                      # Model.from_dict(self.to_dict()); no solve
    def build(self, *, threads: int = 1) -> Model
    def save(self, path: str | os.PathLike[str]) -> None

    # display (FR-013, FR-014)
    def __repr__(self) -> str
    def _repr_html_(self) -> str
```

`Ref = str | FeatureHandle`. `UnitSpec = str | Mapping[str, object]` with the keys `name`
(required), `thickness`, `id`, `colour`. `Table` is defined in D7.

- `build`: raises `ValueError("build: the builder has no feature")` when no `add_*` method
  was called (edge case). Else `model = Model.from_dict(self.to_dict(), threads=threads)`,
  `report = model.update()`, one `UserWarning` for each item of `report["warnings"]`, return
  `model`. No file is written (scenario 1).
- `check`: the same `from_dict` with no `update`; it returns `None` or raises the loader error
  (FR-010, scenario 5).
- `save`: `Model.from_dict(self.to_dict()).save(path, fields=False)` (FR-011; OP10). The
  suffix gives the format (`.yaml`, `.yml`, `.json`).
- FR-012: `to_dict` copies all lists and tables. A built `Model` holds its own copy.
- `nsteps=None`: the v1 rule (Facts), computed in Python with `math.ceil`.
- `basement=None`: no basement event (engine default: a basement named `basement`).
  `basement=False`: `{"kind": "basement", "enabled": false}` as the first event.
  A mapping: a basement event with its keys (`name`, `id`, `colour`); other keys give
  `TypeError`.
- `local_origin` and `local_rotation` go into `bounding_box` only when given (FR-018).

### D4. Recipe mapping (FR-004, FR-008, FR-018; S2)

`to_dict()` returns:

```json
{
  "schema": "LoopStructural.GeologicalModelRecipe",
  "version": 3,
  "model": {
    "bounding_box": {"origin": [...], "maximum": [...], "nsteps": [...]},
    "data_source": {"kind": "inline", "dataframe": {"columns": [...], "data": [[...]]}},
    "history": [...],
    "features": [...]
  }
}
```

- `data_source` is there only if the merged table has a row. `features` is there only if it
  is not empty. `history` is always there (it is required).
- Each value that the user did not give stays out (FR-018). A key goes in only when the user
  gave its argument. Numbers become Python `float` or `int`; arrays become lists.
- History, in call order (FR-004):
  - A foliation or folded foliation with `units` adds its unit events (oldest unit first);
    the first unit has the group block (D5).
  - `add_fault` adds `{"kind": "fault", "feature": name}`.
  - `add_domain_fault` adds `{"kind": "domain_fault", "feature": name, "positive": [...],
    "negative": [...]}` (OP7).
  - An unconformity event goes directly before (erode) or directly after (onlap) the units of
    the group that it names (D5), not at the position of its call.
  - A foliation with no `units`, a fold frame and a folded fold frame add no event.
- Features, in call order:
  - `add_foliation` with no `units`: `{"kind": "foliation", "name": n, "settings": {...},
    "faults": [...]}`. `faults` is the user list when given; else the names of the faults
    that are added after it, youngest first (OP2); the key stays out when the list is
    empty.
  - `add_foliation` with `units`: no feature entry. The group block holds the settings
    (`group.settings`), as the converter does. `faults` gives `ValueError` (the history
    gives the faults of a group).
  - `add_folded_foliation` with `units`: a `folded_foliation` feature entry, and the group
    block has `"feature": name` and no `settings` (the resolve refuses both).
  - `add_fault`: `{"kind": "fault", "name": n, "displacement": d, ...}` (D6).
  - Fold frames, folded fold frames and domain faults: one entry each (D6).
- The schema name is the constant `_SCHEMA = "LoopStructural.GeologicalModelRecipe"`.

### D5. Groups and unconformities (FR-002; OP3, OP4; S2)

A foliation or folded foliation with `units` is a group. The builder keeps, for each group,
a list of units `(name, thickness | None, id | None, colour | None)` and a `base` (the
`base_value` argument, default 0.0).

- Unit ranges: `lower[0] = base`; `upper[k] = lower[k] + thickness[k]`; a missing or
  infinite thickness gives an infinite upper limit; `lower[k+1] = upper[k]`.
- Unit events: `{"kind": "unit", "name": ..., "id"?, "colour"?, "thickness"?}`. The
  thickness goes in only when it is finite. The first unit has `"group": {"name": <feature
  name>, "base_value"?: ..., "settings"? | "feature"?}`. `base_value` goes in only when it is
  not the default 0.0 or the user gave it.
- `add_unconformity(feature, value)` (erode):
  1. `feature` must be a group (else `ValueError`, OP3); a group has one unconformity of each
     kind at most (else `ValueError` naming `feature`).
  2. If the user gave `base_value` and it is not `value`: `ValueError` naming `value`.
  3. The group base becomes `value`. The units whose upper limit is `<= value` are dropped,
     with one `UserWarning` that names them. The first unit that stays gets the thickness
     `upper - value` when `upper` is finite. No unit left: `ValueError` naming `value`.
  4. The event `{"kind": "unconformity", "name": "<feature>_unconformity", "type": "erode"}`
     goes directly before the first unit event of the group.
- `add_onlap_unconformity(feature, value)` (onlap):
  1. and 2. as above (`feature` must be a group).
  3. The units whose lower limit is `>= value` are dropped, with one `UserWarning`. The last
     unit that stays gets the thickness `value - lower`. No unit left: `ValueError`.
  4. The event `{"kind": "unconformity", "name": "<feature>_onlap", "type": "onlap"}` goes
     directly after the last unit event of the group.
- These rules are the rules R5 of the converter (`keep_groups`, `thickness`), so the v1
  meaning of `value` stays (OP4). The `truncates` key stays out (engine default).
- The handle has `kind="unconformity"` and the event name. A name that another feature or
  event has already gives `ValueError`.

Group rows: at `to_dict`, the rows of the merged table whose `feature_name` is a group name
change by the rule R8 of the converter (Facts): a `val` row gives `kind = "value"` and the
`unit` of the range that holds the value (else the first unit); a row with a number in a
vector column gives `kind = "orientation"` and the first unit; a row with both gives two
rows; a row with neither is dropped with a `UserWarning` (feature name and count); a value
in `tangent`, `interface`, `l`, `u` or `pair_id` gives `ValueError` naming the column. The
`feature_name` cell of a changed row is empty. The columns `unit` and `kind` are added to the
table only when there is a group.

### D6. Arguments and recipe keys (FR-002, FR-003, FR-007, FR-018; S2, S3)

One table per kind is in `builder.py` as module constants: `_FOLIATION_SETTINGS`,
`_FAULT_SETTINGS`, `_FRAME_SETTINGS`, `_FOLDED_FOLIATION_SETTINGS`,
`_FOLDED_FRAME_SETTINGS` (frozensets of the keys of the Rust settings structs, listed below).
A named argument and a `**settings` key both go to `settings.<key>` when the key is in the
set of the kind.

| v1 argument | Builder argument | Version 3 key |
|---|---|---|
| `series_surface_name`, `fault_name`, `fold_frame_name`, `foliation_name`, `fault_surface_data` | `name` (first positional) | `name` (feature) or group `name` |
| `displacement` | `displacement` | `displacement` |
| `data` | `data` | rows of the merged table (D7) |
| `interpolatortype` | `interpolatortype` | `settings.interpolatortype` (one of the 8 types; another value: `ValueError`) |
| `nelements` | `nelements` | `settings.nelements` |
| `tol` | `tol` | `settings.tol` |
| `buffer` | `buffer` | `settings.buffer` |
| `faults` | `faults` | `faults` (names) |
| `fault_slip_vector`, `fault_normal_vector`, `fault_center`, `major_axis`, `minor_axis`, `intermediate_axis`, `force_mesh_geometry`, `points`, `fault_buffer`, `fault_trace_anisotropy`, `fault_dip`, `fault_dip_anisotropy`, `fault_pitch` | same names | `settings.<same name>` |
| `faultfunction="BaseFault"` / `"BaseFault3D"` | `faultfunction` | `profile: {"type": "BaseFault"}` / `{"type": "BaseFault3D"}` |
| `faultfunction=FaultDisplacement(...)` | `faultfunction` = a mapping in the version 3 form `{"type": "displacement", "gx": ..., "gy": ..., "gz": ..., "scale": ...}` | `profile` (copied) |
| `splay` (kwarg) | `splay` | `splays: [name]` |
| `add_abutting_fault(other, positive)` (on the fault) | `add_abutting_fault(fault, abutting_fault, positive=)` | `abuts: [{"fault": ..., "side": 1 or -1}]` of `fault` |
| `fold_frame` | `fold_frame` (`None`: the last fold frame or folded fold frame added; none: `ValueError`) | `fold_frame` |
| `svario`, `invert_fold_norm`, fold kwargs (`fold_axis`, `limb_wl`, `limb_calculate_wavelength`, ...) | same names | `settings.<same name>` |
| `add_unconformity(feature, value)` | same | erode event, group base (D5) |
| `add_onlap_unconformity(feature, value)` | same | onlap event, group top (D5) |
| stratigraphic column (`add_unit`, `group_mapping`) | `units`, `base_value` of the foliation; `basement` of the builder | unit events, group block, basement event |
| `steps` (fault restore steps) | `steps` | `steps` |
| other `**kwargs` in the settings set of the kind (`regularisation`, `cpw`, `npw`, `gpw`, `tpw`, `ipw`, `cgw`, `solver`, `solver_kwargs`, `step`, `orthogonal_sample_rule`, `position_tolerance`, `fault_bounding_box_buffer`, ...) | `**settings` | `settings.<key>` |

Settings sets (from `recipe.rs`):

- `_FOLIATION_SETTINGS` = ScalarSettings: buffer, cgw, cpw, gpw, interpolatortype, ipw,
  nelements, npw, position_tolerance, regularisation, solver, solver_kwargs, tol, tpw.
- `_FAULT_SETTINGS` = FaultSettings: buffer, cpw, fault_bounding_box_buffer, fault_buffer,
  fault_center, fault_dip, fault_dip_anisotropy, fault_normal_vector, fault_pitch,
  fault_slip_vector, fault_trace_anisotropy, force_mesh_geometry, gpw, intermediate_axis,
  interpolatortype, ipw, major_axis, minor_axis, nelements, npw, orthogonal_sample_rule,
  points, position_tolerance, regularisation, solver, solver_kwargs, step, tol, tpw.
- `_FRAME_SETTINGS` = FrameSettings: buffer, cpw, gpw, interpolatortype, ipw, nelements, npw,
  orthogonal_sample_rule, position_tolerance, regularisation, solver, solver_kwargs, step,
  tol, tpw.
- `_FOLDED_FOLIATION_SETTINGS` = FoldedFoliationSettings (34 keys, `recipe.rs`).
- `_FOLDED_FRAME_SETTINGS` = FoldedFoldFrameSettings (33 keys, `recipe.rs`).
- Domain fault: `_FOLIATION_SETTINGS`.

The T-task that writes these sets copies the key lists from `recipe.rs` with one
`awk` command and checks them in a test against `serde` names (a test loads a recipe with
each key through `Model.from_dict`, see D15).

v1 arguments that the engine does not support (FR-007 `ValueError`, text
`"<method>: the argument '<arg>' is not supported by the engine: <reason>"`):

| Argument | Methods | Reason in the text |
|---|---|---|
| `index` | all | "the history order is the call order" |
| `splayregion` | `add_fault` | "a Python function is not accepted; the engine makes the splay region" |
| `data_region` | `add_fault` | "v1 ignores it too" |
| `damp` | all | "the engine solver has no damping option" |
| `fault_extent`, `fault_influence`, `fault_vectical_radius` | `add_fault` | "use major_axis, minor_axis, intermediate_axis" |
| `faultfunction` as an object that is not a str or a mapping | `add_fault` | "give 'BaseFault', 'BaseFault3D' or a version 3 profile mapping" (`TypeError`) |
| `faults` with `units` | `add_foliation`, `add_folded_foliation` | "the history gives the faults of a group" |
| `intrusion` methods | - | not in the builder (no engine intrusion) |

Other checks at once (FR-007): an unknown keyword gives `TypeError("<method>: unknown
argument '<arg>'")` (with "did you mean '<key>'" from `difflib.get_close_matches` when one
key is close, for example `interpolator_type`); a duplicate name gives
`ValueError("<method>: the name '<n>' is already used by the <kind> '<n>'")`; a wrong type
(a vector that is not 3 numbers, a non-number displacement, a bad `units` item) gives
`TypeError` naming the argument; `nsteps` items `< 2` give `ValueError`.

The builder does not check that a referenced feature exists (`faults`, `fold_frame`,
`splay`, `positive`, `negative`, `abutting_fault`): the engine loader error names both
(edge case). Only the unconformity methods need their group at once (D5).

### D7. Tables (FR-001, FR-005, FR-006; S2)

`python/loop_model_core/_builder_table.py`:

```python
Table = Union[Mapping[str, Sequence[object]], "DataFrameLike"]  # a column mapping or an
                                                                # object with .columns

class _Columns:
    """A copy of a table: column name -> 1D numpy array (float64 or object)."""
    names: list[str]
    data: dict[str, np.ndarray]
    def __len__(self) -> int: ...

def read_table(table: object, method: str, argument: str,
               required: Sequence[str]) -> _Columns: ...
def merge(model: _Columns | None, own: Mapping[str, _Columns],
          groups: Mapping[str, GroupRanges]) -> _Columns | None: ...
def inline(columns: _Columns) -> dict[str, object]: ...   # {"columns": [...], "data": [[...]]}
def dropped_rows(model: _Columns | None, name: str) -> int: ...
```

- `read_table`: a mapping or an object with `columns` (pandas, found by duck type: each
  column through `table[name]` and `numpy.asarray`). A copy is taken at the call (FR-012).
  Missing required columns give `ValueError("<method>: the argument '<argument>' has no
  column(s) X, Y")` (edge case). The model table needs `X`, `Y`, `Z`, `feature_name`. The rows
  of a feature need `X`, `Y`, `Z`; their `feature_name` is set to the feature name.
- FR-006: at the `add_*` call, when the feature gets rows and the model table has `k > 0`
  rows with its name, one `UserWarning("<method>: the rows given with '<name>' replace <k>
  rows of the model table")`. At `to_dict`, `merge` drops those model rows and appends the
  own rows (column union; a missing cell is empty).
- `inline`: one row list per table row. A NaN float or `None` becomes `None` (JSON `null`,
  which the engine reads as an empty cell); numpy numbers become Python numbers; text stays
  text. No value is rounded (SC-004). A table of 1,000,000 rows is one list of lists; there
  is no speed limit (spec).
- `GroupRanges` is a small private dataclass (unit names, lower and upper limits) that D5
  gives to `merge` for the rule R8.

### D8. Errors from the engine (FR-008, FR-010)

The builder does not catch the engine errors. `check` and `build` raise the spec 028 error
classes (`RecipeError`, `UnknownFeatureError`, `DataError`, ...) with the loader text that
names the feature.

### D9. Display (FR-013, FR-014; S4)

- `__repr__`: lines in this order:
  1. `RecipeBuilder: box (x0, y0, z0) to (x1, y1, z1), nsteps (a, b, c), <n> table rows`
  2. `History (oldest first):` then one line for each event: `  <i>. <kind> <name>` (a unit
     line also gives its group).
  3. `Features:` then one line for each feature and group, in call order:
     `  <name>  <kind>  <method>  <rows> rows`. `<method>` is the `interpolatortype`
     setting, or `engine default`. `<rows>` is the row count of the feature after the merge
     (for a group: the `unit` rows of its units).
- `_repr_html_`: the same content. One `<table>` for the box, one `<ol>` for the history and
  one `<table>` with the header `name, kind, method, rows` and one `<tr>` for each feature in
  call order (story 4). Names are escaped with `html.escape`. No plot (out of scope).

### D10. Move of the examples (FR-015, FR-019; S6)

- `git mv examples/1_basic examples/v1/1_basic` and the same for `2_fold`, `3_fault`,
  `4_advanced`; `git mv examples/README.rst examples/v1/README.rst`. No file content changes
  (SC-005).
- `tests/model_golden/cases.py`: `_EXAMPLES = "examples/v1/"`.
  `tests/model_golden/test_cases.py`: each path of `FR001_SOURCES` gets `v1/`. The
  `reference.json` files do not change (their `source` is the history of the reference).
- `tests/examples/test_example_gallery.py`: `EXAMPLES = sorted((REPO /
  "examples").glob("v[12]/*/plot_*.py"))`; the ids are the paths under `examples/`.
- `benchmarks/native_build/timing.py`, `benchmarks/native_folds/timing.py`: the path text
  gets `v1/`.

### D11. The v2 twins (FR-016, FR-017; S7)

Each twin has the same file name and category as its v1 example, under `examples/v2/`. It
uses the same data (the same `LoopStructural.datasets` loader or the same table), calls the
builder in age order (OP2), builds with `build()`, and shows the same kinds of output with
pyvista and matplotlib from `Model.isosurfaces`, `Model.stratigraphic_surfaces`,
`Model.fault_surfaces`, `Model.block_model`, `Model.evaluate` and the data points. It draws the
same number of figures as its v1 example (SC-006). A twin of a golden example sets a module
dict `golden_models: dict[str, Model]` (case id -> built model) for D14, with a comment that
says it is for the tests.

| v1 example (under `examples/v1/`) | v2 | Reason |
|---|---|---|
| `1_basic/plot_1_data_preparation.py` | Twin | FR-016 names data preparation. The same table preparation; the model part uses `add_foliation`. |
| `1_basic/plot_2_surface_modelling.py` | Twin | Golden `ex_basic_2_surface_modelling`; a foliation with `units` from the column of the example. |
| `1_basic/plot_3_model_visualisation.py` | Twin | FR-016 names visualisation. The views come from the engine surfaces and block model in pyvista, not from `Loop3DView`. |
| `1_basic/plot_4_multiple_groups.py` | Twin | Golden `ex_basic_4_multiple_groups`. Each foliation gets one unit, because an unconformity needs a group (OP3). |
| `1_basic/plot_5_using_stratigraphic_column.py` | Twin | Golden `ex_basic_5_using_stratigraphic_column`. |
| `1_basic/plot_6_unconformities_and_faults.py` | Twin | Golden `ex_basic_6_unconformities_and_faults`. `nconf` gets one unit (OP3, OP6); the unit ids differ from v1. |
| `1_basic/plot_7_fault_parameters.py` | Twin | Golden `ex_basic_7_fault_parameters_a` to `_d`; as `plot_6` (OP6). |
| `1_basic/plot_8_exporting.py` | Twin | FR-016 names exporting. The engine surfaces become pyvista meshes and are saved as `.vtk`. |
| `1_basic/plot_9_unconformity_stack_performance.py` | Twin | The engine builds the stack (OP8). The patched v1 method is v1 only (FR-017 note). |
| `2_fold/plot_1_adding_folds_to_surfaces.py` | Twin | Golden `ex_fold_1_foliation`, `ex_fold_1_folded_foliation`. |
| `2_fold/plot_2_refolded_folds.py` | Twin | Golden `ex_fold_2_refolded_folds`. `damp` is not supported and `solver="lu"` is left out (FR-017 note). |
| `2_fold/plot_3_p2_fold.py` | Twin | Golden `ex_fold_3_p2_fold`. The v1 print of the tetrahedron count reads Python internals; the twin prints the box and `nsteps`. |
| `3_fault/plot_1_faulted_intrusion.py` | Twin | Golden `ex_fault_1_fault_only`, `ex_fault_1_faulted_intrusion`. |
| `3_fault/plot_2_fault_network.py` | Twin | Golden `ex_fault_2_fault_network`. The twin uses `ProcessInputData` for the data and the fault properties, then `add_fault`, `splay` and `add_abutting_fault`. |
| `3_fault/plot_3_define_fault_displacement.py` | Twin | Golden `ex_fault_3_default_displacement`, `ex_fault_3_drag_displacement`. The cubic profile becomes a version 3 `displacement` mapping. v1 ignores `interpolator_type`; the twin leaves it out. |
| `3_fault/plot_4_updating_fault_geometry.py` | List | FR-016: it changes a v1 builder after the build; the builder has no edit of a built model (out of scope). |
| `4_advanced/plot_1_model_from_geological_map.py` | Twin | Golden `ex_advanced_1_map_processor`, `_map_foliation`, `_map_with_faults`. The twin uses `ProcessInputData` for the table and the column. |
| `4_advanced/plot_2_using_logging.py` | List | FR-016: it shows the logging of the Python engine. |
| `4_advanced/plot_3_local_weights.py` | Twin | Golden `ex_advanced_3_local_weights_a` to `_c`; `cpw`, `npw`, `regularisation` go to `settings`. |
| `4_advanced/plot_4_2d_interpolation_comparison.py` | List | FR-016: it compares the Python 2D interpolators with scipy; the engine has no 2D model. |

17 twins and 3 list entries: 20 of 20 (SC-003).

New files: `examples/v2/README.rst` (gallery root: how v2 differs from v1, the age order rule
of OP2, and a section "Examples with no v2 twin" with one line for each list entry and one
line for each FR-017 note, in the form ``- ``<v1 path>``: <reason>``), and
`examples/v2/1_basic/README.rst`, `2_fold/README.rst`, `3_fault/README.rst`,
`4_advanced/README.rst`.

### D12. Gallery addresses (FR-019, SC-007; S6)

The docs have no redirect tool, so no new extension. The v1 gallery keeps its output folder:

```python
sphinx_gallery_conf = {
    "examples_dirs": ["../../examples/v1", "../../examples/v2"],
    "gallery_dirs": ["_auto_examples", "_auto_examples_v2"],
    ...  # other keys unchanged
}
```

The page of `examples/v1/1_basic/plot_2_surface_modelling.py` is still
`_auto_examples/1_basic/plot_2_surface_modelling.html`, and the reference labels
(`sphx_glr__auto_examples_2_fold_plot_3_p2_fold.py`) do not change. `docs/source/index.rst`
gets `_auto_examples_v2/index` after `_auto_examples/index` in the toctree.

### D13. CI (SC-002, SC-006, SC-007; S6)

- `.github/workflows/model-golden.yml`, example job: add `./packages/loop_model_core_py` to
  the `pip install` line (the runner has cargo; maturin builds from source).
- `.github/workflows/model-golden.yml`, `golden-slow` job: add `./packages/loop_model_core_py`
  to its `pip install` line, and add a new matrix shard 5 with `paths:
  tests/native/test_recipe_builder_build.py tests/native/test_builder_examples_golden.py`,
  `select: ""` and `timeout: 60`. Shard 4 already uses about 2 h of its 120 min, so the
  builder tests do not go into it. The header comment of the job gives the new test count.
- `.github/workflows/documentation.yml`: `pip install ./packages/loop_model_core_py -e
  .[docs]`; after `make -C docs html`, a step `pytest tests/examples/test_gallery_pairs.py
  -m docs_built`.
- `pyproject.toml`: add the marker `docs_built: needs the built docs; run in the
  documentation job` and add `not docs_built` to `addopts`.
- `tests/examples/test_gallery_pairs.py` (new):
  - `test_each_v1_example_has_a_twin_or_a_list_line` (SC-003, fast): each
    `examples/v1/*/plot_*.py` has `examples/v2/<same path>` or a list line in
    `examples/v2/README.rst`; each list line names a v1 file that exists.
  - `test_v1_gallery_keeps_the_old_folder` (SC-007, fast): `conf.py` maps `examples/v1` to
    `_auto_examples` (read with `ast`, no Sphinx import).
  - `test_old_pages_exist` (SC-007, `docs_built`): for each v1 example the page
    `docs/build/html/_auto_examples/<cat>/<stem>.html` exists.
  - `test_twins_draw_the_same_number_of_figures` (SC-006, `docs_built`): the count of
    `sphx_glr_<stem>_*.png` in `_auto_examples/<cat>/images` equals the count in
    `_auto_examples_v2/<cat>/images`.

### D14. SC-001 for the golden examples (S8)

`tests/native/builder_golden.py` (new, helper):

```python
def compare_to_reference(model: Model, case_id: str, *, ids: bool = True) -> list[str]:
    """Compare a built engine model with tests/model_golden/cases/<case_id>/reference.npz.

    Measures and tolerances are those of TIERS["re-solve"]: the unit id disagreement at the
    GRID_CELLS centres (if ids), the surface distance of each reference surface of a feature
    that the model has, and the fault displacement at the DISPLACEMENT_CELLS centres.
    Returns the failed measures as text; an empty list is a pass.
    """
```

It reads the box from the case `recipe.yaml`, uses `measures.cell_centres` with a
`types.SimpleNamespace(bounding_box=...)`, `measures._distance` with a small adapter whose
`evaluate_value` and `evaluate_gradient` call `Model.evaluate` and `Model.gradients`, and
`Model.displacement(points, fault=name)`. A reference surface of a feature that the engine
does not know (`UnknownFeatureError`) is skipped and named in the text of a pass.

`tests/native/test_builder_examples_golden.py` (new, `golden_slow`): one test per golden
example case with a twin (all `EXAMPLE_CASES` but `ex_fault_4_minor_axis_3` and `_6`). It runs
the twin with `runpy.run_path` (with `MPLBACKEND=Agg`, `PYVISTA_OFF_SCREEN=true`, the working
folder a `tmp_path`), takes `golden_models[case_id]`, and asserts that
`compare_to_reference(model, case_id, ids=case_id not in _NO_IDS)` is empty.
`_NO_IDS = {"ex_basic_6_unconformities_and_faults", "ex_basic_7_fault_parameters_a",
"..._b", "..._c", "..._d"}` (OP6). The xfail marks of `test_example_cases.py` for
`ex_advanced_1_map_with_faults` and `ex_fault_1_faulted_intrusion` are not copied: their
defect is in the Python engine.

### D15. Tests of stories 1, 2 and 4 (S5)

`tests/native/test_recipe_builder.py` (new, no solve, fast):

- `test_package_exports` (D1).
- FR-001: box only; box and table; `nsteps` default for (1000, 1000, 500) is (28, 28, 14).
- FR-002, FR-003, FR-018: for each method, a call with only the required arguments gives an
  entry with no `settings` key; each named argument goes to its key (table of D6).
- FR-004: the history order of a mixed call list; the erode and onlap event positions (D5).
- FR-005, FR-006: own rows replace model rows; the warning text has the name and the count.
- FR-007: one test per row of the unsupported table; unknown keyword with "did you mean";
  duplicate name names both; wrong types; scenario 2.
- FR-008: `Model.from_dict(b.to_dict())` loads for a builder that uses every method; one
  test loads a recipe with each settings key of each kind (checks the D6 sets).
- FR-011: `save` to `.yaml` and `.json`; `Model.from_file` loads it.
- FR-012 (no solve part): a change after `to_dict` does not change the first mapping.
- FR-013, FR-014, story 4: text and HTML hold each name, kind, method and row count, in
  order.
- FR-020, scenario 8: a name and a handle give equal `to_dict()`.
- Edge cases: duplicate name; own rows and table rows; feature with no rows (the loader error
  names it, through `check`); no feature (`build` error); missing feature (loader error names
  both, through `check`); table with missing columns; the D5 unit drop warnings.

`tests/native/test_recipe_builder_build.py` (new, with a solve):

- Scenario 1 (story 1 independent test): the builder of `an_fault_throw` (data from
  `tests.model_golden.analytic.MODELS["fault_throw"]().data`) agrees with the reference
  (`compare_to_reference`); the working folder has no new file.
- Scenario 3, FR-012: build, change the builder, build again; the first model is unchanged.
- Scenario 4, SC-004: `to_dict` -> `Model.from_dict` and `save` -> `Model.from_file` give the
  same values as `build()` at 1,000 points, difference 0, with `threads=1`.
- Scenario 5, FR-010: for a builder whose fault names a feature that does not exist, `check`
  raises the loader error that names both. For a valid builder, `check` returns `None`. `check`
  calls only `Model.from_dict`, which loads with no solve (spec 028); a code review checks
  that `check` does not call `update`.
- Scenario 6, FR-018: a foliation with no `nelements` and one with `nelements=500`; the first
  recipe has no `nelements` key, the second has 500, and both build.
- Scenario 7: `an_onlap_unconformity` (OP5) with `ids=True`.
- `an_erosional_unconformity` with `ids=True` (erode rules of D5).
- Story 2 independent test: `an_fold`, `an_fault_splay`, `an_abutting_fault`,
  `an_domain_fault` agree with their references.
- `test_sc004_one_million_rows` (`golden_slow`): a box with `nsteps` (5, 5, 5) and a table of
  1,000,000 rows; `build()` and `Model.from_dict(to_dict())` give equal values (difference
  0).

New analytic case (OP5): `tests/model_golden/analytic.py` gets `_onlap_unconformity()` (two
flat groups `lower` (units `lower_0` thickness 100, `lower_1` thickness 100, base 0) and
`upper` (units `upper_0`, `upper_1`), v1 `add_onlap_unconformity(lower, 200)`) and
`_check_onlap` (the extents of the two groups and the unit ids at 5 heights), the entries in
`MODELS` and `_CHECKS`; `tests/model_golden/cases.py` gets `"onlap_unconformity"` in the
analytic names; `tests/model_golden/test_cases.py` gets it in `ANALYTIC_IDS`. The files
`tests/model_golden/cases/an_onlap_unconformity/{recipe.yaml, data.csv, reference.json,
reference.npz, surfaces.npz}` come from the regenerate command only.

### D16. Documents (S9)

- `packages/loop_model_core_py/README.md`: a section "Build a recipe in Python" with one
  short example, the age order rule (OP2) and the unconformity rule (OP3).
- `ROADMAP.md`: the decision (builder in the engine package, v1/v2 gallery), the status log
  line, and the OP12 release gap.
- `specs/README.md`: the row of 031.
- `specs/031-python-recipe-builder/verification.md` (final wave).

## Components and files

**Engine Python package (`packages/loop_model_core_py`)**

- `pyproject.toml` (D1)
- `loop_model_core.pyi` -> `python/loop_model_core/loop_model_core.pyi` (rename only)
- `python/loop_model_core/__init__.py` (new)
- `python/loop_model_core/py.typed` (new)
- `python/loop_model_core/builder.py` (new: `FeatureHandle`, `RecipeBuilder`, D2 to D6, D9)
- `python/loop_model_core/_builder_table.py` (new: D7)
- `README.md` (D16)

**Tests**

- `tests/native/test_recipe_builder.py` (new), `tests/native/test_recipe_builder_build.py`
  (new), `tests/native/builder_golden.py` (new), `tests/native/test_builder_examples_golden.py`
  (new)
- `tests/model_golden/analytic.py`, `tests/model_golden/cases.py`,
  `tests/model_golden/test_cases.py`, `tests/model_golden/cases/an_onlap_unconformity/*`
  (new, regenerate only)
- `tests/examples/test_example_gallery.py`, `tests/examples/test_gallery_pairs.py` (new)

**Examples**

- `examples/README.rst` -> `examples/v1/README.rst`; `examples/{1_basic,2_fold,3_fault,4_advanced}/*`
  -> `examples/v1/...` (renames only)
- `examples/v2/README.rst`, `examples/v2/{1_basic,2_fold,3_fault,4_advanced}/README.rst` (new)
- `examples/v2/1_basic/plot_{1,2,3,4,5,6,7,8,9}_*.py`, `examples/v2/2_fold/plot_{1,2,3}_*.py`,
  `examples/v2/3_fault/plot_{1,2,3}_*.py`, `examples/v2/4_advanced/plot_{1,3}_*.py` (17 new
  files, the names of their v1 examples)

**Docs, CI, other**

- `docs/source/conf.py`, `docs/source/index.rst`
- `.github/workflows/model-golden.yml`, `.github/workflows/documentation.yml`
- `pyproject.toml` (root: the `docs_built` marker and `addopts`)
- `benchmarks/native_build/timing.py`, `benchmarks/native_folds/timing.py` (path text)
- `ROADMAP.md`, `specs/README.md`, `specs/031-python-recipe-builder/verification.md` (new)

No file in `LoopStructural/` and no Rust file changes.

## Test strategy

- Rebuild the extension after S1 (`maturin develop --release`, see Technical context). Then
  `.venv/bin/python -m pytest tests/native/test_engine_*.py tests/native/test_recipe_builder*.py`.
- Fast gallery checks: `pytest tests/examples/test_gallery_pairs.py`.
- Golden: `pytest -m golden_slow tests/native/test_recipe_builder_build.py
  tests/native/test_builder_examples_golden.py` and `python -m tests.model_golden.regenerate
  --case an_onlap_unconformity` (check mode) after the write.
- Examples (SC-002): `pytest -m example_gallery tests/examples` (v1 and v2).
- Docs (SC-006, SC-007): `make -C docs html`, then `pytest -m docs_built
  tests/examples/test_gallery_pairs.py`. Locally only if the docs dependencies are
  installed; else CI.
- SC-005: `git diff --stat -M <base> -- examples/v1` shows renames at 100 % only, `git diff
  <base> -- LoopStructural` is empty, and `tests/unit/test_public_api_contract.py` passes.
- Solved values are compared with 1 thread only (spec 028 note).
- Final: full `pytest`, `ruff check LoopStructural packages`, `black --check` of the new
  files.

## Requirement coverage

| Item | Covered by |
|---|---|
| FR-001 | D3 constructor (`origin`, `maximum`, `nsteps`, local frame, `data`); D7 `read_table`; D15 FR-001 tests |
| FR-002 | D3 `add_foliation`, `add_fault`, `add_unconformity`, `add_onlap_unconformity`; D5; D6 table; OP3, OP4 |
| FR-003 | D3 `add_fold_frame`, `add_folded_foliation`, `add_folded_fold_frame`, `add_domain_fault`, `add_abutting_fault`, `splay`; D6; OP7, OP11 |
| FR-004 | D4 history rules; D5 event positions; OP2; D15 FR-004 test |
| FR-005 | D3 `data` argument of each method; D7 |
| FR-006 | D7 warning at the call and `merge` at `to_dict`; D15 test |
| FR-007 | D6 unsupported table and the checks at once; D2 `_name_of`; D5 group checks; D15 tests |
| FR-008 | D4 mapping; D6 key sets; D15 loader tests |
| FR-009 | D3 `build` (no file); scenario 1 test |
| FR-010 | D3 `check`; D8; scenario 5 test |
| FR-011 | D3 `to_dict`, `save` (OP10); D15 FR-011 test |
| FR-012 | D3 copies; D7 copy at the call; scenario 3 test |
| FR-013 | D9 `__repr__`; story 4 test |
| FR-014 | D9 `_repr_html_`; story 4 test |
| FR-015 | D10 renames; SC-005 check |
| FR-016 | D11 twins (17) and table; OP8 |
| FR-017 | D11 list (3 lines) and notes in `examples/v2/README.rst`; D13 SC-003 test |
| FR-018 | D4 "a key goes in only when given"; D3 `nsteps` and `basement` rules; scenario 6 test |
| FR-019 | D12 gallery folders; D13 SC-007 tests |
| FR-020 | D2 `FeatureHandle`, `_name_of`; scenario 8 test |
| SC-001 | D14 (24 golden example cases, OP6 for 5 of them); D15 analytic cases (`an_fault_throw`, `an_erosional_unconformity`, `an_onlap_unconformity`, `an_fold`, `an_fault_splay`, `an_abutting_fault`, `an_domain_fault`); CI: D13 `golden-slow` shard 5 |
| SC-002 | D10 glob of `test_example_gallery.py` (`example_gallery` job); D13 engine install in that job |
| SC-003 | D13 `test_each_v1_example_has_a_twin_or_a_list_line` |
| SC-004 | D15 scenario 4 test and `test_sc004_one_million_rows`; CI: D13 `golden-slow` shard 5 (the `golden_slow` test) and the default `pytest` run |
| SC-005 | D10 renames; Test strategy SC-005 checks |
| SC-006 | D11 rule; D13 `test_twins_draw_the_same_number_of_figures` (documentation job) |
| SC-007 | D12; D13 `test_v1_gallery_keeps_the_old_folder` and `test_old_pages_exist` |

Gaps:

- SC-001 for `ex_basic_6_unconformities_and_faults` and `ex_basic_7_fault_parameters_a` to
  `_d` does not compare the unit ids (OP6). The maintainer must accept this, or the spec
  must change.
- SC-006 and SC-007 page checks run only after a docs build (documentation CI job, or
  locally with the docs dependencies).
- Scenario 7 depends on the new golden case of OP5 and on the OP4 wording change.

## Cascade

- Spec 031 `spec.md`, story 1 scenario 7: "an onlap unconformity on the younger one"
  becomes "on the older one" (OP4), if the maintainer accepts OP4.
- Spec 031 `spec.md`: SC-001 gets the OP6 exception, if the maintainer accepts OP6.
- Spec 008 (golden suite): a new analytic case `an_onlap_unconformity` and example paths under
  `examples/v1/` (D10, OP5). Its documents list the analytic cases.
- No other spec changes. Spec 028 does not change (the package layout is not part of its
  handover; the public names stay).

## Handover

For later specs (a builder from a loaded model, edits from builder changes, Python
functions):

- Python: `loop_model_core.RecipeBuilder` with the members of D3, `loop_model_core.FeatureHandle`
  (`name`, `kind`), module `loop_model_core.builder`.
- The mapping of `to_dict()` (D4): version 3, inline table, history in call order, group
  rows by rule R8.
- The package has the mixed maturin layout: pure Python modules go in
  `packages/loop_model_core_py/python/loop_model_core/`, the extension is
  `loop_model_core.loop_model_core`.
- Gallery: v1 examples in `examples/v1` (output `_auto_examples`), v2 examples in
  `examples/v2` (output `_auto_examples_v2`); the list of examples with no twin is in
  `examples/v2/README.rst`.
- Golden: analytic case `an_onlap_unconformity`; helper
  `tests/native/builder_golden.py::compare_to_reference`.
