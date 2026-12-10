# Feature spec: Domain faults and `regions` entries in the Rust engine

**Feature**: `026-native-domain-faults-regions` | **Created**: 2026-12-10 | **Status**: Draft

**Input**: Build domain faults and `regions` entries from the recipe with no
Python. A domain fault is a surface that divides the model into domains and
has no displacement. A `regions` entry limits the volume where a foliation or a
fault has a value or acts.

<!--
A spec says WHAT the user needs and WHY. It does not say HOW.
Write in ASD-STE100 Simplified Technical English.
-->

## Context

These facts are from the branch `feat/019-native-fault`.

- The recipe has the feature kind `domain_fault`. Its keys are `name`,
  `settings`, `faults`, `cut_by` and `regions`. It has no `data_source` key.
- Python builds a domain fault as one scalar field from the rows of the model
  table that have the name of the domain fault. The domain fault has no frame
  and no displacement. When Python loads a recipe, a domain fault limits
  another feature only through a `cut_by` entry of that feature, at value 0.
  The recipe writer of Python writes the crop of a domain fault in this form.
  Without a recipe, Python crops each earlier feature down to the first
  unconformity or domain fault.
- A `regions` entry has a kind (`everywhere`, `positive` or `negative`), and
  for a sign kind a source feature and an optional point and vector. Python
  keeps a point where the source has a value of the correct sign. Where the
  source has no value, the side comes from the distance to the point along the
  vector. If the recipe gives no point, Python takes the first query point
  where the source is below 0. If the recipe gives no vector, Python takes the
  horizontal gradient of the source at that point. Thus the result can depend on
  the order of the query points.
- In Python, a region on a foliation limits where the foliation has a value.
  A region on a fault limits where the fault displaces. A region does not change
  the data or the solve of the feature that has it.
- The Python native build rejects each region that is not an unconformity cut.
  Thus the Python references for this spec come from the pure Python path.
- The engine records `regions` entries as relationships, accepts edits that add
  or remove them, and reports their impact (spec 016).
- The engine blocks each domain fault, each feature with a `regions` entry, and
  each feature with a cut whose source is not a foliation. Thus each feature
  that a domain fault crops is blocked. The history gives no data source to a
  domain fault.
- The evaluation of the engine supports two kinds of region: the side of an
  unconformity surface of any field, and the positive or negative side of a
  fault frame with a point and a vector. It has no sign region whose source is
  a foliation or a domain fault.
- The history of spec 020 has no domain fault event. A domain fault is a free
  feature of spec 020 (OP5): it keeps its explicit `faults`, `cut_by` and
  `regions`.
- No case of the golden suite (spec 008) has a domain fault or a `regions`
  entry. The fault evaluation suite of spec 003 has one domain fault case,
  `onlap_domain`.
- Words used in this spec, with those of specs 016 to 020:
  - **domain fault**: a declared feature of kind `domain_fault`.
  - **domain**: the volume on one side of a domain fault.
  - **crop**: a `cut_by` entry whose source is a domain fault.
  - **region entry**: one item of the `regions` list of a feature.
  - **region source**: the feature that a sign region entry names.

## Decisions before this spec

- A relation comes only from an explicit statement in the recipe, except the
  relations that spec 020 derives from the history. An explicit list wins over
  the position (specs 016 and 020).
- A change of a cut or a region changes only where a feature has a value. It
  needs no new solve. A cut or region on a fault makes a new solve of each
  feature that the fault acts on (spec 016).
- A part that the engine does not support is a clear error or a blocked
  feature. There is no Python fallback (specs 016 and 017).
- Domain faults get their own spec. `regions` entries get a later spec (specs
  018 and 019, `ROADMAP.md`). This spec takes both, because both are limits on
  where a feature has a value.
- A failed build undoes all pending edits (spec 017).

## User and ownership

This spec serves a Rust application that links the engine.

The engine owns the domain fault instructions, the crops, the region entries,
the update and the report. The interpolation methods own the solve.

## User scenarios and tests

### User story 1: Build a model with a domain fault (priority: P1)

A user loads a recipe with a domain fault and the features that it crops. The
engine builds the domain fault, crops the features and gives values and unit
ids. Python does not run.

**Why this priority**: a domain fault is the usual way to model two blocks with
different stratigraphy. It is the first use of this spec.

**Independent test**: build one reference case with a domain fault and two
groups, and compare the instructions and the unit ids with Python.

**Acceptance scenarios**:

1. **Given** a recipe with a domain fault, **when** the engine makes its
   instructions, **then** they are equal to those of Python, and no solve runs.
2. **Given** a domain fault, **when** the model is updated, **then** the
   domain fault is built before each feature that it crops.
3. **Given** a feature with a crop, **when** the model is evaluated, **then**
   the feature has a value only on the side that the crop keeps.
4. **Given** two groups, each cropped to one side of a domain fault, **when**
   the user asks for unit ids, **then** each point gets the unit of the group of
   its domain.
5. **Given** a domain fault with a `faults` list or a `cut_by` entry, **when**
   the model is updated, **then** the domain fault is faulted or cut as a
   foliation is (specs 018 and 019).
6. **Given** a built domain fault, **when** the user asks for its values,
   **then** the engine gives them. The domain fault displaces no point.

### User story 2: Limit a feature with region entries (priority: P1)

A user adds `regions` entries to a foliation or a fault. The engine gives the
foliation values only inside its regions, and moves points by the fault only
inside its regions.

**Why this priority**: region entries are the last reason that the engine
blocks a foliation or an independent fault.

**Independent test**: build one reference case with a positive and a negative
region, and compare the values and the unit ids with Python.

**Acceptance scenarios**:

1. **Given** a foliation with an `everywhere` entry, **when** it is evaluated,
   **then** its values are the same as with no entry.
2. **Given** a foliation with a `positive` or `negative` entry, **when** it is
   evaluated, **then** it has a value only where the region source has that
   sign.
3. **Given** a point where the region source has no value, **when** the
   feature is evaluated, **then** the side comes from the point and the vector
   of the entry.
4. **Given** a fault with a region entry, **when** the model is updated,
   **then** the fault moves points only inside the region, and the features that
   it acts on use the restored data of this limited fault.
5. **Given** a region source that is blocked, or of a kind that this spec does
   not support, **when** the model is updated, **then** the feature with the
   entry is blocked, with each feature that depends on it, and the report names
   them.

### User story 3: Edit and update (priority: P2)

A user edits a built model with a domain fault or region entries. The update
solves only what the edit affects.

**Why this priority**: it is the reason to hold a model in memory.

**Independent test**: in a model with a domain fault, two cropped groups and a
foliation with a region, edit each part and check the update report.

**Acceptance scenarios**:

1. **Given** a built model, **when** a data value or a setting of a domain
   fault changes, **then** the update solves the domain fault only. The cropped
   features get new extents and no solve.
2. **Given** a built model, **when** a crop or a region entry of a foliation is
   added, removed or changed, **then** no solve runs, and the extent of that
   foliation changes.
3. **Given** a built model, **when** a region entry of a fault is added,
   removed or changed, **then** the update solves the features that the fault
   acts on, and not the fault frame.
4. **Given** a built model, **when** a domain fault crops a fault and the
   domain fault changes, **then** the update solves the features that the fault
   acts on (spec 019).

### User story 4: Save and load (priority: P2)

A user saves a built model with a domain fault and region entries, and loads
it again without a solve.

**Why this priority**: a user can solve again until this works.

**Independent test**: save, load and compare.

**Acceptance scenarios**:

1. **Given** a built model with a domain fault and region entries, **when** it
   is saved with its solved fields and loaded, **then** it is not solved again,
   and gives the same values, points with no value and unit ids.

### Edge cases

- A domain fault with no data rows: the update fails, and the error names the
  domain fault.
- A domain fault that crops no feature: it is built and evaluated.
- A feature cropped by two domain faults: it has a value only where both crops
  keep it.
- A domain fault that is the function of a group: an error, as for each feature
  that is not a foliation (spec 020).
- A region entry that names the feature itself, or a feature that depends on
  the feature: an error of the cycle check (spec 016).
- A sign region entry with no source: a load error that names the entry.
- A region source with no point of the needed sign, and no point in the entry:
  the update fails, and the error names the feature and the entry. Python fails
  in this case too.
- A point on the zero surface of a region source is outside the region, for
  both signs, as in Python.
- A cropped feature with no point left that has a value: the update succeeds
  (spec 018).
- A region entry on a fold frame, a folded feature or a splay host: the feature
  stays blocked. A later spec.

## Requirements

### Functional requirements

- **FR-001** (story 1): The engine MUST make the instructions of a domain fault
  from the recipe and its data, with no part from the caller. The data are the
  rows of the model table that have the name of the domain fault.
  [NEEDS CLARIFICATION: Where does a domain fault get its data? Recommended:
  only the rows of the model table with its name, as Python, because the recipe
  has no `data_source` key for a domain fault, and a new key changes the recipe
  format.]
- **FR-002** (story 1): The instructions of a domain fault MUST agree with
  Python ("equal" as in SC-001 of spec 017). A difference MUST be accepted by
  the maintainer and listed in this requirement.
- **FR-003** (story 1): A domain fault MUST support the methods that a
  foliation supports (FDI, PLI and P2), its `faults` list (spec 019) and its
  `cut_by` entries (spec 018).
- **FR-004** (story 1): A `cut_by` entry whose source is a domain fault MUST
  limit the feature as a cut by a foliation does (spec 018). The source can be
  a domain fault of any supported method.
- **FR-005** (story 1): The engine MUST derive crops only from explicit
  `cut_by` entries. It MUST NOT crop a feature by the position of the domain
  fault in the history.
  [NEEDS CLARIFICATION: Does a domain fault get a history event that crops
  features by position, as for the unconformities of spec 020? Recommended: no,
  only explicit `cut_by` entries in this spec, because the Python recipe loader
  and the converter of spec 020 already use explicit crops, and a new event
  changes the recipe format.]
- **FR-006** (story 1): A domain fault MUST NOT displace a point and MUST NOT
  be a unit of the unit id query. The unit id query MUST use the group
  functions with their crops and regions applied (spec 020).
- **FR-007** (story 2): The engine MUST apply `everywhere`, `positive` and
  `negative` region entries to a foliation, a domain fault and a fault, as
  Python does. A region entry MUST NOT change the data or the solve of the
  feature that has it.
- **FR-008** (story 2): A region source MUST be a foliation, a domain fault or a
  fault. For a fault, the sign comes from the fault surface coordinate. A source
  of another kind MUST block the feature that has the entry, and the report MUST
  name the entry.
- **FR-009** (story 2): If a sign region entry has no point or no vector, the
  engine MUST set them one time from the solved source, by a fixed rule that does
  not depend on the query points. The plan MUST state the rule.
  [NEEDS CLARIFICATION: Which rule sets a missing point and vector? Python takes
  the first query point below 0 and the horizontal gradient there, so its
  result depends on the query. Recommended: the point of the source data
  closest to the zero surface, and the horizontal gradient there, listed as a
  difference of FR-002, because a model must give the same value for a point
  in each query.]
- **FR-010** (story 2): A region entry on a fault MUST limit where the fault
  displaces, for the displacement query (spec 019 FR-011) and for the restored
  data of the features that it acts on.
- **FR-011** (story 3): An update MUST solve only the features that the pending
  edits affect with a new solve (spec 016). An edit of a crop or a region entry
  of a foliation or a domain fault MUST NOT start a solve.
- **FR-012** (story 4): The engine MUST save and read the solved fields of
  domain faults, and the point and vector that FR-009 sets.
- **FR-013** (stories 1 and 2): A domain fault, a crop and a region entry that
  the engine can build MUST NOT block a feature. This changes the edge cases of
  spec 018 ("A foliation with a `regions` entry stays blocked") and spec 019 ("A
  fault with a `regions` entry ... is blocked").
- **FR-014** (story 1): The Rust path MUST NOT need Python.

## Success criteria

- **SC-001**: For each reference case of FR-002, the instructions of the domain
  fault are equal to those of Python, except for the listed differences.
  [NEEDS CLARIFICATION: Which cases prove parity? No golden case has a domain
  fault or a region entry. Recommended: add 2 cases to the golden suite of spec
  008, made by Python from version 2 recipes: one domain fault with two cropped
  groups, and one foliation and one fault with positive and negative region
  entries. Also use `onlap_domain` of spec 003. Because a spec with no
  reference case cannot prove parity.]
- **SC-002**: For the reference cases of SC-001, 100 % of the unit ids agree
  with the stored reference ids, for the reference points that are farther than
  1e-3 times the largest box side from a unit boundary, a crop, a region
  boundary or a fault.
- **SC-003**: For the same points, each value of a cropped or region-limited
  feature differs from Python by at most 1e-3 times the largest box side, and
  each point with no value in Python has no value in the engine.
- **SC-004**: In the model of the independent test of story 3, an edit of the
  domain fault data gives 1 solved feature, an edit of a crop or a region entry
  of a foliation gives 0 solved features, and an edit of a region entry of a
  fault gives 1 solve for each feature that the fault acts on.
- **SC-005**: Each region kind (`everywhere`, `positive`, `negative`) and each
  source kind of FR-008 has at least 1 test with a stated expected result.
- **SC-006**: A sign region entry with no point and no vector gives identical
  values for 2 queries of the same points in a different order.
- **SC-007**: For 1 model with a domain fault and region entries, save and load
  give 0 solves, identical unit ids, and each value within 1e-8 times the
  largest box side.
- **SC-008**: The reference case with a domain fault builds from the recipe to
  unit ids with no Python.

## Risks

- The Python reference for region entries comes from the pure Python path,
  which no earlier spec of the engine has compared. SC-003 can show
  differences of the solve between the two paths (specs 010 and 011).
- The rule of FR-009 can move the side of points outside the support of the
  region source from the Python result. SC-002 excludes only the points near a
  boundary.
- The two new reference cases of SC-001 have no earlier run.
- The semantics of the regions come from a read of the Python code. No run has
  confirmed them.

## Out of scope

- Region entries on fold frames, folded features and splay hosts. The fold
  and splay specs.
- Region functions that the recipe cannot state (user functions).
- A domain fault event in the history (see FR-005).
- Faulted faults, abutting faults and splays. Later specs.
- A change of the Python `GeologicalModel`.
- A Python object over the engine, a command line, surfaces and block model
  export.

## Dependencies

- Spec 018 (unconformities): the cuts, the extents and the update of cut
  features.
- Spec 019 (faults): the fault frames, the faulted features and the
  displacement query that a region on a fault limits.
- Spec 020 (geological history): recipe version 3, free features and the unit
  id query.

## Clarifications

None yet. The 4 open questions above need an answer of the maintainer before
the plan.
