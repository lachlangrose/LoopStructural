# Feature spec: Build splay faults in the Rust engine

**Feature**: `024-native-splay-fault` | **Created**: 2026-12-10 | **Status**: Draft

**Input**: Step 7 of the Rust-only modelling workflow: a splay fault that
branches from a main fault and joins it, with its frame, its displacement and
the features that it acts on, with no Python.

<!--
A spec says WHAT the user needs and WHY. It does not say HOW.
Write in ASD-STE100 Simplified Technical English.
-->

## Context

These facts are from the branch of spec 023 (`feat/023-native-abutting-fault`).

- The recipe states a splay on the splay fault: a list of the names of its
  main faults (the `splays` key). The load checks that each name is a fault.
  The history (spec 020) rejects a splay from a fault of a later level, and
  restores a splay before its main fault.
- The engine records the splay relationship, and the user can add and remove
  it with an edit (spec 016). The impact report gives a new solve to the splay
  when its main fault, or a cut of its main fault, changes.
- The engine blocks each fault with a splay, its main fault and each feature
  that depends on them (spec 019, FR-008).
- The fault instructions of spec 019 make no splay rows.
- The native build of spec 010 has the splay rows for a fault frame on a grid
  support. A caller gives them. The mesh build (PLI, P2) does not use them
  today.
- In Python, a splay changes only the solve of coordinate 0 (the fault
  surface) of the splay frame:
  - The **splay region** is a set of support nodes. Python finds the value-0
    data points of the splay surface, and the point among them that is nearest
    to the main fault surface. The value of the extent coordinate (coordinate
    2) of the main fault at that point is the **junction value**. The region
    is the nodes on the side of the junction value that is away from most of
    the splay points (the median of their extent values).
  - At each node of the region, a row fixes the splay surface value to the
    main fault surface value, times the major axis of the main fault divided
    by the major axis of the splay. Each row has the weight 100. A node where
    the main fault has no finite value gets no row, and is counted as
    excluded.
  - If the median is equal to the junction value, Python adds no rows and
    gives the warning "Not adding splay, cannot identify splay overlap region".
  - A splay keeps its own displacement and profile. Python changes no
    displacement and no evaluation for a splay.
  - The recipe can hold only the default splay region. The Python recipe
    writer rejects a region that a user function gives.
- The golden suite has one case with a splay: `an_fault_splay`. It is an
  analytic case (spec 010, D12): a vertical main fault, a splay at 60 degrees
  to it, and a check of the splay trace. Its references come from Python. Its
  solve settings are tight because the case is not well conditioned.
- Words used in this spec, with those of specs 016 to 020:
  - **main fault**: a fault that the recipe names in the splay list of
    another fault.
  - **splay**: a fault with a main fault.
  - **junction**: the place where the splay surface meets the main fault
    surface.

## Decisions before this spec

- A relation between two faults comes only from an explicit statement in the
  history (spec 016, kept by spec 020). A splay from a later fault is an error
  (spec 020).
- The restore order follows the stated relations, then the history. A splay is
  restored before its main fault (spec 020).
- An edit solves only what it affects, with the smallest necessary solve
  (spec 019).
- If the Python setup looks wrong, the Rust path fixes it and the spec lists
  each difference. Python does not change (spec 019).
- A failed build undoes all pending edits (spec 017).

## User and ownership

This spec serves a Rust application that links the engine.

The engine owns the splay region, the splay rows, the update and the order of
the solves. The interpolation methods own the solve.

## User scenarios and tests

### User story 1: Build a splay that joins its main fault (priority: P1)

A user loads a recipe where a fault splays from a main fault. The engine builds
the main fault frame, then the splay frame with rows that join it to the main
fault, then the features that the faults act on.

**Why this priority**: a fault network with splays is common, and today the
engine blocks it.

**Independent test**: build `an_fault_splay` and compare the instructions and
the splay trace with Python.

**Acceptance scenarios**:

1. **Given** a recipe with a splay, **when** the engine makes the instructions
   of the splay frame, **then** they hold the splay rows, and the splay region,
   the junction value and the scale are equal to those of Python.
2. **Given** a recipe with a splay, **when** the model is updated, **then** the
   main fault frame is built before the splay frame.
3. **Given** a built splay, **when** the user evaluates the splay surface in
   the splay region, **then** it agrees with the main fault surface.
4. **Given** a splay where the region cannot be found, **when** the model is
   updated, **then** the splay builds with no splay rows, and the report has a
   warning that names the splay and the main fault.
5. **Given** a main fault with no finite value at some nodes of the region,
   **when** the splay is built, **then** those nodes have no row, and the
   report gives their number.
6. **Given** a splay, **when** the user reads its instructions, **then** no
   solve runs.

### User story 2: Faulted foliations and displacement with splays (priority: P1)

A user builds foliations that a main fault and its splay act on, and asks for
the displacement.

**Why this priority**: the faults are there to move the foliations.

**Independent test**: in `an_fault_splay`, compare the unit ids and the
displacement with the references.

**Acceptance scenarios**:

1. **Given** a foliation that a main fault and its splay act on, **when** it is
   built, **then** the restore order is that of spec 020: the splay, then the
   main fault.
2. **Given** a built model with a splay, **when** the user asks for the
   displacement at points, **then** each fault adds its own displacement, as
   in spec 019 FR-011.
3. **Given** a faulted foliation of method FDI, PLI or P2, **when** it is
   built, **then** the splay acts on it.

### User story 3: Edit and update (priority: P1)

A user edits a model with a splay. The update solves only what the edit
affects.

**Why this priority**: a change of the main fault must not make it necessary
to build the whole model again, but it must move the splay.

**Independent test**: in a model with a main fault, a splay, one foliation that
both act on and one foliation that no fault acts on, make each edit and check
the update report.

**Acceptance scenarios**:

1. **Given** a built model, **when** the data or the frame settings of the main
   fault change, **then** the update solves the main fault frame, the splay
   frame and each feature that one of them acts on, and no other feature.
2. **Given** a built model, **when** the displacement, the profile or the steps
   of the main fault change, **then** the update does not solve the splay
   frame. It solves only the features that the main fault acts on.
3. **Given** a built model, **when** the data or the settings of the splay
   change, **then** the update solves the splay frame and the features that it
   acts on, and not the main fault frame.
4. **Given** a built model, **when** the user adds or removes a splay
   relation, **then** the splay frame and the features that it acts on are
   solved again.
5. **Given** a built model, **when** a cut of the main fault changes, **then**
   the splay frame is solved again (spec 016).

### User story 4: Splays with mesh methods (priority: P2)

A user sets the method PLI or P2 on a splay or on its main fault.

**Why this priority**: spec 021 adds PLI and P2 fault frames. A splay must
work with each of them.

**Independent test**: one case for each method of the splay, with a main fault
of a different method.

**Acceptance scenarios**:

1. **Given** a splay of method PLI or P2, **when** it is built, **then** the
   splay rows are on the nodes of its mesh, with the same region rule.
2. **Given** a main fault of method PLI or P2 and a splay of method FDI,
   **when** the splay is built, **then** the splay rows use the values of the
   main fault at the nodes of the grid of the splay.

### User story 5: Save and load (priority: P2)

A user saves a built model with a splay and loads it again without a solve.

**Why this priority**: a user can solve again until this works.

**Independent test**: save, load and compare.

**Acceptance scenarios**:

1. **Given** a built model with a splay, **when** it is saved with its solved
   fields and loaded, **then** it is not solved again, and gives the same
   values, unit ids and displacements.

### Edge cases

- A splay with no value-0 data point on its surface: the region cannot be
  found. The splay builds with no splay rows and the report has a warning, as
  in acceptance scenario 4 of story 1. Python records an evaluation error for
  this case (FR-002, difference 1).
- A splay or a main fault with no major axis, after the engine derives the
  geometry: Python fails at the load. The engine gives an error that names the
  splay and the main fault (FR-014).
- A splay with two or more main faults: each main fault gives its own region
  and rows, as in Python.
- A splay of a splay: the main faults are built in the restore order of spec
  020.
- A splay that is also in the fault list of its main fault, or a main fault
  that is in the fault list of its splay: the history gives a cycle error
  (spec 020).
- A splay that also abuts its main fault (spec 023): both relations apply. The
  splay rows change the solve, and the abut changes where the splay acts.
- [Amended by spec 026 (cascade), 2026-12-17: a splay relation between a fault of the
  positive list and a fault of the negative list of one domain fault event is
  a load error that names both faults and the domain fault. Spec 026 has the
  task.]
- A splay that a third fault displaces (spec 022): the region uses the value-0
  points of the splay as given, not restored, as in Python.
- A main fault that is blocked: the splay and each feature that depends on it
  are blocked.
- A splay region that holds all the nodes of the support, or none: the engine
  builds as Python does. The report gives the count of region nodes with no
  row (FR-006); the test checks that count and SC-009.
- A splay solve that fails: all pending edits are undone, and the error names
  the splay.

## Requirements

### Functional requirements

- **FR-001** (story 1): The engine MUST make the splay rows of a splay frame
  from the recipe, its data and the solved main fault, with no part from the
  caller. This includes the splay region, the junction value, the scale and the
  weight.
- **FR-002** (story 1): The splay rows MUST agree with Python. A difference
  MUST be accepted by the maintainer and added to a list in this requirement.
  The list:
  1. A splay with no value-0 data point on its surface: Python raises an
     error when it looks for the junction. The engine builds the splay with no
     splay rows and gives a warning (FR-005).
- **FR-003** (story 1): The engine MUST build a fault with a splay relation.
  The splay relation MUST NOT block a fault. This changes spec 019 FR-008, spec
  022 FR-017 and spec 023 FR-016 for splays.
- **FR-004** (story 1): The engine MUST build each main fault frame before the
  frames of its splays.
- **FR-005** (story 1): A splay with no region MUST build with no splay rows,
  and the report MUST have a warning that names the splay and the main fault.
- **FR-006** (story 1): The report of a splay MUST give the number of the
  region nodes with no row, as in spec 019 for excluded rows.
- **FR-007** (story 2): A splay MUST act on the features of the history as each
  fault does (spec 019 and spec 020). The restore order MUST be that of spec
  020.
- **FR-008** (story 2): The displacement query of spec 019 MUST include each
  splay as one more fault. Each fault MUST keep its own displacement and
  profile, as in Python. Where the splay surface and the main fault surface
  overlap (the splay region), a point that crosses them gets both
  displacements, so the observed displacement is the sum. The engine MUST NOT
  change a displacement at the junction. The splay rows make the geometry of
  the two surfaces agree where they overlap (SC-009).
- **FR-009** (story 3): An update MUST solve only what the pending edits affect:
  1. An edit of the main fault frame (data, settings, geometry updates, cuts)
     solves the splay frame again.
  2. An edit of the displacement, the profile or the steps of the main fault
     does not solve the splay frame. This refines spec 016 FR-007 for splays.
  3. An edit of the splay does not solve the main fault frame.
  4. An edit that adds or removes a splay relation solves the splay frame and
     the features that it acts on.
- **FR-010** (story 4): Splay rows MUST work for a splay frame of method FDI,
  PLI or P2, with a main fault of any of these methods.
- **FR-011** (story 5): The engine MUST save and read the solved fields of a
  model with splays.
- **FR-012** (story 1): The Rust path MUST NOT need Python.
- **FR-013** (story 1): The splay region MUST be the default region of Python.
  The recipe format does not change.
- **FR-014** (story 1): If the splay or its main fault has no major axis after
  the engine derives the geometry, the build MUST stop with an error that
  names the splay and the main fault.

## Success criteria

- **SC-001**: For `an_fault_splay`, the instructions are equal to those of
  Python ("equal" as in SC-001 of spec 019). For a splay, "equal" also includes
  the junction value, the side of the region, the region nodes, the scale, the
  weight, the values of the splay rows and the solve order. The comparison uses
  a main fault frame that Python solved.
- **SC-002**: For `an_fault_splay`, each `splay_trace` check of the analytic
  reference has an error of at most 1.0 (1e-3 times the largest box side).
- **SC-003**: For `an_fault_splay`, 100 % of the unit ids agree with the stored
  reference ids, for the reference points that are farther than 1e-3 times the
  largest box side from a unit boundary or a fault.
- **SC-004**: For `an_fault_splay`, each solved displacement differs from the
  reference by at most 1e-3 times the fault displacement, for the points that
  are farther than 1e-3 times the largest box side from a fault surface.
- **SC-005**: Each edit of FR-009 has 1 test of the features that are solved.
  In the model of the independent test of story 3, an edit of the main fault
  data gives 3 solved features, and an edit of the splay data gives 2.
- **SC-006**: The region on the other side of the junction, a region that
  cannot be found, a splay of method PLI and a splay of method P2 have at least
  1 test each with a stated expected result. A splay or a main fault with no
  major axis has 1 test of the error of FR-014. No new golden case is added:
  `an_fault_splay` is the only golden case with a splay.
- **SC-007**: For 1 model with a splay, save and load give 0 solves, identical
  unit ids, and each value and displacement within 1e-8 times the largest box
  side.
- **SC-008**: `an_fault_splay` builds from the recipe to values with no Python.
- **SC-009**: For `an_fault_splay`, at each node of the splay region, the
  splay surface value differs from the main fault surface value times the
  scale by at most 1e-3 times the largest box side.

## Risks

- `an_fault_splay` is not well conditioned. Spec 010 had to change the case
  and tighten its solve to pass. SC-001 to SC-004 can fail for this reason.
  Such a failure needs a decision of the maintainer.
- The region depends on the nearest value-0 point to the main fault surface.
  A change of the main fault field near the solve tolerance can select a different point and move
  the region by one node row.
- The splay rows of a mesh method are new. No Python reference has a PLI or P2
  splay.
- The behaviour of a splay with no value-0 point comes from a read of the
  Python code: the junction search on an empty set raises an error. No run has
  confirmed it.

## Out of scope

- A splay region from a user function, or a recipe setting of the region or of
  the weight of the splay rows.
- A change of the displacement near the junction that Python does not make
  (see FR-008).
- Splays that Python makes from the fault network of a map processor (angle
  rules). The recipe states each splay.
- Domain faults, `regions` entries and folds.
- A change of the recipe format or of the Python `GeologicalModel`.

## Dependencies

- Spec 016: the edits and the impact report (FR-009 refines spec 016 FR-007).
- Spec 019: fault frames, faulted foliations, the displacement query and the
  fault edits.
- Spec 020: the history, the stated relations and the restore order.
- Spec 021: PLI and P2 fault frames (story 4).
- Spec 022: faulted faults (edge case of a splay that a fault displaces).
- Spec 023: abutting faults (edge case of a splay that abuts its main fault).
- Spec 029: the measure weight of PLI and P2 rows. Spec 024 builds after 029,
  so a PLI or P2 splay uses the new weights and has no known-failure test.

## Clarifications

### Session 2026-12-16

- Q: What does the engine do when the splay or the main fault has no major
  axis? A: An error that names the splay and the main fault (FR-014).
- Q: Is one golden case with a splay enough? A: Yes. The SC-006 tests have
  stated expected results. No new golden case.
- Q: Must the engine change the displacement near the junction? A: No. Each
  fault keeps its own displacement. Where the two surfaces overlap, the
  observed displacement is the sum of both. The important rule is that the
  splay geometry agrees with the main fault geometry where they overlap
  (FR-008, SC-009).
- Q: Does spec 024 build on top of spec 029? A: Yes. PLI and P2 splays use the
  029 weights from the start.
