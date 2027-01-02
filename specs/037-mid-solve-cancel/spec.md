# Feature spec: Cancel an update in the middle of a solve

**Feature**: `037-mid-solve-cancel` | **Created**: 2026-12-31 | **Status**: Draft

**Input**: The user of a viewer must be able to stop a model update that takes
a long time. Today a cancel waits for the end of the solve that runs.

## Context

Spec 028 (FR-011) gave the engine a cancel: a request stops the update before
the next feature. One feature can take a long time. The measurements are from
a 10-core Mac, on the map model with 6 faults, 958 data rows and 100 000
elements for each feature:

| Case | Time |
|---|---|
| Full update | 56 s |
| Longest feature | 14.5 s |
| Longest wait for a cancel today, from these times | about 14 s |

The user of the loop3d viewer changes a value and wants to stop the update at
once. Its constitution also requires that a user can cancel a long operation.
P2 fault frames can take 20 to 40 minutes for each frame (ROADMAP), so a
cancel has almost no effect there.

A prototype on the branch of pull request 48 shows that the wait can be less
than 0.1 s for grids. See "Prototype" in [plan.md](plan.md).

## User scenarios and tests

### User story 1: Stop an update at once (priority: P1)

A program runs an update on a second thread and has a cancel flag. The user
stops the update. The update ends in a short time, also in the middle of a
solve.

**Why this priority**: it is the reason for this spec. The other stories
protect what exists.

**Independent test**: one feature that needs a long solve, and a second
thread that sets the flag after the solve starts.

**Acceptance scenarios**:

1. **Given** a model with one feature on a grid, **when** the flag is set
   during its solve, **then** the update ends with the error "cancelled", and
   the solve does not run to its end.
2. **Given** the same case with the PLI method and with the P2 method,
   **when** the flag is set during the solve, **then** the result is the same.
3. **Given** a feature with inequality bounds, on a grid and on a mesh,
   **when** the flag is set during the solve, **then** the result is the same.
4. **Given** a fault, which needs 3 solves for its frame, **when** the flag is
   set during the first of them, **then** the other 2 do not start.
5. **Given** a cancel during the solve of the fault `fault_2`, **when** the
   program reads the error, **then** the error names `fault_2`. It does not
   give an internal name such as `fault_2__0`.

### User story 2: A cancel loses nothing (priority: P1)

After a cancel, the model is as it was before the update, and the user can
continue.

**Why this priority**: a fast cancel that damages the model is worse than a
slow one.

**Independent test**: an edit, an update with a cancel in a solve, then an
update with no cancel.

**Acceptance scenarios**:

1. **Given** a model with a pending edit, **when** an update is cancelled in
   a solve, **then** the pending edit, the list of the features to build, and
   all the values of the model are the same as before the update.
2. **Given** the model of scenario 1, **when** the user updates it again with
   no cancel, **then** its solved fields are bit for bit equal to the fields
   of a model that was never cancelled.
3. **Given** a solve that was cancelled, **when** the caller reads the
   result, **then** there is only the error. A partial field is never given.

### User story 3: Nothing changes without a cancel (priority: P1)

An update that nobody cancels gives the same result in the same time.

**Why this priority**: every update pays for the check, but few updates are
cancelled.

**Independent test**: the same model with no flag, and with a flag that is
never set.

**Acceptance scenarios**:

1. **Given** a model, **when** it is updated with no flag and with a flag that
   is never set, **then** the solved fields are bit for bit equal.
2. **Given** the same two updates, **when** the times are measured, **then**
   the difference is 2 % or less.

### User story 4: The command line stops at once (priority: P2)

A user of the `loop-model` command presses Ctrl-C during a long solve.

**Why this priority**: it needs no new behaviour of the command. It only
needs story 1.

**Independent test**: an interrupt signal during the first solve of a model.

**Acceptance scenarios**:

1. **Given** `loop-model build` in a solve, **when** the user presses Ctrl-C,
   **then** the command ends with exit code 130 and writes no output, before
   that solve would have ended.

### Edge cases

- The flag is set before the update starts: no solve starts (as today).
- The flag is set after the last solve: the update is complete and gives its
  report (as today).
- The flag is set in a step that is not an iteration (the mesh, the rows, the
  matrix, the coarse grids of multigrid): the update ends at the end of that
  step. SC-002 limits the time.
- The flag is set and the solve ends in the same iteration: the result can be
  "cancelled" or a normal continuation to the next check. Both are correct.
- A progress function in Python or in the browser raises an exception. This sets
  the flag. If it raises at the start of a solve, that solve stops. This is
  also true for the last solve: before, the update was complete and had a
  warning. If it raises at the end of the last solve, the update is complete
  and has a warning (as today).
- The caller sets the flag back to false before the update has seen it: the
  update can continue. The caller must wait for the update to end first.
- A method from outside the library that does not know the cancel: the update
  reads the flag before the solve of that method, and the solve then runs to
  its end (as today).

## Requirements

- **FR-001** (story 1): When the cancel flag is set during a solve, the
  update MUST stop at the next iteration of that solve. This applies to the
  grid method, to PLI and to P2, with and without inequality bounds, and with
  each preconditioner.
- **FR-002** (story 1): The update MUST also read the flag between the steps
  that prepare a solve, and before each solve of a feature with more than one
  solve.
- **FR-003** (story 1): A cancelled update MUST give the same kind of error
  as today. The error MUST name the feature as the recipe names it.
- **FR-004** (story 2): After a cancel, the pending edits, the features to
  build, the values, the revisions and the saved state MUST be the same as
  before the update.
- **FR-005** (story 2): A cancelled solve MUST NOT give a field or a report.
- **FR-006** (story 3): With no cancel, the results MUST be bit for bit the
  same as before this spec.
- **FR-007** (all): Existing programs MUST compile and run with no change. A
  method from outside the library MUST NOT need a change.
- **FR-008** (story 4): The command `loop-model` MUST stop in the middle of a
  solve on an interrupt signal, with the exit code of spec 028.
- **FR-009** (all): The documents of the cancel (engine, Python object, spec
  028) MUST say that a cancel can stop a solve.

## Success criteria

- **SC-001**: Grid method, 1 000 000 elements: the wait from the cancel to the
  end of the update is 100 ms or less in the iterations, with each
  preconditioner. With the default preconditioner it is also 100 ms or less in
  the steps that prepare the solve.
- **SC-002**: The wait is 2 s or less in the steps that prepare the solve, for
  PLI with 100 000 elements and for the grid method with the multigrid
  preconditioner and 1 000 000 elements. In the iterations of PLI with
  100 000 elements it is 250 ms or less.
- **SC-003**: Solved fields with a flag that is never set, and with no flag:
  0 different bytes, for the grid method, PLI and P2.
- **SC-004**: Solved fields after a cancel and a second update, and with no
  cancel: 0 different bytes.
- **SC-005**: Time of an update with a flag that is never set, compared with
  no flag: 1.02 or less (best of 6, alternating runs).
- **SC-006**: All tests of the native packages that pass today pass: 0 new
  failures, and no existing test changes, except a test of the error text.

## Out of scope

- Progress inside a solve (iterations, residual). The viewer can use it, but
  it is not necessary for a cancel.
- Ctrl-C during `Model.update()` in Python. Python handles the signal only
  after the update ends (as today). `Model.cancel()` from a second thread
  works and gets faster with this spec.
- The browser. It has one thread, so nothing can set the flag during a solve.
  A page stops the worker instead.
- A cancel of the surfaces and of the block model. They took 0.04 s and
  0.33 s on the same model with 10 000 elements.
- The Python library `loop_interpolation` and `GeologicalModel`.
- Changes in the loop3d viewer.

## Dependencies

- Spec 028 (progress and cancel of an update). This spec changes its FR-011
  and SC-011 from "before the next feature" to "at the next iteration".
- Pull requests 46, 47 and 48. They change the same functions. Pull request
  46 changes who resets the flag. Build this spec on the branch of pull
  request 48.

## Risks

- A check in each iteration could make a small solve slower. The prototype
  measured a ratio of 1.004 and 0.995. Way back: read the flag every 8
  iterations.
- A step that prepares a solve cannot stop in its middle. With more elements
  than in SC-002, the wait can be longer than 2 s. Way back: a
  later spec adds checks in the step that takes the longest time.

## Clarifications

### Session 2026-12-31

- Q: What comes first, the viewer documents or the cancel? A: The cancel, in
  LoopStructural. The viewer documents wait (maintainer).

The choices in "Out of scope" and the numbers in "Success criteria" are
proposals. The maintainer has not reviewed them.
