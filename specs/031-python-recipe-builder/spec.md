# Feature spec: Build a recipe step by step in Python

**Feature**: `031-python-recipe-builder` | **Created**: 2026-12-20 | **Status**: Draft

**Input**: A Python recipe builder that lets a notebook user make a version 3
recipe step by step (bounding box, data table, foliations, faults,
unconformities, folds) and send it to the Rust engine with no YAML file. The
gallery examples get a v1 folder (`GeologicalModel`) and a v2 folder (the
recipe builder on the Rust engine) for the same models, so a user can compare
the two.

<!--
A spec says WHAT the user needs and WHY. It does not say HOW.
Write in ASD-STE100 Simplified Technical English.
-->

## Context

Spec 028 gives a Python object on the Rust engine. A user can make a model
from a recipe file, from recipe text, or from a recipe mapping. A user can
also change a model with edits. But a version 3 recipe is a deep mapping: a
bounding box, a data source, a list of features with their settings, fault
geometry and profiles, a stratigraphic column and a history. A notebook user
must write this mapping by hand, or write a YAML file. Both take many lines and
give errors that are hard to find.

`GeologicalModel` lets a user add one feature at a time with a method call.
The Rust engine has no such way.

## Decisions before this spec

- Spec 028: the Python object makes a model from a recipe mapping, and the
  engine loader checks the recipe and gives errors that name the feature.
- The public `GeologicalModel` API does not change (constitution).

## Place in the code

- The builder is part of the Python package of the Rust engine, next to the
  spec 028 model. It makes a version 3 recipe mapping and gives it to the
  spec 028 model. The engine loader stays the only place that does the full
  check of a recipe. The Rust engine does not change.
- `LoopStructural` does not import the builder. The engine package stays
  optional (constitution).
- The gallery examples change: the present examples move to a v1 folder, and
  a v2 folder gets the builder twins.

## User and ownership

- **User**: a geologist or modeller who builds a model in a notebook or a
  script. Today the user calls `GeologicalModel` methods, one feature at a
  time, and the model builds in Python. To use the Rust engine, the user must
  write a recipe file or a deep recipe mapping by hand.
- **Smallest useful result**: the user makes a builder with a box and a data
  table, adds foliations, faults and unconformities with method calls, and
  builds a spec 028 model with one call. No file is written.
- **Must not change**: the public `GeologicalModel` API (constitution), the
  version 3 recipe format, and the spec 028 Python object. The v1 examples
  keep their code.

## User scenarios and tests

### User story 1: Build a faulted model with method calls (priority: P1)

The user makes a builder with a bounding box and a data table. The user adds
foliations, faults and unconformities with methods that have the names and
the main arguments of `GeologicalModel`. One call builds the recipe into a
spec 028 model. The user evaluates the model and makes its surfaces.

**Why this priority**: it is the smallest result that lets a notebook user
use the Rust engine with no file, and it covers most gallery models.

**Independent test**: a test makes a builder for the golden case
`an_fault_throw` with method calls, builds it, and compares the built values
with the golden reference within the tolerance of the golden suite.

**Acceptance scenarios**:

1. **Given** a builder with a box, a data table, one fault and one foliation,
   **When** the user builds it, **Then** the user gets a spec 028 model, and no
   file is written.
2. **Given** a builder, **When** the user adds a feature with an argument that
   the engine does not support, **Then** the call fails at once with an error
   that names the argument and the method.
3. **Given** a built model, **When** the user changes the builder and builds
   again, **Then** the new model has the change, and the old model does not.
4. **Given** a builder, **When** the user asks for its recipe mapping or saves
   it, **Then** the spec 028 loader loads that mapping or file into a model
   with the same values.
5. **Given** a builder with an error that only the engine loader finds,
   **When** the user calls the check, **Then** the check gives the loader
   error, and no solve starts.
6. **Given** a foliation with no `nelements`, **When** the user builds it,
   **Then** the model uses the engine default. **Given** a foliation with
   `nelements`, **Then** the model uses the value of the user.
7. **Given** a builder with two foliations and an onlap unconformity on the
   older one, **When** the user builds it, **Then** the model has the onlap
   relation, and the unit ids agree with the golden reference of an onlap
   case.
8. **Given** a feature added before, **When** the user gives its name or its
   handle to a later method, **Then** both give the same recipe.

### User story 2: Folds and other fault relations (priority: P2)

The user adds fold frames, folded foliations, splays, abutting faults and
domain faults with the same kind of method.

**Why this priority**: fold and fault relation models need it, but fewer
examples use them than story 1.

**Independent test**: a test makes builders for the golden cases `an_fold`,
`an_fault_splay`, `an_abutting_fault` and `an_domain_fault`, builds them, and
compares the values with the golden references.

**Acceptance scenarios**:

1. **Given** a builder with a fold frame and a folded foliation, **When** the
   user builds it, **Then** the model has the folded foliation, and its values
   agree with the golden reference of `an_fold`.

### User story 3: Compare v1 and v2 examples (priority: P1)

The gallery has a v1 folder with the present `GeologicalModel` examples and a
v2 folder with the same models made with the builder on the Rust engine. Each
v2 example uses the same data and shows the same views as its v1 twin. Each
v1 example that the engine cannot build is in a list with the reason.

**Why this priority**: the user asked for the comparison, and the examples
show users how to move from v1 to v2.

**Independent test**: a test runs each v2 example with no error.

**Acceptance scenarios**:

1. **Given** the gallery, **When** the docs build, **Then** each v1 example
   has a v2 twin or a line in the list with a reason.

### User story 4: See the builder in a notebook (priority: P3)

Printing the builder shows a text summary. In a notebook the builder shows an
HTML table. Both show the box, the history in order, and each feature with its
kind, interpolation method and number of data rows.

**Why this priority**: it helps in a notebook, but the model builds without
it.

**Independent test**: a test checks that the text and the HTML hold each
feature name, kind, method and row count.

**Acceptance scenarios**:

1. **Given** a builder with two features, **When** a notebook shows it,
   **Then** the HTML table has one row for each feature, in history order.

### Edge cases

- Two features with the same name: the second call fails and names both.
- A feature gets rows in its own call, and the model table has rows with its
  name: the feature's own rows replace the table rows, with a warning that
  names the feature and the number of dropped rows.
- A feature has no data rows at build: the engine loader error names it.
- The builder has no feature: build gives an error.
- A fault or a fold names a feature that does not exist: the engine loader
  error names both.
- A data table without the needed columns: the call that gives the table fails
  and names the missing columns.
- A large data table (1,000,000 rows): build gives it to the engine with no
  change of values.

## Requirements

### Functional requirements

- **FR-001**: The builder must take a bounding box and, optionally, a model
  data table.
- **FR-002**: The builder must give methods to add foliations, faults, erode
  unconformities and onlap unconformities (story 1). Each method has the
  short name `add_` and the v1 noun (for example `add_foliation` for
  `create_and_add_foliation`), and the main arguments of the v1 method.
- **FR-020**: Each method must give a handle for its feature. Each argument
  that names another feature must accept the feature name or the handle. The
  recipe stores the name.
- **FR-003**: The builder must give the same kind of methods for fold frames,
  folded foliations, splays, abutting faults and domain faults (story 2).
- **FR-004**: The history order of the recipe must be the order of the method
  calls.
- **FR-005**: A method must accept data rows for its own feature.
- **FR-006**: Rows given with a feature must replace the rows of the model
  table with the same feature name, with a warning that names the feature and
  the number of dropped rows.
- **FR-007**: Each method must check its own arguments at once (unknown
  argument, argument that the engine does not support, duplicate name, wrong
  type) and give an error that names the method and the argument.
- **FR-008**: The builder must make a version 3 recipe mapping that the
  spec 028 loader accepts.
- **FR-009**: One call must build the recipe into a spec 028 model with no
  file.
- **FR-010**: A check call must run the full check of the engine loader with
  no solve.
- **FR-011**: The builder must give its recipe mapping and save a recipe file.
- **FR-012**: A change to the builder after a build must not change the
  model that was built.
- **FR-013**: The text form of the builder must show the box, the history in
  order, and each feature with its kind, method and number of rows.
- **FR-014**: In a notebook, the builder must show the same content as an
  HTML table.
- **FR-015**: The gallery must have a v1 folder with the present examples,
  with no change to their code.
- **FR-016**: The gallery must have a v2 folder with a twin of each v1
  example whose model the engine can build. The twin uses the same data and
  shows the same kinds of output as its v1 example (surfaces, block model,
  data points). The data preparation, visualisation and exporting examples
  get a twin. The logging, 2D interpolation comparison and updating fault
  geometry examples go in the FR-017 list, because they show parts of the
  Python engine that have no v2 equivalent.
- **FR-017**: The gallery must list each v1 example that has no v2 twin, with
  the reason.
- **FR-018**: An argument that the user does not give must stay out of the
  recipe, so that the engine loader gives its default. An argument that the
  user gives must go into the recipe and override the engine default.
- **FR-019**: Each gallery page address from before the move must still open
  the page of the same example in the v1 folder.

## Success criteria

- **SC-001**: For each golden case with a v2 twin, the built model agrees with
  the golden reference within the tolerance of the golden suite. Exception:
  for `ex_basic_6_unconformities_and_faults` and
  `ex_basic_7_fault_parameters_a` to `_d`, the twin gives `nconf` one unit, so
  only the surfaces and the fault displacement are compared, not the unit
  ids.
- **SC-002**: 100 % of the v2 examples run with no error in the slow test
  group of the test suite.
- **SC-003**: 100 % of the v1 examples have a v2 twin or a line in the list
  with a reason.
- **SC-004**: A recipe mapping from the builder loads into a model with values
  equal to the values of the model from the builder (difference 0). This is
  also true for a data table of 1,000,000 rows.
- **SC-005**: 0 changes to the code of the v1 examples and to the public
  `GeologicalModel` API.
- **SC-006**: Each v2 twin makes the same number of drawn outputs as its v1
  example.
- **SC-007**: 100 % of the gallery page addresses from before the move open
  a page.

## Risks

- Where an engine default differs from the `GeologicalModel` default, a v2
  twin can give a different model from its v1 example. Mitigation: the v2
  example gives that argument, and the list of FR-017 names the difference.
- Moving the examples can break links to gallery pages. Mitigation: the docs
  keep the old page addresses working.
- Way back: the builder only makes a recipe mapping. A user can always write
  the mapping or a recipe file by hand, as in spec 028.

## Out of scope

- A builder made from a loaded model or a recipe file.
- Builder changes that become edits of a built model (only the changed
  features re-solve).
- A comparison of v2 and v1 results for examples that are not golden cases.
- Any change to the Rust engine, the version 3 recipe format or the spec 028
  Python object.
- Plots or a viewer in the builder display.
- A speed limit for the builder.

## Dependencies

- Spec 028: the Python object and the recipe mapping input. This spec builds
  on the spec 028 branch, which also has specs 024 to 027.
- Release: a new feature, minor version. Record it in `ROADMAP.md`. Known
  gap: a change only in the engine Python package does not start a release
  of the engine package by itself (follow-up outside this spec).

## Clarifications

### Session 2026-12-20

- Q: Name? A: `031-python-recipe-builder`.
- Q: Smallest useful result? A: foliations, faults and unconformities, then
  build (story 1). Folds, splays and other relations are story 2.
- Q: Method names? A: the names and main arguments of `GeologicalModel`. An
  argument that the engine does not support gives an error that names it.
- Q: Which v1 examples get a v2 twin? A: each example whose model the engine
  can build. The others are in a list with the reason.
- Q: Where does the builder live? A: in the Python package of the engine,
  with the spec 028 model. No Rust change.
- Q: How is data given? A: both ways, as in `GeologicalModel`: one model
  table with a feature name column, and rows given with one feature.
- Q: When is the recipe checked? A: each method checks its own arguments at
  once. The engine loader does the full check when the user builds or checks.
- Q: How does the user change the model after build? A: the user changes the
  builder and builds again. The builder gives its recipe mapping and can
  save a recipe file. Edits on the built model do not change the builder.
- Q: A feature has its own rows and the model table has rows with its name?
  A: the feature's own rows win, with a warning.
- Q: How do the tests prove a v2 example? A: each v2 example runs with no
  error. The golden cases with a twin are also compared with the reference
  (SC-001).
- Q: Speed limit for the builder? A: none. The solve time is the engine's.
- Q: Notebook display? A: a text summary and an HTML table.
- Q: Defaults? A: the engine defaults. An argument that the user gives
  overrides the engine default (FR-018).
- Q: v1 folder? A: move the present examples into v1 with no code change, and
  keep the old page links working.
- Q: Release? A: a new feature, minor version.
- Q: Build order? A: on the spec 028 branch.
- Q: Method names? A: short `add_` names with the v1 noun.
- Q: How does a method refer to another feature? A: by name or by the handle
  that its method gives. The recipe stores the name (FR-020).
- Q: Onlap unconformities in story 1? A: yes. The builder makes version 3
  onlap events directly, so the spec 026 converter defect does not apply.
- Q: Examples that build no model? A: data preparation, visualisation and
  exporting get a twin. Logging, the 2D interpolation comparison and updating
  fault geometry go in the list with a reason.
- Q (plan OP4): where does an onlap unconformity go? A: as in v1: on the
  older foliation, whose top is the given value. Scenario 7 is changed.
- Q (plan OP6): unit ids of the five cases whose twin gives `nconf` a unit? A:
  compare only the surfaces and the fault displacement for these cases.
