# Feature spec: Build unconformities in the Rust engine

**Feature**: `018-native-unconformity` | **Created**: 2026-12-09 | **Status**: Draft

**Input**: Step 3 of the Rust-only modelling workflow: unconformities (erode and
onlap), with no Python.

<!--
A spec says WHAT the user needs and WHY. It does not say HOW.
Write in ASD-STE100 Simplified Technical English.
-->

## Context

These facts are from the branch of pull request 16 (spec 017).

- The engine records each unconformity and each cut, and reports what an edit of
  one affects (spec 016).
- The engine can evaluate a model with unconformities. It cannot build one: it
  blocks each foliation that has a cut or that is the base of an unconformity.
- The engine can cut a feature only with a surface of an FDI foliation.
- An unconformity also restricts its own base feature. The recipe does not
  write this as a cut. An erosional base has values only where it is at or above
  the unconformity value, and an onlap base only where it is at or below it.
- The stratigraphic column has its own erode and onlap markers. Nothing checks
  them against the list of unconformities. Most golden cases have a marker with
  no entry in the list.
- A read of the code shows that a load of solved fields can lose the
  restriction of a base. No run has confirmed this.
- Words used in this spec, with those of specs 016 and 017:
  - **base**: the foliation whose surface at one value is the unconformity.
  - **cut foliation**: a foliation that a cut or a base restriction limits.
  - **disagreement**: the foliation of the group immediately above a column
    marker has unconformity entries, and none of them has the type of the marker
    (erode against onlap).

## Decisions before this spec

- A relationship comes only from an explicit statement. The engine derives no
  cut from the order or the age of events (spec 016).
  Note (spec 020, 2026-12-09): spec 020 changes this rule. An erode unconformity truncates each older
  fault by its position in the history. An explicit list wins.
- A change of a cut changes only where a feature has a value. It needs no new
  solve (spec 016).
- A part that the Rust path does not support is a clear error or a blocked
  foliation. There is no Python fallback (specs 016 and 017).

## User and ownership

This spec serves a Rust application that links the engine.

The engine owns the cuts, the base restrictions, the update and the report.

## User scenarios and tests

### User story 1: Build a model with unconformities (priority: P1)

A user loads a recipe with erosional or onlap unconformities. The engine builds
it and gives values and unit ids. Python does not run.

**Why this priority**: most layered geological models have an unconformity.

**Independent test**: build the golden cases of SC-001 and compare with the
stored references.

**Acceptance scenarios**:

1. **Given** a model with an erosional unconformity, **when** it is updated,
   **then** the base and each cut foliation are built, and none is blocked.
2. **Given** a built model, **when** the user asks for values at points that a
   cut removes, **then** those points have no value.
3. **Given** a built model with an onlap, **when** the user asks for unit ids,
   **then** they follow the cuts and the column.
4. **Given** a PLI or P2 foliation that is a base, **when** the model is
   updated, **then** it cuts as an FDI base does.
5. **Given** a cut with no matching entry in the list of unconformities,
   **when** the model is updated, **then** the cut applies.
6. **Given** an entry in the list with no cut, **when** the model is updated,
   **then** the restriction of the base applies.
7. **Given** a column marker that disagrees with the list, **when** the model is
   updated, **then** the model builds and the report names the disagreement.
   Note (spec 020, 2026-12-09): in recipe version 3 no disagreement can exist. Spec 020 removes the
   report.
8. **Given** a built model, **when** the user asks for gradients at points where
   a cut foliation has no value, **then** there is no gradient there.

### User story 2: Edit and update (priority: P1)

A user edits a built model. The update solves only what the edit affects.

**Why this priority**: it is the reason to hold a model in memory.

**Independent test**: make one edit of each kind in a model with an
unconformity and check the update report.

**Acceptance scenarios**:

1. **Given** a built model, **when** the value or the type of an unconformity of
   a foliation changes, **then** the update solves nothing and the values and
   unit ids follow the change.
2. **Given** a built model, **when** a data value of a base changes, **then**
   the update solves the base only, and each foliation that it cuts has the new
   extent.
3. **Given** a built model, **when** an unconformity, or a cut of a foliation,
   is added or removed, **then** the update solves nothing and the extents
   change.
4. **Given** an edit that makes the build fail, **when** the model is updated,
   **then** all pending edits are undone (spec 017).

### User story 3: Save and load (priority: P2)

A user saves a built model and loads it again without a solve.

**Why this priority**: a user can solve again until this works.

**Independent test**: save, load and compare.

**Acceptance scenarios**:

1. **Given** a built model with unconformities, **when** it is saved with its
   solved fields and loaded, **then** it is not solved again, and gives the same
   values, the same points with no value and the same unit ids.

### Edge cases

- A cut foliation with no point left that has a value: the update succeeds.
- A base that is blocked (a fault, a region, a frame block, a fold block, or a
  cut by a blocked foliation): each foliation that it cuts is blocked, and the
  report names them.
- A cut whose source is not a foliation: the cut foliation is blocked, and the
  report names it.
- A foliation with a `regions` entry stays blocked.
- A cut reads the solved field of the base before each cut and restriction of
  the base. A point where that field is undefined is outside the cut foliation,
  for both sides of the cut.
- A foliation with several cuts has a value only where all of them keep it.
- A point exactly on the unconformity value is kept by both sides.

## Requirements

### Functional requirements

- **FR-001** (story 1): The engine MUST apply each stated cut to a foliation:
  the foliation has values only on the side that the cut keeps.
- **FR-002** (story 1): The engine MUST apply the restriction of each
  unconformity to its base, erosional and onlap.
- **FR-003** (story 1): A foliation of method FDI, PLI or P2 MUST be able to be
  a base and to be cut.
- **FR-004** (story 1): A foliation that is a base or that has a cut MUST NOT be
  blocked for that reason.
- **FR-005** (story 1): The engine MUST give field values, gradients and unit
  ids that follow the cuts and the column.
- **FR-006** (story 1): The report of an update MUST name each disagreement
  between a column marker and the list of unconformities. A disagreement MUST
  NOT stop a build. A marker or an entry with no partner, and a group with no
  foliation, are not disagreements.
  Note (spec 020, 2026-12-09): superseded by spec 020 (recipe version 3 has one history).
- **FR-007** (story 2): An edit that changes only extents MUST give an update
  with 0 solves.
- **FR-008** (story 3): The engine MUST save and read the solved fields of a
  model with unconformities. A loaded model MUST have each cut and each base
  restriction.
- **FR-009** (story 1): The Rust path MUST NOT need Python.
- **FR-010** (story 1): An unconformity that the engine can build MUST NOT be
  an unsupported event of spec 017. Thus unit ids and a save of solved fields
  work. A blocked base and a cut of a fault stay unsupported.

## Success criteria

- **SC-001**: For `an_erosional_unconformity`, `ex_basic_4_multiple_groups`,
  `ex_basic_5_using_stratigraphic_column` and `ex_advanced_1_map_processor`,
  the instructions of each foliation are equal to the Python job, with "equal"
  as in SC-001 of spec 017. A job holds no cut before a solve. So the engine
  gives the cuts and base restrictions of a feature in a separate query, and
  their source, value and side are equal to those of Python. The solved values
  of a base are not compared. For each foliation, the points with no value agree with Python for
  the reference points that are farther than 1e-3 times the largest box side
  from a cut.
- **SC-002**: For `an_erosional_unconformity` and
  `ex_advanced_1_map_processor`, 100 % of the unit ids agree with the stored
  reference ids, for the reference points that are farther than 1e-3 times the
  largest box side from a unit boundary or a cut.
- **SC-003**: Each of these edits has 1 test with 0 solves: change the value of
  an unconformity, change its type, add and remove an unconformity, and add and
  remove a cut of a foliation.
- **SC-004**: At least 1 test for each of these, with a stated expected result:
  an onlap, a PLI base, a P2 base, and a column disagreement.
  Note (spec 020, 2026-12-09): the column disagreement test goes away with spec 020.
- **SC-005**: For 1 FDI, 1 PLI and 1 P2 model with an unconformity, save and
  load give 0 solves and identical unit ids. Python loads the saved FDI and PLI
  models.
  Note (spec 020, 2026-12-09): the Python load part is superseded. The model saves version 3 only.
- **SC-006**: `an_erosional_unconformity` builds from the recipe to unit ids
  with no Python.

## Risks

- No golden case has an onlap without a fault. Spec 019 makes the first
  comparison of an onlap with Python.
- Python has no reference job for a PLI or P2 base. Stated tests are the only
  proof.
- This spec builds on pull requests that are drafts.

## Out of scope

- `regions` entries. A later spec.
- A fault, and a cut of a fault. Spec 019.
- Cuts that the engine derives from the age of events.
- A change of the recipe format or of the Python `GeologicalModel`.
- A Python object over the engine, a command line, surfaces, block model export
  and intrusions.

## Dependencies

Specs 016 (recipe model) and 017 (foliation build).

## Clarifications

2026-12-09, maintainer:

- **Q** Which methods can cut and be cut? **A** FDI, PLI and P2.
- **Q** Where is a fault that an unconformity cuts? **A** Spec 019, which
  depends on this spec. This spec covers foliations only.
- **Q** Are `regions` entries in scope? **A** No. A later spec.
- **Q** How is the work proved? **A** As spec 017: equal instructions and
  reference unit ids, and stated tests where Python has no job.
- **Q** A column marker and the list do not agree? **A** Report it and build.

2026-12-09, after the review:

- **Q** With which group is a marker compared? **A** The group above it.
- **Q** What is a disagreement? **A** A type conflict only. This confirms the
  earlier assumption of the author.
- **Q** Where is it reported? **A** In the report of an update.
- **Q** A cut whose source is not a foliation? **A** Report the cut foliation as
  blocked.

2026-12-09, after the plan (the maintainer accepted the defaults):

- **Q** How are cuts compared, when a job cannot hold them? **A** With a
  separate query of the cuts of a feature.
- **Q** Two adjacent column markers? **A** Compare only the marker immediately
  below the group.

2026-12-09, cascade from spec 020 (geological history):

- The decision on relations, story 1 scenario 7, FR-006, SC-004 and SC-005
  have notes. In spec 020 the unconformity surfaces follow its FR-027. The
  code changes are in the plan of spec 020. This spec gets no new task.
