# API check: names of specs 013 and 014 (T002; OP1, OP2)

<!-- Written in ASD-STE100 Simplified Technical English. -->

Checked against the code of this worktree.

**Result:** no name is missing. Two items differ from the plan: the frame rule
(section "OP2") and the component order of the second derivative (section
"Changes for view.rs and rows.rs", item 1). The maintainer or the
orchestrator MUST decide these two before the tasks that use them.

Paths: `common/` = `packages/loop_common_core/src/`, `solver/` =
`packages/loop_interpolation_core/src/`.

## Import paths

```rust
use loop_common_core::mesh::{Faces, Located, Location, MeshError, NO_ELEMENT, NO_NEIGHBOUR,
    Order, Orientation, TetraSupport};                 // also re-exported at the crate root
use loop_common_core::error::{BoundKind, CoreError, ViolatedConstraint}; // also at the root
use loop_common_core::report::{DroppedCount, SolveReport};   // DroppedCount is not at the root
use loop_common_core::interpolator::{Capabilities, Interpolator, SettingValue, setting};
use loop_common_core::observation::{Observation, ObservationKind};
use loop_common_core::support_constraint::{SupportConstraint, SupportConstraintKind};
use loop_common_core::evaluate::{RegionEvaluator, ScalarEvaluator, VectorEvaluator};
use loop_common_core::factory::{MethodFactory, SupportSpec};
use loop_common_core::support_rules::{drop_report, finite_locations};
use loop_common_core::transform::RigidTransform;           // not at the root
use loop_common_core::grid::StructuredGrid3D;              // also at the root

// inside loop_interpolation_core
use crate::sparse::SparseProblem;      // public: loop_interpolation_core::SparseProblem
use crate::settings::{Precision, Settings};  // public: loop_interpolation_core::{Precision, Settings}
use crate::admm::VIOLATION_LIMIT;      // pub(crate)
use crate::par::*;                     // pub(crate)
use crate::PAR_MIN_LEN;                // pub(crate) const usize = 200
use crate::cg::conjugate_gradient_preconditioned;
```

`loop_interpolation_core::SolveReport` is a re-export of
`loop_common_core::SolveReport`. It is one type.

## 014 names (`common/mesh/`)

All methods are methods of `TetraSupport`.

| Name | Planned | Built (file, signature) | Change for this plan |
|---|---|---|---|
| `new` | yes | `mesh/tetra.rs`: `pub fn new(order: Order, nodes: Vec<[f64;3]>, elements: Vec<u32>, neighbours: Option<Vec<u32>>, orientation: Orientation, frame: Option<RigidTransform>) -> Result<TetraSupport, MeshError>` | none |
| `from_grid` | yes | `mesh/split.rs`: `pub fn from_grid(grid: &StructuredGrid3D, order: Order, frame: Option<RigidTransform>) -> Result<TetraSupport, MeshError>`; `grid.nsteps` counts nodes | none |
| `new_p2_from_p1` | (extra) | `mesh/tetra.rs`: `pub fn new_p2_from_p1(nodes, elements, neighbours, orientation, frame) -> Result<TetraSupport, MeshError>` | none |
| `order` | yes | `pub fn order(&self) -> Order` (`Order::P1`, `Order::P2`) | none |
| `width` | yes | `pub fn width(&self) -> usize` (4 or 10) | none |
| `n_nodes` | yes | `pub fn n_nodes(&self) -> usize` | none |
| `n_elements` | yes | `pub fn n_elements(&self) -> usize` | none |
| `nodes` | yes | `pub fn nodes(&self) -> &[[f64; 3]]` (local frame) | none |
| `element` | yes | `pub fn element(&self, e: usize) -> &[u32]` (`width` values) | none |
| `neighbours` | yes | `pub fn neighbours(&self, e: usize) -> [u32; 4]` (by value) | none |
| `faces` | yes | `pub fn faces(&self) -> &Faces` (not an `Option`) | none |
| `frame` | yes | `pub fn frame(&self) -> Option<&RigidTransform>` | `MeshView` maps `None` to identity |
| `volume` | yes | `pub fn volume(&self, e: usize) -> f64` (absolute value) | none |
| `barycentre` | yes | `pub fn barycentre(&self, e: usize) -> [f64; 3]` (local) | none |
| `locate_batch` | yes | `mesh/lookup.rs`: `pub fn locate_batch(&self, points: &[f64]) -> Located` (WORLD points) | PANICS if `points.len() % 3 != 0`: check the length first and return `InvalidInput`. See OP2 |
| `locate` | (extra) | `mesh/lookup.rs`: `pub fn locate(&self, p: [f64; 3]) -> Option<Location>` (world); `Location { element: usize, bary: [f64; 4] }` | none |
| `bary_gradients` | yes | `pub fn bary_gradients(&self, e: usize) -> [[f64; 3]; 4]` (local) | none |
| `shape` | yes | `pub fn shape(&self, bary: [f64; 4]) -> [f64; 10]` | none |
| `shape_gradients` | yes | `pub fn shape_gradients(&self, e: usize, bary: [f64; 4]) -> [[f64; 3]; 10]` (`[node][axis]`, local; P1 ignores `bary`) | none |
| `Located` | `{ element: Vec<u32>, bary: Vec<[f64;4]> }` | `mesh/mod.rs`: `pub struct Located { pub element: Vec<u32>, pub bary: Vec<[f64; 4]> }`; outside: `NO_ELEMENT` and NaN `bary` | none |
| `NO_ELEMENT` | yes | `mesh/mod.rs`: `pub const NO_ELEMENT: u32 = u32::MAX;` | none |
| `NO_NEIGHBOUR` | yes | `mesh/mod.rs`: `pub const NO_NEIGHBOUR: u32 = u32::MAX;` | none |
| `Faces` | `{ pairs, nodes, normals }` | `mesh/mod.rs`: `pub struct Faces { pub pairs: Vec<[u32; 2]>, pub nodes: Vec<[u32; 3]>, pub normals: Vec<[f64; 3]> }`; `pairs[k] = [i, j]` with `i > j`; `nodes` ascending; normals not unit | none |

`MeshError` is not `CoreError`. There is no `From<MeshError> for CoreError`.
P2 edge node positions 4 to 9 are the edges (2,3), (0,3), (0,1), (1,2), (1,3),
(0,2), as the plan says.

## 013 names (`common/`)

| Name | Planned | Built (file, signature) | Change for this plan |
|---|---|---|---|
| `CoreError::InvalidInput` | `{ constraint, reason }` | `error.rs`: `InvalidInput { constraint: String, reason: String }` | none |
| `CoreError::NoConstraints` | yes | `NoConstraints` | none |
| `CoreError::Infeasible` | `{ worst }` | `Infeasible { worst: Vec<ViolatedConstraint> }`; `ViolatedConstraint { index: usize, kind: BoundKind, violation: f64 }`; `BoundKind::{Value, Pair}` | none |
| `CoreError::UnsupportedConstraint` | `{ kind, method }` | `UnsupportedConstraint { kind: String, method: String }` | none |
| `CoreError::UnsupportedSetting` | `{ setting, method }` | `UnsupportedSetting { setting: String, method: String }` | none |
| `CoreError::Unsupported` | (used by T004) | `Unsupported { setting: String }` | none |
| no `NoSolution` | must not exist | confirmed: no variant with this name. Use `InvalidInput { constraint: "solution".into(), .. }` | none. Note: `FdiMethod` uses `constraint: "evaluate"` |
| `DroppedCount` | yes | `report.rs`: `pub struct DroppedCount { pub constraint: String, pub count: usize }` | none |
| `SolveReport.dropped` | yes | `report.rs`: `SolveReport { pub converged: bool, pub iterations: usize, pub residual: f64, pub max_violation: f64, pub peak_bytes: u64, pub warnings: Vec<String>, pub dropped: Vec<DroppedCount> }` (no `Default`) | none |
| `Capabilities` | yes | `interpolator.rs`: `pub struct Capabilities { pub method: &'static str, pub observations: Vec<ObservationKind>, pub support_constraints: Vec<SupportConstraintKind>, pub settings: Vec<&'static str> }` | none |
| `SettingValue` | yes | `interpolator.rs`: `Float(f64)`, `Int(i64)`, `Bool(bool)`, `Text(String)` | none |
| `setting::*` | yes | `interpolator.rs` `pub mod setting`: `TOL`, `MAX_ITER`, `PRECISION`, `RIDGE_FACTOR`, `REGULARISATION`, `CONSTANT_NORM`, `CONSTANT_NORM_ITERATIONS` (`&str`, value = lower case name) | none |
| `Observation` | yes | `observation.rs`, all arrays `Vec<f64>`, points 3n: `Value { points, values, weights }`, `Gradient { points, vectors, weights }`, `Normal { points, vectors, weights }`, `Tangent { points, vectors, weights }`, `Interface { points, ids, weight: f64 }`, `ValueBound { points, lower, upper, weights }`, `PairBound { points_a, points_b, lower, upper, weights }`. Methods `kind()`, `len()`, `is_empty()` | none |
| `ObservationKind` | yes | `observation.rs`: `Value, Gradient, Normal, Tangent, Interface, ValueBound, PairBound` (`Copy, Eq, Hash`). No public snake case name function (`fdi_method` has a private one) | write the name function in `mesh_method` |
| `SupportConstraint` | yes | `support_constraint.rs` (`Clone`, not `Debug`): `FixedValues { reference: Arc<dyn ScalarEvaluator>, scale: f64, region: Arc<dyn RegionEvaluator>, weight: f64 }`, `GradientOrthogonal { vectors: Arc<dyn VectorEvaluator>, weight: f64 }`, `GradientNorm { vectors: Arc<dyn VectorEvaluator>, weight: f64 }`, `DirectionalRegularisation { directions: Arc<dyn VectorEvaluator>, weight: f64 }`. No `kind()` method | match on the variant to get the kind |
| `SupportConstraintKind` | yes | `FixedValues, GradientOrthogonal, GradientNorm, DirectionalRegularisation` | none |
| `ScalarEvaluator` | yes | `evaluate.rs`: `trait ScalarEvaluator: Send + Sync { fn values(&self, points: &[f64]) -> Vec<f64>; }` | none |
| `VectorEvaluator` | yes | `trait VectorEvaluator: Send + Sync { fn vectors(&self, points: &[f64]) -> Vec<f64>; }` (3n out) | none |
| `RegionEvaluator` | yes | `trait RegionEvaluator: Send + Sync { fn contains(&self, points: &[f64]) -> Vec<bool>; }` | none |
| `Interpolator` | yes | `interpolator.rs`: `pub trait Interpolator: Send` with `fn capabilities(&self) -> &Capabilities; fn add_observation(&mut self, o: Observation) -> Result<(), CoreError>; fn add_support_constraint(&mut self, c: SupportConstraint) -> Result<(), CoreError>; fn set_setting(&mut self, name: &str, value: SettingValue) -> Result<(), CoreError>; fn set_start(&mut self, x0: &[f64]) -> Result<(), CoreError>; fn solve(&mut self) -> Result<SolveReport, CoreError>; fn values(&self) -> &[f64]; fn evaluate(&self, points: &[f64]) -> Result<Vec<f64>, CoreError>; fn evaluate_gradient(&self, points: &[f64]) -> Result<Vec<f64>, CoreError>;` | see OP2 |
| `MethodFactory` | yes | `factory.rs`: `pub trait MethodFactory: Send + Sync { fn create(&self, method: &str, support: &SupportSpec) -> Result<Box<dyn Interpolator>, CoreError>; }`; an unknown method or support gives `UnsupportedSetting { setting: "method", method }` | none |
| `SupportSpec` | yes | `factory.rs`: `Grid { grid: StructuredGrid3D, frame: Option<RigidTransform> }`, `Tetra(Arc<TetraSupport>)` | none |
| `support_rules::drop_report` | yes | `support_rules.rs`: `pub fn drop_report(name: &str, dropped: usize) -> Option<DroppedCount>`; also `pub fn finite_locations(values: &[f64]) -> (Vec<usize>, usize)`. No merge function: add counts of equal names yourself (as `FdiMethod::solve`) | none |
| `RigidTransform::to_world` | yes | `transform.rs`: `pub fn to_world(&self, q: [f64; 3]) -> [f64; 3]` (`R^T q + origin`); also `to_local(p)`; `RigidTransform::IDENTITY`; `new(origin, rotation) -> Result<Self, CoreError>` | none |
| `RigidTransform::vector_to_world` | yes | `pub fn vector_to_world(&self, v: [f64; 3]) -> [f64; 3]` (`R^T v`) | none |
| `RigidTransform::vector_to_local` | yes | `pub fn vector_to_local(&self, v: [f64; 3]) -> [f64; 3]` (`R v`) | none |
| `fdi_method::Factory` | yes | `solver/fdi_method.rs`: `pub struct Factory;` `impl MethodFactory for Factory` (only `"fdi"` with `SupportSpec::Grid`) | none |

`StructuredGrid3D::new(origin: [f64;3], nsteps: [usize;3], step_vector: [f64;3]) -> Self`;
the fields have the same names and are public.

## Solver crate names (`solver/`)

| Name | Planned | Built (file, signature) | Change for this plan |
|---|---|---|---|
| `SparseProblem::new` | yes | `sparse.rs`: `pub fn new(dof: usize) -> Result<SparseProblem, CoreError>`; ridge default 1e-8 | none |
| `add_rows` | yes | `pub fn add_rows(&mut self, name: &str, width: usize, cols: &[usize], coefs: &[f64], rhs: &[f64], weights: &[f64]) -> Result<usize, CoreError>`; drops non-finite rows; divides each row by its norm; adds equal columns | none |
| `set_ridge_factor` | yes | `pub fn set_ridge_factor(&mut self, factor: f64) -> Result<(), CoreError>` | none |
| `set_start` | yes | `pub fn set_start(&mut self, start: &[f64]) -> Result<(), CoreError>` | none |
| `solve` | yes | `pub fn solve(self, s: &Settings) -> Result<(Vec<f64>, SolveReport), CoreError>`; `NoConstraints` with 0 rows; `Unsupported` for `Precision::F32` | none |
| (extra) | | `pub fn n_rows(&self) -> usize`, `pub fn warnings(&self) -> &[String]` | none |
| `add_bounds`, `n_bounds`, `solve_bounded` | new in this spec | not built (T004, T006) | none |
| `admm::VIOLATION_LIMIT` | yes | `admm.rs`: `pub(crate) const VIOLATION_LIMIT: f64 = 1e-4;` (fraction of the field range) | none |
| `par` shim | yes | `par.rs` (`pub(crate) mod par`): `par_iter`, `par_iter_mut`, `par_chunks_mut`, `into_par_iter`, `with_min_len`; other adapters are those of `std::iter::Iterator` | `par_map` of D3 works with it |
| `Settings` | `tol, max_iter, rho, inner_max_iter, inner_tol, admm_abs_tol, admm_rel_tol` | `settings.rs`: `precision: Precision, tol: f64, max_iter: usize, budget_bytes: Option<u64>, rho: f64, inner_max_iter: usize, inner_tol: f64, admm_abs_tol: f64, admm_rel_tol: f64`. Defaults: F64, 1e-8, 5000, None, 1.0, 3000, 1e-6, 1e-4, 1e-3 | none (`tol` doc: relative residual) |

The feature `parallel` of the solver crate turns on `rayon` and
`loop-common-core/parallel`. It is not a default feature. A test that builds a
`rayon` thread pool (SC-008) needs `--features parallel`.

## OP2

**013 is not built with the rule of OP2.** The built rule is:

| Data | Built frame | Evidence |
|---|---|---|
| `Observation` points and vectors | frame of the support (local) | `solver/fdi_method.rs` `solve` gives them to `Problem` with no transform; `loop_model_core/src/model/restore_data.rs` returns local points and local vectors, and `model/build.rs` passes them to `add_observation` |
| `evaluate`, `evaluate_gradient` points and results | frame of the support (local) | `FdiMethod` calls `Field::evaluate*`, which has no frame; `GridField` of the model crate applies the frame itself |
| Support constraint evaluators | WORLD points in, WORLD vectors out | `fdi_method.rs` `node_points`, `vector_to_local` |

The doc comment of the trait says "world points" for `evaluate*`. This is only
true when the frame is `None`. With no frame, all rules give the same result.

Recommended change (plan OP2: "only `MeshView` and the vector calls in
`points.rs` change"): `MeshMethod` follows the built rule, so that one caller
can use FDI and the mesh methods in the same way.

- `MeshView::locate_batch` takes LOCAL points. It applies `to_world` to each
  point and then calls `TetraSupport::locate_batch`. (The model crate does the
  same in `model/mesh_extra.rs` `locate_local`.)
- `points.rs`: do not call `vector_to_local` on observation vectors.
- Evaluation: do not call `vector_to_world` on the gradient. Do not rotate
  `evaluate_d2`.
- Support constraints (D4): no change.
- Tasks that say "world" for observations or evaluation (also the frame
  rotation test of the evaluation task, and the model switch task) must use
  "local". The model switch passes the `restore_data` output with no change.

The other choice is to keep OP2. Then the mesh methods and `FdiMethod` have
different rules when a frame is set, and the model switch must convert the
local tables to world.

## Changes for view.rs and rows.rs

1. **Order of the second derivative (conflict).** Plan D2 and the tasks fix
   `[xx, xy, yy, xz, yz, zz]`. The Python code `evaluate_shape_d2`
   (`LoopStructural/common/supports/_p2_structured_tetra.py`, `_3d_p2_tetra.py`;
   loop `for i in range(3): for j in range(i, 3)`) and the built
   `shape_d2` (`loop_model_core/src/model/mesh_extra.rs`) give
   `[xx, xy, xz, yy, yz, zz]`. The Python docstrings of `evaluate_d2` give the
   plan order, but the code does not. A comparison of `evaluate_d2` with a
   Python fixture will fail in components 2 and 3. Recommended: use the order of
   the code, `[xx, xy, xz, yy, yz, zz]` = axis pairs (0,0), (0,1), (0,2),
   (1,1), (1,2), (2,2). The steepness blocks `gradsteepness_i` then also match
   Python.
2. `locate_batch`: world points; panics on a bad length (see above and OP2).
3. `frame()` gives `Option<&RigidTransform>`. `RigidTransform` is `Copy`.
4. `neighbours(e)` gives an array by value. `n_shared_faces(e)` = count of
   entries that are not `NO_NEIGHBOUR`.
5. The mesh has no `shape_d2` and no face quadrature. `MeshView` makes them.
   The port source is not the 011 file only: `model/mesh_extra.rs` and
   `model/mesh_rows.rs` of `loop_model_core` already use the 014 mesh.
6. Port notes for `model/mesh_rows.rs`: it takes LOCAL data points
   (`locate_local`); it takes the face quadrature points and weights from the
   recipe (`MeshExtra`) and gets `bary` with `bary_at`; it skips face terms when
   `MeshExtra.has_faces` is false. The new code uses `FaceSamples` of D2 and
   `mesh.faces()` in all cases.
7. `rows.rs` items in the source: `RowBlock { name, width, cols, coefs, rhs,
   weights }`, `Row::new(parts: &[(&[u32], &[f64])], rhs: f64, w: f64)`,
   `block`, `par_map` (with a `threads` argument; D3 removes it), `contract`,
   `strike_dip`.
