# Feature spec: A Python object and a command line on the Rust engine

**Feature**: `028-engine-python-object-cli` | **Created**: 2026-12-10 | **Status**: Draft

**Input**: The step after surfaces and block model export in the Rust-only
modelling workflow (`ROADMAP.md`, "Rust-only modelling workflow (specs 016
on)"): a thin Python object and a command line on the engine. "The modelling
workflow must run from Rust with no Python. Python becomes a thin wrapper."

<!--
A spec says WHAT the user needs and WHY. It does not say HOW.
Write in ASD-STE100 Simplified Technical English.
-->

## Context

These facts are from the branch `feat/025-native-fold` (specs 016 to 025 and
029 built).

- The engine (the Rust model of specs 016 to 020) loads a version 3 recipe
  from a file or from text. It accepts edits and reports what each edit
  affects. An update solves only the stale features. A failed update undoes
  all pending edits. The engine evaluates the value of a feature, gradients,
  unit ids and the fault displacement at points. It saves the recipe with or
  without the solved fields, and it loads the solved fields with no solve.
- The engine accepts these edits: data rows, a setting, the bounding box, add
  or remove a feature, add or remove a relationship, a history edit, and the
  displacement, profile, steps and geometry updates of a fault.
- The engine can hold a feature that Python defines (an external feature). It
  evaluates such a feature through a callback. This spec does not use it
  (Out of scope).
- The engine reads recipe version 3 only. A converter changes a version 2
  recipe to version 3. Python 1.x cannot read version 3 (spec 020).
- The engine errors have kinds: recipe error, recipe version, unknown feature,
  data error, edit error, a feature that is in use, instruction error,
  no callback, callback failed, unsupported events, no convergence, pending edits, blocked features, and
  others.
- The engine has no progress report and no cancel.
- The Python package `loop-model-core` (module `loop_model_core`) holds only
  two classes: the fault chain and the grid field of spec 007, and a fault
  kernel version number. It has no class for the engine. It uses the stable
  Python interface from Python 3.9 (one wheel for each platform). It releases
  the Python lock during the fault kernel work. Its errors are value errors
  and runtime errors with a text.
- The wheel workflow builds wheels for Linux x86_64, Linux aarch64, macOS
  arm64, macOS x86_64 and Windows x86_64.
- The Python native path of specs 009 to 011 looks for a native model class
  and a native model version in `loop_model_core`. The package on this branch
  has neither, so `GeologicalModel` uses the pure Python build.
- The engine has no command line. Three example programs of the engine crate
  build a recipe and save it, evaluate a recipe against a reference, and save
  a recipe again. A fourth converts a version 2 recipe. They are test tools
  and are not released.
- `GeologicalModel` is the public entry point of LoopStructural. Its public API
  is a hard compatibility boundary (constitution). It reads and writes recipe
  version 2.
- The retire list of spec 013 names the Python modules to remove after each
  gate of the golden suite of spec 008. Some modules wait for a passing gate
  (specs 011 and 015).
- Words used in this spec, with those of specs 016 to 020:
  - **engine**: the Rust model that loads a recipe, accepts edits, updates and
    evaluates.
  - **Python object**: the new Python class of this spec. It holds one engine.
  - **command line**: the new program of this spec. It runs the engine with no
    Python.
  - **output set**: the files that a build writes: the recipe, the solved
    fields, and the surfaces and the block model of spec 027.

## Decisions before this spec

- The modelling workflow runs from Rust with no Python. Python is a thin
  wrapper (`ROADMAP.md`, 2026-12-08).
- `GeologicalModel` does not change in specs 016 and 017 (`ROADMAP.md`).
- The engine reads and saves recipe version 3 only. Python reads version 3
  through the Python view over the model (spec 020).
- The Python binding can export the engine with the name `GeologicalModel`
  (`ROADMAP.md`, "Names", 2026-12-09). This is a possibility, not a decision.
- The Python modelling code is removed one stage after each gate of the golden
  suite (spec 013, C-010). The pure Python build stays for the features that
  the engine does not support.
- The engine crates have no Python dependency. Only the binding crates have one
  (spec 013).

## Place in the code

The project has no architecture model. The spec touches these packages:

- The model binding package (`loop_model_core_py`) grows: the Python object,
  its errors and its edit forms.
- A new command line program on the engine.
- The engine (`loop_model_core`) grows a progress report and a cancel request
  (FR-011).
- `GeologicalModel` does not change (FR-019).

## User and ownership

This spec serves two users:

- A Python user (a script, a notebook, the QGIS plugin or map2loop) that
  builds and edits a model from a version 3 recipe.
- A user of a shell, a batch system or a non-Python program that builds a
  recipe to files with no Python.

The engine owns the recipe, the edits, the update, the evaluation and the save.
The Python object owns only the conversion of Python values to engine values
and back, and the Python errors. The command line owns only its arguments, its
files and its exit codes.

## User scenarios and tests

### User story 1: Load, update and evaluate in Python (priority: P1)

A Python user loads a version 3 recipe, updates the model and evaluates it at
points that are a numpy array.

**Why this priority**: it is the smallest useful Python result. With no Python
object, a Python user cannot use the engine.

**Independent test**: load `an_fault_throw` (converted to version 3), update,
evaluate at the reference points and compare with the engine results from Rust.

**Acceptance scenarios**:

1. **Given** a version 3 recipe file, **when** the user makes the Python object
   from it, **then** the object holds an engine with all features stale, or
   with the saved solved fields if they are next to the recipe.
2. **Given** a version 3 recipe as text or as a Python mapping, **when** the
   user makes the Python object, **then** the result is the same as from a
   file.
3. **Given** a loaded object, **when** the user calls the update, **then** the
   object returns an update report with the built features, the solve
   reports, the events that cannot be built, the blocked features, the
   excluded data rows, the warnings and the group reports (FR-003).
4. **Given** a built object and an array of N by 3 points, **when** the user
   asks for the value of a feature, the gradients, the unit ids or the fault
   displacement, **then** the object returns a numpy array with N rows, equal
   to the engine result from Rust.
5. **Given** a version 2 recipe, **when** the user loads it, **then** the
   object gives an error that names the convert command.

### User story 2: Edit and update in Python (priority: P1)

A Python user changes data, settings or the history, and updates. Only the
affected features are solved.

**Why this priority**: an edit with a partial update is the reason to hold a
model in memory (specs 016 and 019).

**Independent test**: in a model with 1 faulted and 1 unfaulted foliation,
apply each edit kind and check the impact report and the update report.

**Acceptance scenarios**:

1. **Given** a loaded object, **when** the user applies an edit of a kind that
   the engine accepts, **then** the object returns the impact of the edit: the
   affected features and the effect on each one.
2. **Given** pending edits, **when** the user evaluates, **then** the object
   returns the values of the last good snapshot, as the engine does (spec
   017). **Given** pending edits, **when** the user saves with the solved
   fields, **then** the object gives the pending-edits error of the engine.
3. **Given** pending edits, **when** the update fails, **then** all pending
   edits are undone, and the Python error names the feature and the cause.
4. **Given** data rows as a mapping of column names to arrays, or as a pandas
   table, **when** the user edits the data of a feature, **then** the engine
   receives the same rows.

### User story 3: Save and load in Python (priority: P1)

A Python user saves a built model with its solved fields and loads it again
with no solve.

**Why this priority**: a model with 94 faults takes more than 40 s to solve (spec 010).

**Independent test**: save, load and compare values and unit ids.

**Acceptance scenarios**:

1. **Given** a built object, **when** the user saves it with its solved
   fields and loads the file, **then** no solve runs for the features that
   the solved fields file gives (specs 017 to 025), and the values and unit
   ids are identical.
2. **Given** a built object, **when** the user saves it, **then** the files
   are the same as the files that the engine writes from Rust.

### User story 4: Surfaces and block model in Python (priority: P2)

A Python user gets the surfaces and the block model of spec 027 as numpy
arrays.

**Why this priority**: it is the usual end product of a model. It depends on
spec 027.

**Independent test**: for 1 golden case, compare the arrays with the output of
spec 027 from Rust.

**Acceptance scenarios**:

1. **Given** a built object, **when** the user asks for a surface, **then** the
   object returns the vertices and the triangles of spec 027 as numpy arrays.
2. **Given** a built object, **when** the user asks for the block model,
   **then** the object returns the unit ids of spec 027 and the grid that they
   belong to.

### User story 5: Build a recipe from the command line (priority: P1)

A user runs one command on a recipe. The command builds the model and writes
the output set. Python is not installed.

**Why this priority**: it proves the workflow runs from Rust with no Python.

**Independent test**: on a computer with no Python, run the command on
`an_fault_throw` and on `ex_basic_6_unconformities_and_faults` (version 3),
then compare the files with those of the Python object.

**Acceptance scenarios**:

1. **Given** a version 3 recipe, **when** the user runs the build command,
   **then** the command writes the recipe and its solved fields, and returns
   exit code 0.
2. **Given** a build command with a request for surfaces or for the block
   model, **when** it runs, **then** it also writes them in the formats of
   spec 027.
3. **Given** a recipe with blocked features or features that cannot be built,
   **when** the user runs the build command, **then** the command writes the
   output set and the summary, and returns exit code 1.
4. **Given** a recipe with solved fields next to it, **when** the user runs
   the build command, **then** only the stale features are solved.
5. **Given** a bad recipe, a recipe of an unsupported version or a failed
   solve, **when** the command runs, **then** it writes one error message to
   the error stream, writes no partial output set, and returns an exit code
   that is not 0.
6. **Given** a build, **when** it ends, **then** the command writes a summary:
   the built features, the blocked features, the warnings and the time.
7. **Given** a version 2 recipe, **when** the user runs the convert command,
   **then** the command writes the version 3 recipe.
8. **Given** a points file (CSV with the columns `X,Y,Z`, or `.npy`), **when**
   the user runs the evaluate command, **then** the command writes the
   results in the format that the suffix of the output file names.
9. **Given** a build that runs, **when** the user sends an interrupt signal,
   **then** the command stops before the next feature, writes no output set,
   and returns exit code 130.

### User story 6: Keep the work of other Python threads (priority: P2)

A user runs an update in one Python thread. A user interface or a server in
another Python thread continues to work.

**Why this priority**: the QGIS plugin and the viewers call the model from a
user interface.

**Independent test**: during a long update, a second Python thread counts.

**Acceptance scenarios**:

1. **Given** an update, a save, a load or an evaluation that runs, **when**
   another Python thread runs, **then** it is not stopped by the Python lock.
2. **Given** an update that runs, **when** the user asks for progress or a
   cancel from another thread, **then** the call does not wait for the
   update. A cancel stops the update soon, also in a solve, and the object
   keeps the pending edits and the last good snapshot (FR-011).

### User story 7: Relation to `GeologicalModel` (priority: P2)

A user of `GeologicalModel` continues to use the same scripts. A new user can
start with the Python object.

**Why this priority**: the constitution makes the public `GeologicalModel` API
a hard boundary.

**Independent test**: the public API snapshot test and the full test suite.

**Acceptance scenarios**:

1. **Given** the public API snapshot, **when** this spec is built, **then** the
   snapshot has no difference.
2. **Given** a script that uses `GeologicalModel`, **when** it runs after this
   spec, **then** the result is the same as before this spec.

### Edge cases

- An array of points that is not N by 3, has a type other than float, or is
  not contiguous: the object converts a float array with a copy, and gives a
  value error for a wrong shape. An array with 0 rows gives an array with 0
  rows.
- A point with a NaN coordinate: the result at that point is the result of the
  engine for that point.
- A feature name that the recipe does not have: an error that names the
  feature.
- A Python function given as a feature, a profile or a region: a type error
  (FR-012).
- Two Python threads that use one object at the same time: one call waits for
  the other. No call sees a part of an update.
- An object that is copied or pickled: a type error that names the save
  (FR-021).
- A save path in a folder that does not exist: an error that names the path.
- The command line on an output folder that holds an earlier output set: the
  command replaces it only if the user asks for it. Else the command stops
  with an error.
- A recipe with relative data paths: the object and the command line read them
  from the folder of the recipe. A recipe given as text or a mapping reads them
  from a folder that the user gives, else from the current folder.

## Requirements

### Functional requirements

- **FR-001** (story 1): The Python package `loop-model-core` MUST give a
  Python object that holds one engine. The object MUST be thin: each model
  operation MUST run in the engine. The object MUST NOT hold a second copy of
  the recipe, the data or the solved fields. The object MUST be named `Model`.
  The package MUST NOT export `NativeModel` or `NATIVE_MODEL_VERSION`, so that
  the native path of `GeologicalModel` (specs 009 to 011) stays off.
- **FR-002** (story 1): The object MUST load a recipe from a file, from text
  (YAML or JSON) or from a Python mapping. It MUST accept the load options of
  the engine: read the solved fields or not, and the number of threads.
  The object and the command line MUST read
  recipe version 3 only. A version 2 recipe MUST give an error that names the
  convert command of FR-013. The engine error text MUST name that command, so
  that the Python text and the command-line text are the engine text (FR-009).
- **FR-003** (story 1): The object MUST give the update and its report: the
  built features, the solve reports, the events that cannot be built, the
  blocked features, the excluded data rows, the warnings and the group
  reports.
- **FR-004** (story 1): The object MUST evaluate at an N by 3 numpy array of
  float values: the value of a named feature, the gradients of a named
  feature, the unit ids and the fault displacement (total and for one fault).
  Each result MUST be a numpy array with N rows. Each result MUST be equal, bit
  for bit, to the engine result from Rust with the same number of threads.
- **FR-005** (story 2): The object MUST accept each edit kind that the engine
  accepts, and return the impact of the edit. Data rows MUST be accepted as a
  mapping of column names to arrays. A pandas table MUST be accepted when
  pandas is installed. The package MUST NOT need pandas.
- **FR-006** (story 2): The object MUST give read access to the recipe as a
  Python mapping, the history, the stale features, the revision of each
  feature and the boundary values of each group. It MUST give no access that
  changes the engine except through an edit.
- **FR-007** (story 3): The object MUST save the recipe, with or without the
  solved fields, in the format of the engine. A load of the saved files MUST
  give the same result as a load from Rust.
- **FR-008** (story 4): The object MUST give the surfaces and the block model of
  spec 027 as numpy arrays, with the same content as from Rust. For a block
  model, the object MUST also give the grid, and the rotation and origin of
  the local frame of spec 027.
- **FR-009** (stories 1 to 4): Each engine error MUST become a Python exception
  of one LoopStructural engine error class, with one subclass for each error
  kind of the engine. The text MUST be the engine text. A wrong argument (shape,
  type, unknown option) MUST be a value error or a type error. A panic in the
  engine MUST become a Python exception, and MUST NOT stop the Python process.
- **FR-010** (story 6): The object MUST release the Python lock during each
  update, save, load, evaluation, surface and block model call. It MUST take
  the lock again only to call Python (a progress function).
- **FR-011** (story 6): The engine MUST report each feature that starts and
  ends an update. A cancel request MUST stop the update soon, also in the
  middle of a solve (cascade from spec 037). After a cancel, the engine MUST keep the pending edits and the last
  good snapshot, and the user can update again. The report and the cancel MUST
  be available to the Python object and to the command line (a cancel is an
  interrupt signal).
- **FR-012** (story 2): The object MUST NOT accept a Python function as a
  feature, a profile or a region. It MUST give a type error for one. The
  linearised forms of Python functions go to a later spec.
- **FR-013** (story 5): A command line program MUST build a version 3 recipe
  and write the output set with no Python. It MUST have these commands: build
  (load, update, save the recipe and the solved fields; optional surfaces and
  block model of spec 027), evaluate (values, unit ids or displacement at the
  points of a file: CSV with the columns `X,Y,Z` or `.npy`, chosen by the file
  suffix, for both the points and the results), and convert (version 2 to version 3). Each command MUST
  give help text.
- **FR-014** (story 5): The command line MUST return exit code 0 on success, 1
  when a build ends with blocked features or features that cannot be built,
  2 on a usage, load, solve or save error, and 130 on a cancel. On exit code 1
  it MUST write the output set and the summary. On exit codes 2 and 130 it MUST
  write no output set. The command line MUST NOT leave a partial output set at
  the target.
- **FR-015** (story 5): The command line MUST be able to write the build
  summary (story 5) as JSON, so that another program can read it.
- **FR-016** (story 5): The command line MUST be a Rust program. It MUST be
  built for the 5 wheel platforms with each release of the native crates and
  attached to that release. The Python package MUST also install it as a
  command.
- **FR-017** (story 1): The Python object MUST be in the existing wheel of
  `loop-model-core`, with the stable Python interface from Python 3.9: one
  wheel for each of the 5 platforms of the wheel workflow. The wheel MUST need
  only numpy.
- **FR-018** (story 1): The package MUST give the engine version
  (`ENGINE_VERSION`) and the highest recipe version that it reads. A caller
  checks `ENGINE_VERSION`; this spec adds no check in LoopStructural.
- **FR-019** (story 7): The Python object MUST be a separate new object with its
  own name. `GeologicalModel` MUST NOT change in 1.x. A later 2.0 spec decides
  any delegation.
- **FR-020** (story 7): This spec MUST NOT remove a Python module of the
  retire list of spec 013. The plan MUST also record the FR-019 decision in
  `ROADMAP.md`. The plan MUST record in `ROADMAP.md` the condition to
  remove each module: the owner gate of spec 008 passes on the engine through
  the Python object, and the delegation decision of FR-019 is made.
- **FR-021** (story 6): One object MUST be safe to use from two Python threads.
  A call MUST wait for a running update. A progress read and a cancel request
  MUST NOT wait for a running update. A copy or a pickle of the object MUST
  give a type error that names the save.
- **FR-022** (stories 1 and 5): The Python object and the command line MUST
  NOT change the engine results. A difference between Rust, the object and the
  command line is a defect. This applies on the same platform with the same
  number of threads. Across platforms, SC-007 gives the tolerance.

## Success criteria

- **SC-001**: For `an_fault_throw`, `ex_basic_6_unconformities_and_faults` and
  `ex_advanced_1_map_with_faults` (version 3), 100 % of the values, gradients,
  unit ids and displacements from the Python object are equal, bit for bit, to
  the engine results from Rust at the same points with 1 thread.
- **SC-002**: Each edit kind of the engine (12 kinds) has at least 1 Python
  test that checks the impact and the features that the update solves.
- **SC-003**: Each error kind of the engine has at least 1 Python test that
  checks the exception class. 0 engine panics stop the Python process in the
  test suite.
- **SC-004**: For `an_fault_throw` with 1 thread and 1 million evaluation
  points, the time of a value
  evaluation through the Python object is at most 1.10 times the time from Rust,
  plus 5 ms.
- **SC-005**: During an update that takes at least 1 s, a second Python thread
  runs at least 100 loop steps of 1 ms each.
- **SC-006**: A save and load through the Python object gives 0 solves and
  identical values and unit ids, for `an_fault_throw`.
- **SC-007**: On 1 computer with no Python installed, the command line builds
  `an_fault_throw` and `ex_basic_6_unconformities_and_faults` with exit code 0.
  The solved fields agree with those of the Python object within 1e-8 times the
  largest box side.
- **SC-008**: Each exit code of FR-014 has at least 1 test. A failed build
  leaves the output folder as it was before the build.
- **SC-009**: A clean install of the wheel with numpy only, on each of the 5
  platforms, loads, builds and evaluates `an_fault_throw` in a smoke test.
- **SC-010**: The public API snapshot of `GeologicalModel` has 0 differences,
  and the full `pytest` suite has 0 new failures, with and without the package
  installed.
- **SC-011**: A cancel request during a model of at least 5 features stops the
  update, and no other solve starts (cascade from spec 037). After the cancel, the pending edits are kept,
  the values are those of the last good snapshot, and a new update builds the
  model.
- **SC-012**: A Python function given as a feature, a profile or a region gives
  a type error in a test (FR-012).
- **SC-013**: A test reads the recipe, the history, the stale features, the
  revisions and the boundary values through the object, and finds no method
  that changes the engine without an edit (FR-006).
- **SC-014**: The `evaluate` command of the command line gives values equal,
  bit for bit, to the Python object for `an_fault_throw`, for CSV and for
  `.npy` (FR-013). Each command gives help text with exit code 0.
- **SC-015**: The JSON summary of FR-015 parses, and holds the built features,
  the blocked features, the warnings and the time.
- **SC-016**: The release workflow attaches the command line for the 5
  platforms, and the wheel puts it on the path (FR-016).
- **SC-017**: The package gives `ENGINE_VERSION` and does not export
  `NativeModel` or `NATIVE_MODEL_VERSION`, in a test (FR-001, FR-018).
- **SC-018**: A copy and a pickle of the object each give a type error that
  names the save (FR-021).

## Risks

- The pandas table of FR-005 can hide a copy of the data. The plan must measure
  it for 1 million rows.
- The output formats of surfaces and block model come from spec 027. A change
  there changes the command line.
- Two Python packages can then build a model (`GeologicalModel` and the new
  object). The documentation must tell the user which one to use.

## Out of scope

- A change of the public `GeologicalModel` API (FR-019).
- Python functions as features, profiles or regions, and their linearised
  forms (tables, grid fields): a later spec (FR-012).
- The `loop_link` adapter that sends surfaces and block models to the viewer:
  a later spec.
- Version 2 recipes, except the convert command (FR-002).
- The removal of Python modules of the retire list (FR-020).
- A JavaScript or WebAssembly view of the engine.
- A graphical interface, and a change of the QGIS plugin.
- New model features. The Python object gives what the engine gives (specs
  021 to 027).
- A cancel inside one solve. Spec 037 adds it.
- A conda package.

## Dependencies

- Spec 020 (geological history): the object and the command line read recipe
  version 3.
- Spec 027 (surfaces and block model export): stories 4 and the surface and
  block model output of story 5 need it. Stories 1 to 3, 5 (without surfaces)
  and 6 do not.
- Build order: after specs 025, 026 and 027, on a branch that merges them.
- Specs 021 to 026 add features to the engine. The object and the command line
  give them with no change, because they pass each feature through.

## Clarifications

Session 2026-12-17 (maintainer, gap mode):

- Q (FR-019): Relation to `GeologicalModel`? A: A separate new object.
  `GeologicalModel` does not change in 1.x.
- Q (FR-002): Version 2 recipes? A: Version 3 only. A version 2 recipe gives an
  error that names the convert command.
- Q (FR-011): Progress and cancel? A: Yes, per feature.
- Q (FR-012): Features that Python defines? A: Case by case, as a linearised
  form: a piecewise linear table for a fault or fold profile, a regular grid
  field for an external feature or a region function. No Python callback.
- Q (FR-016): Release of the command line? A: A Rust program attached to each
  release for the 5 platforms, and a command of the Python package.
- Q (FR-021): Copy and pickle? A: No. A type error names the save.

Session 2026-12-17 (maintainer, after review):

- Q1: Who adds the linearised forms of Python functions? A: A later spec. This
  spec gives a type error for a Python function (FR-012).
- Q2: Class name and the native path of `GeologicalModel`? A: `Model`. The
  package does not export `NativeModel` or `NATIVE_MODEL_VERSION`; a caller
  checks `ENGINE_VERSION` (FR-001, FR-018).
- Q3: What does a cancel do? A: It keeps the pending edits and the last good
  snapshot. The command line returns exit code 130 (FR-011, FR-014).
- Q4: Does a build with blocked features write the output set? A: Yes, with
  exit code 1 (FR-014).
- Q5: File formats of the evaluate command? A: CSV `X,Y,Z` or `.npy`, chosen by
  the suffix, for points and results (FR-013).
- Q6: Who owns the `loop_link` adapter? A: A later spec (Out of scope).

### Cascade from spec 035 (2026-12-21)

- Spec 035 adds a direction query for frame coordinates to the engine. The
  gradient query keeps its meaning (the gradient of the distance), so FR-004
  does not change. The object does not expose the direction query now. A
  later spec adds it when a user needs it.
