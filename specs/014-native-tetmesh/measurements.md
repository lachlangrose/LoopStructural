# Measurements: spec 014

## Start

- `packages/loop_common_core/src/mesh/mod.rs` with `Order`, `Location`, `TetraSupport`: found.
- `loop_common_core::RigidTransform` with `to_local`, `to_world`, `vector_to_world`: found.
- `StructuredGrid3D { origin, nsteps, step_vector }`: found.
- Feature `parallel` in `packages/loop_common_core/Cargo.toml`: found.
- Dependency on `pyo3`, `numpy` or `wasm-bindgen` in `loop_common_core`: none (found no dependency, as required).
- Use of `Search` outside `packages/loop_common_core/src/mesh/`: found in 3 files. The task stops here.
  - `packages/loop_model_core/tests/fold_build.rs` (import and use at line 71).
  - `packages/loop_model_core/tests/mesh_eval.rs` (import and use at lines 61 and 205).
  - `packages/loop_model_core_py/src/lib.rs` (import at line 29, use at lines 1273, 1316, 1324, 1355 and 1365).
- Use of `Search` inside the mesh module (expected): `mod.rs`, `p2.rs`, `tetra.rs`.

Resolution (user decision): T005 is widened to update these 3 files. Wave 1 can close.

## Baseline

Source: `specs/014-native-tetmesh/baseline.json`, made by `packages/loop_common_core/tools/measure_lookup_baseline.py`. Each time is the median of 3 runs. Computer: Apple M2 Pro, 10 cores (the field `cpu` of the file says "arm" because macOS has no `/proc/cpuinfo`). Number of points: 500 000.

- Python `UnStructuredTetMesh`, stand-in fixture of 2582 elements: build 1.776 s, query 2.808 s.
- Python `TetMesh.get_element_for_location`, split grid of 992 250 elements: query 0.906 s.

## Rust

Command: `cargo run --release --features parallel --example lookup_timing`. Release build, idle Apple M2 Pro (10 cores). The mesh has 992 250 elements. Each number is the median of 3 runs inside the tool. The example ran twice and the results are stable.

| Number (s)             | Run 1  | Run 2  |
| ---------------------- | ------ | ------ |
| build_s                | 0.5217 | 0.5209 |
| query_s_1thread        | 0.2738 | 0.2715 |
| query_s_all_threads    | 0.03906 | 0.03910 |
| query_s_turned         | 0.03890 | 0.04172 |

Number of points: 500 000. Speed-up of all threads against one thread: about 7 (0.2727 s / 0.03908 s, mean of the 2 runs).

## Ratios

The ratios use the mean of the 2 runs (all threads 0.03908 s, turned 0.04031 s, build 0.5213 s, one thread 0.2727 s).

- SC-001: 0.03908 s / 2.808 s = 0.0139. Target: at most 0.05. Result: pass.
  - Caution: the Python baseline mesh has 2582 elements and the Rust mesh has 992 250 elements. The Rust time is for a mesh 384 times larger. The ratio is therefore conservative: it is in favour of the old code.
  - Check on the same mesh size: the Python `TetMesh` lookup on the split grid of 992 250 elements takes 0.906 s. The ratio is 0.03908 s / 0.906 s = 0.043. This is also below 0.05. It is information only: SC-001 is judged with the unstructured baseline.
- SC-002: 0.04031 s / 0.03908 s = 1.03 (run 1: 1.00, run 2: 1.07). Target: at most 1.2. Result: pass.
- SC-007: build of 0.5213 s for 992 250 elements, scaled to 1 000 000 elements: 0.5213 s x 1 000 000 / 992 250 = 0.525 s. Target: at most 2 s, one thread. Result: pass.
- SC-003: see "Quality". Result: unconfirmed (stand-in fixture).

## Quality

Command: `cargo test --release --test mesh_quality -- --nocapture`. Angles are in degrees.

| Mesh                                 | Min dihedral | Mean min dihedral | Min radius ratio | Mean radius ratio |
| ------------------------------------ | ------------ | ----------------- | ---------------- | ----------------- |
| split grid `unit`                    | 54.7356      | 57.8942           | 0.73205          | 0.78564           |
| split grid `aniso`                   | 22.6199      | 23.4328           | 0.44126          | 0.46163           |
| fixture (stand-in, 2582 elements)    | 6.4916       | 41.5403           | 0.13923          | 0.71419           |

- SC-003: smallest dihedral angle at least 15 degrees and mean radius ratio at least 0.7 for a TetGen mesh of the test volume. Result: unconfirmed (stand-in fixture).
  - The fixture is a stand-in (OP2), not the real TetGen mesh. Its numbers are not evidence.
  - The stand-in has a smallest dihedral angle of 6.49 degrees. It would miss the target of 15 degrees. Its mean radius ratio is 0.714. It would meet the target of 0.7.
  - The real TetGen set of the maintainer is necessary to decide SC-003.
- C-004 (the maintainer thinks that the split-grid elements are poorly conditioned): the numbers do not support this for the `unit` grid. Its smallest dihedral angle is 54.7 degrees and its mean radius ratio is 0.786. The `aniso` grid is moderately conditioned: smallest dihedral angle 22.6 degrees, mean radius ratio 0.462. The low value (6.49 degrees) is in the stand-in unstructured mesh, not in the split grids.

## Decision on the targets

- No target is changed (C-007). SC-001, SC-002 and SC-007 pass with the current numbers.
- SC-003 stays unconfirmed until the real TetGen set is available. The numbers of the stand-in must not be used to set or change it.
- The SC-001 baseline compares different mesh sizes (2582 elements in Python, 992 250 elements in Rust). The result is conservative. The check with the Python `TetMesh` lookup on the same 992 250-element mesh gives 0.043, which also meets the target. A fairer full comparison would time `UnStructuredTetMesh` on the 992 250-element mesh. `baseline.json` does not hold that number, because the baseline tool times `UnStructuredTetMesh` only on the stand-in fixture.
