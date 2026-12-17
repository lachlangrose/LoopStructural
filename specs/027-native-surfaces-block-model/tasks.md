# Tasks: Surfaces and block model from the Rust engine

**Input**: `specs/027-native-surfaces-block-model/` (`spec.md`, `plan.md`)
**Prerequisites**: `plan.md` (required), `spec.md`, specs 016 to 024 and 029 built, the gradient fix of spec 025 (branch `feat/027-native-surfaces-block-model` at `b3a97c9e`)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Orchestrator notes

- Run this file with the spec-orchestrator skill. It has the rules for the
  worktree, the sub agents, the checks and the commits.
- Waves: 19. Tiers: [S] = simple model, [M] = standard model.
- Do not start a task with "Blocked by".
- Build branch: `feat/027-native-surfaces-block-model` (worktree
  `/Users/lgrose/dev/LoopStructural-rs-027`). Do not push, open a pull request or merge.
- The viewer repo `/Users/lgrose/dev/geoviewer` is read only. Read
  `crates/loop3d-io/src/vtk/{types.rs, write.rs}` and
  `crates/loop3d-protocol/src/header.rs` for the array shapes. Change nothing there.
- Build commands: in `packages/loop_model_core` and `packages/loop_io_core`:
  `cargo check --all-targets`, `cargo test --release`, `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`. Run one cargo command at a time.
  From the repository root: `python3 packages/loop_common_core/tools/check_layers.py`,
  `ruff check LoopStructural packages`, `black --check <files>`, `pytest <file>`.
- Known failures on the base: `update_fault gold_uncut_advanced_1_gives_the_reference_unit_ids`
  (OP8 of spec 020). The rule is "no new failure". T001 records the base.
- CG results differ by about 1e-9 between thread counts. No test asserts bit-equality of
  solved values across thread counts (SC-005 solves one time, then changes the threads).
- Open points: OP1 to OP11 take the recommended defaults (`plan.md` "Answers"). No task is
  blocked.
- Tolerance rule: if a comparison with Python fails, do not change a tolerance. Measure,
  report the numbers in the task result and mark the task `[!]` if it cannot pass.
- Timing: T019 is the only timing task. Before T019 starts, the orchestrator tells the managing session (`local_9edce66c-5f1d-4045-80cc-472acd5b9a1d`) so that build-026 can pause. It runs each case 1 time, in wave 13, when nothing
  else builds. Another build can share the machine later: say in the result if one ran.
- Hot files: `packages/loop_model_core/src/api/engine/surfaces.rs` is a chain (T005, T012,
  T013). `packages/loop_model_core/Cargo.toml` changes in T005 and T016.
- Paths without a prefix in a `Context` are under `packages/loop_model_core/`.

## Phase 1: Setup

- [x] T001 [Setup] [M] Record the test results of the base before the first change.
  - Files: `specs/027-native-surfaces-block-model/baseline.md`
  - Needs: none
  - Wave: 1
  - Done when: `baseline.md` has the commit hash, the cargo test counts of `packages/loop_model_core` (serial), the ruff error count, the layer check result, and the `.venv` setup.
  - Context: In `packages/loop_model_core`: `cargo test --release --no-fail-fast` with `--lib` and one `--test <name>` for each file of `tests/*.rs` except `update_mesh_fault` (record that it was not run; it takes about 2 h). Expected: 1 failed test (`update_fault gold_uncut_advanced_1_gives_the_reference_unit_ids`).
    From the root: `python3 packages/loop_common_core/tools/check_layers.py`, `ruff check LoopStructural packages`.
    Make the `.venv` of this worktree: `uv sync --extra native --extra tests --extra dev --extra export --extra inequalities`, then `git checkout uv.lock`. Check `.venv/bin/python -c "import LoopStructural, skimage, vtk"` and record the versions (skimage and vtk are needed by T014 and T016; if `vtk` is missing, record it).
    Do not run `pytest` or `pytest -m golden_slow` (no Python production code changes): copy their base counts from `specs/024-native-splay-fault/verification.md` and say so. Change no code.

## Phase 2: Foundation (IO package and stubs)

- [x] T002 [Found] [M] Make the IO package `loop-io-core`: data structure, checks and writer stubs (plan D1, D2).
  - Files: `Cargo.toml`, `.release-please-config.json`, `packages/loop_io_core/Cargo.toml`, `packages/loop_io_core/src/lib.rs`, `packages/loop_io_core/src/object.rs`, `packages/loop_io_core/src/vtk/mod.rs`, `packages/loop_io_core/src/vtk/xml_write.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo check --all-targets` and `cargo clippy --all-targets -- -D warnings` pass in `packages/loop_io_core`; `cargo test --release` passes there (unit tests of `check`).
  - Context: Copy the types of plan D1 exactly (`Association`, `Values`, `ValueMapEntry { id: i64, .. }`, `DataArray`, `Surface`, `Frame`, `BlockModel`, `ModelObject`, `ObjectError`, the array name constants). No dependency. `Cargo.toml`: `name = "loop-io-core"`, `version.workspace = true`, `edition.workspace = true`, `[lib] name = "loop_io_core"`.
    Workspace `Cargo.toml`: add `"packages/loop_io_core"` to `members` and `loop-io-core = { path = "packages/loop_io_core" }` to `[workspace.dependencies]`. `.release-please-config.json`: add `"packages/loop_io_core"` to `exclude-paths` of `"."`.
    `check()`: each array length = count x `components` (vertex count, triangle count or cell count, or 1 for `Object`); each triangle index < vertex count; `components >= 1`; a value map only on `Integer`. Unit tests in `object.rs` for each rule.
    `xml_write.rs`: the signatures of plan D2 (`write_vtp`, `write_vti`, `write_object`, `WriteWarning`, `WriteError`) with bodies that return `Err(WriteError("not built".into()))`. Numpy-style doc comments on all public items.

- [x] T003 [P] [US5] [M] Test: VTK XML writer and a test-only reader (FR-019, SC-014).
  - Files: `packages/loop_io_core/tests/common/read.rs`, `packages/loop_io_core/tests/vtk_write.rs`
  - Needs: T002
  - Wave: 3
  - Done when: `cargo test --release --test vtk_write` in `packages/loop_io_core` FAILS before T004 (the stubs give errors), then passes after T004.
  - Context: `read.rs`: a small parser of the ASCII files of plan D2 (no XML crate: split the text at `<DataArray` tags; read `type`, `Name`, `NumberOfComponents`; `Piece` `NumberOfPoints`/`NumberOfPolys`; ImageData `WholeExtent`, `Origin`, `Spacing`). It returns the vertices, the triangles (from `connectivity` and `offsets`), the cell counts, and the point and cell arrays as `Values`.
    Tests: a surface of 4 vertices and 2 triangles with `normals` (3 components), a vertex float array and a cell integer array: write, read, equal (coordinates exactly, `{v:?}` round trip); NaN stays NaN. A block model 3 x 2 x 2 with `unit_id` (value map) and a float cell array: origin, spacing, extent, values x fastest. Each write gives exactly 1 `WriteWarning`; its `left_out` names `value map`, `colour` and `object name` when present, and `frame` for a block model with a frame. A surface whose `check()` fails gives `WriteError` and writes 0 bytes. `write_object` adds `.vtp`/`.vti`.
    SC-014: a test that reads `packages/loop_io_core/Cargo.toml` and asserts that `[dependencies]` is empty.

- [x] T004 [US5] [M] Write the VTK XML writer (plan D2).
  - Files: `packages/loop_io_core/src/vtk/xml_write.rs`
  - Needs: T003
  - Wave: 4
  - Done when: `cargo test --release` passes in `packages/loop_io_core`; `cargo clippy --all-targets -- -D warnings` passes.
  - Context: Model: the viewer writer `/Users/lgrose/dev/geoviewer/crates/loop3d-io/src/vtk/write.rs` (read only): `float_text` (`nan` or `{v:?}`), `escape`, one ASCII `<DataArray>` per array. Header `<VTKFile type="PolyData" version="1.0" byte_order="LittleEndian" header_type="UInt64">`.
    PolyData: `<Piece NumberOfPoints NumberOfVerts="0" NumberOfLines="0" NumberOfStrips="0" NumberOfPolys>`, `Points` (Float64, 3), `Polys` (`connectivity`, `offsets` Int64), `PointData Normals="normals"` when the array exists. ImageData: `<ImageData WholeExtent="0 nx 0 ny 0 nz" Origin Spacing>` and `<Piece Extent=...>`, `CellData`. Float → Float64, Integer → Int64. Object arrays, text arrays and value maps are not written.
    One `WriteWarning { object: name, left_out }` for each write; `left_out` in this order when present: `value map`, `colour` (and the names of other object arrays), `text arrays`, `object name` (always), `frame`. `Display`: `"<object>: the VTK XML file does not hold <list>; they are left out"`. Call `check()` first.

- [x] T005 [Found] [M] Add the surface module, the types and the stubs to `loop_model_core` (plan D3 to D10).
  - Files: `packages/loop_model_core/Cargo.toml`, `packages/loop_model_core/src/lib.rs`, `packages/loop_model_core/src/surfaces/mod.rs`, `packages/loop_model_core/src/surfaces/table.rs`, `packages/loop_model_core/src/surfaces/kernel.rs`, `packages/loop_model_core/src/surfaces/grid.rs`, `packages/loop_model_core/src/surfaces/clip.rs`, `packages/loop_model_core/src/surfaces/report.rs`, `packages/loop_model_core/src/api.rs`, `packages/loop_model_core/src/api/engine/surfaces.rs`, `packages/loop_model_core/src/fault/region.rs`, `packages/loop_model_core/src/fault/restore.rs`, `packages/loop_model_core/src/model/eval.rs`
  - Needs: T002
  - Wave: 3
  - Done when: `cargo check --all-targets` and `cargo clippy --all-targets -- -D warnings` pass in `packages/loop_model_core` (also with `--features parallel`); `python3 packages/loop_common_core/tools/check_layers.py` passes.
  - Context: `Cargo.toml`: `loop-io-core.workspace = true` in `[dependencies]`. `lib.rs`: `pub mod surfaces;` (not gated) and re-exports of `surfaces::{Isovalues, SurfaceResult, BlockModelResult, BlockModelRequest, Skipped, SkipReason}` (the 4 result types gated on `recipe` if they need it; prefer not gated).
    Copy the exact types and signatures of plan D3 (`NodeGrid`, `Mesh`, `isosurface`, `choose_values`, `Isovalues`, `CaseTable` crate-private), D4 (`surface_grid`, `cell_centres`), D5 (`Region::margin`, `FaultChain::frame_value_uncut`, `ModelSnapshot::feature_value_uncut`, `ClipSource`, `CrossedCell`, `crossed_cells`, `clip_cells`), D7 and D10 (`SkipReason`, `Skipped`, `SurfaceResult`, `BlockModelRequest`, `BlockModelResult`, `Model::{isosurfaces, stratigraphic_surfaces, fault_surfaces, block_model, set_threads}`).
    `set_threads` is complete: `self.threads = threads`. `Region::margin`, `frame_value_uncut`, `feature_value_uncut` are complete (small; plan D5): `frame_value_uncut` is `frame_value_at` with no region check; `feature_value_uncut` is `feature_value` with no `in_regions`.
    All other new bodies are stubs: functions return an empty `Mesh`/`Vec`, and the `Model` methods return `Err(ModelError::Recipe { path: "surfaces".into(), reason: "not built".into() })`. Do not use `todo!()`: a stub gives an error or an empty value.
    `api.rs`: inside the inline `mod engine { .. }` add `mod surfaces;` (file `src/api/engine/surfaces.rs`, a child module that can read the private fields of `Model`). No `static`, `OnceLock` or `thread_local` (layer check). Numpy-style doc comments.

## Phase 3: Marching cubes kernel and grids (US3)

- [x] T006 [P] [US3] [M] Test: case table, kernel, grids and value choice (FR-001, FR-002, FR-003, FR-007, FR-015).
  - Files: `packages/loop_model_core/tests/surfaces_kernel.rs`
  - Needs: T005
  - Wave: 4
  - Done when: `cargo test --release --test surfaces_kernel` in `packages/loop_model_core` FAILS before T007, then passes after T007.
  - Context: Use only the public API: `loop_model_core::surfaces::{kernel::{isosurface, choose_values, Isovalues, Mesh}, grid::{NodeGrid, surface_grid, cell_centres}}`. Node order x fastest: `i + nx * (j + ny * k)`.
    Cases: (1) `v = z` on 11 x 11 x 11 nodes, step 0.1: iso 0.35 gives vertices with z = 0.35 (1e-12), normals `[0, 0, -1]`, and `(v1-v0)x(v2-v0)` has z > 0 for each triangle (skimage `descent`, OP7). (2) sphere `v = |p - c|` on 21^3 nodes, iso 0.6: closed mesh (each edge in exactly 2 triangles). (3) iso equal to a node value (`v = z`, iso 0.3): no 2 vertices closer than 1e-12. (4) NaN in one node: the 8 cells around it give no triangle; the result is the same as with `skip` true for those cells. (5) iso above the max: empty mesh. (6) the same call 2 times gives equal meshes. (7) 2 cells that share a face: for all 256 x 256 sign patterns of 2 cells (random values, seed 1, iso 0.5) the mesh has no edge in only 1 triangle on the shared face.
    Grid: `surface_grid(&BoundingBox::new([0.;3],[10.,20.,5.])?, [11, 21, 6])` step `[1, 1, 1]`; `[1, 5, 5]` gives `Err`. `cell_centres(.., [10, 20, 5])`: first centre `[0.5, 0.5, 0.5]`, size `[1, 1, 1]`, x fastest; 0 cells gives `Err`.
    `choose_values` with values 0 to 10 (and some NaN): `Mean` → `[5]`; `Count(5)` → `linspace(0.5, 9.5, 5)`; `Values(v)` → v.

- [x] T007 [US3] [M] Write the case table, the kernel and the grids (plan D3, D4; OP1, OP7).
  - Files: `packages/loop_model_core/src/surfaces/table.rs`, `packages/loop_model_core/src/surfaces/kernel.rs`, `packages/loop_model_core/src/surfaces/grid.rs`
  - Needs: T006
  - Wave: 5
  - Done when: `cargo test --release --test surfaces_kernel` passes in `packages/loop_model_core`; `cargo clippy --all-targets -- -D warnings` passes.
  - Context: Follow plan D3 and D4 exactly. Table: made in code by `CaseTable::new()` (no `static`): corner c = (c&1, (c>>1)&1, (c>>2)&1); edges: 4 x edges ((j,k) = (0,0),(1,0),(0,1),(1,1)), then 4 y, then 4 z; a corner is "above" when `value >= iso`; ambiguous face: join the 2 "below" corners; join face segments into loops; orient so that `(v1-v0)x(v2-v0)` points to the "above" side; fan from the first loop vertex.
    Kernel: vertex at `t = (iso-a)/(b-a)` on the edge; key `Node(index)` for `t == 0` or `t == 1`, else `Edge(lower node, axis)`; remove triangles with 2 equal keys; cells in index order, vertices numbered at first use; a NaN corner or `skip(cell)` gives no triangle; iso outside `[min, max]` of the finite values gives an empty mesh.
    Normal: `-g/|g|`, g = linear interpolation along the edge of the central differences of the node values (one-sided at the grid edge, NaN neighbour → one-sided, no finite → `[NaN; 3]`).
    `choose_values`: Python rule (spec Context): `Mean` → `(min + max) / 2`; `Count(n)` → n values from `min + 0.05 r` to `max - 0.05 r` (`r = max - min`; n = 1 → `[min + 0.05 r]`).

## Phase 4: Exact end at cuts and faults (US1, US2)

- [x] T008 [P] [US1] [M] Test: `Region::margin`, the crossed cells and the clip (FR-006).
  - Files: `packages/loop_model_core/tests/surfaces_clip.rs`
  - Needs: T005
  - Wave: 4
  - Done when: `cargo test --release --test surfaces_clip` in `packages/loop_model_core` FAILS before T010, then passes after T010.
  - Context: `Region::margin` agrees with `contains` on 1000 points for `Sign`, `Unconformity`, `Abut` (> 0 for Sign/Abut, >= 0 for Unconformity); build a small `FaultChain` as the tests at the end of `src/fault/region.rs` do (grid fields on `StructuredGrid3D`).
    Clip, with a `ClipSource` of closures (no model): grid 21^3, step 0.05. (a) A fault x = 0.5 (`fault_values = x - 0.5`), uncut value `z + 0.1` on the Hanging side and `z` on the Foot side, iso 0.45: 0 triangles whose 3 trilinear fault values have opposite signs beyond 1e-9; each clip vertex has |x - 0.5| < 1e-12; the 2 parts have vertices with z = 0.35 and z = 0.45. (b) The fault values are NaN for y > 0.6 (support edge): for y > 0.7 the mesh has no boundary edge except on the box faces. (c) A flat cut z <= 0.5 (one region, margin `0.5 - z`) and field `x`, iso 0.3: the mesh ends at z = 0.5 (1e-12). (d) The same call with `threads` 1 and 4 gives equal meshes.
    Use `surfaces::{grid::NodeGrid, kernel::{isosurface, Mesh}, clip::{ClipSource, crossed_cells, clip_cells}}` and the free/`Hanging`/`Foot` `Side` of `loop_model_core::fault::Side`. `CaseTable` is crate-private: if the test needs it, T010 adds `pub fn clip_surface(grid, values, iso, src, threads) -> Mesh` that does the kernel and the clip together; write the test against that function and say so in the task result.

- [x] T009 [P] [US1] [S] Test: `margin` against `contains` inside the crate.
  - Files: `packages/loop_model_core/src/fault/region.rs`
  - Needs: T005
  - Wave: 4
  - Done when: `cargo test --release --lib fault::region` passes in `packages/loop_model_core`.
  - Context: Add to the `#[cfg(test)] mod tests` of `src/fault/region.rs` one test `margin_agrees_with_contains`: use the existing `chain(positive)` helper (fault 0 = B, fault 1 = A with an `Abut` region); for 1000 points on a 10 x 10 x 10 lattice in [0, 10]^3 and for `sides` all `Side::Free`, assert `r.contains(..) == (r.margin(..) > 0.0)` for the `Abut` region of A, for a `Region::Sign { positive: true, fault: 0, vector: Some([1.0, 0.0, 0.0]), point: Some([5.0, 0.0, 0.0]) }`, and `contains == (margin >= 0.0)` for a `Region::Unconformity` on `field([0.0; 3], [11; 3], |p| p[2])` with `value 5.0`, `sign true`, `faults: vec![]`. NaN margin must give `contains == false`.

- [x] T010 [US1] [M] Write the crossed cells and the clip (plan D5).
  - Files: `packages/loop_model_core/src/surfaces/clip.rs`
  - Needs: T007, T008, T009
  - Wave: 6
  - Done when: `cargo test --release --test surfaces_clip` and `cargo test --release --lib fault::region` pass in `packages/loop_model_core`; `cargo clippy --all-targets -- -D warnings` passes (also `--features parallel`).
  - Context: Follow plan D5 rules 1 to 9 exactly. Crossed by fault k: all 8 corner values finite, one > epsilon, one < -epsilon. Crossed by a cut: a candidate cell (>= 1 NaN and >= 1 finite feature value) where the 8 margins of region r (free sides) are finite and of different sign. Blocks: distinct corner side vectors (Hanging for > 0, Foot for < 0 on each crossing fault, Free else), first-corner order. Per block: `u` and the crossing margins at the 8 corners with the block sides; NaN → no triangle. Triangles: the `CaseTable` of the 8 `u` values. Clip by each crossing fault (`s_k * trilinear`), then each crossing region (`trilinear(m_r)`), keep `g >= 0`, edge root by 60 bisection steps on the trilinear g. Fan of the kept polygon. Vertices on uncut cell edges use the D3 key (so they join the kernel vertices); clip vertices are new. Normals from the trilinear gradient of `u` (OP7).
    Also add `pub fn clip_surface(grid: &NodeGrid, values: &[f64], iso: f64, src: &ClipSource, threads: usize) -> Mesh` (the kernel mesh with the crossed cells skipped, then the clipped triangles of the crossed cells); `tests/surfaces_clip.rs` calls it (`clip_cells` stays `pub(crate)`, because `CaseTable` is crate-private). T012 uses `clip_surface`.
    Parallel part: the per-cell values (map in index order, `#[cfg(feature = "parallel")]` with `crate::fault::pool::scoped(threads, ..)` as `model/eval.rs` `map_points`); the mesh is assembled in one thread in cell order, then block order (FR-014).

- [x] T021 [US1] [M] Fix 2 review findings of waves 2 to 6: one edge-cut function; the range test of `clip_surface` (manager decision).
  - Files: `packages/loop_model_core/src/surfaces/kernel.rs`, `packages/loop_model_core/src/surfaces/clip.rs`, `packages/loop_model_core/tests/surfaces_clip.rs`
  - Needs: T010
  - Wave: 7
  - Done when: `cargo test --release --test surfaces_clip --test surfaces_kernel` passes in `packages/loop_model_core`, the new test fails before the fix and passes after it; `cargo clippy --all-targets -- -D warnings` passes (also `--features parallel`).
  - Context: (1) `clip.rs` `cell_triangles::edge_point` re-implements the cut formula of `kernel.rs` (`edge_cut`/`edge_vertex`). Make the clip call one shared `pub(crate)` kernel function for the vertex position on a cell edge, so the kernel and the clip give bit-equal positions (the weld in `clip_cells` needs this). Remove the unused `edge_vertex` or make it that function; remove its `#[allow(dead_code)]`; correct the comments.
    (2) `clip_surface` returns `Mesh::default()` when `iso` is outside the range of the finite `values`. Decide this early exit on the range of all values that the result uses: the finite `values` and the block `uncut` values at the corners of the crossed cells. A surface that exists only in crossed cells must be kept. Add 1 test in `tests/surfaces_clip.rs`: a fault crossed cell where the node `values` (free sides) do not reach `iso` but the forced-side `uncut` values of one block do; the mesh is not empty and its vertices are on the kept side.
    Do not change the other tests. Comments in ASD-STE100 Simplified Technical English.

## Phase 5: Surface requests on the model (US1, US2, US3, US6)

- [x] T011 [P] [US1] [M] Test: surface and block model requests on `Model`, edge cases, no solve (US1 to US4, US6, SC-010, SC-011).
  - Files: `packages/loop_model_core/tests/surfaces_model.rs`
  - Needs: T005
  - Wave: 4
  - Done when: `cargo test --release --test surfaces_model` in `packages/loop_model_core` FAILS before T012 and T013, then passes after T013.
  - Context: Copy the helpers of `tests/update_abutting_fault.rs` (`options`, `engine`, `recipe_with`) for small inline version 3 recipes. Use a counting `MethodFactory` that wraps `loop_interpolation_core::StandardFactory`: SC-010 = 0 new calls during all requests after `update`.
    Scenarios (names start `us1_`, `us2_`, `us3_`, `us4_`, `us6_`, `edge_`): US1 1 to 5 (flat layers: one base surface per unit with unit name, colour `[r, g, b, 255]`, value; `tops = true`; a unit list; a group cut by an unconformity ends at the cut; no solve). US2 1 to 3 (one surface per fault named as the fault; ends at the support edge: no vertex where `evaluate_fault_frame` is NaN at the vertex ± 1e-9; a fault cut by an unconformity ends at the cut). US3 1 to 4 (3 values give 3 surfaces; `Mean`/`Count`; a value out of range gives `Skipped { reason: NoSurface, value: Some(v) }`; caller nodes change the vertex count). US4 1 to 4 (origin, cell sizes, counts, `unit_id` x fastest equal to `evaluate_ids` at the centres, value map; caller cells; feature arrays equal to `evaluate_feature`; `displacement` equal to `evaluate_displacement`). US6 1 and 2 (2 foliations, edit one, `update`, ask for `report.built` only; an external feature with a counting callback is called 0 times; with a pending edit the result `stale` names the stale feature).
    Edge cases of the spec, each with a stated result: feature with no finite value → `NoValues`; value equal to a node value → no duplicate vertex; boundary out of range → `NoBoundary` with the unit; nodes `[1, 10, 10]` → `Err(Recipe)`; blocked feature named → `Err(Blocked)`, all surfaces → `Skipped { Blocked }`; no group → empty stratigraphic result and block model ids of `evaluate_ids`; point outside the box → -1; external feature surface; box with `local_rotation` (90 degrees about z) → block model `frame` is `Some` and the centres are those of Python (plan D4).

- [x] T012 [US1] [M] Write the surface requests on `Model` (plan D6 to D9; OP3, OP4, OP8, OP10).
  - Files: `packages/loop_model_core/src/api/engine/surfaces.rs`, `packages/loop_model_core/src/surfaces/report.rs`
  - Needs: T010, T011
  - Wave: 7
  - Done when: the `us1_`, `us2_`, `us3_`, `us6_` and surface `edge_` tests of `cargo test --release --test surfaces_model` pass in `packages/loop_model_core`; `cargo clippy --all-targets -- -D warnings` passes.
  - Context: Follow plan D6 to D9 exactly. One grid evaluation per feature (`snapshot.feature_values` inside `self.run`, or the callback for an external feature); the `ClipSource` of a foliation: `faults = Feature::order`, `fault_values` = `chain.frame_value_batch(k, 0, nodes, free, none, threads)`, `regions = Feature::regions`, `uncut = feature_value_uncut`, `margin = regions[r].margin`. A fault: `frame_value` coordinate 0; `faults = cutters`; `regions = regions[0]`; uncut = `frame_value_uncut`. A splay (`Feature::Fault(e)` with `e.splays`): one extra `Region::Abut` per main fault M with `positive` = sign of coordinate 0 of M at the splay centre (`fault_instructions(name)?.geometry` centre), and M's normal and centre as `extents::abut_planes` makes them.
    Errors: `UnknownFeature`, `Blocked { features: vec![name] }` (`blocked_features` or `is_blocked_fault`), `not_built(name)`, grid error → `Recipe { path: "nodes" }`. All-requests give `Skipped` instead. Names: isosurface `"{feature}_{value}"` (one value: the feature name), unit name, fault name. Arrays: `normals` (vertex, 3), `value`, `feature`, `unit`, `colour` (OP4: numbers → round(v*255), alpha 255; `#rrggbb[aa]` → bytes, alpha 255; else `[128,128,128,255]`).
    Stratigraphic order (OP8): `history().groups` youngest first, units youngest first; values from `snapshot.groups` by name (`boundaries[k]` base, `boundaries[k+1]` top); NaN → `NoBoundary`. `stale` (OP10): the stale features that the request evaluates, and their transitive `needs`, in build order.

- [x] T013 [US4] [M] Write the block model on `Model` (plan D10; FR-008, FR-009).
  - Files: `packages/loop_model_core/src/api/engine/surfaces.rs`
  - Needs: T012
  - Wave: 8
  - Done when: `cargo test --release --test surfaces_model` passes in `packages/loop_model_core` (all tests); `cargo clippy --all-targets -- -D warnings` passes (also `--features parallel`).
  - Context: `Model::block_model(&self, request: &BlockModelRequest) -> Result<BlockModelResult, ModelError>`. Centres: `surfaces::grid::cell_centres(&snapshot.bounds, cells)` (default cells: recipe `nsteps - 1`). `unit_id` = `self.evaluate_ids(centres)` (its errors pass through), cell, integer, value map: each unit of each history group (oldest group first, oldest unit first), then the basement, `{ id, name, colour (OP4) }`. Object text array `unit_group` with the group name of each value map entry (the basement: `""`).
    Each `request.features` name: `self.evaluate_feature` → float cell array with the feature name (blocked or not built: the errors of T012). `request.displacement`: `self.evaluate_displacement` → `displacement`.
    `BlockModel { name: "block model", origin: bounds.origin, cell_sizes, cells, frame, data }`; `frame` = `Some(Frame { origin: local_origin or [0; 3], rotation })` only when `local_rotation` is not the identity. `stale` as T012. Copy the centres to the evaluation only one time (SC-008: at most 1.05 x the unit lookup).

## Phase 6: Golden cases and export (US1, US2, US4, US5)

- [x] T014 [P] [US1] [M] Make the Python surface references of the 16 golden cases (plan D11; OP6).
  - Files: `tests/native/make_surface_references.py`, `tests/model_golden/cases/*/surfaces.npz`
  - Needs: T001
  - Wave: 2
  - Done when: `.venv/bin/python tests/native/make_surface_references.py` writes `surfaces.npz` for each case of SC-002 (16 files), and `black --check tests/native/make_surface_references.py` and `ruff check tests/native/make_surface_references.py` pass.
  - Context: Cases: `an_flat_layers`, `an_dipping_plane`, `an_erosional_unconformity`, `ex_basic_4_multiple_groups`, `ex_basic_5_using_stratigraphic_column`, `an_fault_throw`, `an_fault_tip`, `ex_basic_6_unconformities_and_faults`, `ex_basic_7_fault_parameters_a`, `_b`, `_c`, `_d`, `ex_advanced_1_map_with_faults`, `ex_fault_1_fault_only`, `ex_fault_2_fault_network`, `an_fault_splay` (16 cases). For `an_dipping_plane` also store the 3 isosurfaces of `feature.surfaces(3)` (US3) as more `v{i}`/`t{i}` items. Load each `tests/model_golden/cases/<case>/recipe.yaml` (version 2) as `tests/native/make_recipe_model_fixtures.py` does, build with Python (no native build), then write with `np.savez_compressed`: `surface_names`; `v{i}` (float32 vertices), `t{i}` (int32), `feature{i}`, `value{i}` for each surface of `get_stratigraphic_surfaces()` then `get_fault_surfaces()` (Python order); `nodes__<feature>` = `feature.evaluate_value(bb.regular_grid(local=False, order='C'))` reshaped to `nsteps` (C order) and written x fastest (`.ravel(order='F')`), float32; `block_ids` = `model.evaluate_model` at the 100 x 100 x 50 cell centres `origin + (i + 0.5) * (maximum - origin) / n`, x fastest, int16; `nsteps`, `origin`, `maximum`.
    Option `--time <case>`: print the wall time of `get_stratigraphic_surfaces()` + `get_fault_surfaces()` with 1 thread (`OMP_NUM_THREADS=1`), for T019. Numpy docstrings, type hints, py39. Report the size of each file; if the total is above 50 MB, stop and report.

- [x] T022 [US1] [M] Put the stratigraphic and fault surfaces in Python order (plan Answers, "T015 findings"; FR-004).
  - Files: `packages/loop_model_core/src/api/engine/surfaces.rs`, `packages/loop_model_core/tests/surfaces_model.rs`
  - Needs: T013
  - Wave: 9
  - Done when: `cargo test --release --test surfaces_model` runs in `packages/loop_model_core` and passes.
  - Context: `stratigraphic_surfaces` iterates `history.groups.iter().rev()` and the units with `.rev()` (youngest group first, top unit first). Python order is the reverse: oldest group first (`history.groups` order, the last group is the youngest), and in a group the lowest unit first. Remove the two `.rev()` calls; keep the rest (the `units` filter, the `Skipped` entries in the same order). `fault_surfaces` with no list uses the build order (`self.order`); Python uses the order of the fault entries in the recipe (`self.recipe().model.features`, the fault entries in list order). Change it to the recipe order; a given list keeps its own order. Change the tests in `surfaces_model.rs` that assert the old order (near the comment "the youngest unit first", about line 635, and the fault order test near line 775) to the new order, and update their comments. Add no other change.

- [x] T023 [P] [US1] [M] Store the reference vertices as float64 and make the references again (plan Answers, "T015 findings").
  - Files: `tests/native/make_surface_references.py`, `tests/model_golden/cases/*/surfaces.npz`
  - Needs: T014
  - Wave: 3
  - Done when: `.venv/bin/python tests/native/make_surface_references.py` writes the 16 files, `v{i}` is float64 in each file, and `black --check` and `ruff check` pass on the script.
  - Context: In `make_surface_references.py` the vertices `v{i}` are written as float32. Write them as float64 (the Python vertices are float64 after the origin is added). Keep all other items as they are (`nodes__<feature>` float32, `block_ids` int16, `t{i}` int32). Change the module docstring line about the vertex type. Report the size of each file and the total (stop if above 50 MB).

- [x] T015 [US1] [M] Golden tests: SC-001 to SC-005 and SC-013 (plan D11, D13).
  - Files: `packages/loop_model_core/tests/common/surfaces.rs`, `packages/loop_model_core/tests/golden_surfaces.rs`
  - Needs: T013, T014, T021, T022, T023
  - Wave: 10
  - Done when: `cargo test --release --test golden_surfaces` and `cargo test --release --features parallel --test golden_surfaces sc005` run in `packages/loop_model_core`; each case passes, or its failure has measured numbers in the task result (tolerance rule).
  - Context: `common/surfaces.rs`: read `surfaces.npz` (`zip` + `npyz`, dev use as `tests/common/v3.rs` reads npz), vertex-to-mesh distance with a uniform bucket grid, trilinear value and gradient in a cell. Build each case with `common::v3::v3_recipe(case_dir.join("recipe.yaml"))` and `update()` as `tests/golden_splay_fault.rs` `golden()`. L = largest box side, h = grid cell size.
    SC-001: `surfaces::kernel::isosurface(grid, python_nodes as f64, value, &|_| false)` vs the Python mesh, both directions at the vertices, <= 1e-6 L, for vertices farther than 2h from all engine fault surfaces and the unconformity surfaces of the case. SC-002: the engine stratigraphic and fault surfaces vs Python, matched by (feature, value) (plan Answers, "T015 findings": the v3 converter renames duplicate unit names; Python keeps one of two equal names); the matched pairs must be in the same relative order in both lists (Python order, after T022); <= 1e-3 L with the same exclusion; one `#[test]` per case. A Python surface with 0 vertices matches an engine `Skipped` entry or no engine surface of that feature. A Python surface with vertices and no engine surface fails. A surface whose value equals the node values on a box face: do not compare its vertices within 1e-6 L of that face, print the count (`an_flat_layers` `unit_0`). SC-003: `an_flat_layers` depths and the `an_fault_throw` plane from `tests/model_golden/analytic.py`, 1e-3 L. SC-004: `block_model` 100 x 100 x 50 vs `block_ids`: 100 % of cells farther than 1e-3 L from a unit boundary, cut or fault surface; >= 99.5 % of all. Map the reference ids with the rule of spec 020 (copy it from `tests/update_fault.rs` `gold_cut_cases_give_the_reference_unit_ids`, the block after the comment "Spec 020 changed the reference ids"): a reference -1 where the value of the youngest group function is above its top boundary is the top unit id; a reference id that is not a unit id of `engine.history()` (groups and basement) is not compared. The percentages are of the compared cells. A case with no compared cell prints that fact and passes (the Python reference has all ids -1).
    Python reference facts (T014): some cases have fewer Python surfaces than the engine (Python logs "Group ... not found" for a column group that is not a model group): `ex_basic_4_multiple_groups` has 0 surfaces and all `block_ids` -1; `an_dipping_plane` holds only the 3 isosurfaces of `feature.surfaces(3)` (compare with `isosurfaces(.., Count(3), ..)`); a Python surface with 0 vertices (value -inf, `series4` in ex_basic_6 and ex_basic_7) must be a `Skipped` entry in the engine. List (do not fail on) the engine surfaces that Python lacks. `nodes__<feature>` was evaluated with the feature's own regions off, as `feature.surfaces` does.
    SC-005 (`#[cfg(feature = "parallel")]`, names start `sc005`): `an_fault_throw`, `ex_basic_6_unconformities_and_faults`, `an_erosional_unconformity`: build once; `set_threads(1)` and `set_threads(8)`; equal results bit for bit (compare `f64` by `to_bits`).
    SC-013: `an_fault_throw`, `an_fault_tip`, `ex_basic_6_unconformities_and_faults`, `an_erosional_unconformity`, measure of OP2 (trilinear of the 8 corner values from `evaluate_fault_frame`/`evaluate_feature` in the cell of the triangle centroid): 0 crossing triangles; kept side >= -1e-6 L; clip vertices within 1e-6 L of the zero set; `an_fault_tip` past the support edge: 0 boundary edges off the box faces. `ex_advanced_1_map_with_faults` SC-002 and SC-004 can fail (the known difference of spec 020, `update_fault.rs` `gold_uncut_advanced_1_gives_the_reference_unit_ids` fails at the base): keep the assert, report the numbers. Retry note: the first run left the two files; read them and change them, do not start again.

- [x] T016 [P] [US5] [M] Export end to end: example, Rust round trip and second reader (plan D12; SC-009, SC-012).
  - Files: `packages/loop_model_core/Cargo.toml`, `packages/loop_model_core/examples/export_surfaces.rs`, `packages/loop_model_core/tests/export_surfaces.rs`, `tests/native/test_vtk_export.py`
  - Needs: T004, T013
  - Wave: 9
  - Done when: `cargo test --release --test export_surfaces` passes in `packages/loop_model_core`; `.venv/bin/python -m pytest tests/native/test_vtk_export.py` passes and is not skipped (if `vtk` is missing in the `.venv`, install it there with `uv pip install --python .venv/bin/python vtk` and say so); `black --check` and `ruff check` pass for the Python file.
  - Context: `Cargo.toml`: `[[example]] name = "export_surfaces"`, `required-features = ["recipe"]`. Example `export_surfaces <recipe> <out_dir>`: `Model::from_recipe_file` (StandardFactory, `solved_fields: false`), `update`, `stratigraphic_surfaces(None, false, None)`, `fault_surfaces(None, None)`, `block_model(&BlockModelRequest::default())`; `loop_io_core::vtk::write_object` for each (`<name>.vtp`, `block_model.vti`); print each warning; write `<out_dir>/expected.npz` with `npyz` (+`zip`): `v{i}`, `t{i}`, `n{i}` (normals), `name{i}` and `unit_id`, `origin`, `cell_sizes`, `cells`.
    Rust test: SC-012: `an_erosional_unconformity` version 3 recipe (`common::v3::v3_recipe`) to files with the library calls (no Python), files exist and are not empty. SC-009: 3 cases (`an_flat_layers`, `an_fault_throw`, `an_erosional_unconformity`): write, read back with a copy of the parser of `packages/loop_io_core/tests/common/read.rs` (copy the file into this test or `#[path]` it), same vertices, triangles, cells and arrays within 1e-9 L; exactly 1 warning per write naming `value map` (block model), `colour` and `object name`.
    Python test: `pytest.importorskip("vtk")`; run `cargo run --release --example export_surfaces -- <v3 recipe> <tmp_path>` (make the v3 recipe as `tests/common/v3.rs` does, or with `cargo run --example convert_recipe`); read with `vtkXMLPolyDataReader`/`vtkXMLImageDataReader` and compare with `expected.npz` (1e-9 L). Numpy docstrings, type hints.

- [x] T018 [P] [US3] [M] Write the timing tests (SC-006 to SC-008), marked `#[ignore]`.
  - Files: `packages/loop_model_core/tests/surface_timing.rs`
  - Needs: T013
  - Wave: 9
  - Done when: `cargo test --release --test surface_timing` compiles and runs 0 tests (all `#[ignore]`); `cargo clippy --all-targets -- -D warnings` passes. Do not run the ignored tests here.
  - Context: 3 `#[ignore]` tests that print one line `TIMING <name> <seconds> <limit>` and assert the limit. `sc006_one_isosurface_on_a_million_nodes`: 100 x 100 x 100 nodes, `v = sin(3x) + cos(2y) + z` on [0, 1]^3, `surfaces::kernel::isosurface` at iso 0.7, time of the call only, limit 0.2 s. `sc007_surfaces_of_advanced_1`: build `ex_advanced_1_map_with_faults` (`common::v3::v3_recipe`, `update`, `set_threads(1)`), time `stratigraphic_surfaces(None, false, Some([100, 100, 50]))` + `fault_surfaces(None, Some([100, 100, 50]))`; the limit is 0.5 x the Python time from the environment variable `PYTHON_SURFACE_SECONDS` (skip the assert, print only, if it is not set). `sc008_block_model_against_lookup`: `ex_basic_4_multiple_groups`, `set_threads(1)`, `block_model` with cells `[100, 100, 50]` vs `evaluate_ids` at the same 500,000 centres (`surfaces::grid::cell_centres`), ratio <= 1.05. Each timed call runs 1 time.

## Phase 7: Finish

- [x] T017 [Finish] [S] Record the step as built in `ROADMAP.md`.
  - Files: `ROADMAP.md`
  - Needs: T015, T016
  - Wave: 11
  - Done when: `git diff ROADMAP.md` shows only the changed line of spec 027 in the list of the remaining steps.
  - Context: The line "- Surfaces and block model export: `specs/027-native-surfaces-block-model`." becomes "- Surfaces and block model export: `specs/027-native-surfaces-block-model`. Built on branch `feat/027-native-surfaces-block-model`: isosurfaces, stratigraphic and fault surfaces that end exactly at cuts and faults, a block model of unit ids, and the common IO package `loop-io-core` with a VTK XML writer." Simplified Technical English. Do not change the decision item of 2026-12-17.

- [x] T024 [Finish] [M] Fix 5 minor findings of the wave 9 and 10 review.
  - Files: `packages/loop_model_core/src/api/engine/surfaces.rs`, `packages/loop_model_core/tests/surfaces_model.rs`, `packages/loop_model_core/tests/golden_surfaces.rs`, `packages/loop_model_core/examples/export_surfaces.rs`
  - Needs: T015, T022
  - Wave: 11
  - Done when: `cargo test --release --test surfaces_model --test golden_surfaces --test export_surfaces` passes in `packages/loop_model_core`, and `cargo clippy --all-targets -- -D warnings` passes.
  - Context: (1) Add a test in `surfaces_model.rs`: 2 faults where the recipe order is not the build order (the first fault in the recipe is cut by, or needs, the second); `fault_surfaces(None, ..)` gives the recipe order. (2) In the doc comment of `fault_surfaces`, say that a recipe fault that is not built gives `Skipped` with reason `NotBuilt`; add one assert of this in the same test or a new one. (3) `golden_surfaces.rs` SC-004: the "no compared cell: print and pass" rule applies only when `distinct(&python) == [-1]`; else fail. (4) SC-001, SC-002, SC-013: each case must measure at least 1 vertex (SC-001, SC-002: the sum of `counted` over the surfaces of the case > 0; SC-013: at least 1 surface measured); else fail. Do not change a tolerance. (5) `ADVANCED_1_SPEC_020`: add the isovalue to each entry and match with `same_value`. (6) `examples/export_surfaces.rs`: when a file stem is already used, add `_<index>` to make it unique. Run the full `golden_surfaces` test (about 4 min).

- [x] T025 [US1] [M] A surface is not cut by the region that it defines (engine fix from T024).
  - Files: `packages/loop_model_core/src/api/engine/surfaces.rs`, `packages/loop_model_core/tests/surfaces_model.rs`, `packages/loop_model_core/tests/golden_surfaces.rs`, `packages/loop_model_core/src/model/eval.rs` (added in the build: `ModelSnapshot::feature_values_except`)
  - Needs: T024
  - Wave: 12
  - Done when: `cargo test --release --test surfaces_model --test golden_surfaces --test export_surfaces` passes in `packages/loop_model_core`, and `cargo clippy --all-targets -- -D warnings` passes.
  - Context: In `ex_basic_6`, the foliation `strati2` has its own region `Unconformity { value: 0, sign: false }` (the base of its group, from spec 020). Its surface `series1` is at `strati2 = 0`. That is the boundary of the region, so noise of 1e-7 in the values selects the cells, and the engine mesh has holes: 191 of the 1369 Python vertices are farther than 1.0 from it. Python keeps the full plane. Rule (the same as the test exclusion of T024): when the engine makes the surface of feature F at value v, a `Region::Unconformity` of F is not applied if its source is F and its value is equal to v. All other regions and faults still apply. Find the source in the same way as the T024 exclusion (`Model::extents`). Check also the grid values: if the node values are NaN outside the region, the same rule applies to them. Add a test in `surfaces_model.rs`: a group with a base cut at the value of its lowest unit gives a base surface with no hole (the number of triangles is equal to that of the same model with no cut, or the mesh has no boundary edge inside the box). Then run the golden tests. In the T024 run, SC-002 failed for `ex_basic_6`, `ex_basic_7_a`, `_b`, `_d` (`series1`) and `ex_advanced_1` (`Bunjinah_Formation`, (supergroup_0, 0)). Report the new numbers. Do not change a tolerance. If `Bunjinah_Formation` still fails after the fix, report its numbers and the cause.

- [x] T019 [Finish] [M] Run the timing tests 1 time each and record the times (SC-006 to SC-008).
  - Files: `specs/027-native-surfaces-block-model/measurements.md`
  - Needs: T015, T016, T018, T025
  - Wave: 13
  - Done when: `measurements.md` has the machine, the commit, the date, and for SC-006, SC-007 and SC-008 the measured time, the limit and pass or fail (1 run each).
  - Context: Run in the background, with no other build or test on the machine (say in the result if another build ran). Machine: Apple M2 Pro, 10 cores, 16 GB (plan Technical context). First `.venv/bin/python tests/native/make_surface_references.py --time ex_advanced_1_map_with_faults` with `OMP_NUM_THREADS=1` (1 run; the Python reference time). Then in `packages/loop_model_core`: `PYTHON_SURFACE_SECONDS=<t> cargo test --release --test surface_timing -- --ignored --nocapture --test-threads=1` (1 run). Record the `TIMING` lines. Change no code.

- [x] T026 [US3] [M] Clip all isovalues of one feature with one set of crossed cells and cached corner values (SC-007).
  - Files: `packages/loop_model_core/src/surfaces/clip.rs`, `packages/loop_model_core/src/api/engine/surfaces.rs`, `packages/loop_model_core/tests/surfaces_clip.rs`
  - Needs: T025
  - Wave: 13
  - Done when: `cargo test --release --test surfaces_clip --test surfaces_model --test golden_surfaces --test export_surfaces` and `cargo test --release --features parallel --test golden_surfaces sc005` pass in `packages/loop_model_core`, and both clippy commands pass.
  - Context: The T019 run (fad5f2f7) gave 81 s for the 11 stratigraphic surfaces of `ex_advanced_1` on 100 x 100 x 50 nodes with 1 thread. One evaluation of `supergroup_0` on those nodes takes 4.5 s, and the fault surfaces take 0.14 s. The cost is the clip. `clip_surface` (clip.rs:384) runs `crossed_cells` again for each iso, which evaluates the margins at the corners. Then `cell_triangles` (clip.rs:240) evaluates `uncut` and `margin` at the 8 corners of each block of EACH crossed cell, also when the iso does not cross that cell. Make `pub fn clip_surfaces(grid, values, isos: &[f64], src, threads) -> Vec<Mesh>`. It computes `crossed_cells` once and computes the corner `uncut` values and margins of each (cell, block) once, then uses them for each iso. A cell that the iso does not cross in any block makes no triangle, so skip it without evaluating it again. Keep `clip_surface` as a call to `clip_surfaces` with one iso. The meshes must be equal bit for bit to the old ones: add a test in `surfaces_clip.rs` that compares `clip_surfaces` with a loop of the old single-iso path on a faulted case. In `surfaces.rs` (about line 356), call `clip_surfaces` once for each group of isos that share the same regions and node values. The own-cut rule of T025 gives different regions for some isos. Report the time of `stratigraphic_surfaces` of `ex_advanced_1` on 100 x 100 x 50 nodes, 1 thread, before and after (1 run each; this is a check, not the record).

- [x] T027 [Finish] [S] Time Python on the same grid as the engine (SC-007), and use a block model case with real groups (SC-008).
  - Files: `tests/native/make_surface_references.py`, `packages/loop_model_core/tests/surface_timing.rs`
  - Needs: T019
  - Wave: 14
  - Done when: `.venv/bin/ruff check tests/native/make_surface_references.py`, `uvx black --check tests/native/make_surface_references.py` and `cargo clippy --all-targets -- -D warnings` (in `packages/loop_model_core`) pass. Do not run the timing.
  - Context: SC-007 says "on a grid of 100 x 100 x 50 nodes ... with 1 thread for both". `time_case` in the script times `get_stratigraphic_surfaces()` and `get_fault_surfaces()` on the recipe grid (41 x 34 x 8 for `ex_advanced_1`). Before the timer starts, set `model.bounding_box.nsteps = np.array([100, 100, 50])`. Keep the build outside the timer. Write the grid in the printed line. SC-008: `ex_basic_4_multiple_groups` has no group in the engine, so `evaluate_ids` takes 2 ms and the fixed cost of the block model is the ratio. In `surface_timing.rs` `sc008_block_model_against_lookup`, use `ex_basic_6_unconformities_and_faults` (3 groups and a fault). Change the doc comment. Change nothing else.

- [x] T029 [US3] [M] Find and remove the rest of the SC-007 cost: profile, then fix what the spec owns.
  - Files: `packages/loop_model_core/src/surfaces/clip.rs`, `packages/loop_model_core/src/api/engine/surfaces.rs`, `packages/loop_model_core/src/model/eval.rs`, `packages/loop_model_core/tests/surfaces_clip.rs`, `packages/loop_model_core/tests/surfaces_model.rs`
  - Needs: T026
  - Wave: 14
  - Done when: the same tests as T026 pass, both clippy commands pass, and the stratigraphic and fault surfaces of `ex_advanced_1` on 100 x 100 x 50 nodes, 1 thread, take at most 10 s in one check run (a check, not the record; Python like for like: 20.4 s, 1 run with load).
  - Context: After T026: 17.75 s (Python 20.4 s on the same grid, limit 50 %). Estimated parts: the evaluation of `supergroup_0` on the grid (about 4.5 s); for the own cut of T025 (`Bunjinah_Formation` at the base value) a second evaluation of the whole grid with `feature_values_except` (about 4.5 s); the clip (about 8 s). Steps: (1) add temporary timers and report the real parts. (2) Own cut: only nodes that are NaN in the normal values can change when a region is off, and only a cell with a finite node can hold the surface at the own cut value. So evaluate again only the NaN nodes of cells that have a finite node; keep the other values. (3) Clip: a block corner whose forced sides are the free sides of that node (the node is not in a crossed fault cell at that corner, or its side is equal) has the uncut value equal to the node value: reuse it instead of a new evaluation, if this gives the same bits; else skip this step and say why. (4) Report other large parts. The meshes must be equal bit for bit to the meshes at the T026 commit: compare a hash of all surfaces of `ex_advanced_1` and `ex_basic_6` before and after. Do not change a tolerance.

- [x] T028 [Finish] [M] Run the timing tests again after T026 and T027 (1 run each) and record the times.
  - Files: `specs/027-native-surfaces-block-model/measurements.md`
  - Needs: T026, T027, T029
  - Wave: 15
  - Done when: `measurements.md` has the T019 run and this run, with the machine, the commit, the date, the load average at the start, the other processes that used the CPU, and for SC-006 to SC-008 the time, the limit and pass or fail.
  - Context: Before the run, the orchestrator tells the managing session, and it waits for "go" (build-026 pauses). Then do the same steps as T019: Python `--time` (now on 100 x 100 x 50 nodes) with `OMP_NUM_THREADS=1`, then `PYTHON_SURFACE_SECONDS=<t> cargo test --release --test surface_timing -- --ignored --nocapture --test-threads=1`. Change no code.

- [x] T030 [US3] [M] Evaluate a foliation with its own cut once and make the normal values from it (SC-007).
  - Files: `packages/loop_model_core/src/api/engine/surfaces.rs`, `packages/loop_model_core/src/model/eval.rs`, `packages/loop_model_core/src/surfaces/clip.rs`, `packages/loop_model_core/tests/surfaces_clip.rs`, `packages/loop_model_core/tests/surfaces_model.rs`
  - Needs: T028
  - Wave: 16
  - Done when: the tests of T029 pass, both clippy commands and `python3 packages/loop_common_core/tools/check_layers.py` pass, and the mesh hashes of T029 are equal.
  - Context: Run 2 of SC-007: 8.37 s against 8.14 s. About 4.5 s is the grid evaluation of `supergroup_0`, and 2.2 s is the second evaluation of the NaN nodes for the own cut. The normal evaluation tests each region with `contains`, and the own unconformity region evaluates the same field again. So each node evaluates the field 2 times. Fix: for the surfaces of a feature with an own cut, evaluate one time with the own cut regions off, then make the normal values from the same value (the side test of the own region on that value, as `Region::contains` does). This is exact only if the region restores with the same faults and evaluates the same field. Check that, and prove it with the hashes of T029 (`ex_advanced_1` 100 x 100 x 50: c23e3ce808b59ed4; `ex_basic_6` default grid: 92b75499df707706, the same hash method). If it is not exact, report it and change nothing. Report one check time (not the record).

- [x] T031 [Finish] [M] Run SC-007 again on a quiet machine (Python and Rust, 1 run each) and record it.
  - Files: `specs/027-native-surfaces-block-model/measurements.md`
  - Needs: T030
  - Wave: 17
  - Done when: `measurements.md` has run 3 with the commit, the load average at each start, the other processes, and the SC-007 time, limit and result.
  - Context: Before the run, the orchestrator tells the managing session and waits for "go". The steps are the same as T028.

- [x] T032 [US1] [M] Fix the end review blocker: no triangle in a fault-crossed cell where the feature has no value (FR-006).
  - Files: `packages/loop_model_core/src/surfaces/clip.rs`, `packages/loop_model_core/tests/surfaces_clip.rs`, `packages/loop_model_core/tests/surfaces_model.rs`
  - Needs: T031
  - Wave: 18
  - Done when: `cargo test --release --test surfaces_clip --test surfaces_model --test golden_surfaces --test export_surfaces` and `cargo test --release --features parallel --test golden_surfaces sc005` pass in `packages/loop_model_core`, both clippy commands pass, and `python3 packages/loop_common_core/tools/check_layers.py` passes.
  - Context: `crossed_cells` (clip.rs about 119-139) lists a fault-crossed cell with `regions` empty when no region crosses it by the free-side margin test (all 8 feature corners NaN, or a NaN / zero margin). `cell_triangles` then takes the block values from `uncut`, which has no regions, and only the fault clips: triangles appear where the feature has no value. This breaks plan D5 rules 2 and 4. Repro on `ex_basic_6`: `isosurfaces("strati4", Values([20.0]), None)` gives 60 triangles, all with NaN `evaluate_feature("strati4")` at the centroid. Fix: when a fault crosses a cell that has a NaN feature corner, list all regions of the source (0..src.regions) for that cell, so that `cell_triangles` evaluates the margins with the block sides (a NaN margin drops the block; a negative trilinear margin clips). Keep the caches of T026/T029 correct for the added margins. Tests: copy the 2 unit tests of `/private/tmp/claude-1057853553/s/002413998124/scratchpad/scratch_review.rs` into `surfaces_clip.rs` and the model test of `/private/tmp/claude-1057853553/s/002413998124/scratchpad/scratch_review_model.rs` into `surfaces_model.rs` (rename them in the style of the file; the model test asserts that each triangle centroid of the surface has a finite feature value, or that there is no surface). They fail before the fix. Then check: the stratigraphic and fault surfaces of all golden cases (golden tests pass), and report whether the mesh hash of `ex_advanced_1` (100 x 100 x 50) and `ex_basic_6` changed (DefaultHasher over the Debug text of `stratigraphic_surfaces(None,false,nodes)` and `fault_surfaces(None,nodes)` surfaces and skipped lists; take the "before" hash at HEAD first). A change there must be explained (cells that were wrong). Report one check time of the SC-007 surfaces (100 x 100 x 50, 1 thread) with the load; it must stay well below 8 s.

- [x] T033 [Finish] [M] Fix 3 minor findings of the end review.
  - Files: `packages/loop_model_core/src/api/engine/surfaces.rs`, `packages/loop_io_core/src/vtk/xml_write.rs`, `packages/loop_io_core/tests/vtk_write.rs`
  - Needs: T031
  - Wave: 18
  - Done when: `cargo test --release` passes in `packages/loop_io_core`; `cargo test --release --test surfaces_model --test export_surfaces` passes in `packages/loop_model_core`; clippy passes in both packages.
  - Context: (1) `own_cuts` in surfaces.rs zips `Model::extents(feature)` with the regions with no length check: if `extents.len() != regions.len()`, use no own cut (all false), as `own_cut_flags` does. (2) `own_cut_flags` decides that a region field is the feature field from at most 9 sample nodes (`same_field`). If the region and the feature hold the field in an `Arc`, compare with `Arc::ptr_eq` and use the shortcut only when it is true; keep the sample check only if no identity test is possible, and say so in the doc comment. (3) `write_object` (xml_write.rs about 341-345) uses `Path::with_extension`, which replaces a suffix: `out/a_0.25` gives `out/a_0.vtp`. Add the suffix to the full file name instead (`a_0.25.vtp`), and add a test in `vtk_write.rs` with a name that holds a dot. Do not change the T030 output: `surfaces_model` and the golden tests must pass.

- [ ] T020 [Finish] [M] Run the final checks and write `verification.md`.
  - Files: `specs/027-native-surfaces-block-model/verification.md`
  - Needs: T017, T019, T028, T031, T032, T033
  - Wave: 19
  - Done when: `verification.md` lists each command with its result, each FR and SC with its test, and there is no new failure against `baseline.md`.
  - Context: In `packages/loop_io_core` and `packages/loop_model_core`: `cargo fmt --check`; `cargo clippy --all-targets -- -D warnings` (also `--features parallel` in `loop_model_core`); `cargo test --release --no-fail-fast` with `--lib` and one `--test` per file except `update_mesh_fault` (as `baseline.md`); `cargo test --release --features parallel --test golden_surfaces`. In `packages/loop_model_core_py`: `cargo check --all-targets`. From the root: `python3 packages/loop_common_core/tools/check_layers.py`; `ruff check LoopStructural packages`; `black --check tests/native/make_surface_references.py tests/native/test_vtk_export.py`; `.venv/bin/python -m pytest tests/native/test_vtk_export.py -rs`. The second-reader test MUST run, not skip (story 5): if `vtk` is not in the `.venv`, install it there (`.venv/bin/python -m pip install vtk` or `uv pip install --python .venv/bin/python vtk`) and record in `verification.md` that the test ran and the `vtk` version.
    Copy the times of `measurements.md`. List the answers OP1 to OP11 and the measures of OP1 and OP2. Name the final commit. Pass rule: no new failed test and no new ruff error. Say what was not run (`pytest` in full and `pytest -m golden_slow`: no Python production change). Change no code.

## Wave table

| Wave | Tasks | Tier [S] | Tier [M] |
|---|---|---|---|
| 1 | T001 | 0 | 1 |
| 2 | T002, T014 | 0 | 2 |
| 3 | T003, T005, T023 | 0 | 3 |
| 4 | T004, T006, T008, T009, T011 | 1 | 4 |
| 5 | T007 | 0 | 1 |
| 6 | T010 | 0 | 1 |
| 7 | T021, T012 | 0 | 2 |
| 8 | T013 | 0 | 1 |
| 9 | T022, T016, T018 | 0 | 3 |
| 10 | T015 | 0 | 1 |
| 11 | T017, T024 | 1 | 1 |
| 12 | T025 | 0 | 1 |
| 13 | T019, T026 | 0 | 2 |
| 14 | T027, T029 | 1 | 1 |
| 15 | T028 | 0 | 1 |
| 16 | T030 | 0 | 1 |
| 17 | T031 | 0 | 1 |
| 18 | T032, T033 | 0 | 2 |
| 19 | T020 | 0 | 1 |

## Critical path

T001 -> T002 -> T005 -> T006 -> T007 -> T010 -> T012 -> T013 -> T022 -> T015 -> T024 -> T025 -> T019 -> T027 -> T028 -> T030 -> T031 -> T032 -> T020

## Dependencies

- T001 first. No task waits for an open point or another spec.
- IO package: T001 -> T002 -> T003 -> T004.
- Engine stubs: T002 -> T005 -> tests T006, T008, T009, T011 (wave 4).
- Kernel: T006 -> T007. Clip: T007, T008, T009 -> T010.
- Model: T010, T011 -> T012 -> T013.
- References: T001 -> T014 (runs early, in wave 2).
- Golden and export: T013, T014, T021, T022, T023 -> T015 (T022: Python order; T023: float64 vertices; both from the first T015 run); T004, T013 -> T016; T013 -> T018.
- Finish: T015, T016 -> T017; T015, T022 -> T024 (review minors of waves 9-10) -> T025 (self cut) -> T019 (first timing run) -> T027 (timing setup); T025 -> T026 (clip speed); T026, T027 -> T028 (second timing run) -> T020; T015, T016, T018 -> T019 (timing, wave 13, no code in that wave); T017, T019 -> T020.
