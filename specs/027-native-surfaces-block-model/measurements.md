# Measurements: spec 027 timing (SC-006 to SC-008)

Machine: Apple M2 Pro, 10 cores, 16 GB, macOS (Darwin 24.6). 1 run each.

## Run 1 (T019)

- Commit: `fad5f2f7`. Date: 2026-12-18 (UTC 2026-12-17 14:55 to 14:57).
- Other load: build-026 paused (managing session). `geoviewer-headless` (not part of
  this build, runs for 20 days) used about 1.3 cores in both runs; `suggestd` about 0.8
  core.
- Load average at the start: Python run 2.73 (1 min), Rust run 3.07 (1 min).

| SC | Measure | Time | Limit | Result |
|---|---|---|---|---|
| Python reference | `make_surface_references.py --time ex_advanced_1_map_with_faults`, `OMP_NUM_THREADS=1` | 0.296 s | - | - |
| SC-006 | 1 isosurface, 100^3 nodes, 1 thread | 0.0153 s | 0.2 s | pass |
| SC-007 | strat + fault surfaces of `ex_advanced_1`, 100 x 100 x 50 nodes, 1 thread | 77.06 s | 0.148 s (0.5 x Python) | FAIL |
| SC-008 | block model / `evaluate_ids`, 500,000 cells, `ex_basic_4_multiple_groups` | ratio 2.38 | 1.05 | FAIL |

Causes found after the run:

- SC-007, Python side: the script timed the recipe grid (41 x 34 x 8 nodes), not the
  100 x 100 x 50 nodes of SC-007. The Python time is not comparable (T027).
- SC-007, engine side: the stratigraphic surfaces take 81 s and the fault surfaces 0.14 s.
  One evaluation of `supergroup_0` on the grid takes 4.5 s. The rest is the clip: it finds
  the crossed cells again for each isovalue, and it evaluates the corner values of each
  crossed cell for each isovalue, also where the isovalue does not cross the cell (T026).
- SC-008: in the engine, `ex_basic_4_multiple_groups` has no group, so `evaluate_ids` takes
  2 ms and the fixed cost of the block model (centres, copy, value map, about 2 ms) is the
  ratio. The case does not measure the lookup (T027 uses `ex_basic_6`).

## Run 2 (T028)

- Commit: `189475ad` (after T026, T027, T029). Date: 2026-12-18 (UTC 2026-12-17 15:34 to 15:36).
- Like for like: the Python time now covers `get_stratigraphic_surfaces()` and
  `get_fault_surfaces()` on 100 x 100 x 50 nodes, the same as the Rust test. Both evaluate
  the features on the grid and run marching cubes, with 1 thread.
- Other load: build-026 paused (no cargo, rustc, test binary or pytest; the managing session
  checked). `geoviewer-headless` about 1.3 cores, `suggestd` about 0.9 core.
- Load average at the start: Python run 5.17 (1 min), Rust run 4.49 (1 min).

| SC | Measure | Time | Limit | Result |
|---|---|---|---|---|
| Python reference | `--time ex_advanced_1_map_with_faults`, 100 x 100 x 50 nodes, `OMP_NUM_THREADS=1` | 16.288 s | - | - |
| SC-006 | 1 isosurface, 100^3 nodes, 1 thread | 0.0201 s | 0.2 s | pass |
| SC-007 | strat + fault surfaces of `ex_advanced_1`, 100 x 100 x 50 nodes, 1 thread | 8.368 s | 8.144 s | FAIL (3 % over) |
| SC-008 | block model / `evaluate_ids`, 500,000 cells, `ex_basic_6_unconformities_and_faults` | ratio 1.016 | 1.05 | pass |

Information run (not a record), loaded machine, 2026-12-18: Python on 100 x 100 x 50
nodes 20.406 s (load 6.08).

## Run 3 (T031)

- Commit: `ba35b122` (after T030). Date: 2026-12-18 (UTC 2026-12-17 16:06 to 16:08).
- Other load: build-026 paused and its suite ended (the managing session checked).
  `geoviewer-headless` about 1.3 cores, `suggestd` about 0.8 core.
- Load average at the start: Python run 3.92 (1 min), Rust run 3.93 (1 min).

| SC | Measure | Time | Limit | Result |
|---|---|---|---|---|
| Python reference | `--time ex_advanced_1_map_with_faults`, 100 x 100 x 50 nodes, `OMP_NUM_THREADS=1` | 16.375 s | - | - |
| SC-006 | 1 isosurface, 100^3 nodes, 1 thread | 0.0202 s | 0.2 s | pass |
| SC-007 | strat + fault surfaces of `ex_advanced_1`, 100 x 100 x 50 nodes, 1 thread | 5.250 s | 8.188 s | pass (32 % of Python) |
| SC-008 | block model / `evaluate_ids`, 500,000 cells, `ex_basic_6_unconformities_and_faults` | ratio 1.022 | 1.05 | pass |

SC-007 history: run 1 77.06 s (Python grid not comparable), run 2 8.368 s (FAIL, 3 % over),
run 3 5.250 s (pass). The changes between the runs (T026, T029, T030) keep the meshes equal
bit for bit (hashes in the task results).
