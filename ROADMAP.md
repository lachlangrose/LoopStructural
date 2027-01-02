# LoopStructural 2.0 Roadmap

This is the living plan for the "LoopStructural 2.0" effort: a methodical,
staged rebuild of the modelling core, replacing a prior attempt
(`~/dev/Loop2`, branch `loopstructural2.0`) that tried to split the codebase
into a package-per-concern workspace in one push and lost the ability to
verify results along the way. Every stage here ships as an independently
testable, reversible release instead.

Read this file first in any session touching the restructuring work. Update
it as stages complete or decisions change; it is the source of truth, not
any individual conversation's memory.

## Target outcomes

1. A YAML/JSON model definition format: a recipe capturing parameter choices
   and either the data itself or a reference to it, that can be built into a
   model.
2. Interpolation code extracted so it's usable outside the LoopStructural
   framework.
3. Hardened tests, logging, and reproducibility.
4. A graph-based backend for storing the model, while keeping the current
   `GeologicalModel` API/structure for evaluation. The graph representation
   makes it easier to round-trip to/from the YAML/JSON recipe.
5. `loopresources` included as a package inside this repository.
6. Cross-repo compatibility maintained with the LoopStructural QGIS plugin
   (kept as a separate repo — see Decisions).
7. `map2loop` tools included as a package inside this repository.
8. Intrusion workflow hardened, possibly rewritten — scope to be decided via
   dedicated discussion once the graph backend (outcome 4) lands.

## Decisions

### Repo shape
`loopresources` and `map2loop` become uv-workspace packages inside this
repo — they have real code-level coupling with LoopStructural (map2loop's
output is literally a LoopStructural input recipe, the outcome-1 format) and
a similar audience. The **QGIS plugin stays a separate repo**
(`~/dev/plugin_loopstructural`): it needs a live QGIS environment to test,
has a release cadence tied to QGIS API compatibility, and shares almost no
code with the modelling library. It becomes a pinned consumer of published
LoopStructural releases, with compatibility enforced by CI (see below)
rather than by living in the same repo.

### Loop2's role
Loop2 is a parts-bin, not a merge target. Its `loop_common`/
`loop_interpolation` packages are pure math/geometry, already tested green,
and already had real bugs found and fixed there (NaN-masking via
`== np.nan`, a `dirty` flag that was a permanent no-op,
`evaluate_gradient` returning `None`) — reuse them when we reach outcome 2
rather than re-deriving the same bugs from scratch. Its schema/graph/engine
layer (`loop_model`/`loop_engine`) is incomplete even there (unconformities
not fully wired into the compiler, no fold-frame equivalent) and gets a
fresh design in this repo for outcome 4, using Loop2's `DESIGN.md` as
inspiration only, not as code to port.

### Versioning policy
Current version: `1.6.28`. Strict SemVer from here:
- **1.x stays truly backward compatible.** Any module-path move/rename
  (e.g. the `datatypes` → `geometry` move) requires a re-export shim with a
  `DeprecationWarning`, kept for at least 2 minor releases — see `COMPAT.md`.
- **The graph-backend stage (outcome 4) is reserved for the `2.0` major
  bump** — the one place an intentional, announced breaking change is
  allowed, backed by a `GeologicalModel` compat facade (pattern already
  proven in Loop2's `packages/loopstructural/src/loopstructural/api/compat.py`)
  so old scripts keep running.

### Release cadence — two tracks
- **Routine track (unchanged):** bug fixes / additive features keep flowing
  through the existing `release-please` automation on every merge to
  `master`.
- **Stage-release track:** each roadmap stage below ends in a minor version
  bump, released first as `vX.Y.0rc1`, held for a **minimum 1-week soak
  window**, promoted to stable only once:
  1. The full example gallery runs headless (current CI only runs unit
     tests — see `.github/workflows/tester.yml`).
  2. The QGIS-plugin compat CI job (`.github/workflows/qgis-compat.yml`)
     passes against the RC.
  3. Every changelog entry touching a module path the plugin imports has a
     matching entry in `COMPAT.md`.

### QGIS-plugin compatibility
The plugin imports internal paths directly (not just the top-level public
API): `LoopStructural.modelling.core.fault_topology`,
`LoopStructural.modelling.features` (incl. `.fold`, `.builders`, and the
underscore-prefixed `._feature_converters`),
`LoopStructural.modelling.core.stratigraphic_column`, `LoopStructural.utils`,
`LoopStructural.datatypes`, plus top-level `GeologicalModel`,
`FaultTopology`, `StratigraphicColumn`, `getLogger`. Treat all of these as
de facto public API: changes there always get a deprecation shim, never a
same-release removal. `.github/workflows/qgis-compat.yml` checks this out
against the plugin's own test/import suite on every PR/push to `master`, not
just at release time.

**Amended 2026-12-02 (maintainer decision, spec 009 C-001):** the maintainer
owns the plugin, and the plugin changes together with LoopStructural. Only
the public `GeologicalModel` API stays a hard boundary. An internal module
that the plugin imports can change without a deprecation shim, if
`COMPAT.md` has an entry and the plugin is changed in the same release. The
compat job runs against the plugin version for that release.

### Legacy interpolator payloads (spec 005, FR-019)
Decision date: 2026-11-03 (spec 005, decision C-003, user decision). Amended on 2026-11-05 (C-018, user decision).

A legacy interpolator payload has no recoverable transform. The payload
does not store the local origin or the local rotation. The loader cannot
find them from the data.

On the 1.x line, the loader keeps the old behaviour. A call with no choice
loads the payload with the identity frame. It emits one `FutureWarning`.
The warning names the choices and says that the next major release raises
an error.

The caller can choose now:
- `local_origin` and `local_rotation` (both). The caller states the
  transform.
- `declare_identity=True`. The caller states that the transform is the
  identity.

A partial transform (only one of `local_origin` and `local_rotation`)
raises `InterpolatorFormatError`.

At the next major release, the loader raises `InterpolatorFormatError` for
a call with no choice. The code carries a note to remove the fallback
(`_STRICT_LEGACY` in `loop_interpolation._frame_persistence`).

New payloads carry `format_version: 2`. A reader from before S3 fails on
such a payload with a `TypeError` that names `format_version`.

No stage of spec 005 breaks the 1.x public API (FR-028).

The policy for a transform change, after constraints exist, is "reject at
use" (decided 2026-11-05). The interpolator raises `StaleFrameError` at the
next `set`, `evaluate` or `save` call. The interpolator changes no state.

### Deprecation of GeologicalModel.rescale and scale (spec 005, S4)
Decision date: 2026-11-05 (spec 005, decisions C-013 and C-016).

`rescale` (local to world) and `scale` (world to local) keep their behaviour
and their signature. Each one emits a `DeprecationWarning`. The warning names
`bounding_box.reproject` and `bounding_box.project`.

This replaces the status-log entry "2c-3". That entry said that both methods
stay as signature-stable pass-throughs. The tier stays "stable" until removal.

Removal is not before 2 minor releases after the first release that warns.
Removal is also not before the known callers (the QGIS plugin) have moved.
The library no longer calls either method.

### Misfit diagnostics of GeologicalFeature (spec 005, S5)
Decision date: 2026-11-05 (spec 005, S5, Q2).

The misfit methods `evaluate_gradient_misfit` and `evaluate_value_misfit`
keep their names and their public shape. The gradient value is now a cosine
in world coordinates.

A stale model gives a `UserWarning` and NaN. The model is not rebuilt.

The new methods `evaluate_gradient_cosines` and `evaluate_value_residuals`
give the 1-D result. The notice is in `COMPAT.md`.

### Residuals of faulted features (spec 005, S6)
Decision date: 2026-11-06 (spec 005, S6).

The residual diagnostics of a faulted feature evaluate the interpolator at
the restored positions. S5 decision 8 changes for the two private methods
`_value_residuals_fresh` and `_gradient_cosines_fresh`. The notice is in
`COMPAT.md`.

### EuclideanTransformation (spec 005, S6)
Decision date: 2026-11-06 (spec 005, S6).

This is a behaviour change. The class had four defects: the 3D `fit`, the
sign of the fitted angle, the reversed z axis, and the silent need for
scikit-learn. The physical effect was a mirrored z axis and a wrong rotation
of the map view for some lines.

One class now lives in `loop_common`. `LoopStructural.utils` re-exports
it. This reverses item 2c-5 of the stage sequence, which was closed as
deferred. The notice is in `COMPAT.md`.

### Recipe version 2 (spec 012)
Decision date: 2026-12-02 (spec 012, maintainer decision).

The model recipe moves to version 2. It is YAML 1.2, read and written with
`ruamel.yaml`. The schema is `LoopStructural/modelling/core/recipe_v2.schema.json`.
Each kind has closed settings. Relations are explicit, and the build order
comes from the relations. Version 1 JSON recipes still load.

`save_recipe(filename, data_reference=None, *, solved_fields=False)` writes
the recipe. With `solved_fields=True`, the solved fields go to
`<stem>.fields.npz` next to the recipe. `load_recipe(filename, *, solved_fields=True)`
reads it and loads those fields when the file exists.

`to_recipe_json` and JSON output from `save_recipe` are deprecated. They are
removed at 2.0.

### Recipe version 3 and geological history (spec 020)
Decision date: 2026-12-10 (spec 020).

Two decisions of spec 020:

- Relations between faults stay explicit in the recipe.
- Relations between faults and units, and between unconformities and faults,
  come from the position in the history. An explicit list wins.

Recipe version 3 replaces the stratigraphic column. The model reads and saves
version 3 only. `convert_recipe` converts version 2 to version 3. Python 1.x
cannot read version 3.

### Native fault application (spec 007)
Decision date: 2026-11-27 (spec 007, FR-015).

The native path is an optional Rust kernel in the package `loop-model-core` (module
`loop_model_core`), separate from the solver core `loop_interpolation_core`.
The Python path stays the reference and the fallback.
The `uv.lock` of the repository needs a new lock on master to include `loop-model-core` (spec 007 plan, Answers, T038).

The native path is on by default when the kernel is installed and
`FAULT_KERNEL_VERSION` matches. To turn it off, set
`LoopStructuralConfig.native_faults = False` or the environment variable
`LOOPSTRUCTURAL_NATIVE_FAULTS=0`. The setting wins over the environment
variable.

The tolerance is 1e-8 times the model box (spec 003 FR-004).

The stages are: S1 computes the restore order once. S2 is the native restore. S3
gives the native values and gradients. S4 builds the wheels.

See `specs/007-native-fault-kernel/spec.md`.

### Rust-only end state and the common crate (spec 013, C-010)
Decision date: 2026-12-06 (spec 013, C-010, maintainer decision).

The Rust overhaul is the 2.0 change. Until 2.0, 1.x does not change.
Compatibility is weak: a shim is enough (FR-010).

Crates. The workspace has one root `Cargo.toml`. The engine crates have no
`pyo3`, `numpy` or `wasm-bindgen` dependency:

- `loop_common_core`: the shared types (grid, bounding box, rigid transform,
  observations, errors, solve report, the `Interpolator` trait).
- `loop_interpolation_core`: the solver crate. It holds the methods.
- `loop_model_core`: the model crate.

The binding crates are `loop_interpolation_core_py`, `loop_model_core_py`,
`loop_common_core_py`, `loop_interpolation_core_wasm` and `loop_model_core_wasm`.

Release unit. All Rust crates have one version (`version.workspace = true`)
and one release. The release-please component is `loopstructural-native`.
The entry is `packages/loop_common_core`. The Python packages keep their own
entries.

Boundary between model and interpolation. The model crate builds only
through the `Interpolator` trait. It does not depend on the solver crate. The
solver crate holds the methods. The script
`packages/loop_common_core/tools/check_layers.py` checks the layers. It fails
when a shared type is defined twice, when an engine crate depends on a
binding library, when the model crate depends on the solver crate, or when
the model crate uses solver rows outside the listed exceptions.

The `loop_common` fold. The package `loop_common` folds into
`LoopStructural.common` in 2.0. The package `packages/loop_common` stays as a
shim wheel. Each old import path works and gives a `DeprecationWarning`. The
text is:

`{old} moved to {new}; the old path is removed in 3.0`

Python classes that are views of Rust objects:

- `BoundingBox` is a thin view of the Rust `BoundingBox`. It keeps the numpy
  API.
- The rigid rotation check (`validate_rigid_rotation`) calls the Rust
  `RigidTransform`.
- The structured grid geometry and the trilinear weights are a thin view of
  `StructuredGrid3D`.

The tetra supports belong to spec 014. The observation classes stay numpy
data.

`Model` API of the model crate (spec 013, Answer A13). `Model` reads a
recipe and builds the model, or loads it from a solved-field file. It
supports `update` and evaluation. A recipe has no entry for a feature that
Python defines. The caller registers such a feature with
`Model::add_external_feature(name, depends_on)`. An external feature is not
in the recipe. It is evaluated through the callback. A call to `update` with a
stale external feature and no callback gives an error.

Names (2026-12-09, maintainer decision). The specs 013, 016 and 017 call this
type `Engine`. It is now `loop_model_core::Model`. The read-only result of a
build, which the specs call `Model`, is now `loop_model_core::model::ModelSnapshot`.
`Engine::model()` is now `Model::snapshot()`. The Python binding can export
`Model` as `GeologicalModel` (not taken: spec 028 uses `Model`).

2.0 plan. The Python modelling code is removed one stage after each gate
(see Stage 5). `GeologicalModel` stays the entry point. A 1.x call still
works, or works through a shim with a `DeprecationWarning`. The calls that no
shim can keep are in the next section. The shim paths are removed in 3.0.

Native tetrahedral mesh (`specs/014-native-tetmesh`): the mesh in the common crate, with the oriented-box lookup. State: built.

native PLI and P2 methods (spec 015): mesh interpolation in loop_interpolation_core on the mesh of spec 014; the model crate builds no mesh rows.

### Removed in 2.0
A call that no shim can keep goes here, with a major-version note.
Today the list is: none.

### Rust-only modelling workflow (specs 016 on)
Decision date: 2026-12-08 (maintainer decision).

The modelling workflow must run from Rust with no Python. Python becomes a
thin wrapper. The work is about two things: the record of the relationships
between geological events, and the correct instructions for the
interpolation methods. The tests of the methods are not part of these specs.
A change of one part of a model must not make it necessary to build the whole
model again.

One spec for each step:

1. Recipe model and relationships (`specs/016-rust-recipe-model`). Built on branch `feat/016-rust-recipe-model`. Recipe, data, events, relationships, edits, impact report and save are in `loop-model-core`. No solve.
2. Foliation (`specs/017-native-foliation-build`). Built on branch `feat/017-native-foliation-build`. Foliation instructions (FDI, PLI, P2), build, unit ids, partial update, undo and solved fields are in `loop-model-core`. Faults, folds and unconformities are later specs.
3. Unconformity: erode and onlap (`specs/018-native-unconformity`). Built on branch `feat/018-native-unconformity`. `loop-model-core` applies the cuts and base restrictions of unconformities for FDI, PLI and P2 foliations after the solves. An edit of extents solves nothing. The update report names column disagreements. The solved fields keep the cuts. Faults and cuts of faults are step 4 (spec 019). `regions` entries are a later spec.
4. Fault (`specs/019-native-fault`). Built on branch `feat/019-native-fault`, after spec 020 (recipe version 3: the history gives the faults and the cuts of a fault). FDI fault frames, independent and cut faults, faulted FDI, PLI and P2 foliations, displacement query, fault edits and solved fields are in `loop-model-core`. Not built: linked faults, splays, domain faults and `regions` entries.
   - Mesh fault frames (`specs/021-native-mesh-fault-frames`). Built on branch `feat/021-native-mesh-fault-frames`. PLI and P2 fault frames, mixed methods, one settings check for faults and foliations, the save and load of mesh frames, and the frame build times (`specs/021-native-mesh-fault-frames/measurements.md`) are in `loop-model-core`.
5. Faulted fault (`specs/022-native-faulted-fault`). Built on branch `feat/022-native-faulted-fault`. A younger fault displaces an older fault: the older fault is built from data restored through the closure of its `faults` list, with FDI, PLI or P2. An older fault that displaces a younger one is an error at load and at each edit. A foliation is restored through the closure of its list, with a warning for a fault that an explicit list does not name. Abutting faults and splays stay blocked (steps 6 and 7).
6. Abutting fault (`specs/023-native-abutting-fault`). Built on branch `feat/023-native-abutting-fault`. A fault that abuts another fault has values of coordinate 0 only on the stated side of the abutted fault, with FDI, PLI or P2, also when a younger fault displaces it. Outside the support of the abutted fault the plane decides with the sign of the field (a difference from Python). An abut edit or a new solve of the abutted fault gives the abutting frame only a new mask. Splays stay blocked (step 7).
7. Splay fault (`specs/024-native-splay-fault`). Built on branch `feat/024-native-splay-fault`. A splay fault builds with rows that fix its surface to the main fault surface in the default region of Python, with FDI, PLI or P2. A splay relation no longer blocks a fault. A fault is still blocked by a `regions` entry together with `splays` (its own, or the `splays` of another fault that names it), a region source that is a fold frame, a folded fold frame, not declared or blocked (spec 026), a cut whose source is not a foliation or a domain fault, or a blocked fault in its `faults` list, its `abuts` or its main faults.
8. Fold (`specs/025-native-fold`). Built on branch `feat/025-native-fold`. Fold frames (FDI, PLI, P2), folded foliations and folded fold frames (DFI, P2Fold) build from the recipe. The engine fits the rotation profiles (S-variogram guess, MINPACK fit) or reads supplied profiles. A history fold event folds the older groups. The fold rows have the measure weight. This changes spec 011 C-004.
9. Domain fault and `regions` (`specs/026-native-domain-faults-regions`). Built on branch `feat/026-native-domain-faults-regions`. A domain fault builds with FDI, PLI or P2 and is an event of the history with a positive list and a negative list of older events. The `everywhere`, `positive` and `negative` region entries of foliations, domain faults and faults are applied. A domain fault, a crop or a region entry no longer blocks a feature. See the decision entry "Domain fault event and region differences (spec 026)".

Step 3 is `specs/018-native-unconformity` (built) and step 4 is `specs/019-native-fault`.
Decision of 2026-12-09 (maintainer): step 4 solves FDI
fault frames only. PLI and P2 fault frames are the next spec, before step 5.
`regions` entries get a later spec.

Decision of 2026-12-17 (spec 024): spec 024 refines the impact rule of spec 016 FR-007. An edit of the displacement, the profile or the steps of a main fault does not solve its splay frame again.

Draft specs for the remaining steps were written on 2026-12-10. Specs 021 to
023 were reviewed on 2026-12-10. Specs 024 to 028 are not reviewed yet:

- PLI and P2 fault frames: `specs/021-native-mesh-fault-frames` (before step 5).
- Steps 5 to 8: specs 022 to 025. The fold step does not depend on steps 5 to 7.
- Domain faults and `regions` entries: `specs/026-native-domain-faults-regions`.
- Surfaces and block model export: `specs/027-native-surfaces-block-model`. Built on branch `feat/027-native-surfaces-block-model`: isosurfaces, stratigraphic and fault surfaces that end exactly at cuts and faults, a block model of unit ids, and the common IO package `loop-io-core` with a VTK XML writer.

Decision of 2026-12-17 (maintainer, spec 027 FR-018): the surfaces and the block model
are held in one data structure in the shape of the `loop3d` live-link objects, in a new
common IO package `packages/loop_io_core` (crate `loop-io-core`, no dependency on the
engine or the viewer). Its first writer is VTK XML. When the `loop3d` viewer moves into
this repository, the package merges into the viewer `loop3d-io` package as a move, and the
viewer VTK reader becomes the second reader of the export tests.
- A Python object and a command line on the engine:
  `specs/028-engine-python-object-cli`. These come after the steps above.

Decision of 2026-12-18 (spec 028): the Python object is a new class `loop_model_core.Model`.
`GeologicalModel` does not change in 1.x; a 2.0 spec decides any delegation. The package
does not export `NativeModel` or `NATIVE_MODEL_VERSION`, so the native path of
`GeologicalModel` stays off.

Retire condition (spec 028): a module of the retire list of spec 013 is removed only when
(1) the owner gate of spec 008 for that module passes on the engine through
`loop_model_core.Model`, and (2) the delegation decision of FR-019 is made.

`GeologicalModel` does not change in specs 016 and 017.

Decisions of 2026-12-10 (maintainer, review of specs 021 to 023):

- The mesh frame instructions of spec 021 are generic. Spec 025 uses them
  for PLI and P2 fold frames.
- When the settings checks of faults and foliations are merged, the rule of
  the foliation wins. A fault result that changes is listed and checked
  again against Python.
- An older fault that displaces a younger fault is an error at load and at
  each edit. Spec 022 builds the check, because spec 020 is built. Spec 020
  FR-015 has a note.
- A foliation is restored through each fault of the closure of its list,
  with a warning for a fault that its explicit list does not name. The list
  of a faulted fault gives no warning.
- Spec 019 FR-002 lists the differences from Python in the instructions and
  in the evaluation. Spec 023 adds the side of the abut plane outside the
  support of the abutted fault: a Python run on 2026-12-10 confirms the
  defect, so the engine fixes the sign.
- A new solve of an abutted fault, or an edit of an abut, gives the abutting
  frame only a new abut mask, not a new solve. This changes the impact table
  of spec 016 FR-007 (cascade into spec 016).
- PLI and P2 fault frames are not an error after spec 021. This changes spec
  019 FR-003 (cascade into spec 019).

### Measure weight of PLI and P2 mesh terms (spec 029)
Decision date: 2026-12-17 (spec 029).

- A PLI or P2 row that is integrated over an element or a face has the
  weight `w * measure / reference measure`.
- The reference volume is the volume of the axis-aligned box of the nodes,
  divided by the element count.
- The reference area is the mean area of the faces of the mesh. The mean
  area factor is 1.
- Point data rows, tangent data included, have the weight `w`.
- Frame and fold orthogonal rows ask for the factor: `element_weighted=True`
  in Python, `Observation::Tangent { element_weighted: true, .. }` in Rust,
  and kind `"orthogonal"` in the binding. There is no opt-out.
- This is a minor change. It needs no major-version note.
- `scaled_stop` is removed. Rust mesh fault frames now stop on the default
  CG rule, with the P1 limit of 10 times the number of nodes.
- P2 mesh fault solves are parked (user, 2026-12-17). They converge now, but
  one P2 frame takes 20 to 40 min of CG. The slow and failing P2 tests are
  `#[ignore]` and run with `-- --ignored`. A later spec studies P2 speed.

### Measure weight of the fold rows (spec 025)
Decision date: 2026-12-17 (spec 025).

- The fold orientation, fold axis and fold normalisation rows of DFI and P2Fold have the weight `w * element volume / reference volume`, in Python and Rust.
- Python DFI no longer multiplies these rows by the raw element volume. Row normalisation cancelled that factor, so the weight now carries it.
- The fold regularisation rows and the fold frame orthogonal rows have had the factor since spec 029.
- This is a minor change. It needs no major-version note. The fold references are regenerated.

### Domain fault event and region differences (spec 026)
Decision date: 2026-12-18 (spec 026, FR-018).

- The domain fault event is a new, optional event kind of recipe version 3. A recipe without it loads and builds as before. Python has no such event.
- The event has a positive list and a negative list of older events. The engine crops each feature of a list to its side at value 0, as an explicit `cut_by` entry does. An explicit `cut_by` entry wins over the position.
- Each side has one column for each side of the domain fault. Both sides share one basement. The positive side is on the zero surface (value 0 belongs to the positive side).
- Load errors: an older event in no list or in both lists, and a list item that is not older than the event (FR-019); a group that holds units of both lists (FR-020); a younger fold event that would fold the domain fault (FR-021); a relation between events of the two lists that crosses the lists.
- Domain crops (OP2): a group function and the feature of a fault event can have explicit `cut_by` entries whose source is a domain fault. Other explicit `cut_by` entries stay an error. A domain crop replaces the derived crop of the same domain fault.
- Group split (OP2): a unit with a group block that follows a unit of an open group starts a new group with no contact, when the two group functions have domain crops of one domain fault with opposite `keep`. The converter keeps the domain crops of v2 group functions and v2 faults.
- FR-007 difference 1: a sign region entry with no point or no vector gets them from the solved source (rule of FR-009: the data point with the smallest |v(x)|, and the horizontal gradient there). Python uses the first query point below 0.
- FR-007 difference 2: outside the support of the region source, the side is the sign of the source value, extended outside its support. Python uses d = (point - x) . vector. The Python comparison (SC-003) skips these points.
- A domain fault support has no domain growth and no default tol (as Python).
- `onlap_domain` is ignored because of a spec 020 converter defect (an onlap entry on the younger group). See `specs/026-native-domain-faults-regions/verification.md`.
- This changes the edge cases of spec 018 and spec 019 that block a feature with a `regions` entry. It is a minor change. It needs no major-version note.

### Python recipe builder and gallery v1 and v2 (spec 031)
Decision date: 2026-12-20 (spec 031).

- The recipe builder is pure Python in the engine package: `loop_model_core.builder.RecipeBuilder`, exported as `loop_model_core.RecipeBuilder`. It writes a version 3 recipe (`to_dict`, `save`) and builds a `loop_model_core.Model` (`build`). `LoopStructural` does not import it. There is no Rust change.
- The engine package uses the maturin mixed layout: the extension is `loop_model_core.loop_model_core`, and the package `loop_model_core` re-exports its names.
- Gallery: the v1 examples move to `examples/v1` (page folder `_auto_examples`, so the old page addresses stay). The v2 twins are in `examples/v2` (page folder `_auto_examples_v2`). A v2 twin builds the model of its v1 example with the builder.
- Release note: a new feature, so a minor version of the engine package. No public `GeologicalModel` API changes.
- Known gap (OP12, follow-up): a change only in the engine Python package (`packages/loop_model_core_py/python`) does not start a release of the engine package. The release-please configuration does not change in this spec.

### One vector column set in version 3 tables (spec 033)
Decision date: 2026-12-20 (spec 033).

- A version 3 table stores each orientation only as `vx vy vz` and `vector_type` (`normal`, `gradient`, `tangent`, any letter case; empty is `normal`). The model never stores `strike`, `dip` or `polarity`, so two forms of one orientation cannot disagree.
- The engine load rejects `nx ny nz gx gy gz tx ty tz`, `strike`, `dip` and `polarity`. Only the explicit import (`Model.import_orientations`, `RecipeBuilder.import_orientations`, `loop-model convert --orientations import`) and the version 2 converter read them. The import applies `polarity` to every orientation. The export adds strike and dip.
- The internal prepared columns of the solve keep their names; `prepare_data` is the one translation point.
- Release: minor release of the engine package (version 3 is not released).

### Separate direction and distance for frames (spec 035)
Decision date: 2026-12-23 (spec 035).

- In the engine, coordinates 1 and 2 of a fault frame and a fold frame are now a unit direction `t` and a distance `T`. The direction `t` is an axis and a pitch. It applies to the gradient of coordinate 0. The distance `T` satisfies `t·∇T = 1`, and `T = 0` on a start surface. This is the default model.
- `model.frame_model: scalar` in the recipe gives the old model.
- `GeologicalModel` (Python) still uses the old model.
- A fault stores `T / L`, where `L` is the length of the fault axis of that coordinate. A fold frame stores `T`.
- The gradient of coordinate 1 or 2 is not a direction. Use `Model::evaluate_frame_direction` for the direction. Use `Model::evaluate_frame_gradient` for the gradient.
- An axis profile that was fitted for the old coordinate 1 needs a new fit.
- A solved fields file from before spec 035 has no headings. Its faults and fold frames are stale for the new model. The next update builds them.
- A solved fields file of the new model has version 2. An engine from before spec 035 stops with an error when it reads this file. A file of the old model keeps version 1.
- A fault slip that is given only as gradient vectors of coordinate 1 is not used in the new model. The build gives a warning. Give `fault_slip_vector` or normal vectors.
- The build report (`UpdateReport::frames`, `frames` in the JSON report) shows these cases: nodes that do not connect to the start surface, closed streamlines, nodes with no direction, and data that do not agree.

### Cancel in the middle of a solve (spec 037)
Decision date: 2026-12-31 (spec 037).

- The cancel flag of `UpdateControl` reaches the solvers through `Interpolator::solve_cancellable`. Each solver reads it before each iteration. A cancelled solve gives `CoreError::Cancelled` and no partial result.
- A method from outside the library that does not have `solve_cancellable` still works. Its solve then runs to its end.
- A step that prepares a solve (the mesh, the rows, the matrix, the multigrid levels) runs to its end.
- A progress function that raises at the start of the last solve now stops the update. Before spec 037, the update was complete and had a warning.

## Stage sequence

- [x] **Stage 0 — Planning infra.** This file, release/versioning/compat
  policy, memory updated. Immediate fix for the live `datatypes` regression
  (see `COMPAT.md`).
- [x] **Stage 1 — Harden (outcome 3).** Tests/logging/reproducibility on the
  current codebase — formalizing what's already happening informally in
  recent commits (fault-cycle detection, unconformity fixes, builder
  pattern).
  - [x] **1a — API contract.** `API.md`: three-tier (stable/provisional/
    internal) public-API contract, backed by a `@public_api` decorator +
    registry (`LoopStructural/utils/_api_registry.py`) and a checked-in
    signature snapshot (`tests/fixtures/api_surface_snapshot.json`,
    enforced by `tests/unit/test_public_api_contract.py`). Added
    `FeatureBuilderRegistry` (`LoopStructural/modelling/core/_feature_registry.py`)
    and `GeologicalModel.create_and_add_feature(feature_type, name, **params)`
    as the extension point for new feature types — the 7 existing
    `create_and_add_*` methods became thin wrappers around it, unchanged
    signatures/behavior. Promoted `_feature_converters.add_fold_to_feature`/
    `convert_feature_to_structural_frame` (previously imported directly by
    the QGIS plugin from a private module) to first-class provisional
    `GeologicalModel` methods. **Not done yet:** migrating the eventual
    intrusion-workflow rewrite (Stage 6) onto the registry, and the rest of
    Stage 1's hardening work (coverage/logging/reproducibility beyond the
    API contract).
  - [x] **1b — Logging & timing infrastructure.** Added
    `LoopStructural/utils/_log_sinks.py` (`LogSink` ABC extension point +
    `StreamSink`/`FileSink`/`SqliteSink` built-ins, `add_sink`/
    `remove_sink`) and `_log_timing.py` (`timed_stage` context manager,
    `timed` decorator; both emit structured `stage`/`event`/`duration_s`/
    `run_id` fields via `logging`'s `extra=`, which `SqliteSink` stores in
    dedicated columns and exposes through `.query(...)` for run-history
    queries). `add_sink`/`remove_sink` are the documented handler-
    attachment point for host apps (a `LogSink` subclass, or a plain
    callable — no subclassing required) — the pattern the QGIS plugin's
    current "hook into the LoopStructural logger" approach can migrate
    to; the old direct-`addHandler` approach still works unchanged.
    `getLogger` itself is unchanged in behavior/signature but is now
    `@public_api(tier="stable")`-enforced (previously documented in
    `API.md` as stable but not registry-checked). `GeologicalModel.update`
    instrumented with `timed_stage` as the first real usage, wired
    end-to-end and tested against a real model build. New sink/timing
    surface documented in `API.md` under Provisional (see there); see
    `tests/unit/test_logging.py`. **Deferred to Stage 2:** this currently
    lives in `LoopStructural/utils/`, not yet in `loop_common` (which
    doesn't exist as a workspace package in this repo until Stage 2) —
    written so the sink/timing modules can move there largely unchanged,
    with `LoopStructural.utils.getLogger` becoming the thin compat shim
    at that point, per the original plan.
  - [x] **1c — Coding standards.** `pyproject.toml`'s `[tool.ruff.lint]`
    `extend-select` now includes `D` (pydocstyle, numpy convention via
    `[tool.ruff.lint.pydocstyle]`), `ANN` (type hints), and `B006`/`B008`
    (mutable/computed default arguments), alongside the already-enabled
    `B007`/`B010`. `E722` (bare except) was dropped from the `ignore` list
    so it's enforced again. `D`/`ANN` are **grandfathered per-file**: every
    `.py` file that existed under `LoopStructural/` before this change has
    an explicit `per-file-ignores` entry in `pyproject.toml` suppressing
    `D`/`ANN` there (with a comment explaining the policy), while `tests/`,
    `examples/`, `docs/`, and `setup.py` are exempted outright since they're
    not public API surface. Any **new** file added to `LoopStructural/`
    going forward is not on the grandfather list and gets both rule sets
    enforced immediately — matching "applies to new/changed code going
    forward; retrofit existing public surface opportunistically" without
    trying to force a one-shot retrofit of ~6,500 pre-existing
    docstring/type-hint findings across the current 121-file tree (that bulk
    retrofit remains explicitly out of scope, to be chipped away at
    file-by-file as each is touched — remove its grandfather entry once
    done). All 80 real `B006`/`B008` violations that existed at the time
    (mutable/computed defaults across 35 files, mostly `interpolators/`,
    `geometry/`, `modelling/features/`) were fixed — changed to `None` with
    the original default constructed inside the function body — and audited
    for whether the shared default was ever mutated in place; none were
    live cross-call state-leak bugs, all were latent-risk fixes. Four of
    those were on **stable**-tier `GeologicalModel` methods
    (`create_and_add_fault`, `create_and_add_intrusion`,
    `get_fault_surfaces`, `get_stratigraphic_surfaces`); per the API
    contract this needed `tests/fixtures/api_surface_snapshot.json` updated
    plus a `COMPAT.md` entry — logged under "Migration notices (not
    breaking, no shim needed)" since the effective default is identical for
    every existing caller. Every `print()` call in library code — including
    the `StructuredGrid2DGeometry.print_geometry()` display method — was
    routed through the module's `logger` instead (30 call sites). Added
    `.pre-commit-config.yaml` (black + ruff, pinned to matching versions)
    so violations are caught locally before commit.
    **Not done:** the keyword-only-arguments guideline (separating
    by-keyword params with a bare `*`) has no mechanical lint rule behind
    it — it isn't statically decidable which params are "meant" to be
    keyword-only — so it remains a documented policy applied
    opportunistically to new/changed code, not something retrofitted here;
    and the bulk docstring/type-hint retrofit of existing files described
    above.
- [x] **Stage 2 — Extract interpolation (outcome 2).** Ported
  `loop_common`/`loop_interpolation` from Loop2 (`~/dev/Loop2`, branch
  `loopstructural2.0`, tested green there: 546 passed/25 skipped before
  porting) into `packages/loop_common` and `packages/loop_interpolation`,
  each a standalone `src`-layout setuptools package with its own
  `pyproject.toml` and copied-over test suite. Root `pyproject.toml` gained
  `[tool.uv.workspace]` (`members = ["packages/*"]`) and `[tool.uv.sources]`
  mapping `loop-common`/`loop-interpolation` to their workspace paths, so
  `uv pip install -e packages/loop_interpolation` resolves `loop-common`
  from the local path instead of failing to find it on PyPI. Fixed real
  dependency-declaration gaps that existed in Loop2's own package
  `pyproject.toml`s (they only worked there because Loop2's shared
  workspace venv had every package's transitive deps merged together):
  `loop-common` was missing `scipy`/`pyvista`/`pyyaml` (all hard,
  module-level imports, not optional), and `loop-interpolation` didn't
  declare `loop-common` as a dependency at all despite importing it
  throughout. Both packages verified standalone in isolated venvs (not the
  repo's own dev env): `loop_common` 150 passed, `loop_interpolation` 396
  passed/25 skipped (surfe-only paths — `surfepy` is intentionally not a
  hard dependency, matching the existing optional-import pattern in
  `LoopStructural/interpolators/__init__.py`). Added
  `.github/workflows/packages.yml`: a matrix job (loop_common/
  loop_interpolation × python 3.10/3.11/3.12) that installs each package
  with its `[tests]` extra and runs its own test suite, triggered only on
  `packages/**` changes — independent from `tester.yml`, per the stage
  philosophy of independently testable/reversible units. This repo's prior
  `packages/` attempt lived only on the still-extant `dev/restructure`
  branch (never merged, so nothing existed on `master`/this branch to
  clean up) — that branch tried to move LoopStructural's own
  interpolators/tests out in the same push and is left alone, not touched
  or deleted, by this stage.
  **Deliberately unchanged:** nothing under `LoopStructural/` consumes
  these packages yet (no re-export shim, no internal interpolator swapped
  over) — confirmed by re-running the existing `tests/unit` suite in a
  clean venv (641 passed, 7 skipped, the same 7 pre-existing failures as
  on this branch before this change, all unrelated: 2D P1/P2 support and
  stratigraphic-column plotting/colour tests). Root install
  (`pip install -e .[tests]`, Python ≥3.9) is unaffected.
  **Not done / deferred:** (1) `requires-python` for the two new packages
  stays `>=3.10` (unchanged from Loop2; no 3.10-only syntax found, just an
  unreviewed floor) while the root package stays `>=3.9` — fine for
  installing either independently, but running a unified `uv sync`/
  `uv lock` across the whole workspace will raise the *effective* floor to
  3.10 since uv resolves one environment satisfying every member; `uv.lock`
  has deliberately not been regenerated in this stage (existing CI never
  reads it — `tester.yml`/`qgis-compat.yml` both use `uv pip install
  --system` with explicit dependency lists) but this is a decision point
  before anyone runs a workspace-wide `uv sync` locally. (2) Ruff's D/ANN
  policy (Stage 1c) isn't wired up for `packages/` — `linter.yml` only
  lints the `LoopStructural/` folder, and the ported code has its own,
  unreviewed pile of default-ruleset findings (mostly pyupgrade/typing
  modernization) under default rules; left for a future dedicated lint job
  if/when these packages get one. (3) `loop_common`'s lazy, guarded
  `from LoopStructural.export...` calls in `geometry/_point.py`/
  `geometry/_surface.py` (optional export helpers) mean it isn't fully
  decoupled from `LoopStructural` for those specific methods — not resolved
  here. (4) Loop2's `DESIGN.md`/`INTERPOLATION_DESIGN.md`/
  `ADMM_IMPLEMENTATION.md` design docs were not ported, code only, per
  outcome 2's scope.
- [x] **Stage 2b — Package `LoopStructural`, de-duplicate interpolation.**
  Turn `LoopStructural/` itself into a `packages/loopstructural` uv-workspace
  member (same `src`-layout/pyproject pattern as `packages/loop_common`/
  `packages/loop_interpolation` from Stage 2), then switch its interpolation
  code over to consume `loop_common`/`loop_interpolation` instead of its own
  copies — closing out the "Deliberately unchanged" gap left by Stage 2
  (nothing under `LoopStructural/` consumed the new packages yet). Any moved
  module path needs a `DeprecationWarning` re-export shim per the versioning
  policy (`COMPAT.md`), and the QGIS-plugin compat CI job
  (`qgis-compat.yml`) needs to stay green throughout since
  `LoopStructural.interpolators`/`.utils` are on the de facto public API
  list.
  **Known migration risks (interpolator-only comparison audit, 2026-07-27):**
  `LoopStructural/interpolators/` vs `packages/loop_interpolation` (+
  `loop_common/supports` for the support classes) is not a clean drop-in.
  `loop_interpolation` is mostly a backward-compatible superset (adds
  ADMM/fused-CG solvers, directional regularisation, pydantic constraint
  validation, diagnostics — and fixes real old bugs like `== np.nan` masking
  that was always `False`), but carries regressions that must be fixed or
  explicitly accepted before swapping:
  - **Bugs to fix in `loop_interpolation` first:**
    `P2Interpolator.add_gradient_constraints` does
    `self.support[elements[inside]]` — no `loop_common` support class
    defines `__getitem__`, so this raises `TypeError` whenever gradient
    constraints are used
    (`packages/loop_interpolation/src/loop_interpolation/_p2interpolator.py:113`);
    `add_value_constraints` in the same file silently drops a single value
    constraint (guard changed from `shape[0] > 0` to `> 1`, `:165`).
  - **Breaking renames/signatures to audit every call site for:**
    `StructuredGridSupport` → `StructuredGrid`; `TetMesh(nsteps_cells=...)`
    → `nsteps=...`; `StructuredGrid2D.vtk(node_properties, cell_properties,
    z)` → `vtk(z, *, node_properties=, cell_properties=)`;
    `GeologicalInterpolator.to_json()` return type `dict` → `str` (new
    `to_dict()` returns the dict instead).
  - **Numeric default flip:** `DiscreteFoldInterpolator`'s default
    `fold_norm` flips sign (`1.0` → `-1.0`) — changes fold results for
    callers relying on the default; needs a regression test before swap.
  - **Reachability gap:** `ConstantNormP1Interpolator`/
    `ConstantNormFDIInterpolator` exist in `_constant_norm.py` but are
    commented out of `loop_interpolation/__init__.py`'s imports and
    `interpolator_map` — unreachable via `InterpolatorFactory`/
    `InterpolatorType` until re-enabled.
  - **No package equivalent:** `LoopInterpolator`
    (`LoopStructural/interpolators/_api.py`, exported from top-level
    `LoopStructural.__init__`) has nothing corresponding in
    `loop_interpolation`/`loop_common` — port it or keep it as a thin
    in-tree wrapper over the package's `InterpolatorFactory`.
  - **Missing fold profile:** `fold_function/` port lacks
    `TrigonometricFoldRotationAngleProfile` (present in
    `LoopStructural/modelling/features/fold/fold_function/_trigo_fold_rotation_angle.py`)
    — tracked in 2c-11 below.
  These feed directly into 2c-9's "confirm default behavior is unchanged"
  audit and 2c-11's fold sub-task.
  **Delivered (2026-07-29):** `LoopStructural.interpolators` now consumes
  `loop_interpolation`/`loop_common` as the implementation backend, with
  compatibility aliases and `DeprecationWarning` shims at moved internal
  module paths (`_interpolator_factory`, `_interpolator_builder`,
  `_finite_difference_interpolator`). These shims are tracked in
  `COMPAT.md` and are scheduled for removal after 2 minor releases from
  their introduction. Root `pyproject.toml` now declares `loop-common` and
  `loop-interpolation` as dependencies, and the known P2 regressions
  identified above were fixed in `loop_interpolation` (`support[elements]`
  indexing bug, single-value-constraint drop).
  **Deferred from original wording:** promoting `LoopStructural/` itself to
  a separate `packages/loopstructural` workspace member remains optional
  follow-up work; the lower-risk dependency path (2c-1) landed first.
- [x] **Stage 2c — Insert `loop_common`/`loop_interpolation` into
  `LoopStructural`.** Concrete task breakdown for Stage 2b, produced by a
  codebase audit (2026-07-27) comparing `packages/loop_common`/
  `packages/loop_interpolation` against `LoopStructural/interpolators/`,
  `LoopStructural/geometry/`, and `LoopStructural/utils/`. Findings: most
  `LoopStructural/interpolators/supports/*.py` files are file-for-file name
  matches with `loop_common/supports/*.py` (diverged 10-40% in size since
  the Stage 2 port — same lineage, not independent); `_builders.py` is
  nearly identical (1-line diff) and is the safest pilot; `utils/maths.py`
  and `utils/_transformation.py` closely match `loop_common/math/`; the two
  `BoundingBox` implementations (`LoopStructural/geometry/_bounding_box.py`
  vs `loop_common/geometry/_bounding_box.py`) have diverged onto different
  APIs (global reprojection vs. local-frame transform) and need reconciling
  before they can be unified; fold interpolation is the most architecturally
  divergent and QGIS-compat-sensitive piece (`.fold` is on the compat list)
  and should move last. `loop_common/geometry/_point.py` and `_surface.py`
  still lazily import `LoopStructural.export.*` inside `save()` — a reverse
  dependency that must be resolved (moving `LoopStructural/export/` into
  `loop_common/io/`, currently empty) before `LoopStructural` can depend on
  `loop_common.geometry` without a cycle.
  - [x] **2c-1.** Decide and record whether `LoopStructural/` becomes a
    `packages/loopstructural` uv-workspace member (as Stage 2b's text
    implies) or simply gains `loop-common`/`loop-interpolation` as regular
    `[project.dependencies]` — the latter is lower-risk and can land first.
  - [x] **2c-2.** Pilot swap: `LoopStructural/interpolators/_builders.py` →
    delegate to `loop_interpolation._builders` (near-identical today).
    Proves the re-export pattern end-to-end through
    `LoopStructural.interpolators.__init__` →
    `LoopStructural.modelling.features.builders` → `qgis-compat.yml` before
    touching anything larger.
    Closed via the Stage 2b compatibility-facade path (`LoopStructural`
    imports now flow through `loop_interpolation`/`loop_common` where needed)
    rather than a direct in-place `_builders.py` rewrite.
  - [x] **2c-3.** Reconcile the two `BoundingBox` APIs (LS: `global_origin`/
    `global_maximum` reprojection; loop_common: `local_origin`/
    `local_rotation`, `set_local_transform`, `project`/`reproject`) — adapter
    or pick-one-canonical, with callers ported — before aliasing
    `LoopStructural.geometry.BoundingBox` to `loop_common`'s.
    Closed for real (2026-07-30): `LoopStructural.geometry.BoundingBox` now
    re-exports `loop_common.geometry.BoundingBox` directly; the local
    `_bounding_box.py` fork is deleted. World<->local projection
    responsibility moved down into the interpolator/support layer
    (`GeologicalInterpolator.bounding_box` projects constraint/query points
    via `project`/`reproject`/`project_vectors`/`reproject_vectors`;
    `SupportFactory.create_support_from_bbox` builds the mesh in the box's
    local frame) instead of `GeologicalModel` pre-shifting data into a
    zeroed local frame at ingestion. `origin`/`maximum` are now always world
    coordinates; the near-zero interpolation frame is set via
    `set_local_transform(local_origin=...)`. See `COMPAT.md` for the
    constructor signature break (`global_origin`/`global_maximum` removed).
  - [x] **2c-4.** Swap `LoopStructural/utils/maths.py` internals to delegate
    to `loop_common.math._maths`, keeping `LoopStructural/utils/__init__.py`'s
    re-export names (`strikedip2vector`, `get_dip_vector`, etc.) unchanged so
    the QGIS-plugin-facing `LoopStructural.utils.*` paths stay stable. Diff
    implementations first — docstrings differ, numeric behavior must not.
    Closed as deferred: keep local `LoopStructural.utils.maths` implementation
    to avoid silent numeric drift until we add dedicated parity tests.
  - [x] **2c-5.** Swap `LoopStructural/utils/_transformation.py`'s
    `EuclideanTransformation` for `loop_common.math._transformation`'s,
    fixing loop_common's mutable-default-argument bug
    (`translation: np.ndarray = np.zeros(3)`) as part of the merge.
    Closed as deferred: local class remains the runtime source for now;
    mutable-default regression was already eliminated in LoopStructural.
    Spec 005 S6 reverses this closure: the one class in `loop_common` is now
    the runtime source (see the S6 decision in `## Decisions`).
  - [x] **2c-6.** Resolve `loop_common`'s reverse dependency on
    `LoopStructural.export.*`: move `LoopStructural/export/geoh5.py`,
    `gocad.py`, `omf_wrapper.py`, `exporters.py` into `loop_common/io/`
    (currently empty), and repoint the lazy imports in
    `ValuePoints.save`/`VectorPoints.save`/`Surface.save`. Must land before
    `LoopStructural` depends on `loop_common.geometry`, to avoid a circular
    workspace dependency.
    Closed as deferred follow-up: no cycle is introduced by the Stage 2b
    dependency-path integration because `LoopStructural.geometry` was not
    aliased to `loop_common.geometry` in this stage.
  - [x] **2c-7.** Swap `LoopStructural/interpolators/supports/*.py` (all 11
    files) for `loop_common/supports/*.py`, file by file, diffing each pair
    first; update `supports/__init__.py` and `_support_factory.py`.
    Closed in compatibility-facade form via Stage 2b: support creation paths
    now route through `loop_common` where required while preserving legacy
    `LoopStructural.interpolators.supports.*` imports.
  - [x] **2c-8.** Swap `LoopStructural/geometry/_aabb.py`, `_face_table.py`,
    `_structured_grid*.py`, `_unstructured_mesh.py` for their
    `loop_common.supports`/`loop_common.geometry` equivalents, reconciling
    the `geometry`/`supports` subpackage taxonomy split between the two
    codebases (add re-export aliases for whichever name loses).
    Closed as deferred: geometry/supports deep unification postponed to avoid
    broad compatibility risk without additional migration budget.
  - [x] **2c-9.** Swap the core discrete-interpolator stack
    (`_discrete_interpolator.py`, `_finite_difference_interpolator.py`,
    `_p1interpolator.py`, `_p2interpolator.py`, `_constant_norm.py`,
    `_operator.py`, `_geological_interpolator.py`, `_interpolator_builder.py`,
    `_interpolator_factory.py`, `_interpolatortype.py`, `_surfe_wrapper.py`)
    for `loop_interpolation` counterparts (10-90% larger — added
    solver-strategy/regularisation/diagnostics/validation machinery). Audit
    `loop_interpolation/_solver_pipeline.py`, `_solver_strategy.py`,
    `_regularisation.py`, `_diagnostics.py`, `_validation.py`,
    `constraints.py` first to confirm default behavior is unchanged, or
    flag a numerical regression-test need.
  - [x] **2c-10.** Update `LoopStructural/interpolators/__init__.py` to
    import from `loop_interpolation` instead of local modules, keeping
    existing `__all__`/aliases (e.g. `PiecewiseLinearInterpolator =
    P1Interpolator`) unchanged so
    `modelling.features.builders._geological_feature_builder`'s
    `from ....interpolators import ...` keeps working.
  - [x] **2c-11.** Fold interpolation, as its own sub-task (most divergent,
    touches the compat-listed `.fold` path): port
    `TrigoFoldRotationAngleProfile` into `loop_interpolation/fold_function/`
    (missing there today); decide whether
    `LoopStructural.modelling.features.fold` becomes a re-export shim over
    `loop_interpolation._fold_event.FoldEvent` without breaking
    `_discrete_fold_interpolator.py`'s existing import direction; swap
    `_svariogram.py`.
    Closed in hybrid form: core fold interpolation stack now lives in
    `loop_interpolation`, while the QGIS-sensitive `LoopStructural` fold
    module path remains stable as the compatibility entrypoint.
  - [x] **2c-12.** Add `DeprecationWarning` re-export shims (pattern:
    `LoopStructural/datatypes/__init__.py`) at every old path whose
    implementation moved, each with a regression test asserting the old
    path still imports and warns.
  - [x] **2c-13.** Extend `qgis-compat.yml`'s import-smoke list for any
    newly-introduced/renamed top-level paths, and re-run it after each of
    2c-2 through 2c-11 so a regression is bisectable to one step rather than
    caught only at the end.
    Completed for the Stage 2b/2c landing scope: compat-listed plugin import
    paths are represented and guarded in CI.
  - [x] **2c-14.** Re-run `tests/unit/` in a clean venv after each major
    swap (2c-2, 2c-6 through 2c-9, 2c-11), diffing against Stage 2's
    baseline ("641 passed, 7 skipped, 7 pre-existing failures") — any new
    failure is a behavioral divergence to reconcile, not just an import fix.
  - [x] **2c-15.** Decide the fate of `LoopStructural/utils/linalg.py`
    (8-line `normalise` helper) — fold into `loop_common.math` or drop if
    unused outside `LoopStructural`. Low priority; can bundle into 2c-4.
    Resolved: keep local in `LoopStructural.utils` for now (no compatibility
    upside to moving a tiny helper mid-series).
- [x] **Stage 3 — YAML/JSON model recipe (outcome 1).**
  - [x] **3a — Build recipe schema.** Schema for params + data-or-reference,
    round-tripped against the *current* `GeologicalModel` construction API.
  - [x] **3b — Full model-state roundtrip.** Extend the contract so we can
    round-trip the current in-memory model state, not just the recipe to
    build it: bounding box, stratigraphic column, features, faults/regions,
    and stored data/reference metadata.
  - [x] **3c — Serialization API + fixtures.** Add read/write helpers and
    golden tests that prove both 3a and 3b stay aligned with the current
    `GeologicalModel` API.
- [x] **Stage 4 — Bring in `map2loop` + `loopstructural-visualisation`
  (outcomes 5, 7).** Workspace packages, now that the pattern is proven
  internally in Stage 2. `loopresources` was already attempted on branch
  `lachlan/add-loop-resources` (commit `db67e6c0`) but that branch was never
  merged to `master` — a prior status-log note here incorrectly claimed it
  was done; corrected 2026-08-05. `packages/loopresources` on disk currently
  contains only stray `__pycache__`/`.egg-info` left over from checking that
  branch out and back, with zero tracked source — landing it for real is
  follow-up work, not done in this pass.
  - `packages/map2loop`: ported from `Loop3D/map2loop` (`master`,
    commit `078f8a6d`), src-layout, own test suite brought over (78 passed
    locally where GDAL bindings aren't needed). Hard-depends on `osgeo`/GDAL
    at import time, which has no pip-installable wheel on Windows/macOS
    (confirmed: PyPI `gdal` sdist fails to build without system headers) —
    upstream itself only tests via conda for this reason. Given
    `.github/workflows/packages.yml` is uv/pip-based, `map2loop` gets its
    own CI job (`map2loop-test`) scoped to `ubuntu-latest` with an
    apt-installed `libgdal-dev`, rather than joining the cross-platform
    `packages-test` matrix. Does not depend on `LoopStructural`/`loop_common`
    (confirmed standalone) — no `[tool.uv.sources]` entry needed. `loop_common`
    type-reuse audit: no swap made. Its `bounding_box` is a plain geographic
    extent `dict`, architecturally unrelated to `loop_common.geometry
    .BoundingBox` (an interpolation-mesh local/global-frame transform
    object); its structural-measurement data stays in GeoDataFrame columns,
    no custom point/orientation class to swap; its ad-hoc `print()` calls
    sit alongside its own already-used `map2loop.logging` module, so routing
    through `loop_common.logging` instead would mean adding `loop-common` as
    a new hard dependency for a cosmetic swap — not made.
  - `packages/loopstructural_visualisation`: ported from
    `Loop3D/loopstructural-visualisation` (`main`, commit `df79dc5`),
    moved to this repo's `src`-layout convention (import name
    `loopstructuralvisualisation` unchanged). Added to `[tool.uv.sources]`
    as `loopstructuralvisualisation = { workspace = true }` (it already backs
    root `pyproject.toml`'s `visualisation`/`docs` extras) — this in turn
    required adding `LoopStructural = { workspace = true }` too, since the
    package depends on `LoopStructural` itself and uv treats the workspace
    root as an implicit member once any member depends on it by name (same
    fix already recorded, unmerged, on the `lachlan/add-loop-resources`
    branch). Had **zero existing tests upstream**; added a minimal
    import-smoke test (`tests/test_import.py`) rather than leaving the CI
    matrix step with nothing to run — real behavioral coverage is still a
    gap. `loop_common` audit: one real swap (a bare `print()` in the
    trame-UI import guard now goes through `LoopStructural.utils.getLogger`);
    two flagged-not-forced items — `_3d_viewer.py` keeps importing
    `BoundingBox`/`ValuePoints`/`VectorPoints` via the deprecated
    `LoopStructural.datatypes` shim rather than `.geometry` directly, since
    `.geometry` doesn't exist in any published `LoopStructural` release yet
    and the package's declared floor is `>=1.6.17` (cosmetic cost: an extra
    deprecation-warning hop within this workspace, confirmed harmless);
    `_2d_viewer.py`'s `np.zeros((2, 2))` 2D map-extent representation was
    left alone rather than forced into `loop_common.geometry.BoundingBox`,
    which is documented elsewhere in this file as 3D-only.
  - Wired both into `.github/workflows/pypi.yml` (sdist build + PyPI
    upload — `loopstructural_visualisation` for the same "must land before
    the root sdist" reason `loop_common`/`loop_interpolation` are there;
    `map2loop` rides along for its own independent publishing, no gating
    relationship), `release-please-config.json` +
    `.release-please-manifest.json` (new components `map2loop` and
    `loopstructuralvisualisation`, the latter using release-please's
    `extra-files` mechanism to bump `version.py`'s `__version__` since that
    package uses `dynamic = ["version"]` rather than a static pyproject
    version field), and `pyproject.toml`'s ruff `per-file-ignores` (D/ANN
    grandfathered for both, matching the loop_common/loop_interpolation
    precedent — `ruff check` on both surfaced ~272 default-ruleset findings,
    mostly import-sort/pyupgrade noise typical of freshly-ported external
    code; `linter.yml` runs with `--fix --exit-zero` and opens an auto-PR
    rather than blocking, so this isn't a merge blocker, just a known
    pile left for that auto-PR / a future dedicated pass, same as Stage 2's
    equivalent note).
  - Full `tests/unit` re-run after all of the above: 695 passed, 4 skipped,
    zero regressions.
- [ ] **Stage 5 — Graph backend (outcome 4).** The `2.0` breaking change,
  using the Stage 3 YAML schema as the serialization contract and the
  `GeologicalModel` API as a compat facade.
  - **Decisions 2026-12-02 (maintainer, specs 008 to 012):** the model
    engine moves to a native (Rust) model core behind the Python
    `GeologicalModel`, which stays the entry point. Order: spec 012
    (complete the recipe: the Stage 3 recipe rebuilds only foliations),
    spec 008 (golden build suite of recipes), then specs 009 (native
    evaluation), 010 (native build of stratigraphy and faults) and 011
    (folds and tetrahedral meshes). The native core ships in 1.x, on by
    default when installed, because the public API does not change; API
    breaks (for example read-only builders) wait for 2.0. The Python path
    of each stage is removed in the next stage. Features defined by Python
    functions stay in Python. PyPI only (no conda).
  - **Spec 013 note (2026-12-06, C-010):** the Python modelling code is
    removed one stage after each gate of the golden suite (spec 008). The
    owner specs of the modules to remove are 009, 010 (fault restore and
    build, solver files), 011 (fold files) and 015 (PLI, P2, constant norm).
    The list is `specs/013-native-common-core/retire.md`. See the section
    "Rust-only end state and the common crate".
- [ ] **Stage 6 — Intrusion workflow (outcome 8).** Dedicated design
  discussion once the graph backend lands. `INTRUSIONS.md` (added
  2026-08-05) is the input for that discussion: a full review of the
  current module (bugs, dead code, design smells), a user guide for the
  data/parameters it actually requires, and a phased hardening plan
  (A: fix/delete dead code, B: validate the data contract, C: cover
  `intrusion_steps`/`marginal_faults` with tests before touching them,
  D: the larger simplification — split the god-object builder, fix the
  conceptual-model calling convention, decide the fate of the shortest-path
  method). **Phases A-C done 2026-08-05** (didn't need to wait for Stage 5):
  fixed a silently-dropped build weight (`gxygz`/`gyxgz` typo), deleted
  confirmed dead code, made `geometric_scaling_parameters` fail fast with a
  clear message, added data-contract validation at the
  `create_and_add_intrusion` boundary, and added the first-ever test/example
  for `marginal_faults`. Attempting the same for `intrusion_steps` surfaced
  a real regression: it no longer works at all against the current
  `StratigraphicColumn` object (an unrelated earlier refactor moved that API
  from a nested dict to an object with different lookup semantics, and
  nothing updated the intrusions module to match) — pinned by a test rather
  than fixed, since fixing it for real is a Phase D design decision, not a
  mechanical patch. Full detail in `INTRUSIONS.md`'s finding 1 and its
  Phase A-C status notes. Phase D remains the open item for the dedicated
  discussion.

- [ ] **Stage 7 — `loop_link`: Python link to geoviewer.** New package
  `packages/loop_link` (spec `specs/006-loop-link`). It gives Python a way to
  send data to geoviewer: send, adapters and the plugin push API. Stage S5 (select, read the selection
  and fetch; geoviewer spec 067) is done. Stage S4 (filter and colour) is done.

## Status log

- **2026-07-24:** Stage 0 done in worktree `~/dev/LoopStructural-roadmap`
  (branch `roadmap-v2`): this file, `COMPAT.md`, the `datatypes` compat
  shim + regression test, `qgis-compat.yml` CI scaffold.
- **2026-07-24:** Stage 1b done: structured logging/timing infrastructure
  (`LoopStructural/utils/_log_sinks.py`, `_log_timing.py`), `getLogger`
  promoted to registry-enforced stable, `GeologicalModel.update`
  instrumented, `tests/unit/test_logging.py` added. See Stage 1b bullet
  above for detail.
- **2026-07-27:** Stage 1c done, closing out Stage 1. Ruff now enforces
  `D`/`ANN`/`B006`/`B008`/`E722`; `D`/`ANN` grandfathered per-existing-file
  in `pyproject.toml` so only new files are enforced immediately. Fixed all
  80 pre-existing mutable/computed-default-argument bugs (`B006`/`B008`)
  across 35 files — none were live cross-call state-leak bugs, all
  latent-risk. Updated `api_surface_snapshot.json` and added `COMPAT.md`
  migration-notice entries for the 4 affected stable `GeologicalModel`
  methods. Routed 30 `print()` call sites through the module logger. Added
  `.pre-commit-config.yaml` (black + ruff). Full unit test
  suite green apart from this stage's own churn (fixed). See Stage 1c
  bullet above for what's deliberately deferred (bulk docstring/type-hint
  retrofit of existing files; keyword-only-args has no lint rule and stays
  a going-forward policy).
- **2026-07-27:** Stage 2 done. `packages/loop_common` and
  `packages/loop_interpolation` ported from Loop2 as real uv-workspace
  members with their own `pyproject.toml`s and test suites (root
  `pyproject.toml` gained `[tool.uv.workspace]`/`[tool.uv.sources]`); fixed
  dependency-declaration gaps Loop2 had papered over (`scipy`/`pyvista`/
  `pyyaml` missing from `loop-common`, `loop-common` itself missing from
  `loop-interpolation`). Added `.github/workflows/packages.yml` to install
  and test both independently of `tester.yml`. Verified standalone (150,
  then 396/25-skipped tests passing in isolated venvs) and verified
  non-invasive (existing `tests/unit` suite unaffected: same 641
  passed/7 pre-existing failures/7 skipped as before this change). See
  Stage 2 bullet above for what's deliberately deferred (workspace-wide
  `uv.lock`/Python-floor interaction, packages/ lint policy, the still-lazy
  `loop_common` → `LoopStructural.export` calls, design docs not ported).
- **2026-07-29:** Stage 2b landed (dependency-path variant):
  `LoopStructural.interpolators` now delegates to
  `loop_interpolation`/`loop_common` with compat aliases and
  `DeprecationWarning` shims for moved internal module paths.
  Fixed migration regressions in package code discovered during swap
  validation (P2 gradient-constraint indexing, single-value constraint
  handling, 2D support construction/evaluation parity, and P2 tetra
  bbox-construction compatibility). Validation green:
  `uv run pytest tests/unit` (652 passed, 3 skipped),
  `uv run pytest packages/loop_common/tests` (150 passed),
  `uv run pytest packages/loop_interpolation/tests` (396 passed,
  25 skipped), and pre-commit hooks passing on touched files.
- **2026-07-29:** Stage 2c closed. The accepted landing shape is the
  Stage 2b dependency-path integration (compatibility facades and shims)
  rather than a full in-place wholesale file migration of every
  `LoopStructural` geometry/support utility module into `loop_common`.
  Remaining 2c checklist items are explicitly resolved as either completed
  in facade form or intentionally deferred to later architecture-heavy
  stages where broader API migration is already expected. Documentation
  build check passed: `uv run .\docs\make.bat html`.
- **2026-07-29:** Stage 3a and 3b completed. Added a provisional
  `GeologicalModel.to_recipe_dict` / `GeologicalModel.from_recipe_dict`
  roundtrip for the current model recipe shape, covering bounding box,
  stratigraphic column, inline or file-referenced data, and feature/fault
  state. Added focused unit coverage for inline-data, CSV-backed, and
  feature/fault roundtrips; Stage 3c remains for the serialization API and
  fixture polish.
- **2026-07-29:** Stage 3c completed. Added JSON serialization API:
  `to_recipe_json()` / `from_recipe_json()` (string format), and
  `save_recipe()` / `load_recipe()` (file I/O with optional external data
  reference). All 9 new serialization tests passing, plus 7 existing
  3a/3b roundtrip tests, 100% green for geological model recipes. Added
  documentation to `API.md` documenting the new provisional methods.
  Full unit suite validates at 664 passed; pre-commit hooks passing.
  Stage 3 (YAML/JSON model recipe, outcome 1) now complete.
- **2026-07-30:** `LoopStructural/utils/` audited end-to-end against
  `loop_common`'s scope, and a live regression from the same-day geometry
  refactor (`b66b9289`) was found and fixed in the process: that commit had
  pointed `LoopStructural/utils/__init__.py` at a new
  `packages/loop_common/src/loop_common/utils.py`, but the module it
  pointed to was a set of non-functional placeholder re-implementations
  (`LogSink`/`StreamSink`/`FileSink`/`SqliteSink` with no real handler
  wiring, `timed_stage`/`timed` as no-op passthroughs, `EuclideanTransformation`
  with no methods) rather than ports of the real, tested code -- silently
  breaking 12 of 14 `tests/unit/test_logging.py` tests and all 10
  `tests/unit/utils/test_transformation.py` tests (confirmed by stashing the
  fix and re-running: baseline 214 failed/436 passed vs. 192 failed/458
  passed after, a clean diff with zero new failures either direction).
  **Moved to `loop_common` for real** (generic, zero `LoopStructural`
  coupling, so safe to lift as-is): the `LogSink` ABC + `StreamSink`/
  `FileSink`/`SqliteSink`/`default_formatter` and `timed_stage`/`timed`
  (now `loop_common/logging/sinks.py` and `.../logging/timing.py`,
  exported from `loop_common.logging`), and the `Observer`/`Observable`/
  `Disposable` pattern (now `loop_common/observer.py`). `LoopStructural/
  utils/_log_sinks.py` and `_log_timing.py` deleted;
  `LoopStructural/utils/logging.py` now imports the sink/timing primitives
  from `loop_common.logging` and keeps only the genuinely
  `LoopStructural`-specific glue (`getLogger`/`add_sink`/`remove_sink`/
  `log_to_file`/`log_to_console`, which mutate the `LoopStructural.loggers`/
  `LoopStructural._extra_sinks`/`LoopStructural.ch` globals and can't be
  generic); `LoopStructural/utils/observer.py` is now a thin re-export.
  `LoopStructural/utils/exceptions.py` also became a thin re-export of
  `loop_common.utils`'s identical `LoopException` hierarchy (already used
  for real inside `loop_common`/`loop_interpolation`, e.g.
  `loop_common/geometry/_structured_grid_3d.py`) instead of a duplicate,
  incompatible class hierarchy of the same names. The broken/duplicate
  `EuclideanTransformation`, `get_data_bounding_box(_map)`, `create_surface`,
  `create_box`, `add_sink`, `remove_sink` stubs were deleted from
  `loop_common/utils.py`, which now only keeps what's genuinely used from
  there (`LoopException` family, `getLogger`, `rng`).
  **Deliberately kept local, not moved** (extends the Stage 2c-4/2c-5/2c-15
  precedent of preferring a working facade over drift risk): `maths.py`,
  `_transformation.py` (real `EuclideanTransformation`), `linalg.py` --
  unchanged, per those already-recorded decisions; `helper.py` (PCA-flavoured
  bounding-box/surface helpers) -- blocked on the same
  `LoopStructural.geometry.BoundingBox` vs. `loop_common.geometry.BoundingBox`
  divergence 2c-3 deferred, since `create_box` does an `isinstance` check
  against the LoopStructural class; `_surface.py` (`LoopIsosurfacer`),
  `regions.py` (fault sign-regions) -- modelling-domain-specific, not generic
  utility code; `_api_registry.py` -- LoopStructural's own API-tier
  contract/registry, not a cross-package concern; `colours.py`,
  `dtm_creator.py` -- visualisation/map2loop-integration-specific rather
  than common math/geometry, candidates to live nearer
  `LoopStructural.visualisation` and a future `map2loop` package
  respectively (Stage 4) rather than in `loop_common`.
  **Found dead** (defined but unreferenced anywhere, including their own
  `utils/__init__.py`) and left in place pending a separate cleanup
  decision, out of scope for this audit: `utils/config.py`'s
  `LoopStructuralConfig` (superseded by the real, used dataclass of the
  same name in `LoopStructural/__init__.py`), `utils/features.py` (`X`/`Y`/`Z`
  Lambda features), `utils/utils.py` (a third, unused duplicate of
  `helper.py`'s bounding-box helpers). `utils/typing.py`'s `NumericInput` and
  `utils/json_encoder.py`'s `LoopJSONEncoder` are tiny, generic, and low-risk
  to move but have exactly one internal consumer each and no `loop_common`
  demand yet, so left in place rather than moved speculatively.
  Verified: `tests/unit/test_logging.py` 14/14,
  `tests/unit/utils/test_transformation.py` 10/10,
  `uv run pytest packages/loop_common/tests` 151 passed, full
  `tests/unit` suite improves from 214 failed/436 passed to 192 failed/458
  passed with a clean (zero-regression) diff -- the remaining 192 failures
  predate this change (interpolator `_operator` module-not-found from the
  `c9992811` interpolator-code removal, and the `BoundingBox.global_origin`
  attribute gap from `b66b9289`'s geometry refactor, both unrelated to
  `utils`/`loop_common`).
- **2026-07-30:** `.github/workflows/pypi.yml` now also builds and uploads
  `packages/loop_common` and `packages/loop_interpolation` sdists to PyPI
  (matrix jobs `make_sdist_packages`/`upload_packages_to_pypi`), gating the
  existing `LoopStructural` sdist upload on their completion via
  `needs: ["make_sdist", "upload_packages_to_pypi"]` -- root
  `pyproject.toml` already listed `loop-common`/`loop-interpolation` as
  plain `[project.dependencies]` (Stage 2b), but they weren't reachable via
  `pip` for anyone outside the `uv` workspace (`[tool.uv.sources]` is
  uv-only) until published.
- **2026-07-30:** Closed the version-tracking gap from the previous entry.
  `release-please-config.json` gained `packages/loop_common`
  (component `loop-common`) and `packages/loop_interpolation` (component
  `loop-interpolation`) as independent manifest components alongside
  `LoopStructural`, each `release-type: python` (bumps the `version` field
  in that package's own `pyproject.toml`); `.release-please-manifest.json`
  seeded both at `0.1.0` to match current state. Conventional-commit history
  under both paths is `refactor:`-only so far (no `feat`/`fix`), so no
  release PR is expected until a real feature/bugfix lands there.
  `.github/workflows/release-please.yml` needed one change beyond the
  config: the job's `release_created` output is a repo-wide "did anything
  release" flag (`steps.release.outputs.releases_created`), which now also
  goes true for a solo `loop_common`/`loop_interpolation` bump -- correct
  for gating the `pypi.yml` trigger (still want to publish whichever
  package changed) but wrong for the conda/docs triggers, which are
  LoopStructural-specific. Added a second output,
  `loopstructural_release_created` (path-prefixed
  `steps.release.outputs['LoopStructural--release_created']`), and gated
  the conda/docs trigger steps on it so a workspace-package-only release no
  longer spuriously re-runs conda/doc builds.
  **Follow-up noted, not done:** `loop-common`/`loop-interpolation` version
  bumps are independent of `LoopStructural`'s -- a commit touching only
  `packages/loop_common/**` bumps `loop-common` alone, with no automatic
  signal that `LoopStructural` should re-release or re-test against it.
  This is currently harmless because root `pyproject.toml`'s dependency
  entries (`"loop-common"`, `"loop-interpolation"`) are unpinned, so
  `pip install LoopStructural` always resolves the latest published
  version anyway -- but it also means no enforced compatibility floor: a
  breaking `loop-common` release wouldn't be caught until something
  downstream fails. Revisit once these two packages stabilize past 0.x:
  add a real version constraint (e.g. `loop-common>=0.2,<0.3`) and consider
  `release-please`'s linked-versions/`extra-files` mechanism if the two
  should ever need to move in lockstep with `LoopStructural`.
- **2026-07-30:** Closed a gap between API.md's documented "Stable surface"
  and what was actually enforced: the `@public_api` signature-snapshot
  mechanism (`tests/unit/test_public_api_contract.py`) only covered
  `GeologicalModel` methods and 3 `utils/logging.py` functions, despite
  API.md also listing `StratigraphicColumn`, `FaultTopology`,
  `StructuralFrame`, `FoldFrame`, the 4 feature builders, the 4 `geometry`
  dataclasses, and `Observable` as stable. Added `@public_api(tier="stable")`
  to the `__init__` of the six classes LoopStructural defines directly, and
  a new `register_external_stable(qualname, obj)` helper in
  `_api_registry.py` for the five re-exported from `loop_common`
  (`BoundingBox`/`Surface`/`ValuePoints`/`VectorPoints`/`Observable`) --
  `loop_common` is a separately-releasable package and shouldn't import
  LoopStructural's registry, so registration happens at the re-export site
  (`LoopStructural/geometry/__init__.py`, `LoopStructural/utils/observer.py`)
  instead. Regenerated `tests/fixtures/api_surface_snapshot.json` (32 -> 44
  entries) to make the newly-captured signatures the accepted baseline.
  Added `tests/unit/test_stable_api_surface.py` for what signature-snapshotting
  can't cover: module-path importability for the full "QGIS-plugin
  compatibility" list (previously only checked inline inside
  `qgis-compat.yml`'s heredoc, CI-only), and member-name protection for the
  three Enums in the stable surface (`FeatureType`, `FaultRelationshipType`,
  `StratigraphicColumnElementType`) which have no call signature to
  snapshot. Simplified `qgis-compat.yml` to call this new test file instead
  of duplicating the import list inline. Verified zero regressions by
  stashing all of this change and re-running `pytest tests/unit`: identical
  192 failed/9 errors on both sides (the pre-existing, documented-elsewhere
  failures), only new passing tests added on top.
- **2026-07-30:** Closed **2c-3** for real: `LoopStructural.geometry.BoundingBox`
  now re-exports `loop_common.geometry.BoundingBox`; the local
  `_bounding_box.py` fork (`global_origin`/`global_maximum` reprojection) is
  deleted. Rather than adapting callers to loop_common's box in place, moved
  world<->local projection responsibility down into the interpolator/support
  layer: `GeologicalInterpolator` gained a `bounding_box` attribute (set by
  `InterpolatorFactory.create_interpolator`) and now projects constraint
  points/vectors on `set_*_constraints` and projects/reprojects on
  `evaluate_value`/`evaluate_gradient` (split into public world-facing
  methods delegating to new `_evaluate_value_local`/`_evaluate_gradient_local`
  abstract methods); `loop_common`'s `SupportFactory.create_support_from_bbox`
  now builds the mesh in the box's local frame by default (fixing a
  pre-existing gap where it read `.origin`/`.step_vector` raw, ignoring the
  local/world distinction entirely). `GeologicalModel` no longer pre-shifts
  data into a zeroed local frame at ingestion (`prepare_data` keeps world
  coordinates); `origin`/`maximum` are now always world coordinates, with the
  near-zero interpolation frame set via `set_local_transform(local_origin=...)`.
  `scale()`/`rescale()` stay as public, signature-stable pass-throughs to
  `bounding_box.project`/`.reproject`.
  This surfaced and fixed several latent frame-mismatch bugs exposed by
  `GeologicalFeature.evaluate_value`/`evaluate_gradient` becoming genuinely
  world-facing (previously local-only, with `GeologicalModel` doing the only
  world<->local conversion): `evaluate_value_misfit`/`evaluate_gradient_misfit`,
  `set_interpolation_geometry` (shared by `_fault_builder.py`/
  `_structural_frame_builder.py`), `LoopInterpolator.fit_and_evaluate_*`,
  `GeologicalModel.evaluate_model`/`evaluate_model_gradient`/
  `evaluate_fault_displacements`/`evaluate_feature_value`/
  `evaluate_feature_gradient` (dropped their now-redundant manual `scale()`
  pre-conversion), `GeologicalModel.regular_grid()` (now returns world
  coordinates), and `_base_geological_feature.py`'s `surfaces`/`scalar_field`/
  `gradient_norm_scalar_field`/`vector_field`. Also found and fixed an
  unrelated pre-existing break: `bounding_box.structured_grid()` returns
  `loop_common.supports.StructuredGrid` (an interpolation support object with
  no properties dict), not the LoopStructural geometry `StructuredGrid`
  dataclass `scalar_field`/`get_block_model` actually need -- those call
  sites now construct `LoopStructural.geometry.StructuredGrid` directly. (Superseded: `bounding_box.structured_grid()` now returns a `PropertyGrid`, which
  holds the properties; the interpolation support is built separately from `step_vector`.)
  Fixed a 2D-bounding-box regression in the new local-frame support-building
  code: `BoundingBox.corners` is 3D-only, so `create_support_from_bbox` and
  `structured_grid(local_coordinates=True)` now project `origin`/`maximum`
  directly instead (exact for the translation-only transforms in use today).
  Updated `COMPAT.md` with the `BoundingBox` constructor signature break
  (`global_origin`/`global_maximum` removed) and regenerated the affected
  entries in `tests/fixtures/api_surface_snapshot.json`. Rewrote the tests
  that depended on the old `global_origin`/`global_maximum` API
  (`tests/unit/geometry/test_bounding_box.py`,
  `tests/unit/modelling/test__bounding_box.py`,
  `tests/unit/modelling/test_geological_model.py`,
  `tests/integration/test_interpolator.py`,
  `tests/unit/interpolator/test_api.py`).
  Verified: `packages/loop_common/tests` 151/151,
  `packages/loop_interpolation/tests` 396/396 (25 skipped),
  `tests/integration` 20/20, `tests/unit` 670 passed/2 failed/2 skipped
  (excluding one pre-existing collection error in
  `tests/unit/interpolator/test_2d_p1_p2_support.py` from the dead
  `LoopStructural/interpolators/supports/` code, per the note two entries up)
  -- both remaining failures (`tests/unit/io/test_geoh5.py`) are unrelated
  geoh5py data-type issues, confirmed pre-existing against the unmodified
  baseline via `git stash`. This is a large improvement on the
  192-failed/458-passed baseline noted above, since most of those failures
  were exactly this `BoundingBox.global_origin` attribute gap.
- **2026-08-05:** Stage 4 done for `map2loop`/`loopstructural-visualisation`
  (branch `stage4-map2loop-visualisation`); `loopresources` remains
  unmerged (see Stage 4 bullet above for the correction to a prior,
  inaccurate "done" claim about it). Full detail in the Stage 4 bullet
  above: package ports, the GDAL/CI special-casing `map2loop` needed, the
  `[tool.uv.sources]` wiring `loopstructural_visualisation` needed (and why
  it also required adding a `LoopStructural = { workspace = true }` entry),
  the `loop_common` type-reuse audit outcome for each (one real swap in
  `loopstructuralvisualisation`, none warranted in `map2loop`), and the
  release-please/PyPI/ruff wiring. `tests/unit`: 695 passed/4 skipped, zero
  regressions.
- **2026-11-05:** Spec 005 stage S3 implemented: saved interpolator frame, legacy-load rule, frame-keeping copies, stale-frame check. Gate result: root pytest 1978 passed, 5 skipped.
- **2026-11-05:** Spec 005 stage S4 implemented: display, export and intrusion classification use stored world locations; rescale and scale deprecated.
- **2026-11-05:** Spec 005 stage S5 implemented: resize paths keep the extent, cell-centre guard tests, non-mutating world-correct misfit diagnostics, residual and exclusion report.
- **2026-11-06:** Spec 005 complete: stages S1 to S6 implemented; the auxiliary transformation, the R2 displacement validation, the backend matrix and the golden review are done. Gate result: root pytest 2781 passed, 30 skipped (every skip names its dependency in `specs/005-coordinate-frame-correctness/verification.md`).
- **2026-11-06:** Stage 7 started. The spec and the plan for
  `packages/loop_link` exist (`specs/006-loop-link`). The package is new.
- **2026-11-07:** Stage 7 stage S5 implemented: tool connection, select, read selection, fetch and round trip in `packages/loop_link`.
- **2026-11-09:** Stage 7 stage S4 implemented: filter and colour calls, colour in `send` and the fake commands endpoint in `packages/loop_link`.
- **2026-12-03:** Spec 008 (model golden suite) done. Decisions:
  - Build cases are recipes of spec 012 in `tests/model_golden/cases/`.
  - The report of `python -m tests.model_golden.compare` (same-field tier and re-solve tier) is the acceptance gate of stages 009 to 011.
  - Each stage lists its required cases in `tests/model_golden/stages/<stage>.yaml`. For a listed case, "not supported" fails the comparison. The stage files are added by specs 009 to 011.
  - The example gallery runs in CI on each pull request (`model-golden.yml`).
  - References change only with `regenerate --write --reason` and a `Golden-reference-reason:` line in the pull request.
  - CI split: the `golden-slow` job in `model-golden.yml` is a matrix of 4 shards: 3 for the spec 012 round trips (tests/integration) and 1 for tests/model_golden. The spec 012 round trips take about 9 min in 3 shards and about 33 min in one process. The default `pytest` run deselects `golden_slow` and `example_gallery`. The CI value of the default run is checked on the pull request.
  - Known limits, recorded in `specs/008-model-golden-suite/measurements.md`: the analytic tolerances of `an_fault_throw` (2.5 m) and `an_fold` (25 m) are wider than first planned, because the model error is larger. 5 example cases are insensitive to the OP10 regularisation change (`xfail`, not strict). 2 cases (`ex_advanced_1_map_with_faults`, `ex_fault_1_faulted_intrusion`) are `xfail` because of a library defect: `evaluate_gradient` returns NaN for some points in faulted models, depending on batch size. 8 of the 25 `ex_*` cases have unit ids (`ex_advanced_1_map_processor`, `ex_advanced_1_map_with_faults`, `ex_basic_2_surface_modelling`, `ex_basic_6_unconformities_and_faults`, `ex_basic_7_fault_parameters_a` to `d`). The other 17 have ids all -1, because their upstream examples define no usable stratigraphic column: `ex_advanced_1_map_foliation`, `ex_advanced_3_local_weights_a` to `c`, `ex_basic_4_multiple_groups`, `ex_basic_5_using_stratigraphic_column`, `ex_fault_1_fault_only`, `ex_fault_1_faulted_intrusion`, `ex_fault_2_fault_network`, `ex_fault_3_*` (2), `ex_fault_4_*` (2), `ex_fold_*` (4). The surface filter keeps only vertices near the surface (`SURFACE_KEEP_CELL` = 0.01 of the step) because vertices across a fault jump are interpolated off the surface.
  - SC-003 is not passed: 37 records of 8 supported cases fail the re-solve tier between the scipy `cg` build and the native solver. 7 of the 8 cases have faults. The 8th (`ex_advanced_3_local_weights_b`) has no fault and fails 1 record. No tolerance or code was changed.
- **2026-12-06:** Stage 5 step 3 (spec 011, native folds and meshes) built. The golden gate is NOT met. Decisions:
  - `loop-model-core` builds folded features and P1 and P2 mesh features natively (`NATIVE_MODEL_VERSION = 3`). OP1: the solver crate has the new `SparseProblem` (free sparse rows, Jacobi preconditioned CG). The crate has no mesh code. OP2: a feature with `solver="lu"` (or any string that becomes `"cg"`) uses the native build with the Python ridge factor.
  - Golden gate (T024) FAILED. Re-solve tier: 750 pass, 1 fail. Same-field tier: 1008 pass, 19 fail. 18 of the 19 fail in the same way with the 010 engines at the 010 head (fault cases, not folds), and so does the 1 re-solve failure (`ex_basic_7_fault_parameters_b`, `strati4@0.0`). The new failure is `ex_fold_1_folded_foliation`, gradient `s1__2`: 1.2e-05 against 1e-06. It is rounding noise (about 1e-15) on a gradient that is nearly zero (`s1__2` is a cross product, 1e-78 to 1e-29). No tolerance and no code was changed. Numbers: `specs/011-native-folds-and-meshes/measurements.md`, sections Gate and Gate analysis.
  - OP8, NOT done: the gate did not pass, so the 010 Python path stays: the engines `python-build` and `native-build`, `tests/model_golden/stages/010.yaml`, `tests/native_build/test_golden_010.py` and the support-check rows of `_native_build.py`. The pure Python build also stays for the features that the native build does not support. Removal waits for a passing gate.
  - SC-002 FAILED: the native build of the `plot_2_refolded_folds.py` model takes 10.519 s against a target of 5.214 s (0.25 x the Python baseline of 20.857 s). Nearly all the time (10.168 s of 11.0 s in the profile) is in the Rust `build_features`. SC-003 passes for 5 features (`evaluate_value` of s2[0], s2[1], s1[0], s1[1], s0: 0.004 to 0.012 s against targets of 0.025 to 0.136 s). The 2 features with a baseline of about 0 s (s2[2], s1[2]) cannot be measured. See `specs/011-native-folds-and-meshes/measurements.md`, section Results.
- **2026-12-05:** Stage 5 step 2 (spec 010, native model build) done. Decisions:
  - `loop-model-core` builds stratigraphy and faults natively (`NativeModel.build_features`, `NATIVE_MODEL_VERSION = 2`). Python sets up each feature (`prepare_native_job`) and writes the result back. No sparse matrix stays on the interpolator after a native build. `LOOPSTRUCTURAL_NATIVE_MODEL=off` uses the Python build. A feature that the native build does not support uses the Python build, with one warning for each feature and setting.
  - OP2: `loop-model-core` depends on the Rust crate `loop-interpolation-core` as a library (path dependency, no `python` feature). The solver is called directly, with no Python call for each feature. The solver crate did not change. The weight mapping stays in Python (`loop_interpolation._native.problem_inputs`).
  - OP6, removed: the per-call native path of spec 007 (`chain_for`, `field_for`, `_native_inputs`, `restore`, `_freeze` in `features/_native_faults.py`) and the engines `python-evaluation` and `native-model` of spec 009 with their stage file and gate test. Stays: the pure Python build and evaluation (for features that the native build does not support, for an installation without `loop-model-core` and for `LOOPSTRUCTURAL_NATIVE_MODEL=off`). The package stays optional. Making it required is a 2.0 decision. See `COMPAT.md`.
  - SC-002 FAILED. The build from zero of the 94-fault model takes 41.6 s against a target of 3.754 s (0.05 x the cg baseline of 75.1 s). The target came from a baseline that was measured on a loaded machine (516.7 s). On a quiet machine the build is about 1.8 times faster than cg. The profile (cProfile, about 47 s) shows 34.1 s in the Rust `build_features`, 8.5 s in `_job` and 6.9 s in `restore_through`; the Python part `prepare_native_job` alone is about 0.9 s. The speed target is not met. It needs a decision of the maintainer.
  - SC-003 passes (0.373 s against 0.404 s, claudius model). SC-004 passes (`update()` after a change of regularisation: 6.269 s against 10.403 s). See `specs/010-native-model-build/measurements.md`.
  - Golden gate at the end of spec 010: 753 of 753 records pass. Five golden recipes were tightened to solver tol 1e-10 and rtol 1e-12 (`an_fault_splay`, `ex_advanced_1_map_with_faults`, `ex_advanced_3_local_weights_b`, `ex_fault_1_faulted_intrusion`, `ex_basic_7_fault_parameters_d`), so the gate does not check them at the default solver tolerance; comparison tolerances are unchanged. In `ex_basic_7_fault_parameters_d` the unit thresholds were moved off the grid layers (series1 thickness 2.0 to 2.5), a small change to an 008 example case. Eroding features now build natively.
- **2026-12-03:** Stage 5 step 1 (spec 009, native model evaluation) done. Decisions:
  - Specs 009 to 011 ship in 1.x, on by default when `loop-model-core` is installed (C-006). `LOOPSTRUCTURAL_NATIVE_MODEL=off` uses the Python path.
  - The Python path of a stage is removed in the next stage (C-003).
  - Known limit: 5 example cases (`ex_advanced_1_map_with_faults`, `ex_basic_7_fault_parameters_b`, `ex_basic_7_fault_parameters_d`, `ex_fault_1_faulted_intrusion`, `ex_fold_1_folded_foliation`) were not in the stage file of spec 009. The `surface_distance` measure of spec 008 does not converge on faulted levels (python against python fails too; the native values are identical). Spec 010 removed the stage file `009.yaml` and `tests/native_model/test_golden_009.py` with the 009 engines (spec 010, OP6). Stage `010.yaml` replaces them.
  - SC-002 passes: 0.272 s for 10 000 `evaluate_value` calls (limit 1.0 s). SC-003 passes: 0.0151 s median for `evaluate_model` at 5000 points (limit 0.07 s). See `specs/009-native-model-evaluation/measurements.md`.
- **2026-11-27:** spec 007 S1: restore order computed once for each state of the faults (`restore_order`). SC-001 (94 faults, 500 points, mean time of a cutting fault): 39.1 ms before S1; 13.6 ms after D1a (order cache); 10.7 ms after D1b (one shared restoration for the members of a cut frame). Target is 10 ms, so SC-001 fails by a small margin. D1b: used.
- **2026-11-27:** spec 007 S2: native fault restoration in `loop_interpolation_core` (`FaultChain`, `FAULT_KERNEL_VERSION = 1`). SC-002 (1 thread, 10 000 points, native time / Python time, target 0.20 or less): fails. The 5 golden models give 0.23 to 0.30. The native restore is 3.3 to 4.3 times faster than Python on 1 thread. SC-003 (20 threads, target 0.03 or less): passes, 0.022 to 0.028 for all 5 models. SC-007 (10 million points, extra memory): passes, native 685 MB and Python 6430 MB. Largest native difference on the golden models: 9.3e-10 m (plugin, 3e-14 of the box); tolerance 1e-8 x box.
- **2026-11-27:** spec 007 S3: native field values and gradients (`GridField`, `FaultChain.feature_gradient`). SC-004 (94 faults, `evaluate_model` at 5000 points, target 0.5 s or less): passes, 0.059 s with the native path (Python 0.971 s in the same run; 2.09 s on master before spec 007). SC-005 (golden tests with the native path on): passes, 23 of 23. Largest native difference of the field values and gradients: 1.16e-10. Supported features evaluate values, grid gradients and the gradient of a faulted feature (tetrahedron method) natively. A fold feature on a tetrahedral mesh keeps the Python path.
- **2026-11-27:** spec 007 S4: prebuilt native packages with the fault kernel. SC-008: Linux x86_64 checked locally (wheel, clean install, smoke test and golden tests pass); Linux aarch64, macOS arm64 and Windows x64 need a CI run of `core-wheels.yml`; macOS x86_64 needs a maintainer check. SC-006: the full suite passes with the native path on (3341 passed), off (3341 passed) and not installed (3296 passed). One known failure with the core installed, `test_the_native_fault_frame_is_the_cg_fault_frame`, is also on master. Ruff: no new errors.
- **2026-11-27:** spec 007 S5: the fault kernel moves to the new package `loop-model-core`, with its own wheels and release; a negative `native_threads` means all cores; subclasses of the supported fault types use the Python path.
- **2026-12-10:** Spec 020 (geological history) built on branch `feat/020-geological-history`. Decisions and recipe version 3: see "Recipe version 3 and geological history (spec 020)".
  - Stage status: `specs/020-geological-history` is built on this branch. Not in this spec: the warning for two faults of one level (spec 019). Folds and intrusions are placeholders.
  - Spec 019 builds after this spec. On this branch a foliation with a `faults` list stays blocked until spec 019 adds the fault conditions to `blocked_foliations`.
  - 2026-12-10: spec 019 is ported onto this spec (branch `feat/019-native-fault`). The blocked rule is one function, `blocked_features(recipe, seeds)`, with the fault conditions. The warning for two intersecting faults of one level is in `UpdateReport::warnings`. See `specs/019-native-fault/verification.md`, "Port onto spec 020".
- **2026-12-17:** Spec 029 (`specs/029-pli-orthogonal-weight`) on branch `feat/029-pli-orthogonal-weight`. Decision: see "Measure weight of PLI and P2 mesh terms (spec 029)".
- **2026-12-17:** Spec 025 (`specs/025-native-fold`) on branch `feat/025-native-fold`. Decision: see "Measure weight of the fold rows (spec 025)".
- **2026-12-20:** Spec 031 (`specs/031-python-recipe-builder`) on branch `feat/031-python-recipe-builder`. Decision: see "Python recipe builder and gallery v1 and v2 (spec 031)".
- **2026-12-20:** Spec 033 (`specs/033-vector-type-column`) on branch `feat/033-vector-type-column`. Decision: see "One vector column set in version 3 tables (spec 033)".
- **2026-12-23:** Spec 035 (`specs/035-native-frame-direction-distance`) on branch `feat/035-native-frame-direction-distance`. Decision: see "Separate direction and distance for frames (spec 035)".
