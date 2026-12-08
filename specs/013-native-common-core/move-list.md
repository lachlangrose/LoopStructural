# Move list of the model crate (T002)

Source: `packages/loop_model_core/src/model/`. Targets: `solver: fdi_method`,
`stays`, `exception: spec 015`, `common`. Rule FR-016: the model crate builds
no matrix rows. Rule FR-017: geology that changes data stays in the model crate.
A row marked "split" has two parts: the first target is the main one, the reason
names the other part.

## Functions

| Name | File | Target | Reason |
|---|---|---|---|
| `MeshJob::check` | build.rs | exception: spec 015 | Checks mesh job weights and faces. The mesh job type leaves with spec 015. |
| `gather` | build.rs | solver: fdi_method | Takes table columns for the `Problem::add_*` calls. |
| `same_grid` | build.rs | common | Compares the grid copy and the `GridField` copy (origin, nsteps, step, local frame). Becomes a `StructuredGrid3D` and `RigidTransform` comparison. |
| `dependencies` | build.rs | stays | Job order from fault and feature references. Geology logic. |
| `Model::check_jobs` | build.rs | stays | Checks job and fault indices. Geology logic. |
| `Model::check_fold_frame` | build.rs | exception: spec 015 | Checks the fold frame of a mesh job. |
| `Model::build_mesh_job` | build.rs | exception: spec 015 | Calls `SparseProblem` with mesh rows (D6). |
| `Model::job_order` | build.rs | stays | Sorts jobs by dependency. |
| `Model::build_features` | build.rs | solver: fdi_method (split) | The structured-grid branch calls `Problem::add_value`, `add_gradient`, `add_normal`, `add_tangent`, `add_interface`, `add_value_bound`, `add_pair_bound`, `add_directional_regularisation`, `set_regularisation`. These move. Restore, job loop, warm start, field and fault installation stay. The mesh branch calls `build_mesh_job` (exception). |
| `to_local_vector` | constraints.rs | common | Copy of rotate-to-local (`R v`). Use `RigidTransform`. |
| `to_world_vector` | constraints.rs | common | Copy of rotate-to-world (`R^T v`). Use `RigidTransform`. |
| `to_world` | constraints.rs | common | Copy of local point to world. Use `RigidTransform::to_world`. |
| `orthogonal_rows` | constraints.rs | solver: fdi_method (split) | Normalises the gradient, drops zero or non-finite gradients, writes tangent rows. The restore and the gradient evaluation (`prepare_gradient`, `finish_gradient`) stay as a `VectorEvaluator`. |
| `orthogonal_rows_with` | constraints.rs | solver: fdi_method (split) | Same as `orthogonal_rows`, with an own-fault field. The own field stays an evaluator. |
| `orthogonal_rows_cached` | constraints.rs | solver: fdi_method (split) | Same. The cache of the restored tetrahedra (`GradientCache`) stays in the model crate. |
| `splay_rows` | constraints.rs | solver: fdi_method (split) | The node loop that writes value rows at selected nodes (`FixedValues`) moves. The choice of the splay region (median, side, `no_overlap`) stays as a `RegionEvaluator`. |
| `regular_tetrahedron` | restore_data.rs | stays | Restore of vectors through faults. |
| `gradient_from_tetrahedron` | restore_data.rs | stays | Restore of vectors through faults. |
| `to_world` | restore_data.rs | common | Copy of local point to world. |
| `to_world_vector` | restore_data.rs | common | Copy of rotate-to-world. |
| `to_local_vector` | restore_data.rs | common | Copy of rotate-to-local. |
| `to_local` | restore_data.rs | common | Copy of world point to local. Use the inverse of `RigidTransform`. |
| `restore_table` | restore_data.rs | stays | Moves points through faults (FR-017). |
| `restore_data` | restore_data.rs | stays | Moves points through faults (FR-017). |
| `Row::new` | mesh_rows.rs | exception: spec 015 | Mesh row code. |
| `block` | mesh_rows.rs | exception: spec 015 | Mesh row code. |
| `par_map` | mesh_rows.rs | exception: spec 015 | Helper of mesh row code. |
| `table_rows` | mesh_rows.rs | exception: spec 015 | Helper of mesh row code. |
| `point` | mesh_rows.rs | exception: spec 015 | Helper of mesh row code. |
| `vector` | mesh_rows.rs | exception: spec 015 | Helper of mesh row code. |
| `norm` | mesh_rows.rs | exception: spec 015 | Helper of mesh row code. |
| `contract` | mesh_rows.rs | exception: spec 015 | Mesh shape-function row code. |
| `to_local_vector` | mesh_rows.rs | common | Copy of rotate-to-local. |
| `to_world_vector` | mesh_rows.rs | common | Copy of rotate-to-world. |
| `to_world_point` | mesh_rows.rs | common | Copy of local point to world. |
| `strike_dip` | mesh_rows.rs | exception: spec 015 | Mesh tangent rows. |
| `mesh_rows` | mesh_rows.rs | exception: spec 015 | Builds all mesh rows. |
| `edge_jumps_p1` | mesh_rows.rs | exception: spec 015 | Mesh rows. |
| `edge_jumps_p2` | mesh_rows.rs | exception: spec 015 | Mesh rows. |
| `steepness` | mesh_rows.rs | exception: spec 015 | Mesh rows. |
| `gradient_rows` | mesh_rows.rs | exception: spec 015 | Mesh rows. |
| `norm_rows` | mesh_rows.rs | exception: spec 015 | Mesh rows. |
| `value_rows` | mesh_rows.rs | exception: spec 015 | Mesh rows. |
| `tangent_rows` | mesh_rows.rs | exception: spec 015 | Mesh rows. |
| `local_directions` | mesh_rows.rs | exception: spec 015 | Fold rows. Its frame conversion uses the `common` copies above. |
| `norm_target` | mesh_rows.rs | exception: spec 015 | Fold rows. |
| `fold_rows_p1` | mesh_rows.rs | exception: spec 015 | Fold rows. |
| `fold_rows_p2` | mesh_rows.rs | exception: spec 015 | Fold rows. |
| `RotationProfile::angle` | fold.rs | exception: spec 015 | Fold geometry for the fold rows. |
| `norm` | fold.rs | exception: spec 015 | Helper of fold geometry. |
| `dot` | fold.rs | exception: spec 015 | Helper of fold geometry. |
| `unit` | fold.rs | exception: spec 015 | Helper of fold geometry. |
| `unit_finite_rows` | fold.rs | exception: spec 015 | Helper of fold geometry. |
| `rotate` | fold.rs | exception: spec 015 | Helper of fold geometry. |
| `frame_values` | fold.rs | exception: spec 015 | Reads the fold frame field for fold rows. |
| `frame_gradients` | fold.rs | exception: spec 015 | Reads the fold frame field for fold rows. |
| `deformed_orientation` | fold.rs | exception: spec 015 | Fold directions for fold rows. |
| `fold_norm_target` | fold.rs | exception: spec 015 | Fold norm target for fold rows. |

## Uses of the copies

Paths are under `packages/loop_model_core/`. Line numbers are of this commit.

`Grid` (struct of `build.rs`) and `GridField`:

| File | Lines |
|---|---|
| `src/model/build.rs` | 3 (import), 92 (struct `Grid`), 133 (`Job.grid`), 293 (`same_grid`), 614, 640, 778, 784, 813 (`GridField` built from `Grid`) |
| `src/model/constraints.rs` | 7, 11, 19, 27, 60, 68, 94, 173 |
| `src/model/restore_data.rs` | 5, 43, 52, 60, 68, 79, 138 |
| `src/model/mesh_rows.rs` | 4, 112, 120, 128, 362, 366, 382, 383 (`job.grid`) |
| `src/fault/grid_field.rs` | 5 (struct `GridField`) |
| `src/fault/mod.rs` | 12, 29 |
| `src/fault/region.rs` | 4, 23 |
| `src/mesh/field.rs` | 4, 15, 84, 91, 97 |
| `src/python.rs` | 14, 19, 139, 144, 184, 572, 610 to 621, 638, 675, 1642 (`Grid {`), 2112 (`job.grid`), 2187 |
| `tests/` | `fault_restore.rs` 15 and 24; `model_eval.rs` 13 and 22; `fault_gradient.rs` 10, 19, 58; `fold_build.rs` 161, 170, 307, 308; `fault_grid_field.rs` 15, 27; `model_build.rs` 24, 33, 93 |

`Bounds`:

| File | Lines |
|---|---|
| `src/model/mod.rs` | 24 (`Model.bounds`), 62 (struct) |
| `src/python.rs` | 26, 760, 763 |
| `tests/` | `model_eval.rs` 7, 75; `fold_build.rs` 14, 98; `model_build.rs` 18, 81 |

`local_origin` and `local_rotation`:

| File | Lines |
|---|---|
| `src/model/build.rs` | 96, 97, 297, 298, 817, 818 |
| `src/model/constraints.rs` | 12, 20, 29 |
| `src/model/restore_data.rs` | 45, 53, 61, 69 |
| `src/model/mesh_rows.rs` | 113, 121, 130 |
| `src/fault/grid_field.rs` | 13, 15, 50, 59, 61, 64 |
| `src/mesh/field.rs` | 35, 37, 40, 74 (`s.local_origin`, `s.local_rotation` of the support) |
| `src/mesh/mod.rs` | 62, 64 (`TetraSupport`) |
| `src/python.rs` | 106 to 127 (`local_frame`), 149, 150, 168, 188, 189, 1240, 1241, 1274, 1275, 1279, 1646, 1647 |

`loop_interpolation_core::`:

| File | Lines |
|---|---|
| `src/model/build.rs` | 12 (import of `BorderRegularisationWeights`, `Problem`, `RegularisationWeights`, `Settings`, `SparseProblem`), 659 (`loop_interpolation_core::CoreError`) |
| `src/python.rs` | 27 (import) |
| `tests/model_build.rs` | 3 |
| `tests/fold_build.rs` | 3 |

## Differences

- `GridField` (T024): the edge tolerance is now `1e-9` cells (`EPS` of `StructuredGrid3D::cell_and_local_coords`). Before, it was `32 * f64::EPSILON * max(extent, 1)` in length units.

## Questions

None. Each function fits a target. The split rows (`build_features`,
`orthogonal_rows*`, `splay_rows`) need T019 and T020 to cut at the line that
the reason column names.
