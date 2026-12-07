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
