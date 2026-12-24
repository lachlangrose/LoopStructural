# Feature spec: Separate direction and distance fields for structural frames

**Feature**: `035-native-frame-direction-distance` | **Created**: 2026-12-21 | **Status**: Draft

**Input**: Implement in `loop_model_core` the separate direction and
distance model for frame coordinates that the investigation "Separate
direction and distance fields for structural frames" tested. Each frame
coordinate gets a unit direction `t` and a distance `T` with `t·∇T = λ` and
`T = 0` on a start surface `Σ`.

<!--
A spec says WHAT the user needs and WHY. It does not say HOW.
Write in ASD-STE100 Simplified Technical English.
-->

## Context

These facts are from the investigation report
(`docs/investigations/frame-direction-distance/REPORT.md`, LoopStructural
branch `investigate/frame-direction-distance`, commit `3a555ee9`, base
`e6e9825a`). The tests used Python prototypes only. No native code was built
or run.

- Today, coordinate 1 of a frame is one scalar field `f1`. Its gradient gives
  the direction and its value gives the distance. One scalar field cannot do
  both on a fold or on a curved fault: if `∇f1` stays in the layers, then
  `|∇f1|` must change along the layers.
- The new model has two parts for each coordinate: a unit direction `t`, and
  a distance `T` with `t·∇T = λ` and `T = 0` on a start surface `Σ`.
- With 12 points with 5° of heading noise, the variation of `dT/ds` along the
  layers decreases from 0.65 to 0.027 (concentric fold), 0.40 to 0.037
  (similar fold) and 0.17 to 0.007 (curved fault).
- On the curved fault, the displacement error decreases from 0.72 to 0.31
  (true movement 1.5 or less). The remaining error comes from the shape of
  `f0` away from the fault. This spec does not repair it.
- `∇T` is not the direction. The angle between `∇T1` and `∇f0` is
  approximately 60° (median) on the similar fold. No code may use `∇T` as
  the direction.
- If streamlines of `t` are closed loops, least-squares rows without a cut
  give `T ≈ 0` at 83 % of the points.

- On a fold, `Σ` must be a surface on which the fold-axis rotation is
  constant. A constant shift of `T1` only changes the phase of the rotation
  profile. A shift that changes between layers is an error. A plane at a limb
  gave an offset rms of 1.0 to 1.9; a plane at a hinge gave 0.33 to 0.38
  (similar fold, range of `T` 13.6).
- The native users of the frame that must change (report section 4, read on
  `feat/020-geological-history`): the slip path of a fault, the fold-axis
  orientation of a folded feature, the fold-axis rotation fit, and the frame
  constraint rows. The fault tip gradient needs the true `∇T`.
- When the native model is on, `GeologicalModel` builds and evaluates with
  this engine. A change of the engine default thus changes the results of
  `GeologicalModel`. The constitution makes `GeologicalModel` a hard
  compatibility boundary.

## User scenarios and tests

### User story 1: A curved fault moves points along its slip (priority: P1)

A modeller builds a curved fault with an oblique slip. The engine moves the
points along a slip direction that stays in the fault surface and keeps the
pitch of the data. Today the slip direction is the gradient of `f1`, which
turns away from the pitch on a curved fault.

**Why this priority**: faults are the main user of frame coordinate 1, and
the displacement error is the largest visible defect.

**Independent test**: the analytic curved fault of the report (cylinder of
radius 15, pitch 35°, displacement 3, 20 steps), built with the default
settings from surface points, a centre, a normal and a slip vector.

**Acceptance scenarios**:

1. **Given** the analytic curved fault, **when** the model is built with the
   default settings, **then** the rms displacement error against the exact
   frame is 0.4 or less (today 0.72).
2. **Given** the same fault with the true `f0`, **when** the frame is built,
   **then** the rms displacement error is 0.01 or less.
3. **Given** a planar fault, **when** the model is built, **then** the
   displacement error is not more than 1e-6 larger than with the old model.
4. **Given** any fault, **when** the slip direction is evaluated at a point,
   **then** its angle to the level set of `f0` at that point is less than
   1e-6°.

### User story 2: A fold axis follows the data along the fold (priority: P1)

A modeller builds a fold frame. The fold axis direction comes from a
reference axis and a pitch, projected into the axial foliation. The distance
along the fold axis grows at a constant rate along the layers.

**Why this priority**: the fold-axis rotation profile is fitted against
`T1`. A bad rate gives a bad profile.

**Independent test**: the analytic similar and concentric folds of the
report, 12 value points with 5° of heading noise, 3 seeds.

**Acceptance scenarios**:

1. **Given** the similar fold with 12 points, **when** the frame is built,
   **then** the coefficient of variation of `dT1/ds` along the streamlines is
   0.07 or less, and 0.055 or less with the true `f0` (today 0.40).
2. **Given** the concentric fold with 12 points, **when** the frame is
   built, **then** the coefficient of variation of `dT1/ds` is 0.07 or less,
   and 0.055 or less with the true `f0`
   outside a core of 2 cells (today 0.65).
3. **Given** a folded foliation, **when** the fold-axis orientation is
   evaluated, **then** it uses `t1` and not the gradient of the distance.
4. **Given** a fold frame with a constant fold axis `a`, **when** `t1` is
   evaluated, **then** `t1` is parallel to `a` projected into the level set
   of `f0`, within 1e-6°.
5. **Given** any frame, **when** `t2` is evaluated, **then** it is a unit
   vector normal to `n0` and to `t1`, within 1e-6°.
6. **Given** a frame with no value data for coordinate 2, **when** the frame
   is built, **then** `T2` has a finite value at all nodes where `t2` is
   defined, and `t2·∇T2 = 1` with a rate CV of 0.05 or less.

### User story 3: The frame queries give the correct quantity (priority: P1)

A caller asks the model for the direction and for the gradient of a frame
coordinate, and gets two different quantities.

**Why this priority**: the fault tip gradient and the public gradient output
need the true gradient. The slip path and the fold axis need the direction.
One query for both gives a wrong result in one of them.

**Independent test**: the analytic similar fold with the exact `t`.

**Acceptance scenarios**:

1. **Given** a built fold frame, **when** the direction query and the
   gradient query of coordinate 1 are evaluated at the same points, **then**
   the direction query gives `t1` within 1e-6° and the gradient query gives
   the gradient of `T1` within 1e-6 (relative).
2. **Given** the similar fold, **when** the two queries are compared,
   **then** the median angle between them is more than 30° (the report gives
   approximately 60°).
3. **Given** a fault, **when** the tip gradient is evaluated, **then** it
   uses the gradient query, and the result agrees with a finite-difference
   check of the displacement within 1e-4 (relative).
4. **Given** a frame with value data on a constant `t`, **when** the frame
   is built, **then** the rate `dT/ds` is 1 model unit within 1e-3.

### User story 4: The start surface of a fault (priority: P1)

A modeller builds a fault with a centre and a slip vector. The distance along
the slip is 0 on the plane normal to the slip through the centre. No new data
are necessary.

**Why this priority**: an offset of `T1` that changes along the fault moves
the displacement profile.

**Independent test**: the analytic curved fault.

**Acceptance scenarios**:

1. **Given** a fault with a centre and a slip vector, **when** the frame is
   built, **then** `T1` at the centre is 0 within 1e-6 (relative to the range
   of `T1`), and the rms of `T1` on the plane normal to the slip through the
   centre is 1 % of the range of `T1` or less.
2. **Given** any frame, **when** it is built, **then** `T0` is equal to `f0`
   at all nodes.

### User story 5: The modeller sees where the frame is not reliable (priority: P2)

The build report tells the modeller which data disagree with the frame, and
which part of the model has no connection to the start surface.

**Why this priority**: the least-squares solve does not stop on a conflict.
It spreads the error. Without a report, the modeller cannot find the bad
datum.

**Independent test**: the similar fold with 12 values, one wrong by 0.5 to
2, 20 seeds; the full ring fold.

**Acceptance scenarios**:

1. **Given** one wrong value, **when** the frame is built, **then** the
   build report lists that datum first, with its value, the value from the
   path, the difference and its streamline partner, in 20 of 20 seeds.
2. **Given** points that do not connect to `Σ`, **when** the frame is built,
   **then** they get an extrapolated `T` and a flag, not NaN, and the report
   gives their count.
3. **Given** the full ring fold (closed streamlines), **when** the frame is
   built, **then** the build report gives a warning that names the frame and
   the part of the nodes on closed loops.

### User story 6: Old recipes and the old model (priority: P2)

A modeller loads a recipe that was saved before this spec. It loads with no
change and builds with the new model, with heading and `Σ` derived from the
data that the recipe has today. A setting selects the old model.

**Why this priority**: saved models must keep working, and the golden suite
needs the old model.

**Independent test**: load each recipe of the golden suite; build it with
the old-model setting and compare with the stored golden results.

**Acceptance scenarios**:

1. **Given** a recipe from before this spec, **when** it is loaded, **then**
   no error occurs and the frame uses the new model.
2. **Given** the golden suite run with the old-model setting, **when** it is
   compared with the stored results, **then** all cases that pass today
   pass.
3. **Given** a recipe saved with the new keys, **when** it is loaded and
   saved again, **then** the keys are the same.
4. **Given** a fold frame with a `Σ` normal of length 0, **when** the recipe
   is loaded, **then** the load fails with an error that names the frame.
5. **Given** a fold frame with an axis parallel to `n0` at more than 50 % of
   the nodes, **when** the frame is built, **then** the build report gives a
   warning that names the frame.
6. **Given** a `GeologicalModel` with the native model on, **when** it builds
   a fault and a fold, **then** the results are the same as before this spec
   within 1e-10.
7. **Given** a fold frame with no `Σ` in the recipe, **when** the frame is
   built, **then** `T1` is 0 within 1e-6 (relative to its range) on the plane
   normal to the fold axis through the box centre; with a `Σ` in the recipe,
   on that `Σ`.

### Edge cases

- `|∇f0| ≈ 0`, or the reference axis is almost parallel to `∇f0`: `t` is
  NaN there and the distance rows get no row there. The regularisation fills
  the gap. The gate on `|∇f0|` is relative to its median.
- Closed streamlines: detected and reported (US5). The engine does not cut
  the loops (out of scope).
- A fault frame that younger faults cut: the direction uses the same cut
  handling as the gradient today (#425).
- Value data on one streamline that fix `T` two times: reported (US5).
- One `Σ` point without a direction: not permitted as the only `Σ` input,
  because the solve then selects a linear field (report 2.3).
- PLI and P2 supports: P2 uses `gauss4` sample points for the distance rows.
- A very small model or a model in units of 1000: results do not change
  with the length unit (`λ` is in model units).
- Invalid heading input: a vector of length 0 or a value that is not
  finite fails at load (FR-018). A fault always has a slip vector (from the
  pitch, the slip vector, the slip rows or the default). An axis that is
  parallel to `n0` at most nodes gives a warning (FR-019).

## Requirements

### Functional requirements

- **FR-001**: Each fault frame and fold frame has, for coordinates 1 and 2,
  a unit direction `t` and a distance `T`. This is the default model.
- **FR-002**: `t1` is calculated on demand from `∇f0` and a heading made
  from a reference axis and one constant pitch:
  `cos(p)·(s × n0) + sin(p)·s`, where `s` is the axis projected into the
  level set of `f0`. In this formula, `p = 0` gives the direction normal to
  `s` in the level set, and `p = 90°` gives `s`. For a fold, the axis is the
  fold axis and `p = 90°`, so `t1` is the projected fold axis. For a fault,
  the axis is the fault strike, and the heading keeps the angle from the
  strike to the slip vector of the fault instructions. The slip vector comes
  from the sources of today (`fault_pitch`, the slip vector, the slip rows or
  the default), so a fault needs no new key. At the fault centre, `t1` is
  thus the slip vector of the instructions.
- **FR-003**: `t2` is the normalised cross product of `n0` and `t1`.
- **FR-004**: `T` is solved with least-squares rows `t·∇T = λ`, row weight
  1, on the support of the frame (FDI, PLI or P2 with `gauss4`). The
  orthogonality rows of the old model are not used for `T1` and `T2`. `T2`
  is solved also when it has no data.
- **FR-005**: `λ` is 1 model unit. It is not estimated.
- **FR-006**: `T = 0` on the start surface `Σ`. For a fault, `Σ` is the plane
  normal to the slip through the fault centre.
- **FR-007**: For a fold, `Σ` is by default the plane normal to the fold
  axis through the centre of the model box. The recipe can give `Σ` as a
  point and a normal. The modeller puts it at a hinge of the fold-axis
  rotation for the best result. The engine does not find a hinge.
- **FR-008**: Coordinate 0 keeps `T0 = f0`.
- **FR-009**: The model has a direction query for each frame coordinate that
  returns `t`. The gradient query returns the true gradient of `T`.
- **FR-010**: All users that need a direction use `t`: the slip path of a
  fault, the fold-axis orientation of a
  folded feature, and the fold-axis rotation fit. The fault tip gradient uses
  the true gradient of `T`.
- **FR-011**: After the solve, one upwind pass checks `T`. It finds the
  points that do not connect to `Σ` and the closed streamlines.
- **FR-012**: Points that do not connect to `Σ` keep the extrapolated `T`
  from the solve and get a flag. They are not NaN.
- **FR-013**: For each value datum of `T`, the build report gives the value,
  the value from the path length to `Σ`, the difference and the streamline
  partner, in the order of the difference. A difference of more than 0.1 %
  of the range of `T` gives a warning, not an error. (The report gives 0.0004
  or less for good data on a range of 13.6, that is 0.003 %.)
- **FR-014**: The recipe gets two optional keys: the old-model setting
  (FR-015) and the `Σ` of a fold frame (FR-007). Old recipes load with no
  error and get derived values (FR-002, FR-006, FR-007). The recipe version
  does not change. There is no forward compatibility: a recipe with a new key
  fails in an older engine with the unknown-key error of specs 012 and 016.
- **FR-015**: A setting selects the old model (one scalar field for each
  coordinate, with orthogonality rows). With this setting, the results are
  the same as before this spec. The setting is one key in the model
  settings of the recipe, and it applies to all frames of the model.
- **FR-016**: When `GeologicalModel` uses the native model, its adapter
  sets the old-model setting. The results of `GeologicalModel` do not
  change. The later Python spec changes this.
- **FR-017**: The Python parity rules of specs 019, 021 and 025 apply with
  the old-model setting.
- **FR-018**: A heading or `Σ` with invalid numbers (a vector of length 0, a
  value that is not finite) fails at load, with an error that names the
  frame. The current fault load errors stay (for example a pitch on a
  horizontal fault plane).
- **FR-019**: Where `t` is not defined (where `|∇f0| ≈ 0`, or where the
  axis is parallel to `n0`), the distance rows get no row. When this is more
  than 50 % of the nodes of a frame, the build report gives a warning that
  names the frame. The engine does not change to the old model.

### Key entities

- **Frame direction**: the unit vector `t` of a coordinate at a point. It is
  calculated, not stored.
- **Frame distance**: the solved scalar field `T` of a coordinate.
- **Heading**: a reference axis and a pitch for a frame. For a fault, it
  comes from the strike and the slip vector of the fault instructions. For a
  fold, it is the fold axis.
- **Start surface `Σ`**: the surface where `T = 0`.
- **Frame check**: the result of the upwind pass and the data comparison,
  in the build report.

## Success criteria

- **SC-001**: Curved fault (US1): rms displacement error 0.4 or less with
  the fitted `f0`, 0.01 or less with the true `f0`.
- **SC-002**: Similar and concentric folds with 12 points (US2): rate CV of
  `dT1/ds` 0.07 or less with the default settings (fitted `f0`), and 0.055 or
  less with the true `f0` (outside 2 cells of the concentric core).
- **SC-003**: The angle of `t` to the level set of `f0` is less than 1e-6° at
  all points where `t` is defined.
- **SC-004**: Planar fault: the displacement error is not more than 1e-6
  larger than the error of the old model.
- **SC-005**: The conflict report puts the wrong value first in 20 of 20
  seeds (US5).
- **SC-006**: Golden suite with the old-model setting: 0 new failures.
- **SC-007**: The frame check (FR-011) adds 10 % or less to the build time
  of the analytic curved fault frame on an FDI grid with 185 000 nodes, on
  the same computer.
- **SC-008**: The build time of the analytic curved fault frame (FDI, 185 000
  nodes) with the new model is 1.5 times the old model or less, on the same
  computer.
- **SC-009**: With the old-model setting, the Python parity tests of specs
  019, 021 and 025 that pass today pass: 0 new failures.

## Out of scope

- The Python library (`LoopStructural`). A later spec makes the same change
  there. No Python parity test for the new model. Exception: the native
  adapter of `GeologicalModel` sets the old-model setting (FR-016).
- A fitted vector field for `t` (a pitch that changes on the fault or along
  the fold).
- An estimate of `λ`.
- A separate `T0` for coordinate 0.
- An automatic cut of closed streamlines.
- Automatic selection of the fold `Σ` at a hinge.
- Keys for the heading in the recipe.
- The shape of `f0` for curved faults (the largest remaining error).
- New golden results for the new model. The golden suite runs with the
  old-model setting.

## Dependencies

- Spec 036 (gradient rate rows for the FDI method). Build it first. In Rust,
  PLI and P2 already have the rate row ("gradient norm": `∇f·t/|t| = |t|`),
  and FDI refuses it. FR-004 uses this constraint with the vector `λ·t`.
- Spec 019 (native fault), 021 (mesh fault frames), 025 (native fold), 029
  (PLI orthogonal weight).
- The current work on cell stepping of the fault slip (uncommitted on
  `loopstructural2`): `t` from an FDI `f0` jumps at cell faces, so steps that
  stop at cell faces are also correct for `t`.
- Changes: spec 019 and 021 (fault frame build and slip path), spec 025 (fold
  frame and fold-axis orientation), the recipe of spec 020 (new optional
  keys), spec 028 (direction query in the engine API). Specs 019, 021 and 025
  need a cascade: their Python parity rules apply with the old-model setting
  (FR-017).
- The plan adds the decision "separate direction and distance for frames,
  default in the engine" to `ROADMAP.md`.

## Risks

- The new model is the default, but the golden suite runs on the old model.
  The default path then has only the analytic tests. Way back: the old-model
  setting.
- No real data set was tested. The analytic cases have a constant axis and
  pitch. Way back: the old-model setting.
- The fold `Σ` rule (FR-007) is not tested by the investigation.

## Clarifications

### Session 2026-12-21 (interview)

- Q: Which frames? A: Fault frames and fold frames.
- Q: Does the old frame stay? A: The new model is the default. A setting
  selects the old model.
- Q: How is `t` given? A: A reference axis and one constant pitch, projected
  into the level set of `f0`.
- Q: Python? A: Rust only. Python is a later spec.
- Q: What does the gradient query return? A: The true gradient of `T`. A
  new direction query returns `t`.
- Q: Who selects the fold `Σ`? A: Take the hinge from the fold profile when
  one is used; the user can override it. The user asked if a seed at any
  position is sufficient, because only relative values matter. Note from the
  report: only if the rotation is constant on `Σ`; a plane at a limb gave 3
  to 5 times the error of a plane at a hinge. See FR-007.
- Q: Conflicts and points with no connection to `Σ`? A: A warning with a
  table, and an extrapolated `T` with a flag.
- Q: Loops and coordinate 0? A: Loop detection only. No automatic cut, no
  separate `T0`, no estimate of `λ`.
- Q: Golden results? A: The golden suite runs with the old-model setting.
- Q: Recipe? A: Optional keys with derived defaults. No version change.
- Q: Library defects? A: A separate prerequisite spec corrects them first
  (spec 036, 2026-12-21).

### Review 2026-12-21

- Review findings applied: new user stories 3 (direction and gradient
  queries) and 4 (start surface of a fault); scenarios for `t1`, `t2` and
  `T2` with no data; FR-002 pitch rule for folds; FR-013 tolerance; FR-016
  and FR-017 (Python boundary and parity); SC-007 to SC-009 with a named
  case; invalid heading input in the edge cases; ROADMAP note.
- Open after the review: FR-002 (fault pitch convention), FR-007 (fold
  start surface), FR-014 (unknown recipe keys), FR-015 (place of the
  old-model setting), FR-016 (Python native path), invalid heading input.
  All are answered in the gap session below.

### Gap session 2026-12-21

- Q: Which heading does a fault use? A: The strike and the slip vector of
  the fault instructions. The slip vector comes from `fault_pitch` (measured
  from the strike in the fault plane), the slip vector, the slip rows or the
  default. No new key for faults (FR-002).
- Q: Which `Σ` does a fold use? A: The plane normal to the fold axis
  through the box centre, and a recipe override (point and normal). No
  automatic hinge; a later spec can add it (FR-007).
- Q: Where is the old-model setting? A: One key in the model settings, for
  all frames (FR-015).
- Q: Which model does `GeologicalModel` use with the native model? A: The
  old model; its adapter sets the setting (FR-016).
- Q: Forward compatibility of the recipe? A: Not necessary. No version
  change (FR-014).
- Q: Invalid heading? A: Invalid numbers fail at load. An undefined `t` at
  more than 50 % of the nodes gives a warning. No fallback to the old model
  (FR-018, FR-019).
- Correction: in the interview, the derived default for a fold was "fold
  axis, pitch 0". With the FR-002 formula, pitch 0 gives a direction normal
  to the fold axis. The correct value is 90°.
