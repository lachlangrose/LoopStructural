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
    "displaces", no abut and no splay. The engine makes no geometric check.

## Decisions before this spec

- A relation between two faults comes only from an explicit statement in the
  history (spec 016, kept by spec 020).
- A fault acts on each group that is earlier in the history, and an erode
  unconformity truncates each fault that is earlier in the history. An
  explicit list wins over the position (spec 020).
- This spec is built after spec 020. The engine reads recipe version 3 only.
  The test recipes are the golden recipes converted to version 3. The Python
  references come from the version 2 recipes.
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
4. **Given** a built model, **when** the displacement, the profile or the steps
   of a fault change, **then** the update solves the features that the fault acts
   on, and not the fault frame.
5. **Given** a built model, **when** the geometry updates of a fault change,
   **then** the update solves the fault frame and those features.

### User story 3: Several independent faults, and cut faults (priority: P2)

A user builds a model with several independent faults, and with faults that an
unconformity cuts.

**Why this priority**: real models have more than one fault.

**Independent test**: build `ex_advanced_1_map_with_faults` and
`ex_basic_6_unconformities_and_faults`.

**Acceptance scenarios**:

1. **Given** a foliation with several independent faults, **when** it is built,
   **then** the faults apply in the restore order of spec 020: the stated
   relations between faults, then the order of the history. For a converted
   golden recipe this is the order of Python.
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

A user saves a built faulted model and loads it again without a solve.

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
- A fault with too little data to find its geometry (no trace length and no
  major axis), and no explicit geometry: as in Python, the engine builds from
  the raw data only, and the report has a warning that names the fault.
- A coordinate of the frame with no data: it has the values of Python. Where
  Python makes coordinate 2 a cross product, the engine makes a zero field
  (difference 6 of FR-002).
- A geometry update of the strike vector has no effect, as in Python, and the
  report has a warning that names the fault.
- A fault cut by a surface that this fault moves is blocked.
- A fault with a `regions` entry, or cut by a source that is blocked or is not a
  foliation: the fault is blocked, with each feature that depends on it.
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
- **FR-002** (story 1): The instructions and the evaluation MUST agree with
  Python, except for these differences:
  1. The trace and dip anisotropy default is 0.0 in all cases, also after a
     geometry update. Python uses 1.0 after a geometry change.
  2. The fallback normal row of the fault surface coordinate has the length
     2 / minor axis, as the data rows have. Python used 0.5 / minor axis (an
     operator precedence error); Python now uses 2 / minor axis too, so this
     difference is gone.
  3. A geometry update changes only the items that it names. Each other recipe
     setting stays, also a recipe value of the anisotropy. The support comes from
     the new geometry and does not accumulate. Python also changes other
     settings and appears to grow the support.

  4. If the recipe gives `rtol` or `atol`, the solve stops at the scipy rule of
     Python. The Python native jobs drop both settings. A solve with
     inequality rows does not use them, and gives a warning.
  5. With no normal data, the sign of the computed normal follows a fixed rule:
     its largest component is positive. In Python the sign depends on the
     numerical library.
  6. A frame coordinate that Python makes a cross product is a zero field. The
     values agree. The gradient of this coordinate is not given.

  7. Outside the support of an abutted fault, the side of the abut plane
     agrees with the sign of the field of the abutted fault. Python uses the
     opposite sign. This item applies only if the Python run of spec 023
     confirms the defect (spec 023 FR-004).

  A further difference MUST be accepted by the maintainer and added to this
  list. [Amended by spec 023 (cascade), 2026-12-10: the list covers the
  evaluation, and item 7.]
- **FR-003** (story 1): Fault frames MUST support the method FDI. PLI and P2
  fault frames MUST give an error. [Amended by spec 021 (cascade),
  2026-12-10: spec 021 builds PLI and P2 fault frames. The error and the test
  of story 1 scenario 5 change when spec 021 is built. Spec 021 has the
  tasks.]
- **FR-004** (story 1): The engine MUST restore the data of a faulted foliation
  and build it, for FDI, PLI and P2.
- **FR-005** (story 1): A setting that the engine cannot build MUST give an
  error that names it. The plan MUST list the supported fault settings.
  The engine MUST accept `solver_kwargs.rtol` and `atol` and give them to the
  solve, for faults and foliations. This changes spec 017, which rejects them.
- **FR-006** (story 2): An update MUST solve only the features that the pending
  edits affect with a new solve (spec 016).
- **FR-015** (story 2): The engine MUST accept edits of the displacement, the
  profile, the steps and the geometry updates of a fault. An edit of the
  displacement, the profile or the steps MUST NOT solve the fault frame again.
  It solves the features that the fault acts on. An edit of the geometry updates
  solves the frame and those features.
- **FR-007** (story 3): The engine MUST build independent faults, and faults
  with a cut.
- **FR-008** (story 3): A fault with a stated link to another fault MUST be
  reported as blocked, with each feature that depends on it.
- **FR-009** (story 4): The engine MUST support cubic profiles with
  constraints, trace and dip anisotropy, and geometry updates.
- **FR-010** (story 5): The engine MUST save and read the solved fields of a
  model with faults.
- **FR-011** (story 6): The engine MUST give the fault displacement at points.
  It is one scalar at each point, in model units, summed over the faults with a
  displacement other than 0. It obeys the cuts of each fault, and has the sign
  that Python uses. It is the per-fault quantity of Python, not the model query
  of Python, which has no unit and ignores cuts.
- **FR-012** (story 1): The Rust path MUST NOT need Python.
- **FR-013** (story 1): A fault that the engine can build MUST NOT be an
  unsupported event of spec 017. Thus unit ids work, and a save holds the solved
  fields of the faults.
- **FR-014** (story 3): A faulted foliation MUST be able to be a base and to be
  cut (spec 018). A cut MUST read the surface of a faulted base with the faults
  of the base applied.

## Success criteria

- **SC-001**: For `an_fault_throw`, `an_fault_tip`, `ex_fault_1_fault_only`,
  `ex_fault_1_faulted_intrusion`, `ex_fault_3_default_displacement`,
  `ex_fault_3_drag_displacement`, `ex_fault_4_minor_axis_3`,
  `ex_fault_4_minor_axis_6`, `ex_advanced_1_map_with_faults`,
  `ex_basic_6_unconformities_and_faults` and `ex_basic_7_fault_parameters_a` to
  `d`, the instructions are equal to those of Python ("equal" as in SC-001 of
  spec 017), except for the differences of FR-002. For a fault, "equal" also
  includes the derived geometry, the jobs of the three coordinates and their
  solve order, the orthogonality rows, the order of the faults of a feature, the
  cuts, the displacement, the profile and the steps. The jobs of faulted
  foliations are included.
  The support of a faulted foliation depends on the solved faults. Its
  instructions give an error until its faults are built, and the comparison
  uses fault frames that Python solved.
- **SC-002**: For `ex_basic_6_unconformities_and_faults`,
  `ex_basic_7_fault_parameters_a` to `d` and `ex_advanced_1_map_with_faults`,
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
- **SC-006**: A faulted PLI foliation and a faulted P2 foliation have at least 1
  test each with a stated expected result.
- **SC-007**: A foliation with 2 independent faults has at least 1 test of the
  order of the faults with a stated expected result.
- **SC-008**: `an_fault_throw` builds from the recipe to values with no Python.
- **SC-009**: Each value of the cubic profile of `ex_fault_3_drag_displacement`
  differs from Python by at most 1e-8 times the fault displacement.
- **SC-010**: For the SC-001 cases that store fault displacements, each solved
  displacement differs from the reference by at most 1e-3 times the fault
  displacement, for the points that are farther than 1e-3 times the largest box
  side from a fault surface.
- **SC-011**: Each edit of FR-015 has 1 test of the features that are solved.

## Risks

- Difference 2 of FR-002 applies to a fault with no normal data, as the 6 faults
  of `ex_advanced_1_map_with_faults`. It can move results from the stored
  references. Such a failure needs a decision of the maintainer. No golden case
  has a geometry update, so difference 1 moves none.
- Past golden gates failed on some faulted models between the native solver and
  the Python solver (specs 010 and 011). SC-002 can show the same.
- Python builds a coordinate 2 with no data only on its Python path. The engine
  has no field of this kind today.
- `ex_basic_7_fault_parameters_b` had a failure of the golden gate in specs 010
  and 011.
- Python gives no gradient at some points of two of the SC-001 cases (a known
  defect recorded for spec 008).
- Cubic profile solving is new in Rust.
- The behaviour of zero displacement and of a coordinate with no data comes
  from a read of the Python code. No run has confirmed it.

## Out of scope

- PLI and P2 fault frames. Spec 021.
- Faulted faults, abutting faults, splays and domain faults. Later specs.
- Folds.
- A change of the recipe format or of the Python `GeologicalModel`.
- A Python object over the engine, a command line, surfaces, block model export
  and intrusions.

## Dependencies

Spec 018 (unconformities). The update of faulted models, cut faults and
faulted bases need it. The solver settings and the fault instructions do not.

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

2026-12-09, after the review:

- **Q** Which cases prove unit ids? **A** `ex_basic_6`, `ex_basic_7` a to d and
  `ex_advanced_1_map_with_faults`.
- **Q** A fault with too little data? **A** Do as Python.
- **Q** Which side effects of a Python geometry update does the engine copy?
  **A** None. An update changes only what it lists.

Consequence of the answer for spec 018 on a cut from a source that is not a
foliation, applied here by the author: such a fault is blocked.
- **Q** `rtol` and `atol`? The maintainer first asked to remove them from the
  examples. Their removal makes the solves of the golden cases less tight.
  **A** Support them in the engine. The examples do not change.
- **Q** Which fault edits? **A** Displacement, profile, steps and geometry
  updates, each with the smallest necessary solve.
- **Q** What does the displacement query give? **A** The same as Python.
- **Q** Which tolerances? **A** 1e-8 for the profile and 1e-3 for solved
  displacements, both relative to the fault displacement.

2026-12-09, after the plan (the maintainer accepted the defaults):

- **Q** Which Python displacement is "the same as Python"? **A** The per-fault
  one, summed.
- **Q** How do `rtol` and `atol` stop a solve? **A** The scipy rule when given,
  else no change.
- **Q** There is no cross-product field. **A** A zero field.
- **Q** How are faulted foliations compared? **A** With fault frames that Python
  solved.
- **Q** SC-002 or SC-010 fails because of difference 2? **A** Keep the
  tolerances, measure both, and ask the maintainer.

2026-12-09, cascade from spec 020 (geological history):

- **Q** Is spec 019 built before or after spec 020? **A** After, on recipe
  version 3. The faults of each feature come from the history.
- The Python load part of SC-005 is removed: the engine saves version 3 only.
- The restore order follows the stated relations, then the history.

2026-12-10, cascade from specs 021 and 023:

- Spec 021 builds PLI and P2 fault frames. FR-003 and story 1 scenario 5
  change when spec 021 is built. Spec 021 has the tasks.
- The list of FR-002 gives the differences from Python in the instructions and in the
  evaluation. Item 7 (the side of the abut plane) comes from spec 023 and
  applies only if a Python run confirms the defect. Spec 023 has the tasks.
- This spec is built. It gets no new task.

### Cascade from spec 032 (2026-12-21)

- Spec 032 makes separate direction and distance fields the default model of
  frame coordinates 1 and 2 in the engine. Since then, the Python agreement
  of the fault frames (FR-002, instructions and evaluation) applies with the
  old-model setting of spec 032 (its FR-015 and FR-017). With the default, frame coordinates 1 and 2
  differ from Python by design. This spec is built. It gets no new task.
  Spec 032 has the tasks.
