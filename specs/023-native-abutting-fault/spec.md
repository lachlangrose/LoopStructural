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
    opposite of the sign of the fault field. A Python run on 2026-12-10
    confirms this (see "Before the plan").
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
  - **abut mask**: the points on the kept side.
  - **other side**: the side of the abutted fault that is not kept.

## Decisions before this spec

- A relation between two faults comes only from an explicit statement in the
  history. An abut has a side (spec 020, FR-014).
- An abutted fault is not in a later level than the abutting fault (FR-015 of
  spec 020).
- The engine reads recipe version 3 only (spec 020). The test recipes are the
  golden recipes converted to version 3. The Python references come from the
  version 2 recipes.
- What the Python fault setup does wrong is fixed in the Rust path, and the
  spec lists each difference (spec 019).
- A failed build undoes all pending edits (spec 017).
- Spec 021 adds PLI and P2 fault frames. Spec 022 adds a fault that a younger
  fault displaces. This spec adds the abut to such a fault.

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
8. **Given** a recipe with an abut that has no side, **when** the recipe is
   loaded, **then** the load refuses it with an error that names A and B
   (FR-003).
9. **Given** the median of B at the data points of A is on the other side,
   **when** the model is updated, **then** the report has a warning that names
   A, B and the side (FR-010).
10. **Given** A abuts B and B is blocked, **when** the model is updated,
    **then** A is blocked with a reason that names A and B, and each feature
    that depends on A is blocked (FR-015).
11. **Given** a splay or a domain fault, **when** the model is updated,
    **then** it is blocked, as before (FR-016).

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

### User story 4: Abuts and faulted faults (priority: P2)

A user builds a model where fault C displaces fault B (spec 022), and fault A
abuts B. Or fault C displaces fault A, and A abuts B.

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
4. **Given** C displaces A and A abuts B, **when** the model is updated,
   **then** A is built with the displacement of C and with the abut mask on B,
   and no fault is blocked (FR-017).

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
- An abutting fault that a younger fault displaces (C displaces A, A abuts B):
  the engine builds it (FR-017). Spec 022 gives the faulted fault, and this
  spec adds the abut.
- A splay, a link of a fault that is not an abut or a faulted fault, or a domain
  fault: still blocked, as before (FR-016).

## Requirements

### Functional requirements

- **FR-001** (story 1): The engine MUST build a fault that abuts another fault,
  and the abutted fault. The engine MUST NOT block either fault because of the
  abut.
- **FR-002** (story 1): The abut mask MUST apply to coordinate 0 of the
  abutting fault only, as in Python. On the other side, coordinate 0 has no
  value.
- **FR-003** (story 1): The kept side MUST come from the side of the stated
  abut: 1 is where the abutted fault is above 0, and -1 is where it is below 0.
  A point where the abutted fault is 0 is on neither side, as in Python.
  The side is required. An abut with no side MUST give an error. The engine
  does not infer the side from the data, because an inferred side can change
  when the abutted fault is solved again.
- **FR-004** (story 1): Where the abutted fault has no value at a point, the
  plane through the fault centre with the fault normal of the abutted fault MUST
  give the side. The centre and the normal are those that the engine uses for
  the abutted fault (spec 019).
  The plane and the field MUST give the same side. Python measures the plane
  distance with the opposite sign of the fault field. Thus Python keeps the
  other side outside the support of the abutted fault. This spec fixes that
  defect. This difference is added to the list of differences from Python of
  spec 019 FR-002, which the cascade widens to cover the instructions and the
  evaluation. The section "Before the plan" can change this requirement.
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
  only a new abut mask, as for a cut (spec 018). The reason is that the abut
  does not change the solve of the frame (FR-005).
  The cascade adds these rows to the impact table of spec 016 FR-007:
  - An abut is added, removed, or its side changes: the abutting fault frame
    gets only a new abut mask, with no solve. Each feature that the abutting
    fault acts on gets a new solve.
  - The abutted fault gets a new solve: the same result as the row above.
- **FR-009** (story 3): The engine MUST accept edits of the abuts of a fault:
  add, remove and change of the side.
- **FR-010** (story 1): The engine MUST find the median of the abutted fault
  value at the data points of the abutting fault. When this median is not on
  the kept side, the update report MUST give a warning that names the two
  faults and the side. This is the rule that Python uses to infer a side.
- **FR-011** (story 4): The engine MUST read the abutted fault at a point with
  the faults that displace it (spec 022) and with its own regions, as in
  Python. Where the abutted fault has no value, the plane of FR-004 MUST apply
  to the point as given, not to the point that the displacement of the younger
  fault restores, as in Python.
- **FR-012** (story 5): The engine MUST save and read the solved fields of a
  model with abuts. A load MUST apply the abut masks with no solve.
- **FR-013** (story 1): The displacement query of spec 019 MUST obey the abut
  masks: 0 on the other side.
- **FR-014** (story 1): The Rust path MUST NOT need Python.
- **FR-015** (story 1): An abut that the engine cannot build MUST give a block
  of the abutting fault with a reason that names the fault and the abutted
  fault. The engine cannot build an abut when the abutted fault is blocked, for
  example because it is a splay or a domain fault. Each feature that depends on
  the abutting fault is then blocked.
- **FR-016** (story 1): Splays, links of a fault that are not an abut or a
  faulted fault, and domain faults MUST stay blocked, as before.
- **FR-017** (story 4): The engine MUST build an abutting fault that a younger
  fault displaces (spec 022). The abut mask applies to the abutting fault as
  in FR-002. The displacement of the younger fault applies as in spec 022.

## Success criteria

- **SC-001**: For `ex_fault_2_fault_network`, the instructions of the two fault
  frames are equal to those of Python ("equal" as in SC-001 of spec 019),
  except for the differences of FR-002 of spec 019.
- **SC-002**: For `ex_fault_2_fault_network`, the mask of no value of each frame
  coordinate of each fault agrees with the reference at 100 % of the selected
  grid points. A selected grid point is farther than 1e-3 times the largest box
  side from the surface of `fault_2`. It is also farther than this distance
  from the edge of the support of a fault. Also, the reference `fault_2` has a
  value at it.
- **SC-003**: For `ex_fault_2_fault_network`, each point of the reference
  surface of coordinate 0 of `fault_1` where the reference `fault_2` has a
  value is at most 1e-3 times the largest box side from the surface of the
  engine.
  The points where the reference `fault_2` has no value are not in these 2
  criteria (SC-002, SC-003), because FR-004 changes the side there. SC-010 gives the expected
  result at these points. If "Before the plan" ends with "copy Python", this
  exclusion is removed.
- **SC-004**: A model with 1 abutting fault of displacement other than 0, 1
  abutted fault and 1 foliation has at least 1 test with a stated expected
  result for each of: the displacement on the two sides, the unit ids on the
  two sides, and side 1 against side -1.
  This spec also adds a new golden case, made by Python, with an abutting
  fault that has a displacement and acts on a foliation. For this case, the
  masks of no value, the displacements, the values and the unit ids agree with
  the reference with the tolerances and the selected points of SC-002 and of
  the criterion SC-003, with the same exclusion. The new golden case MUST have
  grid points outside the support of the abutted fault, because
  `ex_fault_2_fault_network` has none (see "Before the plan").
- **SC-005**: Each edit of FR-008 and FR-009, and the data edits of story 3,
  have 1 test of the features that are solved and of the frames that are not
  solved.
- **SC-006**: A model with 3 faults, where 1 younger fault displaces the
  abutted fault, has at least 1 test of the abut mask with a stated expected
  result. These models also have 1 test each with a stated expected result: a
  fault that abuts 2 faults, and an abutted fault that abuts a third fault.
- **SC-007**: An abutting fault with a PLI frame and an abutted fault with a P2
  frame have at least 1 test each with a stated expected result. A PLI
  foliation and a P2 foliation that an abutting fault acts on have 1 test each
  with a stated expected result.
- **SC-008**: For 1 model with an abut, save and load give 0 solves, identical
  unit ids, and each value and displacement within 1e-8 times the largest box
  side.
- **SC-009**: In a model with an abut, a change of the side gives 0 solved fault
  frames and solves only the features that the abutting fault acts on.
- **SC-010**: 1 test uses points outside the support of the abutted fault, for
  side 1 and for side -1. At each point, the kept side agrees with the sign of
  the field of the abutted fault.
- **SC-011**: 1 test has the median of the abutted fault at the data points of
  the abutting fault on the other side. The report has 1 warning that names
  the two faults and the side.
- **SC-012**: A model with 3 faults, where 1 younger fault displaces the
  abutting fault, has at least 1 test of the abut mask and the displacement
  with a stated expected result.
- **SC-013**: 1 test each shows the block and its reason for: an abut on a
  blocked abutted fault, a splay and a domain fault.

## Risks

- The golden case has displacement 0. It proves the masks only.
- The side refers to the sign of coordinate 0 of the abutted fault. With no
  normal data, spec 019 sets the sign of the normal by a fixed rule (difference
  5 of FR-002 of spec 019). For such a fault, a side from a version 2 recipe
  can keep the other side than in Python. The golden case has gradient data on
  both faults.
- A fix of the plane sign (FR-004) can move the mask of the golden case near
  the edge of the support of the abutted fault.
- The golden case has no points outside the support of the abutted fault, so
  it cannot show the plane sign. A Python run on 2026-12-10 confirms the
  defect on a synthetic case (see "Before the plan"). The new golden case of
  the criterion SC-004 and the test of SC-010 cover these points.

## Out of scope

- Splays (spec 024), domain faults and `regions` entries.
- The choice between abut and splay from the angle between two faults, as the
  Python data processor does.
- A change of the recipe format.
- A change of Python `GeologicalModel`.
- Folds, surfaces, block model export, a Python object over the engine and a
  command line.

## Dependencies

- Spec 019 (fault build) and spec 020 (history, stated relations and restore
  order).
- Spec 021 (PLI and P2 fault frames), for FR-006 and SC-007.
- Spec 022 (faulted fault), for story 4 and FR-017.
- Required cascade into spec 019: widen FR-002 so that its one list of
  differences from Python covers the instructions and the evaluation. Add the
  plane sign of FR-004 to this list.
- Required cascade into spec 016 (built): add the rows of FR-008 to the impact
  table of FR-007. Record this change of a built spec in `ROADMAP.md`.
- Required cascade into spec 022: FR-017 and its edge case change, because this
  spec builds an abutting fault that a younger fault displaces.

## Before the plan

Do this step before the plan is accepted:

1. Run Python on `ex_fault_2_fault_network`.
2. For each sign of the plane distance, count the grid points where the mask of
   coordinate 0 of `fault_1` is different from the reference.
3. Record the two counts in this spec.
4. If the run confirms the defect, FR-004 stays: the engine fixes the defect.
5. If the run does not confirm the defect, remove the difference: the engine
   copies the plane rule of Python. The difference is not added to FR-002 of
   spec 019, and the exclusion of SC-002 and SC-003 is removed.

Result (2026-12-10): the run confirms the defect.

- Code read: `LoopStructural/utils/regions.py` lines 76-78 calculate the
  distance as (centre - point) . normal. `PositiveRegion` (lines 100-103) and
  `NegativeRegion` (lines 121-124) use this distance only where the value of
  the abutted fault is not a number. `add_abutting_fault`
  (`_fault_segment.py` lines 880-889) gives the fault normal and the fault
  centre of the abutted fault. The recipe loader (`_recipe_loader.py` line
  224) maps side 1 to the positive region.
- Golden case `ex_fault_2_fault_network` (`fault_1` abuts `fault_2` on side
  -1), grid of 100 x 100 x 50 points: 0 of 500000 points are outside the
  support of `fault_2`. The mask of coordinate 0 of `fault_1` has 0
  differences from the reference with the Python sign, and 0 differences with
  the opposite sign. Thus this case cannot show the defect.
- Synthetic case: B is the plane x = 5 with normal +x and a short support. A
  is the plane y = 8 and extends past the support of B. At (8, 8, 5), outside
  the support of B and on the positive side of B, Python removes A for side 1
  and keeps A for side -1. At (8, 4, 5), inside the support and on the same
  side, side 1 keeps A. Thus the kept side changes at the edge of the support
  of B.
- Conclusion: FR-004 stays. The engine fixes the sign. The difference goes
  into the list of spec 019 FR-002 (item 7). The golden case has no points
  outside the support of the abutted fault, so the new golden case of SC-004
  must have such points. The synthetic case is a test with a stated expected
  result (SC-010).

## Clarifications

### Session 2026-12-10 (gap mode)

- 2026-12-10: Q: Must the recipe permit an abut with no side, inferred from the data? A: No. The side stays required; an abut with no side is an error (FR-003).
- 2026-12-10: Q: Python keeps the other side outside the support of the abutted fault. Copy or fix? A: Fix it and list it as a difference from Python. Before the plan is accepted, measure the golden case with both signs and confirm the defect with a Python run (FR-004).
- 2026-12-10: Q: When the abutted fault gets a new solve, does the abutting frame get a new solve? A: No. Only a new abut mask, as for a cut. The cascade updates the impact table of spec 016 (FR-008).
- 2026-12-10: Q: Must this spec add a new golden case with an abutting fault that has a displacement? A: Yes, made by Python, with a foliation (SC-004).

### Session 2026-12-10 (review)

- 2026-12-10: Q: Where does the measurement of the plane sign go? A: Out of FR-004 into the section "Before the plan". If Python confirms the defect, FR-004 stays; if not, the engine copies the plane rule of Python and the parity exclusion is removed.
- 2026-12-10: Q: Where is the plane-sign difference recorded? A: In spec 019 FR-002, which the cascade widens to one list of differences in the instructions and the evaluation (FR-004, Dependencies).
- 2026-12-10: Q: Does this spec build an abutting fault that a younger fault displaces? A: Yes. Spec 022 gives the faulted fault; this spec adds the abut. The cascade updates FR-017 of spec 022 and its edge case (FR-017, SC-012).
