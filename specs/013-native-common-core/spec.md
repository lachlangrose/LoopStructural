# Feature spec: Native common core and the Rust-only end state

**Feature**: `013-native-common-core` | **Created**: 2026-12-06 | **Status**: Draft

**Input**: The maintainer wants one common set of objects in Rust that all
native crates share (as `loop_common` does in Python), a Rust-only modelling
engine as the end goal (the Python modelling code is retired and Python is a
thin facade), and a core that a separate Rust program (geoviewer) can call
as a plain library.

<!--
A spec says WHAT the user needs and WHY. It does not say HOW.
Write in ASD-STE100 Simplified Technical English.
-->

## Context

- ROADMAP Stage 5 (decision of 2026-12-02): the model engine moves to a
  native (Rust) model core behind the Python `GeologicalModel`. Specs 009,
  010 and 011 do this in three stages. Each stage keeps a Python path
  until the next stage removes it.
- Specs 009 to 012 are built on feature branches (C-001). This spec moves
  their shared objects to the common crate.
- Today there is no Cargo workspace on `master`. The solver crate
  `loop_interpolation_core` holds the solver, its Python binding
  (feature `python`) and its WebAssembly binding (feature `wasm`) in one
  crate. Spec 007 (pull request 431) adds a second crate,
  `loop_model_core`. After spec 007 the workspace has 2 members.
- The same objects are, or will be, defined more than once:
  - the structured grid: `StructuredGrid3D` in the solver crate, a `Grid`
    in the plan of spec 010, and `BaseStructuredSupport` in Python
    `loop_common`;
  - the tetrahedral mesh: `TetraSupport` in the plan of spec 011, and the
    tetra supports in Python `loop_common`;
  - the bounding box, the rigid transform (coordinate frame, spec 005) and
    the observations: Python `loop_common` only, and each native crate
    receives them as plain arrays;
  - the model recipe (spec 012): Pydantic models in Python, and a second
    description in the native model (spec 009 to 011).
- A repeated object means repeated tests and repeated bugs. The coordinate
  contract of spec 005 (convert points once, at each boundary) is a rule
  that two copies of a transform can break.
- Geoviewer is a Rust program. Spec 006 (`loop_link`) sends data to it from
  Python. It cannot call the model engine as a library today.
- Boundary between the model and the interpolation (maintainer, 2026-12-06):
  the interpolation is numerics only and has no geology. The model decides
  which kinds of constraint each interpolator gets (value, gradient with or
  without the norm, orthogonal gradient, inequality, and so on). The
  interpolator maps each constraint into its own problem. The model does
  not know the method, so it works with the finite-difference method (FDI),
  the piecewise-linear mesh method (PLI), RBF (spec 002) and a future method.
  The solver crate already works this way: its `Problem` takes points with
  values or vectors, not matrix rows.
- Words used in this spec:
  - **common crate**: one Rust crate that defines the shared objects and
    has no Python and no WebAssembly code.
  - **engine crates**: the solver and the model core. They depend on the
    common crate.
  - **binding crates**: thin crates that only translate between a host
    (Python, WebAssembly) and the engine crates.
  - **retire**: remove the Python code of a function, after a native
    replacement passes the gates of spec 008.

## User scenarios and tests

### User story 1: One definition for each shared object (priority: P1)

A maintainer changes a shared object (for example the rigid transform). The
change is made in one place. All native crates use it.

**Why this priority**: the plans of specs 010 and 011 define a grid and a
mesh in the model core. They must use the common crate, not make copies.

**Independent test**: a check in CI finds no second definition of a shared
object in the engine crates (see FR-002), and the solver and the model core
both build and pass their tests against the common crate.

**Acceptance scenarios**:

1. **Given** the common crate, **when** the solver crate and the model core
   build, **then** each uses the common structured grid, and neither
   defines its own.
2. **Given** a change of the rigid transform, **when** the workspace tests
   run, **then** both engine crates and the Python facade use the change
   with no other edit.
3. **Given** a method that does not support one constraint kind, **when**
   that kind is added to it, **then** the call returns an error that names
   the kind and the method, and no constraint is dropped (FR-015).
4. **Given** a scalar field that is NaN at 3 of its evaluation locations,
   **when** a fixed-values constraint is solved, **then** the 3 locations
   are dropped and the solve report counts 3 for that constraint (FR-023).
5. **Given** the source of the model crate, **when** it is searched,
   **then** it has no code that builds matrix rows, and no import of a
   method crate (FR-014, FR-016, FR-017).
6. **Given** a fold with three vector fields, **when** the model gives them
   to a method, **then** the method evaluates them at its own support
   points and the constraints of FR-021 (b) and (c) are built (FR-018
   and FR-022).

### User story 2: Geoviewer calls the engine as a Rust library (priority: P1)

A geoviewer developer adds the model core as a Cargo dependency. The
developer builds a model from a recipe, evaluates it and reads the result
with no Python and no PyO3 in the build.

**Why this priority**: it is a stated goal, and it fixes the shape of the
crates (no host code in the engine).

**Independent test**: a Rust program of at most 100 lines (an example in the workspace)
reads a recipe file, builds the model, evaluates a grid, and compares with
the Python result of spec 008. The program has no dependency on `pyo3`.

**Acceptance scenarios**:

1. **Given** a clean machine with no Python, **when** the example builds
   and runs, **then** it succeeds and the result passes the tolerance tier
   of spec 008.
2. **Given** the dependency graph of the engine crates, **when** it is
   listed, **then** `pyo3`, `numpy` and `wasm-bindgen` are not in it.
3. **Given** two models built from two recipes in one process, **when** one
   is updated, **then** the other gives the same values as before (FR-020).
4. **Given** a built model and a change to one input, **when** the update
   call runs, **then** only the stale features rebuild (FR-019).

### User story 3: Python is a thin facade (priority: P2)

A user calls `GeologicalModel` as today. The call becomes recipe edits and
a call to the engine. The Python modelling code that the engine replaces
is removed.

**Why this priority**: it is the end goal, but it follows the engine
stages (specs 009 to 011) and needs the common crate first.

**Independent test**: each Python module that the plan lists for removal
(FR-008) is removed, no other module imports it, and the golden suite of
spec 008 still passes.

**Acceptance scenarios**:

1. **Given** a function that the engine now builds natively, **when** the
   retire step runs, **then** the Python code of that function is removed
   and the golden suite passes.
2. **Given** a feature that Python defines (a Python function), **when**
   the model builds, **then** the engine calls back into Python, and the
   facade is the only Python code on that path.
3. **Given** a Python-defined feature and no callback, **when** the model
   builds, **then** the engine returns an error that names the feature
   (FR-007).
4. **Given** a recipe with an unknown version, **when** it is read, **then**
   the engine returns an error and no panic occurs (edge cases).

### Edge cases

- A shared object that Python and Rust both keep for a time: the plan
  states which one is the source of truth, and a test compares them.
- A binding crate that needs a host type in a signature: the engine crates
  do not change; the binding crate converts.
- A WebAssembly build of the engine: it must still build with the common
  crate (no host-only dependency, for example threads, in the common crate
  without a feature).
- An invalid recipe file, or a recipe of an unknown version: the engine
  returns an error that names the problem. It does not panic and it does not
  change a model that exists.
- A Python-defined feature when no callback is set, or when the callback
  fails: the build returns an error that names the feature. The model keeps
  its last good state.
- A very large grid (the 110 000 unknown case of SC-004): the common crate
  objects add no extra copy of the point data.

## Requirements

### Functional requirements

- **FR-001** (story 1): The workspace MUST have one common crate with no
  Python and no WebAssembly dependency.
- **FR-002** (story 1): The common crate MUST define each shared object
  once: bounding box, rigid transform, structured grid, tetrahedral mesh,
  observations (value, gradient, normal, tangent, interface, inequality),
  and the error and report types. Spec 014 defines the tetrahedral mesh.
  The model recipe is NOT in this list: it is a type of the model core
  (C-007).
- **FR-003** (story 1): The solver crate and the model core MUST use the
  common objects. Specs 009 to 012 are built, so the grid, mesh and
  transform copies that they hold MUST move to the common crate. The plan
  MUST list each copy and its move.
- **FR-004** (story 2): The engine crates MUST build with no Python and no
  PyO3 dependency. Bindings MUST be in separate crates.
- **FR-005** (story 2): The model core MUST have a public Rust API to read
  a recipe, build a model and evaluate it at points.
- **FR-019** (story 2): The public API MUST have an update call that builds
  only the stale features.
- **FR-020** (story 2): The model core MUST have no global state. Two models
  MUST live in one process and not change each other.
- **FR-006** (story 2): The workspace MUST have an example Rust program
  that builds and evaluates a model from a recipe file.
- **FR-007** (story 3): A Python-defined feature MUST be callable from the
  engine through one callback interface. Every other model call MUST go
  through the recipe and the engine API. When no callback is set, the build
  MUST return an error that names the feature, and the model MUST keep its
  last good state (C-008).
- **FR-008** (story 3): The Python modelling code that a native stage
  replaces MUST be removed one stage after the gate of spec 008 passes
  (ROADMAP Stage 5), and the plan MUST list each removal with an owner
  spec.
- **FR-009**: The Python `loop_common` objects that have a Rust definition
  MUST become thin views of it. The plan MUST say which for each object.
  `loop_common` is folded into the facade in 2.0. A compatibility shim MUST
  keep the old `loop_common` import paths working in 2.0, and each shim
  import MUST give a deprecation warning that names the new path (C-010).
- **FR-010**: The Rust-only end state ships as 2.0. The public
  `GeologicalModel` API MUST stay weakly compatible: a call that 1.x code
  makes MUST still work, or MUST work through a compatibility shim with a
  deprecation warning. A call that no shim can keep MUST be listed in
  `ROADMAP.md` with a major-version note (constitution). Until 2.0, 1.x does
  not change (C-010).
- **FR-011**: The workspace MUST have one root workspace manifest with the
  engine and binding crates as members. All Rust crates MUST have one
  version and one release unit in release-please (C-009).
- **FR-012**: The WebAssembly build of the solver MUST still build and
  pass its existing WebAssembly test after the split. The plan MUST name
  that test and its command.
- **FR-013** (stories 1 and 2): The common crate MUST define the point
  constraint kinds that link the model to an interpolator, as typed data on
  points: value, gradient (with and without the norm), normal, tangent,
  interface (pair), value inequality and pair inequality.
- **FR-021** (stories 1 and 2): The common crate MUST define the support
  constraint kinds. A support constraint acts on the whole support and not
  on a data point. Each uses evaluators (FR-018):
  - (a) Fixed values: the field equals a reference field, multiplied by a
    scale factor, inside a region (a fault splay).
  - (b) Direction constraints over the whole support, from a vector field:
    the gradient is orthogonal to the vector, or the gradient has the
    direction and the norm that the vector gives. A fold gives three vector
    fields (fold axis, fold direction, and the dip isogon direction, the X
    direction of the finite strain). The constraints are:
    - gradient orthogonal to the fold axis;
    - gradient orthogonal to the fold direction;
    - a norm and direction constraint from the dip isogon field.
  - (c) Directional regularisation: the regulariser is projected onto
    directions that a vector field gives, so that it does not smooth out
    the fold.

- **FR-014** (stories 1 and 2): All interpolation methods MUST implement one
  interpolator interface: add constraints of the kinds of FR-013 and FR-021, set method
  settings, solve (with warm start and a report), and evaluate value and
  gradient at points. The model crate MUST use only this interface and MUST
  NOT depend on a method.
- **FR-015** (story 1): Each method MUST report which constraint kinds and
  settings it supports. An unsupported constraint kind MUST give a clear
  error that names the kind and the method. It MUST NOT be dropped
  silently.
- **FR-016** (story 1): Each method MUST map the constraints into its own
  problem (for example a matrix-free operator for FDI, sparse rows for PLI,
  a dense kernel system for RBF). The model crate MUST NOT build matrix
  rows. Matrix-free is the default of FDI. An explicit sparse backend is an
  internal part of a method that needs it.
- **FR-017** (story 1): Geology that changes the data (restoring points
  through faults, choosing which constraints a feature has) MUST stay in
  the model crate. Method settings (regularisation weights, constant-norm
  iterations) MUST stay with the interpolator.

- **FR-018** (story 1): The common crate MUST define evaluator interfaces:
  a scalar field, a vector field and a region. Each is evaluated at a batch
  of points in world coordinates. The model gives the evaluators (built
  features, fold frames, region rules).
- **FR-022** (story 1): A method MUST choose where to evaluate an evaluator
  (its own nodes, elements or quadrature points). It MUST convert
  coordinates with the common transform.
- **FR-023** (story 1): A non-finite reference value MUST drop that
  location. The solve report MUST count the dropped locations by
  constraint.

- **FR-024**: When this spec is done, `ROADMAP.md` MUST record the
  Rust-only end state and the common crate (constitution: `ROADMAP.md` is the
  source of truth).
## Success criteria

- **SC-001**: A CI check finds 0 duplicate definitions of the shared
  objects of FR-002 across the engine crates.
- **SC-002**: `cargo tree` of the engine crates lists 0 of `pyo3`,
  `numpy` and `wasm-bindgen`.
- **SC-003**: The example of FR-006 builds and runs with no Python on the
  machine, and its result passes the tolerance tier of spec 008.
- **SC-004**: The solver benchmark of spec 010 FR-010 (claudius,
  110 000 unknowns) is at most 1.05 × the baseline after the split, so
  the split does not cost speed.
- **SC-005**: The golden suite of spec 008 and the test suite pass after
  each step. The QGIS-plugin compatibility job passes.
- **SC-007**: Each `GeologicalModel` call in the 1.x API listing works in
  2.0, or works through a shim with a deprecation warning. The calls that no
  shim keeps are 0 unlisted: each is in the `ROADMAP.md` list. The root
  workspace manifest lists all engine and binding crates (FR-010, FR-011).
- **SC-008**: The WebAssembly test named by FR-012 passes in CI after the
  split.
- **SC-006**: A test interpolator implements the interface of FR-014.
  It passes a golden build case of spec 008. The model crate has 0 lines
  changed.

## Out of scope

- New interpolation methods, and the engine stages themselves (specs 009 to
  011).
- Native regions and inequality features, and native intrusions. Only the
  interfaces of FR-013, FR-018 and FR-021 are in scope here. They need
  their own specs after 011 (ROADMAP Stage 5, Stage 6).
- The viewer and its protocol (spec 006 and geoviewer).
- The read-only builders break of 2.0. It is a separate decision, not part of this spec.
- The update of `ROADMAP.md`: this spec requires it (FR-024).

## Clarifications

- **C-001 Order.** **Answer** (maintainer, 2026-12-06): specs 009 to 012
  are already built (on `feat/009` to `feat/012`), so 013 is a refactor of
  built code and not a change of plans. The grid, mesh and transform copies
  in the model core move to the common crate after those branches merge.
  The golden suite of spec 008 is the gate for each move.
- **C-002 Name and location.** **Answer** (maintainer, 2026-12-06): the
  crate is `loop_common_core`, at `packages/loop_common_core`.
- **C-003 Retire scope.** **Answer** (maintainer, 2026-12-06): the plan
  lists the facade modules after it counts the modules in
  `LoopStructural/modelling` and `packages/loop_interpolation`. The spec
  rule: the facade keeps the public `GeologicalModel` API, the recipe edits,
  the plot and export helpers, and the Python-defined features. All other
  modelling logic is retired (FR-008).
- **C-004 Splay and fold constraints.** Can splays and folds use the
  constraint kinds of FR-013? **Answer** (maintainer, 2026-12-06): a splay
  is an equality of two fields on a set of nodes; a fold is an
  orthogonality or norm direction constraint over the whole grid. Check of
  the code (2026-12-06): `install_equality_constraints` fixes the nodes of
  the splay fault inside a region to the value of an already built
  feature, times a scale factor. The reference is known, so no coupled
  solve is needed. The region is a function of the world coordinates of
  the nodes (spec 012 lists it as a Python function). The kinds (a) and
  (b) of FR-013 and the evaluators of FR-018 follow from this.
- **C-005 Fold constraints.** **Answer** (maintainer, 2026-12-06): basic
  fold interpolation applies a gradient-orthogonal constraint for the fold
  axis and for the fold direction, and a norm and direction constraint for
  the dip isogons (the X direction of the finite strain). The regulariser
  is projected onto different directions so that it does not smooth out
  the folds. A fold gives three vector fields in space, and these define
  the constraints. The interpolator MUST be able to take a vector field and
  query it at the points of the mesh. This gives the kinds (b) and (c)
  of the requirement FR-013.
- **C-006 Constant norm.** **Answer** (maintainer, 2026-12-06): the
  constant-norm iteration is a setting of the interpolation method. It is
  not a constraint kind. The model sets it and the method runs the outer
  loop.
- **C-007 Recipe home.** **Answer** (maintainer, 2026-12-06): the model
  recipe is a type of the model core, not of the common crate. Geoviewer
  depends on the model core (story 2), so it reads the recipe there.
- **C-008 No callback.** **Answer** (maintainer, 2026-12-06): a
  Python-defined feature with no callback gives a build error that names the
  feature.
- **C-009 Release unit.** **Answer** (maintainer, 2026-12-06): the Rust
  workspace is released as one unit.
- **C-010 Compatibility.** **Answer** (maintainer, 2026-12-06): the Rust
  overhaul is the 2.0 change. Compatibility is weak: a shim is enough.
  `loop_common` folds into the facade in 2.0, and a shim keeps its old
  import paths. `GeologicalModel` calls keep working, or work through a shim
  with a deprecation warning. Calls that no shim can keep go in a
  `ROADMAP.md` list with a major-version note. This replaces the earlier
  assumption that the fold waits and that 2.0 only means read-only builders.
