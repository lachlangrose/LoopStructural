# Feature spec: Correct the weight of the PLI orthogonal rows of a frame

**Feature**: `029-pli-orthogonal-weight` | **Created**: 2026-12-15 | **Status**: Draft

**Input**: A PLI fault frame does not move points, because the orthogonal
rows of its coordinates 1 and 2 have the weight `w * element size`. Correct
this weight in Python and in the Rust engine, so a PLI fault frame converges
and displaces points as an FDI fault frame does.

<!--
A spec says WHAT the user needs and WHY. It does not say HOW.
Write in ASD-STE100 Simplified Technical English.
-->

## Context

These facts are from the spec 021 T018 diagnosis of 2026-12-15 (commit
`e7315b29` plus the wave 9 patch, branch `feat/021-native-mesh-fault-frames`).

- The P1 (PLI) method gives each gradient orthogonal row the weight
  `w * element size` (Python P1 interpolator, gradient orthogonal
  constraints: the weight is `w` times the element size). The other rows of
  the same solve (edge jump, norm, value) have the weight 1. The Rust engine
  copies this rule (spec 021).
- The element size is a volume. On a model box with a side of 1000, the
  weight is about 4.8e5.
- This weight makes the scaled right-hand side of coordinates 1 and 2 very
  small (`||S b||` about 1e-7 to 1e-6). The solver stops on an absolute
  tolerance of 1e-7 (`1e-10 * box side`). Thus coordinate 1 stops after 0 to
  2 iterations and coordinate 2 stops at a relative residual of 0.045 to 0.15.
- Result: coordinate 1 is about 0 at all points, and the fault moves no
  point. On the spec 021 nine-pair test model, a fault with a throw of 100
  gives a jump of 2.4e-6 in Python and 9.6e-6 in Rust. The same fault with FDI
  gives 100.0000.
- The FDI method has no element size factor. Its coordinates converge in 322
  to 520 iterations.
- The Python references of spec 021 for PLI coordinates 1 and 2 are partial
  solves (`an_fault_throw` coordinate 1 has a range of 1.2e-12). The spec
  021 parity check (its SC-002) compares Rust with them (spec 021 decision "option B").
- A relative stop rule (no absolute tolerance) gives a working fault (jump
  99.9997 of 100), but coordinates 1 and 2 need 12 to 36 times the node count
  in iterations, and a build of `an_fault_throw` goes from 15 s to 737 s.
- With a relative stop rule, the tilted fault "b" of the spec 021 order test
  still has coordinate 1 at about 1.2e-10. A stop rule cannot correct this.
  The weight is the cause.
- Fold frames on a mesh use the same orthogonal rows (spec 021 FR-017, spec
  025).

## User scenarios and tests

### User story 1: A PLI fault moves points (priority: P1)

A modeller builds a fault with the method PLI. The fault moves points by its
throw, as the same fault does with FDI.

**Why this priority**: a PLI fault that moves no point is the defect that
this spec corrects.

**Independent test**: build the spec 021 nine-pair model with a PLI fault and
an FDI foliation, and measure the jump across the fault.

**Acceptance scenarios**:

1. **Given** the spec 021 nine-pair model with a PLI fault of throw 100,
   **when** the model is built with the default settings, **then** the jump
   across the fault at z = 300, 500 and 650 is 100 within 1 %.
2. **Given** a PLI fault, **when** its frame is solved with the default stop
   rule, **then** coordinates 0, 1 and 2 converge within 10 times the node
   count in iterations, with no special stop rule for faults.
3. **Given** the tilted fault "b" of the spec 021 order test, **when** it is
   built with PLI, **then** coordinate 1 is not about 0 and the two orders of
   the faults give different values.

### User story 2: One measure-weight rule for mesh terms (priority: P1)

A developer adds or changes a mesh term. Each term that is integrated over an
element or a face uses one weight rule, in PLI and P2, in Python and in Rust.

**Why this priority**: the PLI fault defect comes from a weight rule that
only one row kind has. One rule for all mesh terms stops this from coming
back.

**Independent test**: assemble a PLI and a P2 problem on a graded mesh in
Python and in Rust, and compare the weights of each row kind.

**Acceptance scenarios**:

1. **Given** a mesh, **when** a regularisation row or an orthogonal row is
   made, **then** its weight is `w * measure / reference measure`.
2. **Given** a point data row (value, normal, gradient, interface,
   inequality), **when** it is made, **then** its weight is `w`.
3. **Given** the same problem, **when** Python and Rust assemble it, **then**
   the row weights agree.

### User story 3: Python and Rust give the same mesh frames (priority: P1)

A modeller builds a PLI or P2 fault in Python and in the Rust engine and gets
the same frame.

**Why this priority**: the engine replaces Python only if both engines give
the same model.

**Independent test**: the spec 021 SC-002 check with new references.

**Acceptance scenarios**:

1. **Given** the spec 021 reference cases, **when** the references are made
   again with the new weight, **then** Rust agrees with them by the
   tolerance of the spec 021 parity check for all three coordinates of PLI and P2.

### Edge cases

- A mesh with elements of very different sizes (a graded mesh or a TetGen
  mesh): the weight follows the measure of each element.
- An element or a face with a measure of 0 (a degenerate element): the build
  stops with an error that names the element or the face (FR-009).
- A fold frame on a mesh uses the same orthogonal rows and the same rule.
- A user weight `w` of 0 removes the row, as today.
- A saved solved field from before this spec loads and evaluates with no new
  solve. A new build gives the new result.

## Requirements

### Functional requirements

- **FR-001**: A PLI or P2 term that is integrated over an element or a face
  (the regularisation rows and the gradient orthogonal rows) has the weight
  `w * measure / reference measure`. The measure is the volume of the element or
  the area of the face. An orthogonal row is at a point; its measure is the
  volume of the element that holds the point. The mean is over the same kind of item in the support.
  The reference measure is fixed by the mesh: the reference volume is the
  volume of the support box divided by the number of elements, and the
  reference area is the mean area of all faces of the mesh. On a mesh that
  fills the box, the mean volume factor is 1 (the factor of one element can
  differ from 1, for example on a split grid). The mean area factor is
  always 1.
  The factor multiplies the optional regularisation weight scale of PLI. The
  P2 weight function no longer multiplies by the element size, so the size
  counts one time.
- **FR-002**: A point data row has the weight `w`, with no measure factor.
- **FR-003**: Python and the Rust engine use the same rule and give the same
  row weights for the same problem.
- **FR-004**: The rule applies to fault frames, fold frames and foliations on
  a mesh.
- **FR-005**: A default weight changes only if SC-001 to SC-004 fail with
  the current defaults. Each changed default is listed with the reason.
- **FR-006**: The new weight is the only behaviour in Python. There is no
  setting that gives the old weight. The change is recorded in `ROADMAP.md`
  and in the release notes. It is a minor change: the API stays, only
  the PLI and P2 results change. There is no major-version note.
- **FR-007**: The PLI and P2 golden references that change are made again,
  listed and reviewed. This includes the spec 021 references of PLI
  coordinates 1 and 2. Each new Python reference solve must converge in
  at most 10 times the node count in iterations. A reference solve that does
  not converge is an error, not a reference.
- **FR-008**: PLI and P2 foliation results may change. Each changed golden
  result is listed with its old and new value.
- **FR-009**: An element or a face with a measure of 0 gives an error that
  names the element or the face. The build does not continue.
- **FR-010**: The opt-in stop setting of spec 021 for fault mesh jobs
  (`scaled_stop`) is removed when SC-002 passes with the default stop rule.

## Success criteria

- **SC-001**: On the spec 021 nine-pair model, the PLI fault jump at z = 300,
  500 and 650 is 100 within 1 % (that is, 99 to 101).
- **SC-002**: For the spec 021 reference cases with PLI and P2, the three
  frame coordinates converge with the default stop rule in at most 10 times
  the node count in iterations. "The default stop rule" is the own default rule
  of each engine: the Python rule in Python, the relative rule in Rust.
- **SC-003**: With the new references, the spec 021 SC-002 check passes for
  all three coordinates of all PLI and P2 cases. If both solves converge but
  the two stop rules alone make them differ by more than the spec 021
  tolerance, the tolerance may be wider for PLI and P2. The new value and the
  reason are recorded.
- **SC-004**: The spec 021 `s5_` geometry tests pass for PLI and P2, the
  order test included.
- **SC-005**: For the same problem, each row weight in Python and in Rust
  differs by at most 1e-12 relative. Rows are matched by row kind and by the
  index of the element or the face, not by row order.
- **SC-006**: The build time of `an_fault_throw` with PLI is at most the
  build time with the spec 021 wave 9 rule (about 15 s) times 2, on the same
  computer.

## Out of scope

- A change of the stop rule. The default stop rule stays.
- A new preconditioner. AMG is not used for these solves.
- A change of the FDI method.
- A change of the point data rows.

## Dependencies

- Spec 015 (PLI and P2 methods), spec 021 (mesh fault frames), spec 014
  (tetrahedral mesh and its quality report).
- Build order: after spec 023, on the branch of spec 023. Specs 022 and 023
  keep the spec 021 rule (exact Python parity, the PLI geometry tests marked
  as failed). This spec corrects the PLI tests of specs 021 to 023.
- Changes: spec 015 (mesh terms), spec 017 (mesh foliations), spec 021
  (SC-002 references, the `s5_` tests, `scaled_stop`), specs 022 and 023 (PLI
  tests), spec 025 (fold frames on a mesh), Python `loop_interpolation`.

## Risks

- PLI and P2 foliation golden results change (FR-008). Way back: the change
  is one rule in each engine; revert the commit and the references.
- Python users get different PLI and P2 results with no opt-out (FR-006).
  The ROADMAP note and the release note say this.

## Clarifications

### Session 2026-12-15 (interview)

- 2026-12-15: Q: Should all constraints be weighted by the element volume?
  A: No for point data. Value and normal observations are point rows, and a
  volume has no meaning for them. Only the terms that are integrated over an
  element or a face get a measure weight. Note: Python turned off the face
  size normalisation of the PLI edge jump rows (in comments in the Python P1
  interpolator) and the element size weight of P2 (line 209, in a
  comment). The orthogonal rows are the only rows that still have it.
- 2026-12-15: Q: Which correction? A: A full redesign of the measure weight
  of the PLI terms. Each term that is integrated over an element or a face
  (the regularisation rows and the orthogonal rows) gets the weight
  `w * measure / mean measure`, the same rule for all of them. The point data
  rows keep the weight `w`. The default weights are tuned again where they
  must be.
- 2026-12-15: Q: In which engines? A: Python and the Rust engine, with the
  same result.
- 2026-12-15: Q: Which uses? A: All PLI orthogonal rows: fault frames and
  fold frames on a mesh.
- 2026-12-15: Q: Name? A: `029-pli-orthogonal-weight`.
- 2026-12-15: Q: Must PLI foliation results stay the same? A: No. They may
  change. Each change is listed (FR-008).
- 2026-12-15: Q: Does P2 get the same rule? A: Yes (FR-001).
- 2026-12-15: Q: How does Python ship it? A: The new weight is the default,
  with no opt-out setting. Record it in `ROADMAP.md` (FR-006).
- 2026-12-15: Q: Success measure for a PLI fault? A: The throw within 1 %
  and convergence with the default stop rule in 10 times the node count
  (SC-001, SC-002).
- 2026-12-15: Q: A measure of 0? A: An error that names the element or the
  face (FR-009).
- 2026-12-15: Q: Build time limit? A: At most 2 times the spec 021 wave 9
  time of `an_fault_throw` PLI (SC-006).
- 2026-12-15: Q: Build order? A: After spec 023, on its branch.
- 2026-12-16 (review): Q: What does the measure divide by? A: A fixed
  reference: the support box volume divided by the element count; for a face,
  that volume to the power 2/3 (FR-001). Replaced on 2026-12-16 (build), see
  below.
- 2026-12-16 (build): Reference area: mean face area (the cube-face area gave a
  mean factor of 1.9 on split grids and broke ex_fold_1_foliation) (FR-001).
- 2026-12-16 (review): Q: Which stop rule is the default after `scaled_stop`
  is removed? A: The own rule of each engine (SC-002).
- 2026-12-16 (review): Q: Must the new Python references converge? A: Yes, in
  at most 10 times the node count in iterations (FR-007).
- 2026-12-16 (review): Q: How does the factor combine with the PLI
  regularisation scale and the P2 weight function? A: It multiplies the PLI
  scale; the P2 weight function loses its own element size factor (FR-001).
- 2026-12-16 (review): Q: Breaking change? A: No, a minor change (FR-006).
- 2026-12-16 (review): Q: May the SC-003 tolerance be wider? A: Yes, for PLI
  and P2, if the two stop rules alone explain the difference, with the value
  and the reason recorded.
- 2026-12-16 (review): Q: When does a default weight change? A: Only if SC-001
  to SC-004 fail with the current defaults (FR-005).
- 2026-12-15: Q: The spec 021 `scaled_stop` setting? A: Remove it when the
  default stop rule converges (FR-010).
