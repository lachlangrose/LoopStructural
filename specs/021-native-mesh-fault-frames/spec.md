# Feature spec: Build PLI and P2 fault frames in the Rust engine

**Feature**: `021-native-mesh-fault-frames` | **Created**: 2026-12-10 | **Status**: Draft

**Input**: The step after spec 019 and before step 5 (faulted fault) of the
Rust-only modelling workflow (ROADMAP decision of 2026-12-09). The engine builds
the frame of a fault with the PLI and P2 tetrahedral mesh methods of specs 014
and 015, for the same fault cases that spec 019 builds with FDI.

<!--
A spec says WHAT the user needs and WHY. It does not say HOW.
Write in ASD-STE100 Simplified Technical English.
-->

## Context

These facts are from the branch `feat/019-native-fault`.

- The engine makes the instructions of an FDI fault frame and builds it (spec
  019). A fault with the method PLI or P2 gives an error that names the fault
  and the method (spec 019, FR-003).
- The engine builds foliations with FDI, PLI and P2 (spec 017). A PLI or P2
  foliation can have FDI faults (spec 019, FR-004).
- The support of an FDI fault frame is a grid around the fault: the fault
  geometry with the `fault_buffer`, inside the model box with the
  `fault_bounding_box_buffer`. The three coordinates use one support.
- The orthogonality rows of a fault frame come from the gradient of the
  reference coordinate at sample points: each `step`-th cell centre of the
  grid. The engine gives them to the solve as tangent rows. The trace and dip
  anisotropy rows use a constant direction at each cell centre.
- The mesh methods of spec 015 have a gradient orthogonal constraint, with the
  sample rules `centroid` and `gauss4`. The fold jobs of a mesh use it. The
  fault instructions reject the setting `orthogonal_sample_rule`.
- The fault kernel (spec 007) holds the three coordinates of a fault as grid
  fields. It restores points, applies the displacement and gives gradients with
  these grid fields only. The engine has a separate mesh field for PLI and P2
  foliations.
- The solved fields file can hold a field on a grid, on a tetrahedral mesh and
  on a quadratic mesh.
- Python builds a fault frame on a mesh: the three coordinates share one mesh
  on the box of the fault. The orthogonality constraint samples each `step`-th
  element at its barycentre, or with the sample rule if one is given.
- The Python native build rejects a fault on a mesh ("fault support"). Thus the
  Python native jobs, which are the references of spec 019, do not exist for a
  mesh fault. A reference must come from the Python solve on the Python path.
- No golden case has a PLI or P2 fault. All the fault cases of spec 019 use FDI.
- Spec 015 SC-004 (the PLI solve takes at most 25 % of the Python PLI time) is
  not met. The measured ratio is 0.718, with a change request open (spec 015,
  measurements).
- The fault instructions copy the settings checks of the foliation
  instructions: the table of settings that are not supported, the check of the
  solver name, the check of the weights, the default tolerance from the largest
  side of the model box, and the chain of `max_iter`, `tol`, `rtol` and `atol`.
  The two copies already differ. A foliation rejects `cgw` for FDI and `ipw`
  for a mesh, and checks `nelements` and `buffer`. A fault rejects
  `orthogonal_sample_rule`, and always sets `max_iter`.
- Words used in this spec, with those of specs 016 to 020:
  - **mesh fault frame**: a fault frame that the method PLI or P2 solves.
  - **mesh fault**: a fault with a mesh fault frame.
  - **mesh method**: PLI or P2.
  - **mixed model**: a model where a fault and a feature that it acts on use
    different methods.

## Decisions before this spec

- Spec 019 solves FDI fault frames only. PLI and P2 fault frames are this spec,
  before step 5 (ROADMAP decision of 2026-12-09).
- The faults of a feature and the cuts of a fault come from the history (spec
  020). The engine reads recipe version 3 only.
- The differences from Python of spec 019 FR-002 apply to all methods.
- A failed build undoes all pending edits (spec 017).
- The accuracy and the speed of the mesh methods belong to specs 014 and 015.
  This spec tests the fault instructions and the build.

## User and ownership

This spec serves a Rust application that links the engine.

The engine owns the instructions of a mesh fault frame, the update, the
displacement query and the save of the solved fields. The interpolation methods
own the solve. The common core owns the mesh.

## User scenarios and tests

### User story 1: Build a fault with a PLI or P2 frame (priority: P1)

A user loads a recipe with a fault that has the method PLI or P2. The engine
makes the instructions, builds the frame and the faulted foliations, and gives
values and unit ids.

**Why this priority**: a user who models on a mesh cannot use a fault today.

**Independent test**: for the reference cases of SC-001, compare the
instructions and the values with those of Python.

**Acceptance scenarios**:

1. **Given** a fault with the method PLI, **when** the engine makes its
   instructions, **then** it makes three mesh jobs on one mesh around the fault,
   with the data rows, the orthogonality constraints and the solve order of
   Python.
2. **Given** a fault with the method P2, **when** the instructions are made,
   **then** the same applies with a quadratic mesh.
3. **Given** a fault with a mesh method, **when** the user reads its
   instructions, **then** no solve runs.
4. **Given** a mesh fault that acts on a foliation, **when** the model is
   updated, **then** the fault is built first, and the foliation uses the data
   that the mesh fault frame restores.
5. **Given** a built model with a mesh fault, **when** the user asks for values,
   gradients and unit ids, **then** the engine gives them with no Python.
6. **Given** a fault with a method that the engine cannot use for a fault frame
   (for example P2Fold), **when** its instructions are made, **then** an error
   names the fault and the method.

### User story 2: Mix methods (priority: P1)

A user builds a model where a fault and the features that it acts on use
different methods.

**Why this priority**: a fine mesh for a fault and a coarse grid for a
foliation is a usual choice, and Python permits it.

**Independent test**: one case for each pair of a fault method and a foliation
method.

**Acceptance scenarios**:

1. **Given** a PLI or P2 fault that acts on an FDI, PLI or P2 foliation, **when**
   the model is updated, **then** the foliation is built.
2. **Given** a foliation with an FDI fault and a mesh fault, **when** it is
   built, **then** the faults apply in the restore order of spec 020.
3. **Given** a mesh fault that an unconformity cuts, **when** the model is
   updated, **then** the fault acts only where the cut keeps it.
4. **Given** a faulted foliation with mesh faults, **when** it is a base or is
   cut (spec 018), **then** the cut reads the surface with the faults applied.

### User story 3: Edit and update (priority: P1)

A user edits a built model with mesh faults. The update solves only what the
edit affects.

**Why this priority**: it is the reason to hold a model in memory.

**Independent test**: in a model with a mesh fault, a faulted foliation and an
unfaulted foliation, edit each part and check the update report.

**Acceptance scenarios**:

1. **Given** a built model, **when** a data value or a setting of a mesh fault
   changes, **then** the update solves the fault and the features that it acts
   on, and no other feature.
2. **Given** a built model, **when** the method of a fault changes from FDI to
   PLI or P2, or back, **then** the update solves the fault frame and the
   features that the fault acts on.
3. **Given** a built model, **when** the displacement, the profile or the steps
   of a mesh fault change, **then** the update does not solve the fault frame.
4. **Given** a mesh fault frame solve that fails, **when** the model is updated,
   **then** all pending edits are undone, and the error names the fault and the
   coordinate.

### User story 4: The same settings checks for faults and foliations (priority: P2)

A user gives the same solver and weight settings to a fault and to a foliation.

**Why this priority**: two copies of the checks already differ. A user cannot
know which settings a fault accepts.

**Independent test**: one table of settings, each given to a fault and to a
foliation of the same method.

**Acceptance scenarios**:

1. **Given** a fault and a foliation with the same method and the same shared
   setting, **when** their instructions are made, **then** both accept it or
   both give the same error, with the name and the value of the setting.
2. **Given** a fault and a foliation with the same method and the same solver
   settings, **when** their instructions are made, **then** the solve settings
   (`max_iter`, `tol`, `rtol`, `atol`) and their warnings are the same.

### User story 5: Save and load (priority: P2)

A user saves a built model with mesh faults and loads it again without a solve.

**Why this priority**: a user can solve again until this works.

**Independent test**: save, load and compare.

**Acceptance scenarios**:

1. **Given** a built model with a PLI fault and a P2 fault, **when** it is saved
   with its solved fields and loaded, **then** it is not solved again, and gives
   the same values, unit ids and displacements.

### User story 6: Ask for the displacement of a mesh fault (priority: P3)

**Why this priority**: it is a query on a model that already builds.

**Independent test**: compare with a case of known throw.

**Acceptance scenarios**:

1. **Given** a built model with mesh faults, **when** the user asks for the
   displacement at points, **then** the engine gives it as in spec 019 FR-011.

### Edge cases

- A point outside the mesh of a fault: the fault frame has no value there, and
  the fault does not move the point, as for an FDI fault outside its grid.
- A point on a face or an edge of the mesh: the value is the value of one of
  the tetrahedra that share it. The result does not depend on the thread count
  (SC-016).
- A coordinate of a mesh fault frame with no data: the same rule as spec 019.
  It has the values of Python. Where Python makes coordinate 2 a cross product,
  the engine makes a zero field.
- A fault with too little data to find its geometry: as spec 019, the engine
  builds from the raw data only, on a mesh of the model box with the buffer, and
  the report has a warning that names the fault.
- A fault with trace or dip anisotropy above 0 and a mesh method: the anisotropy
  constraints apply on the mesh.
- A recipe that gives a different method for each coordinate of a fault: an
  error names the fault.
- A setting that only a mesh method uses (for example `cgw`) on an FDI fault,
  or a setting that only FDI uses on a mesh fault: the same error as for a
  foliation of that method.

## Requirements

### Functional requirements

- **FR-001** (story 1): The engine MUST make the instructions of a fault frame
  with the method PLI or P2 from the recipe and its data, with no part from the
  caller. The instructions include the mesh, the data rows, the orthogonality
  and anisotropy constraints and the solve order.
- **FR-002** (story 1): The mesh of a fault frame MUST cover the same box as the
  support of the FDI frame of the same fault (spec 019): the fault geometry with
  the `fault_buffer`, inside the model box with the `fault_bounding_box_buffer`.
  The three coordinates MUST use one mesh. The number of elements MUST come from
  `nelements`, as in Python.
- **FR-003** (story 1): The orthogonality constraints between the three
  coordinates MUST agree with Python on a mesh: the same pairs, weights (`w1`,
  `w2`, `w3`) and sample points (each `step`-th element).
  A PLI or P2 fault frame MUST accept `orthogonal_sample_rule` (`centroid` or
  `gauss4`) and apply it as Python does. An FDI fault frame MUST refuse it with
  an error that names the setting.
- **FR-004** (story 1): The instructions MUST agree with Python, except for the
  differences of spec 019 FR-002. A further difference MUST be accepted by the
  maintainer and added to that list.
- **FR-005** (story 1): Fault frames MUST support the methods FDI, PLI and P2.
  Each other method MUST give an error that names the fault and the method.
  One method applies to all three coordinates. This changes spec 019 FR-003.
  The test of spec 019 US1 scenario 5 (a PLI or P2 fault frame gives an error)
  changes to the case of US1 scenario 6 of this spec (P2Fold).
- **FR-006** (story 1): The engine MUST restore points, apply the displacement
  and give gradients through a mesh fault frame with the values that the mesh
  method gives in its elements, as Python does.
- **FR-007** (story 2): A fault of each method MUST act on a foliation of each
  method (FDI, PLI and P2).
- **FR-008** (story 2): A mesh fault MUST support the cases of spec 019 for
  FDI faults: independent faults, cut faults, faulted bases and cuts, cubic
  profiles, trace and dip anisotropy, and geometry updates. A fault with a
  stated link to another fault stays blocked (spec 019 FR-008).
- **FR-009** (story 3): An update MUST solve only the features that the pending
  edits affect with a new solve (spec 016). An edit of the method of a fault
  MUST solve the fault frame and the features that the fault acts on. The edits
  of spec 019 FR-015 MUST keep their smallest necessary solve.
- **FR-010** (story 4): A fault and a foliation with the same method MUST get
  the same check of each shared setting: the same list of settings that are not
  supported, the same check of the solver name, the same check of each weight
  and of `tol`, and the same error text. They MUST get the same default `tol`,
  `max_iter`, `rtol` and `atol`, and the same warnings. A setting that only a
  fault has (`w1`, `w2`, `w3`, `step`, `orthogonal_sample_rule`, the
  anisotropy) keeps its own check.
- **FR-011** (story 4): Where the two checks of today give a different result
  for the same setting, the foliation rule MUST apply to faults too. The known
  differences are these: the fault check always sets `max_iter`; the foliation
  check rejects `cgw` for FDI and `ipw` for a mesh; the foliation check checks
  `nelements` and `buffer`. The plan MUST list each case and its result after
  this spec. A result of a foliation MUST NOT change. A fault golden result
  that changes because of this rule MUST be listed and checked again against
  Python.
- **FR-012** (story 5): The engine MUST save and read the solved fields of mesh
  fault frames, for PLI and P2. A load MUST NOT solve.
- **FR-013** (story 6): The displacement query of spec 019 FR-011 MUST work for
  mesh faults.
- **FR-014** (story 1): The Rust path MUST NOT need Python.
- **FR-015** (story 1): The engine MUST report the time of the build of each
  fault frame coordinate, so that the speed of a mesh fault frame can be
  measured. This spec has no speed gate. The build of the SC-001 cases
  MUST be measured for FDI, PLI, P2 and Python. The numbers MUST be recorded in
  the measurements of this spec (`measurements.md` in the spec folder).
- **FR-016** (story 2): A foliation MUST accept faults of different methods.
  The restore order MUST be that of spec 020.
- **FR-017** (story 1): The mesh frame instructions MUST NOT depend on the
  fault geometry. These instructions are the support, the orthogonality rows
  and the solve order of the three coordinates. The fault supplies only the
  box: the fault box with its buffers. Spec 025 reuses these instructions for
  PLI and P2 fold frames.

## Success criteria

- **SC-001**: For the reference cases, the instructions of each mesh fault frame
  are equal to those of Python ("equal" as in SC-001 of spec 019), except for the
  differences of spec 019 FR-002. "Equal" includes the mesh (node count, element
  count and node positions within 1e-12 times the largest side of the model
  box), the data rows, the orthogonality sample points and weights, and the
  solve order. The reference cases are `an_fault_throw`, `an_fault_tip`,
  `ex_fault_1_fault_only` and `ex_basic_7_fault_parameters_a`, each with the
  fault method set to PLI and to P2 (8 cases). New references come from the
  full Python solve. A case that Python cannot build has a stated expected
  result in place of a Python reference, and the measurements list it.
- **SC-002**: For the reference cases, each value of each solved frame
  coordinate at the cell centres of a (20, 20, 10) grid in the fault box differs
  from Python by at most 1e-3 times the range of that coordinate.
  This is a new tolerance of this spec.
- **SC-003**: The reference cases with a foliation are `an_fault_throw`,
  `an_fault_tip` and `ex_basic_7_fault_parameters_a`, each as PLI and as P2 (6
  cases). For these cases, 100 % of the unit ids agree with Python. This
  applies to the points that are farther than 1e-3 times the largest side of
  the model box from a unit boundary, a cut or a fault.
- **SC-004**: For the reference cases, each solved displacement differs from
  Python by at most 1e-3 times the fault displacement. This applies to the
  points that are farther than 1e-3 times the largest side of the model box
  from a fault surface. This is the tolerance of spec 019 SC-010.
- **SC-005**: The 9 pairs of a fault method and a foliation method (FDI, PLI,
  P2 each) have 1 test each. In each test, flat layers and 1 vertical fault give
  values on the 2 sides that differ by the throw, within 1e-2 times the throw,
  at equal z away from the fault surface.
- **SC-006**: A foliation with 1 FDI fault and 1 PLI fault has at least 1 test
  of the order of the faults with a stated expected result.
- **SC-007**: Each of these cases has 1 test with a stated expected result: a
  mesh fault with a cut, a mesh fault with anisotropy, a mesh fault with a
  geometry update, a faulted base with a mesh fault (US2 scenario 4), a mesh
  fault with a cubic profile, independent mesh faults, and a linked mesh fault
  that stays blocked.
- **SC-008**: In a model with 1 mesh fault, 1 faulted foliation and 1 unfaulted
  foliation, an edit of the fault data gives 2 solved features, an edit of the
  fault method gives 2, an edit of the displacement gives 1, and an edit of the
  unfaulted foliation gives 1.
- **SC-009**: For 1 model with a PLI fault and a P2 fault, save and load give 0
  solves, identical unit ids, and each value and displacement within 1e-8 times
  the largest side of the model box.
- **SC-010**: For each shared setting of FR-010, 1 test gives the same setting
  to a fault and to a foliation, for each of the 3 methods. 100 % of the tests
  give the same result: accepted with the same solve settings, or the same
  error.
- **SC-011**: All golden tests of foliations in specs 017, 018 and 019 pass
  with no change of their references. Each fault golden result that changes
  because of FR-011 is listed and checked again against Python.
- **SC-012**: The sample rule `gauss4` has 1 test on a PLI fault frame and 1
  test on a P2 fault frame, against a Python reference or a stated expected
  result. 1 test shows that an FDI fault frame refuses
  `orthogonal_sample_rule` with an error that names the setting.
- **SC-013**: 1 test builds `an_fault_throw` with the fault method PLI from the
  recipe to values with no Python.
- **SC-014**: The update report gives a build time for each of the 3
  coordinates of a fault frame. The measurements of this spec record the times
  of the 8 reference cases for FDI, PLI, P2 and Python.
- **SC-015**: 1 test makes a mesh fault frame solve fail. The update undoes all
  pending edits, and the error names the fault and the coordinate.
- **SC-016**: 1 test evaluates points on a face and on an edge of a fault mesh.
  Each value is the value of one of the tetrahedra that share the point, and
  the values are identical with 1 thread and with more threads.
- **SC-017**: 1 test makes the mesh frame instructions for 2 faults with
  different geometry and the same fault box. The support, the orthogonality
  rows and the solve order are the same.

## Risks

- No golden case has a mesh fault. The references are new, from the Python path.
  They do not use the Python native jobs. A defect in the Python mesh fault path
  becomes a defect of the reference.
- Python may fail to build a P2 fault frame for a reference case, or build it
  with no gradient at some points. The rule of spec 019 applies: keep the
  tolerances, measure, and ask the maintainer. A case that Python cannot build
  gets a stated expected result in place of a Python reference, and the
  measurements list it.
- A PLI field has a constant gradient in each element. The restore of a point
  near an element face can differ more from Python than on a grid. Thus the
  criteria SC-003 and SC-004 can fail at such points. The rule of spec 019
  applies: keep the tolerances, measure, and ask the maintainer.
- The merge of the two settings checks can change a fault golden result
  (FR-011). SC-011 detects this.
- Three mesh solves for each fault, with the speed of spec 015 SC-004, can make a
  model with many faults slower than with FDI.

## Out of scope

- A different method for each coordinate of one fault frame.
- Faulted faults, abutting faults, splays and domain faults (specs 022 to 024
  and later).
- Folds and fold frames on a mesh. These are spec 025, which reuses the mesh
  frame instructions of this spec (FR-017).
- A mesh from a generator (TetGen) as the support of a fault frame. The mesh is
  the mesh of spec 014 on the fault box.
- The speed of the mesh methods (spec 015).
- A change of the recipe format or of the Python `GeologicalModel`.
- A Python object over the engine, a command line, surfaces and block model
  export.

## Dependencies

- Spec 019 (FDI fault frames, the fault instructions, the displacement query,
  the fault edits and the solved fields).
- Spec 020 (the history gives the faults of a feature and the cuts of a fault).
- Specs 014 and 015 (the mesh and the PLI and P2 methods, with the gradient
  orthogonal constraint and its sample rules).
- Spec 018 (cut faults and faulted bases).

This spec changes other documents (cascade):

- Spec 019: FR-003, US1 scenario 5 and Out of scope. PLI and P2 fault frames
  no longer give an error.
- ROADMAP step 4: the line "Not built: PLI and P2 fault frames".

The next specs (022 faulted fault, 023 abutting fault, 024 splay) build on the
mesh fault frames of this spec. Spec 025 (fold) reuses the mesh frame
instructions of this spec for PLI and P2 fold frames.

Note for the plan: the fault path and the foliation path of the settings checks
can be one path before the mesh case is added (FR-010, FR-011).

## Clarifications

### Session 2026-12-10 (gap mode)

- 2026-12-10: Q: Does a mesh fault frame accept `orthogonal_sample_rule`? A: Yes for PLI and P2, as Python does. FDI refuses it with an error (FR-003).
- 2026-12-10: Q: Does this spec have a speed target for mesh fault frames? A: No gate. Measure FDI, PLI, P2 and Python on the SC-001 cases and record the numbers, because spec 015 SC-004 is not met (FR-015).
- 2026-12-10: Q: Which cases are the reference cases? A: The 4 cases `an_fault_throw`, `an_fault_tip`, `ex_fault_1_fault_only` and `ex_basic_7_fault_parameters_a`, each as PLI and as P2, with new Python references (SC-001).
- 2026-12-10: Q: What tolerance applies to solved mesh frames? A: 1e-3 of the range of each coordinate. This is a new tolerance of this spec. Spec 019 SC-010 is 1e-3 of the fault displacement, and SC-004 uses it (SC-002).

### Session 2026-12-10 (review)

- 2026-12-10: Q: Is the SC-002 tolerance the tolerance of spec 019 SC-010? A: No. Keep 1e-3 of the range of each frame coordinate as a new tolerance of this spec. SC-004 matches spec 019 SC-010 (SC-002, SC-004).
- 2026-12-10: Q: Do the mesh frame instructions depend on the fault geometry? A: No. The support, the orthogonality rows and the solve order are generic. The fault supplies only the box. Spec 025 reuses them for PLI and P2 fold frames (FR-017, SC-017).
- 2026-12-10: Q: Which rule wins when the fault and foliation settings checks differ? A: The foliation rule, for each known difference. Foliation results do not change. A fault golden result that changes is listed and checked again against Python (FR-011, SC-011).
- 2026-12-10: Q: What if Python cannot build a P2 fault frame, or unit ids or displacements fail near element faces? A: Use the rule of spec 019. Keep the tolerances, measure, and ask the maintainer. A case that Python cannot build gets a stated expected result and is listed (SC-001, Risks).

### Cascade from spec 035 (2026-12-21)

- Spec 035 makes separate direction and distance fields the default model of
  frame coordinates 1 and 2 in the engine. Since then, the Python agreement
  of the mesh fault frames (FR-004, and the fault golden results of SC-011)
  applies with the old-model setting of spec 035 (its FR-015 and FR-017). With the default, frame coordinates 1 and 2
  differ from Python by design. This spec is built. It gets no new task.
  Spec 035 has the tasks.
