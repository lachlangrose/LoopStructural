# Implementation plan: Native common core and the Rust-only end state

**Feature**: `013-native-common-core`
**Date**: 2026-12-06
**Spec**: [spec.md](spec.md)

<!-- A plan says HOW. Write in ASD-STE100 Simplified Technical English. -->

## Start condition

This spec is a refactor of built code (spec C-001). It starts after the
branches of specs 007 (pull request 431) and 009 to 012 are merged into
`master`, and after the golden suite of spec 008 passes on them. The planner
read the code of `master` (the solver crate) and the code of the branch
`feat/011-native-folds-and-meshes` (the model crate, read only). The
Handover sections of 009 to 012 name the types that this plan moves
(`GridField`, `TetraSupport`, `Bounds`, `Grid`, `Job`, `Orthogonal`,
`Equality`). Task T001 stops if one of them is missing or has another shape.

The planner read more than the 10 files that the planner skill allows (the
solver crate has 6 files that the plan changes, the model crate 4 more).
The modules `model/build.rs`, `model/constraints.rs`, `model/mesh_rows.rs`
and `model/restore_data.rs` were NOT read. Their move list is built by T002
(OP1), not by the planner.

## Open points

Each open point has a default. The tasks use the default. No open point
blocks a task. The maintainer can change a default before the task starts.
The task ids (T001 and later) in this plan are provisional. The spec-tasks
skill sets the real ids from the stages of D13 and the Files lists.

| Id | Question | Default (used by the tasks) | Tasks that use it |
|---|---|---|---|
| OP1 | The exact list of the functions of `model/build.rs`, `model/constraints.rs`, `model/mesh_rows.rs` and `model/restore_data.rs` that build matrix rows. The planner did not read these files. | T002 reads them and writes `specs/013-native-common-core/move-list.md`: each function, its target (a method crate, the common crate, or stays), and the reason. The rule is FR-016 and FR-017: code that builds matrix rows moves to a method; code that restores points through faults or chooses constraints stays. A function that fits no rule is a question to the maintainer, and T002 stops. | T002, T012, T013 |
| OP2 | FR-013 says "gradient (with and without the norm), normal, tangent". `Problem` has `add_gradient` (direction only), `add_normal` (with length), `add_tangent`. | `Observation::Gradient` = `Problem::add_gradient` (direction, no norm). `Observation::Normal` = `Problem::add_normal` (with the norm, the length of the vector). FR-013 "gradient with the norm" is `Normal`. No other variant. | T005 |
| OP3 | Names of the binding crates and of the Python modules. The Python import names must not change (`loop_interpolation_core`, `loop_model_core`). A Rust lib and a binding lib with the same name in one workspace collide. | Binding crates: `loop-interpolation-core-py` (folder `packages/loop_interpolation_core_py`), `loop-interpolation-core-wasm` (`packages/loop_interpolation_core_wasm`), `loop-model-core-py` (`packages/loop_model_core_py`), `loop-common-core-py` (`packages/loop_common_core_py`). The lib name of each is `<folder name>`. `pyproject.toml` has `[tool.maturin] module-name` with the old import name. | T017, T018, T019, T026 |
| OP4 | The release unit (C-009). release-please has one entry for each package. | One entry `packages/loop_common_core`, component `loopstructural-native`, `release-type: simple`, with `extra-files` `/Cargo.toml` (`jsonpath` `$.workspace.package.version`). The entries of `packages/loop_interpolation_core` and (after 007) `packages/loop_model_core` are removed. Their `CHANGELOG.md` files move to `packages/loop_common_core/CHANGELOG.md`. Each crate uses `version.workspace = true`. The Python wheels of the binding crates read the version from Cargo (`dynamic = ["version"]`). | T016, T020 |
| OP5 | FR-005 and FR-006 need a Rust reader of the recipe (spec 012). Specs 009 to 011 take a dict spec and `Job` dicts that Python makes. The data preparation (010 OP7) and the fold profile fit (011) exist only in Python. No spec plans a Rust data preparation. | This spec delivers (a) `Recipe` read in Rust (YAML and JSON, version 2), (b) the model from the solved-field file (`<stem>.fields.npz`, 012 D6), (c) evaluation, (d) `update` on `Job` values that a caller supplies (`JobSource`). A build with no solved-field file needs a Rust data preparation. That is a gap. It needs its own spec (proposed: 016 native data preparation). `Engine::update` returns `ModelError::NoJobSource` for a stale feature when the source is missing. The example (FR-006) reads a recipe with its solved-field file. | T021, T022, T024 |
| OP6 | YAML and npz crates for the model crate (non-WebAssembly). | `serde` 1, `serde_json` 1, `serde_yaml_ng` 0.10 (YAML 1.2 subset that 012 uses; T021 checks that every recipe example of spec 012 loads), `zip` 2 (no default features, feature `deflate`), `npyz` 0.8. All are optional behind the feature `recipe` (default on). The common crate and the solver crate do not use them. | T021, T022 |
| OP7 | Recipe version 1 (JSON) loads in Python (012). | Rust reads version 2 only. Version 1 gives `ModelError::RecipeVersion { found: 1, supported: 2 }` with the text "convert with GeologicalModel.load_recipe and save_recipe". No panic. | T021 |
| OP8 | Where the Python facade folds `loop_common` (FR-009, C-010). | New package path `LoopStructural.common` (free today). `packages/loop_common` stays as a shim wheel in 2.0. The packages that import `loop_common` use the new path in the same task that moves the module. | T027, T028 |
| OP9 | The Python views of the common objects (FR-009) need a compiled module. In 1.x `loop-model-core` is optional (009 C-006). | Views are made only on the 2.0 branch (stage S6), where the compiled module is required. Stages S1 to S5 do not change 1.x Python code, except that bindings keep their import names. | T026, T027 |
| OP10 | Baseline of SC-004. | T001 measures the claudius benchmark of spec 010 FR-010 on the merge base (before the split), median of 3, reference computer, and writes it in `measurements.md`. T023 compares with `1.05 ×` this value. | T001, T023 |
| OP11 | The check of SC-001 (no duplicate definitions). | Script `packages/loop_common_core/tools/check_layers.py` (D11). It runs in the job `native.yml` and in `pytest` (`tests/native/test_check_layers.py`). | T004, T014 |

## Answers

- A1 (2026-12-06, T038): the test `tests/test_loop_common_shim.py` skips old modules that have no new counterpart (the helper `_shim`). T038 may edit that test.
- A2 (2026-12-06, T038): `loop_common` does not depend on `LoopStructural` in its `pyproject.toml` (the user decision). T038 does not edit `packages/loop_common/pyproject.toml`.
- A3 (2026-12-06, T038): modules outside the Files of T038 that import `loop_common` stay unchanged. They work through the shim. A later task changes them.
- A5 (2026-12-06, T038): `tests/unit/utils/test_transformation.py::test_new_pickle_names_the_loop_common_path` now asserts the new path `LoopStructural.common.math._transformation` in the pickle. The test for the old path must still pass.
- A6 (2026-12-07, T039): T039 adds no dependency on `LoopStructural` to the `pyproject.toml` of `loop_interpolation` (cycle: `LoopStructural` depends on it) or of `loop_link` (it must not import `LoopStructural`). The Python import of `LoopStructural.common` resolves in the full install.
- A7 (2026-12-07, T039 review): the extras `loopstructural` and `tests` of `loop_link` install `LoopStructural` (it provides `LoopStructural.common`). A6 covers the base dependencies only.
- A8 (2026-12-07, T020): FDI accepts nine more Float settings in `fdi_method.rs`: `regularisation_dxx`, `regularisation_dyy`, `regularisation_dzz`, `regularisation_dxy`, `regularisation_dxz`, `regularisation_dyz`, `border_dx`, `border_dy`, `border_dz`. They are listed in its capabilities. The single `regularisation` setting stays and sets all six. This keeps the Python results.
- A9 (2026-12-07, T020): the model `Inputs` holds plain floats and a `Vec<(String, SettingValue)>` of method settings, passed to `set_setting`. It names no solver type.
- A10 (2026-12-07, T020): T020 also changes `Grid` to `StructuredGrid3D` plus `Option<RigidTransform>` (move list). T020 may edit the model-crate files and tests that use `Grid`, `Inputs` or `build_features`, and `fdi_method.rs` for A8.
- A11 (2026-12-07, T020): FDI also accepts the six solver `Settings` keys that the Python dict can hold: `budget_bytes`, `rho`, `inner_max_iter`, `inner_tol`, `admm_abs_tol`, `admm_rel_tol`. It applies them to the solver `Settings` as the old structured-grid build did (same values reach `Problem::solve`). They are listed in the capabilities. Reason: A8 (the Python results do not change).
- A12 (2026-12-07, T020, orchestrator decision, for the final report): the orthogonal rows still go through `orthogonal_rows_cached` and `add_observation` as unit local `Observation::Tangent` at the cell barycentres of the support, in the old order, because the FDI `GradientOrthogonal` of T019 evaluates at the grid nodes and would change the row positions and the results. The splay is a real `SupportConstraint::FixedValues`. A move of the orthogonal rows to `GradientOrthogonal` needs a spec decision (it changes results).
- A13 (2026-12-07, T029, user decision): spec 012 forbids Python-function features in a recipe, so a recipe has no `kind: python` entry (plan D5 was wrong on this point). The caller registers Python-defined features with a new method `Engine::add_external_feature(name, depends_on)`. An external feature is not in the recipe. It joins the stale set and `build_order` after the features it depends on, it is never built by a `JobSource`, and it is evaluated through the `FeatureCallback`. `update()` with a stale external feature and no callback gives `ModelError::NoCallback`. A name that is already used, or an unknown dependency, gives an error. D5 and the recipe schema do not change.
- A14 (2026-12-07, T030, orchestrator decision, for the final report): no task builds a `Model` from a solved-field file (T028 only reads it), but FR-005 and FR-006 need it. T030 is widened: new file `packages/loop_model_core/src/load.rs` (the digest and the `Model` from `SolvedFields`), `Cargo.toml` (one new dependency `sha2` 0.10, optional behind the feature `recipe`), `lib.rs`, and a new test `tests/recipe_digest.rs` with a fixture of Python digests for the 25 example recipes (made by a script under `tests/native/`). The digest must equal Python `save_recipe`'s `recipe_sha256` byte for byte (canonical JSON: sorted keys, compact separators, Python float repr, `NaN`).
- A4 (2026-12-06, T003): the lints at `packages/loop_interpolation_core/tests/sparse.rs:74` and `packages/loop_model_core/src/model/build.rs:658` are fixed in a small fix run of T003.

## Summary

Make a Cargo workspace at the root of the repository. Add a common crate
`loop_common_core` that holds the shared objects: error and report types, the
bounding box, the rigid transform, the structured grid, the tetrahedral mesh
(as it is today; spec 014 changes it), the observations (point constraint
kinds), the support constraint kinds, the evaluator traits and the
`Interpolator` trait. The solver crate and the model crate depend on the
common crate. The model crate no longer depends on the solver crate. It
reaches a method through a `MethodFactory` that the caller gives. The code
that builds matrix rows moves from the model crate into the methods (the
finite-difference method now; the mesh methods in spec 015). The Python and
WebAssembly code of the solver crate moves to binding crates. The model crate
gets a public `Engine` (read a recipe, build or load, update, evaluate) and
an example program. The Python facade then replaces the Python modelling
code that the native stages made redundant, `loop_common` folds into the
facade with a shim, and `ROADMAP.md` records the end state.

## Technical context

- Solver crate `packages/loop_interpolation_core` (master): `grid.rs`
  (`StructuredGrid3D { origin, nsteps, step_vector }`, `trilinear_coeffs`,
  `trilinear_gradient`), `error.rs` (`CoreError`, `BoundKind`,
  `ViolatedConstraint`), `report.rs` (`SolveReport { converged, iterations,
  residual, max_violation, peak_bytes, warnings }`, `Progress`, `Stage`,
  `Step`, `MemoryEstimate`), `settings.rs` (`Settings`, `Precision`),
  `field.rs` (`Field`, `FieldData`), `problem.rs` (`Problem` with
  `new(origin, counts, step)`, `add_value`, `add_gradient`, `add_normal`,
  `add_tangent`, `add_interface`, `add_directional_regularisation`,
  `add_value_bound`, `add_pair_bound`, `set_start`, `set_ridge_factor`,
  `set_regularisation`, `set_border_regularisation`, `start`, `solve(self,
  Settings)`), `python.rs` (405 lines, feature `python`), `wasm.rs` (603
  lines, feature `wasm`). `interpolator.rs` has a private `struct
  PointConstraint` (not exported).
- Model crate `packages/loop_model_core` (branch 011): `mesh::{Order,
  Search, Faces, TetraSupport, Location}` (`TetraSupport { order, nodes,
  elements, search, faces, local_origin, local_rotation, digest }`),
  `mesh::field::{FieldEval, TetraField, SupportField}`,
  `fault::GridField { origin, nsteps, step_vector, local_origin,
  local_rotation, values }` (world to local rule: `R (p - local_origin)`),
  `model::{Model, Feature, Group, Unit, Bounds}`, `model::build::Grid`,
  `model::build::Job` (spec 010 Handover). Its `Cargo.toml` depends on
  `loop-interpolation-core` (path).
- Python `loop_common` (`packages/loop_common/src/loop_common`):
  `geometry/_bounding_box.py` (`BoundingBox`), `geometry/_rigid.py`
  (`validate_rigid_rotation`, `RigidRotationError`),
  `supports/_3d_base_structured.py`, `_3d_structured_grid.py`, the tetra
  supports, `observations/pointset.py`, `observations/orientation.py`.
- CI: `.github/workflows/native.yml` (variable `MANIFEST:
  packages/loop_interpolation_core/Cargo.toml`; jobs `fmt`, `clippy` for
  default, `parallel`, `python`, `wasm` features, `cargo test --release`,
  `maturin develop`, job `wasm` with `scripts/build_wasm.sh` and the browser
  tests). `.release-please-config.json` has one entry for each package.
  `Cargo.lock` is in the solver folder. `[profile.wasm-size]` is in the
  solver `Cargo.toml`.

## Constitution check

| Rule of the constitution | Result | Evidence |
|---|---|---|
| Test: `pytest` | Pass | Each stage ends with `pytest`. The Rust tests run in `native.yml`. |
| Format: `black .` | Pass | Python files follow Black. `cargo fmt --check` runs for Rust (existing job). |
| Lint: `ruff check LoopStructural packages` | Pass | Each task that changes Python ends with this command. |
| Merge gate: `pytest` and `ruff check` before merge | Pass | T029 runs both. |
| Code conventions: numpy docstrings and type hints; py39 | Pass | Python shim and view code has numpy docstrings and type hints; no syntax newer than py39. Rust items have `///` docs (the crates use `-D warnings` in clippy). |
| `ROADMAP.md` is the source of truth; update it | Pass | T030 records the end state and the list of removed calls (FR-024, FR-010). |
| Independent, reversible stages | Pass | Stages S1 to S6 each merge alone and each has a gate (spec 008 golden suite). S1 to S5 do not change 1.x Python behaviour (OP9). |
| `GeologicalModel` API is a hard boundary; a break needs a `ROADMAP.md` entry and a major-version note | Pass | The 2.0 break list is in T030 (SC-007). Removals use a shim with a warning first. |
| QGIS plugin in a separate repository | Pass | The QGIS compatibility job is a gate of each stage (SC-005). The plan does not change that repository. |
| Features are under `specs/NNN-name/` | Pass | This file. |
| Releases use release-please per package path | Pass, with a change | One release unit for all Rust crates (C-009; OP4, T016). Python packages keep their entries. |
| Amendments: the constitution is changed by pull request | Not needed | The plan does not change the constitution. |

## Design decisions

### D1 Workspace layout (FR-001, FR-004, FR-011)

Root `Cargo.toml` (new):

```toml
[workspace]
resolver = "3"
members = [
  "packages/loop_common_core",
  "packages/loop_interpolation_core",
  "packages/loop_model_core",
  "packages/loop_common_core_py",
  "packages/loop_interpolation_core_py",
  "packages/loop_interpolation_core_wasm",
  "packages/loop_model_core_py",
]

[workspace.package]
version = "0.1.0"          # one version for all crates (C-009)
edition = "2024"

[workspace.dependencies]
loop-common-core = { path = "packages/loop_common_core" }
loop-interpolation-core = { path = "packages/loop_interpolation_core" }
loop-model-core = { path = "packages/loop_model_core" }
rayon = "1.10"
pyo3 = { version = "0.29", features = ["extension-module", "abi3-py39"] }
numpy = "0.29"
wasm-bindgen = "0.2"

[profile.wasm-size]        # moved here from the solver Cargo.toml
inherits = "release"
opt-level = "z"
lto = true
codegen-units = 1
panic = "abort"
```

Engine crates: `loop_common_core`, `loop_interpolation_core`,
`loop_model_core`. They have NO `pyo3`, `numpy` and `wasm-bindgen`
dependency, and no `python` or `wasm` feature. Binding crates: the four
`*_py` and `*_wasm` crates (OP3). One root `Cargo.lock`. The per-crate
`Cargo.lock` files are deleted. The version of 007 for `loop-model-core`
(`0.0.0`) is replaced by `version.workspace = true`.

Dependency edges (normal dependencies only):

```
loop_common_core            -> (rayon, optional, feature "parallel")
loop_interpolation_core     -> loop_common_core
loop_model_core             -> loop_common_core
                               (serde, serde_json, serde_yaml_ng, zip, npyz: feature "recipe")
*_py, *_wasm                -> the engine crates they translate
dev-dependencies of loop_model_core -> loop_interpolation_core   (example, SC-006 test, tests)
```

The model crate has no normal dependency on the solver crate (FR-014).

### D2 Common crate `loop_common_core` (FR-002, FR-013, FR-018, FR-021)

Folder `packages/loop_common_core`. Features: `default = []`,
`parallel = ["dep:rayon"]`. Modules and public items (each has `///` docs):

```rust
// error.rs  (moved from the solver crate, same code, plus two variants)
pub enum BoundKind { Value, Pair }
pub struct ViolatedConstraint { pub index: usize, pub kind: BoundKind, pub violation: f64 }
pub enum CoreError {
    /* all variants of the solver CoreError, unchanged, plus: */
    UnsupportedConstraint { kind: String, method: String },   // FR-015
    UnsupportedSetting   { setting: String, method: String }, // FR-015
}
// Display text: "method {method} does not support the constraint kind {kind}"
// and "method {method} does not support the setting {setting}".
// The old variant Unsupported { setting } stays for the solver code that uses it.

// report.rs  (SolveReport moved from the solver crate)
pub struct DroppedCount { pub constraint: String, pub count: usize }   // FR-023
pub struct SolveReport {
    pub converged: bool, pub iterations: usize, pub residual: f64,
    pub max_violation: f64, pub peak_bytes: u64, pub warnings: Vec<String>,
    pub dropped: Vec<DroppedCount>,     // new; empty when nothing is dropped
}
// Progress, Stage, Step, MemoryEstimate stay in the solver crate (session code).

// bbox.rs  (replaces model::Bounds)
pub struct BoundingBox { pub origin: [f64; 3], pub maximum: [f64; 3] }
impl BoundingBox {
    pub fn new(origin: [f64; 3], maximum: [f64; 3]) -> Result<Self, CoreError>; // maximum > origin on all axes, finite
    pub fn contains(&self, p: [f64; 3]) -> bool;
    pub fn extent(&self) -> [f64; 3];
}

// transform.rs  (spec 005 contract: convert once, at the boundary)
pub struct RigidTransform { origin: [f64; 3], rotation: [[f64; 3]; 3] }
impl RigidTransform {
    pub const IDENTITY: RigidTransform;
    pub fn new(origin: [f64; 3], rotation: [[f64; 3]; 3]) -> Result<Self, CoreError>;
        // rotation must be orthonormal with determinant +1, atol 1e-10
        // (the rule of Python validate_rigid_rotation)
    pub fn from_optional(origin: Option<[f64; 3]>, rotation: Option<[[f64; 3]; 3]>) -> Result<Option<Self>, CoreError>;
    pub fn to_local(&self, p: [f64; 3]) -> [f64; 3];        // R (p - origin)
    pub fn to_world(&self, q: [f64; 3]) -> [f64; 3];        // Rᵀ q + origin
    pub fn vector_to_local(&self, v: [f64; 3]) -> [f64; 3]; // R v
    pub fn vector_to_world(&self, v: [f64; 3]) -> [f64; 3]; // Rᵀ v
}

// grid.rs  (moved from the solver crate: StructuredGrid3D, all methods unchanged,
//          including trilinear_coeffs and trilinear_gradient)
pub struct StructuredGrid3D { pub origin: [f64; 3], pub nsteps: [usize; 3], pub step_vector: [f64; 3] }

// mesh/  (moved from the model crate: mod.rs, tetra.rs, p2.rs; paths change only)
pub enum Order { P1, P2 }
pub enum Search { Cells { .. }, Buckets { .. } }
pub struct Faces { .. }
pub struct TetraSupport { pub order: Order, pub nodes: Vec<[f64; 3]>, pub elements: Vec<u32>,
    pub search: Search, pub faces: Option<Faces>, pub frame: Option<RigidTransform>, pub digest: u64 }
pub struct Location { pub element: usize, pub bary: [f64; 4] }
// `local_origin` and `local_rotation` become `frame: Option<RigidTransform>` (D4).
// Spec 014 then rewrites this module; this spec moves it and changes nothing else.

// observation.rs  (FR-002, FR-013: typed data on points; flat arrays, 3n values for points)
pub enum Observation {
    Value      { points: Vec<f64>, values: Vec<f64>, weights: Vec<f64> },
    Gradient   { points: Vec<f64>, vectors: Vec<f64>, weights: Vec<f64> },   // direction only (OP2)
    Normal     { points: Vec<f64>, vectors: Vec<f64>, weights: Vec<f64> },   // with the norm (OP2)
    Tangent    { points: Vec<f64>, vectors: Vec<f64>, weights: Vec<f64> },
    Interface  { points: Vec<f64>, ids: Vec<f64>, weight: f64 },
    ValueBound { points: Vec<f64>, lower: Vec<f64>, upper: Vec<f64>, weights: Vec<f64> },
    PairBound  { points_a: Vec<f64>, points_b: Vec<f64>, lower: Vec<f64>, upper: Vec<f64>, weights: Vec<f64> },
}
impl Observation { pub fn kind(&self) -> ObservationKind; pub fn len(&self) -> usize; }
pub enum ObservationKind { Value, Gradient, Normal, Tangent, Interface, ValueBound, PairBound }
// Field names and lengths equal the arguments of Problem::add_* (the solver checks them).

// evaluate.rs  (FR-018: batch evaluators in WORLD coordinates; flat arrays)
pub trait ScalarEvaluator: Send + Sync {
    /// `points` has 3n values. Return n values. NaN: no value at that point.
    fn values(&self, points: &[f64]) -> Vec<f64>;
}
pub trait VectorEvaluator: Send + Sync {
    /// `points` has 3n values. Return 3n values. NaN: no vector at that point.
    fn vectors(&self, points: &[f64]) -> Vec<f64>;
}
pub trait RegionEvaluator: Send + Sync {
    /// `points` has 3n values. Return n flags.
    fn contains(&self, points: &[f64]) -> Vec<bool>;
}

// support_constraint.rs  (FR-021)
pub enum SupportConstraint {
    /// (a) field = reference * scale, at the locations of the method that are in the region.
    FixedValues { reference: Arc<dyn ScalarEvaluator>, scale: f64, region: Arc<dyn RegionEvaluator>, weight: f64 },
    /// (b) gradient orthogonal to the vector (fold axis, fold direction).
    GradientOrthogonal { vectors: Arc<dyn VectorEvaluator>, weight: f64 },
    /// (b) gradient equals the vector in direction and norm (dip isogon, X direction of the finite strain).
    GradientNorm { vectors: Arc<dyn VectorEvaluator>, weight: f64 },
    /// (c) the regulariser is projected onto these directions.
    DirectionalRegularisation { directions: Arc<dyn VectorEvaluator>, weight: f64 },
}
pub enum SupportConstraintKind { FixedValues, GradientOrthogonal, GradientNorm, DirectionalRegularisation }

// interpolator.rs  (FR-014, FR-015, FR-016)
pub enum SettingValue { Float(f64), Int(i64), Bool(bool), Text(String) }
pub mod setting {   // names of the settings that every method may support
    pub const TOL: &str = "tol";
    pub const MAX_ITER: &str = "max_iter";
    pub const PRECISION: &str = "precision";            // Text: "f64" or "f32"
    pub const RIDGE_FACTOR: &str = "ridge_factor";
    pub const REGULARISATION: &str = "regularisation";  // Float: the weight of the main regulariser
    pub const CONSTANT_NORM: &str = "constant_norm";    // Bool (C-006)
    pub const CONSTANT_NORM_ITERATIONS: &str = "constant_norm_iterations"; // Int
}
pub struct Capabilities {
    pub method: &'static str,
    pub observations: Vec<ObservationKind>,
    pub support_constraints: Vec<SupportConstraintKind>,
    pub settings: Vec<&'static str>,
}
pub trait Interpolator: Send {
    fn capabilities(&self) -> &Capabilities;
    /// Error `UnsupportedConstraint` for a kind that is not in `capabilities()`. No row is dropped.
    fn add_observation(&mut self, o: Observation) -> Result<(), CoreError>;
    fn add_support_constraint(&mut self, c: SupportConstraint) -> Result<(), CoreError>;
    /// Error `UnsupportedSetting` for a name that is not in `capabilities().settings`.
    fn set_setting(&mut self, name: &str, value: SettingValue) -> Result<(), CoreError>;
    /// Start value, one value for each degree of freedom (warm start).
    fn set_start(&mut self, x0: &[f64]) -> Result<(), CoreError>;
    /// Solve. The method keeps its solution. A second call re-solves from the last solution.
    fn solve(&mut self) -> Result<SolveReport, CoreError>;
    /// The solution, one value for each degree of freedom. Empty before `solve`.
    fn values(&self) -> &[f64];
    /// Value and gradient at world points (3n values in, n and 3n values out). NaN outside.
    fn evaluate(&self, points: &[f64]) -> Result<Vec<f64>, CoreError>;
    fn evaluate_gradient(&self, points: &[f64]) -> Result<Vec<f64>, CoreError>;
}

// factory.rs  (the model crate does not know a method)
pub enum SupportSpec {
    Grid { grid: StructuredGrid3D, frame: Option<RigidTransform> },
    Tetra(Arc<TetraSupport>),
}
pub trait MethodFactory: Send + Sync {
    /// `method`: the name of the method ("fdi", "pli", "p2"). Error `UnsupportedSetting`
    /// (setting "method") when the factory has no such method or the support does not fit.
    fn create(&self, method: &str, support: &SupportSpec) -> Result<Box<dyn Interpolator>, CoreError>;
}
```

The common crate has no host dependency. It builds for
`wasm32-unknown-unknown` (SC-008 helper check in T005).

### D3 Constraint rules that the methods share (FR-015, FR-022, FR-023)

1. `add_observation` and `add_support_constraint` check the kind against
   `capabilities()` first. A kind that is not listed gives
   `CoreError::UnsupportedConstraint { kind, method }`. `kind` is the
   variant name in snake case (`"gradient_norm"`). Nothing is added.
2. A support constraint is evaluated at the locations that the method
   chooses (FDI: the nodes; a mesh method: its nodes, element centres or
   quadrature points). The method turns each local location to world with
   `RigidTransform::to_world` (or `vector_to_world` for a direction it passes
   on) before it calls the evaluator, and turns a returned vector to local
   with `vector_to_local`. A method never converts a value twice.
3. A location whose reference value, vector or region result is not finite
   is dropped. The method adds the count to `SolveReport.dropped` with the
   name of the constraint kind (`"fixed_values"`, `"gradient_orthogonal"`,
   `"gradient_norm"`, `"directional_regularisation"`). A location outside the
   region is not dropped and not counted: it has no row.
4. No second copy of these rules: they are in
   `loop_common_core::support_rules` (functions
   `pub fn finite_locations(values: &[f64]) -> (Vec<usize>, usize)` and
   `pub fn drop_report(name: &str, dropped: usize) -> Option<DroppedCount>`).

### D4 Rigid transform replaces local origin and rotation (FR-003)

`GridField` (model crate) becomes `{ grid: StructuredGrid3D, frame:
Option<RigidTransform>, values: Vec<f64> }`. Its `value` and `gradient` call
`frame.to_local` and the trilinear code of the common grid. The solver crate
keeps world coordinates for its grid (as today). `TetraSupport.frame`
replaces `local_origin` and `local_rotation`; `TetraField::locate` uses it.
T006 adds a test that compares `GridField::value` on the old code path (a
copy of the old function in the test) with the new one for 10 000 random
points of a rotated grid, with equal results to 1e-12 and equal NaN
positions. If the edge tolerance (`EPS = 1e-9` in `cell_and_local_coords`)
differs between the two old copies, T006 keeps the common one and records the
difference in `move-list.md`.

### D5 Model crate API (FR-005, FR-007, FR-019, FR-020)

New modules in `packages/loop_model_core/src/`: `api.rs`, `recipe.rs`
(feature `recipe`), `fields_file.rs` (feature `recipe`), `error.rs`.

```rust
// error.rs
pub enum ModelError {
    Recipe { path: String, reason: String },         // invalid file, names the key
    RecipeVersion { found: u32, supported: u32 },    // OP7
    NoCallback { feature: String },                  // FR-007, C-008
    Callback { feature: String, reason: String },    // the callback failed
    NoJobSource { feature: String },                 // OP5
    UnknownFeature { name: String },
    Core(CoreError),
    Build(NativeBuildError),                         // spec 010
}
impl std::fmt::Display for ModelError; impl std::error::Error for ModelError;
impl From<CoreError> for ModelError; impl From<NativeBuildError> for ModelError;

// api.rs
pub trait FeatureCallback: Send + Sync {
    /// Evaluate a feature that Python defines. `points`: 3n values, world. Return n values.
    fn evaluate(&self, feature: &str, points: &[f64]) -> Result<Vec<f64>, String>;
}
pub trait JobSource: Send + Sync {
    /// The build job of one stale feature (spec 010 `Job`).
    fn job(&self, feature: &str, model: &Model) -> Result<Job, ModelError>;
}
pub struct LoadOptions { pub solved_fields: bool, pub threads: usize }  // Default: true, 1
pub struct UpdateReport { pub built: Vec<String>, pub reports: Vec<SolveReport> }

pub struct Engine { /* Recipe, Model, revisions, Arc<dyn MethodFactory>, callback, job source; no static, no thread_local (FR-020) */ }
impl Engine {
    pub fn from_recipe_file(path: &std::path::Path, factory: Arc<dyn MethodFactory>, opts: LoadOptions) -> Result<Engine, ModelError>;
    pub fn from_recipe_str(text: &str, json: bool, base: Option<&std::path::Path>, factory: Arc<dyn MethodFactory>, opts: LoadOptions) -> Result<Engine, ModelError>;
    pub fn set_callback(&mut self, cb: Arc<dyn FeatureCallback>);
    pub fn set_job_source(&mut self, js: Arc<dyn JobSource>);
    pub fn model(&self) -> &Model;                          // immutable snapshot
    pub fn stale(&self) -> Vec<String>;                     // feature names, build order
    pub fn mark_changed(&mut self, feature: &str) -> Result<(), ModelError>; // bumps the revision; descendants become stale (012 relations)
    /// Build only the stale features. On error the last good snapshot stays (C-008).
    pub fn update(&mut self) -> Result<UpdateReport, ModelError>;
    pub fn evaluate_feature(&self, name: &str, points: &[f64]) -> Result<Vec<f64>, ModelError>; // NaN outside
    pub fn evaluate_ids(&self, points: &[f64]) -> Result<Vec<i64>, ModelError>;                 // unit ids
}
```

Rules:
- A feature in the recipe that has `kind: python` (the Python-defined kind of
  spec 012) is evaluated through `FeatureCallback`. No callback gives
  `ModelError::NoCallback { feature }` at `update` and at the evaluation.
  A failing callback gives `ModelError::Callback`. In both cases the model
  keeps its last snapshot (the `Engine` swaps the snapshot only after all
  steps succeed).
- No `static`, no `lazy_static`, no `thread_local` in the crate (T025 greps for
  them). Each `Engine` owns its data. Two engines in one process share
  nothing (FR-020).
- `update` uses the revision rule of spec 009 (`mark_stale`): a feature is
  stale when its own revision or the revision of a source changed. It calls
  `Model::build_features` (spec 010) only with the jobs of the stale features.
  T024 tests that an unchanged feature has the same `Arc` pointer after
  `update` (`Arc::ptr_eq`).
- The solver is never named in the crate. `Job` building uses
  `MethodFactory::create` and the `Interpolator` trait (D6).

### D6 Move of the row-building code (FR-014, FR-016, FR-017)

T002 writes `move-list.md` (OP1). The rule for each function:

| Kind of code | Target |
|---|---|
| Builds rows of a matrix, or calls `Problem`/`SparseProblem` directly (the orthogonal rows, the equality rows of a splay, the weights of rows, `mesh_rows`) | A method crate. The finite-difference version goes to `loop_interpolation_core::fdi_method` (D7). The mesh versions (011 `mesh_rows`, fold rows) stay in the model crate with a listed exception until spec 015 moves them (exception list in `check_layers.py`, D11; spec 015 empties it). |
| Restores points and vectors through faults (`restore_data.rs`), chooses which observations a feature has, builds the evaluators (a built feature as `ScalarEvaluator`, a fold frame as `VectorEvaluator`, a region rule as `RegionEvaluator`) | Stays in the model crate. |
| Settings that are about the numerics (regularisation weights, tolerance, constant norm iterations) | Method settings (`set_setting`), not model code. |

`model::build` calls only `Interpolator`: `add_observation` for the data,
`add_support_constraint` for splays and folds, `set_setting`, `set_start`
(warm start; the digest check of the support stays in the model), `solve`,
`values`.

### D7 FDI method (FR-014, FR-016; SC-006)

New module `packages/loop_interpolation_core/src/fdi_method.rs`:

```rust
pub struct FdiMethod { /* StructuredGrid3D, Option<RigidTransform>, Problem, Settings, Option<Field>, caps */ }
impl FdiMethod { pub fn new(grid: StructuredGrid3D, frame: Option<RigidTransform>) -> Result<Self, CoreError>; }
impl Interpolator for FdiMethod { /* D2 */ }

pub struct Factory;                               // implements MethodFactory
impl MethodFactory for Factory { /* "fdi" with SupportSpec::Grid; any other: Err */ }
```

Capabilities of `"fdi"`: all 7 `ObservationKind`s (each maps to the
`Problem::add_*` method of the same name); support constraints: the kinds
that the code moved by T012 implements today (the splay equality and the
orthogonal rows of 010 = `FixedValues`, `GradientOrthogonal`), plus
`DirectionalRegularisation` (through `Problem::add_directional_regularisation`,
which needs one direction at each node, so the method evaluates the
`VectorEvaluator` at its nodes). `GradientNorm` is NOT in the list: an FDI
`GradientNorm` call gives `UnsupportedConstraint` until a spec adds it
(spec 004 is the candidate). Settings: `tol`, `max_iter`, `precision`,
`ridge_factor`, `regularisation`. `constant_norm` is not supported by FDI
in this spec (the Python path keeps it, as in 011). The method wraps
`Problem` (which is consumed by `solve`): it holds `Option<Problem>` and
`Option<Field>`, and rebuilds the problem from stored observations for a
second `solve`. T010 tests a second `solve` with a warm start.

### D8 Binding crates (FR-004, FR-012)

| Crate | Content | Python or JS name |
|---|---|---|
| `loop_interpolation_core_py` | the code of `src/python.rs` of the solver crate | module `loop_interpolation_core` (OP3) |
| `loop_interpolation_core_wasm` | the code of `src/wasm.rs`, `web/`, `tests_web/`, `scripts/build_wasm.sh`, `scripts/check_wasm_size.py` | package as today |
| `loop_model_core_py` | the code of `python.rs` of the model crate | module `loop_model_core` |
| `loop_common_core_py` | classes `BoundingBox`, `RigidTransform`, `StructuredGrid3D` for the views of D10 | module `loop_common_core` |

The solver and model crates make `pub` the items that the bindings need
(compile errors show which; the items that are `pub(crate)` today, for
example `Problem::start`). The `python` and `wasm` features and their
optional dependencies are removed from the engine crates. The WebAssembly
test of FR-012 is the Playwright suite `tests_web` (`fixture.spec.js`,
`reference.spec.js`, `responsiveness.spec.js`). Command (from the repository
root):

```
bash packages/loop_interpolation_core_wasm/scripts/build_wasm.sh
cd packages/loop_interpolation_core_wasm/tests_web && npm ci && npx playwright test
```

`build_wasm.sh` runs `cargo build --profile wasm-size --target
wasm32-unknown-unknown -p loop-interpolation-core-wasm`. The target
directory comes from `cargo metadata` (root). The wasm-bindgen version is
read from the root `Cargo.lock`.

### D9 CI (FR-011, FR-012, SC-001, SC-002, SC-008)

`native.yml`: `MANIFEST` is replaced by the root manifest; commands use
`cargo ... --workspace` (fmt, clippy with `-D warnings` for the feature sets
`default` and `parallel` of the engine crates, `cargo test --release`,
`--features parallel`); `maturin develop --release -m
packages/loop_interpolation_core_py/Cargo.toml` (and the same for the model
binding); the `wasm` job as D8; the cache key uses the root `Cargo.lock`.
Path filters list `packages/loop_common_core/**`, `Cargo.toml`, `Cargo.lock`
and the new folders. One new step runs `python
packages/loop_common_core/tools/check_layers.py`.

### D10 Python views and shim (FR-009, FR-010, C-010; stage S6, OP8, OP9)

Which Python object becomes a view of which Rust object:

| Python object (today) | Rust object | In 2.0 |
|---|---|---|
| `loop_common.geometry.BoundingBox` | `BoundingBox` | thin view: keeps the numpy API; validation and the `origin`, `maximum` values come from `loop_common_core.BoundingBox` |
| `loop_common.geometry._rigid` (`validate_rigid_rotation`) and the `local_origin`, `local_rotation` fields of supports | `RigidTransform` | `validate_rigid_rotation` calls `RigidTransform.new`; supports hold one `RigidTransform` |
| `BaseStructuredSupport`, `StructuredGrid` (geometry, trilinear weights) | `StructuredGrid3D` | thin view of the geometry and the weights; the numpy index helpers stay |
| tetra supports (`_3d_unstructured_tetra.py`, `_3d_structured_tetra.py`, `_3d_p2_tetra.py`, `_p2_structured_tetra.py`) | `TetraSupport` | owned by spec 014 (it defines the new mesh). This spec does not change them |
| observations (`PointSet`, `orientation.py`, `lineset.py`) | `Observation` | no view: they stay numpy data. The facade converts them once into `Observation` at the boundary |
| Python `SolveReport` dicts and exceptions | `SolveReport`, `CoreError` | the bindings map them (existing behaviour) |

Shim: new package `LoopStructural/common/` holds the moved modules (same
sub-paths as `loop_common`). Each old module in `packages/loop_common/src/
loop_common/**` becomes a shim of 4 lines:

```python
from loop_common._shim import deprecated_module
deprecated_module(__name__, "LoopStructural.common.<same path>")
```

`loop_common/_shim.py::deprecated_module(old: str, new: str) -> None`
issues `DeprecationWarning(f"{old} moved to {new}; the old path is removed in 3.0")`
(`stacklevel=3`) and copies the public names of `new` into `sys.modules[old]`.
Test `tests/test_loop_common_shim.py` imports every old module path (the list
comes from `git ls-files packages/loop_common/src`) and checks the warning
text names the new path (FR-009).

### D11 Layer check script (SC-001, SC-002, FR-014, FR-016; OP11)

`packages/loop_common_core/tools/check_layers.py` (Python, standard library
only). It fails (exit 1, one line for each problem) when:

1. A name of `SHARED = ["StructuredGrid3D", "BoundingBox", "RigidTransform",
   "TetraSupport", "Observation", "CoreError", "SolveReport", "Interpolator",
   "ScalarEvaluator", "VectorEvaluator", "RegionEvaluator"]` is defined
   (`struct|enum|trait|type NAME`) in a file of `loop_interpolation_core/src`
   or `loop_model_core/src` (SC-001). A `pub use` is allowed.
2. `cargo tree -p <crate> -e normal --prefix none` of an engine crate lists
   `pyo3`, `numpy` or `wasm-bindgen` (SC-002).
3. `cargo tree -p loop-model-core -e normal` lists `loop-interpolation-core`
   (FR-014).
4. A file of `loop_model_core/src` that is not in `ROW_EXCEPTIONS` contains
   `SparseProblem`, `Problem::`, `add_rows(` or `loop_interpolation_core`
   (FR-016, acceptance 5). `ROW_EXCEPTIONS = ["model/mesh_rows.rs",
   "model/fold.rs"]` until spec 015.
5. A `static`, `lazy_static`, `thread_local` or `OnceLock` in
   `loop_model_core/src` (FR-020).

### D12 Retire list (FR-008, C-003)

T003 writes `retire.md` from this table. A module is removed only by the
task of its owner spec, one stage after the owner gate of spec 008 passes
(ROADMAP Stage 5). Line counts are from `git ls-files` on 2026-12-06.

| Python module (lines) | Replaced by | Owner spec | State at this plan |
|---|---|---|---|
| `LoopStructural/modelling/features/fault/_fault_function.py` (572), `_fault_function_feature.py` (137), the per-call native path `_native_faults.py` (007) | native fault restore and build | 009, 010 | Removed by 010 OP6 after its gate |
| `packages/loop_interpolation/.../_finite_difference_interpolator.py` (1386), `_discrete_interpolator.py` (1692), `_solver_strategy.py` (466), `_solver_pipeline.py` (208), `loopsolver/*` (608), `constraints.py` (473), `_operator.py` (44), `_regularisation.py` (110), `_native.py` (603) | `FdiMethod` and the native build | 010 (with this spec) | Removed after the 010 gate. T028 removes the ones that no kept module imports |
| `_p1interpolator.py` (296), `_p2interpolator.py` (313), `_quadrature.py` (75) | PLI and P2 methods | 015 | Not removed by 013 |
| `_fd_fold_interpolator.py` (250), `_discrete_fold_interpolator.py` (242), `_p2_fold_interpolator.py` (160), `_fold_norm_alignment.py` (122), `_fold_setup.py` (99) | fold constraints in the methods | 011, 015 | Not removed by 013 |
| `_constant_norm.py` (238), `loopsolver/admm_constant_norm.py` (118) | constant-norm setting of the methods | 015 (FR-012) | Not removed by 013 |
| `LoopStructural/modelling/core/geological_model.py` (1691), `_model_serializer.py` (260), `_model_exporter.py` (128), `stratigraphic_column.py` (831), recipe modules of 012 | (facade) | none | Kept: public API, recipe edits, export |
| `features/_lambda_geological_feature.py` (165), `_analytical_feature.py` (123), `_projected_vector_feature.py` (111) | (Python-defined features, FR-007) | none | Kept: they call back |
| `features/fold/_svariogram.py` (220), fold rotation angle modules | (profile fit stays in Python, 011) | none | Kept |
| `LoopStructural/modelling/intrusions/*`, `input/*`, builders (`features/builders/*`) | (not native) | Stage 6; read-only builders decision | Kept: out of scope |

### D13 Order of the stages

| Stage | Content | Gate |
|---|---|---|
| S1 | Workspace, common crate with `error`, `report`, `grid` moved; solver crate uses them; per-crate lock files removed | spec 008 golden suite, `cargo test --workspace`, wasm test, SC-004 |
| S2 | New common types: `bbox`, `transform`, `observation`, `evaluate`, `support_constraint`, `interpolator`, `factory`, `support_rules`; `DroppedCount` | `cargo test -p loop-common-core`; wasm32 build |
| S3 | `FdiMethod` and `Factory`; row code moves from the model crate to the solver crate; model crate drops the solver dependency; SC-006 test | golden suite; `check_layers.py` |
| S4 | `GridField`, `TetraSupport`, `Bounds` move to the common crate; model API (`Engine`, recipe, fields file, callback, update); example | golden suite; SC-003 |
| S5 | Binding crates; CI; release-please | all CI jobs; SC-002, SC-008 |
| S6 | Python views, `LoopStructural.common`, shim, retire, `ROADMAP.md` | golden suite; QGIS job; SC-007 |

Each stage merges alone and leaves the others working.

## Components and files

### C1 Workspace and CI (D1, D8, D9; stages S1, S5)

Files:
- create `Cargo.toml` (root), `Cargo.lock` (generated)
- delete `packages/loop_interpolation_core/Cargo.lock`, `packages/loop_model_core/Cargo.lock`
- change `packages/loop_interpolation_core/Cargo.toml`, `packages/loop_model_core/Cargo.toml`
- change `.github/workflows/native.yml`, `.github/workflows/core-wheels.yml`
- change `.release-please-config.json`, `.release-please-manifest.json`
- change `packages/loop_interpolation_core/scripts/build_wasm.sh` (moves with the wasm crate)

### C2 Common crate (D2, D3, D4; stages S1, S2, S4)

Files (all create unless noted):
- `packages/loop_common_core/Cargo.toml`, `README.md`, `CHANGELOG.md` (moved)
- `packages/loop_common_core/src/lib.rs`, `error.rs`, `report.rs`, `bbox.rs`,
  `transform.rs`, `grid.rs`, `observation.rs`, `evaluate.rs`,
  `support_constraint.rs`, `interpolator.rs`, `factory.rs`, `support_rules.rs`
- `packages/loop_common_core/src/mesh/mod.rs`, `tetra.rs`, `p2.rs` (moved from the model crate)
- `packages/loop_common_core/tests/transform.rs`, `bbox.rs`, `grid.rs`,
  `observation.rs`, `support_rules.rs`, `interpolator_contract.rs`
- `packages/loop_common_core/tools/check_layers.py`
- `tests/native/test_check_layers.py`

### C3 Solver crate (D7; stages S1, S3)

Files:
- change `packages/loop_interpolation_core/src/lib.rs` (re-export the moved names: `pub use loop_common_core::{grid::StructuredGrid3D, error::{CoreError, BoundKind, ViolatedConstraint}, report::SolveReport}`)
- delete `src/grid.rs`, `src/error.rs`; change `src/report.rs` (keep `Progress`, `Stage`, `Step`, `MemoryEstimate`)
- change `src/field.rs`, `src/problem.rs`, `src/interpolator.rs`, `src/session.rs`, `src/cg.rs`, `src/admm.rs`, `src/stencil.rs`, `src/class_stencil.rs`, `src/memory.rs` (import paths and `pub` items; no logic change in S1)
- create `src/fdi_method.rs`; moved row code from the model crate (list in `move-list.md`)
- create `tests/fdi_method.rs`, `tests/dropped_report.rs`
- delete `src/python.rs`, `src/wasm.rs`, `tests_web/`, `web/`, `scripts/build_wasm.sh`, `scripts/check_wasm_size.py`, `pyproject.toml` (moved, C6)

### C4 Model crate (D4, D5, D6; stages S3, S4)

Files:
- change `packages/loop_model_core/Cargo.toml` (D1 edges)
- change `src/lib.rs`, `src/model/mod.rs` (`Bounds` replaced by `BoundingBox`), `src/model/build.rs`, `src/model/constraints.rs`, `src/model/restore_data.rs`, `src/model/mesh_rows.rs`, `src/model/fold.rs`, `src/model/eval.rs`
- change `src/fault/grid_field.rs`, `src/fault/mod.rs`, `src/fault/region.rs`, `src/fault/restore.rs` (use `RigidTransform` and the common grid)
- delete `src/mesh/mod.rs`, `src/mesh/tetra.rs`, `src/mesh/p2.rs` (moved); change `src/mesh/field.rs` (keeps `FieldEval`, `TetraField`, `SupportField`; imports from the common crate)
- create `src/error.rs`, `src/api.rs`, `src/recipe.rs`, `src/fields_file.rs`
- create `tests/engine_update.rs`, `tests/engine_isolation.rs`, `tests/engine_callback.rs`, `tests/recipe_read.rs`, `tests/test_interpolator.rs` (SC-006)
- create `examples/evaluate_recipe.rs` (at most 100 lines; dev-dependency on the solver crate)
- delete `src/python.rs` (moved, C6)

### C5 Recipe reader (OP5, OP6, OP7; stage S4)

`src/recipe.rs`: one Rust struct or enum for each definition of
`LoopStructural/modelling/core/recipe_v2.schema.json` (spec 012). Rules for
the code (so that no design decision is left to the task):
- field names equal the JSON keys; `#[serde(deny_unknown_fields)]` on every
  struct (the schema has `additionalProperties: false`);
- a key that the schema does not require is `Option<T>`;
- a closed list of the schema is a Rust `enum` with `#[serde(rename_all =
  "snake_case")]` unless the schema value has other letters (then `rename`);
- a number keeps its integer or float type (`serde_json::Number` is not used;
  fields are `i64` or `f64` as the schema says);
- `pub fn parse(text: &str, json: bool) -> Result<Recipe, ModelError>` reads
  `schema` and `version` first. `schema` is not
  `LoopStructural.GeologicalModelRecipe` or `version` is not 2: error (OP7);
- `pub fn build_order(&self) -> Result<Vec<String>, ModelError>`: Kahn's
  algorithm with the tie rule of spec 012 (smallest file index first; each
  unconformity directly after its base feature; a cycle is an error). T021
  tests it against the Python `_recipe_loader.build_order` for every recipe
  example of spec 012 (the test reads a list that a Python script writes to
  `tests/native/data/build_orders.json`).

`src/fields_file.rs`: `pub fn load_solved_fields(path: &Path, recipe_digest:
&str) -> Result<SolvedFields, ModelError>` reads `<stem>.fields.npz` (012 D6,
`LoopStructural.SolvedFields` version 1). A digest that differs from the
recipe gives `ModelError::Recipe` with the text "solved fields do not match
the recipe". Only structured-grid supports are read (012 limit).

### C6 Binding crates (D8; stage S5)

Files:
- create `packages/loop_interpolation_core_py/{Cargo.toml,pyproject.toml,src/lib.rs,README.md}` (code moved from the solver `src/python.rs`; the Python tests that import `loop_interpolation_core` stay where they are)
- create `packages/loop_interpolation_core_wasm/{Cargo.toml,src/lib.rs,scripts/build_wasm.sh,scripts/check_wasm_size.py,web/*,tests_web/*}` (moved)
- create `packages/loop_model_core_py/{Cargo.toml,pyproject.toml,src/lib.rs}` (moved from `python.rs` of the model crate)
- create `packages/loop_common_core_py/{Cargo.toml,pyproject.toml,src/lib.rs}`

### C7 Python facade, shim, ROADMAP (D10, D12; stage S6)

Files:
- create `LoopStructural/common/__init__.py` and the moved modules with the
  same sub-paths as `packages/loop_common/src/loop_common/` (`geometry/`,
  `supports/`, `observations/`, `math/`, `logging/`, `io/`, `interfaces/`,
  `base.py`, `observer.py`, `utils.py`)
- change every module of `packages/loop_common/src/loop_common/**` to the
  4-line shim of D10; create `packages/loop_common/src/loop_common/_shim.py`
- change `LoopStructural/common/geometry/_bounding_box.py`, `_rigid.py`,
  `LoopStructural/common/supports/_3d_base_structured.py`,
  `_3d_structured_grid.py` (views, OP9)
- change the modules of `packages/loop_interpolation`, `packages/loop_link`,
  `packages/map2loop`, `LoopStructural/**` that import `loop_common` (new
  path; list by `git grep -l "loop_common"` at T027)
- create `tests/test_loop_common_shim.py`, `tests/test_common_views.py`
- create `specs/013-native-common-core/retire.md`
- change `ROADMAP.md`, `pyproject.toml` (dependencies), `packages/loop_common/pyproject.toml`

## Move list of the copies (FR-003)

| Copy today | Where | Move |
|---|---|---|
| `StructuredGrid3D` | solver `src/grid.rs` | to `loop_common_core::grid` (T003) |
| `GridField` geometry and trilinear code (`origin`, `nsteps`, `step_vector`) | model `src/fault/grid_field.rs` | `GridField` holds a `StructuredGrid3D` and calls its trilinear code (T017) |
| `Grid` of the build job | model `src/model/build.rs` | replaced by `StructuredGrid3D` plus `Option<RigidTransform>` (T017) |
| `local_origin`, `local_rotation` | `GridField`, `TetraSupport`, `TetraField::locate`, `model/restore_data.rs`, `model/mesh_rows.rs`, `python.rs` of the model crate | replaced by `RigidTransform` (T017, T018) |
| `Bounds` | model `src/model/mod.rs` | replaced by `BoundingBox` (T017) |
| `TetraSupport`, `Order`, `Search`, `Faces`, `Location`, `tetra.rs`, `p2.rs` | model `src/mesh/` | to `loop_common_core::mesh` (T018). Spec 014 changes them after this |
| `CoreError`, `BoundKind`, `ViolatedConstraint`, `SolveReport` | solver `src/error.rs`, `src/report.rs` | to `loop_common_core` (T003) |
| the private `PointConstraint` of the solver | solver `src/interpolator.rs` | stays private (it is the FDI internal row type, not a shared object; `Observation` is the shared one) |
| Python `BoundingBox`, `validate_rigid_rotation`, `BaseStructuredSupport` | `loop_common` | views (D10, T026) |

T002 adds the functions that `move-list.md` finds in the four unread
modules.

## Requirement coverage

| Requirement | Covered by |
|---|---|
| FR-001 | D1, D2 (no host dependency; C2 files); T005 builds for `wasm32-unknown-unknown` |
| FR-002 | D2 (each object once); D11 check 1; Move list |
| FR-003 | Move list; D4; tasks T003, T017, T018 |
| FR-004 | D1, D8; D11 check 2 |
| FR-005 | D5 `Engine` and C5 (read a recipe, load, evaluate); build without a solved-field file is a gap (OP5) |
| FR-006 | `examples/evaluate_recipe.rs` (C4); reads a recipe with its solved-field file (OP5) |
| FR-007 | D5 `FeatureCallback`, `NoCallback`, last good snapshot; `tests/engine_callback.rs` |
| FR-008 | D12; `retire.md`; owner specs; removal by the owner stages |
| FR-009 | D10 table; shim; `tests/test_loop_common_shim.py` |
| FR-010 | D10 shim; `ROADMAP.md` list of removed calls (T030) |
| FR-011 | D1 root manifest, `version.workspace`; OP4 release-please |
| FR-012 | D8 test name and command; stage S1 and S5 gates |
| FR-013 | D2 `Observation` |
| FR-014 | D2 `Interpolator`; D5 and D6 (the model uses only the trait); D11 check 3 |
| FR-015 | D2 `Capabilities`, `UnsupportedConstraint`, `UnsupportedSetting`; D3 rule 1 |
| FR-016 | D6, D7; D11 check 4 (spec 015 empties the exception list) |
| FR-017 | D6 (restore and choice stay in the model; settings go to the method) |
| FR-018 | D2 evaluator traits |
| FR-019 | D5 `update`, `stale`, `mark_changed`; `tests/engine_update.rs` |
| FR-020 | D5; D11 check 5; `tests/engine_isolation.rs` |
| FR-021 | D2 `SupportConstraint` (a) to (c) |
| FR-022 | D3 rule 2 |
| FR-023 | D3 rule 3; `DroppedCount`; `tests/dropped_report.rs` |
| FR-024 | T030 (`ROADMAP.md`) |
| SC-001 | D11 check 1 in CI |
| SC-002 | D11 check 2 in CI |
| SC-003 | `examples/evaluate_recipe.rs`; a CI step runs it with no Python on the path and compares with the 008 tier |
| SC-004 | OP10: T001 baseline, T023 comparison |
| SC-005 | Gate of each stage (D13) |
| SC-006 | `tests/test_interpolator.rs`: a test method (dense normal-equations solve of the `Value` and `Normal` kinds on a 5×5×5 grid) passes one 008 golden build case; `git diff --stat` of the model `src/` between the commit before and after the test is empty |
| SC-007 | T030 list; shim test; D1 root manifest members list |
| SC-008 | D8 wasm command; CI job `wasm` |

Coverage gaps:
- **G1** (FR-005, FR-006): a Rust build from a recipe with no solved-field file
  needs a Rust data preparation. No spec plans it (OP5). The proposed new
  spec is "native data preparation" (the data files, the weight rules, the
  fault frame data, the fold profile fit).
- **G2** (FR-008): this plan lists the retire table. Only the modules that
  the owner gates release are removed in this spec. The owner specs 010,
  011 and 015 remove the others.
- **G3** (FR-016): the mesh and fold row code of spec 011 stays in the model
  crate until spec 015 moves it (D6, D11).
- **G4** (FR-021): the FDI method does not support `GradientNorm` (D7). The
  kind exists in the common crate and the SC-006 test shows the error.
- **G5** (SC-004): the 1.05 limit is checked once, in T023. Parallel
  threads change the run time; T001 and T023 use the same thread count.

## Handover

Specs 014 and 015 plan against this section.

**Common crate (`loop_common_core`).** `mesh::{Order, Search, Faces,
TetraSupport, Location}` with `frame: Option<RigidTransform>` (spec 014
rewrites this module); `RigidTransform`, `BoundingBox`, `StructuredGrid3D`;
`Observation`, `ObservationKind`; `SupportConstraint`,
`SupportConstraintKind`; `ScalarEvaluator`, `VectorEvaluator`,
`RegionEvaluator`; `Interpolator`, `Capabilities`, `SettingValue`,
`setting::*`; `SupportSpec`, `MethodFactory`; `CoreError`
(`UnsupportedConstraint`, `UnsupportedSetting`), `SolveReport` (with
`dropped`), `DroppedCount`; `support_rules::{finite_locations, drop_report}`.

**Solver crate.** `fdi_method::{FdiMethod, Factory}`. Spec 015 adds
`PliMethod` and `P2Method` that implement `Interpolator`, and a factory that
answers `"pli"` and `"p2"` for `SupportSpec::Tetra`. It moves
`model/mesh_rows.rs` and the fold rows from the model crate and empties
`ROW_EXCEPTIONS` in `check_layers.py`.

**Model crate.** `api::{Engine, FeatureCallback, JobSource, LoadOptions,
UpdateReport}`, `error::ModelError`, `recipe::Recipe`. The model crate has no
normal dependency on a method crate.

**Python.** `LoopStructural.common` (moved `loop_common`), the shim
`loop_common._shim.deprecated_module`. The module names of the bindings do
not change (OP3).
