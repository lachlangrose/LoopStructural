# Feature spec: Geological history and stratigraphic column in Rust

**Feature**: `020-geological-history` | **Created**: 2026-12-09 | **Status**: Draft

**Input**: Replace the stratigraphic column of the recipe with one ordered
geological history of units, unconformities and structural events. The model
derives the groups, the group functions, the relations between faults and
units, the interpolation constraints and the unit lookup from it. The
relations between faults stay explicit.

<!--
A spec says WHAT the user needs and WHY. It does not say HOW.
Write in ASD-STE100 Simplified Technical English.
-->

## Context

These facts are from the branch `feat/017-native-foliation-build` at
`cf394fb7`, and from the specs 018 and 019 on `feat/018-native-unconformity`.

- The recipe column is one flat list of units and unconformity markers. The
  order of the list is not clear: the unit values count up from the start of
  the list, and the groups are read from the end.
- A group exists only between two markers. Its name `Group_<i>` comes from its
  position, and `group_mapping` links that name to a feature. A new marker
  changes the names of all groups below it.
- The unconformities are recorded two times: as markers in the column and as
  entries of `model.unconformities` with a base feature and a value. Spec 018
  reports a disagreement between the two.
- Each data row has a value that the user (or map2loop) calculated from the
  unit thicknesses. A change of a thickness does not change the data.
- The unit lookup gives -1 above the top unit, below the lowest unit and on a
  contact. It has no unconformity rule.
- The user lists by hand which faults act on each feature, and the abut, splay
  and cut relations of each fault.
- The crate names after commit `cf394fb7`: the model is `Model` (was
  `Engine`), the read-only result of a build is the snapshot (was `Model`).
- Words used in this spec:
  - **history**: the ordered list of geological events of a model, oldest
    first.
  - **unit**: a stratigraphic unit. Its deposition is one event.
  - **unconformity**: an erode or onlap contact. It starts a new group.
  - **basement**: the unit below the lowest group.
  - **group**: the longest run of units with no unconformity between them.
  - **group function**: the one implicit function (a foliation) that
    describes a group.
  - **structural event**: a fault, a fold or an intrusion.
  - **level**: a run of consecutive structural events in the history. The
    events of one level have no age order between them.
  - **boundary**: the surface between two neighbouring units of a group.
  - **observation**: a data row that belongs to a unit: a top, a base, an
    inside point, an orientation or a thickness.
  - **values mode**: the boundary values come from the unit thicknesses.
  - **interfaces mode**: the boundary values come from the solved group
    function.

## Decisions before this spec

- A relation between two faults comes only from an explicit statement (spec
  016). Spec 020 keeps this rule. A derived fault graph is difficult to read
  and to control.
- Spec 020 changes the rule of spec 016 for faults and units, and for
  unconformities and faults: the position of an event in the history gives
  these relations. An explicit statement wins over the position.
- Before the plan of spec 020 starts, the specs 016, 018 and 019 MUST be
  updated with the spec-cascade skill, so that they agree with this change
  and with the recipe version 3. The plan MUST record both decisions in
  `ROADMAP.md`.
- The model saves version 3 only. The cascade removes from specs 016 to 019
  the criteria that Python 1.x loads the saved models. Python reads version 3
  later, through the Python view over the model.

## Place in the code

The project has no architecture model. The spec touches these packages:

- `loop_model_core` grows: the recipe (version 3 and its schema), the
  definition and its relationships, the instructions, the stratigraphic groups
  of the snapshot, the edits and the impact report, save and load, and a
  converter.
- `loop_interpolation_core` does not change. It already has value, interface,
  inequality and inequality pair rows.
- The recipe file format is a boundary: a new version 3.
- Python does not change.

Related specs: 016 (recipe model), 017 (foliation build), 018 (unconformity
build, mostly built on `feat/018-native-unconformity`) and 019 (fault build,
not built). Spec 020 is built on top of `feat/018-native-unconformity`. It
changes how specs 018 and 019 get their unconformities and the faults of each
feature.

## User and ownership

This spec serves a Rust application that links the model, and later the
Python view over it.

The model owns the history, the derived groups, the derived relations, the
check of the stated relations and the conversion of observations to
constraints. The snapshot owns the unit lookup. The interpolation methods own
the solve.

## User scenarios and tests

### User story 1: Build a model from units and observations (priority: P1)

A user lists the units of a sequence, oldest first, and gives observations
that name a unit. The model makes the groups, the group functions and the
constraints. It gives unit ids at points.

**Why this priority**: it is the smallest useful result. It removes the hand
calculation of values and the group mapping.

**Independent test**: a history with 2 groups and observations of each kind;
compare the constraints with a hand-written expected set, and check unit ids
at points above the top, below the base and on contacts.

**Acceptance scenarios**:

1. **Given** a history of units and an erode unconformity, **when** the model
   is loaded, **then** it has 2 groups and 1 group function for each group.
2. **Given** a group in values mode and top, base, inside and orientation
   observations, **when** the constraints are made, **then** each top and base
   gives a value row at its boundary value, each inside point gives an
   inequality row between the unit bounds, and each orientation gives a
   gradient row with the polarity of the history.
3. **Given** a unit with no thickness in the history and 3 thickness
   observations, **when** the boundary values are calculated, **then** they use
   the median of the 3 observations, added up from the base of the group, and
   the report gives the count and the spread.
4. **Given** a group with a unit that has no thickness and one orientation
   observation, **when** the
   constraints are made, **then** the group uses interfaces mode, each top and
   base gives an interface row of its boundary, the order of the units gives
   order rows, and the report gives the mode.
5. **Given** a built group in interfaces mode, **when** the user asks for the
   value of a boundary, **then** it is the value that FR-010 defines.
6. **Given** a group with a missing thickness and a forced values mode,
   **when** the model is updated, **then** the group is blocked and the report
   names the unit.
7. **Given** a built model, **when** the user asks for unit ids, **then** a
   point above the top unit gets the top unit, a point below the lowest group
   gets the basement, and a point on a contact gets the unit that FR-012
   defines.
8. **Given** a built model with the basement turned off, **when** the user asks
   for unit ids, **then** a point below the lowest group gets no unit.
9. **Given** a built model, **when** the user asks for the value of a
   boundary, **then** the model reads it from the snapshot with no solve.
10. **Given** an observation that names a unit that is not in the history,
    **when** the constraints are made, **then** the report names the row and
    the unit.
11. **Given** a filter that removes one kind, one unit and one row, **when**
    the constraints are made, **then** these rows are not in the constraints,
    and the report names each one with its reason.
12. **Given** observations in a model table and in a unit table, **when** the
    constraints are made, **then** the rows of both tables are in the
    constraints.
13. **Given** a group that names no feature, **when** the model is loaded,
    **then** the group has a group function with default settings and the name
    of the group.
14. **Given** a group that names a declared folded foliation, **when** the
    model is loaded, **then** that foliation is the group function.
15. **Given** a built model, **when** a unit is added below another unit,
    **then** the ids of all other units do not change.
16. **Given** a version 3 recipe that does not agree with the schema, **when**
    it is loaded, **then** the error names the key path.

### User story 2: Place faults, folds and intrusions in the history (priority: P1)

A user puts faults between units in the history and states the relations
between faults. The model derives which faults act on which groups and which
unconformities truncate which faults, and it checks the stated relations.

**Why this priority**: today the user writes these lists by hand on each
feature. In a model with 10 faults, one new fault needs a change in each
list of each older feature.

**Independent test**: a history with 2 levels of faults and 2 groups; compare
the relations with a hand-written expected list.

**Acceptance scenarios**:

1. **Given** a fault after a group, **when** the relations are derived,
   **then** the fault acts on that group and on each older group.
2. **Given** an erode unconformity after a fault, **when** the relations are
   derived, **then** the unconformity truncates the fault.
3. **Given** two faults, **when** the relations are read, **then** one fault
   displaces, abuts or splays from the other only if the history file states
   it. The order of the faults in the history gives no relation.
4. **Given** a fault with an explicit list of the groups that it acts on,
   **when** the relations are derived, **then** the explicit list wins over the
   position.
5. **Given** an unconformity with an explicit list of the faults that it
   truncates, **when** the relations are derived, **then** the explicit list
   wins over the position.
6. **Given** a structural event between two units of the same group, **when**
   the history is loaded, **then** an error names the event and the units and
   gives the two fixes: add an unconformity, or move the event.
7. **Given** a fold or an intrusion in the history, **when** the model is
   loaded, **then** it is an event of the model graph, and the update reports
   it as not built.
   [Amended by spec 032 (cascade), 2026-12-20: an intrusion event with a declared feature is
   built. A placeholder intrusion (no feature) is still not built.]
8. **Given** a version 2 recipe with faults, **when** it is converted and
   loaded, **then** the faults of each feature and the cuts are the same as in
   the version 2 recipe.

### User story 3: Edit the history (priority: P2)

A user adds, moves and removes events, and changes thicknesses, colours and
unconformity types. The update builds only what the edit affects.

**Why this priority**: it is the reason to hold a model in memory.

**Independent test**: one edit of each kind in a built model with 2 groups
and 1 fault; check the impact report and the solved features.

**Acceptance scenarios**:

1. **Given** a built model, **when** a unit colour changes, **then** the update
   solves nothing.
2. **Given** a group in values mode, **when** a unit thickness changes,
   **then** only the group function of that group is stale.
3. **Given** a built model, **when** a fault moves to an earlier position,
   **then** the impact report names the features that become stale.
4. **Given** a built model, **when** an unconformity is added inside a group,
   **then** the model has one more group function, and the impact report
   names it.
5. **Given** a built model, **when** a unit is renamed, **then** its
   observations use the new name, and the update solves nothing.

### Edge cases

- A group with no observations: its group function is blocked, and the report
  names the group.
- In interfaces mode, a boundary with no contact points has no value. The
  report names it.
- A group in interfaces mode with no orientation observation: the group is
  blocked, and the report says that it needs an orientation. Without one,
  equal values meet all interface and order rows, and the solve can give a
  constant field.
- A group with a unit that has no thickness in the history and no thickness
  observation: the group uses interfaces mode, and the report says so.
- A group function with its own data table: an error that names the
  function.
- Two groups name the same feature: an error.
- Two units with the same name: an error that names them.
- A thickness that is negative, zero or not finite: an error that names the
  unit.
- An observation of the basement: a `top` observation of the basement is the
  base of the lowest unit. Other kinds give an excluded row with its reason.
- A `top` observation of the top unit: an excluded row with its reason. The
  top unit is open above and has no top boundary.
- An observation with a position that is not finite: an excluded row with its
  reason.
- A cycle in the stated relations between faults: an error that names the
  faults.
- A fault abuts or splays from a fault that is later in the history: an
  error.
- A version 2 recipe: the model refuses it, and the error names the
  converter.
- Two faults of the same level that intersect and have no stated relation: a
  warning, after their frames are built.
- 1 000 000 observations: the conversion holds all rows, or an error says
  that there is not enough memory.

## Requirements

### Functional requirements

- **FR-001** (story 1): The recipe MUST hold one ordered history of events,
  oldest first: basement, unit, unconformity, fault, fold and intrusion.
  [Amended by spec 026 (cascade), 2026-12-17: a domain fault event is a new, optional event
  kind. It names its declared domain fault, a `positive` list and a `negative`
  list of older events. An older event in no list or in both lists, or a list
  item that is not older, is a load error. Spec 026 FR-005, FR-017 and FR-019
  have the tasks.]
- **FR-002** (story 1): The history MUST be part of a new recipe version 3.
  The model MUST read and save version 3 only.
- **FR-003** (story 1): The model MUST derive the groups from the history. A
  group MUST be the longest run of units with no unconformity between them.
  [Amended by spec 026 (cascade), 2026-12-17: the end of a list of a domain fault event also
  ends a group. A group does not hold units of both lists (spec 026 FR-020).]
- **FR-004** (story 1): Each group MUST have exactly one group function. The
  user MAY give its settings, or name a feature that the recipe declares.
- **FR-005** (story 1): A feature MUST serve one group only.
- **FR-006** (story 1): Each unit MUST have a stable id that does not change
  when other events are added, moved or removed.
- **FR-007** (story 1): Each observation MUST name a unit and a kind: top,
  base, inside, orientation or thickness. Its position MUST be in world
  coordinates. An observation MUST name its unit by the unit name.
  [Amended by spec 032 (cascade), 2026-12-20: for an intrusion unit, two more kinds exist:
  `contact` and `outside`. They are for intrusion units only. Spec 032 has the tasks.]
- **FR-008** (story 1): The model MUST convert the observations of a group to
  interpolation constraints. A filter by kind, by unit and by row MUST be
  available. The conversion MUST report each excluded row and its reason.
- **FR-009** (story 1): In values mode, the boundary values MUST be the
  thicknesses added up from the base of the group. The thickness of a unit
  MUST come from the history or, when the history gives none, from the
  median of its thickness observations. The report MUST give the number of
  thickness observations and their spread.
- **FR-010** (story 1): In interfaces mode, the constraints MUST keep the order
  of the units. The value of a boundary MUST come from the solved group
  function at the contact points of that boundary: the median of the field
  values at these points. The report MUST give their spread.
- **FR-011** (story 1): The snapshot MUST give the unit at each point by a
  lookup. The top unit is open above. The basement is below the lowest group.
  [Amended by spec 026 (cascade), 2026-12-17: with a domain fault event, each side has its own
  column. A point gets the unit of the column of its side. A point on the zero
  surface of the domain fault gets the positive side. Unit names and ids are
  unique across both columns (spec 026 FR-015, FR-022).]
- **FR-012** (story 1): A point on a contact MUST get the unit above the
  contact (the younger unit).
- **FR-013** (story 1): The snapshot MUST give the value of each boundary.
- **FR-014** (story 2): The relations between two faults (displaces, abuts
  with a side, splays) MUST be stated in the history file. The model MUST NOT
  derive them from the order of the events.
- **FR-015** (story 2): The model MUST check the stated relations between
  faults: no cycle, and no fault abuts or splays from a later fault.
  [Amended by spec 022 (cascade), 2026-12-10: also, no fault displaces a
  fault in an earlier level (an older fault displaces a younger one), at
  load and at each edit. Two faults of one level stay accepted. Spec 022 has
  the task.]
  [Amended by spec 026 (cascade), 2026-12-17: also, a stated relation (displaces, abuts,
  splays) between a fault of the positive list and a fault of the negative
  list of one domain fault event is a load error that names both faults and
  the domain fault. Spec 026 has the task.]
- **FR-016** (story 2): The restore order of a feature MUST follow the stated
  relations between faults, then the order of the history.
- **FR-017** (story 2): A structural event between two units of the same group
  MUST give an error.
  [Amended by spec 026 (cascade), 2026-12-17: a domain fault event between two units of one
  group gives this error too (spec 026).]
- **FR-018** (story 2): Folds and intrusions MUST be events of the model graph.
  This spec does not build them.
  [Amended by spec 032 (cascade), 2026-12-20: an intrusion event with a declared feature is
  built. A placeholder intrusion (no feature) is still not built. Spec 032 has the tasks.]
- **FR-019** (story 3): The model MUST support edits of the history and MUST
  report their impact.
- **FR-020** (story 1): The model MUST add a basement below the lowest group
  by default. The user MUST be able to turn it off, and to give it a name and
  a colour.
  [Amended by spec 026 (cascade), 2026-12-17: with a domain fault event, there is one shared
  basement, below the lowest group of each side (spec 026 FR-022).]
- **FR-021** (story 1): The model MUST own the version 3 recipe schema and MUST
  check each recipe against it.
- **FR-022** (story 1): A converter outside the model MUST convert a version 2
  recipe to a version 3 recipe.
  [Amended by spec 026 (cascade), 2026-12-17: the converter keeps each version 2 domain fault
  as a free feature with its explicit `cut_by` entries. It makes no domain
  fault event (spec 026 FR-023).]
- **FR-023** (story 1): The test recipes of specs 016 to 019 MUST be converted
  to version 3.
- **FR-024** (story 1): A group that names no feature MUST get a group function
  with default settings and the name of the group.
- **FR-025** (story 2): A fault MUST act on each group that is earlier in the
  history. An explicit list of the fault MUST win over the position.
- **FR-026** (story 2): An erode unconformity MUST truncate each fault that is
  earlier in the history. An explicit list of the unconformity MUST win over
  the position.
- **FR-027** (story 2): An erode unconformity MUST be the base boundary of the
  group above it, and it MUST cut the older groups. An onlap unconformity MUST
  be the top boundary of the group below it, and it MUST limit the group above
  it. The cuts MUST be the same as those of the Python model for the same
  geology.
  [Amended by spec 026 (cascade), 2026-12-17: for FR-025 to FR-027: an older event in one list
  of a domain fault event acts only on the features of that list, on its side.
  Events younger than the domain fault event act on both sides. A younger
  fault displaces the domain fault and a younger erode unconformity truncates
  it, as for a fault (spec 026 FR-015, FR-021).]
- **FR-028** (story 1): The observations MUST come from a table of the model,
  from a table of a unit event, or from both. The model MUST merge them.
- **FR-029** (story 1): A group function MUST get its data rows only from the
  observations of the units of its group. It MUST NOT have its own data table.
- **FR-030** (story 1): A group MUST use values mode when each of its units
  has a thickness, and interfaces mode when not. The user MAY force a mode.
- **FR-031** (story 1): The report MUST give the mode of each group.
- **FR-032** (story 3): A rename of a unit MUST also change the unit name in
  each observation table of the model.
- **FR-033** (story 1): A group in interfaces mode MUST have at least one
  orientation observation. Otherwise the group MUST be blocked.

## Success criteria

- **SC-001**: For `an_flat_layers`, `an_erosional_unconformity`,
  `ex_basic_4_multiple_groups`, `ex_basic_5_using_stratigraphic_column`,
  `ex_basic_6_unconformities_and_faults`, `ex_advanced_1_map_with_faults` and
  `ex_basic_7_fault_parameters_a` to `d`, converted to version 3, the
  constraint rows of each foliation before the fault restore are equal to the
  rows of the version 2 recipe: each number and weight within 1e-12 of its
  size, as in SC-001 of spec 017.
- **SC-002**: For the faulted cases of SC-001, the faults of each feature, the
  cuts and the restore order after the conversion are equal to those of the
  version 2 recipe.
- **SC-003**: For `an_flat_layers` and `an_erosional_unconformity`, 0 points of
  a regular 20 × 20 × 20 grid in the box have the unit id -1.
- **SC-004**: For the test model of story 2, the derived relations are equal to
  the hand-written expected list.
- **SC-005**: Each edit of story 3 has 1 test of the stale features.
- **SC-006**: The conversion of 1 000 000 observations takes less than 1 s,
  and the unit lookup adds less than 10 % to the time of the group function
  evaluation, on the computer that the plan names.

## Risks

- The Python 1.x `GeologicalModel` cannot read a version 3 recipe. Users of
  1.x keep version 2 recipes.
- The unit ids on contacts and outside the column change. The reference ids
  of specs 017 to 019 near a boundary or above the top unit can fail. The plan
  MUST list the affected references.
- Way back: if spec 020 fails, the branch `feat/018-native-unconformity`
  keeps the version 2 column and stays usable.

## Out of scope

- The build of faults, folds and intrusions. Specs 019 and later build them.
- Growth faults (a fault that moves while a group is deposited).
- Lateral facies changes. [Amended by spec 026 (cascade), 2026-12-17: a column for each side of
  a domain fault event is in spec 026.]
- The Python view over the history.
- A model read of version 2 recipes, and a Python 1.x read of version 3
  recipes.
- map2loop output in version 3.
- Surface export from the boundary values.

## Clarifications

2026-12-09, maintainer (design discussion before the interview):

- **Q** Are groups explicit or derived? **A** Derived from the units. An
  unconformity starts a new group.
- **Q** How many implicit functions? **A** One for each group.
- **Q** Can several faults be at the same level? **A** Yes.
- **Q** Folds and intrusions? **A** Include them as event types, even only as
  placeholders.

2026-12-09, maintainer (interview):

- **Q** Spec number? **A** 020. The numbers 018 and 019 are the unconformity
  and fault specs.
- **Q** Order of the history in the recipe? **A** Oldest first.
- **Q** Basement? **A** Added by default; the user can turn it off.
- **Q** Recipe format? **A** A new version 3. The model reads version 3 only.
  A converter converts version 2 recipes.
- **Q** Where is the converter? **A** A Rust example program of the model
  crate.
- **Q** Who owns the version 3 schema? **A** The Rust model crate.
- **Q** A group with no feature? **A** The model makes its foliation
  automatically.
- **Q** Order of the specs? **A** Spec 018 is mostly built on another branch.
  Work on 020 can start now, on top of `feat/018-native-unconformity`.
- **Q** Derive relations between faults from the history? **A** No. The
  history file states them, because a derived fault graph is difficult to read
  and to control.
- **Q** Relations between faults and units, and between unconformities and
  faults? **A** From the position in the history. An explicit list wins.
- **Q** Deformation stages? **A** No. Structural events sit directly in the
  history. Consecutive structural events are one level.
- **Q** Golden cases? **A** The layered cases and the faulted cases.
- **Q** Thickness observations? **A** They give the unit thickness, and the
  boundary values are the thicknesses added up.
- **Q** Several thickness observations? **A** The median.
- **Q** Interfaces mode? **A** In this spec.
- **Q** Where are the observations? **A** A model table, a table of a unit, or
  both.
- **Q** Values mode or interfaces mode? **A** Chosen automatically for each
  group; the user can force one.
- **Q** Old feature data tables? **A** Not for a group function. It uses the
  observations of its units only.

2026-12-09, review (fixes that need no decision):

- The requirements with several ideas are split, and the numbers changed.
- One name, "group function", for the function of a group.
- New scenarios for the filter, the merge of tables, interfaces mode, the
  forced mode, the basement off, a declared feature, stable ids, the schema
  and the unconformity override.
- New edge cases for invalid input and large data.
- The unconformity surfaces follow the Python model (FR-027).

2026-12-09, maintainer (gap mode):

- **Q** Save format? **A** Version 3 only. The cascade removes the Python
  load criteria from specs 016 to 019.
- **Q** What prevents a constant field in interfaces mode? **A** A group in
  interfaces mode needs at least one orientation observation.
- **Q** A `top` observation of the top unit? **A** Excluded. The top unit has
  no top boundary.
- **Q** How does an observation name its unit? **A** By name. A rename also
  changes the observation tables of the model.
- **Q** Boundary value in interfaces mode? **A** The median of the field
  values at the contact points.
- **Q** Unit of a point on a contact? **A** The unit above (the younger unit).
- **Q** Large-data targets? **A** The proposal: less than 1 s for 1 000 000
  observations, and less than 10 % for the lookup.

2026-12-09, after the plan (the maintainer accepted the defaults OP1 to OP14
of `plan.md`). These answers have priority over the text above:

- **Q** A version 2 data value that is not a unit boundary? **A** A sixth
  observation kind `value` gives a value row with its own value (OP1).
- **Q** The value of the base of a group? **A** A group key `base_value`,
  default 0. An erode cuts at this value (OP2).
- **Q** Values mode and the top unit? **A** The top unit of a group needs no
  thickness, except when an onlap is directly above the group (OP3).
- **Q** A foliation that no group names? **A** Permitted as a free feature
  with explicit faults, cuts and regions. The converter makes free features
  where the history cannot express a group, and reports each change (OP5,
  OP6).
- **Q** PLI and P2? **A** `inside` rows are excluded with a reason, and a
  group in interfaces mode is blocked (OP7).
- **Q** Placeholders and unit ids? **A** A fold or intrusion placeholder does
  not make the unit id query fail (OP9).
- **Q** The warning for two faults of one level that intersect? **A** Moved
  to spec 019, which builds the fault frames (OP10).
- **Q** Order within one level? **A** The history order is only the
  tie-break of the restore order (OP12).
- **Q** Where is the observation filter kept? **A** In the group block
  (OP13). The schema is the set of recipe types and the load checks (OP4).

2026-12-10, cascade from spec 022 (faulted fault):

- **Q** Who builds the check that an older fault must not displace a
  younger one? **A** Spec 022, because this spec is built. FR-015 and plan
  D4 get a note. This spec gets no new task.

### Cascade from spec 035 (2026-12-21)

- Spec 035 adds two optional recipe keys: the old-model setting in the model
  settings, and the start surface `Σ` (a point and a normal) of a fold
  frame. The recipe version stays 3. A recipe with a new key fails in an
  older engine with the unknown-key error. This spec is built. It gets no new
  task.
