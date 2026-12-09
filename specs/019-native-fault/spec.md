# Feature spec: Build faults in the Rust engine

**Feature**: `019-native-fault` | **Created**: 2026-12-09 | **Status**: Draft

**Input**: Step 4 of the Rust-only modelling workflow: one fault, its frame, its
displacement and the features that it acts on, including several faults that do
not touch each other, with no Python.

<!--
A spec says WHAT the user needs and WHY. It does not say HOW.
Write in ASD-STE100 Simplified Technical English.
-->

## Context

These facts are from the branch of pull request 16 (spec 017).

- The engine records faults and their relationships, and reports what an edit
  affects (spec 016).
- The engine can evaluate a model with faults and can solve a fault frame job
  that a caller supplies. It makes no fault instructions. It blocks each
  foliation that has a fault.
- Python makes the fault setup today: the geometry that the recipe does not
  give (normal, slip vector, centre and axes), the data rows of the three frame
  coordinates, the support, the orthogonality rows and the solve order.
- The engine has no solve for a cubic displacement profile with constraints,
  which a drag fold needs.
- The Python native build does not support fault trace or dip anisotropy.
- Words used in this spec, with those of specs 016 to 018:
  - **fault frame**: the three solved coordinates of a fault.
  - **independent faults**: faults with no stated link between them: no
    "acts on", no abut and no splay. The engine makes no geometric check.

## Decisions before this spec

- A relationship comes only from an explicit statement (spec 016).
- A fault acts on a feature only when the recipe or an edit says so.
- A failed build undoes all pending edits (spec 017).

## User and ownership

This spec serves a Rust application that links the engine.

The engine owns the fault instructions, the update and the displacement query.
The interpolation methods own the solve.

## User scenarios and tests

### User story 1: Build a fault and the foliations that it acts on (priority: P1)

A user loads a recipe with a fault. The engine finds the geometry that the
recipe does not give, makes the instructions, builds the frame and the faulted
foliations, and gives values and unit ids.

**Why this priority**: it is the first faulted model with no Python.

**Independent test**: for the golden cases of the success criteria, compare the
instructions and the unit ids.

**Acceptance scenarios**:

1. **Given** a recipe with a fault that has only data and a displacement,
   **when** the engine makes its instructions, **then** the geometry and the
   data rows are equal to those of Python, except for the listed differences.
2. **Given** a recipe with explicit fault geometry, **when** the instructions
   are made, **then** they use it.
3. **Given** a fault that acts on a foliation, **when** the model is updated,
   **then** the fault is built first, and the foliation uses the restored data.
4. **Given** a faulted foliation of method FDI, PLI or P2, **when** the model is
   updated, **then** it is built.
5. **Given** a fault with method PLI or P2, **when** its instructions are made,
   **then** an error names the fault and the method.
6. **Given** a fault, **when** the user reads its instructions, **then** no
   solve runs.

### User story 2: Edit and update (priority: P1)

A user edits a built model. The update solves only what the edit affects.

**Why this priority**: it is the reason to hold a model in memory.

**Independent test**: in a model with a faulted and an unfaulted foliation, edit
each part and check the update report.

**Acceptance scenarios**:

1. **Given** a built model, **when** a data value or a setting of a fault
   changes, **then** the update solves the fault and the features that it acts
   on, and no other feature.
2. **Given** a built model, **when** a data value of a faulted foliation
   changes, **then** the update solves that foliation only.
3. **Given** a built model, **when** a fault is added to or removed from a
   foliation, **then** that foliation is solved again.

### User story 3: Several independent faults, and cut faults (priority: P2)

A user builds a model with several independent faults, and with faults that an
unconformity cuts.

**Why this priority**: real models have more than one fault.

**Independent test**: build `ex_advanced_1_map_with_faults` and
`ex_basic_6_unconformities_and_faults`.

**Acceptance scenarios**:

1. **Given** a foliation with several independent faults, **when** it is built,
   **then** the faults apply in the order that Python uses for the same recipe.
2. **Given** a fault with a cut, **when** the model is updated, **then** the
   fault acts only where the cut keeps it.
3. **Given** a change of the surface that cuts a fault, **when** the model is
   updated, **then** the features that the fault acts on are solved again
   (spec 016).
4. **Given** a model where a fault has a stated link to another fault, **when**
   it is updated, **then** the linked faults and the features that depend on
   them are reported as blocked, and the rest is built.

### User story 4: Optional fault controls (priority: P2)

A user sets a cubic (drag) displacement profile, trace or dip anisotropy, or
geometry updates.

**Why this priority**: they change the shape of a fault that already builds.

**Independent test**: one case for each control.

**Acceptance scenarios**:

1. **Given** a fault with a cubic profile that has constraints, **when** the
   model is built, **then** the profile satisfies them and the displacement
   agrees with Python.
2. **Given** a fault with anisotropy above 0, **when** its instructions are
   made, **then** they hold the anisotropy rows.
3. **Given** a recipe with geometry updates, **when** the model is built,
   **then** the engine applies them in their order.

### User story 5: Save and load (priority: P2)

**Why this priority**: a user can solve again until this works.

**Independent test**: save, load and compare.

**Acceptance scenarios**:

1. **Given** a built model with faults, **when** it is saved with its solved
   fields and loaded, **then** it is not solved again, and gives the same
   values, unit ids and displacements.

### User story 6: Ask for the fault displacement (priority: P3)

**Why this priority**: it is a query on a model that already builds.

**Independent test**: compare with a case of known throw.

**Acceptance scenarios**:

1. **Given** a built model with faults, **when** the user asks for the
   displacement at points, **then** the engine gives it.

### Edge cases

- A fault with zero displacement moves nothing, as in Python.
- A fault with too little data to find its geometry, and no explicit geometry:
  an error names the fault and the missing item.
- A coordinate of the frame with no data: the engine does what Python does.
- A point where no fault acts has displacement zero.
- A fault frame solve that fails: all pending edits are undone, and the error
  names the fault and the coordinate.
- A fault that acts on no feature is built and evaluated.

## Requirements

### Functional requirements

- **FR-001** (story 1): The engine MUST make the instructions of a fault frame
  from the recipe and its data, with no part from the caller. This includes the
  geometry that the recipe does not give, the support, the data rows, the
  orthogonality rows and the solve order.
- **FR-002** (story 1): The instructions MUST agree with Python, except for
  these differences:
  1. The trace and dip anisotropy default is 0.0 in all cases, also after a
     geometry update. Python uses 1.0 after a geometry change.
  2. The fallback normal row of the fault surface coordinate has the length
     2 / minor axis, as the data rows have. Python uses 0.5 / minor axis.

  A further difference MUST be accepted by the maintainer and added to this
  list.
- **FR-003** (story 1): Fault frames MUST support the method FDI. PLI and P2
  fault frames MUST give an error.
- **FR-004** (story 1): The engine MUST restore the data of a faulted foliation
  and build it, for FDI, PLI and P2.
- **FR-005** (story 1): A setting that the engine cannot build MUST give an
  error that names it.
- **FR-006** (story 2): An update MUST solve only the features that the pending
  edits affect with a new solve (spec 016).
- **FR-007** (story 3): The engine MUST build independent faults, and faults
  with a cut.
- **FR-008** (story 3): A fault with a stated link to another fault MUST be
  reported as blocked, with each feature that depends on it.
- **FR-009** (story 4): The engine MUST support cubic profiles with
  constraints, trace and dip anisotropy, and geometry updates.
- **FR-010** (story 5): The engine MUST save and read the solved fields of a
  model with faults.
- **FR-011** (story 6): The engine MUST give the fault displacement at points.
- **FR-012** (story 1): The Rust path MUST NOT need Python.

## Success criteria

- **SC-001**: For `an_fault_throw`, `an_fault_tip`, `ex_fault_1_fault_only`,
  `ex_fault_1_faulted_intrusion`, `ex_fault_3_default_displacement`,
  `ex_fault_3_drag_displacement`, `ex_fault_4_minor_axis_3`,
  `ex_fault_4_minor_axis_6`, `ex_advanced_1_map_with_faults`,
  `ex_basic_6_unconformities_and_faults` and `ex_basic_7_fault_parameters_a` to
  `d`, the instructions are equal to those of Python ("equal" as in SC-001 of
  spec 017), except for the differences of FR-002.
- **SC-002**: For `an_fault_throw` and `ex_basic_6_unconformities_and_faults`,
  100 % of the unit ids agree with the stored reference ids, for the reference
  points that are farther than 1e-3 times the largest box side from a unit
  boundary, a cut or a fault.
- **SC-003**: In a model with 1 faulted foliation and 1 unfaulted foliation, an
  edit of the fault gives 2 solved features, and an edit of the unfaulted
  foliation gives 1.
- **SC-004**: Anisotropy and geometry updates have at least 1 test each with a
  stated expected result, because no golden case uses them.
- **SC-005**: For 1 faulted model, save and load give 0 solves, identical unit
  ids, and each value and displacement within 1e-8 times the largest box side.
  Python loads the saved model.

## Risks

- The two differences of FR-002 can move unit ids from the stored references. A
  case where SC-002 fails for this reason needs a decision of the maintainer.
- Past golden gates failed on some faulted models between the native solver and
  the Python solver (specs 010 and 011). SC-002 can show the same.
- Python gives no gradient at some points of two of the SC-001 cases (a known
  defect recorded for spec 008).
- Cubic profile solving is new in Rust.
- The behaviour of zero displacement and of a coordinate with no data comes
  from a read of the Python code. No run has confirmed it.

## Out of scope

- PLI and P2 fault frames. The next spec.
- Faulted faults, abutting faults, splays and domain faults. Later specs.
- Folds.
- A change of the recipe format or of the Python `GeologicalModel`.
- A Python object over the engine, a command line, surfaces, block model export
  and intrusions.

## Dependencies

Spec 018 (unconformities), for cut faults.

## Clarifications

2026-12-09, maintainer:

- **Q** Is a fault that an unconformity cuts in scope? **A** Yes. This spec
  depends on spec 018.
- **Q** Which optional fault features are in scope? **A** Cubic (drag) profiles,
  trace and dip anisotropy, and geometry updates.
- **Q** What if the Python fault setup looks wrong? **A** Fix it in the Rust
  path. Python does not change. The spec lists each difference.
- **Q** Which methods can solve a fault frame? **A** FDI, PLI and P2.
- **Q** What is the default of the trace and dip anisotropy? **A** Always 0.0,
  also after a geometry update.
- **Q** What is the scale of the fallback normal row? **A** 2 / minor axis, as
  for the data rows.
- **Q** How is the work proved? **A** As spec 017.
- **Q** What does "faults that do not touch" mean? **A** No stated link. The
  engine makes no geometric check.
- **Q** Does the engine give fault displacement? **A** Yes.
- **Q** How is the work organised? **A** PLI and P2 fault frames move to the
  next spec. This spec is FDI faults. This changes the earlier answer on
  methods.
