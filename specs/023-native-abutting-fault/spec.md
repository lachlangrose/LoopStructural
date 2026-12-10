# Feature spec: Build abutting faults in the Rust engine

**Feature**: `023-native-abutting-fault` | **Created**: 2026-12-10 | **Status**: Draft

**Input**: Step 6 of the Rust-only modelling workflow: a fault that stops
against another fault. The displacement of the abutting fault is limited to one
side of the abutted fault. The engine builds it with no Python.

<!--
A spec says WHAT the user needs and WHY. It does not say HOW.
Write in ASD-STE100 Simplified Technical English.
-->

## Context

These facts are from the branch `feat/019-native-fault`.

- The recipe states an abut on the fault that abuts: a list of entries, each
  with the name of the abutted fault and a side, 1 or -1. The load refuses each
  other side value. The recipe has no form for an abut with no side.
- The history (spec 020) checks the stated abuts. A fault that abuts a fault of
  a later level gives an error. A cycle in the stated relations gives an error.
  The restore order puts the abutting fault before the abutted fault.
- The engine blocks a fault that has an abut. It also blocks the abutted fault,
  so both ends of the link are blocked, with each feature that depends on them.
  A load of solved fields skips a fault that has an abut.
- The impact report (spec 016) gives a new solve of the abutting fault when an
  abut is added or removed, or when the abutted fault gets a new solve.
- The fault evaluation of spec 007 can already apply a side region of a fault:
  it reads coordinate 0 of the parent fault at the point. Where that value is
  not a number, a plane through a point with a vector gives the side. Only the
  Python path supplies such a region today.
- Python makes an abut as follows (`FaultSegment.add_abutting_fault`):
  - The region is the positive side (side 1) or the negative side (side -1) of
    coordinate 0 of the abutted fault. The plane of the region is the fault
    centre and the fault normal of the abutted fault.
  - The region applies to coordinate 0 of the abutting fault only. Thus
    coordinate 0 has no value on the other side, the surface of the abutting
    fault stops at the abutted fault, and the displacement there is 0.
    Coordinates 1 and 2 keep their values.
  - The region does not change the solve of the abutting fault frame. It
    applies only when the model is evaluated.
  - The abutted fault is read at the point with its own faults and regions.
  - Where the abutted fault has no value (outside its support), the plane
    decides. The distance is (centre - point) . normal. This sign is the
    opposite of the sign of the fault field. A read of the code shows this. No
    run has confirmed it.
  - With no side, Python takes the median of the abutted fault value at the
    data points of the abutting fault. A median above 0 gives the positive side.
    The recipe writer always stores the side.
- One golden case has an abut: `ex_fault_2_fault_network`. `fault_1` abuts
  `fault_2` on side -1. The displacement of both faults is 0. The reference
  stores the masks of no value of each frame coordinate, the fault surfaces and
  the displacements. Thus no golden case has an abutting fault with a
  displacement.
- Words used in this spec, with those of specs 016 to 020:
  - **abutting fault**: the fault that stops against another fault.
  - **abutted fault**: the fault that the abutting fault stops against.
  - **kept side**: the side of the abutted fault where the abutting fault has
    values and a displacement.
  - **abut mask**: the set of points where the abutting fault has values.

## Decisions before this spec

- A relation between two faults comes only from an explicit statement in the
  history. An abut has a side (spec 020, FR-014).
- An abutting fault is not in a later level than the abutted fault (FR-015 of
  spec 020).
- The engine reads recipe version 3 only (spec 020). The test recipes are the
  golden recipes converted to version 3. The Python references come from the
  version 2 recipes.
- What the Python fault setup does wrong is fixed in the Rust path, and the
  spec lists each difference (spec 019).
- A failed build undoes all pending edits (spec 017).
- Spec 021 adds PLI and P2 fault frames. Spec 022 adds a fault that a younger
  fault displaces.

## User and ownership

This spec serves a Rust application that links the engine.

The engine owns the abut masks, the update and the report. The fault
evaluation owns the side test. The interpolation methods own the solve.

## User scenarios and tests

### User story 1: Build an abutting fault (priority: P1)

A user loads a recipe where one fault abuts another. The engine builds the two
faults and gives values and displacements. The abutting fault has values and a
displacement only on the kept side.

**Why this priority**: fault networks have abutting faults. Today the engine
blocks both faults and each feature that they act on.

**Independent test**: build `ex_fault_2_fault_network` and compare the masks of
no value and the fault surfaces with the Python reference.

**Acceptance scenarios**:

1. **Given** a recipe where fault A abuts fault B on side 1, **when** the model
   is updated, **then** B is built before the abut mask of A is applied, and A
   has values of coordinate 0 only where B is positive.
2. **Given** the same recipe with side -1, **when** the model is updated,
   **then** A has values of coordinate 0 only where B is negative.
3. **Given** a built abutting fault, **when** the user asks for its
   displacement at a point on the other side, **then** the displacement is 0.
4. **Given** a built abutting fault, **when** the user asks for the values of
   coordinates 1 and 2 on the other side, **then** they are the values of the
   solved frame, as in Python.
5. **Given** a point where B has no value, **when** the side of the point is
   found, **then** the plane of B decides (FR-004).
6. **Given** a fault frame of method FDI, PLI or P2 (spec 021) as A or as B,
   **when** the model is updated, **then** the abut works in the same way.
7. **Given** a recipe with an abut, **when** the user reads the instructions of
   A, **then** they are equal to those of the same fault with no abut.

### User story 2: Features that an abutting fault acts on (priority: P1)

A user builds a foliation that an abutting fault displaces. The foliation is
moved only on the kept side.

**Why this priority**: the displacement is the reason to model the fault.

**Independent test**: a model with 2 faults, 1 abut and 1 foliation; check the
values and the unit ids on the two sides of the abutted fault.

**Acceptance scenarios**:

1. **Given** a foliation that A and B act on, **when** the model is updated,
   **then** the data of the foliation are restored by A only on the kept side,
   and by B everywhere that B acts.
2. **Given** a built model, **when** the user asks for unit ids, **then** the
   ids on the other side of B show no offset from A.
3. **Given** a foliation that only A acts on, **when** the model is updated,
   **then** it is built, and B is built first.

### User story 3: Edit and update (priority: P1)

A user edits a built model with an abut. The update solves only what the edit
affects.

**Why this priority**: a change of one part must not need a build of the whole
model.

**Independent test**: in a model with an abut and 1 faulted foliation, edit each
part and check the update report.

**Acceptance scenarios**:

1. **Given** a built model, **when** the side of an abut changes, **then** the
   update applies the new abut mask, and solves the features that A acts on.
   It does not solve the frame of A or of B.
2. **Given** a built model, **when** an abut is added or removed, **then** the
   update does the same as for a change of the side.
3. **Given** a built model, **when** a data value of B changes, **then** the
   update solves B, applies the abut mask of A again, and solves the features
   that A or B act on. The solve of the frame of A follows FR-008.
4. **Given** a built model, **when** a data value of A changes, **then** the
   update solves A and the features that A acts on. It does not solve B.
5. **Given** a built model, **when** the displacement of A changes, **then**
   the update solves the features that A acts on, and no fault frame.

### User story 4: An abutted fault that a younger fault displaces (priority: P2)

A user builds a model where fault C displaces fault B (spec 022), and fault A
abuts B.

**Why this priority**: real fault networks mix the two relations.

**Independent test**: a model with 3 faults and the relations above; compare
the abut mask with a stated expected result.

**Acceptance scenarios**:

1. **Given** C displaces B and A abuts B, **when** the side of a point is found,
   **then** B is read at the point with the displacement of C, as in Python.
2. **Given** a built model of this kind, **when** a data value of C changes,
   **then** the update solves C and B, applies the abut mask of A again, and
   solves the features that depend on them.
3. **Given** A abuts B and B displaces A, **when** the history is loaded,
   **then** an error names the cycle (spec 020).

### User story 5: Save and load (priority: P2)

A user saves a built model with an abut and loads it again without a solve.

**Why this priority**: a user can solve again until this works.

**Independent test**: save, load and compare.

**Acceptance scenarios**:

1. **Given** a built model with an abut, **when** it is saved with its solved
   fields and loaded, **then** it is not solved again, and gives the same
   values, unit ids, displacements and abut masks.

### Edge cases

- A fault that abuts 2 faults: it has values only where all of its abut masks
  and its cuts keep it, as in Python.
- An abutted fault that abuts a third fault: each abut mask reads its abutted
  fault with that fault's own regions, as in Python.
- An abutted fault that an unconformity cuts: where the cut removes the values
  of B, the plane of B decides the side.
- An abut of a fault that is blocked: A is blocked, with each feature that
  depends on A.
- An abut that names a feature that is not a fault: the load gives an error
  (spec 016).
- An abutting fault with displacement 0: it moves nothing, and its masks of no
  value agree with Python (the golden case).
- No data point of A is on the kept side: the report has a warning that names
  A and B (FR-010).
- Two faults of one level with an abut: no warning for faults that intersect,
  because the relation is stated (spec 019).
- A splay or a link of a fault that is not an abut, a faulted fault outside spec
  022, or a domain fault: still blocked, as before.

## Requirements

### Functional requirements

- **FR-001** (story 1): The engine MUST build a fault that abuts another fault,
  and the abutted fault. Neither MUST be blocked because of the abut.
- **FR-002** (story 1): The abut mask MUST apply to coordinate 0 of the
  abutting fault only, as in Python. On the other side, coordinate 0 has no
  value and the displacement is 0.
- **FR-003** (story 1): The kept side MUST come from the side of the stated
  abut: 1 is where the abutted fault is above 0, and -1 is where it is below 0.
  The side is required. An abut with no side MUST give an error. The engine
  does not infer the side from the data, because an inferred side can change
  when the abutted fault is solved again.
- **FR-004** (story 1): Where the abutted fault has no value at a point, the
  plane through the fault centre with the fault normal of the abutted fault MUST
  give the side. The centre and the normal are those that the engine uses for
  the abutted fault (spec 019).
  The plane and the field MUST give the same side. Python measures the plane
  distance with the opposite sign of the fault field, so it keeps the other
  side outside the support of the abutted fault. This spec fixes that defect
  and adds it to the list of differences of spec 019 FR-002. Before the plan
  is accepted, the golden case MUST be measured with both signs, and a Python
  run MUST confirm the defect.
- **FR-005** (story 1): The abut MUST NOT change the instructions or the solve
  of the abutting fault frame, as in Python.
- **FR-006** (story 1): The abut MUST work for fault frames of method FDI, PLI
  and P2 (spec 021), as the abutting fault and as the abutted fault.
- **FR-007** (story 2): The engine MUST restore the data of a foliation that an
  abutting fault acts on, with the abut mask applied, and build it, for FDI,
  PLI and P2.
- **FR-008** (story 3): An edit of the side, or an add or a removal of an abut,
  MUST apply the new abut mask and solve the features that the abutting fault
  acts on. It MUST NOT solve a fault frame.
  When the abutted fault gets a new solve, the abutting fault frame MUST get
  only a new abut mask, as for a cut (spec 018), because the abut does not
  change the solve of the frame (FR-005). This changes the impact table of
  spec 016, and the cascade updates it.
- **FR-009** (story 3): The engine MUST accept edits of the abuts of a fault:
  add, remove and change of the side.
- **FR-010** (story 1): When the median of the abutted fault value at the data
  points of the abutting fault is not on the kept side, the update report MUST
  give a warning that names the two faults and the side. This is the rule that
  Python uses to infer a side.
- **FR-011** (story 4): The engine MUST read the abutted fault at a point with
  the faults that displace it (spec 022) and with its own regions, as in
  Python.
- **FR-012** (story 5): The engine MUST save and read the solved fields of a
  model with abuts. A load MUST apply the abut masks with no solve.
- **FR-013** (story 1): The displacement query of spec 019 MUST obey the abut
  masks: 0 on the other side.
- **FR-014** (story 1): The Rust path MUST NOT need Python.
- **FR-015** (story 1): An abut that the engine cannot build MUST give a block
  with a reason that names the fault and the abutted fault. Splays and domain
  faults stay blocked.

## Success criteria

- **SC-001**: For `ex_fault_2_fault_network`, the instructions of the two fault
  frames are equal to those of Python ("equal" as in SC-001 of spec 019),
  except for the differences of FR-002 of spec 019.
- **SC-002**: For `ex_fault_2_fault_network`, the mask of no value of each frame
  coordinate of each fault agrees with the reference at 100 % of the grid
  points that are farther than 1e-3 times the largest box side from the surface
  of `fault_2` and from the edge of the support of a fault.
- **SC-003**: For `ex_fault_2_fault_network`, each point of the reference
  surface of coordinate 0 of `fault_1` is at most 1e-3 times the largest box
  side from the surface of the engine.
- **SC-004**: A model with 1 abutting fault of displacement other than 0, 1
  abutted fault and 1 foliation has at least 1 test with a stated expected
  result for each of: the displacement on the two sides, the unit ids on the
  two sides, and side 1 against side -1.
  This spec also adds a new golden case, made by Python, with an abutting
  fault that has a displacement and acts on a foliation.
- **SC-005**: Each edit of FR-008 and FR-009, and the data edits of story 3,
  have 1 test of the features that are solved and of the frames that are not
  solved.
- **SC-006**: A model with 3 faults, where 1 younger fault displaces the
  abutted fault, has at least 1 test of the abut mask with a stated expected result.
- **SC-007**: An abutting fault with a PLI frame and an abutted fault with a P2
  frame have at least 1 test each with a stated expected result.
- **SC-008**: For 1 model with an abut, save and load give 0 solves, identical
  unit ids, and each value and displacement within 1e-8 times the largest box
  side.
- **SC-009**: In a model with an abut, a change of the side gives 0 solved fault
  frames and solves only the features that the abutting fault acts on.

## Risks

- The golden case has displacement 0. It proves the masks only.
- The side refers to the sign of coordinate 0 of the abutted fault. With no
  normal data, spec 019 sets the sign of the normal by a fixed rule (difference
  5 of FR-002 of spec 019). For such a fault, a side from a version 2 recipe
  can keep the other side than in Python. The golden case has gradient data on
  both faults.
- A fix of the plane sign (FR-004) can move the mask of the golden case near
  the edge of the support of the abutted fault.
- The behaviour of the plane sign comes from a read of the Python code. No run
  has confirmed it.

## Out of scope

- Splays (spec 024), domain faults and `regions` entries.
- The choice between abut and splay from the angle between two faults, as the
  Python data processor does.
- A change of the recipe format, except where a clarification asks for it.
- A change of Python `GeologicalModel`.
- Folds, surfaces, block model export, a Python object over the engine and a
  command line.

## Dependencies

- Spec 019 (fault build) and spec 020 (history, stated relations and restore
  order).
- Spec 021 (PLI and P2 fault frames), for FR-006 and SC-007.
- Spec 022 (faulted fault), for story 4.

## Clarifications

No session yet. The open items are the 4 markers above: in the side rule, the
plane rule, the edit rule and the golden case criterion.

### Session 2026-12-10 (gap mode)

- 2026-12-10: Q: Must the recipe permit an abut with no side, inferred from the data? A: No. The side stays required; an abut with no side is an error (FR-003).
- 2026-12-10: Q: Python keeps the other side outside the support of the abutted fault. Copy or fix? A: Fix it and list it as a difference from Python. Before the plan is accepted, measure the golden case with both signs and confirm the defect with a Python run (FR-004).
- 2026-12-10: Q: When the abutted fault gets a new solve, does the abutting frame get a new solve? A: No. Only a new abut mask, as for a cut. The cascade updates the impact table of spec 016 (FR-008).
- 2026-12-10: Q: Must this spec add a new golden case with an abutting fault that has a displacement? A: Yes, made by Python, with a foliation (SC-004).
