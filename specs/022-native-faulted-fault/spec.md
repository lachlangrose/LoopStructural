# Feature spec: Build faulted faults in the Rust engine

**Feature**: `022-native-faulted-fault` | **Created**: 2026-12-10 | **Status**: Draft

**Input**: Step 5 of the Rust-only modelling workflow: a younger fault displaces
an older fault. The engine builds the frame of the older fault from data that
the younger faults restore. It moves the older fault with the younger faults.
It restores the features that both faults act on in the correct order. It does
this with no Python.

<!--
A spec says WHAT the user needs and WHY. It does not say HOW.
Write in ASD-STE100 Simplified Technical English.
-->

## Context

These facts are from the branch `feat/019-native-fault` (spec 019 on top of
spec 020) at `22c1ccf4`, and from the Python code in `LoopStructural/`.

- The history file states that a fault displaces an older fault: the older
  fault lists the younger fault in its `faults` list (spec 020). The model
  reads this statement. It uses it to sort the restore order of each feature:
  the displacing fault is restored first. A cycle of stated relations is an
  error at load, and the error names the faults.
- The load check of spec 020 rejects a fault that abuts or splays from a fault
  in a later level. It has no such check for "displaces".
- The engine blocks each fault with a non-empty `faults` list, and also each
  fault in such a list, with each feature that depends on them (the blocked
  rule of the engine).
- The fault instructions of spec 019 give each fault an empty list of
  cutters.
- The fault kernel (spec 007) can already evaluate a fault that other faults
  displace. It reads the frame of the older fault at the point restored
  through the younger faults. It moves the point only by the displacement of
  the older fault. A list of faults that are already restored prevents a
  second restore through the same fault.
- Python builds a faulted fault as a faulted foliation. A read of the code
  shows this:
  - The frame builder gives the fault list to each of the three coordinates.
  - The geometry of the fault (centre, normal, slip and axes) comes from the
    data before the restore.
  - The data rows, also the rows that the geometry adds, are restored through
    the faults of the list before the solve. The vectors are rotated.
  - The restore of a feature also goes through each fault that displaces a
    fault of its list, and so on to the end of the chain, also when the list
    does not name it. Each fault applies once.
- No case of the golden suite (`tests/model_golden/cases`) has a fault with a
  non-empty `faults` list. The fault evaluation tests have the case
  `cutting_faults`: two faults with 40 m displacement, where `fault_0`
  displaces `fault_1`. The two faults are almost parallel and do not cross in
  the box. `ex_advanced_1_map_with_faults` has 6 faults with no stated
  relation.
- `cutting_faults` has no version 2 recipe. Python code in the fault
  evaluation tests builds it. Its stored references
  (`tests/fault_evaluation/data/manifest.json`) have no fault displacements.
- Words used in this spec, with those of specs 016 to 021:
  - **faulted fault**: a fault that one or more younger faults displace.
  - **displacing fault**: a fault that displaces a faulted fault.
  - **chain**: a faulted fault, its displacing faults, the faults that
    displace those, and so on.
  - **closure**: the faults of a list and all faults of their chains.
  - **reference set**: the cases of this spec that SC-001 to SC-003 use. It is
    not the golden suite.

## Decisions before this spec

- A relation between two faults comes only from an explicit statement in the
  history. The order of the history gives no relation between faults (specs
  016 and 020).
- The restore order of a feature follows the stated relations, then the order
  of the history (spec 020, FR-016).
- Spec 019 builds FDI fault frames. Spec 021 adds PLI and P2 fault frames
  before this spec.
- A failed build undoes all pending edits (spec 017).
- The engine reads recipe version 3 only (spec 020).

## User and ownership

This spec serves a Rust application that links the engine.

The engine owns the instructions of a faulted fault, the update and the impact
report. The fault kernel owns the restore. The interpolation methods own the
solve.

## User scenarios and tests

### User story 1: Build a fault that a younger fault displaces (priority: P1)

A user loads a recipe where fault B displaces fault A. The engine builds B,
restores the data of A through B, builds A, and gives values, unit ids and
displacements.

**Why this priority**: it is the smallest faulted fault model, and real fault
networks need it.

**Independent test**: build a model with 2 crossing faults and 1 foliation, and
compare with Python.

**Acceptance scenarios**:

1. **Given** a recipe where fault B displaces fault A, **when** the model is
   updated, **then** B is built before A, and the instructions of A hold the
   data of A restored through B.
2. **Given** the instructions of a faulted fault, **when** they are compared
   with Python, **then** the geometry, the data rows and the jobs agree, except
   for the differences of spec 019.
3. **Given** a built faulted fault, **when** the user evaluates its frame at a
   point, **then** the engine reads the frame at the point restored through the
   displacing faults.
4. **Given** a built model where B displaces A, **when** the user asks for the
   displacement at a point (spec 019 FR-011), **then** the result is the
   displacement of B at the point plus the displacement of A at the point
   restored through B. Each fault counts once.
5. **Given** a foliation that A and B both act on, **when** it is built,
   **then** its data are restored through B first and then through A, and each
   fault applies once.
6. **Given** a faulted fault, **when** the user reads its instructions before
   the displacing faults are built, **then** an error names the displacing
   fault that is not built.

### User story 2: Chains of faults (priority: P1)

A user builds a model where fault C displaces fault B, and fault B displaces
fault A.

**Why this priority**: fault networks have more than two generations of
faults.

**Independent test**: a chain of 3 planar faults with known displacements;
compare the restored data and the surfaces with the expected values.

**Acceptance scenarios**:

1. **Given** a chain of 3 faults, **when** the model is updated, **then** the
   faults are built from the youngest to the oldest.
2. **Given** a chain of 3 faults, **when** the data of A are restored, **then**
   they go through the closure of the list of A in the restore order, and each
   fault applies once.
3. **Given** a fault that two faults of one level displace, **when** it is
   built, **then** the order of the two displacing faults is the restore order
   of spec 020.
4. **Given** stated relations that make a cycle, **when** the recipe is loaded,
   **then** an error names the faults of the cycle (spec 020).
5. **Given** a fault in a later level that displaces a fault in an earlier
   level, **when** the recipe is loaded, **then** an error names the two
   faults.
6. **Given** two faults of one level where one displaces the other, **when**
   the recipe is loaded, **then** the recipe is accepted.

### User story 3: Edit and update (priority: P1)

A user edits a fault of a chain. The update solves only what the edit affects,
and the impact report names it.

**Why this priority**: an edit of a young fault must not leave an old fault
that is wrong, and must not solve faults that do not change.

**Independent test**: in a model with a chain of 2 faults and 1 foliation, edit
each fault and check the impact report and the solved features.

**Acceptance scenarios**:

1. **Given** a built model where B displaces A, **when** a data value or a
   setting of B changes, **then** the update solves B, A and each feature that
   B or A acts on.
2. **Given** a built model where B displaces A, **when** the displacement, the
   profile or the steps of B change, **then** the update solves A and each
   feature that B or A acts on, and not the frame of B.
3. **Given** a built model where B displaces A, **when** a data value or a
   setting of A changes, **then** the update solves A and the features that A
   acts on, and not B.
4. **Given** a built model, **when** a "displaces" statement is added or
   removed, **then** the update solves the faulted fault and the features
   that it acts on, and the impact report names them.
5. **Given** a pending edit of B, **when** the user asks for the impact report,
   **then** it names A and each feature that depends on A, with the reason.
6. **Given** an update that fails in the solve of A, **when** the update
   stops, **then** all pending edits are undone, and the error names A and the
   coordinate.
7. **Given** a model with pending edits, **when** an edit adds a "displaces"
   statement that makes a cycle or that breaks FR-009, **then** the edit fails
   with an error that names the faults. The definition does not change, and
   the earlier pending edits stay (spec 016 FR-006).

### User story 4: Save and load (priority: P2)

A user saves a built model with a faulted fault and loads it again without a
solve.

**Why this priority**: a user can solve again until this works.

**Independent test**: save, load and compare.

**Acceptance scenarios**:

1. **Given** a built model with a chain of 2 faults, **when** it is saved with
   its solved fields and loaded, **then** it is not solved again, and gives the
   same values, unit ids and displacements.

### Edge cases

- A displacing fault that is blocked: the faulted fault is blocked, with each
  feature that depends on it.
- A displacing fault with zero displacement: it moves no data of the faulted
  fault, as in Python.
- A faulted fault whose data are all outside the displacing fault: the data do
  not move, and the fault is built.
- A displacing fault that a "displaces" statement names, but that is in an
  earlier level than the faulted fault: see FR-009.
- A fault of the closure of a feature that the explicit list of that feature
  does not name: see FR-005.
- A faulted fault that also abuts or splays from a fault: this spec blocks it.
  Spec 023 builds the abut case. Spec 024 builds the splay case.
- A "displaces" statement that names a feature that is not a fault: the error
  of spec 016 for a relationship to an event of a wrong kind.
- A fault that names itself in its `faults` list: the cycle error of
  spec 020 FR-015.
- A faulted fault that an unconformity cuts: the cut applies to the faulted
  fault as in spec 019.
- A data row that a displacing fault moves out of the support of the faulted
  fault: the support grows as in Python.
- A chain of more than 64 faults: it builds, with no limit on the length.

## Requirements

### Functional requirements

- **FR-001** (story 1): The engine MUST build a fault with a non-empty
  `faults` list. Such a fault MUST NOT be blocked for this reason.
- **FR-002** (story 1): The engine MUST build each displacing fault before the
  fault that it displaces.
- **FR-003** (story 1): The instructions of a faulted fault MUST get the
  geometry (centre, normal, slip and axes) from the data before the restore.
- **FR-004** (story 1): The support of a faulted fault MUST include the data
  after the restore, as in Python.
- **FR-005** (story 2): The restore of a feature MUST go through the closure of
  its list, in the restore order of spec 020.
- **FR-006** (story 1): The engine MUST evaluate the frame of a faulted fault
  at the point restored through the closure of its list. It MUST move a point
  only by the displacement of that fault.
- **FR-007** (story 1): The instructions of a faulted fault MUST give an error
  that names a displacing fault that is not built.
- **FR-008** (story 1): A faulted fault MUST support the methods that spec 021
  supports for fault frames.
  These are FDI, PLI and P2. The parity with Python uses FDI. PLI and P2
  have tests with a stated expected result.
- **FR-009** (story 2): The engine MUST check each "displaces" statement
  against the history, at load and at each edit.
  A statement where a fault displaces a fault in a later level (an older
  fault displaces a younger one) MUST give an error that names the two faults,
  as for abut and splay in spec 020 FR-015. Two faults of one level stay
  accepted. This changes spec 020 FR-015 and its load check (plan D4).
- **FR-010** (story 3): An edit of the data or of the settings of a displacing
  fault MUST make stale its frame. It MUST also make stale each fault that it
  displaces, directly or through other faults. It MUST also make stale each
  feature that one of these faults acts on. An edit of the geometry updates of
  the displacing fault (spec 019 FR-015) is a settings edit for this rule.
- **FR-011** (story 3): An edit of the displacement, the profile or the steps
  of a displacing fault MUST make stale each faulted fault that it displaces
  and the features of FR-010. It MUST NOT make stale the frame of the edited
  fault.
- **FR-012** (story 3): An edit of a faulted fault MUST NOT make stale a fault
  that displaces it.
- **FR-013** (story 3): The engine MUST accept edits that add or remove a
  "displaces" statement. The edit MUST make stale the faulted fault and the
  features that it acts on. The cycle check (spec 020 FR-015) and the check
  of FR-009 MUST run at load and at each edit. An edit that fails a check MUST
  fail and change nothing (spec 016 FR-006).
- **FR-014** (story 3): The impact report MUST name each stale fault and
  feature of FR-010 to FR-013 with its reason.
- **FR-015** (story 4): The engine MUST save and read the solved fields and the
  stated relations of a model with faulted faults.
- **FR-016** (story 1): The Rust path MUST NOT need Python.
- **FR-017** (story 1): Abut, splay, domain fault and `regions` entries MUST
  stay blocked in this spec as in spec 019. Spec 023 builds abutting faults,
  also an abutting fault that a younger fault displaces. Spec 024 builds
  splays.
- **FR-018** (story 1): The instructions of a faulted fault MUST restore the
  data rows, also the rows that the geometry adds, through the closure of its
  list.
- **FR-019** (story 1): The restore of a data row MUST rotate its vectors.
- **FR-020** (story 1): The instructions of a faulted fault MUST agree with
  Python, except for the differences of spec 019 FR-002.
- **FR-021** (story 2): In the restore of a feature, each fault of the closure
  MUST apply once.
- **FR-022** (story 2): A fault of the closure that an explicit list of the
  feature does not name MUST also restore the feature, as Python does.
- **FR-023** (story 2): For a fault of FR-022, the engine MUST give a warning
  that names that fault, only when the list is an explicit list of a foliation
  (an `acts_on` list or the list of a free feature). The `faults` list of a
  faulted fault MUST NOT give this warning. Example: in a chain where C
  displaces B and B displaces A, and the list of A names only B, no warning is
  given.
- **FR-024** (story 1): The displacement query of spec 019 FR-011 MUST use the
  rule of FR-006. Each fault MUST count once in the sum.

## Success criteria

- **SC-001**: For each case of the reference set, the instructions of each
  faulted fault are equal to those of Python ("equal" as in SC-001 of spec
  019), except for the differences of spec 019 FR-002. The comparison uses
  displacing fault frames that Python solved.
  The reference set has 2 cases. The first is `cutting_faults`, with a
  version 3 recipe exported from its Python build. The second is one new
  analytic case with 2 crossing planar faults and a foliation. Python makes
  the references of both cases, also new displacement references for
  `cutting_faults`.
- **SC-002**: For the reference set, 100 % of the unit ids agree with the
  stored reference ids. This applies to the reference points that are farther
  than 1e-3 times the largest box side from a unit boundary, a cut or a fault.
- **SC-003**: For the reference set, each solved displacement differs from the
  Python reference by at most 1e-3 times the fault displacement. This applies
  to the points that are farther than 1e-3 times the largest box side from a
  fault surface.
- **SC-004**: For a chain of 3 planar faults with known displacements, each
  restored data point of the oldest fault differs from the expected position
  by at most 1e-6 times the largest fault displacement.
- **SC-005**: In a model where B displaces A and 1 foliation is faulted by both,
  an edit of the data of B gives 3 solved features, an edit of the
  displacement of B gives 2, and an edit of A gives 2.
- **SC-006**: Each edit of FR-010 to FR-013 has 1 test of the stale features
  and of the impact report.
- **SC-007**: For 1 model with a chain of 2 faults, save and load give 0
  solves, identical unit ids, and each value and displacement within 1e-8
  times the largest box side.
- **SC-008**: A cycle of 3 stated relations gives 1 error at load that names
  the 3 faults.
- **SC-009**: For each method of FR-008 other than FDI, 1 faulted fault has at
  least 1 test with a stated expected result.
- **SC-010**: The level check of FR-009 has 2 tests: in 1 test, a fault in a
  later level that displaces a fault in an earlier level gives 1 error that
  names the 2 faults; in 1 test, 2 faults of one level are accepted.
- **SC-011**: 1 case of the reference set builds from the recipe to values
  with no Python (FR-016).
- **SC-012**: Abut, splay, domain fault and `regions` entries each have 1 test
  that shows that they stay blocked in this spec (4 tests, FR-017).
- **SC-013**: The warning of FR-023 has 2 tests: in 1 test, a foliation list
  gives 1 warning that names the fault; in 1 test, the `faults` list of A in a
  chain of 3 faults gives 0 warnings.
- **SC-014**: A chain of 65 faults has 1 test that shows that it builds.
- **SC-015**: The edit checks of FR-013 have 2 tests: an edit that makes a
  cycle and an edit that breaks FR-009. Each edit fails with 1 error, and the
  definition does not change.

## Risks

- No stored reference has a faulted fault. The new references come from the
  Python code of today. A defect in that code moves to the references.
- The closure rule of FR-022 can restore a feature through a fault that its
  explicit list does not name. A user can find this result unexpected.
- The geometry of Python comes from the data before the restore, not from the
  restored data. The engine copies this. A change needs a decision of the maintainer.
- The support growth of a faulted fault in Python comes from a read of the
  code. No run has confirmed it.
- An edit of a young fault solves all older faults of its chain. The time of
  the update grows with the length of the chain.

## Out of scope

- Abutting faults (spec 023), also a faulted fault that abuts a fault, and
  splays (spec 024).
- Domain faults and `regions` entries.
- A relation between faults that the engine derives from the history order or
  from the geometry.
- Folds and faulted folds.
- A change of the Python `GeologicalModel`.

## Dependencies

- Spec 019 (fault build): fault frames, faulted foliations, fault edits and
  the displacement query.
- Spec 020 (geological history): the "displaces" statement, the restore order
  and the cycle check.
- Spec 021 (PLI and P2 fault frames): the methods of a fault frame.
- Spec 020 is built. This spec builds the level check of FR-009. The FR-015
  of spec 020 and its plan D4 have a note (cascade of 2026-12-10).
- `ROADMAP.md` MUST record the decision of FR-009 and the warning rule
  of FR-023 when this spec is planned. The coordinator updates `ROADMAP.md`.

## Clarifications

### Session 2026-12-10 (gap mode)

- 2026-12-10: Q: A fault of the closure that the explicit list of a feature does not name: restore through it? A: Yes, as Python does, with a warning that names the fault (FR-022, FR-023).
- 2026-12-10: Q: Which methods can build a faulted fault? A: FDI, PLI and P2. Python parity uses FDI; PLI and P2 have tests with a stated expected result (FR-008).
- 2026-12-10: Q: An older fault displaces a younger one: error, warning or accepted? A: An error, as for abut and splay in spec 020 FR-015. Two faults of one level stay accepted (FR-009).
- 2026-12-10: Q: Which cases are the reference set? A: `cutting_faults` with a version 3 recipe from its Python build. Also one new analytic case with 2 crossing planar faults and a foliation (SC-001).

### Session 2026-12-10 (review)

- 2026-12-10: Q: Where does the check go that an older fault must not displace a younger one? A: Into spec 020 by a cascade (spec 020 FR-015, plan D4 and tasks). This spec depends on it (FR-009, Dependencies).
- 2026-12-10: Q: Does the closure warning apply to the `faults` list of a faulted fault? A: No. It applies only to the explicit lists of foliations (`acts_on` and free features). A list that names only the direct displacing fault gives no warning (FR-023).
- 2026-12-10: Q: `cutting_faults` has no version 2 recipe and no displacement references. What does the reference set use? A: A version 3 recipe exported from the Python build, and new displacement references made with Python. SC-001 to SC-003 all apply.
- 2026-12-10: Q: Which spec builds an abutting fault that a younger fault displaces? A: Spec 023. Spec 024 builds splays. This spec still blocks both (FR-017).

- 2026-12-10 (cascade): Q: Spec 020 is already built. Who builds the level check of FR-009? A: This spec. Spec 020 gets a note only. This replaces the answer above that put the check into spec 020.
