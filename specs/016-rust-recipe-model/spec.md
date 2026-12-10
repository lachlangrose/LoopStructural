# Feature spec: Recipe model and event relationships in Rust

**Feature**: `016-rust-recipe-model` | **Created**: 2026-12-08 | **Status**: Draft

**Input**: The maintainer wants the geological modelling workflow to run from
Rust, with no Python. The first step holds a model definition: the recipe, its
data, and the relationships between geological events and objects. It does
not solve.

<!--
A spec says WHAT the user needs and WHY. It does not say HOW.
Write in ASD-STE100 Simplified Technical English.
-->

## Context

These facts are from the branch of pull request 14 (spec 015).

- The model engine reads a recipe. The recipe states relationships (spec
  012): the faults that act on a feature, a fault that cuts, abuts or splays
  from another fault, an unconformity that cuts a feature, regions, and a fold
  frame that folds a feature.
- The engine uses these relationships for the build order and to mark stale
  features. It treats all relationships the same when it marks features.
- The engine reads no data: not a file reference and not inline data. Python
  reads a file reference as a CSV file, with a relative path from the folder
  of the recipe.
- Python prepares the raw data before use: strike and dip become a gradient,
  polarity is applied, default weights are set and column names change. Python
  keeps columns that it does not know.
- In the recipe, a cut (`cut_by`) has a feature, a value and a side. The type
  of an unconformity (erode or onlap) is in a separate list. The two match by
  value, and a cut with no match is valid. An unconformity also restricts its
  own base feature. The stratigraphic column has its own unconformity markers.
- The engine has no method to change data, a setting or a relationship, and
  it cannot save a recipe.
- Words used in this spec:
  - **engine**: the Rust object that holds a recipe, its data and its model.
  - **event**: a geological feature or contact of the model: a foliation, a
    fault, a domain fault, a fold frame, a folded feature or an unconformity.
  - **unconformity**: the surface at one value of a feature that cuts other
    features. Its type is erode or onlap, or none for a cut with no match. A
    marker of the stratigraphic column alone is not an event.
  - **relationship**: a stated link between two events.
  - **edit**: a change of a loaded definition: data, a setting, a
    relationship, a feature or the stratigraphic column.
  - **golden case**: a recipe with stored reference results (spec 008).

## Decisions before this spec (maintainer, 2026-12-08)

- Rust holds the model definition. Python is a thin wrapper.
- A part that the Rust path does not support is a clear error. There is no
  Python fallback in the Rust path.
- A change of one part of a model MUST NOT make it necessary to build the
  whole model again. This spec records what each change affects.

## User and ownership

This spec serves a Rust application that links the engine.

The engine owns the recipe, the data, the events and the relationships.

## User scenarios and tests

### User story 1: Load a model and ask about its relationships (priority: P1)

A user loads a recipe with any kind of event. The engine records each event
and each relationship, and answers questions about them.

**Why this priority**: the build order, the interpolator instructions and the
partial update of the later specs all come from the relationships.

**Independent test**: load each golden case and compare the recorded events,
relationships and build order with those of the Python model.

**Acceptance scenarios**:

1. **Given** a recipe with faults, folds and unconformities, **when** it is
   loaded, **then** the load succeeds and the user can list the events, their
   relationships and the build order.
2. **Given** a recipe whose data is a CSV file reference with a path relative
   to the recipe, **when** it is loaded from another working folder, **then**
   the data is read.
3. **Given** a relationship to an unknown event, to an event of a wrong kind,
   or a cycle, **when** the recipe is loaded, **then** an error names it.
4. **Given** a recipe with inline data, **when** it is loaded on a computer
   with no Python, **then** the user can read the raw data and the prepared
   data.
5. **Given** two events with no stated relationship, **when** the model is
   loaded, **then** the engine records none between them.

### User story 2: Edit the definition (priority: P1)

A user changes data, settings, relationships, features or the column of a
loaded model.

**Why this priority**: it is the base of the partial update.

**Independent test**: make one edit of each kind, then read the definition
back.

**Acceptance scenarios**:

1. **Given** a loaded model, **when** a data value, a setting or a unit value
   changes, **then** the definition has the new value.
2. **Given** an invalid edit (an unknown feature or setting, a value that is
   not finite where a number is necessary, a relationship that makes a cycle),
   **when** it is made, **then** it fails with an error and the definition does
   not change.
3. **Given** a feature that another event has a relationship with, **when** the
   user removes it, **then** the removal fails and the error names the events
   that use it.
4. **Given** a group of the column, **when** its foliation is removed, **then**
   the column keeps the group.
5. **Given** a column with several groups, **when** an unconformity marker is
   added or removed, **then** each group that stays keeps its foliation.
6. **Given** an unconformity with matching cuts, **when** its value changes,
   **then** the matching cuts change with it.

### User story 3: Ask what an edit affects (priority: P1)

A user asks which features an edit affects, before a build.

**Why this priority**: it proves the relationship record, and spec 017 builds
the partial update on it.

**Independent test**: for each relationship kind, make an edit and compare the
answer with the expected list.

**Acceptance scenarios**:

1. **Given** two independent foliations, **when** a data value of one changes,
   **then** the answer names only that one.
2. **Given** a fault that acts on a foliation, **when** a data value of the
   fault changes, **then** the answer names both, and says that both need a new
   solve.
3. **Given** a loaded model, **when** only unit thresholds, ids or colours
   change, **then** the answer names no feature that needs a solve.
4. **Given** a foliation that cuts a second foliation, **when** a data value of
   the first changes, **then** the answer says that the first needs a new
   solve, and that only the extent of the second changes.

### User story 4: Save the definition (priority: P2)

A user saves the recipe and the data and loads them again, in Rust or in
Python.

**Why this priority**: without it, edits are lost when the program ends.

**Independent test**: edit, save, load and compare.

**Acceptance scenarios**:

1. **Given** an edited model, **when** it is saved and loaded, **then** it has
   the same data, settings, events, relationships and column.
2. **Given** a saved model, **when** Python loads it, **then** the load
   succeeds with no change of the recipe format.
   Note (spec 020, 2026-12-09): superseded. The model saves recipe version 3 only, and Python 1.x
   does not read it.
3. **Given** a recipe with an old solved-field file, **when** the definition is
   saved over it, **then** the old file is removed.
4. **Given** a save that fails with an error in the middle, **when** the files
   are read, **then** the earlier files are not damaged. A stop of the process
   during a save is not covered.

### Edge cases

- A CSV file is absent or has a bad value in a known column: the load fails
  with an error that names the file, the row and the column.
- A CSV file has a column that the engine does not know: the engine keeps it
  and saves it.
- A CSV file with 1 000 000 rows loads, and an error in it still names the row.
- A recipe has an unknown key: the load fails and names it.
- A recipe has no features: it loads, and the lists are empty.

## Requirements

### Functional requirements

- **FR-001** (story 1): The engine MUST record each event of a recipe and each
  relationship: a fault acts on a feature or on a fault, a fault abuts a fault,
  a fault splays from a fault, a cut (each `cut_by` entry, and the restriction
  of an unconformity on its base feature), a region, and a fold frame folds a
  feature. A frame block of a foliation is recorded with the feature.
- **FR-002** (story 1): The engine MUST record only relationships that the
  recipe or an edit states. It MUST NOT derive them from the order or the age
  of events.
  Note (spec 020, 2026-12-09): spec 020 changes this rule. The position of an event in the history
  gives the relations between faults and units, and between unconformities
  and faults. An explicit list wins. Relations between faults stay explicit.
- **FR-003** (story 1): The build order MUST come from the build
  relationships (those of FR-007 that need a new solve). For the feature that
  has a cut or region, it MUST be part of the cycle check only. The source of a
  cut or region on a fault, a fold frame or a splay host MUST come before each
  feature that uses that fault, fold frame or host.
- **FR-004** (story 1): The engine MUST read inline data and CSV file
  references. A relative path is relative to the folder of the recipe.
- **FR-005** (story 2): The engine MUST accept edits of data rows (change,
  add, remove), settings, relationships, features (add, remove), the
  stratigraphic column and the bounding box. A column edit MUST keep the
  foliation of each group that stays. A change of the value of an unconformity
  MUST change its matching cuts.
  Note (spec 020, 2026-12-09): in recipe version 3 the history replaces the stratigraphic column,
  `group_mapping` and the stratigraphic unconformities. Spec 020 owns the
  edits of the history.
- **FR-006** (story 2): An invalid edit MUST fail when it is made and change
  nothing.
- **FR-007** (story 3): An edit of an event MUST have this effect on a feature
  that depends on it:

  | Relationship | Effect on the dependent feature |
  |---|---|
  | Fault acts on a feature or a fault | New solve |
  | Fold frame folds a feature | New solve |
  | Splay | New solve |
  | Abut added, removed or side changed, or a new solve of the abutted fault: the abutting fault | Only the place where it has a value changes (the abut mask) |
  | Abut: each feature that the abutting fault acts on | New solve |
  | Cut, region: the feature that has it | Only the place where it has a value changes |
  | Cut, region on a fault, fold frame or splay host: each feature that uses that fault, frame or host | New solve |

  [Amended by spec 023 (cascade), 2026-12-10: the abut rows. Spec 023 has the
  tasks.]

- **FR-008** (story 3): For an edit, the engine MUST report the features that
  it affects and the effect on each one, without a build.
- **FR-009** (story 4): The engine MUST save the recipe and the raw data in
  the present formats. A save with no solved fields MUST remove an old
  solved-field file of that recipe.
- **FR-010** (story 1): The Rust path MUST NOT need Python.
- **FR-011** (story 1): The engine MUST prepare the raw data as Python does:
  strike and dip, polarity, default weights and column names.

## Success criteria

- **SC-001**: For all golden cases of spec 008, there are 0 differences between
  the recorded events and relationships and those in the recipe that Python
  writes after it loads the case (key order is ignored). The build order obeys
  each build relationship.
- **SC-002**: All golden cases load, save and load again with 0 differences,
  and Python loads 100 % of the saved cases.
  Note (spec 020, 2026-12-09): the Python load part is superseded. The model saves version 3 only.
- **SC-003**: Each kind of relationship of FR-001 has at least 1 test of the
  report of FR-008.
- **SC-004**: Each kind of edit of FR-005 has at least 1 test of a valid edit
  and 1 test of an invalid edit.
- **SC-005**: For all golden cases, the prepared data has the same rows as in
  Python, and each number differs by at most 1e-12 of its size (1e-12 for a
  size below 1).

## Risks

- This spec builds on pull requests 10 to 14, which are drafts. A change there
  can change this work.
- The effects of cuts and regions come from a read of the Python code (see the
  plan). No run has confirmed them.

## Out of scope

- Interpolator instructions, solves, values and unit ids. Spec 017 starts
  them.
- A change of the Python `GeologicalModel`.
- A Python object over the engine, and a command line.
- Surfaces, block model export and intrusions.
- A change of the recipe format.

## Clarifications

2026-12-08, maintainer:

- **Q** What is the work about? **A** The correct instructions for the
  interpolation methods, and the record of the relationships between
  geological events.
- **Q** How is the work divided? **A** Recipe, foliation, unconformity, fault,
  one spec for each fault interaction, and fold. This spec is the recipe.
- **Q** Where do relationships come from? **A** Explicit statements only.
- **Q** Which edits? **A** Data rows, settings, add and removal of features,
  and the structure of the column.
- **Q** Who holds the model definition after an edit? **A** The engine, and it
  can save it.
- **Q** Does `GeologicalModel` change? **A** No.
- **Q** Who is the user? **A** A Rust application now. The Python object and
  the command line are a later spec.
- **Q** Build on the draft pull requests? **A** Yes.

2026-12-08, after the review (the maintainer accepted the recommendations):

- **Q** Columns that the engine does not know? **A** Keep and save them.
- **Q** What is an unconformity? **A** The surface of the feature that cuts.
  Each cut is a relationship. Column markers alone are not events.
- **Q** Which changes need a new solve? **A** Faults, fold frames, abuts and
  splays. Not cuts and regions, to be confirmed in the plan.
- **Q** Where is data prepared? **A** In this spec. The raw data is saved.
- **Q** An old solved-field file after a save of the definition? **A** Remove
  it.

2026-12-08, after the plan (the maintainer accepted the defaults):

- **Q** A cut or region on a fault, fold frame or splay host? **A** The
  features that use it need a new solve. This corrects the earlier answer.
- **Q** A marker splits or joins groups? **A** The older side keeps the
  foliation.
- **Q** A data path outside the folder of the recipe? **A** Write to the
  referenced path.
- **Q** A process stop during a save? **A** Not covered.

2026-12-09, cascade from spec 020 (geological history):

- Notes are added to the relation rule, story 4 scenario 2, the Python
  load criterion and the edit rule. Spec 020 changes
  the relation rule, the recipe version (3, read and saved) and the column.
  The code changes are in the plan of spec 020. This spec gets no new task.

2026-12-10, cascade from spec 023 (abutting fault):

- The FR-007 table changes for an abut. An edit of an abut, or a new solve
  of the abutted fault, gives the abutting fault only a new abut mask, not a
  new solve. Each feature that the abutting fault acts on gets a new solve.
  The reason: the abut does not change the solve of the frame (FR-005 of
  spec 023). This spec is built. Spec 023 has the tasks. This spec gets no new
  task.
