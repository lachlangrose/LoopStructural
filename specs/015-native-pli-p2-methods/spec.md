# Feature spec: Native PLI and P2 interpolation methods on a tetrahedral mesh

**Feature**: `015-native-pli-p2-methods` | **Created**: 2026-12-06 | **Status**: Draft

**Input**: The solver crate `loop_interpolation_core` has one method today:
finite differences on a uniform grid. The maintainer wants the interpolation
on a tetrahedral mesh (the piecewise-linear method, PLI, with P1 elements,
and P2 with quadratic elements) in the same crate. The interpolator takes a
mesh that comes from TetGen output (spec 014) and ignores where the mesh
comes from.

<!--
A spec says WHAT the user needs and WHY. It does not say HOW.
Write in ASD-STE100 Simplified Technical English.
-->

## Context

- Spec 013 sets the boundary: the interpolation is numerics only. The model
  chooses which constraint kinds a feature gets. Each method maps them into
  its own problem. This spec adds two methods behind that boundary. They
  are the first methods after finite differences (FDI), so they test the
  boundary.
- Spec 014 defines the tetrahedral mesh object in the common crate: P1 and
  P2 elements, the element of a point, the barycentric coordinates, the
  shape functions and their gradients, and the neighbour elements. It reads
  TetGen files.
- Python today (`packages/loop_interpolation/src/loop_interpolation`):
  - `P1Interpolator` (296 lines): value, norm (gradient), gradient
    orthogonal and interface constraints. Regularisation: edge jumps (a
    jump of the gradient across a shared face, default weight 0.1, with an
    optional direction vector or function) and directional regularisation.
  - `P2Interpolator` (313 lines): the same constraints. Regularisation:
    gradient steepness and edge jumps. It also gives the second derivative
    (`evaluate_d2`).
  - The Python code has two sample rules for the tetrahedra: `centroid`
    and `gauss4`.
  - The Python fold interpolators (one for P1, one for P2) add the fold
    constraints. Spec 013 names
    them: direction constraints from a vector field and directional
    regularisation.
  - A constant-norm version of P1 exists (`ConstantNormP1Interpolator`).
- The mesh source can change. Today the mesh comes from TetGen files. The
  maintainer notes that kiridashi (`~/dev/kiridashi`) may replace TetGen and
  may give meshing inside the Rust core later. This spec does not use
  kiridashi. The methods take only the mesh object of spec 014. They do not
  know a file format or a mesh generator, so a change of the mesh source
  does not change this spec.
- Words used in this spec:
  - **PLI**: the interpolation with one value at each node of a P1 mesh
    (linear in each element).
  - **P2**: the interpolation with a value at each node and at each edge
    middle (quadratic in each element).
  - **edge jump**: the difference of the gradient of two elements that share
    a face. The regulariser reduces it.

## User scenarios and tests

### User story 1: Solve a model of constraints with PLI (priority: P1)

A user gives a mesh and the constraints of a feature (values, gradients,
normals, tangents, interfaces, inequalities). The PLI method solves for the
values at the nodes and evaluates the field and its gradient at any point.

**Why this priority**: it replaces the Python P1 solve, and it is the
first test of the method boundary of spec 013.

**Independent test**: give the same mesh and the same constraints to the
Python `P1Interpolator` and to the PLI method. Compare the two fields at
the nodes and at random points.

**Acceptance scenarios**:

1. **Given** a mesh and constraints, **when** the PLI method solves, **then**
   the field agrees with the Python P1 field within SC-001.
2. **Given** a point outside the mesh, **when** the field is evaluated,
   **then** the result is "no value" (not a number that is near).
3. **Given** a previous solution and a changed weight, **when** the method
   solves again with a warm start, **then** it uses fewer iterations than a
   start from zero.
4. **Given** a constraint kind that the method does not support, **when**
   the constraint is added, **then** the error names the kind and the
   method.
5. **Given** a solve with 3 points outside the mesh, **when** the solve
   ends, **then** the report counts 3 dropped locations for that constraint.

### User story 2: Solve with P2 (priority: P1)

A user wants a smoother field on the same mesh. The P2 method solves with
quadratic elements, regularises the gradient steepness and the edge jumps,
and gives the value, the gradient and the second derivative.

**Why this priority**: the maintainer keeps P2 (spec 014, C-002), and the
interpolation is not difficult.

**Independent test**: as for story 1, with the Python `P2Interpolator`.

**Acceptance scenarios**:

1. **Given** a P2 mesh and constraints, **when** the P2 method solves,
   **then** the field agrees with the Python P2 field within SC-002.
2. **Given** each of the two sample rules (`centroid`, `gauss4`), **when**
   the P2 method solves, **then** each agrees with the Python result for
   the same rule.
3. **Given** a P2 solution, **when** the second derivative is evaluated at
   the points of SC-002, **then** it agrees with `evaluate_d2` of Python
   within SC-002.

### User story 3: Fold direction constraints (priority: P2)

A fold gives vector fields. The mesh methods query each vector field at the
points of the mesh, add the direction constraints, and project the
regularisation onto the directions of the fields.

**Why this priority**: it is needed for folds (spec 011), but the model
side is another spec.

**Independent test**: use an analytic vector field (a fixed fold axis) and
a case of the Python fold interpolator. Compare the misfit.

**Acceptance scenarios**:

1. **Given** a vector field and a direction constraint, **when** the method
   solves, **then** the gradient of the field is orthogonal to the vector
   at the sample points to the tolerance of SC-003.
2. **Given** a fixed-value constraint with a region and a reference field,
   **when** the method solves, **then** the nodes in the region have the
   values of the reference field, times the scale factor.
3. **Given** a directional regularisation with a vector field, **when** the
   method solves, **then** the gradient jump along the field direction is
   lower than with no directional term.

### Edge cases

- A data point outside the mesh: the method drops it, and the solve report
  counts it. It is not an error.
- A data point on a face, an edge or a node: the element with the lowest
  index holds it, in each run.
- A constraint kind that the method does not support: an error that names
  the kind and the method (spec 013, FR-015).
- A non-finite value or direction: the method drops that location and
  counts it by constraint.
- A mesh in several parts that do not connect: each part has its own
  regularisation. A part with no constraint gives a warning.
- A solve that does not converge: the same warning and result rule as the
  FDI method (the last iterate).

## Requirements

### Functional requirements

- **FR-001** (story 1): The solver crate MUST have a PLI method with P1
  elements that implements the interpolator interface of spec 013
  (FR-014), on the mesh object of spec 014.
- **FR-002** (story 2): The solver crate MUST have a P2 method that
  implements the same interface, on P2 elements, with the sample rules
  `centroid` and `gauss4`.
- **FR-003** (stories 1, 2): Each method MUST map the equality constraints
  of spec 013 (value, gradient with and without the norm, normal, tangent,
  interface) into its problem, with the element of the point and the shape
  functions of the mesh.
- **FR-004** (story 3): Each method MUST support the fixed values from a
  reference field in a region, and the direction constraints from a vector
  field (spec 013). The method MUST ask the evaluators for values at the
  points of its own mesh.
- **FR-005** (stories 1, 2): The PLI method MUST regularise with the edge
  jumps. The P2 method MUST regularise with the gradient steepness and the
  edge jumps. The weights are settings of the method.
- **FR-006** (stories 1, 2): Each method MUST solve with a warm start, and
  MUST return the report type of the FDI method (iterations, warnings,
  counts of dropped locations).
- **FR-007** (stories 1, 2): Each method MUST evaluate the value and the
  gradient at a batch of points. The P2 method MUST also give the second
  derivative. A point outside the mesh MUST give "no value".
- **FR-008**: Each method MUST report the constraint kinds and the settings
  that it supports (spec 013, FR-015).
- **FR-009**: The methods MUST use only the objects of the common crate. They
  MUST NOT know a mesh file format, a mesh generator, or a geological model
  type.
- **FR-010**: The methods MUST build for WebAssembly, with no host
  dependency in the solver crate.
- **FR-011**: Before the plan sets the targets of SC-004 and SC-005, it MUST
  measure the baselines of the Python P1 and P2 solves (median of 3 runs,
  no profiler, reference computer, a stated commit).
- **FR-012**: The constant-norm iteration (spec 013, C-006) MUST be a
  setting of the interface. The PLI and P2 methods do not implement the
  iteration. Each method MUST give the error of FR-008 when the setting is
  on (C-004).
- **FR-013** (stories 1, 2): Each method MUST map the inequality constraints
  of spec 013 (value inequality, pair inequality) into its problem.
- **FR-014** (story 3): Each method MUST support the directional
  regularisation of spec 013.
- **FR-015**: The methods MUST run on all threads when the `parallel`
  feature is on, with the same result for each thread count.

## Success criteria

- **SC-001**: For 3 fixtures of mesh and constraints, the PLI field agrees
  with the Python P1 field at the nodes and at 10 000 random points to the
  same-field tolerance of spec 008: positions within 1e-8 × the box size,
  gradients within 1e-6.
- **SC-002**: The same, for the P2 method and the Python P2 field, for each
  of the 2 sample rules.
- **SC-003**: On the refolded-fold fixture, the misfit of the native fold
  solve is at most 1.1 × the misfit of the Python fold solve, for P1 and P2.
  The misfit is the RMS of the cosine of the angle between the field
  gradient and the vector, at the sample points.
- **SC-004**: The PLI solve of the claudius mesh takes at most 25 % of the
  Python P1 baseline of FR-011 (C-005). The plan checks the target against the
  baseline and MAY ask to change it.
- **SC-005**: On a mesh from a generator and on the split-grid mesh of the
  same volume, the PLI solve of the same constraints uses at most as many
  iterations on the generator mesh. The two meshes are the
  split-grid mesh of the claudius volume and a TetGen mesh of the same
  volume, with element counts within 20 % of each other. The solver stops at
  a relative residual of 1e-8. This tests the maintainer's view that
  the split-grid elements are badly conditioned (spec 014, C-004).
- **SC-006**: The crate builds for `wasm32-unknown-unknown`, and `cargo tree`
  lists 0 of `pyo3`, `numpy` and `wasm-bindgen`.
- **SC-007**: A golden build case of spec 008 runs with the FDI method and
  with the PLI method, and 0 lines of the model crate change between the two
  runs (spec 013, SC-006).
- **SC-008**: With 1 thread and with 4 threads, the PLI and P2 solves of
  one fixture give the same field to the tolerance of SC-001.

## Out of scope

- The mesh object, mesh files and the element lookup: spec 014.
- Making meshes: TetGen, and kiridashi (which may replace TetGen and mesh
  inside the Rust core later). A change of the mesh source needs no change
  here.
- The fold model: the fold frames, the three vector fields and the fold
  rotation profiles (spec 011). This spec only gives the constraints on a
  mesh.
- Direct solvers (`solver="lu"`) and the `damp` ridge term. Spec 011 found
  that `lu` is an unknown solver today.
- The constant-norm iteration (C-004).
- New methods (RBF is spec 002).

## Clarifications

- **C-001 Place.** **Answer** (maintainer, 2026-12-06): the methods are in
  the crate `loop_interpolation_core`.
- **C-002 P2.** **Answer** (maintainer, 2026-12-06): P2 is in this spec
  (spec 014, C-002).
- **C-003 Mesh source.** **Answer** (maintainer, 2026-12-06): build the
  interpolator for TetGen output and ignore kiridashi. Kiridashi may replace
  TetGen and give meshing inside the Rust core later.
- **C-004 Constant norm.** **Answer** (maintainer, 2026-12-06): the
  constant-norm iteration is not in this spec. The setting stays in the
  interface, and PLI and P2 give the unsupported-setting error (FR-012).
- **C-005 Speed target.** **Answer** (maintainer, 2026-12-06): SC-004 stays
  at 25 % of the Python P1 baseline.
- **C-006 Comparison meshes.** **Answer** (maintainer, 2026-12-06): SC-005
  uses the claudius volume, a split-grid mesh and a TetGen mesh, and a
  relative residual of 1e-8.
