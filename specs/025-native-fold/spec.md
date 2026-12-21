# Feature spec: Build folds in the Rust engine

**Feature**: `025-native-fold` | **Created**: 2026-12-10 | **Status**: Draft

**Input**: Step 8 of the Rust-only modelling workflow: fold frames and folded
features, with the rotation profiles supplied in the recipe or fitted in the
engine, with no Python. This changes spec 011 C-004, which keeps the fit in
Python.

<!--
A spec says WHAT the user needs and WHY. It does not say HOW.
Write in ASD-STE100 Simplified Technical English.
-->

## Context

These facts are from the branch of spec 019 (`feat/019-native-fault`), with
the changes of specs 021 and 029 (`feat/029-pli-orthogonal-weight`): fold
frames on a mesh can use the frame instructions of spec 021.

- The engine can solve and evaluate a folded feature, but only from a job that
  Python makes (spec 011). The engine has the fold constraints (fold
  orientation, fold axis, fold normalisation with the sign check, fold
  regularisation), the fold methods on a tetrahedral mesh (the discrete fold
  method and the quadratic fold method with its two sample rules) and the
  evaluation of the two built-in profile types (Fourier series and
  trigonometric) from given parameters.
- In the recipe path the engine builds no fold. Fold frames, folded fold frames
  and folded foliations are blocked, and so is a foliation with a `fold` block or
  a `frame` block. The foliation instructions reject the discrete fold method
  and the quadratic fold method.
- The recipe path rejects `solver: lu`. Spec 011 C-005 builds `lu` with the
  engine solver and a ridge term, but only in the Python-made job.
- The recipe gives the fold settings: the fold frame of a feature, the fold axis
  or the switch for the mean intersection lineation, the limb and axis
  wavelengths and the switches that compute them, the S-variogram switch, the
  profile types, the fold weights and the fold-norm inversion. The recipe has no
  key for the fitted parameters of a profile.
- Python computes these items for a folded feature (the behaviour to match):
  1. The data of the folded feature are restored through its faults.
  2. The fold axis: the given axis; or the mean of the intersection lineations of
     the data and fold frame coordinate 0; or a fitted axis rotation profile
     against fold frame coordinate 1.
  3. The limb rotation angles of the data against fold frame coordinate 0, then
     a fitted limb rotation profile.
  4. Each fit: a first guess of the wavelength from the S-variogram (peaks and
     troughs of the semivariogram) when the switch is on, a given wavelength in
     place of the guess when the recipe gives one, then a nonlinear least squares
     fit of the tangent of the angle (scipy `curve_fit`). If the fit fails,
     Python logs an error and keeps the first guess.
- The history of spec 020 holds a fold as a placeholder event with a name and an
  optional frame. The engine does not build it. A group can name a declared
  folded foliation as its function. A feature names its fold frame with the
  `fold_frame` key.
- The re-solve gate of spec 011 passed for all fold cases. The gate failed on a
  fault case and on the gradient of coordinate 2 of a fold frame on a mesh,
  which Python makes as a cross product (spec 019, difference 6). The Python
  fold and fit modules stay (spec 013, "Kept").
- The golden fold cases (spec 008): `an_fold` (analytic, a fold frame and a
  folded foliation, discrete fold method), `ex_fold_1_folded_foliation`
  (fold frame on PLI), `ex_fold_2_refolded_folds` (a fold frame, a folded fold
  frame and a folded foliation; `solver: lu`) and `ex_fold_3_p2_fold`
  (quadratic fold method, `gauss4`). No golden case has a faulted fold. The
  fault evaluation set has one model, `faulted_fold`, that is not a recipe.
- Words used in this spec, with those of specs 016 to 020:
  - **fold frame**: the structural frame that folds a feature. Coordinate 0 is
    the axial surface, coordinate 1 the fold axis direction.
  - **folded feature**: a folded foliation or a folded fold frame.
  - **rotation profile**: the fold limb rotation or the fold axis rotation, as
    a function of a fold frame coordinate.
  - **profile fit**: the wavelength guess and the parameter fit of a rotation
    profile.

## Decisions before this spec

- The rotation profile is supplied in the recipe or fitted in the engine
  (ROADMAP, step 8). This changes spec 011 C-004 and spec 011 FR-006. The
  Python fit does not change.
- This spec does not depend on steps 5 to 7 (faulted faults, abutting faults,
  splays).
- The engine reads recipe version 3 only. The test recipes are the golden
  recipes converted to version 3 (spec 020).
- A failed build undoes all pending edits (spec 017).
- Author decision: a fold frame on FDI depends only on specs 017, 019 and 020. A
  fold frame on PLI or P2 uses the frame instructions on a mesh of spec 021 (PLI
  and P2 fault frames), because a fault frame and a fold frame are the same kind
  of structural frame. Spec 021 is built.

## User and ownership

This spec serves a Rust application that links the engine.

The engine owns the fold instructions, the rotation angles, the profile fit,
the update and the fold queries. The interpolation methods own the solve.

## User scenarios and tests

### User story 1: Build a fold frame and a folded foliation (priority: P1)

A user loads a recipe with a fold frame and a folded foliation. The engine
builds the frame, computes the fold axis and the rotation angles, fits or reads
the profiles, makes the instructions, builds the folded foliation and gives
values and unit ids.

**Why this priority**: it is the first folded model with no Python.

**Independent test**: build `an_fold` from the recipe and compare with the
analytic measure and the Python reference.

**Acceptance scenarios**:

1. **Given** a recipe with an FDI fold frame, **when** the model is updated,
   **then** the frame is built with its coordinates, as a structural frame of
   spec 019.
2. **Given** a folded foliation with a given fold axis, **when** its
   instructions are made, **then** they hold the fold constraints with the
   weights of the recipe, and agree with Python.
3. **Given** a folded foliation with the mean intersection lineation switch,
   **when** its instructions are made, **then** the fold axis is the mean of the
   intersection lineations, as in Python.
4. **Given** a folded foliation with no fold axis, **when** its instructions are
   made, **then** the engine fits an axis rotation profile against fold frame
   coordinate 1.
5. **Given** a folded foliation with the discrete fold method or the quadratic
   fold method, **when** the model is updated, **then** it is built on its mesh.
6. **Given** a built folded foliation in a group, **when** the user asks for
   unit ids, **then** they follow the stratigraphic column.
7. **Given** a folded feature, **when** the user reads its instructions,
   **then** no solve of that feature runs.
8. **Given** a foliation with a `fold` block, **when** the model is updated,
   **then** it is built as the same folded foliation with explicit keys
   (FR-019).
9. **Given** a history fold event and a folded feature with its own
   `fold_frame` key and fold settings, **when** its instructions are made,
   **then** they use the keys of the feature, not the defaults of the event
   (FR-018).
10. **Given** a group that is older than two history fold events, **when** the
    recipe is loaded, **then** an error names the group and both events.
    [Amended by spec 026 (cascade), 2026-12-17: a fold event in the other list of a
    domain fault event does not count (spec 026).]

### User story 2: Fit or supply the rotation profiles (priority: P1)

A user lets the engine fit the profiles, or gives the profiles in the recipe.

**Why this priority**: the fold shape depends on the profile. Without the fit
in the engine, the workflow needs Python.

**Independent test**: for each golden fold case, compare the rotation angles,
the wavelength guess and the fitted parameters with Python.

**Acceptance scenarios**:

1. **Given** a folded feature with the wavelength switch on and no wavelength,
   **when** the profile is fitted, **then** the wavelength guess comes from the
   S-variogram and agrees with Python.
2. **Given** a folded feature with a wavelength in the recipe, **when** the
   profile is fitted, **then** the fit starts from that wavelength, as in Python.
3. **Given** a folded feature with a Fourier series or a trigonometric profile
   type, **when** the profile is fitted, **then** the profile agrees with the
   Python fit (SC-003).
4. **Given** a recipe that supplies the profile parameters, **when** the model
   is updated, **then** the engine uses them and does not fit.
5. **Given** a fit that does not converge, **when** the model is updated,
   **then** the engine keeps the first guess, as Python does, and the report has
   a warning that names the feature and the profile.
6. **Given** a built fold, **when** the user asks for the rotation angles, the
   fitted profile or the S-variogram, **then** the engine gives them.

### User story 3: Edit and update (priority: P1)

A user edits a built folded model. The update solves only what the edit
affects.

**Why this priority**: it is the reason to hold a model in memory.

**Independent test**: in a model with a fold frame, a folded foliation and an
unfolded foliation, edit each part and check the update report.

**Acceptance scenarios**:

1. **Given** a built model, **when** data of the fold frame change, **then** the
   update solves the frame, fits the profiles of each feature that the frame
   folds again, and solves those features. It solves no other feature.
2. **Given** a built model, **when** data of a folded foliation change, **then**
   the update fits its profiles again and solves that foliation only.
3. **Given** a built model, **when** a fold weight, the fold axis, a profile
   type, a wavelength or a supplied profile changes, **then** the update solves
   the folded feature, and not the fold frame.
4. **Given** a built model, **when** the fold frame of a feature changes, **then**
   that feature is solved again (spec 016).
5. **Given** a fit or a solve that fails, **when** the model is updated,
   **then** all pending edits are undone, and the error names the feature.

### User story 4: Folded fold frames (priority: P2)

A user builds a refolded fold: a fold frame, a folded fold frame that it folds,
and a folded foliation that the folded fold frame folds.

**Why this priority**: refolded folds are a main fold workflow, and the recipe
has this kind.

**Independent test**: build `ex_fold_2_refolded_folds`.

**Acceptance scenarios**:

1. **Given** a folded fold frame, **when** the model is updated, **then**
   coordinate 0 is built with the fold method on its mesh and the other
   coordinates as frame coordinates, as in Python.
2. **Given** a chain of folds, **when** the model is updated, **then** each fold
   frame is built before each feature that it folds.
3. **Given** a fold frame with `solver: lu`, **when** it is built, **then** the
   engine solves it with its own solver and a ridge term (spec 011 C-005).

### User story 5: Fold frames on a mesh (priority: P2)

A user builds a fold frame with the method PLI or P2.

**Why this priority**: one golden case uses a PLI fold frame.

**Independent test**: build `ex_fold_1_folded_foliation`.

**Acceptance scenarios**:

1. **Given** a fold frame with the method PLI or P2, **when** the model is
   updated, **then** the frame is built with the frame instructions on a mesh
   of spec 021.
2. **Given** a fold frame coordinate 2 with no data, **when** it is built,
   **then** it follows the rule of spec 019 (difference 6).

### User story 6: Faulted folds (priority: P2)

A user builds a fold frame or a folded feature that a fault displaces.

**Why this priority**: real folded areas have faults.

**Independent test**: build a version 3 recipe of the `faulted_fold` model of
the fault evaluation set, with a Python reference.

**Acceptance scenarios**:

1. **Given** a fault that acts on a fold frame, **when** the model is updated,
   **then** the fault is built first and the frame uses the restored data.
2. **Given** a fault that acts on a folded foliation, **when** the rotation
   angles are computed, **then** they use the data rows as given, as in Python,
   and the solve uses the restored rows.
3. **Given** a change of a fault, **when** the model is updated, **then** the
   folded features that the fault acts on are fitted and solved again.

### User story 7: Save and load (priority: P2)

A user saves a built folded model and loads it again without a solve or a fit.

**Why this priority**: a user can solve again until this works.

**Independent test**: save, load and compare.

**Acceptance scenarios**:

1. **Given** a built model with folds, **when** it is saved with its solved
   fields and loaded, **then** it is not solved or fitted again, and gives the
   same values, unit ids and profiles.

### Edge cases

- A folded feature with too few data to fit a profile: the same result as
  Python (the first guess is kept), and the report has a warning that names the
  feature.
- An S-variogram with no clear peak: the wavelength guess is that of Python.
  If Python gives 0 or no value, the engine gives an error that names the
  feature and asks for a wavelength.
- Fold frame coordinate 0 or 1 with no valid values at the data points: an error
  that names the frame and the coordinate, as in Python.
- A fold normalisation weight of 0: gradient data in place of normal data, as
  in Python.
- An inverted fold norm, and each fold-norm alignment action (none, warn,
  correct): as in Python. A warning goes to the update report.
- A point outside the mesh of a folded feature: no value (NaN), as today.
- A fold frame that folds a feature and is also a base or a cut of an
  unconformity (spec 018): the fold frame coordinate is not a foliation, so the
  cut is blocked, as in spec 019 for a source that is not a foliation.
- A fold frame or a folded feature with a `regions` entry: blocked, with each
  feature that depends on it.
- A folded feature whose fold frame is blocked: blocked.
- A fold cycle (a frame that a feature it folds also folds): an error at load
  (spec 016).
- A history fold event whose frame differs from the `fold_frame` key of a
  feature it folds: the key of the feature wins (FR-018).
- A group that is older than two history fold events: an error at load that
  names the group and both events, and asks for an explicit `fold_frame` key.
  Refolding by position is out of scope; use a folded fold frame.
  [Amended by spec 026 (cascade), 2026-12-17: a fold event in the other list of a domain
  fault event does not count for this error.]
- A profile type that is not built in (a Python function): an error that names
  the feature and the profile.

## Requirements

### Functional requirements

- **FR-001** (story 1): The engine MUST build fold frames from the recipe and
  their data, with no part from the caller, with the frame rules of spec 019.
- **FR-002** (story 1): The engine MUST make the instructions of a folded
  feature from the recipe, the data and the solved fold frame: the fold axis
  from its three sources, the rotation angles, the profiles, the fold
  constraints with their weights, the support and the data rows.
- **FR-003** (story 1): The instructions MUST agree with Python, except for the
  differences listed in this requirement. A difference MUST be accepted by the
  maintainer and added to this list. Today the list is empty.
- **FR-004** (story 1): Folded foliations MUST support the discrete fold method
  and the quadratic fold method with both sample rules. A method that the engine
  cannot build MUST give an error that names the feature and the method.
- **FR-005** (story 2): The engine MUST compute the limb and axis rotation
  angles of a folded feature as Python does.
- **FR-006** (story 2): The engine MUST fit the built-in profiles (Fourier series
  and trigonometric), with the S-variogram wavelength guess, a given wavelength
  and the switches of the recipe. The Rust path MUST NOT need Python for the
  fit. This changes spec 011 C-004 and FR-006.
- **FR-007** (story 2): The engine MUST accept a supplied profile for the limb
  and the axis, and MUST then not fit it. The recipe gives it with optional
  limb and axis profile keys in the settings of a folded feature, each with the
  profile type and its parameters. A recipe without these keys loads as before.
- **FR-008** (story 2): A fitted profile MUST agree with Python within the
  tolerance of SC-003. The wavelength guess MUST be within
  1e-9 relative, and the fitted angle within 0.1 degree at each data point. The
  fitted parameters themselves are not compared.
- **FR-009** (story 2): After a build, the engine MUST give the rotation angles,
  the fitted profiles and the S-variogram of each folded feature.
- **FR-010** (story 3): An update MUST solve only the features that the pending
  edits affect with a new solve (spec 016). An edit of the fold settings or of a
  supplied profile MUST NOT solve the fold frame again. A fitted profile MUST be fitted again
  when the data of the feature, its fold frame, its faults or its fit settings
  change. The fitted parameters MUST NOT be written to the recipe.
- **FR-011** (story 3): The engine MUST accept edits of the fold settings, the
  fold weights, the profile types, the wavelengths and the supplied profiles.
- **FR-012** (story 4): The engine MUST build folded fold frames, and chains of
  folds in the order of the fold relations.
- **FR-013** (story 4): The engine MUST accept `solver: lu` and solve with its
  own solver and a ridge term (spec 011 C-005), for fold frames and folded
  features. This changes spec 017, which rejects it.
- **FR-014** (story 5): Fold frames MUST support the methods PLI and P2 with the
  frame instructions on a mesh of spec 021.
- **FR-015** (story 6): The engine MUST restore the data rows of the solve of a
  faulted fold frame and of a faulted folded feature, with the fault rules of
  spec 019. The rotation angles and the fit use the data rows as given, not
  restored, as in Python.
- **FR-016** (story 7): The engine MUST save and read the solved fields and the
  profiles of a model with folds.
- **FR-017** (story 1): A fold that the engine can build MUST NOT be blocked or
  an unsupported event of spec 017. Thus unit ids work, a folded foliation can
  be the function of a group, and it can be a base and be cut (spec 018).
- **FR-018** (story 1): A feature MUST get its fold frame from its `fold_frame`
  key, or from a history fold event. A history fold event names its fold
  frame and carries default fold settings. It MUST fold the foliation of each
  group that is older than the event, by position, as a fault does in spec 020.
  It MUST NOT fold faults or fold frames by position. The `fold_frame` key and
  the fold settings of a feature MUST override the defaults of the event. This
  is new behaviour: Python has no history fold event.
  [Amended by spec 026 (cascade), 2026-12-17: a history fold event in one list of a domain
  fault event folds only the groups of that list. Each history fold event that
  is younger than a domain fault event is a load error that names the fold
  event and the domain fault, until a later spec adds the fold of a fault
  frame. A `fold_frame` key on a feature stays allowed. Spec 026 FR-021 has
  the task.]
- **FR-019** (story 1): A foliation with a `fold` block MUST be
  built as a folded foliation. A foliation with a `frame` block stays blocked
  (out of scope).
- **FR-020**: The Rust path MUST NOT need Python.
- **FR-021** (stories 1, 4 and 5): On a tetrahedral mesh, the fold
  orientation, fold axis, fold normalisation and fold regularisation rows, and
  the orthogonal rows of a fold frame, MUST use the measure weight of spec 029
  (w × element measure / reference measure), in the engine and in Python. Today
  the Python discrete fold rows (orientation, axis, normalisation) multiply by
  the raw element volume. The fold regularisation rows and the fold frame
  orthogonal rows already have the factor since spec 029. FR-021 replaces the
  raw volume. The fold golden references
  change; each regenerated reference records the reason.
- **FR-022**: The keys of FR-007 and the defaults of a history fold event
  (FR-018) MUST be optional. The recipe stays version 3, and a recipe without
  them MUST load and build as before. A history fold event can carry the fold
  settings of a folded foliation: the fold axis or its switch, the wavelengths
  and their switches, the S-variogram switch, the profile types, the fold
  weights and the fold-norm inversion.
- **FR-023**: The change of FR-021 MUST have a decision entry in `ROADMAP.md`
  and a release note, as a minor change (as spec 029).

## Success criteria

- **SC-001**: For `an_fold`, `ex_fold_1_folded_foliation`,
  `ex_fold_2_refolded_folds` and `ex_fold_3_p2_fold`, with the profiles that
  Python fitted supplied, the instructions of each folded feature are equal to
  those of Python ("equal" as in SC-001 of spec 017). For a folded feature,
  "equal" also includes the fold axis, the fold constraints and their weights,
  the fold-norm sign and the order of the solves. The comparison uses fold
  frames that Python solved.
- **SC-002**: For the 4 cases of SC-001, the rotation angles at the data points
  differ from Python by at most 1e-8 degrees.
- **SC-003**: For the 4 cases of SC-001, each fitted profile agrees with Python
  within the tolerance of FR-008.
- **SC-004**: The 4 cases of SC-001, with the profiles fitted in the engine, pass
  the re-solve tier of spec 008, and `an_fold` passes its analytic measure.
- **SC-005**: For `an_fold` and `ex_fold_2_refolded_folds`, at least 99.5 % of
  the unit ids agree with the stored reference ids, for the reference points
  that are farther than 1e-3 times the largest box side from a unit boundary.
- **SC-006**: In a model with 1 fold frame, 1 folded foliation and 1 unfolded
  foliation, an edit of the fold frame data gives 2 solved features, an edit of
  a fold weight gives 1, and an edit of the unfolded foliation gives 1.
- **SC-007**: Each edit of FR-011 has 1 test of the features that are solved and
  fitted.
- **SC-008**: A supplied profile has at least 1 test that shows 0 fits.
- **SC-009**: A faulted fold frame and a faulted folded foliation have at least 1
  test each with a stated expected result.
- **SC-010**: For 1 folded model, save and load give 0 solves, 0 fits,
  identical unit ids, and each value within 1e-8 times the largest box side.
- **SC-011**: `an_fold` builds from the recipe to values with 0 Python calls.
- **SC-012**: `an_fold` written with a history fold event and default fold
  settings, in place of `fold_frame` on the feature, gives the same instructions
  as the explicit `an_fold` ("equal" as in SC-001), and each value within 1e-8
  times the largest box side.
- **SC-013**: For each fold row kind of FR-021 on a split grid, the engine row
  weights equal the Python row weights within 1e-12 relative.

## Risks

- A different nonlinear solver can find a different local fit for data with
  more than one fold wavelength. SC-003 can fail on such a case. Such a failure
  needs a decision of the maintainer.
- The S-variogram guess has thresholds that can pick a different peak if one
  number differs a little. A port must keep the order of the operations.
- The gradient of a fold frame coordinate 2 on a mesh failed the same-field
  gate of spec 011. The rule of spec 019 (a zero field) can change the folded
  feature if it uses that gradient.
- The change of FR-021 moves the result of every Python fold on a mesh: the raw
  element volume goes. All fold golden references move.
- `ex_fold_3_p2_fold` uses P2. P2 mesh fault solves are slow and parked (spec
  030). A P2 fold solve can be slow too.
- No golden case has a faulted fold. The test of story 6 needs a new case.

## Out of scope

- Profiles given as Python functions (spec 009 C-002).
- The constant-norm methods and the plain P2 fold frame of spec 011 C-001.
- Faulted faults, abutting faults, splays and domain faults (steps 5 to 7).
- A change of the Python fold and fit modules, or of the Python
  `GeologicalModel`, except the fold row measure weight (FR-021).
- Folding of faults or fold frames by a history fold event, and refolding by
  position.
- A Python object over the engine, a command line, surfaces, block model export
  and intrusions.

## Dependencies

- Spec 017 (foliation build): instructions, update and solved fields.
- Spec 019 (fault): structural frames and faulted data.
- Spec 020 (geological history): recipe version 3 and the fold placeholder.
- Spec 021 (PLI and P2 fault frames): only for user story 5.
- Spec 029 (PLI and P2 measure weight): FR-021 uses its measure weight. Spec 025
  builds on the branch of spec 029, beside spec 024.
- Not specs 022 to 024.

## Clarifications

Session 2026-12-17 (maintainer, gap mode):

- C-1: Q: How does the recipe give a supplied profile? A: Optional limb and
  axis profile keys in the settings of a folded feature (FR-007).
- C-2: Q: The fit gate? A: The wavelength guess within 1e-9 relative, the
  fitted angle within 0.1 degree at each data point (FR-008).
- C-3: Q: When is a profile fitted again? A: When its inputs change. The fitted
  parameters stay out of the recipe (FR-010).
- C-4: Q: Does a history fold event fold the older groups by position? A: Yes,
  with default fold settings on the event. The keys of a feature override them.
  It folds older group foliations only, not faults or fold frames (FR-018).
  Investigation: Python has no positional fold, the 4 golden fold recipes name
  `fold_frame` on each feature, and spec 020 holds a fold only as a placeholder.
  The test is `an_fold` written with a history fold event (SC-012).
- C-5: Q: The `fold` and `frame` blocks? A: The `fold` block yes, the `frame`
  block no (FR-019).
- C-6: Q: The faulted fold case? A: A version 3 recipe of `faulted_fold` with a
  Python reference (story 6).
- Q: Do fold rows get the spec 029 measure weight? A: Yes, all element fold rows
  (orientation, axis, normalisation, regularisation), in both engines (FR-021).
- Q: Build order? A: On the branch of spec 029, beside spec 024.
- Managing session, 2026-12-17: a group older than two history fold events
  gives a load error that asks for an explicit `fold_frame` key. Refolding by
  position is out of scope.
- Review, 2026-12-17: FR-021 corrected. The Python discrete fold rows use the
  raw element volume today, not "no factor". FR-022 (optional keys, recipe
  version 3) and FR-023 (ROADMAP entry) added.

### Cascade from spec 032 (2026-12-21)

- Spec 032 makes separate direction and distance fields the default model of
  frame coordinates 1 and 2 in the engine. Since then, the Python agreement
  of the fold frames, the fold axis, the rotation angles and the profile fit
  (FR-003, FR-008, and SC-001 to SC-003) applies with the old-model setting
  of spec 032 (its FR-015 and FR-017). With the default, frame coordinates 1 and 2
  differ from Python by design. This spec is built. It gets no new task.
  Spec 032 has the tasks.
