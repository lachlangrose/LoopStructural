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

These facts are from the branch of spec 019 (`feat/019-native-fault`).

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
  of structural frame. Only user story 5 waits for spec 021.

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

**Independent test**: build a faulted fold case (C-6).

**Acceptance scenarios**:

1. **Given** a fault that acts on a fold frame, **when** the model is updated,
   **then** the fault is built first and the frame uses the restored data.
2. **Given** a fault that acts on a folded foliation, **when** the rotation
   angles are computed, **then** they use the restored data and the fold frame
   at the restored positions, as in Python.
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
  and the axis, and MUST then not fit it. [NEEDS CLARIFICATION: How does the
  recipe give a supplied profile? Recommended: optional limb and axis profile
  keys in the settings of a folded feature, each with the profile type and its
  parameters, because the recipe has no such key today and a recipe written from
  a fitted Python model must give the same fold.]
- **FR-008** (story 2): A fitted profile MUST agree with Python within the
  tolerance of SC-003. [NEEDS CLARIFICATION: Which agreement is the gate for a
  fit? Recommended: the wavelength guess within 1e-9 relative, and the fitted
  angle within 0.1 degree at each data point, because the S-variogram can be
  ported exactly, but `curve_fit` is a different nonlinear solver and its
  parameters can differ a little for the same fold.]
- **FR-009** (story 2): After a build, the engine MUST give the rotation angles,
  the fitted profiles and the S-variogram of each folded feature.
- **FR-010** (story 3): An update MUST solve only the features that the pending
  edits affect with a new solve (spec 016). An edit of the fold settings or of a
  supplied profile MUST NOT solve the fold frame again. [NEEDS CLARIFICATION: Is
  a fitted profile fitted again at each update that changes its inputs, or kept
  until the user asks for a new fit? Recommended: fit again when the data of
  the feature, its fold frame, its faults or its fit settings change, and keep
  the fitted parameters out of the recipe, because Python fits at each build and
  the recipe is the input of the user.]
- **FR-011** (story 3): The engine MUST accept edits of the fold settings, the
  fold weights, the profile types, the wavelengths and the supplied profiles.
- **FR-012** (story 4): The engine MUST build folded fold frames, and chains of
  folds in the order of the fold relations.
- **FR-013** (story 4): The engine MUST accept `solver: lu` and solve with its
  own solver and a ridge term (spec 011 C-005), for fold frames and folded
  features. This changes spec 017, which rejects it.
- **FR-014** (story 5): Fold frames MUST support the methods PLI and P2 with the
  frame instructions on a mesh of spec 021.
- **FR-015** (story 6): The engine MUST restore the data of a faulted fold frame
  and of a faulted folded feature before the rotation angles and the fit, with
  the fault rules of spec 019.
- **FR-016** (story 7): The engine MUST save and read the solved fields and the
  profiles of a model with folds.
- **FR-017** (story 1): A fold that the engine can build MUST NOT be blocked or
  an unsupported event of spec 017. Thus unit ids work, a folded foliation can
  be the function of a group, and it can be a base and be cut (spec 018).
- **FR-018** (story 1): A feature MUST get its fold frame from its `fold_frame`
  key. [NEEDS CLARIFICATION: Does a fold event in the history also fold the
  older groups by position, as a fault does in spec 020? Recommended: no, the
  fold relation comes only from the `fold_frame` key, and a history fold event
  that names a frame must name the same frame as the features it folds, because
  each folded feature has its own fit and the golden recipes state the frame on
  each feature.]
- **FR-019** (story 1): [NEEDS CLARIFICATION: Are a `fold` block and a `frame`
  block on a foliation in scope? Recommended: the `fold` block yes, as a folded
  foliation; the `frame` block no, because no golden case uses it and a frame
  made from a built foliation needs its own rules.]
- **FR-020**: The Rust path MUST NOT need Python.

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
- **SC-011**: `an_fold` builds from the recipe to values with no Python.

## Risks

- A different nonlinear solver can find a different local fit for data with
  more than one fold wavelength. SC-003 can fail on such a case. Such a failure
  needs a decision of the maintainer.
- The S-variogram guess has thresholds that can pick a different peak if one
  number differs a little. A port must keep the order of the operations.
- The gradient of a fold frame coordinate 2 on a mesh failed the same-field
  gate of spec 011. The rule of spec 019 (a zero field) can change the folded
  feature if it uses that gradient.
- User story 5 waits for spec 021. If spec 021 is late, `ex_fold_1_folded_foliation`
  is not proved.
- No golden case has a faulted fold. The test of story 6 needs a new case.

## Out of scope

- Profiles given as Python functions (spec 009 C-002).
- The constant-norm methods and the plain P2 fold frame of spec 011 C-001.
- Faulted faults, abutting faults, splays and domain faults (steps 5 to 7).
- A change of the Python fold and fit modules, or of the Python
  `GeologicalModel`.
- A Python object over the engine, a command line, surfaces, block model export
  and intrusions.

## Dependencies

- Spec 017 (foliation build): instructions, update and solved fields.
- Spec 019 (fault): structural frames and faulted data.
- Spec 020 (geological history): recipe version 3 and the fold placeholder.
- Spec 021 (PLI and P2 fault frames): only for user story 5.
- Not specs 022 to 024.

## Clarifications

Open items, for the maintainer:

- **C-1** The recipe keys of a supplied profile (FR-007).
- **C-2** The agreement of a fit with Python (FR-008).
- **C-3** When a profile is fitted again (FR-010).
- **C-4** The fold relation and the history fold event (FR-018).
- **C-5** The `fold` block and the `frame` block (FR-019).
- **C-6** The faulted fold case: [NEEDS CLARIFICATION: Which case proves story
  6? Recommended: a version 3 recipe of the `faulted_fold` model of the fault
  evaluation set, with a Python reference, because it is the only faulted fold
  that Python builds today.]
