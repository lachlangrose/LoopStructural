# Feature spec: Gradient rate rows for the FDI method

**Feature**: `033-fdi-gradient-rate-rows` | **Created**: 2026-12-21 | **Status**: Draft

**Input**: Prerequisite of spec 032. Correct the interpolation defects that
the frame direction-distance investigation found, so that a frame distance
can be solved with rows `t·∇T = λ` on all supports (FDI, PLI and P2) in the
Rust engine.

<!--
A spec says WHAT the user needs and WHY. It does not say HOW.
Write in ASD-STE100 Simplified Technical English.
-->

## Context

The investigation report (`docs/investigations/frame-direction-distance/REPORT.md`,
LoopStructural commit `3a555ee9`, section 4, "Defects found in the library")
found 4 defects in the Python library. A code reading of
`loop_interpolation_core` on `loopstructural2` (2026-12-21) gives this status
in Rust:

| Defect in the report | Status in Rust |
|---|---|
| 1. The target `B` of a gradient row has 3 meanings (FDI 2.0, P1 1.0, P2 0.5 for `B = 1` and a vector of length 2). | PLI and P2 have one meaning. The support constraint "gradient norm" gives the row `∇f·t/|t| = |t|`. FDI does not have this constraint. |
| 2. FDI and P1 normalise the input vectors in place. | Not present. Rust copies the vectors. |
| 3. The P1 row weight includes the element volume, so it changes with the length unit. | Corrected by spec 029 (measure weight `w · measure / reference measure`). This spec only adds a test. |
| 4. The native solver refuses rows with `B ≠ 0`. | The FDI method refuses the "gradient norm" constraint with an "unsupported constraint" error. |

Thus the gap in Rust is the FDI method. The report recommends FDI as the
cheapest option for the frame distance (17 s against 40 s for P1 and 154 s for
P2 at 185 000 nodes, with almost the same accuracy).

The FDI method adds its other support constraints (fixed values, gradient
orthogonal, directional regularisation) at the grid nodes. The PLI method and
the P2 `centroid` rule add the "gradient norm" rows at the element centres.

## User scenarios and tests

### User story 1: An FDI field with a given gradient rate (priority: P1)

A caller (the model engine of spec 032) gives a direction field and a rate,
and the FDI method solves a field whose derivative along the direction is
equal to the rate.

**Why this priority**: spec 032 cannot solve a frame distance on FDI without
it. FDI is the default support of fault frames.

**Independent test**: a linear field `f = λ (x·d)` with a constant unit
direction `d`, a box grid, one value point.

**Acceptance scenarios**:

1. **Given** a constant direction `d` with length `λ = 1`, one value point
   `f = 0` and the gradient norm constraint, **when** the FDI method solves,
   **then** the derivative of `f` along `d` is 1 within 1e-6 at all cell
   centres.
2. **Given** the same case with a vector of length 2, **when** the FDI method
   solves, **then** the derivative along `d` is 2 within 1e-6.
3. **Given** a curved direction field (the concentric fold of the report,
   `t` exact), **when** FDI solves with weight 1, **then** the coefficient of
   variation of the rate along the streamlines is 0.05 or less, outside a
   core of 2 cells.
4. **Given** a vector field that is NaN at 10 cell centres, **when** the FDI
   method solves, **then** no error occurs and the dropped report gives 10
   for `gradient_norm`.
5. **Given** a vector array of the caller, **when** the FDI method adds the
   rows and solves, **then** the array of the caller is bit-for-bit the same
   as before.
6. **Given** the case of scenario 1, **when** it is solved with the solve
   session (step by step) and the memory estimate is asked before the solve,
   **then** the session gives the same field as the default solve within
   1e-8, and the memory estimate includes the new rows (it is larger than the
   estimate with no gradient norm constraint).

### User story 2: One meaning on all supports (priority: P1)

The same constraint gives the same rate on FDI, PLI and P2, so that a caller
can change the support with no change of the input.

**Why this priority**: the report found 3 meanings in Python. The Rust
engine must not have this defect.

**Independent test**: the same linear field on the three supports.

**Acceptance scenarios**:

1. **Given** a constant vector of length 0.5, 1 and 2, **when** FDI, PLI and
   P2 (`centroid` and `gauss4`) solve, **then** the derivative along the
   direction is equal to the length within 1e-6 on each support.
2. **Given** the same model at a length unit of 1 and of 1000 (all points
   and lengths times 1000, rate the same), **when** each support solves,
   **then** the rate is the same within 1e-6 and the solver needs the same
   iteration count within 10 %.

### Edge cases

- A vector that is NaN, not finite, or of length 0 at a sample point: no row,
  and the point is counted in the dropped report. This is the same as the
  PLI and P2 rule today. No error.
- A cell with fewer than 8 active corner nodes (outside the support or in a
  masked region): no row.
- A negative rate: not possible, because the rate is the vector length. A
  caller turns the vector to reverse the direction.
- Both "gradient orthogonal" and "gradient norm" on one field: both are
  permitted.
- A problem with only gradient norm rows and no value: the field has a free
  constant. No error. The regularisation gives the constant, as for the
  other rows with no value.
- A frame (rigid transform) between world and local coordinates: the
  vectors are world vectors and are turned to local once.

## Requirements

### Functional requirements

- **FR-001**: The FDI method accepts the "gradient norm" support constraint.
  It does not give the "unsupported constraint" error for it.
- **FR-002**: The meaning is the same as for PLI and P2: for a vector `t` at
  a sample point, the row is `∇f·t/|t| = |t|`, with the weight of the
  constraint.
- **FR-003**: The FDI sample points are the centres of the active cells (one
  row in each cell). The gradient is the trilinear gradient from the 8
  corner nodes at the centre.
- **FR-004**: A sample point where the vector is not finite or has length 0
  gets no row, and the dropped report counts it with the name
  `gradient_norm`.
- **FR-005**: The row weight on FDI does not change with the length unit of
  the model. For PLI and P2 the spec 029 measure weight stays.
- **FR-006**: The method does not change the vectors of the caller.
- **FR-007**: The rows work with all solver paths of the FDI method that
  take a right side that is not zero (the default solve, the solve session,
  and the memory estimate).
- **FR-008**: No other constraint and no other result changes. The existing
  rows (value, gradient, normal, tangent, gradient orthogonal, directional
  regularisation, fixed values) give the same results as before.

### Key entities

- **Gradient norm constraint**: a vector field and a weight. The direction
  of the vector is the direction of the derivative. The length is the rate.

## Success criteria

- **SC-001**: Linear field on FDI: rate error 1e-6 or less for vector
  lengths 0.5, 1 and 2 (US1, US2).
- **SC-002**: FDI, PLI, P2 `centroid` and P2 `gauss4` give the same rate
  within 1e-6 (US2).
- **SC-003**: Rate at length unit 1000 equal to length unit 1 within 1e-6 on
  each support; iteration count within 10 % (US2).
- **SC-004**: Concentric fold, exact `t`, FDI, weight 1: rate CV 0.05 or
  less outside a core of 2 cells (US1).
- **SC-005**: All tests of `loop_interpolation_core` and `loop_model_core`
  that pass today pass: 0 new failures.
- **SC-006**: Time to add the FDI rows for 185 000 nodes is 20 % of the
  time of the FDI solve of the same problem or less, on the same computer.

## Out of scope

- The Python library (`loop_interpolation`, `LoopStructural`). Its defects
  (3 meanings of `B`, normalisation in place, P1 volume weight) go to the
  later Python spec of the direction and distance model.
- The legacy `Interpolator` type of `loop_interpolation_core`.
- A per-point observation for the rate (data rows). The rows come from a
  vector field at the sample points.
- A quadrature rule with more than one point in an FDI cell.
- A change of the FDI sample points of the other support constraints (they
  stay at the nodes).
- The frame direction and distance model itself (spec 032).

## Dependencies

- Spec 015 (PLI and P2 methods: the "gradient norm" constraint exists
  there), spec 029 (measure weight).
- Spec 004 (matrix-free directional constraints, Draft, not built) has a
  different design of the same row (quadrature points, and the row divided
  by `|row|`). For the rate row on FDI, this spec replaces it. Spec 004
  needs a cascade.
- Spec 032 depends on this spec. Build this spec first.

## Risks

- FDI rows at cell centres and other FDI rows at nodes can have a different
  balance of weights. Way back: the default weight of the new rows is a
  setting of the caller (spec 032 uses weight 1, as the report found).
- A cell-centre gradient does not see a jump of `t` inside a cell. The
  report found that `t` from an FDI `f0` jumps at cell faces, not inside a
  cell, so the risk is small.

## Clarifications

### Session 2026-12-21 (interview)

- Q: Scope? A: The Rust FDI method and common checks on all supports. The
  Python defects go to the later Python spec.
- Q: Where does FDI put the rows? A: At the centres of the cells, one row in
  each cell.
- Q: Input meaning? A: Keep the meaning of "gradient norm": the direction is
  `t/|t|` and the rate is `|t|`. The caller gives `λ·t`. No change for PLI
  and P2.

### Review 2026-12-21

- Review findings applied: US1 scenarios 4 to 6 (dropped report, input not
  changed, solve session and memory estimate); a core of 2 cells in US1-3
  and in the fold rate criterion; the row time relative to the solve time;
  edge case with no value; spec 004 replaced for this row.
