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

These facts are from the branch `feat/024-native-splay-fault`, which holds
specs 021 to 024 and 029.

- The recipe has the feature kind `domain_fault`. Its keys are `name`,
  `settings`, `faults`, `cut_by` and `regions`. It has no `data_source` key.
- Python builds a domain fault as one scalar field from the rows of the model
  table that have the name of the domain fault. The domain fault has no frame
  and no displacement. When Python loads a recipe, a domain fault limits
  another feature only through a `cut_by` entry of that feature, at value 0.
  The recipe writer of Python writes the crop of a domain fault in this form.
- Without a recipe, Python crops by position in two directions. When a domain
  fault is added, Python crops each earlier feature to the side where the
  domain fault value is at least 0. It stops at the first earlier unconformity
  or domain fault, and does not crop it. When a feature is added after a domain
  fault, Python crops it to the side where the value of the last domain fault
  is at most 0. Thus older features are on one side and younger features are
  on the other side.
- A `regions` entry has a kind (`everywhere`, `positive` or `negative`), and
  for a sign kind a source feature and an optional point and vector. Python
  keeps a point where the source has a value of the correct sign. Where the
  source has no value, the side comes from the distance d = (point - x) ·
  vector: the positive region has d > 0, and the negative region has d < 0.
  With the gradient as the vector, this puts the positive side of the field in
  the negative region. Spec 019 FR-002 item 7 records the same sign for abut
  regions. If the recipe gives no point, Python takes the first query point
  where the source is below 0. If the recipe gives no vector, Python takes the
  horizontal gradient of the source at that point and divides it by its length.
  Thus the result can depend on the order of the query points. Python reads a
  faulted region source with its faults restored.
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
- The evaluation of the engine supports three kinds of region: the side of an
  unconformity surface of any field, the positive or negative side of a fault
  frame with a point and a vector, and the kept side of an abutted fault (spec
  023). It has no sign region whose source is a foliation or a domain fault.
  The fault sign region uses the Python sign of the distance, and reads the
  fault with no fault restored.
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

**Independent test**: in a model with a domain fault, two cropped groups, a
foliation with a region and a fault with a region that acts on one group, edit
each part and check the update report.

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
- A domain fault whose zero surface is outside the box (one side holds no
  node): the error of FR-016.
- A domain fault event between two units of one group: an error that names the
  event and the units, as spec 020 FR-017 does for a structural event.
- An event older than a domain fault event that is in no list, or in both
  lists: a load error that names the event and the domain fault (FR-019).
- A list item that is not older than the domain fault event: a load error that
  names the item.
- A sign region entry with no vector, where the horizontal gradient of the
  source at the point has length 0: the update fails, and the error names the
  feature and the entry.
- A stated relation (spec 022 faulted fault, spec 023 abut, spec 024 splay)
  between a fault in the positive list and a fault in the negative list of one
  domain fault: This is a load error that names both features and the domain fault, because
  the two sides have separate histories.
- A group older than a fold event in the other list of a domain fault, and
  older than one more fold event: the fold in the other list does not count for
  the error of spec 025 for a group older than two fold events.
- A feature in one list of a domain fault with its own `cut_by` entry: the
  explicit entry wins (FR-005).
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
- **FR-002** (story 1): The instructions of a domain fault MUST agree with
  Python ("equal" as in SC-001 of spec 017). A difference MUST be accepted by
  the maintainer and listed in this requirement. The list is empty.
- **FR-003** (story 1): A domain fault MUST support the methods that a
  foliation supports (FDI, PLI and P2), its `faults` list (spec 019) and its
  `cut_by` entries (spec 018).
- **FR-004** (story 1): A `cut_by` entry whose source is a domain fault MUST
  limit the feature as a cut by a foliation does (spec 018). The source can be
  a domain fault of any supported method.
- **FR-005** (story 1): A domain fault MUST be an event of the history, as an
  unconformity is. The event splits the model into two separate histories. It
  has a positive list and a negative list of older events (FR-019). The
  positive list is the side where the domain fault value is at least 0. The
  negative list is the side where it is at most 0.
  1. The engine MUST crop each feature of a list to its side, as an explicit
     `cut_by` entry at value 0 does.
  2. An explicit `cut_by` entry of a feature MUST win over the position.
  3. This is new behaviour. Python has no domain fault event, and Python crops
     younger features to the other side (Context).
- **FR-006** (story 1): A domain fault MUST NOT displace a point and MUST NOT
  be a unit of the unit id query. The unit id query MUST use the group
  functions with their crops and regions applied (spec 020).
- **FR-007** (story 2): The engine MUST apply `everywhere`, `positive` and
  `negative` region entries to a foliation, a domain fault and a fault, as
  Python does. A region entry MUST NOT change the data or the solve of the
  feature that has it. A difference from the Python evaluation MUST be accepted
  by the maintainer and listed in this requirement:
  1. A sign region entry with no point or no vector (FR-009): the engine uses
     the rule of FR-009, not the first query point below 0.
  2. The side outside the support of the region source: the sign of the source value, extended outside its support. This differs from
     Python, which uses d = (point - x) · vector, so SC-003 does not compare
     points outside the support of a region source.
- **FR-008** (story 2): A region source MUST be a foliation, a domain fault or a
  fault. For a fault, the sign comes from the fault surface coordinate. A source
  of another kind MUST block the feature that has the entry, and the report MUST
  name the entry.
- **FR-009** (story 2): If a sign region entry has no point or no vector, the
  engine MUST set them from the solved source: the point of the source data
  closest to the zero surface, and the horizontal gradient of the source there,
  divided by its length. The result MUST NOT depend on the query points.
  The point is the data point with the smallest |v(x)| of the solved
  source, with ties broken by the row order. The point and vector are set again after each new solve of the source. A
  feature with the entry then gets a new extent and no solve. For a fault with
  the entry, the features that the fault acts on are solved again (FR-011).
  A faulted region source is read with its faults restored, as in Python. This
  also changes the fault sign region of the engine, which today reads the fault
  with no fault restored.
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
- **FR-015** (story 1): An event in one list of a domain fault MUST act only on
  the features of that list, and only on its side of the domain fault. Each side
  MUST have its own stratigraphic column for the unit id query.
- **FR-016** (story 1): After the solve of a domain fault, each side MUST hold at
  least 1 node of its support. If not, the update MUST fail with an error that
  names the domain fault. The check applies only to a domain fault event, not to a free domain fault,
  so that version 2 models that Python builds still build.
- **FR-017** (story 1): The domain fault event is a new, optional event kind of
  recipe version 3. A recipe without it MUST load and build as before, and a
  free domain fault with explicit `cut_by` crops (spec 020 OP5) MUST still
  work.
- **FR-018**: The domain fault event (FR-005) and the differences of FR-007
  MUST have a decision entry in `ROADMAP.md`, as specs 020 and 025 do.
- **FR-019** (story 1): A domain fault event MUST name its declared domain
  fault, a `positive` list and a `negative` list. A list item MUST name an
  older event: a group by its group name, a unit by its name, a fault by its
  feature name, an unconformity by its name, or a fold or intrusion by its
  name. An older event in no list or in both lists MUST give a load error. A
  list item that is not older than the event MUST give a load error.
- **FR-020** (story 1): A group MUST NOT hold units of both lists of one domain
  fault. The end of a list ends a group, and the events of each list are consecutive
  in the history.
- **FR-021** (story 1): Events younger than the domain fault MUST act on the
  features of both sides. Older events in the lists MUST NOT act on the domain
  fault. A younger fault displaces it and a younger erode unconformity truncates it,
  as for a fault (spec 020 FR-025 and FR-026). A younger fold event that would
  fold it gives a load error that names the fold event and the domain fault,
  until a later spec adds the fold of a fault frame.
- **FR-022** (story 1): The unit id query MUST give each point the unit of the
  column of its side. There is one shared basement, below the lowest group of each side. Unit
  names and ids are unique across both columns. A point on the zero surface of the domain fault gets the unit of the positive
  side.
- **FR-023** (story 1): The converter of spec 020 (FR-022) MUST keep each
  version 2 domain fault as a free feature with its explicit `cut_by` entries.
  It MUST NOT make a domain fault event.

## Success criteria

- **SC-001**: For each reference case of FR-002, the instructions of the domain
  fault are equal to those of Python, except for the listed differences. The
  reference cases are 2 new golden cases of spec 008, made by Python from
  version 2 recipes (one domain fault with two cropped groups; one foliation and
  one fault with positive and negative region entries), and `onlap_domain` of
  spec 003. The engine reads them after the converter of spec 020, which keeps
  each domain fault a free feature (FR-023).
- **SC-002**: For the reference cases of SC-001, 100 % of the unit ids agree
  with the stored reference ids, for the reference points that are farther than
  1e-3 times the largest box side from a unit boundary, a crop, a region
  boundary or a fault.
- **SC-003**: For the same points, inside the support of each region source
  (FR-007 difference 2), each value of a cropped or region-limited feature
  differs from Python by at most 1e-3 times the largest box side, and each
  point with no value in Python has no value in the engine.
- **SC-004**: In the model of the independent test of story 3, an edit of the
  domain fault data gives 1 solved feature, an edit of a crop or a region entry
  of a foliation gives 0 solved features, and an edit of a region entry of a
  fault gives 1 solve for each feature that the fault acts on.
- **SC-005**: Each region kind (`everywhere`, `positive`, `negative`) and each
  source kind of FR-008 has at least 1 test with a stated expected result.
- **SC-006**: A sign region entry with no point and no vector gives identical
  values for 2 queries of the same points in a different order.
- **SC-007**: For 1 model with a domain fault and region entries, one of them a
  sign entry with no point and no vector, save and load give 0 solves,
  identical unit ids, the same point and vector of that entry, and each value
  within 1e-8 times the largest box side.
- **SC-008**: The reference case with a domain fault builds from the recipe to
  unit ids with 0 Python calls.
- **SC-009**: A new analytic case has a vertical plane domain fault event at
  x = 0 in the middle of the box, flat layers, 2 groups in the positive list,
  1 group in the negative list, and the basement on. On a regular
  20 × 20 × 20 grid in the box, 100 % of the points farther than 1e-3 times the
  largest box side from a unit boundary or the domain fault get the unit that
  the plane and the layer heights give. The grid includes points below the
  lowest group of each side. 0 points get an id of the domain fault (FR-006).
- **SC-010**: In 1 test, an older fault in the positive list gives a
  displacement (spec 019 FR-011) of exactly 0 at each point of a regular
  20 × 20 × 20 grid on the negative side that is farther than 1e-3 times the
  largest box side from the domain fault (FR-015). In 1 more test, a domain
  fault event with all data values at least 1 and a value gradient along x
  puts its zero surface outside the box, and the update gives the error
  of FR-016.
- **SC-011**: A PLI domain fault and a P2 domain fault, each with a crop of
  1 group, each give in 1 test the unit ids of SC-002 against a stated expected
  result (FR-003, FR-004).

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
- Older events that cross a domain fault and act on both sides. They are an
  error (FR-019).
- A change of the Python `GeologicalModel`.
- A Python object over the engine, a command line, surfaces and block model
  export.

## Dependencies

- Spec 018 (unconformities): the cuts, the extents and the update of cut
  features.
- Spec 019 (faults): the fault frames, the faulted features and the
  displacement query that a region on a fault limits.
- Spec 020 (geological history): recipe version 3, free features and the unit
  id query. FR-005 adds the domain fault event to its history. FR-005, FR-015
  and FR-019 to FR-022 change these parts of spec 020: FR-001 (a new event
  kind), FR-003 (a group ends at the end of a list), FR-011 and FR-020 (the
  unit lookup and the basement for each side), FR-025 to FR-027 (positional
  faults, truncations and cuts act only on their side), and the "Out of scope"
  line "Lateral facies changes and a column for each domain".
  Run the spec-cascade skill from this spec to spec 020, and to specs 024 and
  025 for the edge cases of stated relations and fold events, before the plan
  starts.
- Specs 022 to 025: stated relations and fold events across the two lists of a
  domain fault (edge cases).
- Build order: on the branch of spec 024, after 024 is built (no merge needed).

## Clarifications

Session 2026-12-17 (maintainer, gap mode):

- Q: Where does a domain fault get its data? A: Only the rows of the model table
  with its name, as Python (FR-001).
- Q: Does a domain fault crop features by position? A: Yes. A domain fault is
  like an unconformity but is a fault: it crosses the whole model and splits it
  into two separate histories. The history event has a positive list and a
  negative list of older events (FR-005). An event in one list acts only on its
  side (FR-015).
- Q: How is the crossing checked? A: Each side holds at least 1 node after the
  solve (FR-016).
- Q: Which rule sets a missing region point and vector? A: The source data
  point closest to the zero surface and the horizontal gradient there
  (FR-009), listed as difference 1 of FR-007 (moved from FR-002 by the
  review).
- Q: Which cases prove parity? A: 2 new golden cases and `onlap_domain`
  (SC-001). The domain fault event is proved by a new analytic case (SC-009).
- Managing session: build on the branch of spec 024, after 024.

Review, 2026-12-17 (fixes that need no decision):

- Context: the branch is `feat/024-native-splay-fault`; the Python positional
  rule has both directions; the Python side sign outside the support; the
  abut region of spec 023.
- The requirements FR-015 to FR-017 moved after FR-014. FR-005 split into items. Difference
  1 moved from FR-002 to FR-007.
- New FR-018 (`ROADMAP.md`), FR-019 (event keys and list errors), FR-020
  to FR-022 (group split, younger events, unit query by side, with marks),
  and FR-023 (the converter keeps free domain faults).
- New edge cases for the event, a gradient of length 0, stated relations and
  fold events across the lists. SC-007, SC-009 and SC-010 made exact. A new
  criterion SC-011 for PLI and P2. A fault added to the model of story 3.
- The stale "Out of scope" line about faulted faults, abutting faults and
  splays removed. Dependencies list the parts of spec 020 that change.

Session 2026-12-17 (maintainer, gap mode after review):

- Q: Which side is a point outside the support of a region source? A: The sign
  of the source value, not the Python sign (FR-007 difference 2).
- Q: How is a missing region point set? A: The data point with the smallest
  |v(x)|, ties by row order, set again after each solve (FR-009).
- Q: Is a faulted region source read with its faults restored? A: Yes, as in
  Python (FR-009).
- Q: Does the crossing check apply to a free domain fault? A: No, only to a
  domain fault event (FR-016).
- Q: Does the end of a list end a group? A: Yes (FR-020).
- Q: What do younger events do to the domain fault? A: A fault displaces it, an
  erode unconformity truncates it, and a fold that would fold it gives a load
  error until a later spec (FR-021).
- Q: Basement and unit names? A: One shared basement; unique names (FR-022).
- Q: Unit on the zero surface? A: The positive side (FR-022).
- Q: A stated relation across the two lists? A: A load error.
- Q: Cascade before the plan? A: Yes, to specs 020, 024 and 025.
