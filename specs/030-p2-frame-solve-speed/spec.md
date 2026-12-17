# Feature spec: Make the P2 mesh fault frame solves usable

**Feature**: `030-p2-frame-solve-speed` | **Created**: 2026-12-17 | **Status**: Draft

**Input**: After spec 029, the P2 mesh fault frames converge, but each frame
takes 20 to 40 min of CG. Find out why the P2 frame solves are slow, and
make them usable (2 min or less for each frame).

<!--
A spec says WHAT the user needs and WHY. It does not say HOW.
Write in ASD-STE100 Simplified Technical English.
-->

## Context

These facts are from `specs/029-pli-orthogonal-weight/verification.md`
(section "Fault checks after the removal of `scaled_stop` (T014)", branch
`feat/029-pli-orthogonal-weight`, 2026-12-17).

- Spec 029 gives each PLI and P2 row that is integrated over an element or a
  face the weight `w * measure / reference measure`. It removes the
  `scaled_stop` setting. Rust mesh fault frames now stop on the default CG
  rule (relative residual), with the limit `max_iter = 10 * nodes`.
- The solver is CG with a Jacobi (diagonal) preconditioner on the least
  squares system, in Rust and in Python (scipy `cg`).
- Iterations of each frame job (Rust, coordinates c0 / c1 / c2):

  | Case | nodes | PLI | P2 |
  |---|---|---|---|
  | `an_fault_throw` | PLI 56448, P2 80410 | 7437 / 1490 / 3788 | 92185 / 6654 / 52886 |
  | `an_fault_tip` | PLI 55080, P2 80410 | 7035 / 1519 / 3894 | 92185 / 7577 / 31165 |
  | `ex_fault_1_fault_only` | PLI 55080, P2 80410 | 7727 / 1155 / 3368 | 95623 / 5732 / 75466 |
  | `ex_basic_7_fault_parameters_a` | PLI 57040, P2 83054 | 8307 / 1331 / 3288 | 145339 / 6412 / 32519 |

- The P2 system has about 1.5 times the nodes of the PLI system, but it
  needs 10 to 20 times the iterations. Thus the size of the system is not the
  main cause. The conditioning of the P2 system is the probable cause.
- Python P2 frames need almost the same counts (scipy: 78943 to 142470 for
  c0). The slow solve is a property of the P2 system, not of the Rust code.
- Each P2 frame takes 20 to 40 min (release build). The test file
  `packages/loop_model_core/tests/update_mesh_fault.rs` takes about 1 h 50
  min. Before spec 029 the P2 frames stopped with NoConvergence.
- `s5_a_mesh_fault_with_trace_anisotropy_1_has_a_gradient_across_the_trace`
  fails for P2 only: dot 0.1134 at [500, 350, 450], limit 0.05. The value is
  the same with `scaled_stop` on. Spec 029 finds that the P2 measure weight
  is the cause, not the stop rule.
- The maintainer decided that AMG is not a solution: it is poor with these
  constraint systems (maintainer decision, 2026-12-17).
- The verification file of spec 029 says "3 P2 frame cases". The test file
  has 4 P2 frame parity tests (`an_fault_throw`, `an_fault_tip`,
  `ex_fault_1_fault_only`, `ex_basic_7_fault_parameters_a`). This spec uses
  the 4 cases.

## User scenarios and tests

### User story 1: Find the cause of the slow P2 solve (priority: P1)

A developer of the engine wants to know why the P2 frame system needs 10 to
20 times the CG iterations of the PLI system. Today there is only the
iteration count. The study measures the parts of the system that can make
CG need more iterations, and records which part is the cause.

**Why this priority**: A fix without a known cause can fail on other models.

**Independent test**: The verification file has, for each of the 4 P2 frame
cases, the measurements of FR-001 and FR-002, and a statement of the cause
that the measurements support.

**Acceptance scenarios**:

1. **Given** the 4 P2 frame cases of `update_mesh_fault`, **When** the study
   runs, **Then** it records, for each coordinate, the row-norm spread of
   each constraint family (regularisation, value, gradient, orthogonal,
   norm), the spread of the system diagonal, and an estimate of the condition
   number of the Jacobi-scaled system.
2. **Given** the same cases, **When** the study changes one factor at a time
   (row scaling, regularisation weights, the spec 029 measure weight,
   preconditioner), **Then** it records the iteration count of each run.

### User story 2: A P2 fault frame solves in 2 min or less (priority: P1)

A modeller who uses a P2 mesh fault waits 20 to 40 min for each frame
today. P2 is not usable. After this spec, each P2 frame solve takes 2 min or
less, and the result agrees with Python.

**Why this priority**: This is the result that makes P2 usable.

**Independent test**: Run the P2 frame cases of `update_mesh_fault` in a
release build. Each P2 frame is under the iteration limit (see the first
success criterion), and the parity checks of spec 029 pass.

**Acceptance scenarios**:

1. **Given** a P2 mesh fault of the 4 test cases, **When** the engine
   builds its frame, **Then** each coordinate converges on the default CG
   rule, and the sum of the iterations of the 3 coordinates is within the
   limit of SC-001.
2. **Given** the same fault, **When** Rust and Python build the frame,
   **Then** the frames agree within `FRAME_TOLERANCE_P2` (3e-2 of the range).

### User story 3: A P2 fault has a gradient across an anisotropic trace (priority: P2)

A modeller sets trace anisotropy 1 on a P2 mesh fault. Today the frame
gradient is not across the trace (dot 0.113, limit 0.05). After this spec,
P2 passes the same check as PLI and FDI.

**Why this priority**: It is a known gap of spec 029. The study of the P2
conditioning and weights is the place to find its cause.

**Independent test**:
`s5_a_mesh_fault_with_trace_anisotropy_1_has_a_gradient_across_the_trace`
passes for P2.

**Acceptance scenarios**:

1. **Given** the trace anisotropy test model with P2, **When** the engine
   builds the frame, **Then** the dot at [500, 350, 450] is 0.05 or less.

### Edge cases

- A P2 solve that is not a fault frame (foliation, P2Fold): the fix applies
  to it too. Its goldens are checked, and a change is recorded.
- A change of the system (scaling or weights) changes the solution, not
  only the speed. Python and Rust change together, and the references are
  made again with a convergence check (as in spec 029).
- A shared change also changes PLI results: this is permitted, within the
  spec 029 PLI tolerances (`FRAME_TOLERANCE_PLI` = 1e-2 of the range).
- FDI results do not change.
- A coordinate that does not converge within `10 * nodes` iterations is an
  error, as today. No `scaled_stop` or other early stop comes back.

## Requirements

### Functional requirements

- **FR-001**: The study MUST measure, for each of the 4 P2 frame cases and
  each coordinate, the row-norm spread of each constraint family, the spread
  of the system diagonal, and an estimate of the extreme eigenvalues (or
  condition number) of the Jacobi-scaled system. It MUST measure the same
  values for the matching PLI case.
- **FR-002**: The study MUST measure the iteration count when it changes one
  factor at a time: row scaling (equilibration), the regularisation weights,
  the spec 029 measure weight of P2 rows, and the preconditioner.
- **FR-003**: The preconditioners that the study compares MUST NOT include
  AMG.
- **FR-004**: The study MUST record the cause of the slow P2 solve, and the
  measurements that support it, in the verification file of this spec.
- **FR-005**: Stage gate (a process step, not checked by a test): after
  the study, and before any change of code is shipped, the developer MUST
  show the maintainer the options, their measured times, and their effect
  on parity, and wait for a decision.
- **FR-006**: The chosen change MUST apply to all P2 mesh solves (fault
  frames, foliations, P2Fold), not only to fault frames.
- **FR-007**: A change of the system (row scaling, weights) or of the
  preconditioner MUST be made in Python and in Rust, so the two engines
  solve the same system with the same preconditioner.
  The references MUST then be made again, with a convergence check.
- **FR-008**: Rust P2 frames MUST agree with Python within
  `FRAME_TOLERANCE_P2` (3e-2 of the range), as in spec 029.
- **FR-009**: PLI results MAY change, within the spec 029 PLI tolerances.
  FDI results MUST NOT change.
- **FR-010**: Each P2 frame coordinate MUST converge on the default CG
  rule. The limit `10 * nodes` stays.
- **FR-011**: The P2 case of the trace anisotropy test MUST pass (dot 0.05
  or less at [500, 350, 450]).
- **FR-012**: A test MUST assert the iteration limit of SC-001 for each
  P2 frame of the 4 cases (the sum of its 3 coordinates).
- **FR-013**: The chosen change MUST be recorded as a decision in
  `ROADMAP.md`, with its effect on the version (minor, or major with a
  major-version note), because it changes the P2 results of the Python
  `GeologicalModel`.

## Success criteria

- **SC-001**: For each of the 4 P2 frame cases, the sum of the CG
  iterations of the 3 coordinates is 10,000 or less (today: 130,927 to
  184,270). This limit is the machine-independent gate of the time target.
  Derivation: today a frame does about 130,000 to 185,000 iterations in 20
  to 40 min, thus about 3,000 to 6,500 iterations a minute; 2 min is about
  6,000 to 13,000 iterations.
- **SC-002**: Each P2 frame solve (all 3 coordinates) takes 2 min or less in
  a release build, serial, on the development Mac. The verification file
  records the wall time of each frame.
- **SC-003**: Python P2 frame iterations drop by the same factor as Rust,
  within 20%. There is no wall-time target for Python.
- **SC-004**: `cargo test --release --test update_mesh_fault` has 0
  failing tests, the P2 trace anisotropy test included.
- **SC-005**: Rust and Python P2 frames agree within 3e-2 of the range.
  Rust and Python PLI frames agree within 1e-2 of the range. FDI frames do
  not change (difference 0 against spec 029).
- **SC-006**: The P2 goldens of `loop_interpolation` (foliations, P2Fold)
  pass, or each change is recorded with the reason and made again with a
  convergence check.
- **SC-007**: For each of the 4 PLI frame cases, the sum of the CG
  iterations of the 3 coordinates goes up by 10% or less against spec 029.

## Out of scope

- AMG and other multigrid preconditioners.
- A change of the P1 (PLI) or FDI solver, except the effect of a shared
  change that FR-009 permits.
- A wall-time target for the Python engine.
- New mesh types or a change of the P2 element.
- The run time of the whole test suite, except as a result of SC-001.

## Dependencies

- Spec 029 (`feat/029-pli-orthogonal-weight`, not merged): the measure
  weight, the removal of `scaled_stop`, and the default CG rule. This spec
  branches from `feat/029-pli-orthogonal-weight` and rebases when 029 is
  merged.
- Specs 021 to 023: the mesh fault frame tests in `loop_model_core`.
- Spec 015: the P2 method and its fixtures.

## Risks

- No change reaches 2 min without AMG. Way back: FR-005; the maintainer
  decides before code ships.
- A row scaling or a weight change moves the solution. It can break parity
  or goldens of other P2 solves. Way back: the change is in both engines
  (FR-007), and the references are made again with a convergence check.
- A change helps the 4 test cases but not other models. Way back: FR-004
  asks for a known cause, and FR-006 checks all P2 solves.

## Open points

- OP1: Which preconditioners does the study compare (for example block
  Jacobi on the node blocks, incomplete Cholesky, SSOR)? The planner
  chooses, AMG excluded.
- OP2: Is the trace anisotropy failure (US3) caused by the same factor as
  the 10 to 20 times higher P2 iteration count? If not, the study reports it, and the maintainer decides
  at FR-005 if US3 stays in this spec.
- OP3: SC-001 (10,000 iterations for each frame) is derived from today's iterations a
  minute. If the chosen change makes each iteration more costly (a stronger
  preconditioner), the planner sets a new limit from SC-002 and records it.

## Clarifications

### Session 2026-12-17 (interview)

- Q: What does the spec deliver? A: A study and a fix, in one spec.
- Q: What time makes a P2 frame usable? A: 2 min or less for each frame.
- Q: What must not change? A: The Python parity of P2.
- Q: Does this spec own the failing P2 trace anisotropy test? A: Yes.
- Q: Where does a change of the system go? A: Python and Rust together.
- Q: Which solves? A: All P2 mesh solves.
- Q: May PLI and FDI results change? A: PLI may change. FDI is not a mesh method, so it stays the same (FR-009).
- Q: How is the target checked? A: An iteration limit in a test, and the
  wall time in the verification file.
- Q: Python time target? A: Iterations only (same factor as Rust).
- Q: What if no change reaches 2 min? A: Ask the maintainer before code is
  shipped.
- Review of 2026-12-17: fixes applied (frame-sum gate, ROADMAP
  decision FR-013, PLI iteration guard SC-007).
- Q: Must a preconditioner change also go into Python? A: Yes, both
  engines (FR-007). (2026-12-17)
- Q: Keep the small-model speed rule? A: No, deleted. SC-007 guards PLI
  and the 4 P2 cases guard P2. (2026-12-17)
- Q: When does it start? A: Branch from `feat/029-pli-orthogonal-weight`
  now; rebase when 029 is merged.
