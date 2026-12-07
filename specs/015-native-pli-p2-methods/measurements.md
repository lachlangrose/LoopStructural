# Measurements: native PLI and P2 methods

## Reference computer and run

- CPU: Apple M2 Pro, 10 cores (6 performance, 4 efficiency), 16 GB RAM, macOS 15.6.1.
- Threads: the Python solve used 1 thread (CPU time / wall time 0.99 to 1.00).
  No `*_NUM_THREADS` variable was set.
- Software: Python 3.12.13, numpy 2.5.5, scipy 1.18.1.
- Commit: `162e6cf6ff92a7a731413d2ca08763b8f0079028`, with the script
  `scripts/native_mesh_baseline.py` not yet committed.
- Command: `python scripts/native_mesh_baseline.py`
- Other load: the unrelated process `geoviewer-headless` used about one core.
  The 1-minute load average was 2.9 before the run and 7.9 after it.

## Case

A Rust test must use the same mesh and rows.

- Box (`LoopStructural/datasets/data/claudiusbb.txt`):
  minimum `[548800, 7816600, -11010]`, maximum `[552500, 7822000, -8400]`,
  side lengths `[3700, 5400, 2610]`. No rotation.
- Cells: `37 x 54 x 26` = 51948 cells. Nodes of the grid: `38 x 55 x 27` = 56430.
  `StructuredGrid3D.nsteps` counts nodes, so use `nsteps = [38, 55, 27]` and
  `step_vector = [100, 100, 2610 / 26]` (= `[100, 100, 100.384615...]`).
- Frame: the script moves the minimum corner of the box to the origin
  (grid origin `[0, 0, 0]`, point = world point - minimum corner).
- Each cell gives 5 tetrahedra: 259740 tetrahedra. The corner masks of Python
  `TetMesh` and of Rust `mesh/split.rs` are the same.
- Data (`LoopStructural/datasets/data/claudius.csv`, columns
  `X, Y, Z, val, feature_name, nx, ny, nz`, feature `strati` only):
  21023 value constraints (rows with `val`) and 25 normal constraints (rows
  with `nx`). No row has both. All weights are 1. All points are in the box.
- Python settings: defaults (`cgw = 0.1`, `cpw = npw = 1`, ridge 1e-8, column
  scaling, row normalisation), `solve_system("cg")`.
- Timed: `setup_interpolator` (point location and row build) and
  `solve_system`. Not timed: the build of the mesh and of its lookup tables.

## Python P1

`P1Interpolator` on `TetMesh`: 56430 degrees of freedom.

| Run | Total (s) | Setup (s) | Solve (s) | Converged |
|-----|-----------|-----------|-----------|-----------|
| 1 | 2.044 | 0.695 | 1.348 | yes |
| 2 | 2.016 | 0.692 | 1.324 | yes |
| 3 | 1.966 | 0.662 | 1.305 | yes |

- Median: **2.016 s**.
- Rows: 531850 (510752 edge jump, 75 normal = 25 x 3, 21023 value), without the
  ridge rows.
- **SC-004 target (C-005): 0.25 x 2.016 s = 0.504 s.**

## Python P2

`P2Interpolator` on `P2UnstructuredTetMesh`: 381327 degrees of freedom.

| Run | Total (s) | Setup (s) | Solve (s) | Converged |
|-----|-----------|-----------|-----------|-----------|
| 1 | 139.547 | 6.262 | 133.285 | yes |
| 2 | 136.141 | 6.292 | 129.849 | yes |
| 3 | 138.896 | 6.270 | 132.626 | yes |

- Median: **138.896 s**.
- Rows: 3009842 (3 x 510752 shared element jump, 6 x 242748 gradient steepness,
  75 normal, 21023 value), without the ridge rows.

## Tolerance rule

`Settings.tol` is a **relative** residual (needed by SC-005, OP6).

- Rust (`cg.rs`, used by `SparseProblem::solve` in `sparse.rs`): CG stops when
  `|r| / max(|rhs|, 1e-300) <= tol`, with `r = rhs - N x` of the normal
  equations. The norm is the plain 2-norm, not the preconditioned norm.
  `rhs` is the reference also when there is a start vector.
  Default `tol = 1e-8`, default `max_iter = 5000`.
- `SolveReport.residual` from `SparseProblem::solve` is the **absolute** `|r|`.
  To compare it with `tol`, divide it by `|rhs|`.
- Python: scipy `cg` with `rtol = 1e-8`, `atol = 0`, and the scipy default
  `maxiter` (10 x degrees of freedom). It solves the column-scaled system
  `(S N S) y = S rhs` and stops when `|S r| / |S rhs| <= 1e-8`. This is not
  exactly the Rust rule, although the number is the same.
- The script does not record the number of Python CG iterations.

## Native PLI

SC-004, test `packages/loop_interpolation_core/tests/mesh_speed.rs`.

- Computer: the reference computer. rustc 1.99.0, release build, feature
  `parallel`.
- Commit: `c0cfcacf14a3ab086f26874883f5d54f2c121764`, with changes in
  `packages/loop_interpolation_core` that were not yet committed.
- Command (in `packages/loop_interpolation_core`):
  `cargo test --release --features parallel --test mesh_speed -- --ignored --nocapture`
- Other load: the unrelated process `geoviewer-headless` used up to about one
  core. The 1-minute load average was 2.5 to 2.7.
- Case: as above. Method defaults (`regularisation` 0.1, `tol` 1e-8,
  `max_iter` 5000, Jacobi preconditioner). A new method for each run, so there
  is no warm start. Timed: `MeshMethod::solve`.

| Threads | Run 1 (s) | Run 2 (s) | Run 3 (s) | Median (s) | CG iterations | Converged | Ratio to Python P1 |
|---------|-----------|-----------|-----------|------------|---------------|-----------|--------------------|
| all (10 cores) | 1.447 | 1.447 | 1.472 | **1.447** | 934, 931, 935 | yes | **0.718** |
| 1 (`RAYON_NUM_THREADS=1`) | 5.071 | 5.097 | 5.090 | 5.090 | 933 | yes | 2.525 |

SC-004 target missed: change request

- The target is 0.504 s (0.25 x 2.016 s). The median with all threads is 2.9
  times the target.
- CG takes most of the time. A solve with `max_iter = 1` (row build, point
  location, problem setup and 1 iteration) has a median of 0.111 s with all
  threads and 0.136 s with 1 thread. The other iterations take about 1.34 s
  (all threads) and 4.95 s (1 thread).
- The Python solve used 1 thread. The Python stop rule is not exactly the Rust
  rule (see "Tolerance rule"), and the number of Python iterations is not known.
  The fields of the two solutions were not compared.
