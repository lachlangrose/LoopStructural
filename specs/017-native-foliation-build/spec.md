# Feature spec: Build foliations from the recipe model in Rust

**Feature**: `017-native-foliation-build` | **Created**: 2026-12-08 | **Status**: Draft

**Input**: With the recipe model of spec 016, make the correct interpolator
instructions for foliations, build them with no Python, and build again only
what an edit affects.

<!--
A spec says WHAT the user needs and WHY. It does not say HOW.
Write in ASD-STE100 Simplified Technical English.
-->

## Context

These facts are from the branch of pull request 14 (spec 015).

- The model engine does not make solve jobs from a recipe. The caller must
  supply them. Only tests do this. Python makes them today.
- A model that the engine loads from a recipe has no stratigraphic group.
  All unit ids are -1.
- The engine builds only stale features, and keeps the last good model when a
  build fails.
- Spec 016 adds the data, the relationships, the edits and the answer "what
  does this edit affect".
- Words used in this spec, with those of spec 016:
  - **instructions**: all that an interpolation method gets for one solve: the
    method, the support, the data rows, the weights and the settings.
  - **pending edit**: an edit since the last successful update.
  - **update**: the build that applies the pending edits.
  - **unsupported event**: an event that has no instructions yet: a fault, a
    domain fault, a fold frame, a folded feature or an unconformity. A marker
    of the stratigraphic column alone is not an event (spec 016).
  - **blocked foliation**: a foliation that has a fault, a cut, a region, a
    frame block or a fold block, that is the base of an unconformity, or that
    depends on a blocked foliation.

## User and ownership

This spec serves a Rust application that links the engine.

The engine owns the instructions and the update. The interpolation
methods own the solve. This spec does not test how accurate a method is.

## User scenarios and tests

### User story 1: Give the correct instructions and build (priority: P1)

A user loads a recipe with foliations. The engine makes the instructions,
builds the model and gives values and unit ids. Python does not run.

**Why this priority**: it is the first path from a recipe to a built model.

**Independent test**: compare the instructions of the engine with those of
Python for the golden cases of SC-001.

**Acceptance scenarios**:

1. **Given** a foliation case, **when** the engine makes its instructions,
   **then** they are equal to those that Python gives for the same recipe.
2. **Given** a loaded model, **when** it is updated, **then** each foliation is
   built and unit ids follow the stratigraphic column.
3. **Given** a model with an unsupported event, **when** it is updated,
   **then** each foliation that is not blocked is built, and the report names
   the events and the foliations that are not built.
4. **Given** a loaded model, **when** the user reads the instructions of a
   foliation, **then** no solve runs.
5. **Given** a setting or a method name that is not supported, **when** the
   instructions are made, **then** an error names it.
6. **Given** a PLI or P2 foliation with interface or inequality data, **when**
   the instructions are made, **then** an error names the data kind.
7. **Given** a built foliation, **when** the user asks for values and gradients
   at points, **then** the engine gives both.

### User story 2: Edit and update a part of the model (priority: P1)

A user edits a built model. The update builds only the features that need a
new solve.

**Why this priority**: it is the reason to hold a model in memory.

**Independent test**: load a model with two foliations, edit the first,
update, and check the report and the instructions.

**Acceptance scenarios**:

1. **Given** a built model with foliations A and B, **when** a data value of A
   changes and the model is updated, **then** only A is built, and the values
   of B are bit-for-bit the same.
2. **Given** the same edit, **when** the instructions of A are compared with
   those of a full build of the edited recipe, **then** they are equal.
3. **Given** a built model, **when** only unit thresholds, ids or colours
   change, **then** the update solves nothing and gives the new unit ids.
4. **Given** a built model, **when** a foliation is added with its data,
   **then** the update builds only the new foliation.
5. **Given** a group whose foliation is removed, **when** the model is updated,
   **then** the points of that group have unit id -1.
6. **Given** an edit that makes the build fail, **when** the model is updated,
   **then** all pending edits are undone and the error names the feature.

### User story 3: Save the built model (priority: P2)

A user saves the model and loads it again without a solve.

**Why this priority**: a user can solve again until this exists.

**Independent test**: edit, update, save, load and compare.

**Acceptance scenarios**:

1. **Given** an updated model with FDI, PLI or P2 foliations, **when** it is
   saved and loaded, **then** it is not solved again and gives the same values
   and unit ids.
2. **Given** a model with pending edits, **when** it is saved with its solved
   fields, **then** the save fails with an error that tells the user to update
   first.
3. **Given** a model with a blocked foliation, **when** it is saved with solved
   fields, **then** the save fails and names the foliation. A save of the
   definition only succeeds (spec 016).

### Edge cases

- A build fails (no convergence, no data left, bounds with no solution): all
  pending edits are undone, and the definition and the model are those of the
  last successful update. The error names the feature.
- A blocked foliation is not a failure. Nothing is undone. It has no values,
  also if it was built before.
- While a model has an unsupported event, a request for unit ids fails and
  names the events, because the ids can be wrong without them.
- The first update of a loaded model with no solved fields builds each
  foliation that is not blocked. An update when each such foliation is current
  builds nothing.
- A foliation with 1 000 000 data rows: the instructions hold all rows, or an
  error says that there is not enough memory.
- A foliation that no group of the column names: it is built and evaluated,
  and gives no unit id.
- A point outside the support of a foliation has no value.

## Requirements

### Functional requirements

- **FR-001** (story 1): The engine MUST make the instructions of a foliation
  from the recipe and its data, with no part from the caller.
- **FR-002** (story 1): The instructions MUST support the methods FDI, PLI and
  P2. P2 is experimental. The plan MUST list the supported method names and
  settings of the recipe format; all others give an error (FR-006).
- **FR-003** (story 1): The instructions MUST carry value, gradient, normal and
  tangent data with their weights. For FDI they MUST also carry interface and
  inequality data. For PLI and P2, interface and inequality data MUST give an
  error. The engine MUST NOT drop data, with one exception: it excludes the
  rows that Python excludes (not finite, zero vector, weight 0) and MUST report
  their number. More than 100 000 inequality pair rows MUST give an error.
- **FR-004** (story 1): A user MUST be able to read the instructions of a
  feature without a solve.
- **FR-005** (story 1): The engine MUST give field values, gradients and unit
  ids from the stratigraphic column of the recipe.
  Note (spec 020, 2026-12-09): spec 020 changes the unit lookup: the top unit is open above, a
  basement is below the lowest group, and a point on a contact gets the unit
  above.
- **FR-006** (story 1): A setting or method name that the engine cannot build
  MUST give an error that names it. The engine MUST NOT ignore it.
- **FR-007** (story 1): An update MUST build each foliation that is not blocked
  and has no current solution, and MUST report the events and foliations that
  it does not build.
- **FR-008** (story 2): After the first build, an update MUST build only the
  features that the pending edits affect with a new solve (spec 016), and its report MUST name
  them.
- **FR-009** (story 2): A failed build MUST undo all pending edits.
- **FR-010** (story 3): The engine MUST save and read the solved fields of FDI,
  PLI and P2 foliations in the present format, and MUST make the stratigraphic
  groups on load. It MUST NOT save solved fields while a foliation is blocked
  or the model has an unsupported event.
  Note (spec 020, 2026-12-09): the model saves recipe version 3 only (spec 020).
- **FR-011** (story 1): The Rust path MUST NOT need Python at build time or at
  run time.

## Success criteria

- **SC-001**: For these 6 golden cases the instructions of the engine are
  equal to the job that the present Python native build makes for the same
  recipe: `an_flat_layers`, `an_dipping_plane`,
  `ex_basic_2_surface_modelling`, `ex_advanced_1_map_foliation`,
  `ex_advanced_3_local_weights_a` (FDI) and `ex_fold_1_foliation` (PLI). Equal
  means: the same method, settings, support type, origin, step, cell counts
  and rotation; the same rows for each data kind, in the same order; and each
  number and weight within 1e-12 of its size (1e-12 for a size below 1). Where
  Python makes no job (P2), a test states the expected instructions.
- **SC-002**: `an_flat_layers` builds from the recipe to unit ids with no
  Python. 100 % of the ids agree with the stored reference ids, for the
  reference points that are farther than 1e-3 times the largest box side from
  a unit boundary (the re-solve tier of spec 008).
- **SC-003**: In a model with 2 independent foliations, an edit of one gives 1
  built feature.
- **SC-004**: For the model of SC-003, an update with unit value edits only
  solves 0 features and takes less than 10 ms, on the computer that the plan
  names.
- **SC-005**: For 1 FDI, 1 PLI and 1 P2 model, save and load give 0 solves,
  identical unit ids, and each value within 1e-8 times the largest box side.
  Python loads the saved FDI and PLI models.
  Note (spec 020, 2026-12-09): the Python load part is superseded. The model saves version 3 only.

## Risks

- The Rust reader of solved fields accepts grid fields only, and no Rust
  writer is known. FR-010 needs both for meshes.
- Today the PLI mesh jobs use the element search and the faces that Python
  gives. A Rust path must make them itself.

## Out of scope

- The accuracy and the speed of the interpolation methods. Their own specs and
  tests cover them.
- Instructions for unsupported events. Later specs add them.
- A change of the Python `GeologicalModel`.
- A Python object over the engine, and a command line.
- Surfaces, block model export and intrusions.

## Clarifications

2026-12-08, maintainer:

- **Q** Which methods and data kinds? **A** FDI, PLI and P2, and all data
  kinds. P2 is somewhat experimental; the test of the methods is outside this
  spec.
- **Q** How are the instructions proved? **A** By comparison with Python, and
  one end-to-end unit id check.
- **Q** What happens when an update fails? **A** All pending edits are undone.
- **Q** A group loses its foliation? **A** Allowed; its unit ids are -1.
  Note (spec 020, 2026-12-09): in spec 020 each group has a group function. Without one, the
  function is made automatically.
- **Q** What happens with events that have no instructions yet? **A** Build
  the foliations that do not depend on them, and report the rest.
- **Q** Must the build be as fast as Python? **A** No.
- **Q** What is saved? **A** Recipe, data and solved fields.

2026-12-08, after the review (the maintainer accepted the recommendations):

- **Q** Are column markers unsupported events? **A** No.
- **Q** Solved fields of PLI and P2? **A** Save and read all three methods.
- **Q** Interface and inequality data on a mesh? **A** An error for now; never
  drop data. This narrows the earlier answer "all data kinds".
- **Q** Foliations with regions, cuts or fold blocks? **A** Blocked until their
  specs, also those that depend on them.
- **Q** Save with blocked foliations? **A** The definition only.

2026-12-08, after the plan (the maintainer accepted the defaults):

- **Q** Is the base of an unconformity blocked? **A** Yes.
- **Q** Rows that Python excludes? **A** Exclude them and report the number.
- **Q** More than 100 000 inequality pairs? **A** An error, no random sample.
- **Q** Save of solved fields with an unsupported event? **A** Refused.

2026-12-09, cascade from spec 020 (geological history):

- Notes are added to the unit id rule, the save rule, the Python load
  criterion and one clarification. Spec 020 changes
  the unit lookup and the recipe version. The code changes are in the plan of
  spec 020. This spec gets no new task.
