# Measurements of the default weights of an intrusion (T013, plan D10, OP4)

## Setup

- Machine: Darwin MU00155573X 24.6.0 Darwin Kernel Version 24.6.0: Mon Jul 14 11:30:30 PDT 2025; root:xnu-11417.140.69~1/RELEASE_ARM64_T6020 arm64
- CPU: Apple M2 Pro
- Commit: a30318947b1c175e8c2a24ee757090a9139db4d5 (the test file `intrusion_weights.rs` was not committed at this time; it is in commit 81b6d0f5)
- Date: 2026-12-20
- Command: `cargo test --release --test intrusion_weights -- --ignored --nocapture` (in `packages/loop_model_core`)
- Total run time: 953 s.

The grid has 64000 elements (cell 25 m). The anisotropy is [across, 1, 1].
The cases are:

- sill: 200 contact rows, 20 inside rows, 20 outside rows.
- ellipsoid: radii [150, 300, 200], 300 contact rows, 20 inside rows, 20 outside rows.
- sparse: the same sill with 20 contact rows, 5 inside rows and 5 outside rows.
  The held-out value is the mean `|f|` at 200 other margin points that the build did not use.
  The thickness is the distance between the two zeros of `f` on the vertical line through the centre (true value 50 m).

SC-001 needs a mean `|f|` at the contact rows of 2.5 or less.
SC-002 needs 0 open edges of the 0 isosurface, farther than 25 m from the box faces.

A full crate test run was active on the same machine during the scan. The build times are
therefore not exact. Use them only to compare the rows.

## Scan table

| case | screening | across | mean abs f at contacts | open edges | held-out mean abs f | thickness | build time (s) |
|---|---|---|---|---|---|---|---|
| sill | 0.005 | 0.01 | 0.579 | 0 | - | - | 46.0 |
| sill | 0.005 | 0.1 | 0.579 | 0 | - | - | 55.0 |
| sill | 0.005 | 1 | 0.598 | 0 | - | - | 52.0 |
| sill | 0.01 | 0.01 | 0.582 | 0 | - | - | 23.1 |
| sill | 0.01 | 0.1 | 0.582 | 0 | - | - | 23.1 |
| sill | 0.01 | 1 | 0.600 | 0 | - | - | 24.8 |
| sill | 0.02 | 0.01 | 0.585 | 0 | - | - | 13.4 |
| sill | 0.02 | 0.1 | 0.585 | 0 | - | - | 13.3 |
| sill | 0.02 | 1 | 0.603 | 0 | - | - | 17.7 |
| sill | 0.05 | 0.01 | 0.590 | 0 | - | - | 6.1 |
| sill | 0.05 | 0.1 | 0.591 | 0 | - | - | 7.5 |
| sill | 0.05 | 1 | 0.608 | 0 | - | - | 6.5 |
| sill | 0.1 | 0.01 | 0.596 | 0 | - | - | 4.0 |
| sill | 0.1 | 0.1 | 0.596 | 0 | - | - | 3.2 |
| sill | 0.1 | 1 | 0.614 | 0 | - | - | 3.5 |
| sill | 0.2 | 0.01 | 0.603 | 0 | - | - | 2.1 |
| sill | 0.2 | 0.1 | 0.603 | 0 | - | - | 2.1 |
| sill | 0.2 | 1 | 0.618 | 0 | - | - | 2.3 |
| ellipsoid | 0.005 | 0.01 | 0.154 | 0 | - | - | 34.1 |
| ellipsoid | 0.005 | 0.1 | 0.154 | 0 | - | - | 38.0 |
| ellipsoid | 0.005 | 1 | 0.158 | 0 | - | - | 36.5 |
| ellipsoid | 0.01 | 0.01 | 0.154 | 0 | - | - | 20.0 |
| ellipsoid | 0.01 | 0.1 | 0.154 | 0 | - | - | 19.8 |
| ellipsoid | 0.01 | 1 | 0.158 | 0 | - | - | 20.7 |
| ellipsoid | 0.02 | 0.01 | 0.154 | 0 | - | - | 12.7 |
| ellipsoid | 0.02 | 0.1 | 0.154 | 0 | - | - | 12.6 |
| ellipsoid | 0.02 | 1 | 0.158 | 0 | - | - | 13.2 |
| ellipsoid | 0.05 | 0.01 | 0.155 | 0 | - | - | 5.7 |
| ellipsoid | 0.05 | 0.1 | 0.155 | 0 | - | - | 5.6 |
| ellipsoid | 0.05 | 1 | 0.159 | 0 | - | - | 6.3 |
| ellipsoid | 0.1 | 0.01 | 0.156 | 0 | - | - | 3.1 |
| ellipsoid | 0.1 | 0.1 | 0.156 | 0 | - | - | 3.1 |
| ellipsoid | 0.1 | 1 | 0.160 | 0 | - | - | 3.4 |
| ellipsoid | 0.2 | 0.01 | 0.162 | 0 | - | - | 1.7 |
| ellipsoid | 0.2 | 0.1 | 0.162 | 0 | - | - | 1.6 |
| ellipsoid | 0.2 | 1 | 0.165 | 0 | - | - | 1.8 |
| sparse | 0.005 | 0.01 | 0.505 | 0 | 1.605 | 49.5 | 50.0 |
| sparse | 0.005 | 0.1 | 0.506 | 0 | 1.605 | 49.5 | 48.7 |
| sparse | 0.005 | 1 | 0.551 | 0 | 1.602 | 49.5 | 92.5 |
| sparse | 0.01 | 0.01 | 0.510 | 0 | 1.599 | 49.5 | 57.9 |
| sparse | 0.01 | 0.1 | 0.511 | 0 | 1.599 | 49.5 | 38.4 |
| sparse | 0.01 | 1 | 0.555 | 0 | 1.595 | 49.5 | 35.3 |
| sparse | 0.02 | 0.01 | 0.514 | 0 | 1.588 | 49.5 | 15.4 |
| sparse | 0.02 | 0.1 | 0.514 | 0 | 1.588 | 49.5 | 14.9 |
| sparse | 0.02 | 1 | 0.558 | 0 | 1.583 | 49.6 | 17.8 |
| sparse | 0.05 | 0.01 | 0.532 | 0 | 1.541 | 49.6 | 6.6 |
| sparse | 0.05 | 0.1 | 0.533 | 0 | 1.541 | 49.6 | 6.6 |
| sparse | 0.05 | 1 | 0.575 | 0 | 1.535 | 49.6 | 7.1 |
| sparse | 0.1 | 0.01 | 0.573 | 0 | 1.479 | 49.7 | 3.5 |
| sparse | 0.1 | 0.1 | 0.573 | 0 | 1.479 | 49.7 | 3.5 |
| sparse | 0.1 | 1 | 0.615 | 0 | 1.475 | 49.7 | 3.7 |
| sparse | 0.2 | 0.01 | 0.642 | 0 | 1.403 | 49.8 | 1.8 |
| sparse | 0.2 | 0.1 | 0.643 | 0 | 1.403 | 49.8 | 1.8 |
| sparse | 0.2 | 1 | 0.684 | 0 | 1.403 | 49.8 | 2.0 |

## Result

All 54 builds give SC-001 (the largest mean `|f|` is 0.684) and SC-002 (0 open edges).
The weights have a small effect on the contact fit.
The build time is the largest effect. It rises from about 2 s at screening 0.2 to about 50 s at screening 0.005.
In the sparse case, a higher screening gives a lower held-out mean `|f|` (1.40 at 0.2, 1.60 at 0.005).

## Chosen values

INTRUSION_SCREENING = 0.05
INTRUSION_ANISOTROPY = [0.1, 1.0, 1.0]

## Reason

Decision of the orchestrator, 2026-12-20. It replaces the value that the
rule of the task gives (screening 0.005, anisotropy [1.0, 1.0, 1.0]).

- All 54 combinations pass SC-001 and SC-002. So the rule "the smallest
  screening that passes" gives the smallest value of the scan (0.005). The
  data do not set a lower limit, so the rule does not select a value here.
- The contact fit changes very little with the screening: the sill has a
  mean `|f|` of 0.58 to 0.62 m, the ellipsoid 0.154 to 0.165 m, and the
  sparse sill 0.51 to 0.68 m. All are far below the limit of 2.5 m.
- The held-out mean `|f|` of the sparse sill is better at a higher screening
  (1.60 m at 0.005, 1.54 m at 0.05, 1.40 m at 0.2). The held-out points are
  on the prior shape, so this check prefers a high screening. Thus it does
  not by itself select the value.
- Limit: in all scan cases the prior shape is correct. The scan does not
  show the effect of the screening when the prior shape is wrong.
- The build time increases strongly at a low screening: about 6 to 7 s at
  0.05, and 35 to 92 s at 0.005 (with a parallel test run).
- The anisotropy across 0.01 and 0.1 give the same fit. Across 1.0 gives a
  contact mean that is about 3 to 8 percent larger (for example, sill at
  screening 0.05: 0.590, 0.591, 0.608 m). All are far below 2.5 m.
- So the start values of plan OP4 stay as the defaults: screening 0.05 is a
  fast build with the same contact fit, and the anisotropy [0.1, 1.0, 1.0]
  has no measured disadvantage.
