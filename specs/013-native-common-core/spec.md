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
- Today there is no Cargo workspace. The solver crate
  `loop_interpolation_core` holds the solver, its Python binding
  (`python.rs`, feature `python`) and its WebAssembly binding (`wasm.rs`,
  feature `wasm`) in one crate. Spec 007 (pull request 431) adds a second
  crate, `loop_model_core`.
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

### User story 3: Python is a thin facade (priority: P2)

A user calls `GeologicalModel` as today. The call becomes recipe edits and
a call to the engine. The Python modelling code that the engine replaces
is removed.

**Why this priority**: it is the end goal, but it follows the engine
stages (specs 009 to 011) and needs the common crate first.

**Independent test**: the count of Python modules that implement modelling
logic falls by the amount that the plan lists, and the golden suite of
spec 008 still passes.

**Acceptance scenarios**:

1. **Given** a function that the engine now builds natively, **when** the
   retire step runs, **then** the Python code of that function is removed
   and the golden suite passes.
2. **Given** a feature that Python defines (a Python function), **when**
   the model builds, **then** the engine calls back into Python, and the
   facade is the only Python code on that path.

### Edge cases

- A shared object that Python and Rust both keep for a time: the plan
  states which one is the source of truth, and a test compares them.
- A binding crate that needs a host type in a signature: the engine crates
  do not change; the binding crate converts.
- A WebAssembly build of the engine: it must still build with the common
  crate (no host-only dependency, for example threads, in the common crate
  without a feature).

## Requirements

### Functional requirements

- **FR-001** (story 1): The workspace MUST have one common crate with no
  Python and no WebAssembly dependency.
- **FR-002** (story 1): The common crate MUST define each shared object
  once: bounding box, rigid transform, structured grid, tetrahedral mesh,
  observations (value, gradient, normal, tangent, interface, inequality),
  the model recipe, and the error and report types (spec 014 defines the
  tetrahedral mesh). [NEEDS CLARIFICATION:
  is the model recipe a type of the common crate, or of the model core?
  Geoviewer needs to read it, so the recommendation is the common crate.]
- **FR-003** (story 1): The solver crate and the model core MUST use the
  common objects. The plans of specs 010 and 011 MUST NOT define a
  second grid or mesh.
- **FR-004** (story 2): The engine crates MUST build with no Python and no
  PyO3 dependency. Bindings MUST be in separate crates.
- **FR-005** (story 2): The model core MUST have a public Rust API to read
  a recipe, build, update (stale features only) and evaluate, with no
  global state, so that two models can live in one process.
- **FR-006** (story 2): The workspace MUST have an example Rust program
  that builds and evaluates a model from a recipe file.
- **FR-007** (story 3): A Python-defined feature MUST be callable from the
  engine through one callback interface. Every other model call MUST go
  through the recipe and the engine API. [NEEDS CLARIFICATION: how is a
  Python-defined feature handled when geoviewer has no Python? The
  recommendation is: the engine rejects it with a clear error when no
  callback is set.]
- **FR-008** (story 3): The Python modelling code that a native stage
  replaces MUST be removed one stage after the gate of spec 008 passes
  (ROADMAP Stage 5), and the plan MUST list each removal with an owner
  spec.
- **FR-009**: The Python `loop_common` objects that have a Rust definition
  MUST become thin views of it or be removed. The plan MUST say which for
  each object. [NEEDS CLARIFICATION: does `loop_common` stay a separate
  Python package, or is it folded into the facade? It is a public
  package, so removal needs the decision of the maintainer.]
- **FR-010**: The public `GeologicalModel` API MUST NOT change in 1.x
  (constitution). Changes that break it wait for 2.0.
- **FR-011**: The workspace MUST have one root `Cargo.toml` with the
  engine and binding crates as members, and one version and release rule
  for them. [NEEDS CLARIFICATION: release-please uses per-package paths.
  Is the Rust workspace released as one unit or one release for each
  crate?]
- **FR-012**: The WebAssembly build of the solver MUST still build and
  pass its present test after the split.
- **FR-013** (stories 1 and 2): The common crate MUST define the constraint
  kinds that link the model to an interpolator. There are two groups:
  - Point constraints, as typed data on points: value, gradient (with and
    without the norm), normal, tangent, interface (pair), value inequality
    and pair inequality.
  - Support constraints, which act on the whole support and not on a data
    point. Each uses evaluators (FR-018):
    - (a) Fixed values: the field equals a reference field, multiplied by a
      scale factor, inside a region (a fault splay).
    - (b) Direction constraints over the whole support, from a vector
      field: the gradient is orthogonal to the vector, or the gradient
      has the direction and the norm that the vector gives. A fold gives
      three vector fields (fold axis, fold direction, and the dip isogon
      direction, the X direction of the finite strain). The constraints
      are: gradient orthogonal to the fold axis, gradient orthogonal to
      the fold direction, and a norm and direction constraint from the
      dip isogon field.
    - (c) Directional regularisation: the regulariser is projected onto
      directions that a vector field gives, so that it does not smooth out
      the fold.
- **FR-014** (stories 1 and 2): All interpolation methods MUST implement one
  interpolator interface: add constraints of these kinds, set method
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
  a scalar field, a vector field and a region, each evaluated at a batch of
  points in world coordinates. A method asks a vector field for its values
  at the points of its own support (the nodes of a mesh, for example). A support constraint uses them. The model
  gives the evaluators (built features, fold frames, region rules). The
  method chooses where to evaluate them (its own nodes, elements or
  quadrature points), and converts coordinates with the common transform.
  A non-finite reference value MUST drop that location, and the solve
  report MUST count the dropped locations by constraint.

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
- **SC-006**: A test interpolator implements the interface of FR-014.
  It passes a golden build case of spec 008. The model crate has 0 lines
  changed.

## Out of scope

- New interpolation methods, and the engine stages themselves (specs 009 to
  011).
- Native regions and inequality features, and native intrusions. They need
  their own specs after 011 (ROADMAP Stage 5, Stage 6).
- The viewer and its protocol (spec 006 and geoviewer).
- The API break of 2.0 (read-only builders).

## Clarifications

- **C-001 Order.** The common crate changes the plans of specs 009 to 011.
  **Open** [NEEDS CLARIFICATION: build 013 before 009 (the recommendation:
  the crates have 2 members today and the grid move is cheap now), or after 009
  and move the objects at the start of 010?]
- **C-002 Name and location.** [NEEDS CLARIFICATION: crate name
  (`loop-common-core`?) and path (`packages/loop_common_core`?).]
- **C-003 Retire scope.** [NEEDS CLARIFICATION: which Python modules are
  kept as the facade at the end? The plan lists them after a count of the
  modules in `LoopStructural/modelling` and `packages/loop_interpolation`.]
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
